//! Secciones Inicio y Apariencia: galería de temas, colores, bordes, tamaños y perfiles.
use super::{
    settings::*,
    style::{scenery, tab, Tiles},
    *,
};
use crate::{
    charm,
    dock::{Layout, Motion},
    draw::Cache,
    glass, plates, themes, Entry,
};

/// Alto de una miniatura de 200 de ancho, y lo que lleva abajo.
const CARD: i32 = 122;
const UNDER: i32 = 36;
/// Alto de los estantes, encima de las miniaturas.
const SHELVES: i32 = 46;
/// Un tema leído de un archivo que todavía no se aceptó.
pub struct Incoming {
    pub file: themes::File,
    /// Lo que hubo que corregir para que se lea.
    pub fixed: Vec<&'static str>,
}
/// Vistas en miniatura de los temas. Se rehacen cuando cambia la configuración.
#[derive(Default)]
pub struct Thumbs {
    of: Option<(Config, i32, themes::Shelf)>,
    pub done: std::collections::HashMap<String, Canvas>,
    /// Faltan dibujar: el resto llega en los próximos cuadros.
    pub pending: bool,
    /// Los iconos del editor de colores, que se dibuja en cada cambio.
    pub icons: Cache,
}
/// La configuración que quedaría al elegir un tema.
pub fn dressed(c: &Config, id: &str, shape: bool) -> Config {
    let mut out = c.clone();
    out.theme = id.into();
    out.accent_from = "theme".into();
    let file = themes::find(id);
    if let Some(file) = file.as_ref().filter(|_| !shape) {
        file.dress_icons(&mut out)
    }
    // Al soltar un tema que trajo iconos vuelven los de siempre; si eran de la persona, quedan.
    if file.is_none() && c.theme_icons && themes::find(&c.theme).is_some_and(|f| f.icons.is_some())
    {
        let keys = [
            "icon_style",
            "icon_shape",
            "icon_color",
            "icon_scale",
            "icon_signs",
        ];
        out = crate::config::copy_keys(&Config::factory(), &out, &keys).unwrap_or(out)
    }
    if shape {
        match file {
            Some(file) => file.dress(&mut out),
            None => {
                let base = Config::factory();
                let keys = [
                    "material",
                    "shine",
                    "saturation",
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
/// Aplicaciones de muestra para las miniaturas: dibujos nuestros, vestidos como los demás.
const SHOWN: [&str; 5] = ["navegador", "carpeta", "musica", "chat", "fotos"];
/// Un escritorio en miniatura, pintado con el mismo código que el de verdad.
pub fn miniature(
    c: &Config,
    t: &Theme,
    [w, h]: [i32; 2],
    k: f32,
    photo: Option<&([i32; 2], Vec<u8>)>,
    icons: &mut Cache,
) -> Canvas {
    let mut c = c.clone();
    (c.zoom, c.touch, c.clock) = (1., false, false);
    (c.size, c.gap) = (c.size.clamp(36, 48), c.gap.clamp(6, 12));
    c.dock_edge = "bottom".into();
    let b = Canvas::new(w, h);
    b.clear();
    scenery(&b, [0, 0, w, h], t);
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
    let mut look = plates::IconLook::of(&c, t);
    look.signs = true;
    icons.dress(look);
    let apps: Vec<Entry> = SHOWN
        .map(|name| Entry {
            name: name.into(),
            path: format!("{}{name}", plates::SAMPLE),
            key: name.into(),
            ..Default::default()
        })
        .into();
    let l = Layout::new(&c, apps.len(), w - 4, k);
    let dock = Canvas::new(l.width, l.height);
    let mut motion = Motion::default();
    l.tick(&mut motion, &c, 1.);
    l.paint(&dock, icons, &motion, &apps, &c, t, 0, false);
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
    /// Los temas del estante elegido, con el diseño a medida primero cuando están todos.
    fn shelf_cards(&self) -> Vec<(String, String)> {
        let mut out = vec![];
        if self.shelf == themes::Shelf::All {
            out.push((String::new(), tr!("A medida").to_owned()))
        }
        let here = self.themes.iter().filter(|v| self.shelf.holds(&v.0, &v.1));
        out.extend(here.map(|v| (v.0.clone(), v.1.name.clone())));
        out
    }
    /// Alto de la galería con el estante elegido.
    pub(super) fn gallery_height(&self) -> i32 {
        let cards = self.shelf_cards().len().max(1) as i32;
        let l = self.lay();
        SHELVES + l.rows(cards) * (l.card(CARD)[1] + UNDER) + 2
    }
    /// Todas las filas de Apariencia, cada una con su pestaña.
    pub(super) fn look_rows(&self, c: &Config, t: &Theme) -> Vec<Row> {
        let mut out = vec![];
        for (tab, rows) in [
            (tab::THEMES, self.theme_rows(c)),
            (tab::COLORS, self.color_rows(c, t)),
            (tab::GLASS, self.surface_rows(c, t)),
            (tab::ICONS, self.icon_rows(c, t)),
            (tab::TEXT, self.text_rows(c)),
        ] {
            out.extend(rows.into_iter().map(|r| r.at(tab)))
        }
        out
    }
    fn theme_rows(&self, c: &Config) -> Vec<Row> {
        let now = self.themes.iter().find(|v| v.0 == c.theme);
        let name = now.map_or(tr!("A medida"), |v| &v.1.name);
        let own = !c.theme.is_empty() && !themes::factory(&c.theme);
        let edit = if own {
            tr!("Editar colores")
        } else {
            tr!("Duplicar y editar")
        };
        let mut rows = vec![
            Row::pair(
                &say!("En uso: {name}", "In use: {name}"),
                (tr!("Sorprendeme"), Action::Surprise),
                (edit, Action::EditTheme),
            )
            .words(tr!("azar combinar copiar paleta")),
            Row::new(tr!("Temas"), "", Kind::Gallery).words(tr!("paleta colores aspecto")),
            Row::toggle(Toggle::ThemeShape, c).words(tr!("bordes redondeo sombra")),
            Row::toggle(Toggle::ThemeIcons, c).words(tr!("estilo placa aspecto")),
        ];
        let now = |id: &str| c.ornament == id;
        let set = |id| Action::Set("ornament", id);
        let mut charms = vec![(tr!("Del tema").into(), set("theme"), now("theme"))];
        charms.extend(charm::NAMES.map(|(id, name)| (tr!(name).into(), set(id), now(id))));
        rows.push(
            Row::new(tr!("Adorno"), "ornament", Kind::Names(charms))
                .words(tr!("flores decoración títulos")),
        );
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
        ]);
        rows
    }
    fn color_rows(&self, c: &Config, t: &Theme) -> Vec<Row> {
        let contrast = tr!("Windows usa contraste alto");
        let themed = self.themes.iter().any(|v| v.0 == c.theme);
        let modes = [
            (tr!("Oscuro"), "dark"),
            (tr!("Claro"), "light"),
            ("Windows", "windows"),
            (tr!("Horario"), "schedule"),
        ];
        let mut rows = vec![choose(tr!("Claro u oscuro"), "mode", &c.mode, &modes)
            .words(tr!("modo noche día automático"))
            .unless(t.contrast, contrast)
            .unless(
                self.paired(c) == Some(false),
                tr!("Este tema tiene una sola versión"),
            )];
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
        rows.push(Row::title(tr!("Acento")));
        if themed {
            let from = [
                (tr!("Del tema"), "theme"),
                (tr!("Del fondo"), "wallpaper"),
                (tr!("A mano"), "manual"),
            ];
            rows.push(
                choose(tr!("Acento"), "accent_from", &c.accent_from, &from)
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
        rows
    }
    fn surface_rows(&self, c: &Config, t: &Theme) -> Vec<Row> {
        use Action::{Preference, Set};
        let contrast = tr!("Windows usa contraste alto");
        let themed = self.themes.iter().any(|v| v.0 == c.theme);
        let plain = c.material == "plain";
        let mut rows = vec![
            Row::new("Material", "material", Kind::Tiles(Tiles::Materials))
                .words(tr!("cristal vidrio blur transparencia"))
                .unless(t.contrast, contrast),
            Row::toggle(Toggle::Blur, c)
                .words(tr!("cristal vidrio blur transparencia"))
                .unless(t.contrast, contrast),
            Row::knob(Knob::Tint)
                .unless(t.contrast, contrast)
                .unless(!c.blur, tr!("Encendé el desenfoque"))
                .unless(!t.glass, tr!("Windows apagó la transparencia")),
            Row::knob(Knob::Shine)
                .words(tr!("luz cristal"))
                .unless(t.contrast, contrast)
                .unless(plain, tr!("El material plano no lleva")),
            Row::knob(Knob::Saturation)
                .words(tr!("color vivo cristal"))
                .unless(t.contrast, contrast)
                .unless(!c.blur, tr!("Encendé el desenfoque")),
            Row::new(
                tr!("Estilo"),
                "style",
                Kind::Choice(vec![
                    (tr!("Cristal"), Preference("glass"), c.style == "glass"),
                    ("Material", Preference("material"), c.style == "material"),
                    ("Minimal", Preference("minimal"), c.style == "minimal"),
                ]),
            )
            .words("aspecto")
            .unless(themed, tr!("Con un tema, manda su forma")),
            Row::toggle(Toggle::Motion, c).words("movimiento").unless(
                c.motion && !crate::motion::allowed(c),
                tr!("Windows tiene apagadas las animaciones"),
            ),
            Row::title(tr!("Bordes y sombra")),
        ];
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
            Row::new(
                tr!("Color del borde"),
                "border_color",
                Kind::Choice(vec![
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
                ]),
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
        rows
    }
    fn icon_rows(&self, c: &Config, t: &Theme) -> Vec<Row> {
        use Action::Set;
        let as_is = tr!("Los originales no llevan placa");
        let raw = c.icon_style == "original";
        let bare = raw || c.icon_style == "mono";
        let now = |id: &str| c.icon_color == id;
        let own = c.icon_color.starts_with('#');
        let colors = vec![
            (tr!("De cada uno"), Set("icon_color", "icon"), now("icon")),
            (tr!("Acento"), Set("icon_color", "accent"), now("accent")),
            (tr!("Tema"), Set("icon_color", "theme"), now("theme")),
            (tr!("Propio"), Action::Write(Field::IconColor), own),
        ];
        let writing = self
            .editing
            .as_ref()
            .is_some_and(|e| e.0 == Field::IconColor);
        let mut rows = vec![
            Row::new(
                tr!("Estilo de iconos"),
                "icon_style",
                Kind::Tiles(Tiles::Styles),
            )
            .words(tr!("monocromo fondo")),
            Row::title(tr!("Forma de la placa")),
            Row::new(
                tr!("Forma de la placa"),
                "icon_shape",
                Kind::Tiles(Tiles::Shapes),
            )
            .words(tr!("círculo flor corazón cuadrado"))
            .unless(bare, as_is),
            Row::title(tr!("Color y dibujo")),
            Row::new(tr!("Color de la placa"), "icon_color", Kind::Choice(colors))
                .words(tr!("tono paleta"))
                .unless(bare, as_is),
        ];
        if (own || writing) && !bare {
            rows.push(Row::new(
                tr!("Color propio"),
                "",
                Kind::Input(Field::IconColor),
            ))
        }
        rows.extend([
            Row::knob(Knob::IconScale)
                .words(tr!("escala grande chico zoom"))
                .unless(bare, as_is),
            Row::toggle(Toggle::IconSigns, c)
                .words(tr!("signos estilo placa"))
                .unless(raw, tr!("Los originales quedan como son")),
            Row::button(
                tr!("Icono y nombre"),
                tr!("Elegir aplicación"),
                Action::Pick(Pick::App),
            )
            .words(tr!("propio cambiar imagen")),
        ]);
        if t.contrast {
            rows.push(Row::note(
                tr!("Con contraste alto, «Un color» es el que mejor se distingue."),
                1,
            ))
        }
        rows
    }
    fn text_rows(&self, c: &Config) -> Vec<Row> {
        let fonts = [
            ("Windows", "Segoe UI"),
            ("Variable", "Segoe UI Variable Text"),
            (tr!("Técnica"), "Bahnschrift"),
            ("Mono", "Cascadia Mono"),
        ];
        let mut rows = vec![
            choose(tr!("Letra"), "font", &c.font, &fonts).words(tr!("tipografía fuente texto"))
        ];
        rows.extend(knob::SCALE.map(|k| Row::knob(k).words(tr!("escala grande chico zoom"))));
        let density = [
            (tr!("Compacta"), "compact"),
            ("Normal", "normal"),
            (tr!("Amplia"), "wide"),
        ];
        rows.push(
            choose(tr!("Densidad"), "density", &c.density, &density)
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
/// Una lista corta de valores de una clave.
fn choose(
    label: &str,
    key: &'static str,
    now: &str,
    items: &[(&'static str, &'static str)],
) -> Row {
    let items = items
        .iter()
        .map(|(label, v)| (*label, Action::Set(key, v), now == *v))
        .collect();
    Row::new(label, key, Kind::Choice(items))
}
impl Painter<'_> {
    fn thumb(&mut self, id: &str, base: &Config, size: [i32; 2], shape: bool) {
        let k = self.b.w as f32 / self.b_w() as f32;
        let mut c = dressed(base, id, shape);
        // La elegida se muestra como está ahora, con lo que se haya cambiado.
        if id == base.theme {
            c = base.clone()
        }
        // En «Claros» y «Oscuros» se ve esa versión, que es la que se va a poner.
        if let Some(mode) = self
            .p
            .shelf
            .mode()
            .filter(|_| self.p.page == Page::Settings)
        {
            c.mode = mode.into()
        }
        let t = Theme::with(&c, &self.p.wall, c.blur && glass::active());
        let px = size.map(|v| (v as f32 * k).round() as i32);
        let mut icons = Cache::default();
        let canvas = miniature(&c, &t, px, k * size[0] as f32 / 430., None, &mut icons);
        self.p.thumbs.done.insert(id.into(), canvas);
    }
    pub(super) fn gallery(&mut self, x: i32, y: i32, c: &Config) {
        let (b, t) = (self.b, self.t);
        // Mientras se prueba un tema, las miniaturas siguen siendo las de lo guardado.
        let base = self.p.saved.clone().unwrap_or_else(|| c.clone());
        let wide = b.w;
        if self.p.thumbs.of.as_ref().is_none_or(|(c, w, shelf)| {
            *c != base || *w != wide && !self.p.pulled || *shelf != self.p.shelf
        }) {
            self.p.thumbs = Thumbs {
                of: Some((base.clone(), wide, self.p.shelf)),
                ..Default::default()
            }
        }
        let mut flow = Flow::new(x, y + 4, self.l.edge - x, 6);
        let shelves = themes::Shelf::ALL;
        for (r, (shelf, name)) in flow
            .split(34, &[1.; themes::Shelf::ALL.len()])
            .into_iter()
            .zip(shelves)
        {
            let (on, name) = (shelf == self.p.shelf, tr!(name));
            let what = say!("Ver: {name}", "Show: {name}");
            self.named(r, name, &what, Action::Shelf(shelf), on);
            self.option(true, on)
        }
        let y = y + SHELVES;
        let cards = self.p.shelf_cards();
        if cards.is_empty() {
            let area = [x, y + 40, self.l.edge - x, 60];
            let text = tr!("Todavía no tenés temas propios. «Duplicar y editar» hace el primero.");
            if self.shown(y, 140) {
                b.paragraph(text, area, 2, 13, t.muted)
            }
        }
        self.p.thumbs.pending = false;
        let mut room = 2;
        let card = self.l.card(CARD);
        for (i, (id, name)) in cards.into_iter().enumerate() {
            let i = i as i32;
            let [col, row] = self.l.spot(i);
            let (x, y) = (x + col, y + 4 + row * (card[1] + UNDER));
            let area = [x, y, card[0], card[1] + 26];
            if self.shown(y, area[3]) {
                if !self.p.thumbs.done.contains_key(&id) {
                    if room > 0 {
                        room -= 1;
                        self.thumb(&id, &base, card, base.theme_shape)
                    } else {
                        self.p.thumbs.pending = true
                    }
                }
                let whole = [x, y, card[0], card[1]];
                match self.p.thumbs.done.get(&id) {
                    Some(thumb) => b.place(thumb, whole),
                    None => b.rect(x, y, card[0], card[1], 11, self.surface),
                }
                let on = id == base.theme;
                let around = [x - 3, y - 3, card[0] + 6, card[1] + 6];
                if on {
                    b.stroke(around, 15, 2., t.accent)
                } else if self.p.over.is_some_and(|o| o.0 == area) {
                    b.stroke(around, 15, 1., t.soft(0.5))
                }
                b.text(&name, [x, y + card[1] + 3, card[0], 24], 13, t.fg, on, true);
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
        self.b
            .icon(&mut icons, &path, &name, self.l.text + 4, y, 72);
        self.p.icons = icons;
        let x = self.l.text + 100;
        self.button(
            [x, y, 180, 34],
            tr!("Elegir icono…"),
            Action::PickIcon(key.clone()),
            false,
        );
        let own = [&c.icons, &c.names, &c.signs];
        if own.iter().any(|list| list.contains_key(&key)) {
            let plain = Action::PlainApp(key.clone());
            self.button(
                [x + 190, y, 180, 34],
                tr!("Volver al original"),
                plain,
                false,
            )
        }
        let area = [x, y + 40, self.l.edge - x, unit];
        self.input(area, tr!("Nombre"), Field::Name(key.clone()), c, true);
        let y = y + 40 + unit + 20;
        self.wishes(&key, y, c);
        self.b.paragraph(
            tr!("Sirven imágenes PNG, JPG, BMP e ICO. VEIL guarda una copia y no recuerda dónde estaba la original."),
            [self.l.text - 3, y + 222, self.l.edge - self.l.text, 48],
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
            (self.l.text, tr!("Ahora"), c, &before),
            (self.l.text + 260, tr!("Después"), &after, &next),
        ] {
            let y = TOP + 46;
            let shot = miniature(c, t2, px, k * 236. / 500., None, &mut Cache::default());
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
                self.l.text + i / room.max(1) * 260,
                top + i % room.max(1) * 24,
                250,
                24,
            ];
            b.text(line, area, 12, t.muted, false, false)
        }
        let y = self.p.tall - 48;
        self.button(
            [self.l.edge - 330, y, 160, 36],
            tr!("Guardar y usar"),
            Action::AcceptTheme,
            true,
        );
        self.button(
            [self.l.edge - 160, y, 160, 36],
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
        let b = miniature(&c, &t, [200, 125], 0.4, None, &mut Cache::default());
        // Barra arriba y dock abajo: su color, no el del fondo. La luz del material lo aclara.
        let (now, own) = (b.pixel(60, 3), t.bg);
        let far = |i: u32| ((now >> i & 255) as i32 - (own >> i & 255) as i32).abs();
        assert!(
            [0, 8, 16].iter().all(|i| far(*i) < 40),
            "{id} {now:x} {own:x}"
        );
        assert_eq!(b.pixel(0, 0) >> 24, 0);
        assert_ne!(b.pixel(100, 110), b.pixel(20, 60), "{id}");
    }
}
