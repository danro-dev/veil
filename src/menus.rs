//! Contenido de cada menú y lo que la persona cambió de él. La ventana está en `menu.rs`.
use crate::{
    catalog::{self, Toggle},
    media::Order,
    modules::{self, Module},
    system::Command as System,
    Action, Config, Entry, Knob, Page, WindowId,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Tabla de config.toml y nombre visible.
pub const KINDS: [(&str, &str); 10] = [
    ("dock", "Aplicación"),
    ("dock_back", "Dock"),
    ("flower", "Logo"),
    ("bar_back", "Barra"),
    ("media", "Música"),
    ("sound", "Sonido"),
    ("clock", "Reloj"),
    ("net", "Red"),
    ("battery", "Batería"),
    ("load", "Sistema"),
];
/// La tabla de config.toml de cada uno, en el mismo orden.
pub const KEYS: [&str; KINDS.len()] = [
    "menus.dock",
    "menus.dock_back",
    "menus.flower",
    "menus.bar_back",
    "menus.media",
    "menus.sound",
    "menus.clock",
    "menus.net",
    "menus.battery",
    "menus.load",
];
/// Una fila y su nombre corto, en español y en inglés.
type Quick = (&'static str, [&'static str; 2]);
/// Las filas de cada menú que suben a los botones de arriba, con un nombre corto.
const STRIPS: [(&str, &[Quick]); 5] = [
    (
        "dock",
        &[
            ("app.nueva", ["Nueva", "New"]),
            ("app.carpeta", ["Carpeta", "Folder"]),
            ("app.minimizar", ["Minimizar", "Minimize"]),
            ("app.fijar", ["Fijar", "Pin"]),
            ("app.cerrar", ["Cerrar", "Close"]),
        ],
    ),
    (
        "flower",
        &[
            ("flor.controles", ["Controles", "Controls"]),
            ("flor.avisos", ["Avisos", "Alerts"]),
            ("flor.oscuro", ["Oscuro", "Dark"]),
            ("flor.captura", ["Recorte", "Snip"]),
            ("flor.bloquear", ["Bloquear", "Lock"]),
        ],
    ),
    (
        "media",
        &[
            ("musica.anterior", ["Anterior", "Previous"]),
            ("musica.pausa", ["Pausa", "Pause"]),
            ("musica.siguiente", ["Siguiente", "Next"]),
        ],
    ),
    (
        "sound",
        &[
            ("sonido.bajar", ["Bajar", "Down"]),
            ("sonido.silenciar", ["Silencio", "Mute"]),
            ("sonido.subir", ["Subir", "Up"]),
        ],
    ),
    (
        "dock_back",
        &[
            ("dock.lanzador", ["Lanzador", "Launcher"]),
            ("dock.escritorio", ["Escritorio", "Desktop"]),
            ("dock.tareas", ["Tareas", "Tasks"]),
            ("dock.captura", ["Recorte", "Snip"]),
        ],
    ),
];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Arrange {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
}
impl Arrange {
    fn plain(&self) -> bool {
        self.hide.is_empty() && self.order.is_empty()
    }
}
/// Fila propia. Solo un identificador del catálogo o la ruta de un `.exe` o `.lnk`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Custom {
    pub menu: String,
    pub title: String,
    pub action: String,
}
impl Custom {
    /// Nunca un comando con argumentos ni una ruta de red.
    fn resolve(&self) -> Option<(&'static str, Action)> {
        if let Some(item) = catalog::all().into_iter().find(|i| i.id == self.action) {
            return Some((item.glyph(), item.action));
        }
        program(&self.action).then(|| ("\u{e8e5}", Action::Launch(self.action.clone())))
    }
}
/// Ruta local y completa a un `.exe` o `.lnk`, sin nada más.
pub fn program(path: &str) -> bool {
    let kind = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    Path::new(path).is_absolute()
        && !path.starts_with(r"\\")
        && !path.contains('"')
        && !path.to_lowercase().contains(".exe ")
        && matches!(kind.as_deref(), Some("exe" | "lnk"))
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Menus {
    pub density: String,
    pub icons: bool,
    pub shortcuts: bool,
    pub delay: i32,
    pub radius: i32,
    /// De qué es el menú, arriba de todo.
    pub head: bool,
    /// Lo más usado como botones con icono, debajo del encabezado.
    pub quick: bool,
    /// Los iconos llevan el color de acento.
    pub tint: bool,
    /// Cómo se marca la fila señalada: soft, accent o line.
    pub mark: String,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub dock: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub dock_back: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub flower: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub bar_back: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub media: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub sound: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub clock: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub net: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub battery: Arrange,
    #[serde(skip_serializing_if = "Arrange::plain")]
    pub load: Arrange,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom: Vec<Custom>,
}
impl Default for Menus {
    fn default() -> Self {
        Self {
            density: "normal".into(),
            icons: true,
            shortcuts: true,
            delay: 180,
            radius: -1,
            head: true,
            quick: true,
            tint: false,
            mark: "soft".into(),
            dock: Arrange::default(),
            dock_back: Arrange::default(),
            flower: Arrange::default(),
            bar_back: Arrange::default(),
            media: Arrange::default(),
            sound: Arrange::default(),
            clock: Arrange::default(),
            net: Arrange::default(),
            battery: Arrange::default(),
            load: Arrange::default(),
            custom: vec![],
        }
    }
}
impl Menus {
    pub fn of(&mut self, kind: &str) -> &mut Arrange {
        match kind {
            "dock" => &mut self.dock,
            "dock_back" => &mut self.dock_back,
            "flower" => &mut self.flower,
            "bar_back" => &mut self.bar_back,
            "media" => &mut self.media,
            "sound" => &mut self.sound,
            "net" => &mut self.net,
            "battery" => &mut self.battery,
            "load" => &mut self.load,
            _ => &mut self.clock,
        }
    }
    pub fn get(&self, kind: &str) -> &Arrange {
        match kind {
            "dock" => &self.dock,
            "dock_back" => &self.dock_back,
            "flower" => &self.flower,
            "bar_back" => &self.bar_back,
            "media" => &self.media,
            "sound" => &self.sound,
            "net" => &self.net,
            "battery" => &self.battery,
            "load" => &self.load,
            _ => &self.clock,
        }
    }
    /// Alto de fila en unidades lógicas.
    pub fn row(&self, touch: bool) -> i32 {
        match self.density.as_str() {
            _ if touch => 44,
            "compact" => 28,
            "wide" => 42,
            _ => 34,
        }
    }
}
/// Filas que no se pueden ocultar: siempre queda una salida.
pub fn fixed(id: &str) -> bool {
    matches!(id, "flor.ajustes" | "flor.salir" | "menu.personalizar" | "")
}

#[derive(Clone)]
pub enum Command {
    Run(Action),
    App(u32),
    Power(usize),
    Move(isize),
    Customize(&'static str),
    Ignore(String),
    Window(WindowId),
    Module(Module),
    Zone(String),
    EditBar,
    Sub(Vec<Item>),
    Slide(Knob),
    Line,
    /// De qué es el menú. No se elige.
    Head(Art),
    /// Botones con icono, uno al lado del otro.
    Strip(Vec<Item>),
    /// Lleva la ventana de la aplicación a una zona de la pantalla.
    Place(crate::spaces::Area),
    /// La aplicación se queda por encima de las demás, o deja de estarlo.
    Above(bool),
    /// Minimiza lo que no es de la aplicación.
    Alone,
}
/// Lo que acompaña al encabezado.
#[derive(Clone)]
pub enum Art {
    Glyph(&'static str),
    /// Icono de un programa, por su ruta.
    App(String),
    Logo,
    Cover(std::sync::Arc<crate::media::Cover>),
}
#[derive(Clone)]
pub struct Item {
    /// Identificador estable para ocultar y ordenar.
    pub id: &'static str,
    /// Las filas de distinto grupo se separan con una línea.
    group: u8,
    pub title: String,
    pub icon: &'static str,
    /// Símbolo en la tira de botones, si no es el de la fila.
    pub face: &'static str,
    pub hint: String,
    pub command: Command,
    /// Pregunta que hay que confirmar antes de ejecutar.
    pub ask: Option<String>,
    pub on: Option<bool>,
}
impl Item {
    pub fn new(id: &'static str, title: &str, icon: &'static str, command: Command) -> Self {
        Self {
            id,
            group: 0,
            title: title.into(),
            icon,
            face: "",
            hint: String::new(),
            command,
            ask: None,
            on: None,
        }
    }
    fn run(id: &'static str, title: &str, icon: &'static str, a: Action) -> Self {
        Self::new(id, title, icon, Command::Run(a))
    }
    fn sub(id: &'static str, title: &str, icon: &'static str, items: Vec<Self>) -> Self {
        Self::new(id, title, icon, Command::Sub(items))
    }
    fn check(id: &'static str, title: &str, on: bool, command: Command) -> Self {
        let mut row = Self::new(id, title, if on { "\u{e73e}" } else { "" }, command);
        row.on = Some(on);
        row
    }
    fn toggle(id: &'static str, title: &str, key: Toggle, c: &Config) -> Self {
        Self::check(id, title, key.get(c), Command::Run(Action::Toggle(key)))
    }
    /// Con símbolo propio en la tira de botones, donde no va una tilde.
    fn drawn(mut self, icon: &'static str) -> Self {
        self.face = icon;
        self
    }
    pub fn at(mut self, group: u8) -> Self {
        self.group = group;
        self
    }
    pub fn asking(mut self, question: String) -> Self {
        self.ask = Some(question);
        self
    }
    pub fn line(&self) -> bool {
        matches!(self.command, Command::Line)
    }
    /// No se puede señalar.
    pub fn still(&self) -> bool {
        matches!(self.command, Command::Line | Command::Head(_))
    }
    /// Encabezado: nombre y detalle.
    pub fn head(title: &str, detail: &str, art: Art) -> Self {
        let mut row = Self::new("menu.encabezado", title, "", Command::Head(art));
        row.hint = detail.into();
        row
    }
    pub fn disabled(&self) -> bool {
        matches!(self.command, Command::Run(Action::Disabled(_)))
    }
}
/// Oculta y ordena. `order` nombra lo que va primero; el resto conserva el orden de fábrica.
pub fn arrange(mut rows: Vec<Item>, a: &Arrange) -> Vec<Item> {
    rows.retain(|r| fixed(r.id) || !a.hide.iter().any(|id| id == r.id));
    rows.sort_by_key(|r| {
        a.order
            .iter()
            .position(|id| id == r.id)
            .unwrap_or(usize::MAX)
    });
    rows
}
/// Suma filas, cada una al final de su grupo.
pub fn with(mut rows: Vec<Item>, more: &[Item]) -> Vec<Item> {
    for item in more {
        let at = rows.iter().rposition(|r| r.group <= item.group);
        rows.insert(at.map_or(0, |i| i + 1), item.clone())
    }
    rows
}
pub fn copy_path(path: &str) -> Item {
    let copy = Action::Copy(path.into());
    Item::run("buscar.ruta", tr!("Copiar ruta"), "\u{e8c8}", copy).at(1)
}
pub fn leave_folder(i: usize, path: &str) -> Item {
    let leave = Action::LeaveFolder(i, path.into());
    Item::run(
        "buscar.sacar",
        tr!("Quitar de la carpeta"),
        "\u{e8de}",
        leave,
    )
    .at(2)
}
/// Carpeta del lanzador.
pub fn folder(i: usize) -> Vec<Item> {
    vec![
        Item::run("", tr!("Abrir carpeta"), "\u{e8b7}", Action::Folder(i)),
        Item::run(
            "",
            tr!("Cambiar nombre…"),
            "\u{e70f}",
            Action::RenameFolder(i),
        ),
        Item::run("", tr!("Deshacer carpeta"), "\u{e74d}", Action::Unfold(i))
            .at(1)
            .asking(tr!("¿Deshacerla?").into()),
    ]
}
pub fn clip(clip: &crate::clips::Clip, paused: bool) -> Vec<Item> {
    use crate::clips::Do;
    let run = |title: &str, icon, what| Item::run("", title, icon, Action::Clip(what));
    let (fix, icon) = if clip.fixed {
        (tr!("Dejar de fijar"), "\u{e77a}")
    } else {
        (tr!("Fijar arriba"), "\u{e718}")
    };
    let pause = if paused {
        tr!("Volver a guardar")
    } else {
        tr!("Pausar 10 minutos")
    };
    vec![
        Item::run("", tr!("Copiar"), "\u{e8c8}", Action::Paste(clip.id)),
        run(fix, icon, Do::Fix(clip.id)),
        run(tr!("Borrar"), "\u{e74d}", Do::Drop(clip.id)).at(1),
        run(tr!("Borrar todo"), "\u{e74d}", Do::Clear)
            .at(1)
            .asking(tr!("¿Borrar lo no fijado?").into()),
        run(pause, "\u{e769}", Do::Pause).at(2),
    ]
}
/// Menú de un widget. `note` es el archivo con lo que se escribió en él.
pub fn widget(id: &str, note: Option<&std::path::Path>, c: &Config) -> Vec<Item> {
    use crate::panel::Do;
    let run = |title: &str, icon, what| Item::run("", title, icon, Action::Desk(what));
    let mut out = vec![
        run(tr!("Opciones…"), "\u{e713}", Do::Options(id.into())),
        run(
            tr!("Mover y ordenar…"),
            "\u{e70f}",
            Do::Edit(Some(id.into())),
        ),
    ];
    if let Some(path) = note.filter(|p| p.exists()) {
        let show = Action::Reveal(path.to_string_lossy().into_owned());
        out.push(Item::run("", tr!("Mostrar el archivo"), "\u{e8b7}", show))
    }
    out.push(Item::toggle("", tr!("Mostrar los widgets"), Toggle::Desk, c).at(1));
    out.push(
        run(tr!("Quitar"), "\u{e74d}", Do::Remove(id.into()))
            .at(1)
            .asking(tr!("¿Quitarlo?").into()),
    );
    out
}
/// Lo que se puede hacer con una fila del buscador que no es una aplicación.
pub fn result(action: &Action, finder: &crate::search::Finder) -> Vec<Item> {
    let run = |title: &str, icon, a: Action| Item::run("", title, icon, a);
    match action {
        Action::File(path) => {
            let mut open = run(tr!("Abrir"), "\u{e8a5}", action.clone());
            if crate::files::runs(path) {
                open = open.asking(tr!("Es un programa. ¿Abrirlo?").into())
            }
            vec![
                open,
                run(
                    tr!("Mostrar en carpeta"),
                    "\u{e8b7}",
                    Action::Reveal(path.clone()),
                ),
                run(tr!("Copiar ruta"), "\u{e8c8}", Action::Copy(path.clone())),
            ]
        }
        Action::Web(text) => vec![
            run(tr!("Buscar"), "\u{e774}", action.clone()),
            run(
                tr!("Copiar dirección"),
                "\u{e8c8}",
                Action::Copy(finder.address(text)),
            ),
        ],
        Action::Copy(_) => vec![run(tr!("Copiar"), "\u{e8c8}", action.clone())],
        Action::Query(_) => vec![],
        Action::Mind(crate::mind::Do::Ask(_)) => {
            vec![run(tr!("Preguntar"), crate::mind::GLYPH, action.clone())]
        }
        a if catalog::title(a).is_some() => vec![
            run(tr!("Ejecutar"), "\u{e768}", a.clone()),
            run(
                tr!("Asignar atajo…"),
                "\u{e765}",
                Action::Settings(crate::panel::section::KEYS),
            ),
        ],
        a => vec![run(tr!("Abrir"), "\u{e8a7}", a.clone())],
    }
}
/// Sube a una tira de botones las filas más usadas. Con una sola no vale la pena.
fn strip(kind: &str, rows: &mut Vec<Item>) -> Option<Item> {
    let (_, picks) = STRIPS.iter().find(|s| s.0 == kind)?;
    let fits = |r: &Item, id: &str| {
        r.id == id && r.ask.is_none() && !r.disabled() && !matches!(r.command, Command::Sub(_))
    };
    let found: Vec<_> = picks
        .iter()
        .filter(|(id, _)| rows.iter().any(|r| fits(r, id)))
        .collect();
    if found.len() < 2 {
        return None;
    }
    let mut items = vec![];
    for (id, short) in found {
        let mut item = rows.remove(rows.iter().position(|r| r.id == *id)?);
        // El nombre entero queda para los lectores de pantalla.
        item.hint = crate::lang::pick(short[0], short[1]).into();
        items.push(item)
    }
    let all = Command::Strip(items);
    Some(Item::new("menu.accesos", tr!("Accesos rápidos"), "", all))
}
/// Menú terminado: preferencias, filas propias, atajos, separadores y la fila final.
pub fn finish(kind: &'static str, rows: Vec<Item>, c: &Config) -> Vec<Item> {
    let none = Arrange::default();
    let a = if kind.is_empty() {
        &none
    } else {
        c.menus.get(kind)
    };
    let mut rows = arrange(rows, a);
    let top = if c.menus.quick {
        strip(kind, &mut rows)
    } else {
        None
    };
    for custom in c.menus.custom.iter().filter(|v| v.menu == kind) {
        if let Some((icon, action)) = custom.resolve() {
            rows.push(Item::run("propia", &custom.title, icon, action).at(8))
        }
    }
    // Los menús de las filas del buscador no se personalizan.
    if !kind.is_empty() {
        rows.push(
            Item::new(
                "menu.personalizar",
                tr!("Personalizar este menú…"),
                "\u{e70f}",
                Command::Customize(kind),
            )
            .at(9),
        );
    }
    let names = catalog::all();
    for row in &mut rows {
        if let Command::Run(action) = &row.command {
            if let Some(key) = names
                .iter()
                .find(|i| &i.action == action)
                .and_then(|i| c.hotkeys.get(i.id))
            {
                row.hint = crate::hotkey::shown(key)
            }
        }
    }
    let plain = a.order.is_empty();
    let mut out: Vec<Item> = Vec::with_capacity(rows.len() + 6);
    if let Some(top) = top {
        out.push(top);
        out.push(Item::new("", "", "", Command::Line))
    }
    for row in rows {
        let split = |last: &Item| last.group != row.group && (plain || row.group >= 8);
        if out.last().is_some_and(split) {
            out.push(Item::new("", "", "", Command::Line))
        }
        out.push(row)
    }
    out
}
/// Pone el encabezado, si está pedido. Sin botones debajo, lo separa una línea.
pub fn crown(mut rows: Vec<Item>, head: Option<Item>, c: &Config) -> Vec<Item> {
    if let Some(head) = head.filter(|_| c.menus.head) {
        let strip = matches!(rows.first(), Some(r) if matches!(r.command, Command::Strip(_)));
        if !strip {
            rows.insert(0, Item::new("", "", "", Command::Line))
        }
        rows.insert(0, head)
    }
    rows
}

pub fn dock_back(c: &Config) -> Vec<Item> {
    vec![
        Item::new(
            "dock.tamano",
            tr!("Tamaño de iconos"),
            "\u{e7f4}",
            Command::Slide(Knob::Size),
        ),
        Item::new(
            "dock.ampliacion",
            tr!("Ampliación"),
            "\u{e8a3}",
            Command::Slide(Knob::Zoom),
        ),
        Item::sub(
            "dock.borde",
            tr!("Borde de la pantalla"),
            "\u{e90c}",
            [
                (crate::lang::pick("Abajo", "Bottom"), "bottom"),
                (tr!("Izquierda"), "left"),
                (tr!("Derecha"), "right"),
            ]
            .map(|(label, v)| {
                let run = Command::Run(Action::Set("dock_edge", v));
                Item::check("", label, c.dock_edge == v, run)
            })
            .into(),
        ),
        Item::toggle("dock.tapado", tr!("Ocultar si lo tapan"), Toggle::Hide, c),
        Item::sub(
            "dock.agregar",
            tr!("Agregar al dock"),
            "\u{e710}",
            crate::extras::NEW
                .map(|(title, icon, what)| Item::run("", tr!(title), icon, Action::Extra(what)))
                .into(),
        ),
        Item::run(
            "dock.lanzador",
            tr!("Lanzador"),
            "\u{e71d}",
            Action::Page(Page::Launcher),
        )
        .at(1),
        Item::run(
            "dock.escritorio",
            tr!("Mostrar escritorio"),
            "\u{e8fc}",
            Action::System(System::Desktop),
        )
        .at(1),
        Item::run(
            "dock.tareas",
            tr!("Administrador de tareas"),
            "\u{e9d9}",
            Action::System(System::TaskManager),
        )
        .at(1),
        snip("dock.captura").at(1),
        dresses(c).at(2),
        Item::new(
            "dock.personalizar",
            tr!("Personalizar dock"),
            "\u{e713}",
            Command::Run(Action::Settings(crate::panel::section::DOCK)),
        )
        .at(2),
    ]
}
fn snip(id: &'static str) -> Item {
    let tool = Action::Launch("ms-screenclip:".into());
    Item::run(id, tr!("Recortar la pantalla"), "\u{e7a8}", tool)
}
/// Cambiar de tema sin abrir Personalización.
fn dresses(c: &Config) -> Item {
    let mut list: Vec<_> = crate::themes::list()
        .into_iter()
        .map(|(id, file)| {
            let on = c.theme == id;
            Item::check("", &file.name, on, Command::Run(Action::Theme(id)))
        })
        .collect();
    let more = Action::Settings(crate::panel::section::LOOK);
    list.push(Item::run("", tr!("Ver con miniaturas…"), "\u{e790}", more).at(1));
    Item::sub("tema.elegir", tr!("Tema"), "\u{e790}", list)
}
/// `recent` es `None` si la aplicación no publica recientes, o la lista leída hasta ahora.
pub fn application(app: &Entry, recent: Option<&[String]>) -> Vec<Item> {
    let mut rows = vec![];
    for w in &app.windows {
        rows.push(Item::new(
            "app.ventanas",
            &w.title,
            "\u{e737}",
            Command::Window(w.id),
        ))
    }
    if let Some(paths) = recent {
        let documents = paths
            .iter()
            .map(|path| {
                let title = Path::new(path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                Item::run("", &title, "\u{e8a5}", Action::Launch(path.clone()))
            })
            .collect::<Vec<_>>();
        rows.push(if documents.is_empty() {
            Item::run(
                "app.recientes",
                tr!("Recientes"),
                "\u{e823}",
                Action::Disabled(tr!("Consultando")),
            )
        } else {
            Item::sub("app.recientes", tr!("Recientes"), "\u{e823}", documents)
        })
    }
    let n = app.windows.len();
    if n > 0 {
        use crate::spaces::Area;
        let zones: [(&str, &str, Area); 8] = [
            ("Mitad izquierda", "\u{e90c}", [0., 0., 0.5, 1.]),
            ("Mitad derecha", "\u{e90d}", [0.5, 0., 0.5, 1.]),
            ("Dos tercios", "\u{e745}", [0., 0., 2. / 3., 1.]),
            ("Arriba a la izquierda", "\u{e744}", [0., 0., 0.5, 0.5]),
            ("Arriba a la derecha", "\u{e744}", [0.5, 0., 0.5, 0.5]),
            ("Abajo a la izquierda", "\u{e744}", [0., 0.5, 0.5, 0.5]),
            ("Abajo a la derecha", "\u{e744}", [0.5, 0.5, 0.5, 0.5]),
            ("Al centro", "\u{e73f}", [0.15, 0.1, 0.7, 0.8]),
        ];
        let zones = zones
            .into_iter()
            .map(|(name, icon, area)| Item::new("", tr!(name), icon, Command::Place(area)));
        rows.push(Item::sub(
            "app.acomodar",
            tr!("Acomodar"),
            "\u{e9a6}",
            zones.collect(),
        ));
        rows.push(Item::new(
            "app.minimizar",
            tr!("Minimizar"),
            "\u{e921}",
            Command::App(5),
        ));
        let all = [
            (6, tr!("Maximizar"), "\u{e922}"),
            (7, tr!("Restaurar"), "\u{e923}"),
        ]
        .into_iter()
        .map(|(n, title, icon)| Item::new("", title, icon, Command::App(n)))
        .collect();
        let name = if n == 1 {
            tr!("Ventana")
        } else {
            tr!("Todas las ventanas")
        };
        rows.push(Item::sub("app.ventana", name, "\u{e7c4}", all));
        let targets = crate::displays()
            .into_iter()
            .enumerate()
            .map(|(i, d)| {
                Item::new(
                    "",
                    &say!("Pantalla {}", "Display {}", i + 1),
                    "\u{e7f4}",
                    Command::Move(d.id),
                )
            })
            .collect::<Vec<_>>();
        if targets.len() > 1 {
            rows.push(Item::sub(
                "app.mover",
                tr!("Mover ventanas a"),
                "\u{e7f4}",
                targets,
            ))
        }
    }
    if let Some(w) = app.windows.first() {
        let above = crate::shell::above(w.id);
        let pin = Command::Above(!above);
        rows.push(Item::check("app.encima", tr!("Siempre encima"), above, pin).at(1));
        let alone = tr!("Minimizar las demás");
        rows.push(Item::new("app.otras", alone, "\u{e921}", Command::Alone).at(1))
    }
    for (id, n, title, icon) in [
        ("app.nueva", 1, tr!("Nueva ventana"), "\u{e710}"),
        (
            "app.administrador",
            9,
            tr!("Abrir como administrador"),
            "\u{ea18}",
        ),
        ("app.carpeta", 10, tr!("Mostrar en carpeta"), "\u{e8b7}"),
    ] {
        // Una aplicación de la Store no tiene carpeta ni se abre como administrador.
        if n == 1 || crate::apps::packaged(&app.path).is_none() {
            rows.push(Item::new(id, title, icon, Command::App(n)).at(1))
        }
    }
    let look = Action::App(app.key.clone());
    rows.push(Item::run("app.aspecto", tr!("Icono y nombre…"), "\u{e70f}", look).at(2));
    let (pin, icon) = if app.pinned {
        (tr!("Quitar del dock"), "\u{e77a}")
    } else {
        (tr!("Fijar en el dock"), "\u{e718}")
    };
    rows.push(Item::new("app.fijar", pin, icon, Command::App(2)).at(2));
    rows.push(
        Item::new(
            "app.restaurar",
            tr!("Restaurar anclados de Windows"),
            "\u{e72c}",
            Command::App(3),
        )
        .at(2),
    );
    if n > 0 {
        let (title, question) = if n == 1 {
            (tr!("Cerrar ventana"), None)
        } else {
            (
                tr!("Cerrar todas"),
                Some(say!("¿Cerrar {n} ventanas?", "Close {n} windows?")),
            )
        };
        let mut close = Item::new("app.cerrar", title, "\u{e711}", Command::App(8)).at(3);
        close.ask = question;
        rows.push(close)
    }
    rows
}
fn power() -> Vec<Item> {
    vec![
        Item::new("", tr!("Suspender"), "\u{e708}", Command::Power(1)),
        Item::new("", tr!("Reiniciar"), "\u{e777}", Command::Power(2))
            .asking(tr!("¿Reiniciar?").into()),
        Item::new("", tr!("Apagar"), "\u{e7e8}", Command::Power(3)).asking(tr!("¿Apagar?").into()),
    ]
}
/// `profiles` son identificador, nombre y si es propio.
pub fn flower(c: &Config, profiles: &[(String, String, bool)]) -> Vec<Item> {
    let looks = profiles
        .iter()
        .map(|(id, name, _)| {
            let run = Command::Run(Action::Profile(id.clone()));
            Item::check("", name, c.profile == *id, run)
        })
        .collect();
    let tasks = catalog::LINKS
        .into_iter()
        .map(|(label, key)| Item::run("", tr!(label), "\u{e7f4}", Action::System(key)))
        .collect();
    let open = |i| Action::Space(crate::spaces::Do::Open(i));
    let own = c.spaces.iter().enumerate();
    let mut spaces: Vec<_> = own
        .map(|(i, s)| Item::run("", &s.name, "\u{e737}", open(i)))
        .collect();
    let all = Action::Page(Page::Spaces);
    spaces.push(Item::run("", tr!("Ver y guardar…"), "\u{e74e}", all).at(1));
    let link = |to: &str| Action::Launch(to.into());
    let project = link(crate::setup::PROJECT);
    let author = link(crate::setup::PROFILE);
    let maker = vec![
        Item::run("", tr!("Dar una estrella en GitHub"), "\u{e735}", project),
        Item::run("", tr!("Ver su perfil"), "\u{e77b}", author),
        Item::run("", tr!("Acerca de VEIL"), "\u{e946}", Action::About).at(1),
    ];
    vec![
        Item::run(
            "flor.buscar",
            tr!("Buscar"),
            "\u{e721}",
            Action::Page(Page::Overview),
        ),
        Item::run(
            "flor.lanzador",
            tr!("Lanzador"),
            "\u{e71d}",
            Action::Page(Page::Launcher),
        ),
        Item::sub("flor.tareas", tr!("Tareas de Windows"), "\u{e770}", tasks),
        Item::run(
            "flor.asistente",
            tr!("Asistente de IA"),
            "\u{e99a}",
            Action::Page(Page::Mind),
        ),
        dresses(c),
        Item::sub("flor.perfil", tr!("Perfil"), "\u{e790}", looks),
        Item::sub("flor.espacios", tr!("Espacios"), "\u{e737}", spaces),
        Item::run(
            "flor.widgets",
            "Widgets",
            "\u{e80a}",
            Action::Settings(crate::panel::section::DESK),
        ),
        Item::run(
            "flor.fondos",
            tr!("Fondos y escenas"),
            "\u{eb9f}",
            Action::Page(Page::Backgrounds),
        ),
        Item::run(
            "flor.controles",
            tr!("Centro de controles"),
            "\u{e9e9}",
            Action::Page(Page::Controls),
        )
        .at(1),
        Item::run(
            "flor.avisos",
            tr!("Avisos"),
            "\u{ea8f}",
            Action::Page(Page::Notices),
        )
        .at(1),
        Item::toggle("flor.oscuro", tr!("Modo oscuro"), Toggle::Dark, c)
            .drawn("\u{e793}")
            .at(1),
        snip("flor.captura").at(1),
        Item::run(
            "flor.reposo",
            tr!("Vista de reposo"),
            "\u{e708}",
            Action::Desk(crate::panel::Do::Rest),
        )
        .at(1),
        Item::new(
            "flor.bloquear",
            tr!("Bloquear"),
            "\u{e72e}",
            Command::Power(0),
        )
        .at(1),
        Item::sub("flor.energia", tr!("Energía"), "\u{e7e8}", power()).at(1),
        Item::run(
            "flor.ajustes",
            tr!("Ajustes"),
            "\u{e713}",
            Action::Page(Page::Settings),
        )
        .at(2),
        Item::sub("flor.autor", tr!("Hecho por Danro"), "\u{e734}", maker).at(2),
        Item::run("flor.salir", tr!("Salir de VEIL"), "\u{e89f}", Action::Exit).at(2),
    ]
}
/// `screen` identifica el monitor de esa barra.
pub fn bar_back(c: &Config, screen: &str) -> Vec<Item> {
    let shapes = [
        (tr!("Curva"), "curve"),
        (tr!("Flotante"), "float"),
        (tr!("Recta"), "flat"),
    ]
    .into_iter()
    .map(|(label, s)| Item::check("", label, c.bar_shape == s, Command::Run(Action::Shape(s))))
    .collect();
    let used = modules::lists(c, screen);
    let list = modules::all()
        .filter(|m| !m.repeats())
        .map(|m| {
            let on = used.iter().flatten().any(|id| id == m.id());
            Item::check("", m.name(), on, Command::Module(m))
        })
        .collect();
    vec![
        Item::new(
            "barra.alto",
            tr!("Altura"),
            "\u{e740}",
            Command::Slide(Knob::BarHeight),
        ),
        Item::sub("barra.forma", tr!("Forma"), "\u{e746}", shapes),
        Item::sub("barra.modulos", tr!("Módulos"), "\u{e71d}", list),
        Item::new(
            "barra.editar",
            tr!("Editar barra"),
            "\u{e70f}",
            Command::EditBar,
        ),
        dresses(c).at(1),
        Item::run(
            "barra.escritorio",
            tr!("Mostrar escritorio"),
            "\u{e8fc}",
            Action::System(System::Desktop),
        )
        .at(1),
        Item::run(
            "barra.tareas",
            tr!("Administrador de tareas"),
            "\u{e9d9}",
            Action::System(System::TaskManager),
        )
        .at(1),
        Item::new(
            "barra.personalizar",
            tr!("Personalizar barra"),
            "\u{e713}",
            Command::Run(Action::Settings(crate::panel::section::BAR)),
        )
        .at(2),
    ]
}
fn timers() -> Vec<Item> {
    use crate::short::{Do, PRESETS};
    let run = |title: &str, what| Item::run("", title, "\u{e916}", Action::Short(what));
    let mut out: Vec<_> = PRESETS
        .iter()
        .map(|m| run(&say!("{m} minutos", "{m} minutes"), Do::Timer(*m)))
        .collect();
    out.push(run("Pomodoro", Do::Pomodoro));
    out.push(Item::run("", tr!("Ver…"), "\u{e712}", Action::Page(Page::Timer)).at(1));
    out
}
fn awake() -> Vec<Item> {
    use crate::short::Do;
    [
        (tr!("30 minutos"), Do::Awake(Some(30))),
        (tr!("1 hora"), Do::Awake(Some(60))),
        (tr!("Hasta apagarlo"), Do::Awake(None)),
        (crate::lang::pick("Apagar", "Turn off"), Do::Sleep),
    ]
    .map(|(title, what)| Item::run("", title, "\u{ec32}", Action::Short(what)))
    .into()
}
pub fn clock(c: &Config, zones: &[(String, String)]) -> Vec<Item> {
    let mut list = vec![Item::check(
        "",
        tr!("Ninguna"),
        c.second_zone.is_empty(),
        Command::Zone(String::new()),
    )];
    list.extend(zones.iter().map(|(key, name)| {
        Item::check("", name, c.second_zone == *key, Command::Zone(key.clone()))
    }));
    vec![
        Item::run(
            "reloj.calendario",
            tr!("Abrir el calendario"),
            "\u{e787}",
            Action::Agenda(crate::agenda::Do::Open(None)),
        ),
        Item::run(
            "reloj.evento",
            tr!("Nuevo evento"),
            "\u{e710}",
            Action::Agenda(crate::agenda::Do::New),
        ),
        Item::run(
            "reloj.clima",
            tr!("Clima"),
            "\u{e706}",
            Action::Page(Page::Weather),
        ),
        Item::toggle("reloj.segundos", tr!("Segundos"), Toggle::Seconds, c).at(1),
        Item::toggle(
            "reloj.formato",
            tr!("Formato de 12 horas"),
            Toggle::Clock12,
            c,
        )
        .at(1),
        Item::toggle("reloj.fecha", tr!("Fecha"), Toggle::Date, c).at(1),
        Item::sub("reloj.zona", tr!("Segunda zona horaria"), "\u{e774}", list).at(2),
        Item::sub(
            "reloj.temporizador",
            tr!("Temporizador"),
            "\u{e916}",
            timers(),
        )
        .at(2),
        Item::sub(
            "reloj.despierto",
            tr!("Mantener despierto"),
            "\u{ec32}",
            awake(),
        )
        .at(2),
        Item::run(
            "reloj.windows",
            tr!("Fecha y hora en Windows"),
            "\u{e823}",
            Action::Launch("ms-settings:dateandtime".into()),
        )
        .at(3),
    ]
}
pub fn sound() -> Vec<Item> {
    vec![
        Item::run(
            "sonido.subir",
            tr!("Subir volumen"),
            "\u{e995}",
            Action::Volume(2),
        ),
        Item::run(
            "sonido.bajar",
            tr!("Bajar volumen"),
            "\u{e993}",
            Action::Volume(-2),
        ),
        Item::run(
            "sonido.silenciar",
            tr!("Silenciar o activar"),
            "\u{e74f}",
            Action::Volume(0),
        ),
        Item::run(
            "sonido.mezclador",
            tr!("Volumen por aplicación"),
            "\u{e9e9}",
            Action::Page(Page::Mixer),
        ),
        Item::run(
            "sonido.salidas",
            tr!("Elegir salida y micrófono"),
            "\u{e7f6}",
            Action::Page(Page::Output),
        ),
        Item::run(
            "sonido.salida",
            tr!("Salida de audio en Windows"),
            "\u{e767}",
            Action::Launch("ms-settings:sound".into()),
        )
        .at(1),
    ]
}
pub fn media(c: &Config, state: &crate::media::State) -> Vec<Item> {
    let mut rows = vec![Item::run(
        "musica.abrir",
        tr!("Abrir reproductor"),
        "\u{e8d6}",
        Action::Page(Page::Media),
    )];
    if let Some(song) = state.select(c) {
        let central = if song.playing {
            (song.can.pause, tr!("Pausar"), "\u{e769}")
        } else {
            (song.can.play, tr!("Reproducir"), "\u{e768}")
        };
        let order = |make: fn(String) -> Order| Action::Player(make(song.id.clone()));
        for (id, (can, title, icon), make) in [
            (
                "musica.anterior",
                (song.can.previous, tr!("Canción anterior"), "\u{e892}"),
                Order::Previous as fn(String) -> Order,
            ),
            ("musica.pausa", central, Order::Toggle),
            (
                "musica.siguiente",
                (song.can.next, tr!("Canción siguiente"), "\u{e893}"),
                Order::Next,
            ),
        ] {
            if can {
                rows.push(Item::run(id, title, icon, order(make)))
            }
        }
        let choose = |id: Option<String>| Command::Run(Action::Player(Order::Choose(id)));
        let mut choices = vec![Item::check(
            "",
            tr!("Automático"),
            state.chosen.is_none(),
            choose(None),
        )];
        choices.extend(
            state
                .sessions
                .iter()
                .filter(|s| {
                    !c.media_ignore
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(&s.app))
                })
                .map(|s| {
                    let on = state.chosen.as_ref() == Some(&s.id);
                    Item::check("", &s.title, on, choose(Some(s.id.clone())))
                }),
        );
        rows.push(Item::sub(
            "musica.elegir",
            tr!("Elegir reproductor"),
            "\u{e8ab}",
            choices,
        ));
        for (id, label, icon, d) in [
            ("musica.subir", tr!("Subir volumen"), "\u{e995}", 2),
            ("musica.bajar", tr!("Bajar volumen"), "\u{e993}", -2),
        ] {
            let change = crate::mixer::Change::Step(d);
            let action = Action::Player(Order::Mix(song.app.clone(), change));
            rows.push(Item::run(id, label, icon, action).at(1))
        }
        rows.push(
            Item::new(
                "musica.ignorar",
                &say!(
                    "No mostrar {}",
                    "Don’t show {}",
                    crate::shell::stem(&song.app)
                ),
                "\u{ece4}",
                Command::Ignore(song.app.clone()),
            )
            .at(2),
        );
    }
    let when = [
        (tr!("Automático"), "auto"),
        (tr!("Siempre"), "always"),
        (tr!("Nunca"), "never"),
    ]
    .into_iter()
    .map(|(label, v)| {
        Item::check(
            "",
            label,
            c.bar_media == v,
            Command::Run(Action::Preference(v)),
        )
    })
    .collect();
    rows.push(Item::sub("musica.mostrar", tr!("Mostrar"), "\u{e7b3}", when).at(2));
    rows
}
pub fn net() -> Vec<Item> {
    let windows = |to: &str| Action::Launch(format!("ms-settings:{to}"));
    vec![
        Item::run(
            "red.lista",
            tr!("Redes Wi-Fi"),
            "\u{e701}",
            Action::Page(Page::Network),
        ),
        Item::run(
            "red.bluetooth",
            "Bluetooth",
            "\u{e702}",
            Action::Page(Page::Bluetooth),
        ),
        Item::run(
            "red.controles",
            tr!("Centro de controles"),
            "\u{e9e9}",
            Action::Page(Page::Controls),
        ),
        Item::run(
            "red.avion",
            tr!("Modo avión en Windows"),
            "\u{e709}",
            windows("network-airplanemode"),
        )
        .at(1),
        Item::run(
            "red.vpn",
            tr!("VPN en Windows"),
            "\u{e705}",
            windows("network-vpn"),
        )
        .at(1),
        Item::run(
            "red.windows",
            tr!("Red en Windows"),
            "\u{e839}",
            windows("network-status"),
        )
        .at(1),
    ]
}
pub fn battery() -> Vec<Item> {
    let windows = |to: &str| Action::Launch(format!("ms-settings:{to}"));
    vec![
        Item::run(
            "bateria.controles",
            tr!("Centro de controles"),
            "\u{e9e9}",
            Action::Page(Page::Controls),
        ),
        Item::sub(
            "bateria.despierto",
            tr!("Mantener despierto"),
            "\u{ec32}",
            awake(),
        ),
        Item::sub("bateria.energia", tr!("Energía"), "\u{e7e8}", power()).at(1),
        Item::run(
            "bateria.ahorro",
            tr!("Ahorro de energía en Windows"),
            "\u{e863}",
            windows("batterysaver"),
        )
        .at(1),
        Item::run(
            "bateria.windows",
            tr!("Inicio y suspensión en Windows"),
            "\u{e945}",
            windows("powersleep"),
        )
        .at(1),
    ]
}
pub fn load() -> Vec<Item> {
    let windows = |to: &str| Action::Launch(format!("ms-settings:{to}"));
    vec![
        Item::run(
            "carga.administrador",
            tr!("Administrador de tareas"),
            "\u{e9d9}",
            Action::System(System::TaskManager),
        ),
        Item::run(
            "carga.procesos",
            tr!("Procesos"),
            "\u{e9f5}",
            Action::Page(Page::Processes),
        ),
        Item::run(
            "carga.sistema",
            tr!("Accesos del sistema"),
            "\u{e770}",
            Action::Page(Page::System),
        ),
        Item::run(
            "carga.disco",
            tr!("Almacenamiento en Windows"),
            "\u{eda2}",
            windows("storagesense"),
        )
        .at(1),
        Item::run(
            "carga.equipo",
            tr!("Acerca del equipo en Windows"),
            "\u{e977}",
            windows("about"),
        )
        .at(1),
    ]
}
/// Encabezado de ejemplo, para el editor y la vista previa.
pub fn sample_head(kind: &str) -> Option<Item> {
    let named = |title: &str, detail: &str, art| Some(Item::head(title, detail, art));
    match kind {
        "dock" => named(
            tr!("Aplicación"),
            &say!("{} ventanas", "{} windows", 2),
            Art::App("veil:A".into()),
        ),
        "flower" => named("VEIL", tr!("Impulso"), Art::Logo),
        "media" => {
            let song = crate::media::sample();
            let art = song.cover.map_or(Art::Glyph("\u{e8d6}"), Art::Cover);
            named(&song.title, &song.artist, art)
        }
        "sound" => named(tr!("Sonido"), "64%", Art::Glyph("\u{e995}")),
        "clock" => named("09:41", tr!("Reloj"), Art::Glyph("\u{e823}")),
        "net" => named("Wi-Fi", tr!("Red"), Art::Glyph("\u{e701}")),
        "battery" => named("82%", tr!("Batería"), Art::Glyph("\u{e83f}")),
        "load" => named(
            tr!("Sistema"),
            &say!("Procesador 12% · Memoria 48%", "CPU 12% · Memory 48%"),
            Art::Glyph("\u{e9d9}"),
        ),
        _ => None,
    }
}
/// Contenido de ejemplo para el editor y la vista previa. Sin datos de la persona.
pub fn sample(kind: &str, c: &Config) -> Vec<Item> {
    match kind {
        "dock" => {
            let window = |i: isize| crate::shell::Window {
                id: WindowId {
                    hwnd: i,
                    pid: 0,
                    thread: 0,
                },
                title: say!("Ventana {i}", "Window {i}"),
                monitor: 0,
                minimized: false,
            };
            let app = Entry {
                name: tr!("Aplicación").into(),
                pinned: true,
                windows: vec![window(1), window(2)],
                ..Default::default()
            };
            let files = [tr!("Documento.txt").to_owned()];
            application(&app, c.recent_files.then_some(&files[..]))
        }
        "dock_back" => dock_back(c),
        "flower" => flower(c, &[("impulso".into(), tr!("Impulso").into(), false)]),
        "bar_back" => bar_back(c, ""),
        "media" => {
            let mut state = crate::media::State::default();
            state.sessions.push(crate::media::sample());
            media(c, &state)
        }
        "sound" => sound(),
        "net" => net(),
        "battery" => battery(),
        "load" => load(),
        _ => clock(c, &[]),
    }
}
/// Una fila por identificador, en el orden en que se ven, incluidas las ocultas.
pub fn editable(kind: &str, c: &Config) -> Vec<(Item, bool)> {
    let a = c.menus.get(kind);
    let mut seen = std::collections::HashSet::new();
    let order = Arrange {
        hide: vec![],
        order: a.order.clone(),
    };
    arrange(sample(kind, c), &order)
        .into_iter()
        .filter(|r| seen.insert(r.id))
        .map(|mut r| {
            if r.id == "app.ventanas" {
                r.title = tr!("Ventanas abiertas").into()
            }
            let shown = fixed(r.id) || !a.hide.iter().any(|id| id == r.id);
            (r, shown)
        })
        .collect()
}
/// Lleva una fila a otra posición y guarda el orden completo.
pub fn reorder(c: &mut Config, kind: &str, from: usize, to: usize) {
    let mut ids: Vec<String> = editable(kind, c)
        .into_iter()
        .map(|(r, _)| r.id.to_owned())
        .collect();
    if from >= ids.len() || to >= ids.len() || from == to {
        return;
    }
    let id = ids.remove(from);
    ids.insert(to, id);
    let a = c.menus.of(kind);
    // Lo que esta versión no conoce se conserva al final.
    let unknown: Vec<_> = a
        .order
        .iter()
        .filter(|id| !ids.contains(id))
        .cloned()
        .collect();
    ids.extend(unknown);
    a.order = ids
}
pub fn hide(c: &mut Config, kind: &str, id: &str) {
    if fixed(id) {
        return;
    }
    let list = &mut c.menus.of(kind).hide;
    if let Some(i) = list.iter().position(|v| v == id) {
        list.remove(i);
    } else {
        list.push(id.into())
    }
}
#[test]
fn there_is_always_a_way_out() {
    // El menú del logo lista los temas de la carpeta de datos.
    crate::paths::fix(std::env::temp_dir().join("veil-sin-datos"));
    let mut c = Config::factory();
    for (kind, _) in KINDS {
        let rows = sample(kind, &c);
        assert!(
            !rows.is_empty() && rows.iter().all(|r| !r.id.is_empty()),
            "{kind}"
        );
        for row in &rows {
            if !c.menus.get(kind).hide.iter().any(|id| id == row.id) {
                hide(&mut c, kind, row.id)
            }
        }
        // Un identificador inventado no impide abrir y se conserva.
        c.menus.of(kind).hide.push("inventado".into());
        c.menus.of(kind).order.push("inventado".into());
        let left = finish(kind, sample(kind, &c), &c);
        assert_eq!(left.last().unwrap().id, "menu.personalizar", "{kind}");
        assert_eq!(
            left.iter().any(|r| r.id == "flor.salir"),
            kind == "flower",
            "{kind}"
        );
        assert!(!left[0].line());
    }
    let text = toml::to_string(&c).unwrap();
    assert_eq!(Config::parse(&text).unwrap(), c);
}
#[test]
fn order_survives_and_new_rows_appear() {
    // El menú del logo lista los temas de la carpeta de datos.
    crate::paths::fix(std::env::temp_dir().join("veil-sin-datos"));
    let mut c = Config::factory();
    let names = |c: &Config| -> Vec<_> {
        arrange(sample("flower", c), c.menus.get("flower"))
            .iter()
            .map(|r| r.id)
            .collect()
    };
    let first = names(&c);
    reorder(&mut c, "flower", 0, 2);
    let moved = names(&c);
    assert_eq!((moved[2], moved[0]), (first[0], first[1]));
    let c = Config::parse(&toml::to_string(&c).unwrap()).unwrap();
    assert_eq!(names(&c), moved);
    // `order` parcial: lo nombrado va primero y el resto conserva su orden.
    let part = Arrange {
        hide: vec![],
        order: vec!["flor.salir".into()],
    };
    let ids: Vec<_> = arrange(sample("flower", &c), &part)
        .iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids[0], "flor.salir");
    assert_eq!(ids[1..], first[..first.len() - 1]);
}
#[test]
fn custom_rows_never_take_arguments() {
    let row = |action: &str| {
        Custom {
            menu: "flower".into(),
            title: tr!("Trabajo").into(),
            action: action.into(),
        }
        .resolve()
    };
    assert!(row("vista.general").is_some());
    assert!(row(r"C:\Apps\editor.exe").is_some() && row(r"C:\Apps\Editor.LNK").is_some());
    for bad in [
        "inventado",
        "editor.exe",
        r"C:\Apps\editor.exe --borrar",
        r"C:\Apps\editor.exe /c otro.exe",
        r#""C:\Apps\editor.exe" /c algo.exe"#,
        r"\\servidor\compartida\editor.exe",
        r"C:\Apps\guion.ps1",
        "https://ejemplo.com/a.exe",
    ] {
        assert!(row(bad).is_none(), "{bad}");
    }
}
