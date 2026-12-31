//! Temas, perfiles y archivos: probar al pasar el puntero, elegir, traer, llevar y borrar.
use crate::{
    dialogs::{self, Purpose},
    draw, events, icons, knob, panel,
    panel::{Action, Field, Incoming, Page, View},
    profiles, themes, Config, Knob, Ui,
};
use std::{fs, path::Path};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Temporizadores del dock: probar el tema señalado y terminar las miniaturas.
pub const TRY: usize = 11;
pub const THUMBS: usize = 12;

/// Separación, redondeo y relleno que corresponden a otro tamaño de icono.
pub fn proportion([size, gap, radius, pad]: [i32; 4], c: &mut Config) {
    let k = c.size as f32 / size.max(1) as f32;
    let grow = |v: i32| (v as f32 * k).round();
    Knob::Gap.set(c, grow(gap));
    // El paso del redondeo es para la mano: acá conviene el valor justo.
    c.radius = (grow(radius) as i32).clamp(0, 80);
    if pad != knob::AUTO_PAD {
        Knob::DockPad.set(c, grow(pad).max(knob::AUTO_PAD as f32 + 1.))
    }
}
pub fn measures(c: &Config) -> [i32; 4] {
    [c.size, c.gap, c.radius, c.dock_pad]
}
/// Cambia el material con su tinte, su brillo y su color.
pub fn coat(c: &mut Config, id: &str) -> Option<()> {
    let material = crate::theme::Material::of(id)?;
    c.material = id.into();
    (c.tint, c.shine, c.saturation) = material.usual();
    if let Some(colors) = themes::find(&c.theme).and_then(|f| f.colors(c.dark())) {
        c.tint = themes::clear_tint(&colors, c.tint)
    }
    if material != crate::theme::Material::Plain {
        c.blur = true
    }
    Some(())
}
/// Pone un acento a mano.
pub fn ink(c: &mut Config, color: &str) {
    c.seed = color.into();
    if c.theme.is_empty() {
        c.wallpaper = false
    } else {
        c.accent_from = "manual".into()
    }
}
impl Ui {
    /// Con la proporción encendida, el resto de las medidas del dock acompaña al tamaño.
    /// `linked` guarda de dónde se partió: redondear paso a paso perdería la relación.
    pub fn follow(&mut self, before: &Config, c: &mut Config) {
        if !c.link_sizes || before.size == c.size {
            return;
        }
        let known = self.linked.filter(|base| {
            let mut check = before.clone();
            proportion(*base, &mut check);
            measures(&check) == measures(before)
        });
        let base = known.unwrap_or(measures(before));
        self.linked = Some(base);
        proportion(base, c)
    }
    /// Aplica un tema sin guardarlo mientras el puntero está sobre su tarjeta.
    pub fn try_on(&mut self) {
        let Some(id) = self.panel.wanted.take() else {
            return;
        };
        let base = self.panel.saved.clone().unwrap_or_else(|| self.c.clone());
        if id == base.theme && self.panel.saved.is_none() {
            return;
        }
        let c = if id == base.theme {
            base.clone()
        } else {
            panel::dressed(&base, &id, base.theme_shape)
        };
        self.panel.saved = Some(base);
        self.wear(c)
    }
    /// Vuelve a lo guardado. Sin repintar cuando enseguida llega otro cambio.
    pub fn untry(&mut self, repaint: bool) {
        self.panel.wanted = None;
        let Some(base) = self.panel.saved.take() else {
            return;
        };
        if repaint {
            self.wear(base)
        } else {
            self.c = base
        }
    }
    /// Las miniaturas se dibujan de a dos: la sección abre sin esperar a las demás.
    pub fn more_thumbs(&self) {
        let page = matches!(self.panel.page, Page::Settings | Page::Welcome);
        if page && self.panel.thumbs.pending {
            unsafe {
                SetTimer(self.dock, THUMBS, 10, None);
            }
        }
    }
    fn wear(&mut self, c: Config) {
        self.c = c;
        self.recolor();
        self.layout();
        self.repaint()
    }
    /// Sigue al puntero por la galería. Espera un momento: cruzarla no cambia nada.
    pub fn hover_theme(&mut self, at: Option<(i32, i32)>) {
        let card = at.and_then(|(x, y)| self.panel.card_at(x, y));
        match card {
            None => self.untry(true),
            Some(id) => {
                let now = self.panel.saved.as_ref().map(|_| self.c.theme.clone());
                if self.panel.wanted.as_ref() != Some(&id) && now.as_ref() != Some(&id) {
                    self.panel.wanted = Some(id);
                    unsafe {
                        SetTimer(self.dock, TRY, 140, None);
                    }
                }
            }
        }
    }
    /// Acciones de aspecto. Devuelve la que no le corresponde.
    pub fn dress(&mut self, act: Action) -> Option<Action> {
        let mut c = self.c.clone();
        match act {
            Action::Theme(id) => {
                let c = panel::dressed(&c, &id, c.theme_shape);
                self.replace(c);
                if self.t.tuned {
                    self.panel.status = tr!("Ajusté el acento para que se lea").into();
                    self.panel()
                }
            }
            Action::Tab(i) => {
                // También se llega desde el dock y desde el menú.
                if !self.opened() || self.panel.page != Page::Settings {
                    self.open(Page::Settings)
                }
                self.panel.section = panel::section::LOOK;
                self.panel.tab = i.min(panel::tab::NAMES.len() - 1);
                self.show(View::Rows)
            }
            Action::Shelf(shelf) => {
                self.panel.shelf = shelf;
                self.panel()
            }
            Action::Surprise => {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
                let seed = now.map_or(1, |t| t.as_nanos() as u64);
                let next = themes::surprise(&c, seed);
                let name = themes::find(&next.theme).map(|f| tr!(&f.name).to_owned());
                self.replace(next);
                self.panel.status = say!(
                    "{}. Tocá otra vez para ver otro",
                    "{}. Press again for another",
                    name.unwrap_or_default()
                );
                if self.opened() {
                    self.panel()
                }
            }
            Action::EditTheme => self.edit_theme(),
            Action::Palette(keep) => self.close_palette(keep),
            Action::Role(role) => {
                self.panel.tint.role = role;
                self.pick_tint()
            }
            Action::Side(dark) => {
                self.panel.tint.dark = dark;
                self.pick_tint()
            }
            Action::Shade(color) => {
                self.panel.tint.lch = crate::tone::split(color);
                self.paint_theme(color)
            }
            Action::Tone(i, by) => {
                // Un paso es un punto; el tono, tres grados.
                let step = if i == 0 { 3. / 360. } else { 0.01 };
                self.tone(i, self.panel.tint.part(i) + step * by as f32)
            }
            Action::Wish(key, wish) => {
                let mark = c.signs.get(&key).and_then(|v| crate::plates::Mark::read(v));
                let next = wish.apply(mark.unwrap_or_default()).text();
                if next.is_empty() {
                    c.signs.remove(&key);
                } else {
                    c.signs.insert(key, next);
                }
                self.save(c)
            }
            // Cada material se luce con su tinte, su brillo y su color; después se retocan.
            Action::Set("material", id) => {
                coat(&mut c, id)?;
                self.save(c)
            }
            Action::Accent(color) => {
                ink(&mut c, &color);
                self.save(c)
            }
            Action::Preset(size) => {
                let base = themes::reference(&c, &Config::factory());
                c.size = size;
                proportion(measures(&base), &mut c);
                self.linked = Some(measures(&base));
                self.save(c)
            }
            Action::Profile(id) => {
                let Some(next) = profiles::apply(&c, &id) else {
                    self.panel.status = tr!("No se pudo leer el perfil").into();
                    self.panel();
                    return None;
                };
                let what = profiles::changes(&c, &next);
                let name = profiles::find(&id).map_or(id, |f| f.name);
                // Desde el menú o con un atajo, el panel muestra qué cambió y cómo volver.
                if !self.opened() || self.panel.page != Page::Settings {
                    self.panel.section = panel::section::HOME;
                    self.open(Page::Settings)
                }
                self.replace(next);
                self.panel.status = format!("{name}: {what}");
                self.panel()
            }
            Action::NextProfile => {
                let list = profiles::list();
                let now = list.iter().position(|p| p.0 == c.profile);
                let next = now.map_or(0, |i| (i + 1) % list.len().max(1));
                if let Some(p) = list.into_iter().nth(next) {
                    self.action(Action::Profile(p.0))
                }
            }
            Action::App(key) => {
                self.panel.section = panel::section::LOOK;
                self.panel.tab = panel::tab::ICONS;
                if !self.opened() || self.panel.page != Page::Settings {
                    self.open(Page::Settings)
                }
                self.show_app(&key)
            }
            Action::PickIcon(key) => self.ask_file(Purpose::Icon(key)),
            Action::PlainApp(key) => {
                c.icons.remove(&key);
                c.names.remove(&key);
                c.signs.remove(&key);
                self.replace(c)
            }
            Action::DropProfile(id) => {
                if profiles::forget(&id) && c.profile == id {
                    c.profile.clear();
                    self.save(c)
                }
                self.fill_settings();
                self.panel.status = tr!("Perfil borrado").into();
                self.panel()
            }
            Action::DropTheme(id) => {
                if c.theme == id {
                    let c = panel::dressed(&c, "", false);
                    self.replace(c)
                }
                let done = themes::forget(&id);
                self.fill_settings();
                self.panel.status = if done {
                    tr!("Tema borrado")
                } else {
                    tr!("No se pudo borrar")
                }
                .into();
                self.panel()
            }
            Action::ExportTheme => self.ask_file(Purpose::ExportTheme),
            Action::ImportTheme => self.ask_file(Purpose::ImportTheme),
            Action::AcceptTheme => {
                let Incoming { file, .. } = self.panel.incoming.take()?;
                match themes::store(&file) {
                    Ok(id) => {
                        self.fill_settings();
                        let c = panel::dressed(&c, &id, true);
                        self.panel.view = View::Rows;
                        self.panel.section = panel::section::LOOK;
                        self.panel.scroll = 0;
                        self.replace(c);
                        self.panel.status =
                            say!("Tema «{}» guardado", "Theme “{}” saved", file.name);
                    }
                    Err(e) => self.panel.status = e,
                }
                self.panel()
            }
            Action::Write(field) => {
                if self.panel.editing.as_ref().is_some_and(|e| e.0 == field) {
                    return None;
                }
                let text = field.read(&c);
                self.panel.editing = Some((field, text));
                self.panel.status = tr!("Enter guarda, Esc cancela").into();
                self.panel()
            }
            other => return Some(other),
        }
        None
    }
    /// Empieza a retocar el tema en uso. Los de fábrica y el diseño a medida se copian antes: la
    /// copia queda en «Tuyos» aunque no se cambie nada.
    fn edit_theme(&mut self) {
        if self.c.theme.is_empty() || themes::factory(&self.c.theme) {
            let mut file = match themes::find(&self.c.theme) {
                Some(mut file) => {
                    let name: String = tr!(&file.name).chars().take(30).collect();
                    file.name = say!("{name} (copia)", "{name} (copy)");
                    file
                }
                None => themes::export(&self.c, tr!("Mi tema"), &self.wall),
            };
            file.author.clear();
            match themes::store(&file) {
                Ok(id) => {
                    // Lo retocado a mano sigue igual: solo cambia de qué tema salen los colores.
                    let mut c = self.c.clone();
                    c.theme = id;
                    self.keep(c, true);
                    self.fill_settings()
                }
                Err(e) => {
                    self.panel.status = e;
                    return self.panel();
                }
            }
        }
        let Some(file) = themes::find(&self.c.theme) else {
            return;
        };
        let dark = self.c.dark();
        let there = file.role(dark, themes::Role::Ground).is_some();
        self.panel.tint = panel::Tint {
            dark: dark == there,
            ..Default::default()
        };
        self.panel.status = tr!("Lo que cambies se ve en el acto").into();
        self.show(View::Palette);
        self.pick_tint()
    }
    /// Pone los deslizadores donde está el color elegido.
    fn pick_tint(&mut self) {
        let now = self.panel.tint;
        let color = themes::find(&self.c.theme).and_then(|f| f.role(now.dark, now.role));
        self.panel.tint.lch = crate::tone::split(color.unwrap_or(0xff80_8080));
        self.panel()
    }
    /// Mueve un deslizador del editor de colores.
    pub fn tone(&mut self, i: usize, part: f32) {
        let mut tint = self.panel.tint;
        // El tono da la vuelta: pasado el rojo sigue el naranja.
        let part = if i == 0 { part.rem_euclid(1.) } else { part };
        tint.put(i, part);
        self.panel.tint = tint;
        self.paint_theme(crate::tone::join(tint.lch))
    }
    fn paint_theme(&mut self, color: u32) {
        let Some(mut file) = themes::find(&self.c.theme) else {
            return;
        };
        let now = self.panel.tint;
        let moved = file.paint(now.dark, now.role, color);
        self.panel.status = if moved {
            tr!("Ajusté el texto para que se lea")
        } else {
            ""
        }
        .into();
        self.panel.binding.clear();
        themes::draft(&self.c.theme, Some(file));
        self.see_draft()
    }
    /// Lleva a la vista los colores que se están probando, sin fundido ni miniaturas viejas.
    fn see_draft(&mut self) {
        let own = self.painted();
        self.t = crate::Theme::new(own.as_ref().unwrap_or(&self.c), &self.wall);
        self.panel.thumbs = Default::default();
        self.desk_repaint();
        self.repaint()
    }
    fn close_palette(&mut self, keep: bool) {
        if keep {
            // Cambiar de vista guarda.
            self.show(View::Rows);
            return;
        }
        themes::draft(&self.c.theme, None);
        self.see_draft();
        self.pick_tint()
    }
    /// Lo que se ve es lo que queda: irse del editor guarda los colores que se estaban probando.
    pub fn keep_draft(&mut self) {
        let id = self.c.theme.clone();
        if !themes::drafted(&id) {
            return;
        }
        let file = themes::find(&id);
        let saved = file.map_or(Ok(()), |file| themes::rewrite(&id, &file));
        themes::draft(&id, None);
        self.fill_settings();
        self.panel.status = match saved {
            Ok(()) => tr!("Tema guardado").into(),
            // No se pudo: vuelven los colores que tenía el archivo.
            Err(e) => {
                self.see_draft();
                e
            }
        }
    }
    fn show_app(&mut self, key: &str) {
        let place = self.panel.apps.iter().position(|a| a.0 == key);
        self.panel.view = place.map_or(View::Rows, View::App);
        self.panel.scroll = 0;
        self.panel.keyboard = None;
        self.panel()
    }
    /// Los colores del fondo se leen en otro hilo: abrir una imagen grande tarda.
    pub fn ask_colors(&mut self) {
        match draw::known_swatches(&self.wall) {
            Some(colors) => self.panel.swatches = colors,
            None => {
                let (wall, dock) = (self.wall.clone(), self.dock as isize);
                std::thread::spawn(move || {
                    draw::swatches(&wall);
                    events::ready(dock)
                });
            }
        }
    }
    /// Los colores que llegaron. Devuelve si hay que volver a dibujar.
    pub fn colors_ready(&mut self) -> bool {
        if !self.opened() || self.panel.page != Page::Settings || !self.panel.swatches.is_empty() {
            return false;
        }
        self.panel.swatches = draw::known_swatches(&self.wall).unwrap_or_default();
        !self.panel.swatches.is_empty()
    }
    pub fn ask_file(&mut self, purpose: Purpose) {
        if self.files.is_none() {
            self.files = Some(dialogs::pick(purpose, self.dock as isize))
        }
    }
    /// Lo elegido en un diálogo de archivo. Devuelve si hay que volver a dibujar.
    pub fn file_answer(&mut self) -> bool {
        let Some(answer) = self.files.as_ref().and_then(|f| f.try_recv().ok()) else {
            return false;
        };
        self.files = None;
        let (purpose, Some(path)) = answer else {
            return false;
        };
        let walls = matches!(
            purpose,
            Purpose::WallFolder
                | Purpose::WallImage
                | Purpose::SlidesFolder
                | Purpose::Videos(_)
                | Purpose::Moment(_)
                | Purpose::SceneFolder
                | Purpose::SceneFile(..)
        );
        if walls {
            self.wall_file(purpose, &path);
            return false;
        }
        if matches!(
            purpose,
            Purpose::WidgetFolder(..) | Purpose::WidgetLink(..) | Purpose::RestFolder
        ) {
            self.desk_file(purpose, &path);
            return false;
        }
        if let Purpose::RuleImage(i) = purpose {
            self.rule_file(i, &path);
            return false;
        }
        if matches!(purpose, Purpose::AgendaImport | Purpose::AgendaExport) {
            self.agenda_file(&purpose, &path);
            return false;
        }
        if purpose == Purpose::DockFolder {
            self.pin_folder(&path);
            return false;
        }
        if purpose == Purpose::MindFile {
            self.mind_file(&path);
            return false;
        }
        let status = match purpose {
            Purpose::ExportTheme => match self.export_theme(&path) {
                Ok(()) => tr!("Tema exportado").into(),
                Err(e) => say!("No se pudo exportar: {e}", "Couldn’t export: {e}"),
            },
            Purpose::ImportTheme => match read_theme(&path) {
                Ok(new) => {
                    self.panel.section = panel::section::LOOK;
                    self.open(Page::Settings);
                    self.panel.incoming = Some(new);
                    self.panel.view = View::Incoming;
                    self.panel.status = tr!("Todavía no cambió nada").into();
                    self.panel();
                    return false;
                }
                Err(e) => e,
            },
            Purpose::Icon(key) => {
                let taken = icons::take(&path, &key, &icons::folder());
                self.panel.section = panel::section::LOOK;
                self.panel.tab = panel::tab::ICONS;
                self.open(Page::Settings);
                self.show_app(&key);
                self.panel.status = match taken {
                    Ok(file) => {
                        let mut c = self.c.clone();
                        c.icons.insert(key, file);
                        self.save(c);
                        tr!("Icono cambiado").into()
                    }
                    Err(e) => e,
                };
                self.panel();
                return false;
            }
            Purpose::SkipFolder => {
                self.panel.section = panel::section::SEARCH;
                let mut c = self.c.clone();
                let path = path.to_string_lossy().into_owned();
                if !c.search.skip_folders.contains(&path) {
                    c.search.skip_folders.push(path)
                }
                self.save(c);
                tr!("Esa carpeta ya no aparece en el buscador").into()
            }
            _ => return false,
        };
        self.open(Page::Settings);
        self.panel.status = status;
        self.panel();
        false
    }
    fn export_theme(&self, path: &Path) -> Result<(), String> {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let name: String = name.chars().take(40).collect();
        let file = themes::export(&self.c, &name, &self.wall);
        let text = toml::to_string_pretty(&file).map_err(|e| e.to_string())?;
        // Lo que se comparte se tiene que poder volver a leer.
        themes::parse(&text)?;
        fs::write(path, text).map_err(|e| e.to_string())
    }
    /// El nombre o un color escritos en el editor.
    fn finish_theme(&mut self, field: Field, text: &str) {
        let Some(mut file) = themes::find(&self.c.theme) else {
            return;
        };
        match field {
            Field::Tint(role, dark) => {
                let own = format!("#{}", text.trim().trim_start_matches('#').to_lowercase());
                let Some(color) = themes::hex(&own) else {
                    self.panel.status = tr!("Escribí un color como #8fd6a8").into();
                    return;
                };
                (self.panel.tint.role, self.panel.tint.dark) = (role, dark);
                self.panel.tint.lch = crate::tone::split(color);
                self.paint_theme(color)
            }
            _ => {
                let name = text.trim().chars().filter(|c| !c.is_control());
                let name: String = name.take(40).collect();
                if !name.is_empty() && name != file.name {
                    file.name = name;
                    themes::draft(&self.c.theme, Some(file))
                }
                self.panel()
            }
        }
    }
    /// Termina de escribir en un campo. Devuelve la configuración nueva, si cambió.
    pub fn finish_field(&mut self, field: Field, text: &str) {
        if field == Field::Place {
            // Un nombre escrito no es un lugar: se elige de lo que se encuentre.
            return self.find_place(text, true);
        }
        if field == Field::Profile {
            if text.trim().is_empty() {
                return;
            }
            self.panel.status = match profiles::store(&self.c, text) {
                Ok(id) => {
                    let mut c = self.c.clone();
                    c.profile = id;
                    self.save(c);
                    self.fill_settings();
                    tr!("Perfil guardado").into()
                }
                Err(e) => e,
            };
            return;
        }
        if matches!(field, Field::Title | Field::Tint(..)) {
            return self.finish_theme(field, text);
        }
        match &field {
            Field::Feed => return self.agenda_join(text),
            Field::Calendar(id) => return self.agenda_rename(id, text),
            _ => {}
        }
        if let Field::Key(name) = field {
            // Una clave no pasa por la configuración ni por lo que se puede deshacer. Vacío no la
            // borra: para eso está su botón.
            if !text.trim().is_empty() {
                self.keep_key(&name, text)
            }
            return;
        }
        let mut c = self.c.clone();
        match field.write(text, &mut c) {
            Err(e) => self.panel.status = e.into(),
            Ok(()) => {
                if field == Field::Size(Knob::Size) {
                    let before = self.c.clone();
                    self.follow(&before, &mut c)
                }
                if c != self.c {
                    self.save(c)
                }
            }
        }
    }
}
fn read_theme(path: &Path) -> Result<Incoming, String> {
    use std::io::Read;
    let mut text = String::new();
    // Un byte de más alcanza para saber que se pasa, sin leer un archivo enorme.
    fs::File::open(path)
        .and_then(|f| f.take(themes::LIMIT as u64 + 1).read_to_string(&mut text))
        .map_err(|_| tr!("No se pudo leer el archivo").to_owned())?;
    let (file, fixed) = themes::parse(&text)?;
    Ok(Incoming { file, fixed })
}
#[test]
fn sizes_keep_their_proportion() {
    let mut c = Config::factory();
    let base = measures(&c);
    let mut seen = vec![];
    for size in [28, 39, 52, 68] {
        c.size = size;
        proportion(base, &mut c);
        c.validate().unwrap();
        seen.push((c.gap, c.radius));
    }
    assert_eq!(seen, [(6, 16), (8, 22), (11, 29), (14, 38)]);
    c.size = base[0];
    proportion(base, &mut c);
    assert_eq!(measures(&c), base);
}
#[test]
fn imported_files_are_limited() {
    let dir = std::env::temp_dir().join(format!("veil-temas-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("x.veiltema");
    for (text, ok) in [
        (include_str!("../assets/temas/noche.toml").to_owned(), true),
        ("a = 1\n".repeat(200_000), false),
        ("pinned = [\"C:/x.exe\"]".into(), false),
    ] {
        fs::write(&path, text).unwrap();
        assert_eq!(read_theme(&path).is_ok(), ok);
    }
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
