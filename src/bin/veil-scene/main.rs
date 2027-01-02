//! Muestra una escena HTML encerrada: sin red, sin ventanas, sin archivos ajenos y sin teclado. Solo la
//! página que la persona abre en su propia ventana recibe el teclado.
//! Lo abre `veil.exe`, que le habla por la entrada con un mensaje JSON por línea.
//! Al cortarse la entrada, termina.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// La importación y las listas las usa solo veil.exe.
#[macro_use]
#[allow(dead_code)]
#[path = "../../lang.rs"]
mod lang;
mod blur;
mod desk;
mod ears;
#[path = "../../films.rs"]
mod films;
#[allow(dead_code)]
#[path = "../../job.rs"]
mod job;
mod lost;
mod mouse;
mod playlist;
#[allow(dead_code)]
#[path = "../../scene.rs"]
mod scene;
mod serve;
mod still;
mod video;

use desk::Place;
use lost::Lost;
use mouse::{Act, Button, Rules};
use scene::{Grant, Reach, Scene};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    io::{BufRead, Write},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::AtomicBool,
        mpsc::{channel, Receiver},
        Arc,
    },
    time::{Duration, Instant},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        System::{
            Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, STGM_CREATE, STGM_WRITE},
            WinRT::{Composition::ICompositorDesktopInterop, *},
        },
        UI::{HiDpi::*, Input::*, Shell::*, WindowsAndMessaging::*},
    },
    UI::Composition::{Compositor, ContainerVisual, Desktop::DesktopWindowTarget},
};
use windows_numerics::Vector2;

const LINE: u32 = WM_APP + 1;
const END: u32 = WM_APP + 2;
const SOUND: u32 = WM_APP + 3;
const FRONT: u32 = WM_APP + 4;
/// Temporizadores de la despedida y del último movimiento del puntero.
const FAREWELL: usize = 2;
const LATE: usize = 4;
/// Cada cuánto se comprueba que la página responde y cuánto se le tolera.
const PULSE: Duration = Duration::from_secs(4);
const HUNG: Duration = Duration::from_secs(8);
/// Códigos de salida que entiende veil.exe.
pub mod exit {
    pub const HUNG: i32 = 3;
    pub const CRASHED: i32 = 4;
    pub const NO_BROWSER: i32 = 5;
    pub const NO_DESK: i32 = 6;
    pub const MEMORY: i32 = 7;
    /// Ningún video de la tanda se puede ver.
    pub const NOTHING: i32 = 8;
    /// Windows está sin componentes multimedia.
    pub const NO_PLAYER: i32 = 9;
}
/// La escena de fábrica que no es una página.
const VIDEO: &str = "video";
type Answer<T> = std::result::Result<T, webview2_com::Error>;

struct Args {
    data: PathBuf,
    scene: PathBuf,
    place: Place,
    zones: Vec<([i32; 4], f64)>,
    rhythm: bool,
    quiet: bool,
    english: bool,
    develop: bool,
    /// Una página que la persona abrió en su propia ventana: se le puede escribir.
    keys: bool,
    fps: Option<u32>,
    picture: Option<PathBuf>,
    wait: u64,
}
impl Args {
    fn read() -> Option<Self> {
        let mut out = Self {
            data: PathBuf::new(),
            scene: PathBuf::new(),
            place: Place::Window,
            zones: vec![],
            rhythm: false,
            quiet: false,
            english: false,
            develop: false,
            keys: false,
            fps: None,
            picture: None,
            wait: 2500,
        };
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--ritmo" => out.rhythm = true,
                "--quieta" => out.quiet = true,
                "--ingles" => out.english = true,
                "--desarrollo" => out.develop = true,
                "--teclado" => out.keys = true,
                "--datos" => out.data = args.next()?.into(),
                "--escena" => out.scene = args.next()?.into(),
                "--lugar" => out.place = Place::parse(&args.next()?)?,
                "--vista" => out.picture = Some(args.next()?.into()),
                "--espera" => out.wait = args.next()?.parse().ok()?,
                "--fps" => out.fps = args.next()?.parse().ok().filter(|n| (1..=60).contains(n)),
                "--zona" => {
                    let text = args.next()?;
                    let v: Vec<f64> = text.split(',').filter_map(|v| v.parse().ok()).collect();
                    let [x, y, w, h, scale] = v[..] else {
                        return None;
                    };
                    let area = [x, y, w, h].map(|v| v as i32);
                    if area[2] < 1 || area[3] < 1 || !(0.5..=5.).contains(&scale) {
                        return None;
                    }
                    out.zones.push((area, scale))
                }
                _ => return None,
            }
        }
        let ready = out.scene.is_dir() && !out.zones.is_empty() && !out.data.as_os_str().is_empty();
        ready.then_some(out)
    }
}
fn say(v: Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}
fn leave(code: i32) -> ! {
    STAGE.with_borrow_mut(|s| {
        for z in s.iter().flat_map(|s| &s.zones) {
            unsafe {
                let _ = z.controller.Close();
            }
        }
    });
    std::process::exit(code)
}
struct Zone {
    hwnd: HWND,
    area: [i32; 4],
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    input: ICoreWebView2CompositionController,
    controller: ICoreWebView2Controller,
    page: ICoreWebView2,
    paused: bool,
    /// Pregunta sin contestar, desde cuándo.
    asked: Option<Instant>,
    /// El puntero está en la página, y qué botones se apretaron en ella.
    inside: bool,
    held: i32,
    at: (i32, i32),
}
struct Stage {
    args: Args,
    scene: Scene,
    zones: Vec<Zone>,
    /// Último mensaje de cada clase, para una página que recién carga.
    last: BTreeMap<String, String>,
    /// Portada de lo que suena, como dato local.
    art: Value,
    lines: Receiver<String>,
    sound: Receiver<[f32; ears::BANDS]>,
    files: Files,
    lost: Rc<Lost>,
    /// Lo que eligió la persona para el ratón. Llega en un mensaje, también con la escena abierta.
    rules: Rules,
    /// Cuándo y dónde se contó el puntero por última vez.
    moved: Instant,
    spot: POINT,
    /// Queda por contar dónde se detuvo.
    late: bool,
    /// Windows avisa de cada movimiento.
    listening: bool,
    /// Marca de los archivos de la escena, mientras se la escribe.
    stamp: u128,
}
type Files = Rc<RefCell<HashMap<String, (PathBuf, u32)>>>;
thread_local! {static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };}

impl Zone {
    fn send(&self, text: &str) {
        unsafe {
            let _ = self.page.PostWebMessageAsJson(&HSTRING::from(text));
        }
    }
    fn pause(&mut self, on: bool) {
        if self.paused == on {
            return;
        }
        if on {
            self.release()
        }
        self.paused = on;
        self.asked = None;
        if on {
            self.send(r#"{"kind":"pausa","si":true}"#)
        }
        unsafe {
            let _ = self.controller.SetIsVisible(!on);
            if let Ok(page) = self.page.cast::<ICoreWebView2_3>() {
                if on {
                    let _ = page
                        .TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
                } else {
                    let _ = page.Resume();
                }
            }
        }
        if !on {
            self.send(r#"{"kind":"pausa","si":false}"#)
        }
    }
    fn mouse(&mut self, act: Act, x: i32, y: i32) {
        match act {
            Act::Down(b) => self.held |= b.key(),
            Act::Up(b) => self.held &= !b.key(),
            _ => {}
        }
        (self.inside, self.at) = (true, (x, y));
        let (kind, data) = act.event();
        let keys = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(self.held);
        unsafe {
            let _ = self.input.SendMouseInput(kind, keys, data, POINT { x, y });
        }
    }
    fn leave(&mut self) {
        if std::mem::take(&mut self.inside) {
            let (kind, none) = (COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE, Default::default());
            unsafe {
                let _ = self.input.SendMouseInput(kind, none, 0, POINT::default());
            }
        }
    }
    /// Suelta lo que haya quedado apretado y saca el puntero.
    fn release(&mut self) {
        let (x, y) = self.at;
        for b in [Button::Left, Button::Right] {
            if self.held & b.key() != 0 {
                self.mouse(Act::Up(b), x, y)
            }
        }
        self.leave()
    }
    fn resize(&mut self, w: i32, h: i32) {
        unsafe {
            let size = Vector2 {
                X: w as f32,
                Y: h as f32,
            };
            let _ = self.root.SetSize(size);
            let _ = self.controller.SetBounds(RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            });
        }
    }
}
impl Stage {
    fn fps(&self) -> u32 {
        self.args.fps.unwrap_or(self.scene.fps).min(self.scene.fps)
    }
    /// Un mensaje de veil.exe. Solo pasa a la página lo que su ficha permite.
    fn line(&mut self, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let kind = v["kind"].as_str().unwrap_or("");
        let known = |id: &str| self.scene.options.iter().find(|o| o.id == id);
        match kind {
            // Cerrar usa la escena, y acá está ocupada: va por el mismo camino que una despedida.
            "cerrar" => unsafe {
                let _ = PostMessageW(Some(self.zones[0].hwnd), END, WPARAM(0), LPARAM(0));
            },
            "pausa" => {
                let on = v["si"].as_bool().unwrap_or(false);
                let n = v["zona"].as_u64().map(|n| n as usize);
                for (i, z) in self.zones.iter_mut().enumerate() {
                    if n.is_none_or(|n| n == i) {
                        z.pause(on)
                    }
                }
                self.attend()
            }
            "interactivo" => {
                self.rules = Rules {
                    reach: v["hasta"]
                        .as_str()
                        .and_then(Reach::parse)
                        .unwrap_or_default(),
                    beyond: v["lejos"].as_bool().unwrap_or(false),
                };
                for z in &mut self.zones {
                    z.release();
                    if !self.args.keys {
                        desk::mute(z.hwnd)
                    }
                }
                self.attend()
            }
            "cuadros" => {
                let n = v["n"].as_u64().unwrap_or(30).clamp(1, 60) as u32;
                self.args.fps = Some(n);
                self.share("cuadros", &json!({"kind": "cuadros", "n": self.fps()}))
            }
            "opcion" => {
                let id = v["id"].as_str().unwrap_or("");
                let Some(o) = known(id) else { return };
                let mut value = v["value"].clone();
                if o.file() {
                    let path = PathBuf::from(value.as_str().unwrap_or(""));
                    let mut files = self.files.borrow_mut();
                    let turn = files.get(id).map_or(0, |f| f.1) + 1;
                    value = if path.is_absolute() && path.is_file() {
                        json!(format!("/{}{id}?{turn}", serve::CHOSEN))
                    } else {
                        json!("")
                    };
                    files.insert(id.into(), (path, turn));
                }
                let text = json!({"kind": "opcion", "id": id, "value": value});
                self.share(&format!("opcion {id}"), &text)
            }
            // Puntero y ritmo de ejemplo, solo para sacar la vista.
            "raton" if self.args.picture.is_some() => {
                let at = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
                self.zones[0].mouse(Act::Move, at("x"), at("y"))
            }
            // Y uno inventado para las pruebas: pasa por lo mismo que el de verdad.
            "raton" if self.args.develop => {
                let at = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
                let [x, y, ..] = self.zones[0].area;
                let p = POINT {
                    x: x + at("x"),
                    y: y + at("y"),
                };
                match Act::parse(v["gesto"].as_str().unwrap_or("mueve"), at("n") as i16) {
                    Some(Act::Move) => self.hover(p),
                    Some(act) => self.act(p, act),
                    None => {}
                }
            }
            "ritmo" if self.args.picture.is_some() => self.share(kind, &v),
            _ if self.scene.permissions.iter().any(|g| g.covers(kind)) => {
                self.share(kind, &v);
                // Quien vuelva de una pausa necesita la portada, que solo viaja cuando cambia.
                if kind == "musica" {
                    if let Some(art) = v.get("portada") {
                        self.art = art.clone()
                    }
                    let mut whole = v.clone();
                    whole["portada"] = self.art.clone();
                    self.last.insert(kind.into(), whole.to_string());
                }
            }
            _ => {}
        }
    }
    fn share(&mut self, key: &str, v: &Value) {
        let text = v.to_string();
        for z in self.zones.iter().filter(|z| !z.paused) {
            z.send(&text)
        }
        self.last.insert(key.into(), text);
    }
    /// Lo que se perdió mientras cargaba o estaba detenida.
    fn catch_up(&self, i: usize) {
        for text in self.last.values() {
            self.zones[i].send(text)
        }
    }
    fn beat(&mut self) -> Option<i32> {
        for z in self.zones.iter_mut().filter(|z| !z.paused) {
            match z.asked {
                Some(t) if t.elapsed() > HUNG => return Some(exit::HUNG),
                Some(_) => {}
                None => {
                    z.asked = Some(Instant::now());
                    z.send(r#"{"kind":"pulso"}"#)
                }
            }
        }
        // Contra el tope las reservas fallan y la página puede quedar a medias para siempre.
        let (job, limit) = (job::Job::own(), job::Job::own().limit());
        if limit > 0 && job.spent().memory > limit / 100 * 88 {
            return Some(exit::MEMORY);
        }
        if self.args.develop {
            let now = stamp(&self.args.scene);
            if self.stamp != now {
                self.stamp = now;
                self.lost.clear();
                for z in &self.zones {
                    unsafe {
                        let _ = z.page.Reload();
                    }
                }
            }
        }
        None
    }
    /// Pide los avisos del ratón de todo el sistema, o deja de recibirlos: tapada o quieta, no cuestan.
    fn attend(&mut self) {
        let loose = matches!(self.args.place, Place::Icons | Place::Bottom);
        let seen = self.zones.iter().any(|z| !z.paused);
        let want = loose && seen && self.rules.reach > Reach::Still;
        if want == self.listening {
            return;
        }
        let mouse = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: if want { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
            hwndTarget: if want {
                self.zones[0].hwnd
            } else {
                HWND::default()
            },
        };
        let size = size_of::<RAWINPUTDEVICE>() as u32;
        let done = unsafe { RegisterRawInputDevices(&[mouse], size) };
        self.listening = want && done.is_ok()
    }
    fn raw(&mut self, l: LPARAM) {
        let (mut data, mut size) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
        let header = size_of::<RAWINPUTHEADER>() as u32;
        let button = unsafe {
            let read = GetRawInputData(
                HRAWINPUT(l.0 as *mut _),
                RID_INPUT,
                Some((&mut data as *mut RAWINPUT).cast()),
                &mut size,
                header,
            );
            if read == u32::MAX {
                return;
            }
            data.data.mouse.Anonymous.Anonymous
        };
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        let acts = Act::raw(button.usButtonFlags, button.usButtonData, swapped);
        if acts.is_empty() {
            self.hover(pointer())
        }
        for act in acts {
            self.act(pointer(), act)
        }
    }
    fn bare(&self, p: POINT) -> bool {
        desk::bare(p, |h| self.zones.iter().any(|z| z.hwnd == h))
    }
    /// El puntero se movió. Se cuenta hasta 60 veces por segundo sobre el escritorio y 30 sobre una
    /// ventana, y siempre dónde se detuvo.
    fn hover(&mut self, p: POINT) {
        let since = self.moved.elapsed();
        if since < mouse::NEAR {
            return self.later(mouse::NEAR - since);
        }
        if p == self.spot {
            return;
        }
        let bare = self.bare(p);
        if !bare && since < mouse::AWAY {
            return self.later(mouse::AWAY - since);
        }
        (self.moved, self.spot) = (Instant::now(), p);
        self.pass(p, Act::Move, bare)
    }
    fn later(&mut self, wait: Duration) {
        if !std::mem::replace(&mut self.late, true) {
            let ms = wait.as_millis() as u32 + 1;
            unsafe {
                SetTimer(Some(self.zones[0].hwnd), LATE, ms, None);
            }
        }
    }
    /// Un botón o la rueda: no esperan. Un clic en un icono es del icono.
    fn act(&mut self, p: POINT, act: Act) {
        let mut bare = self.bare(p);
        if self.rules.reach == Reach::Clicks {
            match act {
                Act::Down(_) => bare = bare && !desk::icon(p),
                // Con Ctrl, la rueda cambia el tamaño de los iconos.
                Act::Wheel(_) | Act::Tilt(_) => bare = bare && !desk::control(),
                _ => {}
            }
        }
        // La página tiene que saber dónde está el puntero antes que lo que hizo.
        if p != self.spot {
            (self.moved, self.spot) = (Instant::now(), p);
            self.pass(p, Act::Move, bare)
        }
        self.pass(p, act, bare);
        // Un arrastre que terminó sobre otra cosa deja la página.
        if matches!(act, Act::Up(_)) {
            self.pass(p, Act::Move, bare)
        }
    }
    fn pass(&mut self, p: POINT, act: Act, bare: bool) {
        for z in self.zones.iter_mut().filter(|z| !z.paused) {
            let [x, y, w, h] = z.area;
            let on = (x..x + w).contains(&p.x) && (y..y + h).contains(&p.y);
            let held = match act {
                Act::Up(b) => z.held & b.key() != 0,
                _ => z.held != 0,
            };
            if (on || held) && self.rules.lets(act, bare, held) {
                z.mouse(act, p.x - x, p.y - y)
            } else if act == Act::Move {
                z.leave()
            }
        }
    }
    /// En una ventana común el ratón llega como a cualquiera.
    fn own_mouse(&mut self, h: HWND, m: u32, wp: WPARAM, l: LPARAM) {
        if self.args.place != Place::Window {
            return;
        }
        let Some(z) = self.zones.iter_mut().find(|z| z.hwnd == h) else {
            return;
        };
        let turn = (wp.0 >> 16) as i16;
        let act = match m {
            WM_MOUSEMOVE => Act::Move,
            WM_LBUTTONDOWN => Act::Down(Button::Left),
            WM_LBUTTONUP => Act::Up(Button::Left),
            WM_RBUTTONDOWN => Act::Down(Button::Right),
            WM_RBUTTONUP => Act::Up(Button::Right),
            WM_MOUSEWHEEL => Act::Wheel(turn),
            WM_MOUSEHWHEEL => Act::Tilt(turn),
            _ => return z.leave(),
        };
        let mut p = POINT {
            x: l.0 as i16 as i32,
            y: (l.0 >> 16) as i16 as i32,
        };
        // La rueda viene en coordenadas de la pantalla.
        if matches!(act, Act::Wheel(_) | Act::Tilt(_)) {
            p = desk::within(h, p)
        }
        let held = match act {
            Act::Up(b) => z.held & b.key() != 0,
            _ => z.held != 0,
        };
        if self.rules.lets(act, true, held) {
            z.mouse(act, p.x, p.y);
            desk::follow(h, z.held != 0)
        }
    }
}
fn pointer() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}
/// Suma de fechas de los archivos de la escena: cambia al guardar cualquiera.
fn stamp(dir: &Path) -> u128 {
    fn add(dir: &Path, depth: u8, sum: &mut u128) {
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(m) = f.metadata() else { continue };
            if m.is_dir() && depth > 0 {
                add(&f.path(), depth - 1, sum)
            } else if let Some(t) = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            {
                *sum = sum.wrapping_add(t.as_nanos())
            }
        }
    }
    let mut sum = 0;
    add(dir, 4, &mut sum);
    sum
}
unsafe extern "system" fn window(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    // Con la escena ocupada en otra cosa el mensaje se deja pasar: nada acá puede esperar.
    let stage = |f: &mut dyn FnMut(&mut Stage)| {
        STAGE.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut() {
                if let Some(s) = s.as_mut() {
                    f(s)
                }
            }
        })
    };
    match m {
        LINE => {
            stage(&mut |s| {
                while let Ok(text) = s.lines.try_recv() {
                    s.line(&text)
                }
            });
            return LRESULT(0);
        }
        SOUND => {
            stage(&mut |s| {
                if let Some(b) = s.sound.try_iter().last() {
                    let list: Vec<_> = b.iter().map(|v| (v * 1000.).round() / 1000.).collect();
                    let text = json!({"kind": "ritmo", "bandas": list}).to_string();
                    for z in s.zones.iter().filter(|z| !z.paused) {
                        z.send(&text)
                    }
                }
            });
            return LRESULT(0);
        }
        // Le da a la página un instante para guardar lo suyo.
        END => {
            stage(&mut |s| {
                for z in s.zones.iter().filter(|z| !z.paused) {
                    z.send(r#"{"kind":"pausa","si":true}"#)
                }
            });
            SetTimer(Some(h), FAREWELL, 150, None);
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == FAREWELL => leave(0),
        WM_TIMER if wp.0 == lost::TELL => {
            let _ = KillTimer(Some(h), wp.0);
            stage(&mut |s| s.lost.tell());
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == LATE => {
            let _ = KillTimer(Some(h), wp.0);
            stage(&mut |s| {
                s.late = false;
                // El puntero de una prueba no es el de la pantalla.
                if s.listening {
                    s.hover(pointer())
                }
            });
            return LRESULT(0);
        }
        WM_TIMER => {
            let mut code = None;
            stage(&mut |s| code = s.beat());
            if let Some(code) = code {
                say(json!({"kind": if code == exit::HUNG { "colgada" } else { "memoria" }}));
                std::process::exit(code)
            }
            return LRESULT(0);
        }
        WM_INPUT => stage(&mut |s| s.raw(l)),
        WM_MOUSEMOVE
        | WM_LBUTTONDOWN
        | WM_LBUTTONUP
        | WM_RBUTTONDOWN
        | WM_RBUTTONUP
        | WM_MOUSEWHEEL
        | WM_MOUSEHWHEEL
        | desk::WM_MOUSELEAVE => stage(&mut |s| s.own_mouse(h, m, wp, l)),
        WM_KEYDOWN if wp.0 == 27 => leave(0),
        // F12: la página nunca tiene el teclado, así que las herramientas se abren desde acá.
        WM_KEYDOWN if wp.0 == 123 => stage(&mut |s| {
            if s.args.develop {
                let _ = s.zones[0].page.OpenDevToolsWindow();
            }
        }),
        FRONT => {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
            let _ = SetForegroundWindow(h);
            if GetFocus() == h.0.cast() {
                // Ya lo tenía desde antes de que hubiera página.
                SendMessageW(h, WM_SETFOCUS, None, None);
            } else {
                SetFocus(h.0.cast());
            }
            return LRESULT(0);
        }
        WM_SETFOCUS => stage(&mut |s| {
            if s.args.keys {
                let all = COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;
                let _ = s.zones[0].controller.MoveFocus(all);
            }
        }),
        WM_MOUSEACTIVATE => {
            let mut keep = false;
            stage(&mut |s| keep = s.args.place != Place::Window);
            if keep {
                return LRESULT(MA_NOACTIVATE as isize);
            }
        }
        WM_SIZE => stage(&mut |s| {
            let (w, height) = (l.0 as u16 as i32, (l.0 >> 16) as u16 as i32);
            if let Some(z) = s.zones.iter_mut().find(|z| z.hwnd == h) {
                z.resize(w.max(1), height.max(1))
            }
        }),
        // Ninguna ventana la levanta: vive al fondo.
        WM_WINDOWPOSCHANGING => stage(&mut |s| desk::pin(s.args.place, l)),
        WM_CLOSE => {
            say(json!({"kind": "cerrada"}));
            leave(0)
        }
        // Al cerrarse el escritorio se lleva la ventana: veil.exe la abre de nuevo.
        WM_NCDESTROY => {
            let mut own = false;
            stage(&mut |s| own = s.zones.iter().any(|z| z.hwnd == h));
            if own {
                std::process::exit(exit::NO_DESK)
            }
        }
        _ => {}
    }
    DefWindowProcW(h, m, wp, l)
}
/// Crea la ventana de una zona, invisible hasta que se la coloca.
unsafe fn create(
    answers: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    place: Place,
    area: [i32; 4],
    glassy: bool,
    title: &str,
) -> Option<HWND> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let own = HINSTANCE(GetModuleHandleW(std::ptr::null()));
    let class = WNDCLASSW {
        lpfnWndProc: Some(answers),
        hInstance: own,
        hCursor: LoadCursorW(None, IDC_ARROW).ok()?,
        lpszClassName: w!("VeilScene"),
        ..Default::default()
    };
    RegisterClassW(&class);
    let mut extended = if place == Place::Window {
        WINDOW_EX_STYLE(0)
    } else {
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
    };
    if glassy {
        extended |= WS_EX_NOREDIRECTIONBITMAP
    }
    if place == Place::Icons {
        extended |= WS_EX_LAYERED
    }
    if let Place::Under(above) = place {
        // Con su dueña siempre encima, ella también: si no, cualquier ventana se mete en el medio.
        let own = GetWindowLongPtrW(HWND(above as *mut _), GWL_EXSTYLE) as u32;
        extended |= WINDOW_EX_STYLE(own) & WS_EX_TOPMOST
    }
    let style = if place == Place::Window {
        WS_OVERLAPPEDWINDOW
    } else {
        WS_POPUP
    };
    let [x, y, w, h] = area;
    CreateWindowExW(
        extended,
        w!("VeilScene"),
        &HSTRING::from(title),
        style | WS_CLIPCHILDREN,
        x,
        y,
        w,
        h,
        None,
        None,
        Some(own),
        None,
    )
    .ok()
}
/// Sin red ni intermediarios: el único servidor es este proceso.
const BROWSER: &str = "--proxy-server=127.0.0.1:1 --proxy-bypass-list=<-loopback> \
    --host-resolver-rules=\"MAP * ~NOTFOUND\" --dns-prefetch-disable \
    --force-webrtc-ip-handling-policy=disable_non_proxied_udp --disable-background-networking \
    --disable-component-update --disable-sync --no-pings --disable-domain-reliability";

fn environment(data: &Path) -> Answer<ICoreWebView2Environment> {
    let (tx, rx) = channel();
    let data = HSTRING::from(data.as_os_str());
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(BROWSER.into());
        // Los informes de fallos quedan en el equipo.
        options.set_is_custom_crash_reporting_enabled(true);
        options.set_enable_tracking_prevention(false);
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |k| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &data, &options, &k)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |e, env| {
            e?;
            if let Some(env) = env {
                let _ = tx.send(env);
            }
            Ok(())
        }),
    )?;
    rx.recv().map_err(|_| webview2_com::Error::SendError)
}
fn controller(
    env: &ICoreWebView2Environment,
    hwnd: HWND,
) -> Answer<ICoreWebView2CompositionController> {
    let env: ICoreWebView2Environment3 = env.cast()?;
    let (tx, rx) = channel();
    CreateCoreWebView2CompositionControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |k| unsafe {
            env.CreateCoreWebView2CompositionController(hwnd, &k)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |e, v| {
            e?;
            if let Some(v) = v {
                let _ = tx.send(v);
            }
            Ok(())
        }),
    )?;
    rx.recv().map_err(|_| webview2_com::Error::SendError)
}
/// Apaga lo que una página común puede hacer y una escena no necesita.
unsafe fn fence(
    page: &ICoreWebView2,
    home: String,
    develop: bool,
    (lost, owner): (Rc<Lost>, HWND),
) -> windows::core::Result<()> {
    let s = page.Settings()?;
    s.SetAreDevToolsEnabled(develop)?;
    // El clic derecho puede llegar a la página, pero el menú del navegador no sirve acá.
    s.SetAreDefaultContextMenusEnabled(false)?;
    s.SetAreDefaultScriptDialogsEnabled(false)?;
    s.SetIsStatusBarEnabled(false)?;
    s.SetIsZoomControlEnabled(false)?;
    s.SetIsBuiltInErrorPageEnabled(false)?;
    s.cast::<ICoreWebView2Settings3>()?
        .SetAreBrowserAcceleratorKeysEnabled(develop)?;
    let forms: ICoreWebView2Settings4 = s.cast()?;
    forms.SetIsPasswordAutosaveEnabled(false)?;
    forms.SetIsGeneralAutofillEnabled(false)?;
    s.cast::<ICoreWebView2Settings5>()?
        .SetIsPinchZoomEnabled(false)?;
    s.cast::<ICoreWebView2Settings6>()?
        .SetIsSwipeNavigationEnabled(false)?;
    if let Ok(s) = s.cast::<ICoreWebView2Settings8>() {
        s.SetIsReputationCheckingRequired(false)?
    }
    s.SetAreHostObjectsAllowed(false)?;
    page.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
    let mut token = 0;
    page.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            let mut uri = PWSTR::null();
            a.Uri(&mut uri)?;
            let uri = take_pwstr(uri);
            if !uri.starts_with(&home) {
                // Un enlace que tocó la persona no es un archivo que le falte.
                let mut asked = windows::core::BOOL::default();
                a.IsUserInitiated(&mut asked)?;
                if !asked.as_bool() {
                    lost.add(&home, &uri, owner)
                }
                a.SetCancel(true)?
            }
            Ok(())
        })),
        &mut token,
    )?;
    page.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(|_, a| {
            a.map_or(Ok(()), |a| a.SetHandled(true))
        })),
        &mut token,
    )?;
    page.add_PermissionRequested(
        &PermissionRequestedEventHandler::create(Box::new(|_, a| {
            a.map_or(Ok(()), |a| a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY))
        })),
        &mut token,
    )?;
    page.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
        &DownloadStartingEventHandler::create(Box::new(|_, a| {
            if let Some(a) = a {
                a.SetCancel(true)?;
                a.SetHandled(true)?
            }
            Ok(())
        })),
        &mut token,
    )?;
    if let Ok(page) = page.cast::<ICoreWebView2_18>() {
        page.add_LaunchingExternalUriScheme(
            &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, a| {
                a.map_or(Ok(()), |a| a.SetCancel(true))
            })),
            &mut token,
        )?
    }
    // Un clic en «elegir archivo» abriría un diálogo de Windows. Así la página recibe que no hay.
    page.CallDevToolsProtocolMethod(
        w!("Page.setInterceptFileChooserDialog"),
        w!(r#"{"enabled":true}"#),
        &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
    )?;
    page.add_ProcessFailed(
        &ProcessFailedEventHandler::create(Box::new(|_, a| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(a) = a {
                a.ProcessFailedKind(&mut kind)?
            }
            // Los procesos auxiliares se recuperan solos.
            let fatal = [
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
            ];
            if fatal.contains(&kind) {
                say(json!({"kind": "fallo", "tipo": kind.0}));
                std::process::exit(exit::CRASHED)
            }
            Ok(())
        })),
        &mut token,
    )
}
/// Todo pedido lo contesta este proceso. Lo que no es de la escena recibe 403.
unsafe fn feed(
    page: &ICoreWebView2,
    env: &ICoreWebView2Environment,
    home: String,
    dir: PathBuf,
    files: Files,
    (lost, owner): (Rc<Lost>, HWND),
) -> windows::core::Result<()> {
    if let Ok(page) = page.cast::<ICoreWebView2_22>() {
        page.AddWebResourceRequestedFilterWithRequestSourceKinds(
            w!("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
        )?
    } else {
        page.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?
    }
    let env = env.clone();
    let mut token = 0;
    page.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            let request = a.Request()?;
            let mut uri = PWSTR::null();
            request.Uri(&mut uri)?;
            let uri = take_pwstr(uri);
            let mut range = PWSTR::null();
            let range = request
                .Headers()?
                .GetHeader(w!("Range"), &mut range)
                .is_ok()
                .then(|| take_pwstr(range));
            let chosen = |id: &str| files.borrow().get(id).map(|f| f.0.clone());
            let r = serve::answer(&home, &dir, &chosen, &uri, range.as_deref());
            if matches!(r.code, 403 | 404) {
                lost.add(&home, &uri, owner)
            }
            let body = SHCreateMemStream(Some(&r.body));
            let answer = env.CreateWebResourceResponse(
                body.as_ref(),
                r.code,
                &HSTRING::from(r.reason),
                &HSTRING::from(r.headers),
            )?;
            a.SetResponse(&answer)
        })),
        &mut token,
    )
}
fn open(
    env: &ICoreWebView2Environment,
    compositor: &Compositor,
    args: &Args,
    scene: &Scene,
    files: &Files,
    lost: &Rc<Lost>,
    (area, scale): ([i32; 4], f64),
) -> Answer<Zone> {
    unsafe {
        let title = if args.keys {
            format!("{} · VEIL", scene.name)
        } else {
            format!("VEIL · Escena · {}", scene.name)
        };
        let hwnd = create(window, args.place, area, true, &title).ok_or_else(|| {
            webview2_com::Error::WindowsError(windows::core::Error::from_thread())
        })?;
        let target = compositor
            .cast::<ICompositorDesktopInterop>()?
            .CreateDesktopWindowTarget(hwnd, false)?;
        let root = compositor.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        if !desk::put(hwnd, args.place, area) {
            std::process::exit(exit::NO_DESK)
        }
        let input = controller(env, hwnd)?;
        input.SetRootVisualTarget(&root)?;
        let controller: ICoreWebView2Controller = input.cast()?;
        // Hasta el primer cuadro se ve el fondo de Windows.
        let paper = if args.keys {
            // Una página que no dice su fondo se escribió pensando en uno blanco.
            COREWEBVIEW2_COLOR {
                A: 255,
                R: 255,
                G: 255,
                B: 255,
            }
        } else {
            COREWEBVIEW2_COLOR::default()
        };
        controller
            .cast::<ICoreWebView2Controller2>()?
            .SetDefaultBackgroundColor(paper)?;
        let sizes: ICoreWebView2Controller3 = controller.cast()?;
        sizes.SetShouldDetectMonitorScaleChanges(false)?;
        sizes.SetRasterizationScale(scale)?;
        let page = controller.CoreWebView2()?;
        let home = serve::home(&scene.id);
        let miss = || (lost.clone(), hwnd);
        fence(&page, home.clone(), args.develop, miss())?;
        let dir = args.scene.clone();
        feed(&page, env, home.clone(), dir, files.clone(), miss())?;
        let script = include_str!("veil.js")
            .replace(
                "FPS",
                &args.fps.unwrap_or(scene.fps).min(scene.fps).to_string(),
            )
            .replace("QUIET", if args.quiet { "true" } else { "false" })
            .replace("LANGUAGE", if args.english { "'en'" } else { "'es'" });
        page.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from(script),
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
        )?;
        let mut token = 0;
        page.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |page, a| {
                let Some(a) = a else { return Ok(()) };
                let mut text = PWSTR::null();
                // Cualquier otra cosa que mande la página se ignora.
                if a.TryGetWebMessageAsString(&mut text).is_err() {
                    return Ok(());
                }
                let text = take_pwstr(text);
                STAGE.with(|s| {
                    let Ok(mut s) = s.try_borrow_mut() else {
                        return;
                    };
                    let Some(s) = s.as_mut() else { return };
                    let Some(i) = s.zones.iter().position(|z| Some(&z.page) == page.as_ref())
                    else {
                        return;
                    };
                    match text.as_str() {
                        "pulso" => s.zones[i].asked = None,
                        "lista" => {
                            s.catch_up(i);
                            s.lost.soon(hwnd, 1500);
                            say(json!({"kind": "lista", "zona": i}));
                            // Recién ahora hay a quién darle el teclado. La respuesta a tomar el frente
                            // llega como un mensaje, y acá la escena todavía está ocupada.
                            if s.args.keys {
                                let _ = PostMessageW(Some(hwnd), FRONT, WPARAM(0), LPARAM(0));
                            }
                        }
                        // Lo que la política de contenido negó antes de que se pidiera. De lo propio ya
                        // se sabe si está: acá llega también una imagen que no se entiende.
                        text if text.starts_with("falta ") => {
                            let uri = &text["falta ".len()..];
                            if !uri.starts_with(&home) {
                                s.lost.add(&home, uri, hwnd)
                            }
                        }
                        // Escribiendo una escena, lo que mande con `postMessage` se puede leer.
                        text if s.args.develop && text.len() < 4000 => {
                            say(json!({"kind": "pagina", "texto": text}))
                        }
                        _ => {}
                    }
                });
                Ok(())
            })),
            &mut token,
        )?;
        controller.SetIsVisible(true)?;
        let mut zone = Zone {
            hwnd,
            area,
            _target: target,
            root,
            input,
            controller,
            page,
            paused: false,
            asked: None,
            inside: false,
            held: 0,
            at: (0, 0),
        };
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r)?;
        zone.resize(r.right.max(1), r.bottom.max(1));
        Ok(zone)
    }
}
fn pump(time: Duration) {
    let end = Instant::now() + time;
    let mut m = MSG::default();
    while Instant::now() < end {
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        std::thread::sleep(Duration::from_millis(4))
    }
}
/// Guarda lo que se ve en un JPG y termina. Así se hacen las vistas de fábrica.
fn picture(page: &ICoreWebView2, to: &Path) -> Answer<()> {
    unsafe {
        let mode = (STGM_CREATE | STGM_WRITE).0;
        let file = SHCreateStreamOnFileEx(&HSTRING::from(to.as_os_str()), mode, 0x80, true, None)?;
        let page = page.clone();
        CapturePreviewCompletedHandler::wait_for_async_operation(
            Box::new(move |k| {
                page.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &file, &k)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(|e| e),
        )
    }
}
fn run(args: Args, scene: Scene) -> Answer<()> {
    unsafe {
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })?;
        let compositor = Compositor::new()?;
        let env = environment(&args.data).inspect_err(|_| {
            say(json!({"kind": "sin-navegador"}));
            std::process::exit(exit::NO_BROWSER)
        })?;
        let (files, lost) = (Files::default(), Rc::new(Lost::default()));
        let mut zones = vec![];
        for zone in &args.zones {
            zones.push(open(
                &env,
                &compositor,
                &args,
                &scene,
                &files,
                &lost,
                *zone,
            )?)
        }
        let first = zones[0].hwnd;
        let (send, lines) = channel();
        let owner = first.0 as isize;
        let post = move |m| {
            let _ = PostMessageW(Some(HWND(owner as *mut _)), m, WPARAM(0), LPARAM(0));
        };
        // Para una captura la entrada solo trae datos de ejemplo: cortarla no termina nada.
        let shooting = args.picture.is_some();
        {
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines() {
                    match line {
                        // Un mensaje enorme no viene de VEIL.
                        Ok(text) if text.len() < 4 << 20 => {
                            if send.send(text).is_err() {
                                break;
                            }
                            post(LINE)
                        }
                        _ => break,
                    }
                }
                if !shooting {
                    post(END)
                }
            });
        }
        let (rhythm, sound) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        if args.rhythm && scene.may(Grant::Spectrum) {
            ears::start(rhythm, move || post(SOUND), stop)
        }
        let shot = args.picture.clone();
        let wait = args.wait;
        let mark = if args.develop { stamp(&args.scene) } else { 0 };
        let pages: Vec<_> = zones.iter().map(|z| z.page.clone()).collect();
        let entry = serve::address(&scene.id, &scene.entry);
        STAGE.set(Some(Stage {
            args,
            scene,
            zones,
            last: BTreeMap::new(),
            art: Value::Null,
            lines,
            sound,
            files,
            lost: lost.clone(),
            rules: Rules::default(),
            moved: Instant::now(),
            spot: POINT { x: -1, y: -1 },
            late: false,
            listening: false,
            stamp: mark,
        }));
        for page in &pages {
            page.Navigate(&HSTRING::from(&entry))?
        }
        if let Some(to) = shot {
            pump(Duration::from_millis(wait / 2));
            post(LINE);
            pump(Duration::from_millis(wait / 2));
            picture(&pages[0], &to)?;
            lost.tell();
            leave(0)
        }
        SetTimer(Some(first), 1, PULSE.as_millis() as u32, None);
        // Lo que llegó antes de estar todo listo.
        post(LINE);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        leave(0)
    }
}
fn main() {
    let Some(args) = Args::read() else {
        eprintln!(
            "veil-scene --datos <carpeta> --escena <carpeta> --lugar icons|bottom|window|over \
             --zona x,y,ancho,alto,escala [--vista <jpg>] [--desarrollo]"
        );
        std::process::exit(2)
    };
    lang::set(if args.english { "en" } else { "es" });
    let scene = match Scene::read(&args.scene) {
        Ok(s) => s,
        Err(e) => {
            say(json!({"kind": "error", "texto": e}));
            std::process::exit(2)
        }
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    // El video no necesita navegador: lo reproduce Windows.
    let shown = if scene.id == VIDEO {
        video::run(args).map_err(webview2_com::Error::WindowsError)
    } else if args.quiet {
        still::show(&args);
        Ok(())
    } else {
        run(args, scene)
    };
    if let Err(e) = shown {
        say(json!({"kind": "error", "texto": format!("{e:?}")}));
        std::process::exit(exit::CRASHED)
    }
}
