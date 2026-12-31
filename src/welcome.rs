//! El primer minuto: cuatro pasos que se pueden saltear, la pregunta del segundo día y lo nuevo
//! tras actualizar. Nada cambia en Windows hasta aceptarlo.
use crate::{
    compat::Part, events, library, panel::Page, paths, profiles, setup, shell, system, taskbar,
    Action, Ui,
};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{channel, Receiver};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub const STEPS: usize = 4;
/// Lo nuevo de esta versión: icono, título y explicación. Cinco como máximo.
pub const NEWS: [(&str, &str, &str); 5] = [
    (
        "\u{ea8f}",
        "La isla, arriba en el centro",
        "Tu música, tus avisos y tu próxima reunión. Tocala para abrirla.",
    ),
    (
        "\u{e787}",
        "Un calendario de verdad",
        "Doble clic en un día para anotar algo, y suscribite a los que ya usás.",
    ),
    (
        "\u{e80a}",
        "Widgets que parecen objetos",
        "Tocadiscos, clima, la luna y más, en Personalización → Widgets.",
    ),
    (
        "\u{e790}",
        "Temas de vidrio, y también los iconos",
        "Veintiséis temas y nueve estilos de icono, en Personalización → Apariencia.",
    ),
    (
        "\u{e945}",
        "Tu IA y tus automatizaciones",
        "Conectá Claude, Ollama o n8n en Personalización → Conexiones.",
    ),
];
/// Los cuatro estilos del primer paso y cómo se cuentan.
pub const STYLES: [(&str, &str); 4] = [
    ("impulso", "Colores vivos, barra curva y dock grande"),
    ("cristal", "Vidrio, bordes con luz y barra flotante"),
    ("concentracion", "Sobrio, y el dock se aparta si molesta"),
    ("tactil", "Todo más grande, para usar con los dedos"),
];
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Bar {
    #[default]
    Leave,
    Hide,
    Replace,
}
impl Bar {
    pub const ALL: [Self; 3] = [Self::Leave, Self::Hide, Self::Replace];
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Next,
    Before,
    /// Termina sin seguir con los pasos.
    Skip,
    Style(usize),
    App(usize),
    Bar(Bar),
    /// «Volver a ver la bienvenida».
    Again,
    /// «Qué cambió», desde Acerca de.
    News,
    /// Respuesta a la pregunta del segundo día o el interruptor de Avanzado.
    Login(bool),
}
/// Lo que muestra la tarjeta chica.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Note {
    #[default]
    News,
    Login,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub name: String,
    pub path: String,
    pub on: bool,
    /// Está en la barra de Windows.
    pub taskbar: bool,
}
type Photo = ([i32; 2], Vec<u8>);
/// Lo que el panel necesita para dibujar los pasos.
#[derive(Default)]
pub struct View {
    pub step: usize,
    pub photo: Option<Photo>,
    pub apps: Vec<Candidate>,
    pub reading: bool,
    pub bar: Bar,
    /// Cómo está ahora, para saber si hay algo que aceptar.
    pub now: Bar,
    /// Windows cambió su barra por dentro: no se puede reemplazar.
    pub fixed: bool,
    pub key: String,
    pub note: Note,
}
/// Lo que se recuerda entre un día y otro.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    /// Empezó la bienvenida y no la terminó ni la salteó.
    pending: bool,
    first_day: i32,
    /// Ya se preguntó si empezar con Windows.
    asked: bool,
    /// Última versión que se abrió.
    version: String,
    /// El asistente ya se sumó a la barra: sacarlo es para siempre.
    mind: bool,
}
#[derive(Default)]
pub struct Welcome {
    memory: Memory,
    photo: Option<Receiver<Option<Photo>>>,
}
fn file() -> std::path::PathBuf {
    paths::root().join("bienvenida.toml")
}
fn keep(m: &Memory) {
    if let Ok(text) = toml::to_string(m) {
        let _ = std::fs::write(file(), text);
    }
}
/// Un número por día. Solo importa que mañana sea mayor que hoy.
fn today() -> i32 {
    let t = system::now();
    (t.wYear as i32 * 12 + t.wMonth as i32) * 31 + t.wDay as i32
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Show {
    Nothing,
    Steps,
    Card(Note),
}
/// Qué mostrar al abrir, a lo sumo una cosa por vez.
fn first(m: &mut Memory, fresh: bool, day: i32, version: &str, login: bool) -> Show {
    let updated = !fresh && m.version != version;
    m.version = version.into();
    if m.first_day == 0 {
        m.first_day = day
    }
    m.pending |= fresh;
    if m.pending {
        Show::Steps
    } else if updated {
        Show::Card(Note::News)
    } else if !m.asked && !login && day > m.first_day {
        m.asked = true;
        Show::Card(Note::Login)
    } else {
        Show::Nothing
    }
}
impl Ui {
    /// Al abrir VEIL. `fresh`: no había ajustes, es la primera vez.
    pub fn greet(&mut self, fresh: bool) {
        let text = std::fs::read_to_string(file()).unwrap_or_default();
        let mut m: Memory = toml::from_str(&text).unwrap_or_default();
        let before = m.clone();
        // Solo al actualizar una barra de fábrica anterior a estos dos módulos.
        if !fresh
            && !self.invalid
            && !paths::isolated()
            && matches!(before.version.as_str(), "1.1.0" | "1.1.1" | "1.1.2")
            && self.c.bar_right == ["idioma", "red", "sonido", "bateria", "bandeja", "ajustes"]
            && !self
                .c
                .bar_left
                .iter()
                .chain(&self.c.bar_center)
                .any(|id| matches!(id.as_str(), "usb" | "procesos"))
        {
            let mut c = self.c.clone();
            c.bar_right = crate::modules::right();
            self.save(c);
        }
        // Con el archivo roto se espera a que se arregle: lo que hay ahora no es lo suyo.
        if !m.mind && !self.invalid {
            m.mind = true;
            let mut c = self.c.clone();
            if !fresh && !paths::isolated() {
                crate::modules::welcome_mind(&mut c)
            }
            if c != self.c {
                self.save(c)
            }
        }
        let login = setup::starts_with_windows();
        let show = first(&mut m, fresh, today(), env!("CARGO_PKG_VERSION"), login);
        if m != before {
            keep(&m)
        }
        self.welcome.memory = m;
        match show {
            Show::Nothing => {}
            Show::Steps => self.start_welcome(),
            Show::Card(note) => {
                self.panel.welcome.note = note;
                self.open(Page::News)
            }
        }
    }
    pub fn start_welcome(&mut self) {
        let (send, photo) = channel();
        self.welcome.photo = Some(photo);
        let (dock, wall) = (self.dock as isize, self.wall.clone());
        std::thread::spawn(move || {
            let _ = send.send(library::softened(wall.as_ref(), 720, 0, 0));
            events::ready(dock)
        });
        let now = if self.c.replace_taskbar {
            Bar::Replace
        } else if taskbar::hides_itself() {
            Bar::Hide
        } else {
            Bar::Leave
        };
        let key = self.c.hotkeys.get("vista.general").cloned();
        self.panel.welcome = View {
            bar: now,
            now,
            fixed: !self.compat.good(Part::Taskbar),
            key: crate::hotkey::shown(&key.unwrap_or_default()).replace('+', " + "),
            ..Default::default()
        };
        self.panel.thumbs = Default::default();
        if self.sources.apps.list.is_empty() {
            self.sources.apps.load(self.dock as isize)
        }
        self.fill_candidates();
        self.panel.wall.clone_from(&self.wall);
        self.panel_screen = None;
        self.open(Page::Welcome)
    }
    fn fill_candidates(&mut self) {
        let c = &self.c;
        let pins = shell::pins(&self.data, &[]);
        let mut list: Vec<_> = pins
            .iter()
            .map(|e| Candidate {
                name: e.name.clone(),
                path: e.path.clone(),
                on: c.sync_taskbar && !c.hidden.contains(&e.path) || c.pinned.contains(&e.path),
                taskbar: true,
            })
            .collect();
        for a in &self.sources.apps.list {
            let same = |e: &&crate::Entry| !a.key.is_empty() && e.key == a.key && e.name == a.name;
            let Some(path) = a.pin().filter(|_| !pins.iter().any(|e| same(&e))) else {
                continue;
            };
            if !list.iter().any(|v| v.path == path) {
                let on = c.pinned.contains(&path);
                list.push(Candidate {
                    name: a.name.clone(),
                    path,
                    on,
                    taskbar: false,
                })
            }
        }
        self.panel.welcome.apps = list;
        self.panel.welcome.reading = self.sources.apps.loading()
    }
    /// Lo que dejaron listo los hilos.
    pub fn welcome_ready(&mut self) -> bool {
        if !self.on_page(Page::Welcome) {
            return false;
        }
        let photo = self.welcome.photo.as_ref().and_then(|r| r.try_recv().ok());
        let mut dirty = photo.is_some();
        if let Some(photo) = photo {
            self.welcome.photo = None;
            self.panel.welcome.photo = photo;
            self.panel.thumbs = Default::default()
        }
        if self.panel.welcome.reading && !self.sources.apps.loading() {
            self.fill_candidates();
            dirty = true
        }
        dirty
    }
    /// Las dos primeras esperan una respuesta y el asistente se puede fijar: no se cierran por mirar
    /// otra ventana.
    pub fn stays(&self) -> bool {
        self.on_page(Page::Welcome) || self.on_page(Page::News) || self.pinned()
    }
    fn end_welcome(&mut self) {
        if std::mem::take(&mut self.welcome.memory.pending) {
            keep(&self.welcome.memory)
        }
        self.panel.welcome.photo = None;
        self.panel.thumbs = Default::default();
        self.dismiss(true)
    }
    pub fn welcome_do(&mut self, what: Do) {
        let step = self.panel.welcome.step;
        match what {
            Do::Again => return self.start_welcome(),
            Do::News => {
                self.panel.welcome.note = Note::News;
                return self.open(Page::News);
            }
            Do::Login(on) => return self.login(on),
            Do::Skip => return self.end_welcome(),
            Do::Next if step == 2 && !self.accept_bar() => {}
            Do::Next if step + 1 == STEPS => return self.end_welcome(),
            Do::Next => self.go_to(step + 1),
            Do::Before => self.go_to(step.saturating_sub(1)),
            Do::Style(i) => {
                let next = STYLES
                    .get(i)
                    .and_then(|s| profiles::apply(&self.c, s.0))
                    .filter(|c| *c != self.c);
                if let Some(c) = next {
                    self.save(c)
                }
            }
            Do::App(i) => self.choose_app(i),
            Do::Bar(bar) => {
                self.panel.status.clear();
                self.panel.welcome.bar = bar
            }
        }
        self.panel()
    }
    fn go_to(&mut self, step: usize) {
        let p = &mut self.panel;
        p.welcome.step = step;
        (p.scroll, p.keyboard) = (0, None);
        p.find.clear();
        p.status.clear()
    }
    fn choose_app(&mut self, i: usize) {
        let Some(app) = self.panel.welcome.apps.get_mut(i) else {
            return;
        };
        app.on = !app.on;
        let (path, on, taskbar) = (app.path.clone(), app.on, app.taskbar);
        let mut c = self.c.clone();
        c.hidden.retain(|p| *p != path);
        c.pinned.retain(|p| *p != path);
        match (taskbar && c.sync_taskbar, on) {
            (true, false) => c.hidden.push(path),
            (false, true) => c.pinned.push(path),
            _ => {}
        }
        self.save(c)
    }
    /// Recién acá cambia algo de Windows. Devuelve si se puede seguir.
    fn accept_bar(&mut self) -> bool {
        let (bar, now) = (self.panel.welcome.bar, self.panel.welcome.now);
        if bar == now {
            return true;
        }
        if paths::isolated() {
            self.panel.status = tr!("En modo de prueba no se cambia la barra de Windows").into();
            self.panel.welcome.bar = now;
            return false;
        }
        if now == Bar::Hide || bar == Bar::Hide {
            let on = bar == Bar::Hide;
            if !taskbar::auto_hide(on) {
                self.panel.status =
                    tr!("Windows no aceptó el cambio. Tu barra quedó como estaba").into();
                self.panel.welcome.bar = now;
                return false;
            }
        }
        let mut c = self.c.clone();
        c.replace_taskbar = bar == Bar::Replace;
        self.save(c);
        self.panel.welcome.now = bar;
        true
    }
    fn login(&mut self, on: bool) {
        let done = if paths::isolated() {
            Err(tr!("En modo de prueba no se cambia").into())
        } else if on == setup::starts_with_windows() {
            Ok(())
        } else {
            setup::start_with_windows(on)
        };
        self.panel.login = setup::starts_with_windows();
        if self.panel.page == Page::News {
            match done {
                Ok(()) => return self.dismiss(true),
                Err(e) => self.panel.status = e,
            }
        } else {
            self.panel.status = match done {
                Ok(()) if on => tr!("VEIL se va a abrir con Windows").into(),
                Ok(()) => tr!("VEIL ya no se abre con Windows").into(),
                Err(e) => e,
            }
        }
        self.panel()
    }
    /// Los cuatro pasos y las dos tarjetas, con datos inventados.
    pub fn preview_welcome(&mut self) {
        let photo = library::softened(self.wall.as_ref(), 720, 0, 0);
        self.panel.wall.clone_from(&self.wall);
        self.panel.thumbs = Default::default();
        self.panel.welcome.photo = photo;
        for i in 0..STEPS + 3 {
            self.panel.open(if i <= STEPS {
                Page::Welcome
            } else {
                Page::News
            });
            self.panel.sample_welcome(i.min(STEPS) % STEPS.max(i));
            if i == STEPS {
                // Con algo por aceptar.
                self.panel.sample_welcome(2);
                self.panel.welcome.bar = Bar::Replace
            }
            if i > STEPS {
                self.panel.welcome.note = [Note::News, Note::Login][i - STEPS - 1]
            }
            self.card_layout();
            self.panel();
            while self.panel.thumbs.pending {
                self.panel()
            }
            assert_eq!(self.panel.labels.len(), self.panel.hits.len());
            self.card.save(&format!("Bienvenida-{i}.preview.png"))
        }
        self.panel.welcome.photo = None;
        self.panel.thumbs = Default::default()
    }
    /// Esc saltea y Enter sigue, salvo que haya un botón elegido.
    pub fn welcome_key(&mut self, key: u16) -> bool {
        if !self.on_page(Page::Welcome) {
            return false;
        }
        match key {
            VK_ESCAPE if !self.panel.find.is_empty() => {
                self.panel.find.clear();
                self.panel.scroll = 0;
                self.panel()
            }
            VK_ESCAPE => self.action(Action::Welcome(Do::Skip)),
            VK_RETURN if self.panel.keyboard.is_none() => self.action(Action::Welcome(Do::Next)),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_thing_at_a_time() {
        let mut m = Memory::default();
        // Primer día: la bienvenida, y sigue pendiente si se cierra VEIL a la mitad.
        assert_eq!(first(&mut m, true, 100, "1.0.0", false), Show::Steps);
        assert_eq!(first(&mut m, false, 100, "1.0.0", false), Show::Steps);
        m.pending = false;
        assert_eq!(first(&mut m, false, 100, "1.0.0", false), Show::Nothing);
        // Segundo día: una sola pregunta, una sola vez.
        assert_eq!(
            first(&mut m, false, 101, "1.0.0", false),
            Show::Card(Note::Login)
        );
        assert_eq!(first(&mut m, false, 102, "1.0.0", false), Show::Nothing);
        // Tras actualizar, lo nuevo se muestra una vez.
        assert_eq!(
            first(&mut m, false, 103, "1.1.0", false),
            Show::Card(Note::News)
        );
        assert_eq!(first(&mut m, false, 103, "1.1.0", false), Show::Nothing);
    }
    #[test]
    fn those_who_already_use_it() {
        // Viene de una versión sin este archivo: nada de bienvenida.
        let mut m = Memory::default();
        assert_eq!(
            first(&mut m, false, 100, "1.0.0", true),
            Show::Card(Note::News)
        );
        // Ya empieza con Windows: no hay nada que preguntar.
        assert_eq!(first(&mut m, false, 101, "1.0.0", true), Show::Nothing);
        assert!(!m.asked);
    }
    #[test]
    fn styles_exist() {
        for (id, _) in STYLES {
            assert!(profiles::find(id).is_some(), "{id}")
        }
    }
}
