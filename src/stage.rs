//! La escena del escritorio vista desde VEIL: cuándo se abre, cuándo se detiene y qué se le cuenta.
//! La página vive en `veil-scene.exe`; acá solo hay mensajes. El hilo de ventanas no espera.
use crate::{
    ambient, events, films, job, paths, scene,
    scene::{Miss, Reach},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::RECT,
    System::{Performance::*, Power::*, Registry::*},
    UI::{Shell::SHQueryUserNotificationState, WindowsAndMessaging::*},
};

/// Tapado más de esto, conviene cerrar: suspenderlo casi no libera memoria.
const HIDDEN: Duration = Duration::from_secs(60);
const TRIAL: Duration = Duration::from_secs(15);
/// Una página que no termina de abrir se queda sin vista.
const SHOT: Duration = Duration::from_secs(25);
/// Uso de la placa de video que se tolera, en porcentaje, y por cuánto tiempo.
const HEAVY: f32 = 15.;
const LONG: Duration = Duration::from_secs(30);
/// Código con el que `veil-scene` avisa que el escritorio cerró su ventana.
const NO_DESK: i32 = 6;
/// Y estos, que no hay video que mostrar o que Windows no trae con qué.
const NOTHING: i32 = 8;
const NO_PLAYER: i32 = 9;
/// La escena de fábrica que reproduce videos sin navegador.
pub const VIDEO: &str = "video";
/// En `interactive`, lo que vale para las que no tienen nada anotado. Solo viene de una versión vieja.
pub const EVERY: &str = "*";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Scenes {
    /// Identificador de la escena encendida, o vacío.
    pub active: String,
    /// Carpetas cuyos videos se pasan de a uno. Vacío es solo el video elegido.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub playlist: String,
    /// Carpetas de videos que agregó la persona.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub videos: Vec<String>,
    /// Con batería: `pause`, `slow` o `run`.
    pub battery: String,
    /// `ask` hasta que la persona lo pruebe, `icons` o `bottom`.
    pub place: String,
    pub spectrum: bool,
    /// Apagado, las escenas quedan solo para la vista de reposo.
    pub desktop: bool,
    /// Monitores donde se ve. Vacío es en todos.
    pub screens: Vec<String>,
    /// Escenas que miran el puntero también sobre las ventanas.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub beyond: Vec<String>,
    /// Cuánto del ratón le llega a cada escena, si la persona lo cambió.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub interactive: BTreeMap<String, Reach>,
    pub options: BTreeMap<String, BTreeMap<String, toml::Value>>,
}
impl Default for Scenes {
    fn default() -> Self {
        Self {
            active: String::new(),
            playlist: String::new(),
            videos: vec![],
            battery: "pause".into(),
            place: "ask".into(),
            spectrum: false,
            desktop: true,
            screens: vec![],
            beyond: vec![],
            interactive: BTreeMap::new(),
            options: BTreeMap::new(),
        }
    }
}
impl Scenes {
    pub fn valid(&self) -> bool {
        (self.active.is_empty() || scene::name(&self.active))
            && matches!(self.battery.as_str(), "pause" | "slow" | "run")
            && matches!(self.place.as_str(), "ask" | "icons" | "bottom")
            && self.options.len() <= 200
            && self.videos.len() <= 40
            && self.options.keys().all(|id| scene::name(id))
            && self.beyond.len() <= 200
            && self.beyond.iter().all(|id| scene::name(id))
            && self.interactive.len() <= 200
            && self
                .interactive
                .keys()
                .all(|id| id == EVERY || scene::name(id))
    }
    /// Lo más que se le puede dar. Las de VEIL no hacen nada con lo que no piden.
    pub fn most(s: &scene::Scene) -> Reach {
        if !factory(&s.id) || s.may(scene::Grant::Clicks) {
            Reach::Clicks
        } else if s.may(scene::Grant::Mouse) {
            Reach::Mouse
        } else {
            Reach::Still
        }
    }
    /// Lo que le llega si la persona no eligió: por dónde va el puntero, si su ficha lo pide.
    fn usual(&self, s: &scene::Scene) -> Reach {
        if !s.may(scene::Grant::Mouse) && !s.may(scene::Grant::Clicks) {
            return Reach::Still;
        }
        let every = self.interactive.get(EVERY).copied();
        every.unwrap_or(Reach::Mouse).min(Self::most(s))
    }
    pub fn reach(&self, s: &scene::Scene) -> Reach {
        let own = self.interactive.get(&s.id).copied();
        own.map_or_else(|| self.usual(s), |r| r.min(Self::most(s)))
    }
    pub fn set_reach(&mut self, s: &scene::Scene, r: Reach) {
        self.interactive.remove(&s.id);
        if self.usual(s) != r {
            self.interactive.insert(s.id.clone(), r);
        }
    }
    /// Mira el puntero también sobre las ventanas.
    pub fn far(&self, s: &scene::Scene) -> bool {
        self.reach(s) > Reach::Still && self.beyond.contains(&s.id)
    }
    pub fn flip_far(&mut self, id: &str) {
        match self.beyond.iter().position(|b| b == id) {
            Some(at) => {
                self.beyond.remove(at);
            }
            None => self.beyond.push(id.into()),
        }
    }
    /// Lo que se había elegido para una escena que se borra.
    pub fn forget(&mut self, id: &str) {
        self.options.remove(id);
        self.interactive.remove(id);
        self.beyond.retain(|b| b != id)
    }
    /// Hay un video de fondo, uno solo o una tanda.
    pub fn film(&self) -> bool {
        self.active == VIDEO
    }
    /// Lo elegido para una opción, o lo que trae la escena.
    pub fn value(&self, id: &str, o: &scene::Opt) -> toml::Value {
        let own = self.options.get(id).and_then(|m| m.get(&o.id));
        own.and_then(|v| o.accept(v))
            .or_else(|| o.accept(&o.value))
            .unwrap_or(o.value.clone())
    }
}

macro_rules! factory {
    ($($id:literal)*) => {
        const FACTORY: &[(&str, [(&str, &[u8]); 3])] = &[$((
            $id,
            [
                ("escena.toml", include_bytes!(concat!("../assets/escenas/", $id, "/escena.toml"))),
                ("index.html", include_bytes!(concat!("../assets/escenas/", $id, "/index.html"))),
                ("vista.jpg", include_bytes!(concat!("../assets/escenas/", $id, "/vista.jpg"))),
            ],
        ),)*];
    };
}
factory! { "aurora" "constelacion" "lluvia" "reloj" "vinilo" "ondas" "profundidad" "vidrio" "sakura" "cielo" "mar" "galaxia" "neon" "ventana" "nubes" "luciernagas" "nieve" "seda" "ascii" "video" }
pub fn factory(id: &str) -> bool {
    FACTORY.iter().any(|f| f.0 == id)
}
pub fn reserved() -> Vec<&'static str> {
    FACTORY.iter().map(|f| f.0).collect()
}
/// Deja las escenas de fábrica en una carpeta. Solo escribe lo que falta o cambió.
fn unpack(into: &Path) {
    for (id, files) in FACTORY {
        let dir = into.join(id);
        let _ = std::fs::create_dir_all(&dir);
        for (name, data) in files {
            let path = dir.join(name);
            if std::fs::read(&path).ok().as_deref() != Some(*data) {
                let _ = std::fs::write(path, data);
            }
        }
    }
}
#[derive(Clone, Debug)]
pub struct Known {
    pub scene: scene::Scene,
    pub dir: PathBuf,
}
pub fn own_folder() -> PathBuf {
    paths::root().join("escenas")
}
/// Las de fábrica y las de la persona.
pub fn all() -> Vec<Known> {
    let base = paths::root().join("cache/escenas");
    unpack(&base);
    let mut out: Vec<_> = FACTORY
        .iter()
        .filter_map(|(id, _)| {
            let dir = base.join(id);
            let mut scene = scene::Scene::read(&dir).ok()?;
            scene.translate();
            Some(Known { scene, dir })
        })
        .collect();
    let own = scene::list(&own_folder()).into_iter();
    out.extend(
        own.filter(|(_, s)| !factory(&s.id))
            .map(|(dir, scene)| Known { scene, dir }),
    );
    out
}
/// Copia la plantilla a una carpeta nueva y devuelve dónde quedó.
pub fn create(into: &Path) -> Result<Known, String> {
    let texts: [&[u8]; 2] = if crate::lang::spanish() {
        [
            include_bytes!("../assets/escenas/plantilla/escena.toml"),
            include_bytes!("../assets/escenas/plantilla/index.html"),
        ]
    } else {
        [
            include_bytes!("../assets/escenas/plantilla/en/escena.toml"),
            include_bytes!("../assets/escenas/plantilla/en/index.html"),
        ]
    };
    let files: [(&str, &[u8]); 3] = [
        ("escena.toml", texts[0]),
        ("index.html", texts[1]),
        (
            "vista.jpg",
            include_bytes!("../assets/escenas/plantilla/vista.jpg"),
        ),
    ];
    let id = (1..1000)
        .map(|n| match n {
            1 => crate::lang::pick("mi-escena", "my-scene").to_owned(),
            n => say!("mi-escena-{n}", "my-scene-{n}"),
        })
        .find(|id| !into.join(id).exists())
        .ok_or(tr!("Hay demasiadas escenas sin nombre"))?;
    let dir = into.join(&id);
    let failed = |e: std::io::Error| {
        say!(
            "No se pudo crear la escena: {e}",
            "Couldn’t create the scene: {e}"
        )
    };
    std::fs::create_dir_all(&dir).map_err(failed)?;
    for (name, data) in files {
        let text = String::from_utf8(data.to_vec()).map(|t| t.replace("mi-escena", &id));
        let data = text.map_or(data.to_vec(), String::into_bytes);
        std::fs::write(dir.join(name), data).map_err(failed)?
    }
    let scene = scene::Scene::read(&dir)?;
    Ok(Known { scene, dir })
}
/// Versión de WebView2 instalada. Solo mira el registro: VEIL no lo descarga.
pub fn browser() -> Option<String> {
    let id = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\",
        ),
        (HKEY_CURRENT_USER, r"Software\Microsoft\EdgeUpdate\Clients\"),
    ]
    .into_iter()
    .find_map(|(root, path)| {
        let (mut text, mut size) = ([0u16; 64], 128u32);
        let read = unsafe {
            RegGetValueW(
                root,
                crate::wide(&format!("{path}{id}")).as_ptr(),
                crate::wide("pv").as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                text.as_mut_ptr().cast(),
                &mut size,
            )
        };
        let version = crate::shell::string(&text);
        (read == 0 && !version.is_empty() && version != "0.0.0.0").then_some(version)
    })
}
fn program() -> Option<PathBuf> {
    let exe = std::env::current_exe()
        .ok()?
        .with_file_name("veil-scene.exe");
    exe.is_file().then_some(exe)
}

/// Lo que se ve en un momento dado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Situation {
    /// Por zona: sus ventanas la tapan casi entera.
    pub covered: Vec<bool>,
    /// Juego, video o presentación a pantalla completa.
    pub full: bool,
    pub battery: bool,
    pub saver: bool,
    pub remote: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// Cerrada, con el motivo.
    Closed(&'static str),
    Open {
        paused: Vec<bool>,
        slow: bool,
    },
}
/// Decide sin mirar nada: se prueba con tiempos inventados.
#[derive(Default)]
pub struct Judge {
    hidden: Option<Instant>,
}
impl Judge {
    pub fn decide(&mut self, s: &Situation, battery: &str, now: Instant) -> Want {
        let resting = s.battery && battery == "pause";
        let mut hidden = resting || !s.covered.is_empty() && s.covered.iter().all(|c| *c);
        let closed = if s.full {
            Some(tr!("En pausa mientras hay algo a pantalla completa"))
        } else if s.saver {
            Some(tr!("En pausa por el ahorro de energía"))
        } else if s.remote {
            Some(tr!("En pausa en una sesión remota"))
        } else {
            None
        };
        hidden |= closed.is_some();
        if !hidden {
            self.hidden = None
        }
        let since = hidden.then(|| *self.hidden.get_or_insert(now));
        if let Some(why) = closed {
            // Al terminar vuelve sin esperar: no queda contada como tapada.
            self.hidden = None;
            return Want::Closed(why);
        }
        if since.is_some_and(|t| now.duration_since(t) > HIDDEN) {
            return Want::Closed(if resting {
                tr!("En pausa con batería")
            } else {
                tr!("En pausa mientras no se ve")
            });
        }
        Want::Open {
            paused: s.covered.iter().map(|c| *c || resting).collect(),
            slow: s.battery && battery == "slow",
        }
    }
}
/// Parte de un área que tapan estas ventanas, de 0 a 1. Se mira en una grilla de puntos.
pub fn cover(area: [i32; 4], windows: &[RECT]) -> f32 {
    const N: i32 = 40;
    let [x, y, w, h] = area;
    let mut hits = 0;
    for i in 0..N {
        for j in 0..N {
            let (px, py) = (x + w * (2 * i + 1) / (2 * N), y + h * (2 * j + 1) / (2 * N));
            let on = |r: &RECT| (r.left..r.right).contains(&px) && (r.top..r.bottom).contains(&py);
            hits += windows.iter().any(on) as i32
        }
    }
    hits as f32 / (N * N) as f32
}
/// Batería, ahorro de energía, sesión remota y presentación, según Windows.
pub fn power() -> Situation {
    let mut s = Situation::default();
    unsafe {
        let mut p = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut p) != 0 {
            s.battery = p.ACLineStatus == 0;
            s.saver = p.SystemStatusFlag == 1
        }
        s.remote = GetSystemMetrics(SM_REMOTESESSION) != 0;
        let mut state = 0;
        // 3: juego en Direct3D exclusivo. 4: presentación.
        s.full = SHQueryUserNotificationState(&mut state) >= 0 && matches!(state, 3 | 4)
    }
    s
}

/// Carga de la batería, si hay.
pub fn battery() -> Option<u8> {
    let mut p = SYSTEM_POWER_STATUS::default();
    let read = unsafe { GetSystemPowerStatus(&mut p) } != 0;
    (read && p.BatteryLifePercent <= 100 && p.BatteryFlag & 128 == 0)
        .then_some(p.BatteryLifePercent)
}

/// Lo que gasta la escena, todos sus procesos juntos.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Use {
    pub cpu: f32,
    pub gpu: f32,
    pub memory: u64,
}
/// El video que se ve ahora, según quien lo reproduce.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    pub file: String,
    /// Lugar en la tanda, desde uno, y cuántos son.
    pub place: usize,
    pub of: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Ready(u32),
    Line(String),
    Used(Use),
    Clip(Clip),
    /// Un video que no se pudo ver y por qué.
    Skip(String, String),
    /// Lo que la página pidió y no tiene. Va entero cada vez: vacío es que ya está todo.
    Missing(Vec<Miss>),
    Ended(i32),
}
/// Por dónde iba el video: al reabrir sigue ahí. Lo escribe el hilo que lee, sin despertar a nadie.
type Mark = Arc<Mutex<Option<(String, f64)>>>;
fn mark_file() -> PathBuf {
    paths::root().join("cache/video.txt")
}
/// Lo anotado la última vez que VEIL estuvo abierto.
fn recall() -> Option<(String, f64)> {
    let text = std::fs::read_to_string(mark_file()).ok()?;
    let (second, file) = text.split_once('\n')?;
    let second: f64 = second.parse().ok()?;
    second.is_finite().then(|| (file.to_owned(), second))
}
/// Lo que cuenta el reproductor de video. Lo demás no le interesa a nadie.
fn told(line: &str, mark: Option<&Mark>) -> Option<Event> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let file = || v["archivo"].as_str().unwrap_or("").to_owned();
    let count = |key: &str| v[key].as_u64().unwrap_or(0) as usize;
    let set = |at| {
        if let Some(mut m) = mark.and_then(|m| m.lock().ok()) {
            *m = Some((file(), at))
        }
    };
    match v["kind"].as_str()? {
        "avance" => {
            set(v["segundo"].as_f64().unwrap_or(0.));
            None
        }
        "video" => {
            set(0.);
            Some(Event::Clip(Clip {
                file: file(),
                place: count("puesto"),
                of: count("de"),
            }))
        }
        "salto" => Some(Event::Skip(
            file(),
            v["por"].as_str().unwrap_or("").to_owned(),
        )),
        _ => None,
    }
}
/// Lo que le falta a una página, si este renglón lo cuenta.
fn missing(line: &str) -> Option<Vec<Miss>> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    if v["kind"] != "faltan" {
        return None;
    }
    let list = v["lista"].as_array()?.iter().take(20);
    let text = |v: &serde_json::Value| Some(v.as_str()?.to_owned());
    let all = list.map(|m| {
        Some(Miss {
            site: text(&m[0])?,
            file: text(&m[1])?,
        })
    });
    all.collect()
}
/// Anota lo que le falta a una escena. Devuelve qué decirle a la persona, una sola vez: una página
/// puede ir pidiendo archivos de a uno.
fn lacks(all: &mut BTreeMap<String, Vec<Miss>>, spec: &Spec, list: Vec<Miss>) -> Option<String> {
    let Some(first) = list.first().map(Miss::label) else {
        all.remove(&spec.id);
        return None;
    };
    let (name, n) = (&spec.name, list.len() - 1);
    if all.insert(spec.id.clone(), list).is_some() {
        return None;
    }
    Some(match n {
        0 => say!("A «{name}» le falta {first}", "“{name}” is missing {first}"),
        n => say!(
            "A «{name}» le falta {first} y {n} más",
            "“{name}” is missing {first} and {n} more"
        ),
    })
}
/// Por qué no se vio un video, para seguir la frase «Salteé «x»: …».
pub fn reason(code: &str) -> &'static str {
    match code {
        "falta" => tr!("ya no está en su lugar"),
        "permiso" => tr!("Windows no deja leerlo"),
        "codec" => tr!("a Windows le falta el códec, que se baja de Microsoft Store"),
        "mudo" => tr!("trae sonido pero no imagen"),
        _ => tr!("está dañado o a medio bajar"),
    }
}
/// Cómo se abre una escena. Si algo de esto cambia, hay que abrirla de nuevo.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
    pub place: &'static str,
    /// Con `under`, la ventana que la escena tiene siempre encima.
    pub under: isize,
    /// Carpeta de su navegador. Dos escenas abiertas a la vez no pueden compartirla.
    pub folder: String,
    pub zones: Vec<([i32; 4], f32)>,
    pub rhythm: bool,
    pub quiet: bool,
    pub english: bool,
    pub develop: bool,
    /// Recibe el teclado, como cualquier ventana. Nunca una que va en el escritorio.
    pub keys: bool,
}
impl Spec {
    fn arguments(&self, data: &Path) -> Vec<std::ffi::OsString> {
        let mut out: Vec<std::ffi::OsString> = vec![
            "--datos".into(),
            data.join(&self.folder).into(),
            "--escena".into(),
            self.dir.clone().into(),
            "--lugar".into(),
            match self.place {
                "under" => format!("under:{}", self.under).into(),
                place => place.into(),
            },
        ];
        for ([x, y, w, h], scale) in &self.zones {
            out.push("--zona".into());
            out.push(format!("{x},{y},{w},{h},{scale}").into())
        }
        for (on, name) in [
            (self.rhythm, "--ritmo"),
            (self.quiet, "--quieta"),
            (self.english, "--ingles"),
            (self.develop, "--desarrollo"),
            (self.keys && self.place == "window", "--teclado"),
        ] {
            if on {
                out.push(name.into())
            }
        }
        out
    }
}
/// Uso de la placa de video de unos procesos: el motor más ocupado.
struct Gpu(PDH_HQUERY, PDH_HCOUNTER);
impl Gpu {
    fn new() -> Option<Self> {
        unsafe {
            let (mut query, mut counter) = (std::ptr::null_mut(), std::ptr::null_mut());
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let own = Self(query, std::ptr::null_mut());
            let name = crate::wide(r"\GPU Engine(*)\Utilization Percentage");
            if PdhAddEnglishCounterW(query, name.as_ptr(), 0, &mut counter) != 0 {
                return None;
            }
            PdhCollectQueryData(query);
            let own = {
                std::mem::forget(own);
                Self(query, counter)
            };
            Some(own)
        }
    }
    fn read(&self, ids: &[u32]) -> f32 {
        unsafe {
            if PdhCollectQueryData(self.0) != 0 {
                return 0.;
            }
            let (mut size, mut count) = (0, 0);
            let format = PDH_FMT_DOUBLE;
            PdhGetFormattedCounterArrayW(
                self.1,
                format,
                &mut size,
                &mut count,
                std::ptr::null_mut(),
            );
            if size == 0 {
                return 0.;
            }
            let each = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            // Al final del arreglo van los nombres, por eso no alcanza con contar elementos.
            let mut list: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::new();
            list.resize_with((size as usize).div_ceil(each), Default::default);
            let list_ptr = list.as_mut_ptr();
            if PdhGetFormattedCounterArrayW(self.1, format, &mut size, &mut count, list_ptr) != 0 {
                return 0.;
            }
            let mut engines: BTreeMap<String, f64> = BTreeMap::new();
            for item in &list[..count as usize] {
                let mut n = 0;
                while *item.szName.add(n) != 0 {
                    n += 1
                }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, n));
                if let Some((id, engine)) = engine(&name) {
                    if ids.contains(&id) {
                        *engines.entry(engine).or_default() += item.FmtValue.Anonymous.doubleValue
                    }
                }
            }
            engines.values().fold(0f64, |a, b| a.max(*b)) as f32
        }
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}
/// «pid_123_luid_…_eng_0_engtype_3D» en proceso y motor.
fn engine(name: &str) -> Option<(u32, String)> {
    let (id, rest) = name.strip_prefix("pid_")?.split_once('_')?;
    Some((id.parse().ok()?, rest.into()))
}
/// Un proceso `veil-scene` en marcha. Soltarlo lo cierra, sin esperar.
pub struct Host {
    pub spec: Spec,
    send: Option<Sender<String>>,
    events: Receiver<Event>,
    work: Option<JoinHandle<()>>,
}
impl Host {
    /// `before` es el hilo del anterior: comparten la carpeta del navegador y no pueden convivir.
    fn open(spec: Spec, dock: isize, before: Option<JoinHandle<()>>, mark: Option<Mark>) -> Self {
        let (send, orders) = channel::<String>();
        let (tx, events) = channel();
        let own = spec.clone();
        let work = std::thread::spawn(move || {
            if let Some(before) = before {
                let _ = before.join();
            }
            let tell = move |tx: &Sender<Event>, e| {
                let _ = tx.send(e);
                events::ready(dock)
            };
            let code = run(&own, orders, &tx, &tell, mark).unwrap_or_else(|e| {
                tell(&tx, Event::Line(e));
                -1
            });
            tell(&tx, Event::Ended(code))
        });
        Self {
            spec,
            send: Some(send),
            events,
            work: Some(work),
        }
    }
    pub fn say(&self, text: impl Into<String>) {
        if let Some(send) = &self.send {
            let _ = send.send(text.into());
        }
    }
    /// Corta la entrada: el proceso termina solo. Devuelve el hilo que lo está esperando.
    fn close(mut self) -> Option<JoinHandle<()>> {
        self.send = None;
        self.work.take()
    }
}
fn run(
    spec: &Spec,
    orders: Receiver<String>,
    tx: &Sender<Event>,
    tell: &(impl Fn(&Sender<Event>, Event) + Clone + Send + 'static),
    mark: Option<Mark>,
) -> Result<i32, String> {
    let exe = program().ok_or(tr!("Falta veil-scene.exe junto a veil.exe"))?;
    let data = paths::root().join("cache/webview");
    let start = Instant::now();
    let job = job::Job::new(job::MEMORY).ok_or(tr!("Windows no dejó crear el encierro"))?;
    let mut child = Command::new(exe)
        .args(spec.arguments(&data))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| {
            say!(
                "No se pudo abrir la escena: {e}",
                "Couldn’t open the scene: {e}"
            )
        })?;
    if spec.keys {
        // La abrió un clic en VEIL: puede quedar adelante, como cualquier ventana recién abierta.
        unsafe { AllowSetForegroundWindow(child.id()) };
    }
    // El navegador tarda en arrancar: el proceso entra al encierro mucho antes.
    if !job.take(child.as_raw_handle() as isize) {
        let _ = child.kill();
        return Err(tr!("Windows no dejó encerrar la escena").into());
    }
    let mut input = child.stdin.take().ok_or(tr!("Sin entrada"))?;
    let output = child.stdout.take().ok_or(tr!("Sin salida"))?;
    let closed = Arc::new(Mutex::new(None::<Instant>));
    let shut = closed.clone();
    // El anterior ya terminó: lo último que anotó es de verdad lo último.
    let from = mark.as_ref().and_then(|m| m.lock().ok()?.clone());
    let from = from.map(|(file, second)| {
        let file = scene::json(&file);
        format!(r#"{{"kind":"seguir","archivo":{file},"segundo":{second}}}"#)
    });
    std::thread::spawn(move || {
        for text in from.into_iter().chain(orders) {
            if writeln!(input, "{text}").is_err() {
                break;
            }
        }
        if let Ok(mut m) = shut.lock() {
            *m = Some(Instant::now())
        }
    });
    let (lines, say) = (tx.clone(), tell.clone());
    let video = spec.id == VIDEO;
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let ready = line.contains(r#""kind":"lista""#);
            let event = if ready {
                Event::Ready(start.elapsed().as_millis() as u32)
            } else if video && line.starts_with('{') {
                match told(&line, mark.as_ref()) {
                    Some(event) => event,
                    None => continue,
                }
            } else if let Some(list) = missing(&line) {
                Event::Missing(list)
            } else {
                Event::Line(line)
            };
            say(&lines, event)
        }
        // Queda anotado para la próxima vez que se abra VEIL.
        let last = mark.as_ref().and_then(|m| m.lock().ok()?.clone());
        if let Some((file, second)) = last {
            let _ = std::fs::write(mark_file(), format!("{second}\n{file}"));
        }
    });
    let mut gpu = None;
    let (mut last, mut spent) = (Instant::now(), job.spent());
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Ok(status.code().unwrap_or(-1));
        }
        let stopping = closed.lock().ok().and_then(|m| *m);
        if stopping.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            // Al soltar el trabajo, Windows termina lo que quede.
            return Ok(0);
        }
        let wait = if stopping.is_some() || start.elapsed().as_secs() < 3 {
            60
        } else {
            500
        };
        std::thread::sleep(Duration::from_millis(wait));
        if stopping.is_none() && last.elapsed().as_secs() >= 5 {
            let gpu = gpu.get_or_insert_with(Gpu::new);
            let now = job.spent();
            let cpu = (now.cpu - spent.cpu) / last.elapsed().as_secs_f64() / cores * 100.;
            let used = Use {
                cpu: cpu as f32,
                gpu: gpu.as_ref().map_or(0., |g| g.read(&job.processes())),
                memory: now.memory,
            };
            (last, spent) = (Instant::now(), now);
            tell(tx, Event::Used(used))
        }
    }
}

/// Saca la vista de una escena: la abre fuera de la pantalla, le da un momento y la cierra. Devuelve lo
/// que le faltó, o nada si no se pudo.
pub fn shoot(dir: &Path) -> Option<Vec<Miss>> {
    browser()?;
    let (exe, job) = (program()?, job::Job::new(job::MEMORY)?);
    let data = paths::root().join("cache/webview/vista");
    let to = dir.join(scene::PICTURE);
    let mut child = Command::new(exe)
        .arg("--datos")
        .arg(&data)
        .arg("--escena")
        .arg(dir)
        // A mitad de escala, la página cree que tiene 1280 × 720.
        .args(["--lugar", "over", "--zona", "-12000,0,640,360,0.5"])
        .args(["--espera", "3000", "--vista"])
        .arg(&to)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .ok()?;
    if !job.take(child.as_raw_handle() as isize) {
        let _ = child.kill();
        return None;
    }
    let output = child.stdout.take()?;
    let read = std::thread::spawn(move || {
        let lines = BufReader::new(output).lines().map_while(Result::ok);
        lines.filter_map(|l| missing(&l)).last()
    });
    let start = Instant::now();
    while matches!(child.try_wait(), Ok(None)) && start.elapsed() < SHOT {
        std::thread::sleep(Duration::from_millis(50))
    }
    // Termina lo que quede, también los procesos del navegador.
    drop(job);
    let _ = child.wait();
    let lost = read.join().ok()?.unwrap_or_default();
    let _ = std::fs::remove_dir_all(data);
    let seen = scene::jpeg(&std::fs::read(to).ok()?) == Some([640, 360]);
    seen.then_some(lost)
}

/// Lo último que se contó, para no repetirlo y para ponerse al día con una que recién abre.
#[derive(Default)]
struct Talk {
    last: BTreeMap<String, String>,
    /// Portada ya codificada y a cuál corresponde.
    art: (u64, String),
}
impl Talk {
    fn put(&mut self, key: &str, text: String) -> Option<String> {
        if self.last.get(key) == Some(&text) {
            return None;
        }
        self.last.insert(key.into(), text.clone());
        Some(text)
    }
}
fn value(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => scene::json(s),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Integer(n) => n.to_string(),
        toml::Value::Float(n) if n.is_finite() => n.to_string(),
        _ => "null".into(),
    }
}
#[derive(Default)]
pub struct Stage {
    pub dock: isize,
    desk: Option<Host>,
    /// La del escritorio ya dibujó.
    live: bool,
    /// Ventana suelta para mirar una escena sin tocar el escritorio.
    pub window: Option<Host>,
    /// La ventana ya muestra la página.
    shown: bool,
    /// Hilos de los que se están cerrando, por carpeta.
    closing: BTreeMap<String, JoinHandle<()>>,
    judge: Judge,
    talk: Talk,
    crashes: Vec<Instant>,
    /// Escena que falló tres veces seguidas: no se vuelve a abrir sola.
    broken: Option<String>,
    pub why: String,
    pub used: BTreeMap<String, Use>,
    heavy: Option<Instant>,
    slow: bool,
    paused: Vec<bool>,
    /// Prueba debajo de los iconos: qué escena y desde cuándo.
    pub trial: Option<(String, Instant)>,
    /// El video que se ve y los que no se pudieron ver, con el motivo.
    pub clip: Option<Clip>,
    pub skips: BTreeMap<String, String>,
    /// Lo que le falta a cada escena que se abrió.
    pub missing: BTreeMap<String, Vec<Miss>>,
    /// Una prueba escucha a la página: lo que cuenta queda acá.
    pub probe: bool,
    #[cfg(debug_assertions)]
    pub heard: Vec<String>,
    mark: Option<Mark>,
    retry: Option<Instant>,
    looked: Option<Instant>,
    /// Desde cuándo falta el escritorio de Windows.
    bare: Option<Instant>,
}
impl Stage {
    pub fn running(&self) -> bool {
        self.desk.is_some()
    }
    /// La página ya se ve. Recién abierta, detrás solo hay una ventana vacía.
    pub fn ready(&self) -> bool {
        self.running() && self.live
    }
    /// Identificadores de lo que está abierto, en el escritorio o en una ventana.
    pub fn open(&self) -> Vec<&str> {
        let both = self.desk.iter().chain(&self.window);
        both.map(|h| h.spec.id.as_str()).collect()
    }
    pub fn broken(&self, id: &str) -> bool {
        self.broken.as_deref() == Some(id)
    }
    /// Permite volver a intentar con una escena que había fallado.
    pub fn forgive(&mut self) {
        self.broken = None;
        self.crashes.clear();
        self.skips.clear();
        self.retry = None
    }
    /// Pasa al video que sigue.
    pub fn next(&self) {
        if let Some(h) = self.desk.as_ref().filter(|h| h.spec.id == VIDEO) {
            h.say(r#"{"kind":"siguiente"}"#)
        }
    }
    /// Segundos que quedan para aceptar la prueba.
    pub fn left(&self) -> Option<u64> {
        let (_, start) = self.trial.as_ref()?;
        Some(TRIAL.saturating_sub(start.elapsed()).as_secs_f32().ceil() as u64)
    }
    fn shut(&mut self, host: Host) {
        let folder = host.spec.folder.clone();
        if let Some(work) = host.close() {
            self.closing.insert(folder, work);
        }
    }
    pub fn close(&mut self, why: &str) {
        self.why = why.into();
        self.clip = None;
        if let Some(h) = self.desk.take() {
            self.shut(h)
        }
    }
    /// Abre un proceso y le cuenta cómo está todo ahora.
    fn start(&mut self, spec: Spec, options: Vec<String>) -> Host {
        let before = self.closing.remove(&spec.folder);
        // La ventana suelta empieza siempre del principio.
        let mark = (spec.id == VIDEO && spec.place != "window").then(|| {
            let mark = self
                .mark
                .get_or_insert_with(|| Arc::new(Mutex::new(recall())));
            mark.clone()
        });
        let host = Host::open(spec, self.dock, before, mark);
        let art = format!(r#","portada":{}}}"#, scene::json(&self.talk.art.1));
        for (key, text) in &self.talk.last {
            host.say(match key.as_str() {
                "musica" => text.trim_end_matches('}').to_owned() + &art,
                _ => text.clone(),
            })
        }
        for text in options {
            host.say(text)
        }
        host
    }
    /// Abre una ventana para mirar o escribir una escena.
    pub fn look(&mut self, spec: Spec, options: Vec<String>) {
        if let Some(h) = self.window.take() {
            self.shut(h)
        }
        self.window = Some(self.start(spec, options))
    }
    #[cfg(debug_assertions)]
    pub fn looking(&self) -> bool {
        self.shown
    }
    /// Espera a que terminen los que se están cerrando. Solo para las pruebas.
    #[cfg(debug_assertions)]
    pub fn wait(&mut self) {
        for (_, work) in std::mem::take(&mut self.closing) {
            let _ = work.join();
        }
    }
    pub fn stop_looking(&mut self) {
        self.shown = false;
        if let Some(h) = self.window.take() {
            self.shut(h)
        }
    }
    /// Deja la escena como corresponde a lo que se ve ahora.
    pub fn settle(&mut self, wanted: Option<(Spec, Vec<String>)>, s: &Situation, battery: &str) {
        let Some((spec, options)) = wanted else {
            self.close("");
            return;
        };
        if self.broken(&spec.id) {
            return;
        }
        let (paused, slow) = match self.judge.decide(s, battery, Instant::now()) {
            Want::Closed(why) => return self.close(why),
            Want::Open { paused, slow } => (paused, slow),
        };
        if self.desk.as_ref().is_some_and(|h| h.spec != spec) {
            self.close("")
        }
        if self.desk.is_none() {
            if self.retry.is_some_and(|t| Instant::now() < t) {
                return;
            }
            // Nada que ver todavía: se abre cuando haga falta.
            if !paused.is_empty() && paused.iter().all(|p| *p) {
                return;
            }
            self.why = tr!("Abriendo…").into();
            self.live = false;
            (self.slow, self.heavy) = (false, None);
            self.paused = vec![false; paused.len()];
            self.desk = Some(self.start(spec, options))
        }
        let Some(host) = &self.desk else { return };
        for (i, on) in paused.iter().enumerate() {
            if self.paused.get(i) != Some(on) {
                host.say(format!(r#"{{"kind":"pausa","zona":{i},"si":{on}}}"#))
            }
        }
        self.paused = paused;
        let heavy = self.heavy.is_some_and(|t| t.elapsed() > LONG);
        if (slow || heavy) != self.slow {
            // Una vez aliviada se queda así: ir y volver sería peor.
            if slow || heavy || self.heavy.is_none() {
                self.slow = slow || heavy;
                let n = if self.slow { 15 } else { 60 };
                host.say(format!(r#"{{"kind":"cuadros","n":{n}}}"#))
            }
        }
    }
    /// Lo que contaron los procesos. Devuelve si hay algo nuevo y un aviso para la persona.
    pub fn listen(&mut self) -> (bool, Option<String>) {
        let (mut changed, mut ended, mut notice) = (false, false, None);
        for e in self.window.iter().flat_map(|h| h.events.try_iter()) {
            match e {
                Event::Ready(_) => self.shown = true,
                Event::Ended(_) => ended = true,
                Event::Line(text) if !text.starts_with('{') => notice = Some(text),
                #[cfg(debug_assertions)]
                Event::Line(text) if text.contains(r#""kind":"pagina""#) => self.heard.push(text),
                Event::Missing(list) => {
                    let Some(h) = &self.window else { continue };
                    changed = true;
                    notice = lacks(&mut self.missing, &h.spec, list).or(notice)
                }
                _ => {}
            }
        }
        if ended {
            changed = true;
            self.stop_looking()
        }
        let Some(host) = &self.desk else {
            return (changed, notice);
        };
        let (id, name) = (host.spec.id.clone(), host.spec.name.clone());
        for e in host.events.try_iter().collect::<Vec<_>>() {
            changed = true;
            match e {
                Event::Ready(ms) => {
                    self.live = true;
                    self.why = say!(
                        "En marcha · tardó {:.1} s",
                        "Running · took {:.1} s",
                        ms as f32 / 1000.
                    )
                }
                Event::Clip(clip) => {
                    self.skips.remove(&clip.file);
                    self.clip = Some(clip)
                }
                Event::Skip(file, why) => {
                    // Una vez por archivo: en cada vuelta sería un aviso repetido.
                    if self.skips.insert(file.clone(), why.clone()).is_none() {
                        let (name, why) = (films::name(&file), reason(&why));
                        notice = Some(say!("Salteé «{name}»: {why}", "Skipped “{name}”: {why}"))
                    }
                }
                Event::Used(u) => {
                    self.used.insert(id.clone(), u);
                    // Un video lo decodifica una parte aparte de la placa, y no tiene cuadros que bajar.
                    if u.gpu > HEAVY && id != VIDEO {
                        let since = *self.heavy.get_or_insert_with(Instant::now);
                        if since.elapsed() > LONG && !self.slow {
                            notice = Some(say!(
                                "«{name}» usaba mucho la placa de video: bajé sus cuadros", "“{name}” was using a lot of the graphics card, so I lowered its frames"
                            ))
                        }
                    } else if !self.slow {
                        self.heavy = None
                    }
                }
                Event::Missing(list) => {
                    let Some(h) = &self.desk else { continue };
                    notice = lacks(&mut self.missing, &h.spec, list).or(notice)
                }
                #[cfg(debug_assertions)]
                Event::Line(text) if text.contains(r#""kind":"pagina""#) => self.heard.push(text),
                Event::Line(text) if text.starts_with('{') => {}
                Event::Line(text) => {
                    // No es un fallo de la página: reintentar no lo arregla.
                    self.broken = Some(id.clone());
                    self.close(&text);
                    return (true, Some(text));
                }
                Event::Ended(code) => {
                    self.close("");
                    self.retry = Some(Instant::now() + Duration::from_secs(2));
                    let end = match code {
                        NOTHING if self.skips.is_empty() => {
                            Some(tr!("No hay videos en esa carpeta: queda tu fondo de siempre"))
                        }
                        NOTHING if self.skips.len() == 1 => {
                            // Recién se avisó cuál y por qué.
                            Some(tr!("No se pudo ver: queda tu fondo de siempre"))
                        }
                        NOTHING => {
                            Some(tr!("Ningún video se pudo ver: queda tu fondo de siempre"))
                        }
                        NO_PLAYER => Some(tr!("A Windows le falta el paquete de características multimedia, en Características opcionales")),
                        _ => None,
                    };
                    if let Some(end) = end {
                        self.broken = Some(id);
                        self.why = end.into();
                        return (true, notice.or(Some(end.into())));
                    }
                    // Explorer se reinició: no es culpa de la escena.
                    if code == NO_DESK {
                        return (true, None);
                    }
                    self.crashes.retain(|t| t.elapsed().as_secs() < 60);
                    self.crashes.push(Instant::now());
                    if self.crashes.len() >= 3 {
                        self.broken = Some(id.clone());
                        self.why = tr!("Falló tres veces y la apagué").into();
                        notice = Some(say!(
                            "La escena «{name}» falló tres veces y la apagué",
                            "The scene “{name}” failed three times and I turned it off"
                        ))
                    } else {
                        self.why = match code {
                            3 => tr!("Dejó de responder"),
                            7 => tr!("Usó demasiada memoria"),
                            _ => tr!("Se cerró sola"),
                        }
                        .into()
                    }
                    return (true, notice);
                }
            }
        }
        (changed, notice)
    }
    fn tell(&mut self, key: &str, text: String) {
        if let Some(text) = self.talk.put(key, text) {
            for h in self.desk.iter().chain(&self.window) {
                h.say(text.clone())
            }
        }
    }
    pub fn theme(&mut self, t: &crate::Theme, dark: bool) {
        let [back, fg, accent] = [t.bg, t.fg, t.accent].map(crate::themes::text);
        self.tell(
            "tema",
            format!(
                r#"{{"kind":"tema","fondo":"{back}","texto":"{fg}","acento":"{accent}","oscuro":{dark}}}"#
            ),
        )
    }
    pub fn system(&mut self, cpu: u8, memory: u8, battery: Option<u8>) {
        let battery = battery.map_or("null".into(), |b| b.to_string());
        self.tell(
            "sistema",
            format!(r#"{{"kind":"sistema","cpu":{cpu},"memoria":{memory},"bateria":{battery}}}"#),
        )
    }
    pub fn music(&mut self, s: Option<&crate::media::Session>) {
        let song = |s: &crate::media::Session| {
            format!(
                r#""titulo":{},"artista":{},"sonando":{},"avance":{:.1},"duracion":{:.1}"#,
                scene::json(&s.title),
                scene::json(&s.artist),
                s.playing,
                s.at(Instant::now()),
                s.length
            )
        };
        let body = s.map_or(r#""titulo":"","artista":"","sonando":false"#.into(), song);
        let text = format!(r#"{{"kind":"musica",{body}}}"#);
        // La imagen solo viaja cuando cambia: el otro lado guarda la última.
        let cover = s.and_then(|s| s.cover.as_ref());
        let key = cover.map_or(0, |c| c.key);
        if self.talk.art.0 == key {
            return self.tell("musica", text);
        }
        let data = cover.and_then(|c| picture(&c.pixels)).unwrap_or_default();
        let whole = format!(
            r#"{},"portada":{}}}"#,
            text.trim_end_matches('}'),
            scene::json(&data)
        );
        self.talk.art = (key, data);
        self.talk.last.insert("musica".into(), text);
        for h in self.desk.iter().chain(&self.window) {
            h.say(whole.clone())
        }
    }
    /// Las carpetas de la tanda cambiaron.
    pub fn tape(&self, c: &Scenes) {
        for h in self.desk.iter().chain(&self.window) {
            if h.spec.id == VIDEO {
                h.say(tape(c))
            }
        }
    }
    /// Una opción cambió: se ve en el acto, esté donde esté la escena.
    pub fn option(&self, scene: &str, id: &str, v: &toml::Value) {
        for h in self.desk.iter().chain(&self.window) {
            if h.spec.id == scene {
                h.say(option(id, v))
            }
        }
    }
    /// Cambió cuánto del ratón le llega.
    pub fn reach(&self, scene: &str, c: &Scenes, s: &scene::Scene) {
        for h in self.desk.iter().chain(&self.window) {
            if h.spec.id == scene {
                h.say(reach(c, s))
            }
        }
    }
    /// Un movimiento inventado del ratón, para las pruebas.
    #[cfg(debug_assertions)]
    pub fn poke(&self, [x, y]: [i32; 2], act: &str, turn: i32) {
        if let Some(h) = &self.desk {
            h.say(format!(
                r#"{{"kind":"raton","x":{x},"y":{y},"gesto":"{act}","n":{turn}}}"#
            ))
        }
    }
    /// VEIL se abre antes que el escritorio: una escena debajo de los iconos espera a que estén, en
    /// lugar de fallar tres veces y quedar apagada. Con otro escritorio no se espera para siempre.
    pub fn early(&mut self, ready: bool) -> bool {
        const ARRIVES: Duration = Duration::from_secs(90);
        if ready {
            self.bare = None;
            return false;
        }
        self.bare.get_or_insert_with(Instant::now).elapsed() < ARRIVES
    }
    /// Mirar qué tapa cada ventana cuesta: con dos veces por segundo alcanza.
    pub fn due(&mut self) -> bool {
        let due = self.looked.is_none_or(|t| t.elapsed().as_millis() >= 400);
        if due {
            self.looked = Some(Instant::now())
        }
        due
    }
}
pub fn option(id: &str, v: &toml::Value) -> String {
    format!(
        r#"{{"kind":"opcion","id":{},"value":{}}}"#,
        scene::json(id),
        value(v)
    )
}
fn tape(c: &Scenes) -> String {
    let list: Vec<_> = films::folders(&c.playlist)
        .into_iter()
        .map(scene::json)
        .collect();
    format!(r#"{{"kind":"carpetas","rutas":[{}]}}"#, list.join(","))
}
fn reach(c: &Scenes, s: &scene::Scene) -> String {
    reached(c.reach(s), c.far(s))
}
/// Hasta dónde le llega el ratón a la página.
pub fn reached(r: Reach, far: bool) -> String {
    let name = r.name();
    format!(r#"{{"kind":"interactivo","hasta":"{name}","lejos":{far}}}"#)
}
/// Todas las opciones de una escena, con lo elegido por la persona.
pub fn options(c: &Scenes, s: &scene::Scene) -> Vec<String> {
    let list = s.options.iter();
    let mut out: Vec<_> = list.map(|o| option(&o.id, &c.value(&s.id, o))).collect();
    out.push(if s.id == VIDEO { tape(c) } else { reach(c, s) });
    out
}
/// La portada como dato local, para que la página no necesite ningún archivo.
fn picture(pixels: &[u8]) -> Option<String> {
    let side = ((pixels.len() / 4) as f64).sqrt() as u32;
    let mut rgb = Vec::with_capacity(pixels.len() / 4 * 3);
    for p in pixels.as_chunks::<4>().0 {
        rgb.extend([p[2], p[1], p[0]])
    }
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, side, side);
    e.set_color(png::ColorType::Rgb);
    e.write_header().ok()?.write_image_data(&rgb).ok()?;
    Some(format!("data:image/png;base64,{}", base64(&out)))
}
fn base64(data: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for part in data.chunks(3) {
        let n = part
            .iter()
            .chain(&[0, 0])
            .take(3)
            .fold(0u32, |n, b| n << 8 | u32::from(*b));
        for i in 0..4 {
            let at = (n >> (18 - 6 * i)) as usize & 63;
            out.push(if i <= part.len() {
                LETTERS[at] as char
            } else {
                '='
            })
        }
    }
    out
}
/// Escrita en el nombre del proceso para la página de diagnóstico y el panel.
pub fn describe(u: &Use) -> String {
    say!(
        "CPU {:.1} % · GPU {:.0} % · {} MB",
        "CPU {:.1}% · GPU {:.0}% · {} MB",
        u.cpu,
        u.gpu,
        u.memory >> 20
    )
    .replace('.', ",")
}
/// Una hora siguiente razonable para agregar un momento del día.
pub fn next_hour(times: &[crate::library::Moment]) -> String {
    ["07:00", "13:00", "19:00", "23:00"]
        .into_iter()
        .find(|t| !times.iter().any(|m| m.at == *t))
        .map_or_else(|| ambient::clock(ambient::now()), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(l: i32, t: i32, r: i32, b: i32) -> RECT {
        RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        }
    }
    #[test]
    fn covered_area() {
        let area = [0, 0, 1920, 1080];
        assert_eq!(cover(area, &[]), 0.);
        assert!(cover(area, &[at(0, 28, 1920, 1080)]) > 0.95);
        // Dos mitades tapan todo; superpuestas no se cuentan dos veces.
        assert_eq!(
            cover(area, &[at(0, 0, 960, 1080), at(960, 0, 1920, 1080)]),
            1.
        );
        assert_eq!(
            cover(area, &[at(0, 0, 960, 1080), at(0, 0, 960, 1080)]),
            0.5
        );
        assert_eq!(cover([-1920, 0, 1920, 1080], &[at(0, 0, 1920, 1080)]), 0.);
    }
    #[test]
    fn when_it_rests() {
        let mut j = Judge::default();
        let t = Instant::now();
        let after = |s| t + Duration::from_secs(s);
        let free = Situation {
            covered: vec![false, true],
            ..Default::default()
        };
        let open = |p: &[bool], slow| Want::Open {
            paused: p.into(),
            slow,
        };
        assert_eq!(j.decide(&free, "pause", t), open(&[false, true], false));
        // Todo tapado: primero se detiene, al minuto se cierra y al verse vuelve.
        let hidden = Situation {
            covered: vec![true, true],
            ..Default::default()
        };
        assert_eq!(
            j.decide(&hidden, "pause", after(1)),
            open(&[true, true], false)
        );
        assert_eq!(
            j.decide(&hidden, "pause", after(60)),
            open(&[true, true], false)
        );
        assert!(matches!(
            j.decide(&hidden, "pause", after(62)),
            Want::Closed(_)
        ));
        assert_eq!(
            j.decide(&free, "pause", after(63)),
            open(&[false, true], false)
        );
        // Destaparse un momento vuelve a empezar la cuenta.
        assert_eq!(
            j.decide(&hidden, "pause", after(64)),
            open(&[true, true], false)
        );
        assert_eq!(
            j.decide(&hidden, "pause", after(120)),
            open(&[true, true], false)
        );
        for s in [
            Situation {
                full: true,
                ..free.clone()
            },
            Situation {
                saver: true,
                ..free.clone()
            },
            Situation {
                remote: true,
                ..free.clone()
            },
        ] {
            assert!(matches!(j.decide(&s, "run", after(130)), Want::Closed(_)));
            assert_eq!(
                j.decide(&free, "run", after(131)),
                open(&[false, true], false)
            );
        }
        let unplugged = Situation {
            battery: true,
            ..free
        };
        assert_eq!(
            j.decide(&unplugged, "run", after(140)),
            open(&[false, true], false)
        );
        assert_eq!(
            j.decide(&unplugged, "slow", after(140)),
            open(&[false, true], true)
        );
        assert_eq!(
            j.decide(&unplugged, "pause", after(141)),
            open(&[true, true], false)
        );
        assert!(matches!(
            j.decide(&unplugged, "pause", after(210)),
            Want::Closed(_)
        ));
    }
    #[test]
    fn factory_scenes_are_valid() {
        let dir = std::env::temp_dir().join(format!("veil-fabrica-{}", std::process::id()));
        unpack(&dir);
        for (id, files) in FACTORY {
            let s = scene::Scene::read(&dir.join(id)).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(s.id, *id);
            // Pasan por el mismo control que las de un tercero.
            let gone = |old: &Path| std::fs::remove_dir_all(old).is_ok();
            scene::import(&dir.join(id), &dir, &[], gone).unwrap_or_else(|e| panic!("{id}: {e}"));
            let page = std::str::from_utf8(files[1].1).unwrap();
            for word in ["http://", "https://", "innerHTML = m.", "src=\"//"] {
                let clean = page.replace("http://www.w3.org/2000/svg", "");
                assert!(!clean.contains(word), "{id}: {word}");
            }
            // El video no usa su página: lo muestra `veil-scene` sin navegador.
            let still = ["reloj", VIDEO].contains(id) || page.contains("veil.quieto");
            assert!(still, "{id}");
        }
        let c = Scenes::default();
        let rain = scene::Scene::read(&dir.join("lluvia")).unwrap();
        assert_eq!(c.value("lluvia", &rain.options[1]).as_float(), Some(55.));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn what_the_player_tells() {
        let mark = Mark::default();
        let say = |text: &str| told(text, Some(&mark));
        let clip =
            say(r#"{"kind":"video","archivo":"C:\\v\\a.mp4","puesto":2,"de":5,"segundos":9}"#);
        let Some(Event::Clip(clip)) = clip else {
            panic!("{clip:?}")
        };
        assert_eq!(
            (clip.file.as_str(), clip.place, clip.of),
            (r"C:\v\a.mp4", 2, 5)
        );
        // Por dónde va se anota sin molestar a nadie.
        assert!(say(r#"{"kind":"avance","archivo":"C:\\v\\a.mp4","segundo":3.25}"#).is_none());
        assert_eq!(*mark.lock().unwrap(), Some((r"C:\v\a.mp4".into(), 3.25)));
        let skip = say(r#"{"kind":"salto","archivo":"C:\\v\\b.mkv","por":"codec"}"#);
        assert_eq!(
            skip,
            Some(Event::Skip(r"C:\v\b.mkv".into(), "codec".into()))
        );
        for odd in ["{", "{}", "[1]", r#"{"kind":7}"#, r#"{"kind":"otra"}"#] {
            assert!(say(odd).is_none(), "{odd}");
        }
        let codes = ["falta", "permiso", "codec", "mudo", "roto"];
        let all: std::collections::HashSet<_> = codes.map(reason).into();
        assert_eq!(all.len(), codes.len());
    }
    #[test]
    fn how_far_the_mouse_gets() {
        let sheet = |id: &str, grants: &str| {
            let text = format!("format = 1\nid = \"{id}\"\nname = \"x\"\npermissions = [{grants}]");
            scene::Scene::parse(&text).unwrap()
        };
        let (own, mute) = (sheet("ojo", "\"mouse\""), sheet("foto", ""));
        let (rain, clock) = (sheet("lluvia", "\"mouse\""), sheet("reloj", "\"theme\""));
        let all = |c: &Scenes| [&own, &mute, &rain, &clock].map(|s| c.reach(s));
        use Reach::*;
        let mut c = Scenes::default();
        assert_eq!(all(&c), [Mouse, Still, Mouse, Still]);
        // Con el interruptor viejo encendido, las que piden el ratón reciben también los clics. Las de
        // VEIL siguen igual.
        c.interactive.insert(EVERY.into(), Clicks);
        assert_eq!(all(&c), [Clicks, Still, Mouse, Still]);
        c.set_reach(&own, Mouse);
        assert_eq!(c.reach(&own), Mouse);
        c.set_reach(&own, Clicks);
        assert!(!c.interactive.contains_key("ojo"));
        // La persona decide aunque la ficha no lo pida, y una de VEIL no recibe lo que no usa.
        c.set_reach(&mute, Clicks);
        c.set_reach(&rain, Clicks);
        c.set_reach(&clock, Mouse);
        assert_eq!(all(&c), [Clicks, Clicks, Mouse, Still]);
        c.set_reach(&rain, Still);
        assert_eq!(c.reach(&rain), Still);
        c.flip_far("ojo");
        c.flip_far("lluvia");
        assert!(c.valid() && c.far(&own) && !c.far(&rain));
        assert_eq!(
            options(&c, &own).last().unwrap(),
            r#"{"kind":"interactivo","hasta":"clicks","lejos":true}"#
        );
        for id in ["ojo", "foto", "lluvia", "reloj"] {
            c.forget(id)
        }
        assert!(c.beyond.is_empty() && c.interactive.len() == 1);
        c.beyond.push("../ojo".into());
        assert!(!c.valid());
    }
    #[test]
    fn what_a_page_lacks() {
        let line = r#"{"kind":"faltan","lista":[["ejemplo.com","a.js"],["","img/b.png"]]}"#;
        let list = missing(line).unwrap();
        assert_eq!(
            (list[0].site.as_str(), list[1].file.as_str()),
            ("ejemplo.com", "img/b.png")
        );
        for odd in [
            "{",
            r#"{"kind":"lista"}"#,
            r#"{"kind":"faltan","lista":[7]}"#,
        ] {
            assert!(missing(odd).is_none(), "{odd}");
        }
        let spec = Spec {
            id: "ojo".into(),
            name: "Ojo".into(),
            dir: PathBuf::new(),
            place: "over",
            under: 0,
            folder: String::new(),
            zones: vec![],
            rhythm: false,
            quiet: false,
            english: false,
            develop: false,
            keys: false,
        };
        let mut all = BTreeMap::new();
        let text = lacks(&mut all, &spec, list.clone()).unwrap();
        assert!(text.contains("a.js") && text.contains("ejemplo.com") && text.contains('1'));
        // Al volver a abrirla no se repite, y cuando ya está todo se olvida.
        assert!(lacks(&mut all, &spec, list).is_none() && all.len() == 1);
        assert!(lacks(&mut all, &spec, vec![]).is_none() && all.is_empty());
    }
    #[test]
    fn new_scenes_from_the_template() {
        let dir = std::env::temp_dir().join(format!("veil-nueva-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let ids = [0; 2].map(|_| create(&dir).unwrap().scene.id);
        assert_eq!(ids, ["mi-escena", "mi-escena-2"]);
        assert_eq!(scene::list(&dir).len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn small_parts() {
        for (data, text) in [
            (&b""[..], ""),
            (b"V", "Vg=="),
            (b"VE", "VkU="),
            (b"VEIL", "VkVJTA=="),
        ] {
            assert_eq!(base64(data), text);
        }
        assert_eq!(
            engine("pid_812_luid_0x0_phys_0_eng_0_engtype_3D")
                .unwrap()
                .0,
            812
        );
        assert!(engine("_Total").is_none());
        let art = picture(&[10, 20, 30, 255].repeat(16)).unwrap();
        assert!(art.starts_with("data:image/png;base64,iVBOR"));
        let mut talk = Talk::default();
        assert!(talk.put("tema", "a".into()).is_some());
        assert!(talk.put("tema", "a".into()).is_none());
    }
}
