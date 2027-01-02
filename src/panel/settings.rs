//! Personalización. Cada sección es una lista de filas; una fila sabe qué claves cambia.
use super::desktop::CARD;
use super::{
    backgrounds::{cards_height, films_height, SHOT_HEIGHT},
    *,
};
use crate::{
    catalog::{self, Ready},
    compat::{self, Part as Piece},
    menus::{self, Command},
    modules::{self, Module},
    rules::Part,
    scene::Opt,
    themes,
};
use std::time::Instant;

pub mod section {
    pub const HOME: usize = 0;
    pub const LOOK: usize = 1;
    pub const DOCK: usize = 2;
    pub const BAR: usize = 3;
    pub const ISLAND: usize = 4;
    pub const DESK: usize = 5;
    pub const AGENDA: usize = 6;
    pub const MENUS: usize = 7;
    pub const MEDIA: usize = 8;
    pub const SEARCH: usize = 9;
    pub const KEYS: usize = 10;
    pub const SCREENS: usize = 11;
    pub const CONTROL: usize = 12;
    pub const LINKS: usize = 13;
    pub const PRIVACY: usize = 14;
    pub const ADVANCED: usize = 15;
    pub fn name(i: usize) -> &'static str {
        if i == HOME {
            return crate::lang::pick(NAMES[HOME].0, "Home");
        }
        tr!(NAMES[i].0)
    }
    pub const NAMES: [(&str, &str); 16] = [
        ("Inicio", "\u{e80f}"),
        ("Apariencia", "\u{e790}"),
        ("Dock", "\u{e90e}"),
        ("Barra", "\u{e7f4}"),
        ("Isla", "\u{ec92}"),
        ("Widgets", "\u{e80a}"),
        ("Calendario y clima", "\u{e787}"),
        ("Menús", "\u{e700}"),
        ("Música", "\u{e8d6}"),
        ("Buscador", "\u{e721}"),
        ("Atajos", "\u{e765}"),
        ("Pantallas", "\u{e7f8}"),
        ("Controles", "\u{e9e9}"),
        ("Conexiones", "\u{e71b}"),
        ("Privacidad", "\u{e72e}"),
        ("Avanzado", "\u{e90f}"),
    ];
    /// Para qué sirve cada una, debajo de su nombre.
    pub const ABOUT: [&str; 16] = [
        "Tu escritorio de un vistazo y los caminos más usados",
        "Temas, colores, cristal, iconos y letra",
        "Tamaño, lugar y comportamiento del dock",
        "Forma, módulos y clics de la barra de arriba",
        "Avisos, música, temporizador y tareas en un solo lugar",
        "Lo que vive en el escritorio y la vista de reposo",
        "Tus calendarios, los eventos y el tiempo en tu ciudad",
        "Aspecto, contenido y acciones propias de cada menú",
        "Reproductor, carátula y volumen de cada aplicación",
        "Qué encuentra y dónde busca",
        "Combinaciones de teclas para todo",
        "Qué se muestra en cada monitor",
        "Botones rápidos, silencio y esquinas",
        "Asistente de IA, n8n, ntfy y tus automatizaciones",
        "Qué guarda VEIL y qué sale del equipo",
        "Archivo de configuración, diagnóstico y restablecer",
    ];
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Left,
    Right,
    Middle,
    Wheel,
}
impl Button {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Left, "Clic izquierdo"),
        (Self::Right, "Clic derecho"),
        (Self::Middle, "Clic central"),
        (Self::Wheel, "Rueda"),
    ];
    pub fn field(self, o: &mut modules::Options) -> &mut String {
        match self {
            Self::Left => &mut o.left,
            Self::Right => &mut o.right,
            Self::Middle => &mut o.middle,
            Self::Wheel => &mut o.wheel,
        }
    }
}
/// Qué se está eligiendo en la lista que reemplaza a la sección.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Menu,
    Click(Module, Button),
    Zone,
    /// Aplicación a la que cambiarle el icono o el nombre.
    App,
    /// La opción del widget que se elige de una lista.
    Widget,
    RestScene,
    RestNote,
    /// La aplicación o el destino de una regla.
    Rule(usize),
    /// Acción del catálogo para el dock.
    Extra,
    /// Lo que hace una esquina.
    Corner(usize),
    /// Aplicación que calla a VEIL.
    Quiet,
    /// Modelo del asistente.
    Model,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum View {
    #[default]
    Rows,
    Clicks(Module),
    Pick(Pick),
    /// Antes y después de un tema que se está por importar.
    Incoming,
    /// Icono y nombre de una aplicación, según `Panel::apps`.
    App(usize),
    /// Opciones de `Panel::widget`.
    Widget,
    Rule(usize),
    /// Una automatización.
    Flow(usize),
    About,
    /// Editor de colores del tema en uso.
    Palette,
    /// Un calendario, según su lugar en la lista.
    Calendar(usize),
}
/// Lo que se puede escribir a mano.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Bar,
    Accent,
    Border,
    Light,
    Dark,
    /// Horario de «No molestar» de la isla.
    IslandFrom,
    IslandTo,
    Profile,
    /// Nombre propio de una aplicación.
    Name(String),
    /// Color de su placa, y el de todas.
    Mark(String),
    IconColor,
    /// En el editor de colores: el nombre del tema y uno de sus colores.
    Title,
    Tint(themes::Role, bool),
    /// Programa cuyas copias no se guardan.
    Skip,
    Size(Knob),
    /// Hora de un momento del día para el fondo.
    Hour(usize),
    /// Texto o color de una escena, con el que trae de fábrica.
    Option {
        scene: String,
        id: String,
        usual: String,
        color: bool,
    },
    /// Nombre de un espacio de trabajo.
    Space(usize),
    Rule(usize, Part),
    /// Nombre de un calendario.
    Calendar(String),
    /// Dirección de un calendario al que suscribirse. Nunca llega a config.toml.
    Feed,
    /// Texto, fecha o color de un widget.
    Widget {
        widget: String,
        id: String,
    },
    /// Ciudad de la que se muestra el clima.
    Place,
    /// Algo de Conexiones.
    Link(Slot),
    /// Una clave, por su nombre en el almacén de Windows. Nunca pasa por la configuración.
    Key(String),
}
/// Un widget puesto y una de sus opciones.
fn widget_option(c: &Config, widget: &str, id: &str) -> Option<(usize, Opt)> {
    let i = c.desk.iter().position(|s| s.id == widget)?;
    let mut all = crate::desk::options(&c.desk[i].kind).into_iter();
    all.find(|o| o.id == id).map(|o| (i, o))
}
impl Field {
    pub fn read(&self, c: &Config) -> String {
        match self {
            Self::Bar => c.bar_text.clone(),
            Self::Place => c.weather.place.clone(),
            Self::Accent => c.seed.clone(),
            Self::Border if themes::hex(&c.border_color).is_some() => c.border_color.clone(),
            Self::Border => "#".into(),
            Self::Light => c.light_from.clone(),
            Self::Dark => c.dark_from.clone(),
            Self::IslandFrom => c.island.from.clone(),
            Self::IslandTo => c.island.to.clone(),
            Self::Profile | Self::Skip | Self::Feed | Self::Key(_) => String::new(),
            Self::Calendar(id) => {
                let own = c.agenda.calendars.iter().find(|d| d.id == *id);
                own.map(|d| d.name.clone()).unwrap_or_default()
            }
            Self::Link(slot) => slot.read(c),
            Self::Rule(i, part) => c
                .rules
                .get(*i)
                .map(|r| match part {
                    Part::Name => r.name.clone(),
                    Part::Value => r.value.clone(),
                    Part::Target => r.target.clone(),
                })
                .unwrap_or_default(),
            Self::Space(i) => c.spaces.get(*i).map(|s| s.name.clone()).unwrap_or_default(),
            Self::Name(key) => c.names.get(key).cloned().unwrap_or_default(),
            Self::Mark(key) => {
                let mark = c.signs.get(key).and_then(|v| crate::plates::Mark::read(v));
                mark.and_then(|m| m.color).map_or("#".into(), themes::text)
            }
            Self::IconColor if c.icon_color.starts_with('#') => c.icon_color.clone(),
            Self::IconColor => "#".into(),
            Self::Title => themes::title(&c.theme),
            Self::Tint(role, dark) => themes::find(&c.theme)
                .and_then(|f| f.role(*dark, *role))
                .map_or("#".into(), themes::text),
            Self::Size(k) => k.text(c),
            Self::Hour(i) => c
                .wallpapers
                .times
                .get(*i)
                .map_or(String::new(), |m| m.at.clone()),
            Self::Option {
                scene, id, usual, ..
            } => {
                let own = c.scenes.options.get(scene).and_then(|m| m.get(id));
                own.and_then(toml::Value::as_str).unwrap_or(usual).into()
            }
            Self::Widget { widget, id } => {
                let found = widget_option(c, widget, id);
                let now = found.map(|(i, o)| c.desk[i].value(&o));
                now.and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default()
            }
        }
    }
    pub fn write(&self, text: &str, c: &mut Config) -> Result<(), &'static str> {
        let text = text.trim();
        let color = || {
            let own = format!("#{}", text.trim_start_matches('#').to_lowercase());
            themes::hex(&own)
                .map(|_| own)
                .ok_or(tr!("Escribí un color como #8fd6a8"))
        };
        let hour = || {
            // «7:30» se entiende igual que «07:30».
            let short = text.find(':') == Some(1);
            let text = format!("{}{text}", if short { "0" } else { "" });
            let at = crate::ambient::minutes(&text).ok_or(tr!("Escribí una hora como 19:30"))?;
            Ok(crate::ambient::clock(at))
        };
        match self {
            Self::Bar => c.bar_text = text.into(),
            Self::Accent => {
                c.seed = color()?;
                if c.theme.is_empty() {
                    c.wallpaper = false
                } else {
                    c.accent_from = "manual".into()
                }
            }
            Self::Border => c.border_color = color()?,
            Self::Light => c.light_from = hour()?,
            Self::Dark => c.dark_from = hour()?,
            Self::IslandFrom => c.island.from = hour()?,
            Self::IslandTo => c.island.to = hour()?,
            Self::IconColor => c.icon_color = color()?,
            Self::Mark(key) => {
                let mark = c.signs.get(key).and_then(|v| crate::plates::Mark::read(v));
                let color = themes::hex(&color()?);
                let next = super::Wish::Color(color).apply(mark.unwrap_or_default());
                c.signs.insert(key.clone(), next.text());
            }
            // Van al archivo del tema: los guarda el editor.
            Self::Profile
            | Self::Title
            | Self::Tint(..)
            | Self::Feed
            | Self::Calendar(_)
            | Self::Key(_) => {}
            Self::Link(slot) => slot.write(text, c)?,
            Self::Rule(i, part) => {
                if let Some(r) = c.rules.get_mut(*i) {
                    match part {
                        Part::Name if text.trim().is_empty() => {}
                        Part::Name => r.name = text.trim().chars().take(40).collect(),
                        Part::Value => {
                            let hour = |t: &str| crate::ambient::minutes(t.trim()).is_some();
                            if r.when == "hours" && !text.split('-').all(hour) {
                                return Err(tr!("Escribí 22:00 o 22:00-07:00"));
                            }
                            r.value = text.trim().into()
                        }
                        Part::Target => r.target = text.trim().into(),
                    }
                }
            }
            Self::Space(i) => {
                let text: String = text.trim().chars().take(40).collect();
                if let Some(s) = c.spaces.get_mut(*i).filter(|_| !text.is_empty()) {
                    s.name = text
                }
            }
            Self::Skip => {
                let known = |a: &String| a.eq_ignore_ascii_case(text);
                if !text.is_empty() && !c.search.skip_apps.iter().any(known) {
                    c.search.skip_apps.push(text.into())
                }
            }
            Self::Name(key) if text.is_empty() => {
                c.names.remove(key);
            }
            Self::Name(key) => {
                c.names.insert(key.clone(), text.into());
            }
            Self::Size(k) => k.set(c, k.read(text).ok_or(tr!("Escribí un número"))?),
            Self::Hour(i) => {
                let at = hour()?;
                if let Some(m) = c.wallpapers.times.get_mut(*i) {
                    m.at = at
                }
            }
            Self::Option {
                scene,
                id,
                color: tint,
                ..
            } => {
                let text = if *tint { color()? } else { text.into() };
                let own = c.scenes.options.entry(scene.clone()).or_default();
                own.insert(id.clone(), text.into());
            }
            Self::Widget { widget, id } => {
                if let Some((i, o)) = widget_option(c, widget, id) {
                    let date = o.kind == "date" && !text.is_empty();
                    if date && crate::desk::day(text).is_none() {
                        return Err(tr!("Escribí una fecha como 2027-01-31"));
                    }
                    c.desk[i].put(&o, &text.into())
                }
            }
            // Se elige de una lista: ver `Ui::find_place`.
            Self::Place => {}
        }
        Ok(())
    }
    /// Letras que entran.
    fn most(&self) -> usize {
        match self {
            Self::Link(slot) => slot.most(),
            Self::Key(_) | Self::Feed => 2000,
            _ => 60,
        }
    }
}
pub(super) type Options = Vec<(&'static str, Action, bool)>;
pub(super) enum Kind {
    Title,
    Note(i32),
    Knob(Knob),
    Switch(Action, bool),
    /// Algo de Windows sin garantía: su interruptor, cómo está y si preocupa.
    Part(Action, bool, &'static str, bool),
    Choice(Options),
    Grid(Options),
    /// Los widgets de un grupo, para agregar.
    Widgets(crate::desk::Group),
    /// El widget que se está mirando, dibujado.
    Portrait,
    Colors,
    /// Muestras de color sin nombre, como las del fondo de pantalla.
    Shades(Vec<u32>),
    Gallery,
    /// Una lista que se elige por su muestra.
    Tiles(style::Tiles),
    Button(String, Action),
    /// Botón principal y otro más chico al lado.
    Pair(String, Action, String, Action),
    Wide(Action),
    Key(&'static str),
    Module(Module, bool),
    Row(usize, Box<menus::Item>, bool),
    Input(Field),
    /// Como `Choice`, con nombres que no se conocen de antemano. Con más de cuatro, en varias filas.
    Names(Vec<(String, Action, bool)>),
    /// Accesos con icono, nombre y detalle, de a tres.
    Doors(Vec<Door>),
    /// El escritorio en miniatura, como está ahora.
    Hero,
    /// Galerías y vistas grandes de Fondos.
    Images(usize),
    Scenes,
    Shot,
    Poster,
    /// Lo que se está viendo en Videos, y su galería.
    Reel,
    Films(usize),
    Moment(usize),
    /// Un calendario: su color, si se ve, cómo está y si preocupa.
    Calendar {
        id: String,
        color: u32,
        on: bool,
        now: String,
        bad: bool,
    },
    /// Colores con nombre.
    Paints(Vec<(u32, &'static str, Action, bool)>),
    /// Opción de una escena o de un widget: su lugar, cómo es y cuánto vale.
    Range(usize, Box<Opt>, f64),
    /// Cómo anda una conexión.
    State(crate::hooks::Mood),
    /// Icono de una automatización.
    Glyphs(usize),
    /// Una voz: cuál de la lista, si es la elegida y si está diciendo su ejemplo.
    Tone {
        i: usize,
        on: bool,
        trying: bool,
    },
}
pub(super) struct Door {
    pub(super) icon: &'static str,
    pub(super) title: &'static str,
    pub(super) detail: String,
    pub(super) action: Action,
}
pub(super) struct Row {
    pub(super) label: String,
    pub(super) keys: Vec<&'static str>,
    pub(super) words: &'static str,
    kind: Kind,
    /// Por qué ahora no tiene efecto.
    why: Option<&'static str>,
    /// Pestaña de su sección. Sin ninguna, va en todas.
    tab: Option<usize>,
}
impl Row {
    pub(super) fn new(label: &str, key: &'static str, kind: Kind) -> Self {
        Self {
            label: label.into(),
            keys: if key.is_empty() { vec![] } else { vec![key] },
            words: "",
            kind,
            why: None,
            tab: None,
        }
    }
    pub(super) fn at(mut self, tab: usize) -> Self {
        self.tab = Some(tab);
        self
    }
    pub(super) fn title(label: &str) -> Self {
        Self::new(label, "", Kind::Title)
    }
    pub(super) fn note(label: &str, lines: i32) -> Self {
        Self::new(label, "", Kind::Note(lines))
    }
    pub(super) fn knob(k: Knob) -> Self {
        Self::new(k.label(), k.key(), Kind::Knob(k))
    }
    pub(super) fn toggle(t: Toggle, c: &Config) -> Self {
        Self::new(
            t.label(),
            t.key(),
            Kind::Switch(Action::Toggle(t), t.get(c)),
        )
    }
    pub(super) fn button(label: &str, text: &str, a: Action) -> Self {
        Self::new(label, "", Kind::Button(text.into(), a))
    }
    pub(super) fn pair(label: &str, main: (&str, Action), other: (&str, Action)) -> Self {
        let kind = Kind::Pair(main.0.into(), main.1, other.0.into(), other.1);
        Self::new(label, "", kind)
    }
    pub(super) fn words(mut self, words: &'static str) -> Self {
        self.words = tr!(words);
        self
    }
    pub(super) fn with(mut self, key: &'static str) -> Self {
        self.keys = vec![key];
        self
    }
    pub(super) fn unless(mut self, blocked: bool, why: &'static str) -> Self {
        if blocked && self.why.is_none() {
            self.why = Some(why)
        }
        self
    }
    fn height(&self, unit: i32, menu: i32, gallery: i32, scenes: usize, l: Lay) -> i32 {
        match &self.kind {
            // Tapadas por contraste alto alcanza con una línea que diga por qué.
            Kind::Tiles(_) if self.why.is_some() => unit,
            Kind::Tiles(kind) => kind.height(),
            Kind::Title => 40,
            Kind::Doors(items) => (items.len() as i32 + 2) / 3 * (DOOR + 8) + 2,
            Kind::Hero => HERO + 14,
            Kind::Widgets(group) => 28 + group.kinds().len().div_ceil(l.shelf()) as i32 * CARD,
            Kind::Portrait => 212,
            Kind::Note(lines) => 19 * lines + 9,
            Kind::State(_) => match super::links::state_lines(&self.label) {
                1 => unit.max(30),
                n => 19 * n + 12,
            },
            Kind::Glyphs(_) => 82,
            Kind::Grid(items) => (items.len() as i32 + 3) / 4 * (unit + 4),
            Kind::Colors | Kind::Shades(_) | Kind::Paints(_) => unit.max(42),
            Kind::Gallery => gallery,
            Kind::Images(n) => cards_height(*n, l),
            Kind::Scenes => cards_height(scenes, l),
            Kind::Films(n) => films_height(*n, l),
            Kind::Shot | Kind::Poster | Kind::Reel => SHOT_HEIGHT,
            Kind::Names(items) if items.len() > 4 => {
                (items.len() as i32 + 2) / 3 * (unit.max(32) + 4) + 4
            }
            // Uno de más: van pegadas y la fila que sigue puede necesitarlo.
            Kind::Row(..) => menu.max(32) + 1,
            Kind::Wide(Action::DefaultSection) => unit + APART,
            _ => unit + if unit < 34 { 2 } else { 6 },
        }
    }
    fn actions(&self) -> Vec<Action> {
        match &self.kind {
            Kind::Knob(k) => vec![Action::Step(*k, 1)],
            Kind::Switch(a, _) | Kind::Part(a, ..) | Kind::Button(_, a) | Kind::Wide(a) => {
                vec![a.clone()]
            }
            Kind::Choice(v) | Kind::Grid(v) => v.iter().map(|o| o.1.clone()).collect(),
            Kind::Pair(_, a, _, b) => vec![a.clone(), b.clone()],
            _ => vec![],
        }
    }
    /// Va dentro de una tarjeta con las filas vecinas. Las galerías y las listas van sueltas.
    fn carded(&self) -> bool {
        !matches!(
            self.kind,
            Kind::Title
                | Kind::Note(_)
                | Kind::Wide(_)
                | Kind::Grid(_)
                | Kind::Row(..)
                | Kind::Widgets(_)
                | Kind::Gallery
                | Kind::Images(_)
                | Kind::Scenes
                | Kind::Shot
                | Kind::Poster
                | Kind::Doors(_)
                | Kind::Hero
                | Kind::Tiles(_)
        )
    }
    /// Se puede encontrar desde el buscador.
    fn listed(&self) -> bool {
        !matches!(
            self.kind,
            Kind::Title
                | Kind::Note(_)
                | Kind::Row(..)
                | Kind::Wide(_)
                | Kind::Doors(_)
                | Kind::Hero
                | Kind::Calendar { .. }
                | Kind::State(_)
                | Kind::Tone { .. }
        )
    }
}
/// Un interruptor. Con contraste alto, apagado es solo contorno: la perilla y el fondo comparten
/// color.
pub(super) fn pill(b: &Canvas, t: &Theme, x: i32, y: i32, on: bool) {
    if !on && t.contrast {
        b.stroke([x, y, 38, 22], 11, 1.5, t.fg)
    } else {
        b.rect(x, y, 38, 22, 11, if on { t.accent } else { t.edge })
    }
    let knob = if on { t.bg } else { t.fg };
    b.rect(x + 3 + if on { 16 } else { 0 }, y + 3, 16, 16, 8, knob)
}
/// Si este color es el acento elegido a mano.
fn own_accent(c: &Config, color: &str) -> bool {
    let manual = if c.theme.is_empty() {
        !c.wallpaper
    } else {
        c.accent_from == "manual"
    };
    manual && c.seed.eq_ignore_ascii_case(color)
}
const COLORS: [&str; 5] = ["#b29cff", "#6da5ff", "#46c8af", "#ff8379", "#ffc257"];
const LISTS: [&str; 4] = ["bar_left", "bar_center", "bar_right", "modules"];
pub(super) const TOP: i32 = 54;
/// El menor alto con el que entra todo lo que no se desplaza, como el editor de colores.
pub(super) const SHORTEST: i32 = 560;
/// Aire antes de restablecer, para no tocarlo de paso.
const APART: i32 = 10;
/// Alto de un acceso de Inicio y medida de la vista previa.
const DOOR: i32 = 62;
/// Alto de la vista previa de Inicio.
pub(super) const HERO: i32 = 236;
/// Alto de un botón de atajo.
const KEY: i32 = 34;
/// Lo que el encabezado de la sección le quita a la lista.
const BANNER: i32 = 58;

impl Panel {
    /// Alto de la parte que se desplaza.
    pub(super) fn room(&self) -> i32 {
        self.tall - 110
    }
    fn rows(&self, section: usize, c: &Config, t: &Theme) -> Vec<Row> {
        use Action::{Preference, Set};
        let choice = |label: &str, key, items: Options| Row::new(label, key, Kind::Choice(items));
        let set = |key: &'static str, now: &str, items: &[(&'static str, &'static str)]| {
            items
                .iter()
                .map(|(label, v)| (*label, Set(key, v), now == *v))
                .collect::<Options>()
        };
        let isolated = crate::paths::isolated();
        let trial = tr!("No disponible en la prueba");
        let mut rows = match section {
            section::HOME => self.home_rows(c),
            section::LOOK => self.look_rows(c, t),
            section::DOCK => {
                let ends = if crate::dock::Edge::of(c).tall() {
                    [
                        crate::lang::pick("Arriba", "Top"),
                        crate::lang::pick("Abajo", "Bottom"),
                    ]
                } else {
                    [tr!("Izquierda"), tr!("Derecha")]
                };
                let align = [
                    (ends[0], "left"),
                    (tr!("Centro"), "center"),
                    (ends[1], "right"),
                ];
                let align = align
                    .into_iter()
                    .map(|(l, v)| (l, Action::Align(v), c.alignment == v))
                    .collect();
                let quick = [
                    ("Mini", 28),
                    ("Normal", 39),
                    (tr!("Grande"), 52),
                    (tr!("Enorme"), 68),
                ];
                let quick = quick
                    .map(|(l, size)| (l, Action::Preset(size), c.size == size))
                    .to_vec();
                let mut rows = vec![
                    Row::title(tr!("Medidas")),
                    Row::new(tr!("Tamaños rápidos"), "", Kind::Choice(quick)),
                ];
                if let Some((n, size)) = self.squeezed {
                    rows.push(Row::note(
                        &say!("Con {n} iconos no entran más grandes que {size}. Quitá del dock los que no uses y crecen solos.", "With {n} icons, {size} is as large as they can be. Remove the ones you don’t use from the dock and they grow by themselves."),
                        2,
                    ))
                }
                rows.push(Row::toggle(Toggle::Link, c).words(tr!("proporción medidas juntas")));
                rows.extend(knob::DOCK.map(|k| {
                    Row::knob(k).unless(
                        k == Knob::Opacity && t.glass,
                        tr!("Con el cristal manda el tinte"),
                    )
                }));
                rows.push(Row::title(tr!("Lugar")));
                let mut edges = vec![
                    (crate::lang::pick("Abajo", "Bottom"), "bottom"),
                    (tr!("Izquierda"), "left"),
                    (tr!("Derecha"), "right"),
                ];
                // Arriba está la barra: solo se ofrece cuando no hay ninguna.
                if !c.bar || c.dock_edge == "top" {
                    edges.push((crate::lang::pick("Arriba", "Top"), "top"))
                }
                let edges = set("dock_edge", &c.dock_edge, &edges);
                let air = [(tr!("Pegado"), 0), (tr!("Separado"), 10)]
                    .map(|(l, v)| (l, Action::Margin(v), c.margin == v))
                    .to_vec();
                rows.push(
                    choice(tr!("Borde de la pantalla"), "dock_edge", edges)
                        .words(tr!("posición lado vertical")),
                );
                rows.push(
                    Row::new(tr!("Contra el borde"), "", Kind::Choice(air))
                        .words(tr!("espacio abajo hueco distancia pegado flotante")),
                );
                rows.push(
                    choice(tr!("Alineación"), "alignment", align).words(tr!("posición lado")),
                );
                rows.push(
                    Row::toggle(Toggle::DockReserve, c)
                        .words(tr!("maximizadas espacio lugar"))
                        .unless(isolated, trial)
                        .unless(c.auto_hide, tr!("Se oculta solo: no hace falta")),
                );
                rows.push(Row::title(tr!("Iconos")));
                let style = crate::plates::STYLES.iter().find(|s| s.0 == c.icon_style);
                rows.push(
                    Row::button(
                        tr!("Estilo, forma y color"),
                        style.map_or(tr!("Elegir"), |s| tr!(s.1)),
                        Action::Tab(style::tab::ICONS),
                    )
                    .words(tr!("placa dibujos aspecto")),
                );
                rows.push(Row::title(tr!("Carpetas, Papelera y accesos")));
                let new = crate::extras::NEW;
                let new =
                    new.map(|(title, _, what)| (tr!(title).into(), Action::Extra(what), false));
                rows.push(
                    Row::new(tr!("Agregar al dock"), "", Kind::Names(new.into()))
                        .words(tr!("descargas separador acción carpeta papelera")),
                );
                for e in c.pinned.iter().filter_map(|p| crate::extras::entry(p)) {
                    let drop = Action::Extra(crate::extras::Do::Drop(e.path));
                    rows.push(Row::button(&e.name, tr!("Quitar"), drop))
                }
                rows.push(Row::title(tr!("Comportamiento")));
                rows.push(Row::toggle(Toggle::Hide, c).words(tr!("esconder automático")));
                rows.push(Row::toggle(Toggle::Group, c));
                rows.push(Row::toggle(Toggle::Clock, c).words("hora"));
                rows.push(Row::toggle(Toggle::Touch, c).words(tr!("dedo grande")));
                rows.push(Row::toggle(Toggle::Sync, c).words(tr!("fijados aplicaciones")));
                rows
            }
            section::BAR => {
                let shape = [
                    (tr!("Curva"), "curve"),
                    (tr!("Flotante"), "float"),
                    (tr!("Recta"), "flat"),
                ];
                let shape = shape
                    .into_iter()
                    .map(|(l, v)| (l, Action::Shape(v), c.bar_shape == v))
                    .collect();
                let mut rows = vec![
                    Row::toggle(Toggle::Bar, c).words(tr!("mostrar ocultar")),
                    choice(tr!("Forma"), "bar_shape", shape),
                ];
                rows.extend(knob::BAR.map(|k| {
                    Row::knob(k).unless(
                        k == Knob::BarCurve && c.bar_shape == "flat",
                        tr!("La forma recta no tiene curva"),
                    )
                }));
                rows.push(Row::toggle(Toggle::Reserve, c).unless(isolated, trial));
                rows.push(Row::toggle(Toggle::Taskbar, c).unless(isolated, trial));
                rows.push(
                    Row::new(
                        tr!("Que Windows la oculte sola"),
                        "",
                        Kind::Switch(Action::Windows(compat::Do::AutoHide), self.compat.auto),
                    )
                    .words(tr!("autoocultar barra tareas"))
                    .unless(isolated, trial)
                    .unless(c.replace_taskbar, tr!("VEIL ya la oculta")),
                );
                rows.push(Row::button(
                    tr!("Barra de Windows"),
                    tr!("Volver a mostrarla"),
                    Action::ShowTaskbar,
                ));
                let mut modules = Row::title(tr!("Módulos"));
                modules.keys = LISTS.to_vec();
                rows.push(modules);
                rows.push(
                    Row::button(tr!("Orden y lugar"), tr!("Editar barra"), Action::EditBar)
                        .words(tr!("mover arrastrar módulos zonas")),
                );
                let lists = modules::lists(c, "");
                rows.extend(modules::all().map(|m| {
                    let on = lists.iter().flatten().any(|id| id == m.id());
                    Row::new(m.name(), "", Kind::Module(m, on))
                        .words(tr!("módulo clic icono texto"))
                }));
                rows.push(Row::title(tr!("Contenido")));
                rows.push(Row::toggle(Toggle::Date, c));
                rows.push(Row::toggle(Toggle::Seconds, c));
                rows.push(Row::toggle(Toggle::Clock12, c).words("am pm 24"));
                let zone = match crate::system::zone_time(&c.second_zone) {
                    Some(_) => crate::zones::label(&c.second_zone),
                    None => tr!("Elegir").into(),
                };
                let mut zone =
                    Row::button(tr!("Segunda zona horaria"), &zone, Action::Pick(Pick::Zone));
                zone.keys = vec!["second_zone"];
                rows.push(zone.words(tr!("país ciudad utc")));
                rows.push(Row::new(
                    tr!("Texto fijo"),
                    "bar_text",
                    Kind::Input(Field::Bar),
                ));
                rows.push(choice(
                    tr!("Idioma"),
                    "bar_language",
                    set(
                        "bar_language",
                        &c.bar_language,
                        &[(tr!("Si hay varios"), "auto"), (tr!("Siempre"), "always")],
                    ),
                ));
                rows.push(choice(
                    tr!("Batería"),
                    "bar_battery",
                    set(
                        "bar_battery",
                        &c.bar_battery,
                        &[(tr!("Si tiene"), "auto"), (tr!("Siempre"), "always")],
                    ),
                ));
                rows
            }
            section::MENUS => {
                let (kind, name) = menus::KINDS[self.menu.min(menus::KINDS.len() - 1)];
                let name = tr!(name);
                let kinds = menus::KINDS
                    .iter()
                    .enumerate()
                    .map(|(i, k)| (tr!(k.1), Action::MenuKind(i), k.0 == kind))
                    .collect();
                let mut rows = vec![
                    choice(
                        tr!("Densidad"),
                        "menus.density",
                        set(
                            "menus.density",
                            &c.menus.density,
                            &[
                                (tr!("Compacta"), "compact"),
                                ("Normal", "normal"),
                                (tr!("Amplia"), "wide"),
                            ],
                        ),
                    )
                    .unless(c.touch, tr!("Manda el tamaño táctil"))
                    .words(tr!("filas alto espacio")),
                    choice(
                        tr!("Fila señalada"),
                        "menus.mark",
                        set(
                            "menus.mark",
                            &c.menus.mark,
                            &[
                                (tr!("Suave"), "soft"),
                                (tr!("Con acento"), "accent"),
                                (tr!("Con una línea"), "line"),
                            ],
                        ),
                    )
                    .words(tr!("realce resaltado color")),
                    Row::toggle(Toggle::MenuHead, c),
                    Row::toggle(Toggle::MenuQuick, c),
                    Row::toggle(Toggle::MenuIcons, c),
                    Row::toggle(Toggle::MenuTint, c)
                        .unless(!c.menus.icons, tr!("Encendé los iconos")),
                    Row::toggle(Toggle::MenuHints, c),
                    Row::knob(Knob::MenuDelay),
                    Row::knob(Knob::MenuRadius),
                    Row::toggle(Toggle::Recent, c).words("documentos"),
                    Row::title(tr!("Contenido de cada menú")),
                    Row::new(tr!("Menú"), "", Kind::Grid(kinds)).words(tr!("clic derecho")),
                ];
                let mut title = Row::title(&say!(
                    "{name}: pulsá para ocultar, arrastrá para mover",
                    "{name}: press to hide, drag to move"
                ));
                title.keys = vec![menus::KEYS[self.menu.min(menus::KEYS.len() - 1)]];
                rows.push(title);
                let mut items = menus::editable(kind, c);
                if let Some((from, to)) = self.moving {
                    if from < items.len() && to < items.len() {
                        let row = items.remove(from);
                        items.insert(to, row)
                    }
                }
                rows.extend(items.into_iter().enumerate().map(|(i, (item, on))| {
                    let title = item.title.clone();
                    Row::new(&title, "", Kind::Row(i, Box::new(item), on))
                }));
                for (i, custom) in c.menus.custom.iter().enumerate() {
                    if custom.menu == kind {
                        rows.push(Row::button(&custom.title, tr!("Quitar"), Action::Forget(i)))
                    }
                }
                rows.push(Row::button(
                    tr!("Acción propia"),
                    tr!("Agregar"),
                    Action::Pick(Pick::Menu),
                ));
                rows
            }
            section::MEDIA => {
                let when = [
                    (tr!("Automático"), "auto"),
                    (tr!("Siempre"), "always"),
                    (tr!("Nunca"), "never"),
                ];
                let when = when
                    .into_iter()
                    .map(|(l, v)| (l, Preference(v), c.bar_media == v))
                    .collect();
                let mut rows = vec![
                    choice(tr!("Mostrar en la barra"), "bar_media", when),
                    Row::knob(Knob::MediaRest)
                        .unless(c.bar_media != "auto", tr!("Solo con Mostrar automático")),
                    Row::knob(Knob::MediaTitle),
                    Row::toggle(Toggle::Accent, c).words(tr!("carátula color")),
                    Row::title(tr!("Aplicaciones que no se muestran")),
                ];
                if c.media_ignore.is_empty() {
                    rows.push(Row::note(
                        tr!("Ninguna. Se agregan desde el menú de la música, con «No mostrar»."),
                        1,
                    ))
                }
                rows.extend(c.media_ignore.iter().enumerate().map(|(i, app)| {
                    Row::button(
                        &crate::shell::stem(app),
                        tr!("Volver a mostrar"),
                        Action::Unignore(i),
                    )
                }));
                rows
            }
            section::SEARCH => self.search_rows(c),
            section::ISLAND => self.island_rows(c, t),
            section::DESK => self.desk_rows(c),
            section::AGENDA => {
                let mut rows = self.agenda_rows(c);
                rows.extend(self.weather_rows(c));
                rows
            }
            section::LINKS => self.link_rows(c),
            section::CONTROL => self.control_rows(c),
            section::PRIVACY => self.privacy_rows(c),
            section::KEYS => {
                let help = self.help_keys;
                let mut rows = vec![Row::new(
                    if help {
                        tr!("Editar atajos")
                    } else {
                        tr!("Ver atajos vigentes")
                    },
                    "",
                    Kind::Wide(Action::Shortcuts),
                )];
                let mut title = Row::title(tr!("Acciones"));
                title.keys = vec!["hotkeys"];
                rows.push(title);
                rows.extend(
                    catalog::all()
                        .into_iter()
                        .filter(|item| !help || self.active_keys.contains_key(item.id))
                        .filter(|item| !item.vacant())
                        .map(|item| {
                            Row::new(&item.name(), "", Kind::Key(item.id)).words(item.words)
                        }),
                );
                if help && self.active_keys.is_empty() {
                    rows.push(Row::note(tr!("Ningún atajo está activo ahora."), 1))
                }
                rows
            }
            section::SCREENS => {
                let mut rows = vec![];
                let names = ["1", "2", "3", "4", "5", "6"];
                let list = names
                    .into_iter()
                    .take(self.screens.len())
                    .enumerate()
                    .map(|(i, n)| (n, Action::Monitor(i), c.monitor == i))
                    .collect();
                rows.push(
                    choice(tr!("Dock en la pantalla"), "monitor", list)
                        .unless(self.screens.len() < 2, tr!("Hay una sola pantalla")),
                );
                rows.push(
                    Row::toggle(Toggle::Displays, c)
                        .words(tr!("monitores barra"))
                        .unless(!c.bar, tr!("La barra está apagada")),
                );
                rows.push(Row::title(tr!(
                    "Módulos propios en la barra de cada pantalla"
                )));
                let own = |key: &str| c.screens.iter().any(|s| s.id == key);
                rows.extend(self.screens.iter().map(|(key, name)| {
                    let kind = Kind::Switch(Action::OwnBar(key.clone()), own(key));
                    Row::new(name, "", kind).words(tr!("monitor módulos"))
                }));
                for s in &c.screens {
                    if !self.screens.iter().any(|(key, _)| *key == s.id) {
                        rows.push(Row::button(
                            tr!("Pantalla desconectada"),
                            tr!("Olvidar"),
                            Action::OwnBar(s.id.clone()),
                        ))
                    }
                }
                rows.push(Row::note(
                    tr!("Sin módulos propios, cada pantalla usa los de la sección Barra. Para cambiarlos, abrí el menú de esa barra y elegí Editar barra."),
                    2,
                ));
                rows
            }
            _ => {
                let login = Action::Welcome(crate::welcome::Do::Login(!self.login));
                let mut rows = vec![Row::toggle(Toggle::Updates, c)
                    .words(tr!("actualización automática versión nueva descargar"))];
                rows.extend(self.update_rows());
                rows.extend([
                    Row::toggle(Toggle::Widgets, c),
                    Row::new(tr!("Abrir VEIL con Windows"), "", Kind::Switch(login, self.login))
                        .words(tr!("inicio arranque automático encender"))
                        .unless(crate::paths::isolated(), tr!("No disponible en la prueba")),
                    Row::button(
                        tr!("Bienvenida"),
                        tr!("Volver a verla"),
                        Action::Welcome(crate::welcome::Do::Again),
                    )
                    .words(tr!("primeros pasos tutorial empezar")),
                    Row::button(tr!("Acerca de VEIL"), tr!("Ver"), Action::About)
                        .words(tr!("versión novedades ayuda licencias créditos qué cambió")),
                    Row::button(tr!("Archivo de configuración"), tr!("Abrir"), Action::Edit).words("toml"),
                    Row::button(tr!("Diagnóstico"), tr!("Revisar y copiar"), Action::Diagnostic)
                        .words(tr!("versión error")),
                    Row::button(tr!("Medidas originales"), tr!("Restablecer"), Action::Reset),
                    Row::button("VEIL", tr!("Salir"), Action::Exit).words("cerrar"),
                    Row::note(
                        tr!("El diagnóstico incluye la versión de Windows, las pantallas y opciones de VEIL. Podés revisarlo antes de copiarlo."),
                        2,
                    ),
                ]);
                rows.extend(self.windows_rows(c));
                if crate::recovery::safe() {
                    rows.push(Row::note(
                        tr!("Modo seguro · reiniciá VEIL para guardar cambios"),
                        1,
                    ))
                }
                rows
            }
        };
        // Restablecer la privacidad volvería a encenderlo todo.
        if section != section::PRIVACY && rows.iter().any(|r| !r.keys.is_empty()) {
            rows.push(Row::new(
                tr!("Restablecer esta sección"),
                "",
                Kind::Wide(Action::DefaultSection),
            ))
        }
        rows
    }
    fn privacy_rows(&self, c: &Config) -> Vec<Row> {
        use crate::privacy::{Do, Wipe, SOURCES};
        let mut rows = vec![Row::title(tr!("Qué puede leer VEIL"))];
        rows.extend(SOURCES.map(|(toggle, name, place)| {
            let kind = Kind::Part(Action::Toggle(toggle), toggle.get(c), tr!(place), false);
            Row::new(tr!(name), toggle.key(), kind).words(tr!("privacidad datos leer"))
        }));
        rows.push(Row::button(
            tr!("Todo a la vez"),
            tr!("Apagar todo"),
            Action::Privacy(Do::Nothing),
        ));
        rows.push(Row::note(
            tr!("VEIL no tiene cuenta ni mide cómo lo usás. Solo se conecta a internet si encendés algo que lo necesita: el clima, un calendario suscrito o una de las Conexiones. Lo que buscás en la web lo abre tu navegador."),
            2,
        ));
        rows.push(Row::title(tr!("Lo que VEIL anotó")));
        let row = match self.wipe {
            Wipe::No => Row::button(
                tr!("Historial y notas"),
                tr!("Borrar datos…"),
                Action::Privacy(Do::Ask),
            ),
            Wipe::Ask => Row::new(
                tr!("¿También notas y claves?"),
                "",
                Kind::Pair(
                    tr!("Sí, borrar todo").into(),
                    Action::Privacy(Do::Wipe),
                    tr!("No").into(),
                    Action::Privacy(Do::Keep),
                ),
            ),
            Wipe::Busy => Row::button(
                tr!("Historial y notas"),
                tr!("Borrando…"),
                Action::Privacy(Do::Keep),
            )
            .unless(true, tr!("Borrando…")),
        };
        rows.push(row.words(tr!("privacidad eliminar limpiar")));
        rows.push(Row::note(
            tr!("Borra historial, notas, tareas, copias, registros y las claves de las Conexiones. No se puede deshacer. Quedan tus ajustes, temas, perfiles, iconos y escenas."),
            2,
        ));
        rows.extend(self.erase_rows());
        rows.push(
            Row::button(tr!("Carpeta de datos"), tr!("Mostrar"), Action::DataFolder)
                .words(tr!("dónde archivos")),
        );
        rows.push(Row::note(
            tr!("El informe de un fallo no se envía: lo copiás vos desde Avanzado, y lo podés leer antes."),
            1,
        ));
        rows
    }
    /// Lo que VEIL usa de Windows sin garantía, con su reserva a mano si algo cambió.
    /// Qué versión hay y qué se puede hacer con ella.
    pub(super) fn update_rows(&self) -> Vec<Row> {
        let seen = &self.update;
        let label = tr!("Versión nueva");
        let button = seen.button.map(|(text, act)| {
            Row::button(label, text, Action::Update(act))
                .words(tr!("actualización automática versión nueva descargar"))
        });
        button
            .into_iter()
            .chain([Row::note(&seen.text, 2)])
            .collect()
    }
    fn windows_rows(&self, c: &Config) -> Vec<Row> {
        let seen = &self.compat;
        let mut rows = vec![Row::title(tr!("Lo que depende de Windows por dentro"))];
        for (i, part) in Piece::ALL.into_iter().enumerate() {
            let (toggle, bad) = (part.toggle(), seen.trouble[i]);
            let kind = Kind::Part(
                Action::Toggle(toggle),
                toggle.get(c),
                part.says(seen.states[i]),
                bad,
            );
            let trial = part == Piece::Taskbar && crate::paths::isolated();
            rows.push(
                Row::new(part.name(), toggle.key(), kind)
                    .words(tr!("compatibilidad actualización"))
                    .unless(trial, tr!("No disponible en la prueba")),
            );
            if part == Piece::Taskbar && toggle.get(c) && !trial {
                let text = match seen.key {
                    Some(keys) => say!(
                        "Para volver a la barra de Windows: {}, o clic derecho en el logo → Barra.",
                        "To get the Windows taskbar back: {}, or right-click the logo → Bar.",
                        crate::hotkey::shown(keys)
                    ),
                    None => tr!("Para volver a la barra de Windows: clic derecho en el logo → Barra. Otro programa usa el atajo.").into(),
                };
                rows.push(Row::note(&text, 2))
            }
            if let Some(why) = seen
                .stuck
                .filter(|_| part == Piece::Taskbar && toggle.get(c))
            {
                rows.push(Row::note(
                    &say!(
                        "No pude ocultarla. {}",
                        "I couldn’t hide it. {}",
                        why.says()
                    ),
                    2,
                ));
                rows.push(Row::button(
                    tr!("Ocultar la barra de Windows"),
                    tr!("Volver a probar"),
                    Action::Windows(compat::Do::Hide),
                ));
            }
            if bad {
                let (text, action) = match part {
                    Piece::Taskbar if seen.auto => continue,
                    Piece::Taskbar => (
                        tr!("Que Windows la oculte"),
                        Action::Windows(compat::Do::AutoHide),
                    ),
                    Piece::Tray => (tr!("Abrir la de Windows"), Action::System(Cmd::Tray)),
                    Piece::Pins => (tr!("Elegir aplicaciones"), Action::Page(Page::Apps)),
                    Piece::Scenes => (tr!("Elegir un fondo"), Action::Page(Page::Backgrounds)),
                };
                rows.push(Row::button(part.backup(), text, action))
            }
        }
        let text = if seen.checking {
            tr!("Comprobando…")
        } else {
            tr!("Comprobar otra vez")
        };
        let build = format!("Windows {}", compat::build());
        rows.push(Row::button(
            &build,
            text,
            Action::Windows(compat::Do::Again),
        ));
        rows.push(Row::note(
            tr!("Windows no garantiza estas cuatro. Si una actualización cambia alguna, VEIL usa su reserva y avisa una sola vez."),
            2,
        ));
        rows
    }
    /// Claves que cambia una sección, para restablecerlas juntas.
    fn search_rows(&self, c: &Config) -> Vec<Row> {
        use Action::Set;
        let choice =
            |label: &str, key: &'static str, now: &str, items: &[(&'static str, &'static str)]| {
                let items = items.iter().map(|(l, v)| (*l, Set(key, v), now == *v));
                Row::new(label, key, Kind::Choice(items.collect()))
            };
        let l = &c.launcher;
        let mut rows = vec![
            Row::title(tr!("Lanzador")),
            choice(
                tr!("Al tocar el logo"),
                "launcher.flower",
                &l.flower,
                &[
                    (tr!("Lanzador"), "launcher"),
                    (tr!("Vista general"), "overview"),
                    (tr!("Ajustes"), "settings"),
                ],
            ),
            choice(
                tr!("Estilo"),
                "launcher.style",
                &l.style,
                &[
                    (tr!("Tarjeta"), "card"),
                    (tr!("Completo"), "full"),
                    (tr!("Lista"), "list"),
                ],
            ),
            choice(
                tr!("Lugar"),
                "launcher.position",
                &l.position,
                &[
                    (tr!("Centro"), "center"),
                    (tr!("Junto al dock"), "dock"),
                    (tr!("Esquina"), "corner"),
                ],
            )
            .unless(l.style == "full", tr!("Ocupa toda la pantalla")),
        ];
        rows.extend(knob::LAUNCHER.map(|k| {
            let side = matches!(k, Knob::LaunchWidth | Knob::LaunchHeight);
            Row::knob(k)
                .unless(side && l.style == "full", tr!("Ocupa toda la pantalla"))
                .unless(
                    k == Knob::LaunchColumns && l.style == "list",
                    tr!("La lista tiene una sola"),
                )
        }));
        rows.extend([
            Row::toggle(Toggle::Labels, c)
                .words("texto")
                .unless(l.style == "list", tr!("La lista siempre los muestra")),
            Row::toggle(Toggle::Latest, c).words("recientes"),
            Row::toggle(Toggle::Letters, c).words("alfabeto"),
            Row::new(tr!("Atajo del lanzador"), "", Kind::Key("lanzador.abrir")),
            Row::title(tr!("Buscador")),
            Row::toggle(Toggle::Previews, c).words(tr!("vista general ventanas")),
            Row::new(
                tr!("Atajo de la vista general"),
                "",
                Kind::Key("vista.general"),
            ),
            choice(
                tr!("Buscar en la web con"),
                "search.web",
                &c.search.web,
                &crate::search::ENGINES.map(|e| (e.1, e.0)),
            ),
            Row::toggle(Toggle::History, c).words(tr!("historial uso orden")),
            Row::button(
                tr!("Historial de lo que abriste"),
                tr!("Borrar"),
                Action::ForgetUse,
            ),
            Row::title(tr!("Archivos")),
            Row::toggle(Toggle::Files, c).words(tr!("índice documentos carpetas")),
            Row::note(tr!("Usa el índice de Windows. No sale de tu equipo."), 1),
        ]);
        let mut add = Row::button(
            tr!("Carpetas que no se buscan"),
            tr!("Agregar…"),
            Action::AddFolder,
        )
        .unless(!c.search.files, tr!("La búsqueda de archivos está apagada"));
        add.keys = vec!["search.skip_folders"];
        rows.push(add);
        rows.extend(
            c.search
                .skip_folders
                .iter()
                .enumerate()
                .map(|(i, path)| Row::button(path, tr!("Volver a buscar"), Action::DropFolder(i))),
        );
        rows.extend([
            Row::title(tr!("Portapapeles")),
            Row::toggle(Toggle::Clipboard, c).words(tr!("historial copiar")),
            Row::note(
                tr!(
                    "Guarda hasta 50 textos en memoria y los borra al bloquear la sesión. Windows \
                 tiene el suyo con Win + V."
                ),
                2,
            ),
            Row::new(
                tr!("Atajo del portapapeles"),
                "",
                Kind::Key("portapapeles.abrir"),
            ),
            Row::new(
                tr!("No guardar lo que copia"),
                "search.skip_apps",
                Kind::Input(Field::Skip),
            )
            .words(tr!("excluir programa aplicación")),
        ]);
        rows.extend(
            c.search
                .skip_apps
                .iter()
                .enumerate()
                .map(|(i, name)| Row::button(name, tr!("Volver a guardar"), Action::HearApp(i))),
        );
        rows.extend([
            Row::title(tr!("Ventanas")),
            Row::toggle(Toggle::Switcher, c).words(tr!("cambiador alt tab")),
            Row::note(
                if self.alt_taken {
                    tr!("Otra aplicación ya usa Alt + Espacio. Alt + Tab sigue siendo de Windows.")
                } else {
                    tr!("Mantené Alt y tocá Espacio; al soltar Alt se elige. Alt + Tab no cambia.")
                },
                1,
            ),
        ]);
        rows
    }
    pub fn section_keys(&self, c: &Config, t: &Theme) -> Vec<&'static str> {
        let mut keys: Vec<_> = self
            .rows(self.section, c, t)
            .into_iter()
            .filter(|r| self.here(r))
            .flat_map(|r| r.keys)
            .collect();
        if self.section == section::MENUS {
            keys.push("menus.custom");
            keys.extend(menus::KEYS)
        }
        keys
    }
    /// La fila es de la pestaña que se está viendo.
    fn here(&self, row: &Row) -> bool {
        row.tab.is_none_or(|tab| tab == self.tab)
    }
    /// Ajustes que coinciden con lo escrito: sección, fila y nombre.
    fn found(&self, c: &Config, t: &Theme) -> Vec<(usize, usize, String)> {
        let query = crate::search::fold(&self.find);
        let catalog = catalog::all();
        let mut out = vec![];
        for s in 0..section::NAMES.len() {
            let name = section::name(s);
            for (i, row) in self.rows(s, c, t).into_iter().enumerate() {
                if !row.listed() {
                    continue;
                }
                let mut text = format!("{name} {} {}", row.label, row.words);
                for a in row.actions() {
                    if let Some(item) = catalog.iter().find(|item| item.action == a) {
                        text += &format!(" {} {}", item.title, item.words)
                    }
                    if let Kind::Choice(items) = &row.kind {
                        for item in items {
                            text += &format!(" {}", item.0)
                        }
                    }
                }
                let text = crate::search::fold(&text);
                if query.split_whitespace().all(|w| text.contains(w)) {
                    out.push((s, i, row.label))
                }
            }
        }
        // Primero lo que empieza con lo escrito.
        out.sort_by_key(|v| !crate::search::fold(&v.2).starts_with(&query));
        out
    }
    /// Se está eligiendo una zona horaria: se busca por país, ciudad o diferencia.
    pub fn of_zones(&self, pick: Pick, c: &Config) -> bool {
        pick == Pick::Zone
            || pick == Pick::Widget && self.picked(c).is_some_and(|o| o.kind == "zone")
    }
    pub(super) fn zone_choices(&self, none: &str) -> Vec<(String, String, &'static str)> {
        let query = crate::search::fold(&self.find);
        let bare = crate::search::fold(none)
            .contains(&query)
            .then(|| (String::new(), none.to_owned(), ""));
        let found = crate::zones::find(&self.find);
        bare.into_iter()
            .chain(found.into_iter().map(|f| (f.value, f.name, "")))
            .collect()
    }
    /// Lo que se puede elegir: valor que se guarda, nombre y detalle.
    pub fn choices(&self, pick: Pick, c: &Config) -> Vec<(String, String, &'static str)> {
        let mut out: Vec<(String, String, &'static str)> = vec![];
        match pick {
            Pick::Zone => {
                return self.zone_choices(tr!("Ninguna"));
            }
            Pick::App => out.extend(self.apps.iter().map(|(key, name, _)| {
                let own = self.dressed.contains(key);
                let detail = if own { tr!("Cambiado") } else { "" };
                (key.clone(), name.clone(), detail)
            })),
            Pick::Widget if self.of_zones(pick, c) => return self.widget_choices(c),
            Pick::Widget => out.extend(self.widget_choices(c)),
            Pick::RestScene => out.extend(self.known_scenes()),
            Pick::Rule(i) => out.extend(self.rule_choices(i, c)),
            Pick::Model => {
                let all = models::matching(&self.web.models, &self.find);
                return all
                    .into_iter()
                    .map(|m| (m.id.clone(), m.title().into(), ""))
                    .collect();
            }
            Pick::Quiet => {
                let free = self.apps.iter().filter(|a| !c.quiet.apps.contains(&a.0));
                out.extend(free.map(|a| (a.0.clone(), a.1.clone(), "")))
            }
            Pick::RestNote => {
                out.push((String::new(), tr!("La primera").into(), ""));
                let list = crate::desk::notes().into_iter();
                out.extend(list.map(|id| (id.clone(), id, tr!("Nota"))))
            }
            _ => {
                let wheel = matches!(pick, Pick::Click(_, Button::Wheel));
                if matches!(pick, Pick::Click(..)) {
                    out.push((String::new(), tr!("Como viene de fábrica").into(), ""))
                }
                if matches!(pick, Pick::Corner(_)) {
                    out.push((String::new(), tr!("Nada").into(), ""))
                }
                out.extend(
                    catalog::all()
                        .into_iter()
                        .filter(|item| {
                            let steps =
                                matches!(item.action, Action::Step(_, 1..) | Action::Volume(1..));
                            (item.ready)(&catalog::Context {
                                isolated: false,
                                music: true,
                                spaces: 9,
                                hooks: c.hooks.list.len(),
                                mind: true,
                            }) == Ready::Yes
                                && (!wheel || steps)
                        })
                        .map(|item| {
                            let title = match item.action {
                                Action::Step(k, _) if wheel => k.label(),
                                Action::Volume(_) if wheel => tr!("Volumen"),
                                _ => &item.name(),
                            };
                            (item.id.into(), title.into(), tr!("Acción"))
                        }),
                );
                if pick == Pick::Menu {
                    out.extend(
                        self.links
                            .iter()
                            .map(|(name, path)| (path.clone(), name.clone(), tr!("Aplicación"))),
                    )
                }
            }
        }
        let query = crate::search::fold(&self.find);
        out.retain(|v| {
            let text = crate::search::fold(&v.1);
            query.split_whitespace().all(|w| text.contains(w))
        });
        out
    }
    /// Fila del menú bajo un punto, para arrastrarla desde el asa.
    pub fn handle(&self, x: i32, y: i32) -> Option<usize> {
        self.handles
            .iter()
            .find(|([l, t, w, h], _)| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
            .map(|v| v.1)
    }
    /// Posición que tomaría la fila si se soltara a esta altura.
    pub fn drop_at(&self, y: i32) -> Option<usize> {
        self.handles
            .iter()
            .min_by_key(|([_, t, _, h], _)| (t + h / 2 - y).abs())
            .map(|v| v.1)
    }
}
impl Painter<'_> {
    pub(super) fn shown(&self, y: i32, h: i32) -> bool {
        y + h > TOP && y < TOP + self.p.room()
    }
    /// Un riel con todas las opciones y la elegida en relieve.
    fn segments(&mut self, [x, y, w, h]: Area, what: &str, items: Options) {
        let (b, t) = (self.b, self.t);
        let any = items.iter().any(|i| i.2);
        let r = t.inner.min(h / 2);
        b.rect(x, y, w, h, r, self.surface);
        let mut flow = Flow::new(x + 3, y, w - 6, 2);
        for (area, (label, action, on)) in
            flow.split(h, &vec![1.; items.len()]).into_iter().zip(items)
        {
            let [l, _, wide, _] = area;
            let face = [l, y + 3, wide, h - 6];
            let r = (r - 3).max(3);
            if on {
                b.rect(l, y + 3, wide, h - 6, r, t.tile);
                let edge = if t.contrast { t.accent } else { t.soft(0.12) };
                b.stroke(face, r, t.border.max(1.), edge)
            }
            self.glow_on(area, face, r);
            b.text(label, [l + 2, y, wide - 4, h], 13, t.fg, on, true);
            self.push(area, &format!("{what}: {label}"), action);
            self.option(any, on)
        }
    }
    pub(super) fn switch(&self, y: i32, h: i32, on: bool) {
        let (b, t) = (self.b, self.t);
        pill(b, t, self.l.edge - 38, y + (h - 22) / 2, on)
    }
    /// Nombre, deslizador y valor. Los botones dan el mismo ajuste con teclado y F6.
    fn knob(&mut self, y: i32, h: i32, k: Knob, c: &Config) {
        let (b, t) = (self.b, self.t);
        let value = [self.l.edge - 54, y, 54, h];
        match self.typed(&Field::Size(k)) {
            Some(text) => {
                b.outline([value[0], y + 2, 54, h - 4], t.inner.min(10), t.accent);
                b.text(&format!("{text}▏"), value, 13, t.fg, false, true)
            }
            None => {
                self.glow(value, t.inner);
                b.figures(&k.text(c), value, 13, t.fg, true)
            }
        }
        self.push(
            value,
            &say!("Escribir {}", "Type {}", k.label().to_lowercase()),
            Action::Write(Field::Size(k)),
        );
        let now = self.typed(&Field::Size(k)).unwrap_or_else(|| k.text(c));
        self.says(Role::Edit, State::Text(now), "", "");
        let label = k.label().to_lowercase();
        let (slider, part) = (Slider::Size(k), k.fraction(c));
        self.slider(y, h, slider, part, &label, &k.text(c), |delta| {
            Action::Step(k, delta)
        })
    }
    /// La barra, la perilla y los botones de los costados.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn slider(
        &mut self,
        y: i32,
        h: i32,
        slider: Slider,
        part: f32,
        label: &str,
        text: &str,
        step: impl Fn(i32) -> Action,
    ) {
        let (b, t) = (self.b, self.t);
        let (x, w) = (self.l.control + 46, 172);
        let mid = y + h / 2;
        let at = (w as f32 * part).round() as i32;
        b.rect(x, mid - 3, w, 6, 3, t.soft(0.16));
        b.rect(x, mid - 3, at.max(6), 6, 3, t.accent);
        // La perilla lleva el acento adentro; al agarrarla, crece.
        let r = 9;
        let dot = if self.p.held == Some(slider) { 6 } else { 4 };
        b.rect(x + at - r, mid - r, r * 2, r * 2, r, t.fg);
        b.rect(x + at - dot, mid - dot, dot * 2, dot * 2, dot, t.accent);
        self.p.tracks.push(([x - 9, y, w + 18, h], slider));
        for (x, g, name, delta) in [
            (self.l.control, "\u{e738}", tr!("Reducir"), -1),
            (x + w + 12, "\u{e710}", tr!("Aumentar"), 1),
        ] {
            let area = [x, y, 32, h];
            self.glow(area, t.inner);
            b.glyph(g, area, 11, t.muted);
            self.push(area, &format!("{name} {label}: {text}"), step(delta));
        }
    }
    fn row(&mut self, i: usize, row: Row, y: i32, h: i32, c: &Config, changed: bool) {
        let (b, t) = (self.b, self.t);
        let visible = self.shown(y, h);
        let mark = self.p.mark.filter(|m| m.0 == i);
        if visible && mark.is_some_and(|m| m.1.elapsed().as_millis() < 1000) {
            b.rect(
                self.l.left + 2,
                y,
                self.l.edge - self.l.left + 8,
                h,
                t.inner,
                t.tile,
            )
        }
        let space = match row.kind {
            Kind::Title | Kind::Note(_) | Kind::Wide(_) | Kind::Grid(_) => {
                self.l.edge - self.l.text
            }
            Kind::Switch(..) => self.l.edge - self.l.text - 48,
            Kind::Key(_) => 246,
            _ => self.l.control - self.l.text - 6,
        };
        let label = [self.l.text, y, space, h];
        let dim = row.why.is_some();
        // En un título el punto taparía la primera letra.
        if changed && !matches!(row.kind, Kind::Title) {
            let area = [self.l.left, y, 24, h];
            self.glow(area, t.inner);
            if visible {
                b.rect(self.l.left + 9, y + h / 2 - 3, 6, 6, 3, t.accent)
            }
            self.push(
                area,
                &say!(
                    "Volver al valor de fábrica: {}",
                    "Back to the default: {}",
                    row.label
                ),
                Action::Default(row.keys.clone()),
            );
            self.tip(area, tr!("Volver al valor de fábrica"), Action::Close)
        }
        if let Some(why) = row.why {
            if visible {
                b.text(&row.label, label, 13, t.muted, false, false);
                let from = self.l.text + b.measure(&row.label, 13, false) + 16;
                let wide = b.measure(why, 12, false).min(self.l.edge - from);
                b.text(
                    why,
                    [self.l.edge - wide, y, wide + 4, h],
                    12,
                    t.muted,
                    false,
                    false,
                )
            }
            return;
        }
        let plain = !matches!(
            row.kind,
            Kind::Note(_)
                | Kind::Wide(_)
                | Kind::Grid(_)
                | Kind::Widgets(_)
                | Kind::Portrait
                | Kind::Row(..)
                | Kind::Module(..)
                | Kind::Doors(_)
                | Kind::Hero
                | Kind::Gallery
                | Kind::Tiles(_)
                | Kind::Images(_)
                | Kind::Scenes
                | Kind::Shot
                | Kind::Reel
                | Kind::Films(_)
                | Kind::Poster
                | Kind::Calendar { .. }
                | Kind::State(_)
                | Kind::Tone { .. }
        );
        if let Kind::Switch(a, on) = &row.kind {
            let area = [self.l.left + 24, y, self.l.edge - self.l.left - 24, h];
            self.glow(area, t.inner);
            let state = if *on { tr!("sí") } else { "no" };
            self.push(area, &format!("{}: {state}", row.label), a.clone());
            self.toggles(*on, &row.label, "")
        }
        if let Kind::Part(a, on, now, bad) = &row.kind {
            let area = [self.l.left + 24, y, self.l.edge - self.l.left - 24, h];
            self.glow(area, t.inner);
            let state = if *on { tr!("sí") } else { "no" };
            let name = format!("{}: {state}. {now}", row.label);
            self.push(area, &name, a.clone());
            self.toggles(*on, &row.label, now);
            if visible {
                let col = if *bad { t.alert } else { t.muted };
                let area = [self.l.control, y, self.l.edge - self.l.control - 48, h];
                b.text(now, area, 13, col, false, false)
            }
            self.switch(y, h, *on)
        }
        if visible && plain {
            if matches!(row.kind, Kind::Title) {
                // Pegado a la tarjeta que encabeza.
                let area = [self.l.left + 6, y + h - 28, self.l.edge - self.l.left, 24];
                b.text(&row.label, area, 13, t.muted, true, false)
            } else {
                let col = if dim { t.muted } else { t.fg };
                b.text(&row.label, label, 13, col, false, false)
            }
        }
        // En una tarjeta el control deja aire arriba y abajo.
        let (cy, ch) = if h > 36 {
            (y + 4, h - 8)
        } else {
            (y + 1, h - 2)
        };
        let control = [self.l.control, cy, self.l.edge - self.l.control, ch];
        match row.kind {
            Kind::Title | Kind::Part(..) => {}
            Kind::Calendar {
                id,
                color,
                on,
                now,
                bad,
            } => self.calendar_line(y, h, &row.label, id, color, on, &now, bad, visible),
            Kind::Paints(items) => self.paints(y, h, items, visible),
            Kind::Note(lines) => {
                if visible {
                    b.paragraph(
                        &row.label,
                        [self.l.text, y + 4, self.l.edge - self.l.text, h],
                        lines,
                        13,
                        t.muted,
                    )
                }
            }
            Kind::Knob(k) => self.knob(y, h, k, c),
            Kind::Switch(_, on) => self.switch(y, h, on),
            Kind::Choice(items) => self.segments(control, &row.label, items),
            Kind::Widgets(group) => self.widget_shelf(group, y, c, visible),
            Kind::Portrait => self.portrait(y, h, c, visible),
            Kind::Grid(items) => {
                let rows = (items.len() as i32 + 3) / 4;
                let tall = h / rows;
                let mut flow = Flow::new(self.l.text, y + 1, self.l.edge - self.l.text, 6);
                let areas = flow.grid(4, tall - 6, items.len());
                let any = items.iter().any(|i| i.2);
                for (area, (label, action, on)) in areas.into_iter().zip(items) {
                    self.button(area, label, action, on);
                    self.option(any, on)
                }
            }
            Kind::Colors => {
                for (i, color) in COLORS.into_iter().enumerate() {
                    let x = self.l.edge - 200 + 40 * i as i32;
                    let area = [x, y + 1, 38, h - 2];
                    self.glow(area, 12);
                    if visible {
                        let fill = themes::hex(color).unwrap();
                        self.swatch(x, y + h / 2, fill, own_accent(c, color));
                    }
                    self.push(
                        area,
                        &say!("Acento {color}", "Accent {color}"),
                        Action::Accent(color.into()),
                    );
                    self.option(true, own_accent(c, color))
                }
            }
            Kind::Button(text, a) => {
                let wide =
                    (b.measure(&text, 13, false) + 32).clamp(120, self.l.edge - self.l.control);
                let name = format!("{}: {text}", row.label);
                self.named([self.l.edge - wide, cy, wide, ch], &text, &name, a, false)
            }
            Kind::Wide(a) => {
                let gap = if a == Action::DefaultSection {
                    APART
                } else {
                    0
                };
                let area = [
                    self.l.text - 6,
                    y + 1 + gap,
                    self.l.edge - self.l.text + 6,
                    h - 2 - gap,
                ];
                self.button(area, &row.label, a, false)
            }
            Kind::Key(id) => self.key(id, &row.label, y, h, c),
            Kind::Module(m, on) => self.module(m, on, y, h, c),
            Kind::Row(i, item, on) => self.menu_row(i, &item, on, y, h, c),
            Kind::Pair(text, a, other, b2) => {
                let small = b.measure(&other, 13, false) + 32;
                let wide = (b.measure(&text, 13, false) + 32).max(120);
                let name = format!("{}: {text}", row.label);
                let left = self.l.edge - small - wide - 6;
                self.named([left, cy, wide, ch], &text, &name, a, false);
                let name = format!("{}: {other}", row.label);
                self.named(
                    [self.l.edge - small, cy, small, ch],
                    &other,
                    &name,
                    b2,
                    false,
                )
            }
            Kind::Gallery => self.gallery(self.l.text, y, c),
            Kind::Tiles(kind) => self.tiles(kind, &row.label, y, c),
            Kind::Shades(colors) => {
                let n = colors.len() as i32;
                for (i, color) in colors.into_iter().enumerate() {
                    let x = self.l.edge - 40 * (n - i as i32);
                    let area = [x, y + 1, 38, h - 2];
                    let text = themes::text(color);
                    self.glow(area, 12);
                    if visible {
                        self.swatch(x, y + h / 2, color, own_accent(c, &text));
                    }
                    self.push(
                        area,
                        &say!("Acento {text}", "Accent {text}"),
                        Action::Accent(text.clone()),
                    );
                    self.option(true, own_accent(c, &text))
                }
            }
            Kind::Input(field) => self.input(control, &row.label, field, c, visible),
            Kind::Names(items) => {
                let (cols, tall) = match items.len() {
                    n @ 1..=4 => (n, ch),
                    n => {
                        let lines = n.div_ceil(3) as i32;
                        (3, (ch - 6 * (lines - 1)) / lines)
                    }
                };
                let mut flow = Flow::new(self.l.control, cy, self.l.edge - self.l.control, 6);
                let areas = flow.grid(cols, tall.max(28), items.len());
                let any = items.iter().any(|i| i.2);
                for (area, (label, action, on)) in areas.into_iter().zip(items) {
                    let name = format!("{}: {label}", row.label);
                    self.named(area, &label, &name, action, on);
                    self.option(any, on)
                }
            }
            Kind::Doors(items) => self.doors(y, items),
            Kind::Hero => self.hero(y, c),
            Kind::State(mood) => {
                if visible {
                    let lines = super::links::state_lines(&row.label);
                    self.health(
                        mood,
                        &row.label,
                        [self.l.text, y, self.l.edge - self.l.text, h],
                        lines,
                    )
                }
            }
            Kind::Tone { i, on, trying } => {
                self.tone_line([y, h], &row.label, i, [on, trying, visible])
            }
            Kind::Glyphs(i) => {
                let now = c.hooks.list.get(i).map_or("", |f| f.icon.as_str());
                self.glyphs(y, i, now)
            }
            Kind::Images(_) => self.images(y),
            Kind::Scenes => self.scenes(y, c),
            Kind::Shot => self.shot(y, c),
            Kind::Poster => self.poster(y, c),
            Kind::Reel => self.reel(y, c),
            Kind::Films(_) => self.films(y, c),
            Kind::Moment(i) => self.moment(i, y, h, c, visible),
            Kind::Range(i, o, v) => self.range(y, h, i, &o, v),
        }
    }
    pub(super) fn input(&mut self, area: Area, label: &str, field: Field, c: &Config, show: bool) {
        let (b, t) = (self.b, self.t);
        let text = self.typed(&field);
        let now = field.read(c);
        // Sin nombre propio se ve el de Windows.
        let hint = match &field {
            Field::Name(key) => self
                .p
                .apps
                .iter()
                .find(|a| a.0 == *key)
                .map(|a| a.1.clone()),
            Field::Feed => Some(tr!("Pegá la dirección…").into()),
            Field::Calendar(id) => {
                crate::agenda::with(|b| b.calendar(id).map(|c| c.name().to_owned()))
            }
            Field::Link(slot) => slot.hint().map(String::from),
            Field::Key(name) => Some(if self.p.web.key(name).is_some() {
                tr!("Escribir otra…").into()
            } else {
                tr!("Pegarla acá…").into()
            }),
            _ => None,
        };
        let hint = hint.unwrap_or_else(|| tr!("Escribir…").into());
        // Ni en pantalla, ni en una captura, ni para un lector.
        let secret = matches!(field, Field::Key(_));
        let text = text.map(|v| {
            if secret {
                "•".repeat(v.chars().count())
            } else {
                v
            }
        });
        if show {
            let [x, y, w, h] = area;
            b.rect(x, y, w, h, t.inner.min(10), self.surface);
            let (shown, col) = match &text {
                Some(v) => {
                    // Al escribir se ve el final, que es donde está el cursor.
                    let mut from = 0;
                    let fits = |s: &str| b.measure(s, 13, false) <= w - 26;
                    let long = v.chars().count();
                    if long > 200 {
                        from = v.char_indices().nth(long - 200).map_or(0, |c| c.0)
                    }
                    while !fits(&v[from..]) {
                        from += v[from..].chars().next().map_or(1, char::len_utf8)
                    }
                    (format!("{}▏", &v[from..]), t.fg)
                }
                None if matches!(now.as_str(), "" | "#") => (hint, t.muted),
                None => (now, t.fg),
            };
            b.text(&shown, [x + 8, y, w - 16, h], 13, col, false, false);
            if text.is_some() {
                b.outline(area, t.inner.min(10), t.accent)
            }
        }
        let name = say!("Escribir: {}", "Type: {}", label.to_lowercase());
        let now = text.unwrap_or_else(|| field.read(c));
        self.target(area, &name, Action::Write(field));
        self.says(Role::Edit, State::Text(now), label, "")
    }
    fn swatch(&self, x: i32, mid: i32, color: u32, on: bool) {
        if on {
            self.b.stroke([x + 3, mid - 16, 32, 32], 16, 2., self.t.fg)
        }
        self.b.rect(x + 7, mid - 12, 24, 24, 12, color)
    }
    /// Lo escrito hasta ahora en un campo, si es el que se está editando.
    pub(super) fn typed(&self, field: &Field) -> Option<String> {
        let (on, text) = self.p.editing.as_ref()?;
        (on == field).then(|| text.clone())
    }
    fn key(&mut self, id: &'static str, title: &str, y: i32, h: i32, c: &Config) {
        let current = self.p.active_keys.get(id).or_else(|| c.hotkeys.get(id));
        let active = self.p.active_keys.contains_key(id);
        let label = current
            .filter(|v| !v.is_empty())
            .map(|v| crate::hotkey::shown(v));
        if self.p.help_keys && self.p.section == section::KEYS {
            let label = label.unwrap_or_default();
            let area = [self.l.edge - 230, y, 226, h];
            self.b.text(&label, area, 13, self.t.accent, true, true);
            return;
        }
        let wide = if label.is_some() { 180 } else { 224 };
        let text = if self.p.recording == Some(id) {
            tr!("Pulsá las teclas")
        } else {
            label.as_deref().unwrap_or(tr!("Grabar"))
        };
        self.named(
            [
                self.l.edge - 224,
                y + (h - KEY.min(h - 2)) / 2,
                wide,
                KEY.min(h - 2),
            ],
            text,
            &format!("{title}: {text}"),
            Action::Record(id),
            active,
        );
        if label.is_some() {
            self.icon(
                [
                    self.l.edge - 38,
                    y + (h - KEY.min(h - 2)) / 2,
                    38,
                    KEY.min(h - 2),
                ],
                "\u{e74d}",
                &say!(
                    "Quitar el atajo de {title}",
                    "Remove the shortcut from {title}"
                ),
                Action::ClearKey(id),
                false,
            )
        }
    }
    fn module(&mut self, m: Module, on: bool, y: i32, h: i32, c: &Config) {
        let (b, t) = (self.b, self.t);
        let area = [self.l.text - 6, y, self.l.control - self.l.text, h];
        self.glow(area, t.inner);
        if self.shown(y, h) {
            let col = if on { t.fg } else { t.muted };
            b.glyph(m.icon(), [self.l.text - 4, y, 28, h], 14, col);
            b.text(
                m.name(),
                [self.l.text + 26, y, 150, h],
                13,
                col,
                false,
                false,
            );
        }
        let state = if on { tr!("sí") } else { "no" };
        self.push(
            area,
            &format!("{}: {state}", m.name()),
            Action::ShowModule(m),
        );
        self.toggles(on, m.name(), "");
        if m.looks() {
            let now = crate::bar::look(c, m);
            let items = [
                (tr!("Icono"), "icon"),
                (tr!("Texto"), "text"),
                (tr!("Ambos"), "both"),
            ]
            .map(|(l, v)| (l, Action::Look(m, v), now == v))
            .to_vec();
            let area = if h > 36 {
                [self.l.control, y + 4, 206, h - 8]
            } else {
                [self.l.control, y + 1, 206, h - 2]
            };
            self.segments(area, m.name(), items)
        }
        if !matches!(m, Module::Space | Module::Rule | Module::Text) {
            let own = c.modules.get(m.id()).is_some_and(|o| {
                [&o.left, &o.right, &o.middle, &o.wheel]
                    .iter()
                    .any(|v| !v.is_empty())
            });
            self.icon(
                [self.l.edge - 88, y + 1, 36, h - 2],
                "\u{e962}",
                &say!(
                    "Elegir qué hace cada clic en {}",
                    "Choose what each click on {} does",
                    m.name()
                ),
                Action::Clicks(m),
                own,
            )
        }
        let area = [self.l.edge - 44, y, 44, h];
        self.glow(area, t.inner);
        self.switch(y, h, on);
        self.push(
            area,
            &format!("{}: {state}", m.name()),
            Action::ShowModule(m),
        );
        self.toggles(on, m.name(), "")
    }
    /// A la izquierda, la fila como se ve en el menú; a la derecha, su interruptor y el asa.
    fn menu_row(&mut self, i: usize, item: &menus::Item, on: bool, y: i32, h: i32, c: &Config) {
        let (b, t) = (self.b, self.t);
        let held = self.p.moving.is_some_and(|m| m.1 == i);
        if self.shown(y, h) {
            let fill = if held { t.tile } else { t.soft(0.05) };
            b.rect(self.l.text, y + 1, 296, h - 2, 8, fill);
            let col = if !on {
                t.faint()
            } else if item.ask.is_some() || item.id == "app.cerrar" {
                t.alert
            } else {
                t.fg
            };
            let left = if c.menus.icons || item.on.is_some() {
                b.glyph(item.icon, [self.l.text + 4, y, 34, h], 14, col);
                40
            } else {
                16
            };
            b.text(
                &item.title,
                [self.l.text + left, y, 262 - left, h],
                13,
                col,
                false,
                false,
            );
            if matches!(item.command, Command::Sub(_)) {
                b.glyph("\u{e76c}", [self.l.text + 272, y, 14, h], 9, t.muted)
            }
        }
        let area = [self.l.text, y, self.l.edge - self.l.text - 48, h];
        self.glow(area, 8);
        let fixed = menus::fixed(item.id);
        if self.shown(y, h) {
            if fixed {
                let area = [self.l.text + 312, y, 140, h];
                b.text(tr!("Siempre visible"), area, 12, t.muted, false, false)
            } else {
                let x = self.l.edge - 92;
                let top = y + (h - 22) / 2;
                pill(b, t, x, top, on)
            }
            b.glyph("\u{e76f}", [self.l.edge - 40, y, 36, h], 14, t.muted);
            self.p.handles.push(([self.l.edge - 44, y, 44, h], i));
        }
        let state = if on { tr!("sí") } else { "no" };
        self.push(
            area,
            &say!(
                "{}: {state}. Alt y flechas para mover",
                "{}: {state}. Alt and arrows to move",
                item.title
            ),
            Action::MenuRow(i),
        );
        self.toggles(on, &item.title, tr!("Alt y flechas para mover"))
    }
    fn broken(&mut self) {
        let (b, t) = (self.b, self.t);
        b.text(
            tr!("Revisá la configuración"),
            [164, 96, 432, 42],
            18,
            t.fg,
            true,
            false,
        );
        b.text(
            tr!("Guardaremos el archivo dañado antes de reemplazarlo."),
            [164, 138, 432, 36],
            13,
            t.muted,
            false,
            false,
        );
        for (i, (name, a)) in [
            (tr!("Ver el error"), Action::Error),
            (tr!("Editar configuración"), Action::Edit),
            (tr!("Volver a la última válida"), Action::Recover(false)),
            (tr!("Empezar de nuevo"), Action::Recover(true)),
            (tr!("Salir de VEIL"), Action::Exit),
        ]
        .into_iter()
        .enumerate()
        {
            self.button([164, 190 + 52 * i as i32, 432, 44], name, a, false)
        }
    }
    /// El buscador. En una ventana angosta va arriba de la lista, mientras se busca.
    fn search(&mut self, [x, y, w, h]: Area, c: &Config) {
        let (b, t) = (self.b, self.t);
        let area = [x, y, w, h];
        let empty = self.p.find.is_empty();
        self.p.finder = [x, y, w - 34, h];
        b.rect(x, y, w, h, t.inner, self.surface);
        // Una lista de zonas es larga: el campo ya espera que se escriba, y se tiene que notar.
        let zones = matches!(self.p.view, View::Pick(pick) if self.p.of_zones(pick, c));
        if !empty || zones {
            b.outline(area, t.inner, t.accent)
        }
        b.glyph("\u{e721}", [x + 4, y, 30, h], 12, t.muted);
        let hint = match self.p.view {
            _ if zones => tr!("País o ciudad"),
            View::Pick(_) => tr!("Filtrar"),
            _ => tr!("Buscar un ajuste"),
        };
        let text = if empty {
            hint.to_owned()
        } else {
            format!("{}▏", self.p.find)
        };
        let col = if empty { t.muted } else { t.fg };
        if empty && zones {
            b.rect(x + 33, y + 9, 1, 16, 0, t.fg)
        }
        b.text(
            &text,
            [x + 34 + i32::from(empty && zones) * 4, y, w - 66, h],
            13,
            col,
            false,
            false,
        );
        if empty {
            self.target(area, tr!("Buscar un ajuste"), Action::Find);
            self.says(Role::Edit, State::Text(String::new()), "", "")
        } else {
            self.icon(
                [x + w - 34, y, 34, h],
                "\u{e711}",
                tr!("Borrar la búsqueda"),
                Action::Find,
                false,
            )
        }
    }
    fn sections(&mut self, unit: i32, c: &Config) {
        let (b, t, slim) = (self.b, self.t, self.l.slim);
        let tall = self.p.tall;
        let empty = self.p.find.is_empty();
        let wide = if slim { 40 } else { 184 };
        b.rect(
            4,
            TOP - 8,
            wide + 16,
            tall - TOP + 4,
            t.inner + 8,
            t.soft(0.035),
        );
        if slim {
            let name = tr!("Buscar un ajuste");
            self.icon([12, TOP, 40, 34], "\u{e721}", name, Action::Find, !empty)
        } else {
            self.search([12, TOP, 184, 34], c)
        }
        // Con poca altura las secciones se aprietan un poco y, si no alcanza, se desplazan.
        let n = section::NAMES.len() as i32;
        let (top, height) = (TOP + 42, tall - 12 - 34 - 8 - TOP - 42);
        let unit = unit.min(height / n).max(32);
        let side = &mut self.p.side;
        (side.top, side.height, side.total) = (top, height, n * unit);
        if side.seen != Some(self.p.section) {
            side.seen = Some(self.p.section);
            let y = self.p.section as i32 * unit;
            side.scroll = side.scroll.clamp((y + unit - height).max(0), y)
        }
        side.scroll = side.scroll.clamp(0, (side.total - height).max(0));
        let from = top - side.scroll;
        side.list.start = self.p.hits.len();
        b.clip([0, top, wide + 24, height]);
        for (i, (_, icon)) in section::NAMES.into_iter().enumerate() {
            let name = section::name(i);
            let area = [12, from + i as i32 * unit, wide, unit - 2];
            let on = self.p.section == i && (empty || self.p.view != View::Rows);
            let [x, y, w, h] = area;
            if on {
                b.rect(x, y, w, h, t.inner, t.tile)
            }
            self.glow(area, t.inner);
            self.squircle(
                [x + if slim { 8 } else { 6 }, y + (h - 24) / 2, 24],
                icon,
                on,
            );
            if slim {
                self.tip(area, name, Action::Section(i))
            } else {
                b.text(name, [x + 40, y, w - 44, h], 13, t.fg, on, false)
            }
            self.push(area, name, Action::Section(i));
            self.tab(on)
        }
        b.unclip();
        self.p.side.list.end = self.p.hits.len();
        let exit = (tr!("Salir de VEIL"), Action::Exit);
        if slim {
            return self.icon([12, tall - 46, 40, 34], "\u{e7e8}", exit.0, exit.1, false);
        }
        self.travels(12, 48);
        self.icon([152, tall - 46, 44, 34], "\u{e7e8}", exit.0, exit.1, false)
    }
    /// Deshacer y rehacer, en la franja de abajo.
    fn travels(&mut self, x: i32, step: i32) {
        let (undo, redo) = self.p.undo;
        for (x, icon, name, action, on) in [
            (x, "\u{e7a7}", tr!("Deshacer"), Action::Undo, undo),
            (x + step, "\u{e7a6}", tr!("Rehacer"), Action::Redo, redo),
        ] {
            let area = [x, self.p.tall - 46, 44, 34];
            if on {
                self.icon(area, icon, name, action, false)
            } else {
                self.b.glyph(icon, area, 16, self.t.faint())
            }
        }
    }
    /// Icono de una sección en su mosaico. La elegida va sobre el acento.
    fn squircle(&self, [x, y, side]: [i32; 3], icon: &str, on: bool) {
        let (b, t) = (self.b, self.t);
        let r = side * 3 / 10;
        if on {
            b.gradient(
                [x, y, side, side],
                r,
                crate::theme::mix(t.accent, t.fg, 0.14),
                t.accent,
                60.,
            )
        } else {
            b.rect(x, y, side, side, r, t.soft(0.09))
        }
        let col = if on { t.bg | 0xff00_0000 } else { t.fg };
        b.glyph(icon, [x, y, side, side], side * 13 / 24, col)
    }
    /// Qué sección es y para qué sirve.
    fn banner(&mut self, i: usize) {
        let (b, t) = (self.b, self.t);
        self.squircle([self.l.left + 4, TOP, 42], section::NAMES[i].1, true);
        let (x, w) = (self.l.left + 58, self.l.edge - self.l.left - 58);
        b.text(section::name(i), [x, TOP - 3, w, 26], 18, t.fg, true, false);
        b.text(
            tr!(section::ABOUT[i]),
            [x, TOP + 22, w, 22],
            13,
            t.muted,
            false,
            false,
        )
    }
    /// Accesos grandes: mosaico, nombre y cómo está ahora.
    fn doors(&mut self, y: i32, items: Vec<Door>) {
        let (b, t) = (self.b, self.t);
        let mut flow = Flow::new(self.l.left + 2, y + 1, self.l.edge - self.l.left + 8, 8);
        for (area, tile) in flow.grid(3, DOOR, items.len()).into_iter().zip(items) {
            let [x, top, w, h] = area;
            if self.shown(top, h) {
                let r = t.inner + 2;
                b.rect(x, top, w, h, r, t.soft(0.055));
                b.stroke(area, r, 1., t.soft(0.07));
                self.glow(area, r);
                self.squircle([x + 12, top + 13, 36], tile.icon, false);
                let (l, wide) = (x + 58, w - 66);
                b.text(tile.title, [l, top + 10, wide, 22], 13, t.fg, true, false);
                b.text(
                    &tile.detail,
                    [l, top + 30, wide, 20],
                    12,
                    t.muted,
                    false,
                    false,
                )
            }
            self.push(area, tile.title, tile.action);
            self.says(Role::Button, State::Plain, tile.title, &tile.detail)
        }
    }
    pub(super) fn settings(&mut self, c: &Config) {
        self.p.handles.clear();
        if self.p.error.is_some() {
            return self.broken();
        }
        let (b, t) = (self.b, self.t);
        let unit = c.unit();
        self.sections(unit, c);
        match self.p.view {
            View::Pick(pick) => self.picker(pick, unit, c),
            View::Clicks(m) => self.clicks(m, unit, c),
            View::Incoming => self.incoming(c),
            View::App(i) => self.own_app(i, unit, c),
            View::Widget => self.widget(unit, c),
            View::Rule(i) => self.rule(i, unit, c),
            View::Flow(i) => self.flow(i, unit, c),
            View::About => self.about(unit, c),
            View::Palette => self.palette(unit, c),
            View::Calendar(i) => self.own_calendar(i, unit, c),
            View::Rows if !self.p.find.is_empty() => self.results(unit, c),
            View::Rows => {
                let rows = self.p.rows(self.p.section, c, t);
                self.banner(self.p.section);
                let tabbed = rows.iter().any(|r| r.tab.is_some());
                // El buscador puede llevar a una fila de otra pestaña.
                let goal = self.p.goal.and_then(|i| rows.get(i));
                if let Some(tab) = goal.and_then(|r| r.tab) {
                    self.p.tab = tab
                }
                let mut top = TOP + BANNER;
                if tabbed {
                    self.tabs(top);
                    top += 42
                }
                self.rows_list(rows, top, unit, c)
            }
        }
        let l = self.l;
        let notice = self.p.notice.is_some() && self.p.undo.0;
        let status = if self.p.status.is_empty() {
            &self.p.binding
        } else {
            &self.p.status
        };
        b.text(
            status,
            [
                l.text - 6,
                self.p.tall - 47,
                l.edge
                    - l.text
                    - if notice {
                        144
                    } else if l.slim {
                        100
                    } else {
                        10
                    },
                34,
            ],
            13,
            t.muted,
            false,
            false,
        );
        if notice {
            self.button(
                [self.l.edge - 130, self.p.tall - 47, 130, 34],
                tr!("Deshacer"),
                Action::Undo,
                true,
            )
        } else if l.slim {
            self.travels(l.edge - 90, 46)
        }
    }
    /// Una lista de filas que se desplaza, desde `top` hasta la franja de abajo.
    pub(super) fn rows_list(&mut self, rows: Vec<Row>, top: i32, unit: i32, c: &Config) {
        let menu = c.menus.row(c.touch);
        let scenes = self.p.back.scenes.len();
        let mut y = 0;
        let mut last = None;
        let gallery = self.p.gallery_height();
        let tops: Vec<_> = rows
            .iter()
            .map(|r| {
                // Las de otra pestaña no ocupan, pero cuentan: así cada fila conserva su número.
                if !self.p.here(r) {
                    return (y, 0);
                }
                let h = r.height(unit, menu, gallery, scenes, self.l);
                // Una tarjeta no se pega a lo que va suelto. El título ya trae su aire.
                let card = r.carded();
                let title = matches!(r.kind, Kind::Title);
                if last
                    .replace(card)
                    .is_some_and(|was| was != card && !title && !card)
                {
                    y += 6
                }
                y += h;
                (y - h, h)
            })
            .collect();
        // Aire al final de la lista.
        y += 6;
        let cards: Vec<_> = rows.iter().map(|r| r.carded() && self.p.here(r)).collect();
        if let Some((top, _)) = self.p.goal.take().and_then(|i| tops.get(i)) {
            self.p.scroll = (top - 60).max(0)
        }
        self.begin_list(top, TOP + self.p.room() - top, y);
        let from = top;
        self.cards(from, &tops, &cards);
        let mut changes = crate::config::Changes::new(c, &self.p.factory);
        for (i, (row, (top, h))) in rows.into_iter().zip(tops).enumerate() {
            if h == 0 {
                continue;
            }
            let gap = if matches!(row.kind, Kind::Row(..)) {
                1
            } else {
                2
            };
            let changed = row.keys.iter().any(|k| changes.has(k));
            let y = from + top - self.p.scroll;
            self.row(i, row, y, h - gap, c, changed)
        }
        self.end_list();
    }
    /// Fondo de las filas vecinas que van juntas, con una línea fina entre una y otra.
    fn cards(&self, from: i32, tops: &[(i32, i32)], cards: &[bool]) {
        let (b, t) = (self.b, self.t);
        let mut i = 0;
        while i < cards.len() {
            if !cards[i] {
                i += 1;
                continue;
            }
            let end = (i..cards.len()).find(|&n| !cards[n]).unwrap_or(cards.len());
            let at = |n: usize| from + tops[n].0 - self.p.scroll;
            let (y, bottom) = (at(i), at(end - 1) + tops[end - 1].1);
            if self.shown(y, bottom - y) {
                let area = [
                    self.l.left + 2,
                    y,
                    self.l.edge - self.l.left + 8,
                    bottom - y - 1,
                ];
                let r = t.inner + 2;
                b.rect(area[0], y, area[2], area[3], r, t.soft(0.05));
                b.stroke(area, r, 1., t.soft(0.07));
                for n in i + 1..end {
                    b.rect(
                        self.l.text,
                        at(n) - 1,
                        self.l.edge - self.l.text,
                        1,
                        0,
                        t.soft(0.07),
                    )
                }
            }
            i = end
        }
    }
    fn results(&mut self, unit: i32, c: &Config) {
        let (b, t, l) = (self.b, self.t, self.l);
        let found = self.p.found(c, t);
        let mut top = TOP;
        if l.slim {
            self.search([l.left + 2, TOP, l.edge - l.left + 8, 34], c);
            top += 42
        }
        if found.is_empty() {
            let area = [self.l.left, 200, self.l.edge - self.l.left, 40];
            b.text(tr!("Ningún ajuste coincide"), area, 17, t.fg, true, true);
            self.button(
                [l.left + (l.edge - l.left - 240) / 2, 250, 240, 38],
                tr!("Buscar en todo VEIL"),
                Action::Page(Page::Overview),
                false,
            );
            return;
        }
        self.begin_list(top, self.p.room() - (top - TOP), found.len() as i32 * unit);
        for (i, (section, row, label)) in found.into_iter().enumerate() {
            let name = section::name(section);
            let y = top + i as i32 * unit - self.p.scroll;
            self.line(y, unit, &label, name, Action::Jump(section, row), i == 0);
            let name = say!("{label}, en {name}", "{label}, in {name}");
            self.says(Role::Button, State::Plain, &name, "")
        }
        self.end_list();
    }
    /// Fila de una lista para elegir: nombre a la izquierda y detalle a la derecha.
    fn line(&mut self, y: i32, unit: i32, label: &str, detail: &str, a: Action, on: bool) {
        let (b, t) = (self.b, self.t);
        let area = [self.l.left + 8, y, self.l.edge - self.l.left - 8, unit - 2];
        let [x, _, w, h] = area;
        if self.shown(y, h) {
            if on {
                b.rect(x, y, w, h, t.inner, t.tile)
            }
            self.glow(area, t.inner);
            b.text(label, [x + 12, y, w - 156, h], 13, t.fg, on, false);
            b.text(detail, [x + w - 132, y, 128, h], 12, t.muted, false, true);
        }
        self.push(area, label, a)
    }
    pub(super) fn heading(&mut self, title: &str) {
        self.headed(title, 0)
    }
    /// `taken` es lo que otra cosa ocupa a la derecha.
    fn headed(&mut self, title: &str, taken: i32) {
        let l = self.l;
        self.icon(
            [self.l.left, TOP, 36, 34],
            "\u{e72b}",
            tr!("Volver"),
            Action::Back,
            false,
        );
        let area = [l.left + 42, TOP, l.edge - l.left - 46 - taken, 34];
        self.b.text(title, area, 14, self.t.fg, true, false)
    }
    fn clicks(&mut self, m: Module, unit: i32, c: &Config) {
        self.heading(&say!("Clics en {}", "Clicks on {}", m.name()));
        let mut own = c.modules.get(m.id()).cloned().unwrap_or_default();
        for (i, (button, name)) in Button::ALL.into_iter().enumerate() {
            let name = tr!(name);
            let y = TOP + 46 + i as i32 * (unit + 4);
            let id = button.field(&mut own).clone();
            let now = catalog::all().into_iter().find(|item| item.id == id);
            let text = match &now {
                Some(item) => match (button, &item.action) {
                    (Button::Wheel, Action::Step(k, _)) => k.label(),
                    (Button::Wheel, Action::Volume(_)) => tr!("Volumen"),
                    _ => &item.name(),
                },
                None => tr!("De fábrica"),
            };
            let area = [self.l.text, y, 170, unit];
            self.b.text(name, area, 13, self.t.fg, false, false);
            self.named(
                [self.l.control, y, self.l.edge - self.l.control, unit],
                text,
                &format!("{name}: {text}"),
                Action::Pick(Pick::Click(m, button)),
                now.is_some(),
            );
        }
    }
    fn picker(&mut self, pick: Pick, unit: i32, c: &Config) {
        let title = match pick {
            Pick::Menu => tr!("Agregar al menú").to_owned(),
            Pick::Zone => tr!("Segunda zona horaria").into(),
            Pick::App => tr!("Icono y nombre de una aplicación").into(),
            Pick::Widget => self.p.picked(c).map_or(String::new(), |o| o.label),
            Pick::RestScene => tr!("Escena de reposo").into(),
            Pick::RestNote => tr!("Nota de reposo").into(),
            Pick::Rule(i) => c.rules.get(i).map(|r| r.name.clone()).unwrap_or_default(),
            Pick::Extra => tr!("Acción para el dock").into(),
            Pick::Corner(i) => tr!(crate::corners::NAMES[i]).into(),
            Pick::Quiet => tr!("Aplicación con la que VEIL se calla").into(),
            Pick::Model => say!("Modelos de {}", "{} models", c.mind.who().name()),
            Pick::Click(m, b) => {
                let name = tr!(Button::ALL.iter().find(|v| v.0 == b).unwrap().1);
                say!("{name} en {}", "{name} on {}", m.name())
            }
        };
        let l = self.l;
        self.headed(&title, if l.slim { 230 } else { 0 });
        if l.slim {
            self.search([l.edge - 220, TOP, 220, 34], c)
        } else if self.p.find.is_empty() {
            // Mientras la lista no vino, eso se cuenta abajo y no se invita a buscar.
            let told = matches!(
                self.p.web.mind.mood,
                crate::hooks::Mood::Busy | crate::hooks::Mood::Bad
            );
            let hint = if self.p.of_zones(pick, c) {
                tr!("Escribí un país, una ciudad o +2")
            } else if pick == Pick::Model && !told {
                tr!("Escribí un nombre, «gratis» o «imágenes»")
            } else {
                ""
            };
            let after = l.left + 42 + self.b.measure(&title, 14, true) + 14;
            self.b.text(
                hint,
                [after, TOP, l.edge - after - 4, 34],
                12,
                self.t.muted,
                false,
                false,
            )
        }
        if pick == Pick::Model {
            return self.models(c);
        }
        let list = self.p.choices(pick, c);
        let top = TOP + 42;
        if list.is_empty() {
            let area = [self.l.left, 200, self.l.edge - self.l.left, 40];
            let bare = self.p.find.is_empty();
            let text = if bare {
                tr!("Todavía no hay nada para elegir")
            } else {
                tr!("Nada coincide")
            };
            self.b.text(text, area, 17, self.t.fg, true, true);
            if bare {
                return;
            }
            self.button(
                [l.left + (l.edge - l.left - 240) / 2, 250, 240, 38],
                tr!("Borrar la búsqueda"),
                Action::Find,
                false,
            );
            return;
        }
        self.begin_list(top, self.p.room() - 42, list.len() as i32 * unit);
        let searching = !self.p.find.is_empty();
        let zones = self.p.of_zones(pick, c);
        for (i, (value, name, detail)) in list.into_iter().enumerate() {
            let y = top + i as i32 * unit - self.p.scroll;
            let first = searching && i == 0;
            if zones {
                // La hora de allá ayuda a saber si es la que se busca.
                let time = crate::zones::hour(&value);
                self.line(y, unit, &name, &time, Action::Picked(value), first);
                continue;
            }
            self.line(y, unit, &name, detail, Action::Picked(value), first)
        }
        self.end_list();
    }
}
impl Panel {
    /// Lo que hace Enter mientras se escribe: el primer resultado.
    pub fn first(&self) -> Option<Action> {
        self.hits
            .get(self.list.start)
            .filter(|_| !self.list.is_empty())
            .map(|h| h.1.clone())
    }
    /// Escribe en el buscador o en el texto fijo.
    pub fn type_char(&mut self, ch: char) -> bool {
        let (text, most) = match &mut self.editing {
            Some((field, text)) => (text, field.most()),
            None => (&mut self.find, 60),
        };
        if ch == '\u{8}' {
            if text.pop().is_none() {
                return false;
            }
        } else if ch.is_control() || text.chars().count() >= most || text.is_empty() && ch == ' ' {
            return false;
        } else {
            text.push(ch)
        }
        if self.editing.is_none() {
            self.scroll = 0;
            self.keyboard = None
        }
        true
    }
    pub fn jump(&mut self, section: usize, row: usize) {
        self.section = section;
        self.view = View::Rows;
        self.find.clear();
        self.goal = Some(row);
        self.mark = Some((row, Instant::now()));
        self.keyboard = None;
    }
}

#[test]
fn every_setting_has_a_place() {
    crate::draw::init();
    let c = Config::factory();
    let t = Theme::new(&c, "");
    let p = Panel::default();
    let mut rows: Vec<_> = (0..section::NAMES.len())
        .flat_map(|s| p.rows(s, &c, &t))
        .collect();
    rows.extend(p.every_back_row(&c));
    for k in knob::all() {
        let found = |r: &&Row| matches!(r.kind, Kind::Knob(n) if n == k);
        assert_eq!(rows.iter().filter(found).count(), 1, "{k:?}");
    }
    for toggle in Toggle::ALL {
        let a = Action::Toggle(*toggle);
        // Claro y oscuro se eligen en una lista de cuatro.
        let found = |r: &&Row| match &r.kind {
            Kind::Switch(v, _) => *v == a,
            // Las demás tienen además su lugar de siempre; estas, solo Avanzado o Privacidad.
            Kind::Part(v, ..) => {
                use Toggle::*;
                *v == a && matches!(toggle, Tray | SceneDesk | Windows | Music)
            }
            Kind::Choice(_) => *toggle == Toggle::Dark && r.keys == ["mode"],
            _ => false,
        };
        assert_eq!(rows.iter().filter(found).count(), 1, "{toggle:?}");
    }
    // Todas las claves existen: la marca de cambiado y el restablecer dependen de ellas.
    let table = toml::Table::try_from(&c).unwrap();
    let optional = ["modules", "menus.custom"];
    for key in rows.iter().flat_map(|r| &r.keys) {
        let known = match key.split_once('.') {
            Some((name, _)) => table.contains_key(name),
            None => table.contains_key(*key),
        };
        assert!(known || optional.contains(key), "{key}");
    }
}
#[test]
fn search_and_jump() {
    crate::draw::init();
    let c = Config::factory();
    let t = Theme::new(&c, "");
    let mut p = Panel::default();
    let mut look = |text: &str| {
        p.find = text.into();
        p.found(&c, &t)
    };
    for (text, section, label) in [
        ("separacion", section::DOCK, tr!("Separación")),
        ("vidrio", section::LOOK, tr!("Desenfocar el fondo")),
        ("tapiz", section::LOOK, tr!("Fondo del escritorio")),
        (
            "documentos",
            section::MENUS,
            tr!("Archivos recientes en los menús"),
        ),
        ("flotante", section::BAR, tr!("Forma")),
        ("minutos", section::MEDIA, tr!("Minutos en pausa")),
    ] {
        let found = look(text);
        assert!(
            found.iter().any(|v| v.0 == section && v.2 == label),
            "{text}: {found:?}"
        );
    }
    assert!(look("zzzz").is_empty());
    let (s, row, _) = look("curva")[0].clone();
    p.jump(s, row);
    assert!(p.find.is_empty() && p.section == s);
    assert!(p.type_char('a') && !Panel::default().type_char(' '));
    assert!(p.type_char('\u{8}') && !p.type_char('\u{8}'));
}
#[test]
fn choices_for_clicks() {
    let mut p = Panel {
        links: vec![("Editor".into(), r"C:\Editor.lnk".into())],
        ..Default::default()
    };
    let c = Config::factory();
    let wheel = p.choices(Pick::Click(Module::Sound, Button::Wheel), &c);
    assert!(wheel.iter().any(|v| v.0 == "sistema.volumen.subir"));
    assert!(wheel[1..].iter().all(|v| matches!(
        catalog::action(&v.0),
        Some(Action::Step(..) | Action::Volume(_))
    )));
    assert!(p.choices(Pick::Menu, &c).iter().any(|v| v.1 == "Editor"));
    p.find = "edit".into();
    let found = p.choices(Pick::Menu, &c);
    assert!(found.iter().all(|v| v.1.contains("dit")));
}
