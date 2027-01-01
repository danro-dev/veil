//! Cuatro funciones usan partes de Windows sin contrato público. Acá se mira, sin tocar nada, si
//! siguen como VEIL las conoce. Si una cambió, VEIL usa su reserva y lo explica una sola vez.
use crate::{catalog::Toggle, events, paths, shell, taskbar, tray, wide, Ui};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    ptr::{null, null_mut},
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{Com::*, Registry::*},
    UI::WindowsAndMessaging::{FindWindowExW, FindWindowW},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    #[serde(rename = "funciona")]
    Works,
    #[serde(rename = "cambió")]
    Changed,
    #[serde(rename = "no está")]
    Missing,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Taskbar,
    Tray,
    Pins,
    Scenes,
}
impl Part {
    pub const ALL: [Self; 4] = [Self::Taskbar, Self::Tray, Self::Pins, Self::Scenes];
    fn id(self) -> &'static str {
        match self {
            Self::Taskbar => "barra",
            Self::Tray => "bandeja",
            Self::Pins => "anclados",
            Self::Scenes => "escenas",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Taskbar => tr!("Ocultar la barra"),
            Self::Tray => tr!("Bandeja"),
            Self::Pins => tr!("Anclados de la barra"),
            Self::Scenes => tr!("Escenas en el escritorio"),
        }
    }
    pub fn toggle(self) -> Toggle {
        match self {
            Self::Taskbar => Toggle::Taskbar,
            Self::Tray => Toggle::Tray,
            Self::Pins => Toggle::Sync,
            Self::Scenes => Toggle::SceneDesk,
        }
    }
    /// Qué hace VEIL cuando no puede contar con ella.
    pub fn backup(self) -> &'static str {
        match self {
            Self::Taskbar => tr!("La barra de Windows queda a la vista"),
            Self::Tray => tr!("La bandeja se abre desde Windows"),
            Self::Pins => tr!("Quedan los últimos anclados que leí"),
            Self::Scenes => tr!("El escritorio vuelve al fondo fijo"),
        }
    }
    pub fn says(self, state: Option<State>) -> &'static str {
        match state {
            None => tr!("Sin comprobar"),
            Some(State::Works) => tr!("Funciona"),
            Some(State::Missing) if self == Self::Pins => tr!("No hay anclados"),
            Some(State::Missing) => tr!("No está"),
            Some(State::Changed) => tr!("Cambió"),
        }
    }
    /// Nadie está obligado a tener anclados; lo demás tiene que estar.
    fn trouble(self, state: Option<State>) -> bool {
        match state {
            Some(State::Changed) => true,
            Some(State::Missing) => self != Self::Pins,
            _ => false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    /// Comprueba otra vez, a pedido.
    Again,
    /// Que Windows oculte su barra sola: esto sí está documentado.
    AutoHide,
    /// Volver a probar lo que no se pudo: ocultar la barra.
    Hide,
}
/// Lo que contestó Windows, sin interpretar.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub bars: usize,
    /// Respuesta de `ABM_GETSTATE`.
    pub state: Option<u32>,
    pub hidden: bool,
    /// Elementos de la bandeja, o nada si no se pudo preguntar.
    pub tray: Option<usize>,
    pub pins: Vec<u8>,
    pub desk: bool,
    pub icons: bool,
}
pub type States = [Option<State>; 4];
fn judge(s: &Seen) -> States {
    use State::*;
    let bar = match s.state {
        _ if s.bars == 0 => Missing,
        Some(0..=3) => Works,
        _ => Changed,
    };
    let tray = match s.tray {
        _ if s.bars == 0 => Some(Missing),
        Some(1..) => Some(Works),
        // Con la barra oculta puede no contestar: no prueba nada.
        _ if s.hidden => None,
        _ => Some(Changed),
    };
    let pins = if s.pins.is_empty() {
        Missing
    } else if shell::sound(&s.pins) {
        Works
    } else {
        Changed
    };
    let desk = match (s.desk, s.icons) {
        (false, _) => Missing,
        (_, false) => Changed,
        _ => Works,
    };
    [Some(bar), tray, Some(pins), Some(desk)]
}
unsafe fn child(parent: HWND, after: HWND, class: &str) -> HWND {
    FindWindowExW(parent, after, wide(class).as_ptr(), null())
}
/// Si está el escritorio y si los iconos cuelgan de donde VEIL los busca.
pub fn desk() -> (bool, bool) {
    unsafe {
        let desk = FindWindowW(wide("Progman").as_ptr(), null());
        if desk.is_null() {
            return (false, false);
        }
        let holds = |h: HWND| !child(h, null_mut(), "SHELLDLL_DefView").is_null();
        if holds(desk) {
            return (true, true);
        }
        let mut worker = null_mut();
        for _ in 0..64 {
            worker = child(null_mut(), worker, "WorkerW");
            if worker.is_null() {
                break;
            }
            if holds(worker) {
                return (true, true);
            }
        }
        (true, false)
    }
}
fn look() -> Seen {
    let (bars, state, hidden) = taskbar::look();
    let (desk, icons) = desk();
    Seen {
        bars,
        state,
        hidden,
        tray: tray::count(),
        pins: shell::favorites(),
        desk,
        icons,
    }
}
/// Compilación de Windows con su revisión: «26300.10253».
pub fn build() -> String {
    static BUILD: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BUILD
        .get_or_init(|| {
            let mut os = windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW::default();
            os.dwOSVersionInfoSize = std::mem::size_of_val(&os) as u32;
            let (mut revision, mut size) = (0u32, 4);
            unsafe {
                windows_sys::Wdk::System::SystemServices::RtlGetVersion(&mut os);
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").as_ptr(),
                    wide("UBR").as_ptr(),
                    RRF_RT_REG_DWORD,
                    null_mut(),
                    (&mut revision as *mut u32).cast(),
                    &mut size,
                );
            }
            format!("{}.{revision}", os.dwBuildNumber)
        })
        .clone()
}
/// La última comprobación, guardada en `compatibilidad.toml`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    build: String,
    veil: String,
    /// Lo que ya se explicó y si la persona lo vio en Avanzado.
    told: Vec<String>,
    seen: bool,
    /// Con qué atajo se recupera la barra de Windows: el lugar en `taskbar::KEYS`.
    key: usize,
    parts: BTreeMap<String, State>,
}
fn file() -> std::path::PathBuf {
    paths::root().join("compatibilidad.toml")
}
fn last_pins() -> std::path::PathBuf {
    paths::root().join("cache/anclados.bin")
}
/// Los anclados de Windows. Si su formato cambió, los últimos que se pudieron leer.
pub fn favorites() -> Vec<u8> {
    choose_pins(shell::favorites(), || fs::read(last_pins()).ok())
}
fn choose_pins(now: Vec<u8>, last: impl FnOnce() -> Option<Vec<u8>>) -> Vec<u8> {
    if now.is_empty() || shell::sound(&now) {
        return now;
    }
    last().filter(|v| shell::sound(v)).unwrap_or_default()
}
#[derive(Default)]
pub struct Compat {
    known: Known,
    waiting: Option<Receiver<(States, bool)>>,
    /// Windows oculta su barra sola.
    pub auto: bool,
}
impl Compat {
    pub fn load() -> Self {
        let known = fs::read_to_string(file())
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            known,
            ..Self::default()
        }
    }
    fn save(&self) {
        if let Ok(text) = toml::to_string(&self.known) {
            let _ = fs::write(file(), text);
        }
    }
    /// Se comprobó con este Windows y este VEIL.
    fn fresh(&self, build: &str) -> bool {
        self.known.build == build && self.known.veil == env!("CARGO_PKG_VERSION")
    }
    pub fn state(&self, part: Part) -> Option<State> {
        self.known.parts.get(part.id()).copied()
    }
    pub fn trouble(&self, part: Part) -> bool {
        part.trouble(self.state(part))
    }
    fn hides(&self, build: &str) -> bool {
        self.fresh(build) && self.state(Part::Taskbar) == Some(State::Works)
    }
    /// Ocultar la barra necesita la certeza de hoy; lo demás alcanza con que no haya fallado.
    pub fn good(&self, part: Part) -> bool {
        match part {
            Part::Taskbar => self.hides(&build()),
            part => !self.trouble(part),
        }
    }
    /// Anota lo que se vio. Devuelve lo que falla y todavía no se explicó.
    fn learn(&mut self, found: States, build: &str) -> Vec<Part> {
        self.known.build = build.into();
        self.known.veil = env!("CARGO_PKG_VERSION").into();
        let mut news = vec![];
        for (part, state) in Part::ALL.into_iter().zip(found) {
            if let Some(state) = state {
                self.known.parts.insert(part.id().into(), state);
            }
            let told = self.known.told.iter().any(|t| t == part.id());
            match self.trouble(part) {
                true if !told => {
                    self.known.told.push(part.id().into());
                    news.push(part)
                }
                false if told => self.known.told.retain(|t| t != part.id()),
                _ => {}
            }
        }
        if !news.is_empty() {
            self.known.seen = false
        }
        news
    }
    /// Una línea para el diagnóstico.
    pub fn summary(&self) -> String {
        Part::ALL
            .map(|p| format!("{}: {}", p.name(), p.says(self.state(p))))
            .join(" · ")
    }
    /// Hay algo que explicar en Avanzado.
    pub fn marked(&self) -> bool {
        !self.known.told.is_empty() && !self.known.seen
    }
    /// El atajo que recupera la barra de Windows, o nada si otros programas usan los dos.
    pub fn key(&self) -> Option<&'static str> {
        taskbar::KEYS.get(self.known.key).copied()
    }
}
/// Lo que Avanzado necesita saber.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub states: States,
    pub trouble: [bool; 4],
    pub auto: bool,
    pub checking: bool,
    /// Por qué no se pudo ocultar la barra, después de insistir.
    pub stuck: Option<taskbar::Why>,
    /// El atajo para recuperarla.
    pub key: Option<&'static str>,
}
/// Cuánto se espera a que Explorer ponga su barra antes de decir que no está.
const ARRIVES: Duration = Duration::from_secs(90);
impl Ui {
    pub fn compat_view(&mut self) {
        let c = &self.compat;
        self.panel.compat = View {
            states: Part::ALL.map(|p| c.state(p)),
            trouble: Part::ALL.map(|p| c.trouble(p)),
            auto: c.auto,
            checking: c.waiting.is_some(),
            stuck: self.keeper.stuck(),
            key: c.key(),
        }
    }
    /// Hay algo que explicar en Avanzado: el logo lleva la marca.
    pub fn marked(&self) -> bool {
        self.compat.marked() || self.keeper.marked()
    }
    /// El acompañante contó con qué atajo se lo detiene. Si cambió, se dice una vez.
    pub fn taskbar_key(&mut self, key: usize) {
        if self.compat.known.key == key {
            return;
        }
        self.compat.known.key = key;
        self.compat.save();
        let text = match self.compat.key() {
            Some(keys) => say!(
                "Para volver a la barra de Windows: {}",
                "To get the Windows taskbar back: {}",
                crate::hotkey::shown(keys)
            ),
            None => tr!("Otro programa usa el atajo para volver a la barra de Windows. Hacelo con clic derecho en el logo").into(),
        };
        self.tell("\u{e765}", &text, None);
        self.compat_view()
    }
    /// Mira en un hilo aparte. Explorer puede tardar en armarse: insiste seis veces y nada más.
    pub fn compat_start(&mut self) {
        if self.compat.waiting.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let dock = self.dock as isize;
        std::thread::spawn(move || unsafe {
            CoInitializeEx(null(), COINIT_MULTITHREADED as u32);
            // Abierto apenas se entra a Windows, VEIL llega antes que Explorer.
            let start = Instant::now();
            while taskbar::look().0 == 0 && start.elapsed() < ARRIVES {
                std::thread::sleep(Duration::from_millis(200))
            }
            let mut seen = look();
            for _ in 0..5 {
                let states = judge(&seen);
                if !Part::ALL.iter().zip(states).any(|(p, s)| p.trouble(s)) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
                seen = look()
            }
            let sound = shell::sound(&seen.pins);
            if sound && fs::read(last_pins()).ok().as_ref() != Some(&seen.pins) {
                let _ = fs::write(last_pins(), &seen.pins);
            }
            let auto = seen.state.is_some_and(|s| s & 1 != 0);
            if tx.send((judge(&seen), auto)).is_ok() {
                events::ready(dock)
            }
            CoUninitialize();
        });
        self.compat.waiting = Some(rx);
        self.compat_view()
    }
    pub fn compat_ready(&mut self) -> bool {
        let Some(rx) = &self.compat.waiting else {
            return false;
        };
        let Ok((states, auto)) = rx.try_recv() else {
            return false;
        };
        self.compat.waiting = None;
        // Con la barra reemplazada el valor es de VEIL, no de la persona.
        self.compat.auto = auto && self.guard.is_none();
        self.compat_found(states, &build());
        true
    }
    pub fn compat_found(&mut self, states: States, build: &str) {
        let before = self.compat.known.clone();
        let news = self.compat.learn(states, build);
        if self.compat.known != before {
            self.compat.save()
        }
        let hides = self.compat.hides(build);
        if self.c.replace_taskbar && hides && self.guard.is_none() {
            self.manage_taskbar()
        } else if !hides {
            // Al soltarla, el acompañante devuelve la barra.
            self.guard = None
        }
        let text = match news[..] {
            [] => None,
            [part] => Some(say!(
                "Windows cambió. {}",
                "Windows changed. {}",
                part.backup()
            )),
            _ => Some(tr!("Windows cambió varias cosas. Tocá el logo para verlas").into()),
        };
        if let Some(text) = text {
            self.tell("\u{e7ba}", &text, None)
        }
        self.compat_view()
    }
    /// Se abrió Avanzado: ya no hace falta la marca.
    pub fn compat_seen(&mut self) {
        let stuck = self.keeper.seen();
        if self.compat.marked() {
            self.compat.known.seen = true;
            self.compat.save();
        } else if !stuck {
            return;
        }
        self.render()
    }
    pub fn compat_do(&mut self, what: Do) {
        match what {
            Do::Again => self.compat_start(),
            Do::Hide => self.taskbar_again(),
            Do::AutoHide => {
                let on = !self.compat.auto;
                if !crate::paths::tame() && taskbar::auto_hide(on) {
                    self.compat.auto = on
                } else {
                    self.panel.status = tr!("Windows no aceptó el cambio").into()
                }
                self.compat_view()
            }
        }
        self.panel()
    }
}

#[cfg(test)]
fn fine() -> Seen {
    let mut pins = vec![0];
    let name: Vec<u8> = "Editor.lnk"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    pins.extend((name.len() as u32).to_le_bytes());
    pins.extend(name);
    pins.push(255);
    Seen {
        bars: 1,
        state: Some(2),
        hidden: false,
        tray: Some(7),
        pins,
        desk: true,
        icons: true,
    }
}
#[test]
fn what_windows_answers() {
    use State::*;
    assert_eq!(judge(&fine()), [Some(Works); 4]);
    // La clase no existe.
    let gone = Seen {
        bars: 0,
        state: None,
        tray: None,
        desk: false,
        icons: false,
        pins: vec![],
        ..fine()
    };
    assert_eq!(judge(&gone), [Some(Missing); 4]);
    // El árbol está vacío, o no contesta.
    for tray in [Some(0), None] {
        let empty = Seen { tray, ..fine() };
        assert_eq!(judge(&empty)[1], Some(Changed));
        let hidden = Seen {
            hidden: true,
            ..empty
        };
        assert_eq!(judge(&hidden)[1], None);
    }
    // El formato está dañado.
    let good = fine().pins;
    let mut cut = good.clone();
    cut.truncate(12);
    let mut other = good.clone();
    other[0] = 9;
    for pins in [cut, other, vec![1, 2, 3]] {
        assert_eq!(judge(&Seen { pins, ..fine() })[2], Some(Changed));
    }
    let odd = Seen {
        state: Some(40),
        icons: false,
        ..fine()
    };
    let odd = judge(&odd);
    assert_eq!((odd[0], odd[3]), (Some(Changed), Some(Changed)));
}
#[test]
fn it_never_hides_without_checking() {
    use State::*;
    let mut c = Compat::default();
    assert!(!c.hides("1") && c.good(Part::Scenes));
    assert!(c.learn([Some(Works); 4], "1").is_empty());
    assert!(c.hides("1") && !c.marked());
    // Windows se actualizó: hay que volver a mirar antes de ocultar.
    assert!(!c.hides("2"));
    let broken = [Some(Changed), None, Some(Missing), Some(Works)];
    assert_eq!(c.learn(broken, "2"), [Part::Taskbar]);
    assert!(!c.hides("2") && c.marked());
    // Lo que no se pudo saber queda como estaba.
    assert_eq!(c.state(Part::Tray), Some(Works));
    // Se explica una vez; si se arregla y vuelve a fallar, de nuevo.
    assert!(c.learn(broken, "2").is_empty());
    c.known.seen = true;
    assert!(c.learn([Some(Works); 4], "2").is_empty() && !c.marked());
    assert_eq!(c.learn(broken, "2").len(), 1);
}
#[test]
fn damaged_pins_keep_the_last_ones() {
    let good = fine().pins;
    let last = || Some(good.clone());
    assert_eq!(choose_pins(good.clone(), || unreachable!()), good);
    assert_eq!(choose_pins(vec![7, 7], last), good);
    assert!(choose_pins(vec![7, 7], || Some(vec![1])).is_empty());
    // Sin ningún anclado no hay nada que recuperar.
    assert!(choose_pins(vec![], last).is_empty());
}
#[test]
fn how_this_windows_answers() {
    unsafe {
        CoInitializeEx(null(), COINIT_MULTITHREADED as u32);
    }
    let states = judge(&look());
    for (part, state) in Part::ALL.into_iter().zip(states) {
        println!("{}: {} · {}", part.name(), part.says(state), build())
    }
    assert_ne!(states[2], Some(State::Changed));
}
