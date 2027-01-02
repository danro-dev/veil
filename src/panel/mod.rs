mod about;
mod agenda;
mod backgrounds;
mod calendar;
mod controls;
mod desktop;
mod devices;
mod flow;
mod home;
mod island;
mod links;
mod look;
mod media;
mod mind;
pub mod models;
mod network;
mod notices;
mod quick;
mod rules;
mod settings;
mod short;
mod spaces;
mod style;
mod tray;
mod weather;
mod welcome;
use crate::catalog::Toggle;
use crate::frame::Do as Win;
use crate::{
    knob::{self, Knob},
    system::{self, Command as Cmd},
    theme::alpha,
    uia::{self, Kind as Role, State},
    wifi, Canvas, Config, Theme, WindowId,
};
pub use about::Paper;
pub use backgrounds::{Back, Wall, FILMS};
pub use desktop::Do;
pub use devices::Do as Blue;
use flow::Flow;
pub use links::{Slot, Web};
pub use look::{dressed, Incoming};
#[cfg(debug_assertions)]
pub use mind::example as talked;
pub use mind::{written, Over, Press, Talk};
pub use quick::Do as Tap;
#[cfg(test)]
pub use settings::Button;
pub use settings::{section, Field, Pick, View};
#[cfg(debug_assertions)]
pub use style::scenery;
pub use style::{tab, Tint, Wish};
pub use weather::warmth;
#[derive(Debug, PartialEq, Clone, Copy, Default)]
pub enum Page {
    #[default]
    Settings,
    Apps,
    Overview,
    Launcher,
    /// Lo que se copió.
    Clips,
    Controls,
    Sidebar,
    System,
    Media,
    /// El mes chico que sale del reloj.
    Calendar,
    /// Mes, semana y lista, con todo para escribir eventos.
    Agenda,
    Tray,
    Processes,
    Network,
    /// Imágenes, escenas y presentación.
    Backgrounds,
    /// Volumen de cada aplicación.
    Mixer,
    /// Aparatos Bluetooth.
    Bluetooth,
    /// Por dónde suena y por dónde se habla.
    Output,
    /// Lo que se puede desenchufar, con su botón.
    Eject,
    /// Avisos de Windows.
    Notices,
    /// Espacios de trabajo y disposiciones.
    Spaces,
    /// Lo que hay en una carpeta del dock.
    Folder,
    /// Temporizador y mantener despierto.
    Timer,
    /// Una nota rápida.
    Note,
    /// El clima de estos días.
    Weather,
    /// La conversación con la IA.
    Mind,
    /// El primer minuto.
    Welcome,
    /// Lo nuevo de esta versión, o la pregunta del segundo día.
    News,
}
impl Page {
    pub fn size(self) -> (i32, i32) {
        match self {
            Self::Media => (404, 250),
            Self::Calendar => (356, 560),
            Self::Agenda => agenda::SIZE,
            Self::Settings | Self::Backgrounds => (892, 688),
            Self::Welcome => (760, 600),
            Self::Weather => (404, 642),
            Self::Mind => (460, 620),
            Self::System | Self::Tray | Self::Processes => (518, 504),
            Self::Network => (400, 454),
            _ => (412, 420),
        }
    }
    /// Páginas a las que se llega desde Controles.
    pub fn child(self) -> bool {
        matches!(
            self,
            Self::Mixer
                | Self::Notices
                | Self::Spaces
                | Self::Timer
                | Self::Bluetooth
                | Self::Output
        )
    }
    /// Páginas con una lista que se mueve con la rueda.
    pub fn scrolls(self) -> bool {
        self.rows()
            || matches!(
                self,
                Self::Network
                    | Self::Processes
                    | Self::Notices
                    | Self::Spaces
                    | Self::Folder
                    | Self::Welcome
                    | Self::Bluetooth
                    | Self::Output
                    | Self::Eject
                    | Self::Agenda
                    | Self::Mind
            )
    }
    /// Páginas con campos de texto.
    pub fn writes(self) -> bool {
        self.rows() || matches!(self, Self::Spaces | Self::Weather)
    }
    /// Páginas grandes con filas de ajustes: se acortan y se desplazan.
    pub fn rows(self) -> bool {
        matches!(self, Self::Settings | Self::Backgrounds)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Los botones de la ventana, menos cerrar.
    Window(Win),
    TrayIcons,
    /// Saca un dispositivo.
    Eject(String),
    /// El menú del botón de la barra que se pulsó.
    Menu,
    System(Cmd),
    Month(i32),
    Tray(usize, bool),
    Scroll(i32),
    Volume(i32),
    Page(Page),
    Toggle(Toggle),
    Preference(&'static str),
    Align(&'static str),
    Shape(&'static str),
    Step(Knob, i32),
    Section(usize),
    Shortcuts,
    /// Lleva el teclado a la barra o al dock.
    Reach,
    Record(&'static str),
    ClearKey(&'static str),
    Reset,
    Error,
    Diagnostic,
    Disabled(&'static str),
    Recover(bool),
    Launch(String),
    Focus(WindowId),
    Media(u8),
    Player(crate::media::Order),
    Edit,
    Exit,
    Close,
    Connect(usize),
    ShowTaskbar,
    /// Abre Personalización en una sección.
    Settings(usize),
    /// Salta a una fila desde el buscador de ajustes.
    Jump(usize, usize),
    /// Devuelve estas claves a su valor de fábrica.
    Default(Vec<&'static str>),
    DefaultSection,
    Undo,
    Redo,
    /// Clave y valor de una lista corta.
    Set(&'static str, &'static str),
    Monitor(usize),
    MenuKind(usize),
    MenuRow(usize),
    Forget(usize),
    Unignore(usize),
    ShowModule(crate::modules::Module),
    Look(crate::modules::Module, &'static str),
    Clicks(crate::modules::Module),
    Pick(Pick),
    Picked(String),
    OwnBar(String),
    EditBar,
    Write(Field),
    Theme(String),
    /// Pestaña de Apariencia.
    Tab(usize),
    /// Estante de la galería.
    Shelf(crate::themes::Shelf),
    Surprise,
    /// Abre el editor de colores del tema en uso. Uno de fábrica se copia antes.
    EditTheme,
    /// Cierra el editor: guarda o descarta.
    Palette(bool),
    /// En el editor: qué color, de qué versión, con qué valor, y un paso de un deslizador.
    Role(crate::themes::Role),
    Side(bool),
    Shade(u32),
    Tone(usize, i32),
    /// Lo que una aplicación pide para su icono.
    Wish(String, Wish),
    /// Color de acento elegido a mano.
    Accent(String),
    /// Tamaño del dock con sus medidas en proporción.
    Preset(i32),
    /// El dock, contra el borde o separado.
    Margin(i32),
    Profile(String),
    NextProfile,
    DropProfile(String),
    DropTheme(String),
    ExportTheme,
    ImportTheme,
    AcceptTheme,
    /// Icono y nombre propios de una aplicación.
    App(String),
    PickIcon(String),
    /// «Acerca de VEIL» y los textos que se abren desde ahí.
    About,
    Read(Paper),
    PlainApp(String),
    Find,
    Back,
    /// Deja un texto en el portapapeles.
    Copy(String),
    /// Copia otra vez un texto del historial.
    Paste(u64),
    /// Busca en el navegador, con el buscador elegido.
    Web(String),
    /// Reemplaza lo escrito en el buscador.
    Query(String),
    /// Abre un archivo encontrado.
    File(String),
    Reveal(String),
    Clip(crate::clips::Do),
    /// Olvida qué se abrió.
    ForgetUse,
    Privacy(crate::privacy::Do),
    /// Muestra dónde guarda VEIL lo suyo.
    DataFolder,
    AddFolder,
    DropFolder(usize),
    /// Aplicación cuyas copias vuelven a guardarse.
    HearApp(usize),
    /// Carpeta del lanzador: abrir, cambiar el nombre, sacar una aplicación o deshacerla.
    Folder(usize),
    RenameFolder(usize),
    LeaveFolder(usize, String),
    Unfold(usize),
    Wall(Wall),
    /// Widgets del escritorio y vista de reposo.
    Desk(Do),
    /// Centro de controles y mezclador.
    Quick(Tap),
    /// Más o menos brillo.
    Light(i32),
    Notice(crate::notices::Do),
    Island(crate::island::Do),
    Space(crate::spaces::Do),
    Blue(Blue),
    /// Salida o micrófono, por su identificador.
    Output(String),
    Rule(crate::rules::Do),
    /// Abre la lista de lo que se puede elegir para una parte de la regla.
    RulePick(usize, crate::rules::Part),
    /// Carpetas, Papelera, separadores y acciones del dock.
    Extra(crate::extras::Do),
    /// Temporizador, notas, cuentagotas y mantener despierto.
    Short(crate::short::Do),
    /// Aplicación que ya no calla a VEIL.
    Unquiet(usize),
    /// Eventos, recordatorios y calendarios suscritos.
    Agenda(crate::agenda::Do),
    /// Lo que VEIL usa de Windows sin garantía.
    Windows(crate::compat::Do),
    /// Buscar o instalar la versión nueva.
    Update(crate::update::Do),
    /// Bienvenida, y empezar con Windows.
    Welcome(crate::welcome::Do),
    /// Lugar y datos del clima.
    Weather(crate::weather::Do),
    /// El asistente.
    Mind(crate::mind::Do),
    /// Automatizaciones y avisos de otros programas.
    Hook(crate::hooks::Do),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slider {
    Size(Knob),
    Seek,
    App,
    /// Opción de la escena o del widget que se está mirando.
    Option(usize),
    Volume,
    /// Brillo de una pantalla.
    Light(usize),
    /// Una aplicación del mezclador.
    Mix(usize),
    /// Tono, intensidad o luz en el editor de colores.
    Tone(usize),
}
pub struct Panel {
    pub back: Back,
    /// Texto del buscador de ajustes.
    pub find: String,
    pub view: View,
    /// Menú que se está editando, según `menus::KINDS`.
    pub menu: usize,
    /// Fila que hay que dejar a la vista y fila señalada.
    pub goal: Option<usize>,
    pub mark: Option<(usize, std::time::Instant)>,
    /// Desde cuándo se ofrece deshacer, tras restablecer o cambiar de estilo.
    pub notice: Option<std::time::Instant>,
    pub undo: (bool, bool),
    /// Campo que se está escribiendo y su texto.
    pub editing: Option<(Field, String)>,
    /// Temas y perfiles que hay: identificador y contenido.
    pub themes: Vec<(String, crate::themes::File)>,
    pub profiles: Vec<(String, String, bool)>,
    /// Aplicaciones del dock: clave, nombre y ruta.
    pub apps: Vec<(String, String, String)>,
    /// Las que tienen icono o nombre propios.
    pub dressed: Vec<String>,
    pub icons: crate::draw::Cache,
    pub wall: String,
    /// Colores del fondo de pantalla.
    pub swatches: Vec<u32>,
    /// Configuración guardada mientras se prueba un tema con el puntero encima.
    pub saved: Option<Config>,
    /// Cuántos iconos hay y a qué tamaño quedaron, si no entran del pedido.
    pub squeezed: Option<(usize, i32)>,
    /// Tema señalado que todavía no se probó.
    pub wanted: Option<String>,
    pub thumbs: look::Thumbs,
    pub hero: home::Hero,
    pub tab: usize,
    pub shelf: crate::themes::Shelf,
    pub tint: Tint,
    pub incoming: Option<Incoming>,
    pub handles: Vec<([i32; 4], usize)>,
    /// Fila de menú que se arrastra: de dónde salió y dónde está.
    pub moving: Option<(usize, usize)>,
    /// Clave y nombre de cada pantalla conectada.
    pub screens: Vec<(String, String)>,
    /// Pantalla desde cuya barra se pidió la segunda zona. Vacía: todas.
    pub zone_screen: String,
    pub links: Vec<(String, String)>,
    /// Widget del que se miran las opciones.
    pub widget: String,
    pub factory: Config,
    /// Botón bajo el puntero, avance de su realce y si está pulsado.
    pub over: Option<([i32; 4], f32, bool)>,
    /// Botones de icono solo, con su nombre.
    pub tips: Vec<([i32; 4], String, Action)>,
    pub page: Page,
    /// Medida de Personalización en unidades: la de su ventana.
    pub wide: i32,
    pub tall: i32,
    /// La ventana está ampliada, y no es la que se está usando.
    pub zoomed: bool,
    pub dim: bool,
    /// La están estirando: lo que tarda en dibujarse espera a que la suelten.
    pub pulled: bool,
    /// Las secciones del costado, que se desplazan aparte.
    pub side: Side,
    /// Dónde quedó el buscador.
    pub finder: [i32; 4],
    pub music: crate::media::State,
    pub song_id: Option<String>,
    pub destination: Option<f64>,
    pub missing: Option<std::time::Instant>,
    pub original_volume: Option<u8>,
    pub hits: Vec<([i32; 4], Action)>,
    pub labels: Vec<String>,
    /// Tipo y estado de los controles que no son un botón común, para los lectores de pantalla.
    pub said: std::collections::HashMap<usize, Said>,
    pub binding: String,
    pub status: String,
    pub error: Option<String>,
    pub month: i32,
    pub keyboard: Option<usize>,
    pub rows: Vec<String>,
    pub processes: Vec<crate::processes::Row>,
    pub revision: u64,
    pub pressed: Option<Action>,
    pub scroll: i32,
    total: i32,
    top: i32,
    pub height: i32,
    list: std::ops::Range<usize>,
    scrolled: Option<std::time::Instant>,
    over_list: bool,
    pub system: system::Status,
    pub networks: Vec<wifi::Network>,
    pub section: usize,
    pub recording: Option<&'static str>,
    pub active_keys: crate::hotkey::Map,
    /// Otra aplicación ya usa Alt + Espacio.
    pub alt_taken: bool,
    pub help_keys: bool,
    /// Deslizadores visibles. No reciben foco: sus botones ya lo hacen.
    pub tracks: Vec<([i32; 4], Slider)>,
    pub held: Option<Slider>,
    pub quick: crate::quick::Board,
    /// Aplicaciones con sonido y su nombre.
    pub mix: Vec<(crate::mixer::Row, String)>,
    pub blue: crate::blue::State,
    /// El aparato que se está por olvidar, hasta que se confirme.
    pub forget: Option<String>,
    pub outputs: crate::output::State,
    pub drives: crate::drives::State,
    pub notices: crate::notices::Feed,
    /// Aplicaciones de cada espacio, ya en palabras.
    pub space_apps: Vec<String>,
    pub spaces: crate::spaces::Progress,
    /// Reglas que se están cumpliendo y qué cambiaron.
    pub rules: Vec<(usize, String)>,
    /// Qué parte de la regla se está eligiendo de una lista.
    pub rule_part: crate::rules::Part,
    /// Otro programa tiene alguna de las flechas.
    pub arrows_taken: bool,
    pub folder: crate::extras::Listing,
    pub compat: crate::compat::View,
    pub update: crate::update::View,
    pub welcome: crate::welcome::View,
    /// VEIL se abre con Windows.
    pub login: bool,
    pub wipe: crate::privacy::Wipe,
    /// La cuenta de la píldora del reloj, si hay una.
    pub tempo: Option<crate::desk::Dial>,
    /// La nota abierta.
    pub sheet: Option<crate::desk::Sheet>,
    pub sky: weather::Sky,
    pub places: crate::weather::Finder,
    /// Los widgets dibujados para la galería.
    pub samples: crate::desk::thumbs::Thumbs,
    /// La opción del widget que se elige de una lista.
    pub chosen: String,
    /// La página Calendario.
    pub board: crate::agenda::board::Board,
    /// La conversación con el asistente y lo que se está escribiendo.
    pub talk: Talk,
    /// Estado de cada conexión.
    pub web: Web,
    /// Alto de las páginas que dependen de su contenido.
    own_tall: Option<i32>,
    /// El ancho que la persona le dio al asistente.
    mind_wide: i32,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            back: Back::default(),
            find: String::new(),
            view: View::Rows,
            shelf: Default::default(),
            chosen: String::new(),
            menu: 0,
            goal: None,
            mark: None,
            notice: None,
            undo: (false, false),
            editing: None,
            themes: vec![],
            profiles: vec![],
            apps: vec![],
            dressed: vec![],
            icons: Default::default(),
            wall: String::new(),
            swatches: vec![],
            saved: None,
            wanted: None,
            thumbs: Default::default(),
            hero: Default::default(),
            tab: 0,
            samples: Default::default(),
            tint: Default::default(),
            incoming: None,
            handles: vec![],
            moving: None,
            screens: vec![],
            zone_screen: String::new(),
            links: vec![],
            widget: String::new(),
            squeezed: None,
            factory: Config::factory(),
            over: None,
            tips: vec![],
            wide: Lay::WIDE,
            tall: Page::Settings.size().1,
            zoomed: false,
            dim: false,
            pulled: false,
            side: Side::default(),
            finder: [0; 4],
            page: Page::Settings,
            music: Default::default(),
            song_id: None,
            destination: None,
            missing: None,
            original_volume: None,
            hits: vec![],
            labels: vec![],
            said: Default::default(),
            binding: String::new(),
            status: String::new(),
            error: None,
            month: 0,
            keyboard: None,
            rows: vec![],
            processes: vec![],
            revision: 0,
            pressed: None,
            scroll: 0,
            total: 0,
            top: 0,
            height: 0,
            list: 0..0,
            scrolled: None,
            over_list: false,
            system: Default::default(),
            networks: vec![],
            section: section::HOME,
            recording: None,
            active_keys: Default::default(),
            alt_taken: false,
            help_keys: false,
            tracks: vec![],
            held: None,
            quick: Default::default(),
            mix: vec![],
            blue: Default::default(),
            forget: None,
            outputs: Default::default(),
            drives: Default::default(),
            notices: Default::default(),
            space_apps: vec![],
            spaces: Default::default(),
            rules: vec![],
            rule_part: crate::rules::Part::Target,
            arrows_taken: false,
            folder: Default::default(),
            compat: Default::default(),
            update: Default::default(),
            welcome: Default::default(),
            login: false,
            wipe: Default::default(),
            tempo: None,
            sheet: None,
            sky: Default::default(),
            places: Default::default(),
            board: Default::default(),
            talk: Default::default(),
            web: Default::default(),
            own_tall: None,
            mind_wide: 0,
        }
    }
}
type Area = [i32; 4];
/// Una lista corta que se desplaza sin mover la principal.
#[derive(Clone, Debug, Default)]
pub struct Side {
    scroll: i32,
    /// La sección que ya se trajo a la vista.
    seen: Option<usize>,
    top: i32,
    height: i32,
    total: i32,
    list: std::ops::Range<usize>,
}
impl Side {
    fn by(&mut self, delta: i32) {
        let most = (self.total - self.height).max(0);
        self.scroll = (self.scroll + delta).clamp(0, most)
    }
    fn shows(&self, i: usize, y: i32) -> bool {
        !self.list.contains(&i) || (self.top..self.top + self.height).contains(&y)
    }
    fn hides(&self, i: usize, y: i32, h: i32) -> bool {
        self.list.contains(&i) && (y + h <= self.top || y >= self.top + self.height)
    }
}
/// Lo que un lector dice de un control además de su nombre.
#[derive(Clone, Debug, Default)]
pub struct Said {
    pub kind: Role,
    pub state: State,
    /// Nombre sin el estado, que ya se dice aparte.
    pub name: String,
    pub help: String,
}
/// Dónde cae cada cosa de Personalización según el ancho de su ventana.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    /// Sin lugar para los nombres, las secciones quedan en iconos.
    pub slim: bool,
    left: i32,
    text: i32,
    edge: i32,
    control: i32,
}
impl Lay {
    /// El ancho de fábrica y el menor con el que nada se achica.
    pub const WIDE: i32 = 892;
    pub const SLIM: i32 = 748;
    /// Más ancha que esto, una fila cuesta de seguir con la vista.
    const MOST: i32 = 900;
    fn of(wide: i32) -> Self {
        let slim = wide < Self::WIDE;
        let bar = if slim { 64 } else { 208 };
        let room = wide - bar - 54;
        let spare = (room - Self::MOST).max(0);
        let left = bar + spare / 2;
        let edge = left + 26 + room - spare;
        Self {
            slim,
            left,
            text: left + 26,
            edge,
            control: edge - 360,
        }
    }
    /// Cuántas tarjetas entran por fila. Nunca menos de tres.
    fn cols(self) -> i32 {
        ((self.edge - self.text + 15) / 215).max(3)
    }
    fn rows(self, cards: i32) -> i32 {
        (cards + self.cols() - 1) / self.cols()
    }
    /// Medida de una tarjeta que con 200 de ancho tiene este alto.
    fn card(self, tall: i32) -> [i32; 2] {
        let wide = (self.edge - self.text + 15) / self.cols() - 15;
        [wide, tall * wide / 200]
    }
    /// Cuánto se corre una tarjeta y en qué fila va.
    fn spot(self, i: i32) -> [i32; 2] {
        let step = self.card(0)[0] + 15;
        [i % self.cols() * step, i / self.cols()]
    }
    /// Widgets por fila.
    fn shelf(self) -> usize {
        ((self.edge - self.text + 6) / 157).max(4) as usize
    }
}
/// Lo que cada lugar tiene por su cuenta: qué página muestra, cómo se la recorrió y qué se puede tocar.
/// Lo demás de `Panel` es lo mismo se mire desde donde se mire.
pub struct Face {
    page: Page,
    find: String,
    view: View,
    goal: Option<usize>,
    mark: Option<(usize, std::time::Instant)>,
    notice: Option<std::time::Instant>,
    editing: Option<(Field, String)>,
    incoming: Option<Incoming>,
    handles: Vec<([i32; 4], usize)>,
    moving: Option<(usize, usize)>,
    over: Option<([i32; 4], f32, bool)>,
    tips: Vec<([i32; 4], String, Action)>,
    wide: i32,
    tall: i32,
    zoomed: bool,
    dim: bool,
    side: Side,
    finder: [i32; 4],
    song_id: Option<String>,
    destination: Option<f64>,
    missing: Option<std::time::Instant>,
    original_volume: Option<u8>,
    hits: Vec<([i32; 4], Action)>,
    labels: Vec<String>,
    said: std::collections::HashMap<usize, Said>,
    status: String,
    month: i32,
    keyboard: Option<usize>,
    pressed: Option<Action>,
    scroll: i32,
    total: i32,
    top: i32,
    height: i32,
    list: std::ops::Range<usize>,
    scrolled: Option<std::time::Instant>,
    over_list: bool,
    recording: Option<&'static str>,
    tracks: Vec<([i32; 4], Slider)>,
    held: Option<Slider>,
    own_tall: Option<i32>,
}
impl Default for Face {
    fn default() -> Self {
        Self {
            page: Page::Controls,
            find: String::new(),
            view: View::Rows,
            goal: None,
            mark: None,
            notice: None,
            editing: None,
            incoming: None,
            handles: vec![],
            moving: None,
            over: None,
            tips: vec![],
            wide: Lay::WIDE,
            tall: Page::Settings.size().1,
            zoomed: false,
            dim: false,
            side: Side::default(),
            finder: [0; 4],
            song_id: None,
            destination: None,
            missing: None,
            original_volume: None,
            hits: vec![],
            labels: vec![],
            said: Default::default(),
            status: String::new(),
            month: 0,
            keyboard: None,
            pressed: None,
            scroll: 0,
            total: 0,
            top: 0,
            height: 0,
            list: 0..0,
            scrolled: None,
            over_list: false,
            recording: None,
            tracks: vec![],
            held: None,
            own_tall: None,
        }
    }
}
impl Face {
    pub fn page(&self) -> Page {
        self.page
    }
}
struct Painter<'a> {
    b: &'a Canvas,
    t: &'a Theme,
    p: &'a mut Panel,
    l: Lay,
    surface: u32,
}
impl Painter<'_> {
    fn b_w(&self) -> i32 {
        self.p.size().0
    }
    fn push(&mut self, r: Area, name: &str, action: Action) {
        self.p.hits.push((roomy(r), action));
        self.p.labels.push(name.into());
        self.b.stop();
    }
    /// Aclara qué es el último control agregado.
    fn says(&mut self, kind: Role, state: State, name: &str, help: &str) {
        if let Some(i) = self.p.hits.len().checked_sub(1) {
            let said = Said {
                kind,
                state,
                name: name.into(),
                help: help.into(),
            };
            self.p.said.insert(i, said);
        }
    }
    fn toggles(&mut self, on: bool, name: &str, help: &str) {
        self.says(Role::Check, State::Toggle(on), name, help)
    }
    fn tab(&mut self, on: bool) {
        self.says(Role::Tab, State::Chosen(on), "", "")
    }
    /// Una de varias. Si ninguna puede estar elegida son botones.
    fn option(&mut self, any: bool, on: bool) {
        if any {
            self.says(Role::Radio, State::Chosen(on), "", "")
        }
    }
    /// Zona sensible con realce al pasar por encima.
    fn target(&mut self, r: Area, name: &str, action: Action) {
        self.glow(r, self.t.inner);
        self.push(r, name, action)
    }
    /// Fondo del control bajo el puntero. Pulsado, un tono más.
    fn glow(&self, r: Area, radius: i32) {
        self.glow_on(r, r, radius)
    }
    /// El mismo realce, dibujado más chico que la zona que lo provoca.
    fn glow_on(&self, r: Area, [x, y, w, h]: Area, radius: i32) {
        if let Some((_, t, down)) = self.p.over.filter(|o| o.0 == roomy(r)) {
            let strength = if down { 0.16 } else { 0.09 };
            self.b
                .rect(x, y, w, h, radius, alpha(self.t.fg, strength * t))
        }
    }
    fn tip(&mut self, r: Area, name: &str, action: Action) {
        self.p.tips.push((roomy(r), name.into(), action))
    }
    fn icon(&mut self, r: Area, icon: &str, name: &str, a: Action, selected: bool) {
        let [x, y, w, h] = r;
        if selected {
            self.b.rect(x, y, w, h, self.t.inner, self.t.tile)
        }
        self.glow(r, self.t.inner);
        self.b.text(
            icon,
            r,
            16,
            if selected { self.t.accent } else { self.t.fg },
            false,
            true,
        );
        self.tip(r, name, a.clone());
        self.push(r, name, a);
    }
    fn button(&mut self, r: Area, label: &str, a: Action, on: bool) {
        self.named(r, label, label, a, on)
    }
    /// Botón cuyo nombre para F6 dice más que su texto.
    fn named(&mut self, r: Area, label: &str, name: &str, a: Action, on: bool) {
        let [x, y, w, h] = r;
        self.b.rect(
            x,
            y,
            w,
            h,
            self.t.inner,
            if on { self.t.tile } else { self.surface },
        );
        if on && self.t.contrast {
            self.b.stroke(r, self.t.inner, self.t.border, self.t.accent)
        }
        self.glow(r, self.t.inner);
        self.b.text(
            label,
            [x + 4, y, w - 8, h],
            13,
            // El acento sobre su propio mosaico no llega al contraste mínimo.
            self.t.fg,
            on,
            true,
        );
        self.push(r, name, a);
    }
    fn content(&mut self, c: &Config) {
        match self.p.page {
            Page::Settings => self.settings(c),
            Page::Backgrounds => self.backgrounds(c),
            Page::Media => self.music(c),
            Page::Calendar => self.calendar(c),
            Page::Agenda => self.agenda(c),
            Page::Network => self.network(c.unit() + 12),
            Page::Tray => self.tray(c),
            Page::Processes => self.processes(),
            Page::System | Page::Sidebar => self.controls(c),
            Page::Controls => self.quick(c),
            Page::Mixer => self.mixer(),
            Page::Bluetooth => self.bluetooth(),
            Page::Output => self.outputs(),
            Page::Eject => self.drives(),
            Page::Notices => self.notices(c),
            Page::Spaces => self.spaces(c),
            Page::Folder => self.folder(),
            Page::Timer => self.timer(),
            Page::Note => self.note(c),
            Page::Weather => self.weather(c),
            Page::Mind => self.mind(),
            Page::Welcome => self.welcome(c),
            Page::News => self.news(),
            _ => unreachable!(),
        }
    }
}
fn settings(path: &str) -> Action {
    Action::Launch(format!("ms-settings:{path}"))
}
impl Panel {
    pub fn song(&self) -> Option<&crate::media::Session> {
        self.music
            .sessions
            .iter()
            .find(|s| Some(&s.id) == self.song_id.as_ref())
    }
    pub fn size(&self) -> (i32, i32) {
        if self.page.rows() {
            (self.wide, self.tall)
        } else if self.page == Page::Media && self.music.sessions.len() > 1 {
            (404, 300)
        } else {
            let (mut w, h) = self.page.size();
            if self.page == Page::Mind && self.mind_wide > 0 {
                w = self.mind_wide
            }
            (w, self.own_tall.unwrap_or(h))
        }
    }
    fn lay(&self) -> Lay {
        Lay::of(self.wide)
    }
    /// Alto propio del asistente al costado: todo lo que haya. Sin él, el de siempre.
    pub fn stretch(&mut self, tall: Option<i32>) {
        if self.page == Page::Mind {
            self.own_tall = tall
        }
    }
    /// La medida con la que se abre Personalización la primera vez, en píxeles.
    pub fn natural(a: windows_sys::Win32::Foundation::RECT, unit: f32) -> [i32; 2] {
        let (w, h) = Page::Settings.size();
        [(w, a.right - a.left - 24), (h, a.bottom - a.top - 24)]
            .map(|(own, room)| ((own as f32 * unit).round() as i32).min(room))
    }
    /// Lo menos que puede medir, en unidades, sin que se achique la letra.
    pub fn least() -> [i32; 2] {
        [Lay::SLIM, settings::SHORTEST]
    }
    /// Reparte Personalización en una ventana de ese tamaño. Devuelve cuánto mide una unidad: la que
    /// se pidió o, si no entra, menos.
    pub fn span(&mut self, size: [i32; 2], unit: f32) -> f32 {
        let [w, h] = size.map(|v| v as f32);
        let [least, short] = Self::least().map(|v| v as f32);
        let scale = unit.min(w / least).min(h / short).max(0.3);
        // Lo que sobra de redondear queda dentro del borde, no sin pintar.
        (self.wide, self.tall) = ((w / scale).round() as i32, (h / scale).round() as i32);
        scale
    }
    /// El puntero está sobre la lista de secciones, que se recorre aparte.
    pub fn over_side(&self, (x, y): (i32, i32)) -> bool {
        let side = &self.side;
        self.page.rows()
            && x < self.lay().left - 18
            && side.total > side.height
            && (side.top..side.top + side.height).contains(&y)
    }
    pub fn scroll_side(&mut self, delta: i32) {
        self.side.by(delta)
    }
    /// Dónde empiezan minimizar, ampliar y cerrar, y dónde terminan.
    pub fn buttons(&self) -> [i32; 4] {
        [3, 2, 1, 0].map(|n| self.wide - 46 * n)
    }
    /// Lo que se puede tocar en la franja de arriba, sin esos tres, y en toda la ventana.
    pub fn spots(&self) -> (Vec<Area>, Vec<Area>) {
        let from = self.wide - CAPTION;
        let cut = |[x, y, w, h]: Area, top: i32, tall: i32| {
            let (a, z) = (y.max(top), (y + h).min(top + tall));
            (z > a).then_some([x, a, w, z - a])
        };
        let all = self.hits.iter().enumerate().filter_map(|(i, (r, _))| {
            if self.list.contains(&i) {
                cut(*r, self.top, self.height)
            } else if self.side.list.contains(&i) {
                cut(*r, self.side.top, self.side.height)
            } else {
                Some(*r)
            }
        });
        let tracks = self.tracks.iter();
        let tracks = tracks.filter_map(|t| cut(t.0, self.top, self.height));
        let all: Vec<_> = all.chain(tracks).collect();
        let strip = all.iter().filter(|r| r[1] < HEAD && r[0] < from);
        (strip.copied().collect(), all)
    }
    /// Medida y escala dentro del lugar disponible. Nunca lo supera.
    pub fn measure(&mut self, room: [f32; 2], wanted: f32) -> ([i32; 2], f32) {
        let (w, h) = self.size();
        let scale = wanted
            .min(room[0] / w as f32)
            .min(room[1] / h as f32)
            .max(0.5);
        ([w, h].map(|v| (v as f32 * scale).round() as i32), scale)
    }
    /// Cambia lo propio de un lugar por lo del otro.
    pub fn trade(&mut self, f: &mut Face) {
        use std::mem::swap;
        swap(&mut self.page, &mut f.page);
        swap(&mut self.find, &mut f.find);
        swap(&mut self.view, &mut f.view);
        swap(&mut self.goal, &mut f.goal);
        swap(&mut self.mark, &mut f.mark);
        swap(&mut self.notice, &mut f.notice);
        swap(&mut self.editing, &mut f.editing);
        swap(&mut self.incoming, &mut f.incoming);
        swap(&mut self.handles, &mut f.handles);
        swap(&mut self.moving, &mut f.moving);
        swap(&mut self.over, &mut f.over);
        swap(&mut self.tips, &mut f.tips);
        swap(&mut self.wide, &mut f.wide);
        swap(&mut self.tall, &mut f.tall);
        swap(&mut self.zoomed, &mut f.zoomed);
        swap(&mut self.dim, &mut f.dim);
        swap(&mut self.side, &mut f.side);
        swap(&mut self.finder, &mut f.finder);
        swap(&mut self.song_id, &mut f.song_id);
        swap(&mut self.destination, &mut f.destination);
        swap(&mut self.missing, &mut f.missing);
        swap(&mut self.original_volume, &mut f.original_volume);
        swap(&mut self.hits, &mut f.hits);
        swap(&mut self.labels, &mut f.labels);
        swap(&mut self.said, &mut f.said);
        swap(&mut self.status, &mut f.status);
        swap(&mut self.month, &mut f.month);
        swap(&mut self.keyboard, &mut f.keyboard);
        swap(&mut self.pressed, &mut f.pressed);
        swap(&mut self.scroll, &mut f.scroll);
        swap(&mut self.total, &mut f.total);
        swap(&mut self.top, &mut f.top);
        swap(&mut self.height, &mut f.height);
        swap(&mut self.list, &mut f.list);
        swap(&mut self.scrolled, &mut f.scrolled);
        swap(&mut self.over_list, &mut f.over_list);
        swap(&mut self.recording, &mut f.recording);
        swap(&mut self.tracks, &mut f.tracks);
        swap(&mut self.held, &mut f.held);
        swap(&mut self.own_tall, &mut f.own_tall);
    }
    pub fn open(&mut self, page: Page) {
        self.missing = None;
        self.own_tall = None;
        self.page = page;
        if self.wipe == crate::privacy::Wipe::Ask {
            self.wipe = Default::default()
        }
        self.recording = None;
        self.month = 0;
        self.keyboard = None;
        self.pressed = None;
        self.scroll = 0;
        self.total = 0;
        self.scrolled = None;
        self.over_list = false;
        self.find.clear();
        self.view = View::Rows;
        self.editing = None;
        self.incoming = None;
        self.moving = None;
        self.over = None;
        self.status.clear();
        // Abrir la ventana no le cambia nada a lo que haya en otro panel.
        if !page.rows() {
            self.networks.clear();
            self.talk.enter()
        }
    }
    pub fn track(&self, x: i32, y: i32) -> Option<Slider> {
        self.tracks
            .iter()
            // Los de una lista desplazada siguen existiendo fuera de la parte visible.
            .filter(|(_, k)| {
                !matches!(k, Slider::Size(_) | Slider::Option(_) | Slider::Mix(_))
                    || (self.top..self.top + self.height).contains(&y)
            })
            .find(|([l, t, w, h], _)| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
            .map(|(_, k)| *k)
    }
    /// −1 o 1 si el puntero está contra un borde de la lista.
    pub fn edge(&self, y: i32) -> i32 {
        if y < self.top + 18 {
            -1
        } else if y > self.top + self.height - 18 {
            1
        } else {
            0
        }
    }
    /// Posición de 0 a 1 en el deslizador, aunque el puntero haya salido de él.
    pub fn fraction(&self, k: Slider, x: f32) -> Option<f32> {
        let ([l, _, w, _], _) = self.tracks.iter().find(|(_, other)| *other == k)?;
        Some(((x - (l + 9) as f32) / (w - 18) as f32).clamp(0., 1.))
    }
    pub fn hover_list(&mut self, y: i32) -> bool {
        let over = self.total > self.height && (self.top..self.top + self.height).contains(&y);
        let changed = over != self.over_list;
        self.over_list = over;
        changed
    }
    fn find_hit(&self, x: i32, y: i32) -> Option<&([i32; 4], Action)> {
        self.hits
            .iter()
            .enumerate()
            .rev()
            .filter(|(i, _)| {
                (!self.list.contains(i) || (self.top..self.top + self.height).contains(&y))
                    && self.side.shows(*i, y)
            })
            .map(|(_, v)| v)
            .find(|([l, t, w, h], _)| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        self.find_hit(x, y).map(|(_, a)| a.clone())
    }
    /// Cambia el realce. Devuelve si hay que volver a dibujar.
    pub fn hover(&mut self, at: Option<(i32, i32)>, down: bool, animate: bool) -> bool {
        let area = at.and_then(|(x, y)| self.find_hit(x, y)).map(|h| h.0);
        let old = self.over.map(|o| (o.0, o.2));
        if old == area.map(|a| (a, down)) {
            return false;
        }
        // Pulsar no reinicia el realce que ya estaba.
        let start = match self.over {
            Some((a, t, _)) if Some(a) == area => t,
            _ if animate => 0.,
            _ => 1.,
        };
        self.over = area.map(|a| (a, start, down));
        true
    }
    /// Nombre y acción del botón de icono bajo el puntero.
    pub fn tip(&self, x: i32, y: i32) -> Option<&([i32; 4], String, Action)> {
        let area = self.find_hit(x, y)?.0;
        self.tips.iter().find(|t| t.0 == area)
    }
    pub fn title(&self) -> String {
        match self.page {
            Page::Folder => return self.folder.title.clone(),
            Page::Media => tr!("Música"),
            Page::Network => tr!("Red e Internet"),
            Page::Settings => tr!("Personalización"),
            Page::Backgrounds => tr!("Fondos"),
            Page::Controls => tr!("Controles"),
            Page::Mixer => tr!("Mezclador"),
            Page::Bluetooth => "Bluetooth",
            Page::Output => tr!("Salida y micrófono"),
            Page::Eject => tr!("Expulsar dispositivos"),
            Page::Notices => tr!("Avisos"),
            Page::Spaces => tr!("Espacios"),
            Page::Timer => tr!("Temporizador"),
            Page::Note => tr!("Notas"),
            Page::Weather => tr!("Clima"),
            Page::Mind => tr!("Asistente"),
            Page::Tray => tr!("Bandeja"),
            Page::Processes => tr!("Procesos en segundo plano"),
            Page::Sidebar => tr!("Accesos"),
            Page::Calendar | Page::Agenda => tr!("Calendario"),
            Page::Welcome => tr!("Bienvenida a VEIL"),
            Page::News if self.welcome.note == crate::welcome::Note::Login => {
                tr!("¿Abrir VEIL con Windows?")
            }
            Page::News if self.welcome.note == crate::welcome::Note::Bar => {
                tr!("¿Ocultar la barra de Windows?")
            }
            Page::News => {
                return say!(
                    "Qué cambió en VEIL {}",
                    "What’s new in VEIL {}",
                    env!("CARGO_PKG_VERSION")
                )
            }
            _ => tr!("Sistema"),
        }
        .into()
    }
    pub fn paint(&mut self, b: &Canvas, t: &Theme, c: &Config) {
        // La galería dice si le faltan miniaturas: en las demás páginas no queda nada pendiente.
        self.thumbs.pending = false;
        self.list = 0..0;
        self.side.list = 0..0;
        self.total = 0;
        self.height = 0;
        self.hits.clear();
        self.labels.clear();
        self.said.clear();
        self.tracks.clear();
        self.tips.clear();
        b.clear();
        let page = self.page;
        self.talk.pin = (c.mind.side != "center").then_some(c.mind.pin);
        // El lienzo está escalado: dibujar siempre en unidades lógicas.
        let (w, h) = self.size();
        if page.rows() {
            // Es una ventana de Windows: no deja ver lo de atrás y el borde lo pone él.
            b.back([0, 0, w + 2, h + 2], t)
        } else {
            b.pane([0, 0, w, h], t.radius, t.panel, t, 1.)
        }
        let mut ui = Painter {
            b,
            t,
            l: self.lay(),
            p: self,
            surface: t.soft(0.075),
        };
        let (name, close) = if page == Page::Welcome {
            let skip = Action::Welcome(crate::welcome::Do::Skip);
            (tr!("Saltar la bienvenida"), skip)
        } else {
            (tr!("Cerrar"), Action::Close)
        };
        if page.rows() {
            ui.caption()
        } else {
            ui.icon([w - 48, 9, 32, 32], "\u{e711}", name, close, false)
        }
        if !page.rows() && !matches!(page, Page::Calendar | Page::Agenda | Page::Welcome) {
            let name = ui.p.title();
            let lead = if page == Page::Mind {
                ui.p.talk.lead()
            } else {
                0
            };
            let left = 18 + lead;
            b.text(&name, [left, 9, w - 62 - left, 33], 18, t.fg, true, false);
            // El adorno del tema, si queda lugar antes de los botones.
            let x = left + 14 + b.measure(&name, 18, true);
            if x + 14 < w - 96 {
                t.charm.draw(b, [x as f32, 25.], 19., -8., t)
            }
        }
        if page == Page::Settings {
            for (i, (g, label, target)) in [
                ("\u{eb9f}", tr!("Fondos"), Page::Backgrounds),
                ("\u{e71d}", tr!("Aplicaciones"), Page::Apps),
                ("\u{e737}", tr!("Vista general"), Page::Overview),
                ("\u{e9e9}", tr!("Controles"), Page::Controls),
                ("\u{e8b7}", tr!("Accesos"), Page::Sidebar),
                ("\u{e770}", tr!("Sistema"), Page::System),
                ("\u{e70e}", tr!("Bandeja"), Page::Tray),
            ]
            .into_iter()
            .enumerate()
            {
                let area = [w - CAPTION - 292 + i as i32 * 40, 8, 36, 34];
                ui.icon(area, g, label, Action::Page(target), false);
                ui.says(
                    Role::Button,
                    State::Plain,
                    &say!("Ir a {label}", "Go to {label}"),
                    "",
                )
            }
        } else if page == Page::Backgrounds {
            let area = [w - CAPTION - 52, 8, 36, 34];
            let back = Action::Page(Page::Settings);
            ui.icon(area, "\u{e713}", tr!("Personalización"), back, false)
        } else if page.child() {
            let area = [w - 88, 9, 36, 32];
            let back = Action::Page(Page::Controls);
            ui.icon(area, "\u{e72b}", tr!("Volver a Controles"), back, false)
        } else if !matches!(
            page,
            Page::Media
                | Page::Processes
                | Page::Calendar
                | Page::Agenda
                | Page::Network
                | Page::Folder
                | Page::Note
                | Page::Weather
                | Page::Mind
                | Page::Eject
                | Page::Welcome
                | Page::News
        ) {
            let tabs = [
                ("\u{e713}", tr!("Ajustes"), Page::Settings),
                ("\u{e71d}", tr!("Aplicaciones"), Page::Apps),
                ("\u{e7f4}", tr!("Vista general"), Page::Overview),
                ("\u{e9e9}", tr!("Controles"), Page::Controls),
                ("\u{e8b7}", tr!("Accesos"), Page::Sidebar),
                ("\u{e770}", tr!("Sistema"), Page::System),
                ("\u{e70e}", tr!("Bandeja"), Page::Tray),
            ];
            let width = (w - 32) / tabs.len() as i32;
            for (i, (g, label, target)) in tabs.into_iter().enumerate() {
                ui.icon(
                    [16 + i as i32 * width, 49, width - 4, 34],
                    g,
                    label,
                    Action::Page(target),
                    target == page,
                );
                ui.tab(target == page)
            }
        }
        ui.content(c);
        if let Some(([x, y, w, h], _)) = self.keyboard.and_then(|i| self.hits.get(i)) {
            b.rect(x + 5, y + h - 3, w - 10, 2, 1, t.accent)
        }
        uia::touch(uia::PANEL)
    }
    /// Control `i`: su nombre para un lector, qué es y si quedó fuera de la parte visible.
    pub fn told(&self, i: usize) -> Option<uia::Node> {
        let ([x, y, w, h], action) = self.hits.get(i)?;
        let said = self.said.get(&i).cloned().unwrap_or_default();
        let label = self.labels.get(i).cloned().unwrap_or_default();
        let name = if said.name.is_empty() {
            label
        } else {
            said.name
        };
        let mut n = uia::Node::new(said.kind, name, [*x, *y, *w, *h], i);
        (n.help, n.state) = (said.help, said.state);
        n.off = matches!(action, Action::Disabled(_));
        n.focus = match (&self.editing, action) {
            (Some((field, _)), Action::Write(f)) => f == field,
            (_, Action::Agenda(crate::agenda::Do::Page(crate::agenda::board::Do::Field(s)))) => {
                self.keyboard == Some(i) || self.keyboard.is_none() && self.board.focus == Some(*s)
            }
            (Some(_), _) => false,
            // En el asistente se escribe sin elegir antes el campo.
            (None, Action::Mind(crate::mind::Do::Field)) => self.keyboard.is_none_or(|k| k == i),
            _ => self.keyboard == Some(i),
        };
        n.away = self.hidden(i, *y, *h);
        Some(n)
    }
    fn beyond(&self, y: i32, h: i32) -> bool {
        y + h <= self.top || y >= self.top + self.height
    }
    /// El texto que va antes del control `i` se corta con la lista.
    pub fn hidden(&self, i: usize, y: i32, h: i32) -> bool {
        self.list.contains(&i) && self.beyond(y, h) || self.side.hides(i, y, h)
    }
}

/// Ancho de los tres botones de la ventana.
const CAPTION: i32 = 3 * 46;
/// Alto de la franja de la que se agarra la ventana.
pub const HEAD: i32 = 46;
impl Painter<'_> {
    /// La franja de arriba de la ventana: su nombre y los botones de siempre.
    fn caption(&mut self) {
        let (b, t, w) = (self.b, self.t, self.b_w());
        let name = self.p.title();
        let col = if self.p.dim { t.muted } else { t.fg };
        crate::brand::logo(b, [14, 12, 26], t);
        let taken = if self.p.page == Page::Settings {
            CAPTION + 300
        } else {
            CAPTION + 60
        };
        b.text(&name, [50, 8, w - taken - 50, 34], 17, col, true, false);
        let x = 50 + b.measure(&name, 17, true);
        // El adorno del tema, si queda lugar antes de los botones.
        if x + 44 < w - taken {
            t.charm.draw(b, [(x + 14) as f32, 25.], 19., -8., t)
        }
        let zoom = if self.p.zoomed {
            ("\u{e923}", tr!("Restaurar"))
        } else {
            ("\u{e922}", tr!("Maximizar"))
        };
        for (i, ((icon, name), a)) in [
            (
                ("\u{e921}", tr!("Minimizar")),
                Action::Window(Win::Minimize),
            ),
            (zoom, Action::Window(Win::Maximize)),
            (("\u{e8bb}", tr!("Cerrar")), Action::Window(Win::Close)),
        ]
        .into_iter()
        .enumerate()
        {
            let area = [w - CAPTION + i as i32 * 46, 0, 46, HEAD];
            let over = self.p.over.filter(|o| o.0 == area);
            let mut col = col;
            if let Some((_, k, down)) = over {
                let [x, y, w, h] = area;
                if a == Action::Window(Win::Close) && !t.contrast {
                    // El rojo de todas las ventanas: se reconoce sin leer.
                    let red = if down { 0xffb3271e } else { 0xffc42b1c };
                    b.rect(x, y, w, h, 0, alpha(red, k));
                    col = 0xffff_ffff
                } else {
                    b.rect(
                        x,
                        y,
                        w,
                        h,
                        0,
                        alpha(t.fg, k * if down { 0.16 } else { 0.09 }),
                    )
                }
            }
            b.glyph(icon, area, 10, col);
            self.push(area, name, a)
        }
    }
}
/// Zona que responde al puntero. Con filas compactas el dibujo mide menos de 32, pero ella no.
fn roomy([x, y, w, h]: Area) -> Area {
    let more = (32 - h).max(0);
    [x, y - more / 2, w, h + more]
}
#[cfg(test)]
const PAGES: [Page; 24] = [
    Page::Eject,
    Page::Agenda,
    Page::Weather,
    Page::Mind,
    Page::Processes,
    Page::Bluetooth,
    Page::Output,
    Page::Welcome,
    Page::News,
    Page::Folder,
    Page::Timer,
    Page::Note,
    Page::Spaces,
    Page::Mixer,
    Page::Notices,
    Page::Backgrounds,
    Page::Calendar,
    Page::Network,
    Page::Settings,
    Page::Tray,
    Page::Media,
    Page::Controls,
    Page::Sidebar,
    Page::System,
];
/// Al pasar de un monitor a otro, cada panel entra entero y no se achica si hay lugar.
#[test]
fn settings_fill_any_window() {
    for wide in (Lay::SLIM..2600).step_by(7) {
        let l = Lay::of(wide);
        assert_eq!(l.slim, wide < Lay::WIDE);
        // La columna entra, no se estira de más y deja lugar para el nombre de cada fila.
        assert!(l.left >= 64 && l.edge <= wide - 20, "{wide}: {l:?}");
        assert!(l.edge - l.left <= Lay::MOST + 26 && l.control - l.text >= 230);
        let (cols, [w, h]) = (l.cols(), l.card(112));
        assert!(
            cols >= 3 && w >= 190 && h >= 106,
            "{wide}: {cols} de {w}×{h}"
        );
        let last = l.spot(cols - 1);
        assert!(l.text + last[0] + w <= l.edge && last[1] == 0);
        assert!(l.spot(cols) == [0, 1] && l.rows(cols + 1) == 2);
    }
    // El texto mide lo mismo mientras entre, y después achica todo junto.
    let mut p = Panel::default();
    p.open(Page::Settings);
    for (size, unit, scale) in [
        ([892, 688], 1., 1.),
        ([1920, 1040], 1., 1.),
        ([935, 700], 1.25, 1.25),
        ([561, 420], 1., 0.75),
        ([3000, 420], 1., 0.75),
    ] {
        assert_eq!(p.span(size, unit), scale, "{size:?}");
        let (w, h) = p.size();
        assert!(
            w >= Lay::SLIM && h >= Panel::least()[1],
            "{size:?}: {w}×{h}"
        );
        assert_eq!(p.buttons()[3], w);
    }
}
#[test]
fn panels_fit_every_screen() {
    let mut p = full_panel();
    let screens = [
        ([1366, 768], 1.),
        ([1920, 1080], 1.),
        ([1920, 1080], 1.25),
        ([2560, 1440], 1.5),
        ([3840, 2160], 2.),
        ([1080, 1920], 1.),
        ([1920, 1080], 2.),
    ];
    for page in PAGES {
        p.page = page;
        for ([w, h], wanted) in screens {
            // Sin la barra de Windows ni el aire de los costados.
            let room = [(w - 16) as f32, h as f32 - 48. * wanted - 16.];
            let ([pw, ph], scale) = if page.rows() {
                let a = windows_sys::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h - (48. * wanted) as i32,
                };
                let size = Panel::natural(a, wanted);
                (size, p.span(size, wanted))
            } else {
                p.measure(room, wanted)
            };
            let what = format!("{page:?} en {w}×{h} al {wanted}: {pw}×{ph}, {scale}");
            assert!(
                pw as f32 <= room[0] + 1. && ph as f32 <= room[1] + 1.,
                "{what}"
            );
            assert!(scale == wanted || wanted == 2. && scale > 1.4, "{what}");
        }
    }
}
/// Todo lo que una página puede mostrar en Personalización, con datos inventados.
#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
fn full_panel() -> Panel {
    let mut p = Panel::default();
    p.processes = crate::processes::example();
    p.sample_pages();
    p.themes = ["noche", "papel", "neon", "lavanda", "bosque"]
        .map(|id| {
            let mut file = crate::themes::find(id).unwrap();
            file.name = tr!(&file.name).to_owned();
            (id.to_owned(), file)
        })
        .into();
    p.profiles = [
        ("impulso", "Impulso", false),
        ("cristal", "Cristal", true),
        ("concentracion", "Concentración", false),
    ]
    .map(|(id, name, own)| (id.to_owned(), tr!(name).to_owned(), own))
    .into();
    p.apps = (0..20)
        .map(|i| {
            let name = format!("Aplicación de nombre bastante largo {i}");
            (i.to_string(), name, format!("veil:{i}"))
        })
        .collect();
    let (file, fixed) = crate::themes::parse(include_str!("../../assets/temas/neon.toml")).unwrap();
    p.incoming = Some(Incoming { file, fixed });
    p
}
/// Momentos del asistente que también se miran con todo el alto de la pantalla.
#[cfg(test)]
const TALL: [usize; 4] = [0, 1, 7, 12];
/// Y los momentos del asistente que se agregaron después.
#[cfg(test)]
const RICH: [usize; 9] = [21, 22, 23, 24, 25, 26, 27, 28, 29];
/// Cuántos casos hay que dibujar de una página.
#[cfg(test)]
fn cases(page: Page) -> usize {
    if page == Page::Settings {
        section::NAMES.len() + 15 + tab::NAMES.len()
    } else if page == Page::Controls {
        3
    } else if page == Page::Agenda {
        crate::agenda::sample::CASES.len()
    } else if page == Page::Mind {
        17 + TALL.len() + RICH.len()
    } else if matches!(
        page,
        Page::Folder | Page::Welcome | Page::Bluetooth | Page::Eject
    ) {
        4
    } else if matches!(
        page,
        Page::Calendar | Page::News | Page::Notices | Page::Spaces | Page::Timer | Page::Output
    ) {
        2
    } else {
        1
    }
}
/// Dibuja un caso y comprueba que nada mida menos de lo cómodo, se pise ni salga.
#[cfg(test)]
fn check_page(p: &mut Panel, t: &Theme, c: &Config, case: usize, wanted: f32) {
    let page = p.page;
    let last = section::NAMES.len() - 1;
    p.section = case.min(last);
    p.scroll = 0;
    p.find.clear();
    p.view = match case.saturating_sub(last) {
        1 => View::Pick(Pick::Menu),
        2 => View::Clicks(crate::modules::Module::Sound),
        3 => View::App(0),
        4 => View::Incoming,
        5 => View::Pick(Pick::App),
        7 => View::Rule(0),
        8 => View::Pick(Pick::Extra),
        9 => View::Pick(Pick::Corner(0)),
        10 => View::Pick(Pick::Quiet),
        11 => View::About,
        12 => View::Flow(0),
        13 => View::Pick(Pick::Model),
        14 => View::Palette,
        _ => View::Rows,
    };
    // Las demás pestañas de Apariencia; la primera ya se vio con su sección.
    p.tab = case.saturating_sub(last + 12);
    if p.tab > 0 || p.view == View::Palette {
        p.section = section::LOOK
    }
    if case == last + 6 {
        p.find = "a".into()
    }
    p.undo = (case.is_multiple_of(2), true);
    p.notice = Some(std::time::Instant::now());
    if page == Page::Controls {
        p.sample_controls(case, c)
    }
    if matches!(page, Page::Bluetooth | Page::Output) {
        p.sample_devices(case)
    }
    if page == Page::Eject {
        p.sample_drives(case)
    }
    let mut c = c.clone();
    let tall = case.checked_sub(17).filter(|_| page == Page::Mind);
    if page == Page::Mind {
        p.sample_mind(tall.map_or(case, |i| match TALL.get(i) {
            Some(n) => *n,
            None => RICH[i - TALL.len()],
        }))
    }
    if page == Page::Settings && case >= last + 12 {
        // Conexiones con todo encendido: andando y con errores.
        p.section = section::LINKS;
        p.show_links(&mut c, case == last + 15)
    } else {
        p.web = Default::default()
    }
    c.notices.on = case > 0;
    if page == Page::Spaces {
        p.sample_spaces(case, &mut c)
    }
    if matches!(page, Page::Folder | Page::Timer) {
        p.sample_short(case)
    }
    if matches!(page, Page::Welcome | Page::News) {
        p.sample_welcome(case)
    }
    if p.view == View::Palette {
        // Un tema con las dos versiones, para que estén todos los controles.
        c.theme = "noche".into();
        p.tint.role = crate::themes::Role::ALL[case % 5].0
    }
    if matches!(page, Page::Agenda | Page::Calendar) {
        // El chico: un día con de todo, y uno sin nada.
        let case = if page == Page::Calendar {
            case * 10
        } else {
            case
        };
        p.board = crate::agenda::sample::board(case, &c)
    }
    let c = &c;
    p.settle(c);
    if tall.is_some() {
        p.stretch(Some(980))
    }
    let ([w, h], scale) = p.measure([1350., 752.], wanted);
    let b = Canvas::new(w, h);
    b.scale(scale);
    p.paint(&b, t, c);
    assert!(b.w <= 1366 && b.h <= 768);
    let (width, height) = p.size();
    // Un lector distingue dos controles por lo que dicen: el mismo nombre es el mismo control.
    let mut names = std::collections::HashMap::new();
    for i in 0..p.hits.len() {
        let n = p.told(i).unwrap();
        let what = format!("{page:?} {case}: {n:?}");
        assert!(n.name.chars().any(|c| c.is_alphanumeric()), "{what}");
        assert!(
            !n.name.ends_with(": sí") && !n.name.ends_with(": no"),
            "{what}"
        );
        let a = &p.hits[i].1;
        let same = names.insert((n.name.clone(), format!("{:?}", n.kind)), a.clone());
        // Dos resultados de la búsqueda de ajustes sí pueden llamarse igual en la misma sección.
        let found = matches!(a, Action::Jump(..));
        assert!(found || same.is_none_or(|b| b == *a), "dos veces {what}");
    }
    for (i, ([x, y, w, h], a)) in p.hits.iter().enumerate() {
        let what = format!("{page:?} {case} ×{wanted}: {a:?} {:?}", [x, y, w, h]);
        assert!(*h >= 32 && *w >= 24, "{what}");
        assert!(*x >= 0 && x + w <= width, "{what}");
        assert!(p.list.contains(&i) || *y >= 0 && y + h <= height, "{what}");
        for (j, ([l, top, width, height], other)) in p.hits[..i].iter().enumerate() {
            let apart = x + w <= *l || l + width <= *x;
            if p.list.contains(&i) != p.list.contains(&j) {
                // La lista se recorta: lo de afuera va por encima, por debajo o al lado.
                let (t, h) = if p.list.contains(&i) {
                    (top, height)
                } else {
                    (y, h)
                };
                assert!(
                    apart || t + h <= p.top || *t >= p.top + p.height,
                    "{what} y {other:?}"
                );
                continue;
            }
            assert!(
                apart || y + h <= *top || top + height <= *y,
                "{what} y {other:?}"
            )
        }
    }
}
#[test]
fn panel_bounds() {
    crate::draw::init();
    let c = Config::parse(include_str!("../../config.example.toml")).unwrap();
    let t = Theme::new(&c, "");
    let mut p = full_panel();
    for page in PAGES {
        p.open(page);
        for case in 0..cases(page) {
            check_page(&mut p, &t, &c, case, 1.5)
        }
    }
    p.open(Page::Tray);
    p.rows = (0..50).map(|i| i.to_string()).collect();
    let b = Canvas::new(518, 504);
    p.paint(&b, &t, &c);
    assert_eq!(p.list.len(), 50);
    p.keyboard = Some(p.list.end - 1);
    p.reveal();
    p.paint(&b, &t, &c);
    let ([x, y, _, _], a) = &p.hits[p.list.end - 1];
    assert_eq!(p.hit(*x, *y), Some(a.clone()));
    assert!(!matches!(p.hit(29, 99), Some(Action::Tray(..))));
}
/// En inglés no queda español a la vista ni se corta un texto fijo que en español entra.
#[test]
fn english_pages_are_whole() {
    use crate::lang_test::{fixed, stray, CUT, SEEN};
    crate::draw::init();
    let c = Config::factory();
    let t = Theme::new(&c, "");
    let draw = |language: &str| {
        crate::lang::set(language);
        CUT.take();
        SEEN.take();
        // El nombre de una regla queda guardado en el idioma en que se creó.
        let mut c = c.clone();
        c.rules = crate::rules::examples();
        let mut p = full_panel();
        for page in PAGES {
            p.open(page);
            for case in 0..cases(page) {
                check_page(&mut p, &t, &c, case, 1.)
            }
        }
        (CUT.take(), SEEN.take())
    };
    let (cut, seen) = draw("en");
    assert!(seen.len() > 600, "{}", seen.len());
    let left: Vec<_> = seen.iter().filter(|s| stray(s)).collect();
    let cut: Vec<_> = cut.iter().filter(|s| fixed(&s.0)).collect();
    let (before, _) = draw("es");
    let known = before
        .iter()
        .filter(|s| crate::lang::tr(&s.0) == s.0)
        .count();
    println!("en español no entran {known} de {}", before.len());
    assert!(
        left.is_empty() && cut.is_empty(),
        "sin traducir {left:#?}\ncortados {cut:#?}"
    );
}
/// Cada medida en sus dos extremos, con las páginas, la barra y el dock.
#[test]
fn every_size_fits() {
    crate::draw::init();
    let modes = [("compact", false), ("wide", false), ("normal", true)];
    let mut all: Vec<_> = knob::all()
        .flat_map(|k| [0., 1.].map(|v| (format!("{k:?} {v}"), vec![(k, v)], modes[0])))
        .collect();
    // Todo chico, el texto al 150 % y todo grande, con cada densidad.
    for mode in modes {
        for (name, list) in [
            (
                "chico",
                [(Knob::TextScale, 0.), (Knob::PanelScale, 0.)].as_slice(),
            ),
            ("texto", &[(Knob::TextScale, 1.)]),
            ("grande", &[(Knob::TextScale, 1.), (Knob::PanelScale, 1.)]),
        ] {
            all.push((format!("{name} {mode:?}"), list.to_vec(), mode))
        }
    }
    let work = std::sync::Mutex::new(all.into_iter());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                let mut p = full_panel();
                loop {
                    let Some((name, list, (density, touch))) = work.lock().unwrap().next() else {
                        break;
                    };
                    let mut c = Config::factory();
                    for (k, v) in list {
                        k.place(&mut c, v)
                    }
                    (c.density, c.touch) = (density.into(), touch);
                    c.menus.density = density.into();
                    let t = Theme::with(&c, "", true);
                    println!("{name}");
                    for page in PAGES {
                        p.open(page);
                        for case in 0..cases(page) {
                            check_page(&mut p, &t, &c, case, c.panel_scale * c.text())
                        }
                    }
                    for edge in ["bottom", "left"] {
                        c.dock_edge = edge.into();
                        let l = crate::dock::Layout::new(&c, 30, 756, 1.);
                        assert!(l.long <= 756 && l.count > 0, "{name}");
                    }
                }
            });
        }
    });
}
