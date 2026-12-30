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
            Action::Accent(color) => {
                c.seed = color;
                if c.theme.is_empty() {
                    c.wallpaper = false
                } else {
                    c.accent_from = "manual".into()
                }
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
                self.panel.section = panel::section::DOCK;
                if !self.opened() || self.panel.page != Page::Settings {
                    self.open(Page::Settings)
                }
                self.show_app(&key)
            }
            Action::PickIcon(key) => self.ask_file(Purpose::Icon(key)),
            Action::PlainApp(key) => {
                c.icons.remove(&key);
                c.names.remove(&key);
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
        if purpose == Purpose::DockFolder {
            self.pin_folder(&path);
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
                self.panel.section = panel::section::DOCK;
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
    /// Termina de escribir en un campo. Devuelve la configuración nueva, si cambió.
    pub fn finish_field(&mut self, field: Field, text: &str) {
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
