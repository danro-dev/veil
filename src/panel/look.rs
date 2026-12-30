//! Secciones Inicio y Apariencia: galería de temas, colores, bordes, tamaños y perfiles.
use super::{settings::*, *};
use crate::{
    dock::{Layout, Motion},
    draw::Cache,
    glass, themes, Entry,
};

const CARD: [i32; 2] = [160, 100];
const STEP: [i32; 2] = [175, 134];
/// Un tema leído de un archivo que todavía no se aceptó.
pub struct Incoming {
    pub file: themes::File,
    /// Lo que hubo que corregir para que se lea.
    pub fixed: Vec<&'static str>,
}
/// Vistas en miniatura de los temas. Se rehacen cuando cambia la configuración.
#[derive(Default)]
pub struct Thumbs {
    of: Option<(Config, i32)>,
    pub done: std::collections::HashMap<String, Canvas>,
    /// Faltan dibujar: el resto llega en los próximos cuadros.
    pub pending: bool,
}
/// La configuración que quedaría al elegir un tema.
pub fn dressed(c: &Config, id: &str, shape: bool) -> Config {
    let mut out = c.clone();
    out.theme = id.into();
    out.accent_from = "theme".into();
    if shape {
        match themes::find(id) {
            Some(file) => file.dress(&mut out),
            None => {
                let base = Config::factory();
                let keys = [
                    "radius",
                    "panel_radius",
                    "border",
                    "border_color",
                    "border_alpha",
                    "shadow",
                    "tint",
                ];
                out = crate::config::copy_keys(&base, &out, &keys).unwrap_or(out)
            }
        }
    }
    out
}
/// Un escritorio en miniatura, pintado con el mismo código que el de verdad.
pub fn miniature(
    c: &Config,
    t: &Theme,
    [w, h]: [i32; 2],
    k: f32,
    photo: Option<&([i32; 2], Vec<u8>)>,
) -> Canvas {
    let mut c = c.clone();
    (c.zoom, c.touch, c.clock) = (1., false, false);
    (c.size, c.gap) = (c.size.clamp(30, 52), c.gap.clamp(4, 12));
    c.dock_edge = "bottom".into();
    let b = Canvas::new(w, h);
    b.clear();
    b.gradient(
        [0, 0, w, h],
        0,
        crate::theme::mix(t.bg, t.accent, 0.55),
        crate::theme::mix(t.bg, t.accent, 0.1),
        40.,
    );
    if let Some((size, data)) = photo {
        b.photo(data, *size, [0, 0, w, h], 0)
    }
    let m = crate::bar::Metrics::new(&c, k);
    let bar = Canvas::new(w, m.surface().max(1));
    crate::bar::back(&bar, t, &m);
    for (x, wide) in [(0.08, 0.1), (0.42, 0.16), (0.84, 0.09)] {
        let (x, wide) = ((w as f32 * x) as i32, (w as f32 * wide) as i32);
        let y = m.face() - m.body / 2 - 1;
        bar.rect(x, y, wide, 2, 1, t.fg)
    }
    b.place(&bar, [0, 0, bar.w, bar.h]);
    let q = k * 0.54;
    let mut p = Panel::default();
    p.open(Page::Calendar);
    let size = p.size();
    let card = Canvas::new((size.0 as f32 * q) as i32, (size.1 as f32 * q) as i32);
    card.scale(q);
    p.paint(&card, t, &c);
    let x = w - card.w - (10. * k).round() as i32 - m.px(6);
    b.place(&card, [x, m.reserve() + m.px(14), card.w, card.h]);
    let apps: Vec<Entry> = ["V", "E", "I", "L"]
        .map(|name| Entry {
            name: name.into(),
            path: format!("veil:{name}"),
            key: name.into(),
            ..Default::default()
        })
        .into();
    let l = Layout::new(&c, apps.len(), w - 4, k);
    let dock = Canvas::new(l.width, l.height);
    let mut motion = Motion::default();
    l.tick(&mut motion, &c, 1.);
    l.paint(
        &dock,
        &mut Cache::default(),
        &motion,
        &apps,
        &c,
        t,
        0,
        false,
    );
    let y = h - l.height + l.sink() - m.px(8);
    b.place(&dock, [(w - l.width) / 2, y, l.width, l.height]);
    b.round_off((11. * k * 3.2) as i32);
    b
}
impl Panel {
    fn paired(&self, c: &Config) -> Option<bool> {
        let file = self.themes.iter().find(|v| v.0 == c.theme)?;
        Some(file.1.dark.is_some() && file.1.light.is_some())
    }
    pub(super) fn home_rows(&self, c: &Config) -> Vec<Row> {
        // El nombre va en los dos idiomas: hay que poder encontrarlo desde el que no se entiende.
        let tongues = [("English", "en"), ("Español", "es")];
        let tongues =
            tongues.map(|(name, id)| (name, Action::Set("language", id), c.language == id));
        let mut rows = vec![
            Row::new(
                "Language · Idioma",
                "language",
                Kind::Choice(tongues.into()),
            )
            .words("english inglés español spanish"),
            Row::title(tr!("Perfil")),
        ];
        for (id, name, own) in &self.profiles {
            let on = c.profile == *id;
            let text = if on { tr!("En uso") } else { tr!("Usar") };
            let use_it = Action::Profile(id.clone());
            rows.push(if *own {
                let drop = Action::DropProfile(id.clone());
                Row::new(
                    name,
                    "",
                    Kind::Pair(text.into(), use_it, tr!("Borrar").into(), drop),
                )
            } else {
                Row::button(name, text, use_it).words(tr!("perfil modo"))
            })
        }
        rows.push(
            Row::new(tr!("Guardar el actual"), "", Kind::Input(Field::Profile))
                .words(tr!("perfil nombre")),
        );
        rows.push(Row::note(
            tr!("Un perfil cambia tema, medidas, módulos y comportamiento. Tus anclados, atajos y pantallas quedan como están."),
            2,
        ));
        rows.push(Row::title(tr!("Lo que está en uso")));
        let theme = self.themes.iter().find(|v| v.0 == c.theme);
        rows.push(Row::button(
            tr!("Tema"),
            theme.map_or(tr!("A medida"), |v| &v.1.name),
            Action::Section(section::LOOK),
        ));
        let state = if c.replace_taskbar {
            tr!("Oculta · volver a mostrarla")
        } else {
            tr!("A la vista")
        };
        let show = if c.replace_taskbar {
            Action::ShowTaskbar
        } else {
            Action::Section(section::BAR)
        };
        rows.push(Row::button(tr!("Barra de Windows"), state, show).words("tareas"));
        rows
    }
    pub(super) fn look_rows(&self, c: &Config, t: &Theme) -> Vec<Row> {
        use Action::{Preference, Set};
        let choice = |label: &str, key, items: Options| Row::new(label, key, Kind::Choice(items));
        let set =
            |label: &str, key: &'static str, now: &str, items: &[(&'static str, &'static str)]| {
                let items = items
                    .iter()
                    .map(|(label, v)| (*label, Set(key, v), now == *v))
                    .collect();
                choice(label, key, items)
            };
        let contrast = tr!("Windows usa contraste alto");
        let themed = self.themes.iter().any(|v| v.0 == c.theme);
        let mut rows = vec![
            Row::title(tr!("Tema")),
            Row::new(tr!("Temas"), "", Kind::Gallery).words(tr!("paleta colores aspecto")),
            Row::toggle(Toggle::ThemeShape, c).words(tr!("bordes redondeo sombra")),
        ];
        rows.extend(
            self.themes
                .iter()
                .filter(|v| !themes::factory(&v.0))
                .map(|v| {
                    Row::button(&v.1.name, tr!("Borrar"), Action::DropTheme(v.0.clone()))
                        .words(tr!("tema propio"))
                }),
        );
        rows.extend([
            Row::button(tr!("Compartir"), tr!("Exportar tema"), Action::ExportTheme)
                .words(tr!("guardar archivo")),
            Row::button(tr!("Traer uno"), tr!("Importar tema"), Action::ImportTheme)
                .words(tr!("abrir archivo")),
            Row::button(
                tr!("Fondo del escritorio"),
                tr!("Fondos y escenas"),
                Action::Page(Page::Backgrounds),
            )
            .words(tr!("wallpaper imagen tapiz html animado")),
            Row::title(tr!("Colores")),
            set(
                tr!("Claro u oscuro"),
                "mode",
                &c.mode,
                &[
                    (tr!("Oscuro"), "dark"),
                    (tr!("Claro"), "light"),
                    ("Windows", "windows"),
                    (tr!("Horario"), "schedule"),
                ],
            )
            .words(tr!("modo noche día automático"))
            .unless(t.contrast, contrast)
            .unless(
                self.paired(c) == Some(false),
                tr!("Este tema tiene una sola versión"),
            ),
        ]);
        if c.mode == "schedule" {
            rows.push(Row::new(
                tr!("Claro desde"),
                "light_from",
                Kind::Input(Field::Light),
            ));
            rows.push(Row::new(
                tr!("Oscuro desde"),
                "dark_from",
                Kind::Input(Field::Dark),
            ))
        }
        if themed {
            rows.push(
                set(
                    tr!("Acento"),
                    "accent_from",
                    &c.accent_from,
                    &[
                        (tr!("Del tema"), "theme"),
                        (tr!("Del fondo"), "wallpaper"),
                        (tr!("A mano"), "manual"),
                    ],
                )
                .unless(t.contrast, contrast),
            )
        }
        rows.push(
            Row::toggle(Toggle::Wall, c)
                .unless(t.contrast, contrast)
                .unless(themed, tr!("Con un tema, se elige en Acento")),
        );
        let mut colors = Row::new(tr!("Color de acento"), "seed", Kind::Colors);
        if t.tuned {
            colors.words = "acento";
        }
        rows.push(colors.unless(t.contrast, contrast));
        if !self.swatches.is_empty() {
            rows.push(
                Row::new(
                    tr!("Colores del fondo"),
                    "",
                    Kind::Shades(self.swatches.clone()),
                )
                .words(tr!("acento imagen papel tapiz"))
                .unless(t.contrast, contrast),
            )
        }
        rows.push(
            Row::new(tr!("Acento propio"), "", Kind::Input(Field::Accent))
                .words(tr!("color hexadecimal"))
                .unless(t.contrast, contrast),
        );
        if t.tuned {
            rows.push(Row::note(
                tr!("Ajusté el acento para que se lea sobre los paneles."),
                1,
            ))
        }
        rows.extend([
            Row::title(tr!("Superficie")),
            choice(
                tr!("Estilo"),
                "style",
                vec![
                    (tr!("Cristal"), Preference("glass"), c.style == "glass"),
                    ("Material", Preference("material"), c.style == "material"),
                    ("Minimal", Preference("minimal"), c.style == "minimal"),
                ],
            )
            .words("aspecto")
            .unless(themed, tr!("Con un tema, manda su forma")),
            Row::toggle(Toggle::Blur, c)
                .words(tr!("cristal vidrio blur transparencia"))
                .unless(t.contrast, contrast),
            Row::knob(Knob::Tint)
                .unless(t.contrast, contrast)
                .unless(!c.blur, tr!("Encendé el desenfoque"))
                .unless(!t.glass, tr!("Windows apagó la transparencia")),
            Row::toggle(Toggle::Motion, c).words("movimiento").unless(
                c.motion && !crate::motion::allowed(c),
                tr!("Windows tiene apagadas las animaciones"),
            ),
            Row::title(tr!("Bordes y sombra")),
        ]);
        rows.extend(knob::EDGE.map(|k| {
            Row::knob(k)
                .words(tr!("esquinas contorno"))
                .unless(
                    t.contrast && !matches!(k, Knob::PanelRadius | Knob::InnerRadius),
                    contrast,
                )
                .unless(
                    k == Knob::BorderAlpha && c.border == 0.,
                    tr!("Sin borde no se ve"),
                )
        }));
        let own = !matches!(c.border_color.as_str(), "edge" | "accent");
        rows.push(
            choice(
                tr!("Color del borde"),
                "border_color",
                vec![
                    (
                        tr!("Suave"),
                        Set("border_color", "edge"),
                        c.border_color == "edge",
                    ),
                    (
                        tr!("Acento"),
                        Set("border_color", "accent"),
                        c.border_color == "accent",
                    ),
                    (tr!("Propio"), Action::Write(Field::Border), own),
                ],
            )
            .unless(t.contrast, contrast),
        );
        if own || self.editing.as_ref().is_some_and(|e| e.0 == Field::Border) {
            rows.push(Row::new(tr!("Borde propio"), "", Kind::Input(Field::Border)).words("color"))
        }
        rows.push(
            Row::toggle(Toggle::Glow, c)
                .words(tr!("luz cristal"))
                .unless(t.contrast, contrast),
        );
        rows.push(Row::title(tr!("Tamaños y letra")));
        rows.push(
            set(
                tr!("Letra"),
                "font",
                &c.font,
                &[
                    ("Windows", "Segoe UI"),
                    ("Variable", "Segoe UI Variable Text"),
                    (tr!("Técnica"), "Bahnschrift"),
                    ("Mono", "Cascadia Mono"),
                ],
            )
            .words(tr!("tipografía fuente texto")),
        );
        rows.extend(knob::SCALE.map(|k| Row::knob(k).words(tr!("escala grande chico zoom"))));
        rows.push(
            set(
                tr!("Densidad"),
                "density",
                &c.density,
                &[
                    (tr!("Compacta"), "compact"),
                    ("Normal", "normal"),
                    (tr!("Amplia"), "wide"),
                ],
            )
            .words(tr!("filas alto espacio"))
            .unless(c.touch, tr!("Manda el tamaño táctil")),
        );
        rows
    }
    /// Tema de la galería bajo un punto.
    pub fn card_at(&self, x: i32, y: i32) -> Option<String> {
        match self.hit(x, y) {
            Some(Action::Theme(id)) if self.view == View::Rows => Some(id),
            _ => None,
        }
    }
}
impl Painter<'_> {
    /// Alto de la galería con tantos temas.
    pub(super) fn gallery_height(themes: usize) -> i32 {
        (themes as i32 + 3) / 3 * STEP[1] + 4
    }
    fn thumb(&mut self, id: &str, base: &Config, size: [i32; 2], shape: bool) {
        let k = self.b.w as f32 / self.b_w() as f32;
        let mut c = dressed(base, id, shape);
        // La elegida se muestra como está ahora, con lo que se haya cambiado.
        if id == base.theme {
            c = base.clone()
        }
        let t = Theme::with(&c, &self.p.wall, c.blur && glass::active());
        let px = size.map(|v| (v as f32 * k).round() as i32);
        let canvas = miniature(&c, &t, px, k * size[0] as f32 / 500., None);
        self.p.thumbs.done.insert(id.into(), canvas);
    }
    pub(super) fn gallery(&mut self, x: i32, y: i32, c: &Config) {
        let (b, t) = (self.b, self.t);
        // Mientras se prueba un tema, las miniaturas siguen siendo las de lo guardado.
        let base = self.p.saved.clone().unwrap_or_else(|| c.clone());
        let wide = b.w;
        if self
            .p
            .thumbs
            .of
            .as_ref()
            .is_none_or(|(c, w)| *c != base || *w != wide)
        {
            self.p.thumbs = Thumbs {
                of: Some((base.clone(), wide)),
                ..Default::default()
            }
        }
        let mut cards = vec![(String::new(), tr!("A medida").to_owned())];
        cards.extend(
            self.p
                .themes
                .iter()
                .map(|v| (v.0.clone(), v.1.name.clone())),
        );
        self.p.thumbs.pending = false;
        let mut room = 2;
        for (i, (id, name)) in cards.into_iter().enumerate() {
            let i = i as i32;
            let (x, y) = (x + i % 3 * STEP[0], y + 4 + i / 3 * STEP[1]);
            let area = [x, y, CARD[0], CARD[1] + 26];
            if self.shown(y, area[3]) {
                if !self.p.thumbs.done.contains_key(&id) {
                    if room > 0 {
                        room -= 1;
                        self.thumb(&id, &base, CARD, base.theme_shape)
                    } else {
                        self.p.thumbs.pending = true
                    }
                }
                let whole = [x, y, CARD[0], CARD[1]];
                match self.p.thumbs.done.get(&id) {
                    Some(thumb) => b.place(thumb, whole),
                    None => b.rect(x, y, CARD[0], CARD[1], 11, self.surface),
                }
                let on = id == base.theme;
                let around = [x - 3, y - 3, CARD[0] + 6, CARD[1] + 6];
                if on {
                    b.stroke(around, 14, 2., t.accent)
                } else if self.p.over.is_some_and(|o| o.0 == area) {
                    b.stroke(around, 14, 1., t.soft(0.5))
                }
                b.text(&name, [x, y + CARD[1] + 3, CARD[0], 24], 13, t.fg, on, true);
            }
            let on = id == base.theme;
            self.push(
                area,
                &say!("Tema {name}", "{name} theme"),
                Action::Theme(id),
            );
            self.option(true, on)
        }
    }
    pub(super) fn own_app(&mut self, i: usize, unit: i32, c: &Config) {
        let Some((key, name, path)) = self.p.apps.get(i).cloned() else {
            return;
        };
        self.heading(&say!("Icono y nombre de {name}", "Icon and name of {name}"));
        let y = TOP + 58;
        let mut icons = std::mem::take(&mut self.p.icons);
        self.b.icon(&mut icons, &path, &name, TEXT + 4, y, 72);
        self.p.icons = icons;
        let x = TEXT + 100;
        self.button(
            [x, y, 180, 34],
            tr!("Elegir icono…"),
            Action::PickIcon(key.clone()),
            false,
        );
        if c.icons.contains_key(&key) || c.names.contains_key(&key) {
            let plain = Action::PlainApp(key.clone());
            self.button(
                [x, y + 40, 180, 34],
                tr!("Volver al original"),
                plain,
                false,
            )
        }
        let y = y + 96;
        self.b.text(
            tr!("Nombre"),
            [TEXT, y, 90, unit],
            13,
            self.t.fg,
            false,
            false,
        );
        self.input([x, y, EDGE - x, unit], "nombre", Field::Name(key), c, true);
        self.b.paragraph(
            tr!("Sirven imágenes PNG, JPG, BMP e ICO. VEIL guarda una copia y no recuerda dónde estaba la original."),
            [TEXT - 3, y + unit + 12, EDGE - TEXT, 48],
            2,
            13,
            self.t.muted,
        );
    }
    /// Antes y después de un tema importado, con la lista de diferencias.
    pub(super) fn incoming(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let Some(new) = self.p.incoming.take() else {
            return;
        };
        let name = new.file.name.clone();
        self.heading(&say!("Importar «{name}»", "Import “{name}”"));
        let mut after = c.clone();
        new.file.dress(&mut after);
        let look = |c: &Config, own: Option<&themes::File>, wall: &str| {
            let glass = c.blur && glass::active();
            match own.and_then(|f| f.colors(c.dark())) {
                Some(p) => Theme::of(p, c, glass),
                None => Theme::with(c, wall, glass),
            }
        };
        let k = b.w as f32 / self.b_w() as f32;
        let before = look(c, None, &self.p.wall);
        let next = look(&after, Some(&new.file), &self.p.wall);
        let px = [236, 148].map(|v| (v as f32 * k).round() as i32);
        for (x, label, c, t2) in [
            (TEXT, tr!("Ahora"), c, &before),
            (TEXT + 260, tr!("Después"), &after, &next),
        ] {
            let y = TOP + 46;
            let shot = miniature(c, t2, px, k * 236. / 500., None);
            b.place(&shot, [x, y, 236, 148]);
            b.text(label, [x, y + 150, 236, 26], 13, t.fg, true, true);
        }
        let mut lines: Vec<String> = [
            (tr!("Fondo"), before.bg, next.bg),
            (tr!("Texto"), before.fg, next.fg),
            (tr!("Acento"), before.accent, next.accent),
            (tr!("Alerta"), before.alert, next.alert),
        ]
        .into_iter()
        .filter(|(_, a, b)| a != b)
        .map(|(name, a, b)| format!("{name}: {} → {}", themes::text(a), themes::text(b)))
        .collect();
        let mut diff = crate::config::Changes::new(c, &after);
        lines.extend(
            knob::all()
                .filter(|k| diff.has(k.key()))
                .map(|k| format!("{}: {} → {}", k.label(), k.text(c), k.text(&after))),
        );
        if diff.has("font") {
            lines.push(say!(
                "Letra: {} → {}",
                "Typeface: {} → {}",
                c.font,
                after.font
            ))
        }
        lines.extend(new.fixed.iter().map(|s| s.to_string()));
        let top = TOP + 230;
        let room = (self.p.tall - 60 - top) / 24;
        for (i, line) in lines.iter().take(room.max(0) as usize * 2).enumerate() {
            let i = i as i32;
            let area = [
                TEXT + i / room.max(1) * 260,
                top + i % room.max(1) * 24,
                250,
                24,
            ];
            b.text(line, area, 12, t.muted, false, false)
        }
        let y = self.p.tall - 48;
        self.button(
            [EDGE - 330, y, 160, 36],
            tr!("Guardar y usar"),
            Action::AcceptTheme,
            true,
        );
        self.button(
            [EDGE - 160, y, 160, 36],
            tr!("Cancelar"),
            Action::Back,
            false,
        );
        self.p.incoming = Some(new);
    }
}
#[test]
fn themes_can_be_undone_by_hand() {
    let base = Config::factory();
    let on = dressed(&base, "brasa", true);
    assert_eq!(
        (on.theme.as_str(), on.radius, on.border_color.as_str()),
        ("brasa", 20, "accent")
    );
    // Sin copiar la forma solo cambia el color.
    let flat = dressed(&base, "brasa", false);
    assert_eq!((flat.radius, flat.tint), (base.radius, base.tint));
    let back = dressed(&on, "", true);
    assert_eq!(back, base);
}
#[test]
fn miniatures_show_each_part() {
    crate::draw::init();
    let mut c = Config::factory();
    for id in ["noche", "papel", "neon"] {
        c = dressed(&c, id, true);
        let t = Theme::with(&c, "", false);
        let b = miniature(&c, &t, [200, 125], 0.4, None);
        // Barra arriba y dock abajo: su color, no el del fondo.
        assert_eq!(b.pixel(60, 2) & 0xffffff, t.bg & 0xffffff, "{id}");
        assert_eq!(b.pixel(0, 0) >> 24, 0);
        assert_ne!(b.pixel(100, 110), b.pixel(20, 60), "{id}");
    }
}
