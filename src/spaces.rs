//! Espacios de trabajo y disposiciones rápidas. Guarda qué aplicaciones y en qué lugar relativo;
//! nunca títulos ni documentos.
use crate::{
    displays, monitor_key,
    panel::{Action, Page},
    shell::{self, WindowId},
    Config, Ui,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

pub const TICK: usize = 22;
/// Lo que se espera a la ventana de una aplicación.
const PATIENCE: Duration = Duration::from_secs(10);
/// Muchas aplicaciones vuelven a su última posición recién abiertas: se revisa después.
const SETTLE: Duration = Duration::from_millis(450);
const MOST: usize = 9;

/// Fracciones del área útil: izquierda, arriba, ancho y alto.
pub type Area = [f32; 4];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// Ruta del programa o identificador de la aplicación instalada.
    pub app: String,
    /// Monitor. Si ya no está, se usa el principal.
    #[serde(default)]
    pub screen: String,
    pub area: Area,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    pub name: String,
    /// Perfil que se aplica al abrirlo. Vacío no cambia nada.
    #[serde(default)]
    pub profile: String,
    /// De atrás hacia adelante.
    #[serde(default)]
    pub windows: Vec<Place>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tiling {
    /// Aire entre ventanas y contra los bordes.
    pub gap: i32,
    /// `Ctrl + Alt` con las flechas.
    pub keys: bool,
}
impl Default for Tiling {
    fn default() -> Self {
        Self {
            gap: 8,
            // Editores de código usan esas teclas: se activa a pedido.
            keys: false,
        }
    }
}
pub fn valid(list: &[Space]) -> bool {
    let inside = |a: &Area| {
        a.iter()
            .all(|v| v.is_finite() && (-0.01..=1.01).contains(v))
            && a[2] >= 0.02
            && a[3] >= 0.02
            && a[0] + a[2] <= 1.02
            && a[1] + a[3] <= 1.02
    };
    list.len() <= MOST
        && list.iter().all(|s| {
            (1..=40).contains(&s.name.chars().count())
                && s.windows.len() <= 24
                && s.windows
                    .iter()
                    .all(|w| crate::apps::pinnable(&w.app) && inside(&w.area))
        })
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Guarda lo que hay ahora como un espacio nuevo.
    Keep,
    /// Reemplaza uno con lo que hay ahora.
    Again(usize),
    Open(usize),
    Drop(usize),
    /// Pasa al perfil que sigue.
    Profile(usize),
    Cancel,
    Undo,
    /// Lleva la última ventana usada a una zona.
    Zone(Area),
    Nudge(Dir),
}

/// Disposiciones del selector: nombre y zonas.
pub const LAYOUTS: [(&str, &[Area]); 4] = [
    ("Mitades", &[[0., 0., 0.5, 1.], [0.5, 0., 0.5, 1.]]),
    (
        "Tercios",
        &[
            [0., 0., 1. / 3., 1.],
            [1. / 3., 0., 1. / 3., 1.],
            [2. / 3., 0., 1. / 3., 1.],
        ],
    ),
    (
        "Cuartos",
        &[
            [0., 0., 0.5, 0.5],
            [0.5, 0., 0.5, 0.5],
            [0., 0.5, 0.5, 0.5],
            [0.5, 0.5, 0.5, 0.5],
        ],
    ),
    (
        "Principal y pila",
        &[
            [0., 0., 0.62, 1.],
            [0.62, 0., 0.38, 0.5],
            [0.62, 0.5, 0.38, 0.5],
        ],
    ),
];
/// Zona que sigue desde la actual. Contra un borde, repetir la flecha cambia el ancho.
pub fn step(now: Area, dir: Dir) -> Area {
    let is = |a: f32, b: f32| (a - b).abs() < 0.03;
    let [x, y, w, h] = now;
    let half = is(h, 0.5) && (is(y, 0.) || is(y, 0.5));
    let tall = is(h, 1.);
    let known = (tall || half) && (is(x, 0.) || is(x + w, 1.));
    let wide = known && is(w, 1.);
    let (y, h) = if half {
        (if y > 0.25 { 0.5 } else { 0. }, 0.5)
    } else {
        (0., 1.)
    };
    match dir {
        Dir::Left | Dir::Right => {
            let here = known
                && !wide
                && if dir == Dir::Left {
                    is(x, 0.)
                } else {
                    !is(x, 0.)
                };
            let w = match w {
                _ if !here => 0.5,
                w if is(w, 0.5) => 1. / 3.,
                w if is(w, 1. / 3.) => 2. / 3.,
                _ => 0.5,
            };
            [if dir == Dir::Left { 0. } else { 1. - w }, y, w, h]
        }
        Dir::Up if known && !wide && tall => [x, 0., w, 0.5],
        Dir::Up if known && !wide && y > 0.25 => [x, 0., w, 1.],
        Dir::Up => [0., 0., 1., 1.],
        Dir::Down if known && !wide && tall => [x, 0.5, w, 0.5],
        Dir::Down if known && !wide && y < 0.25 => [x, 0., w, 1.],
        Dir::Down if known && !wide => now,
        // Desde toda la pantalla o desde cualquier otro lugar: al centro.
        Dir::Down => [0.15, 0.1, 0.7, 0.8],
    }
}
fn whole(a: Area) -> bool {
    a[0] < 0.01 && a[1] < 0.01 && a[2] > 0.985 && a[3] > 0.985
}
/// Parte del área útil que ocupa una ventana. El aire se cuenta como de la ventana.
pub fn fraction(r: RECT, work: RECT, gap: i32) -> Area {
    let (w, h) = (
        (work.right - work.left).max(1) as f32,
        (work.bottom - work.top).max(1) as f32,
    );
    // Contra un borde el aire es entero; entre dos ventanas, la mitad de cada una.
    let low = |v: i32, edge: i32| if v - edge <= gap { edge } else { v - gap / 2 };
    let high = |v: i32, edge: i32| if edge - v <= gap { edge } else { v + gap / 2 };
    let (l, t) = (low(r.left, work.left), low(r.top, work.top));
    let (r, b) = (high(r.right, work.right), high(r.bottom, work.bottom));
    let part = |v: i32, from: i32, all: f32| ((v - from) as f32 / all).clamp(0., 1.);
    let (x, y) = (part(l, work.left, w), part(t, work.top, h));
    let area = [x, y, part(r, work.left, w) - x, part(b, work.top, h) - y];
    area.map(|v| (v * 1000.).round() / 1000.)
}
/// Lugar en píxeles de una zona, con el aire ya descontado.
pub fn place(a: Area, work: RECT, gap: i32) -> RECT {
    let (w, h) = (work.right - work.left, work.bottom - work.top);
    let at = |from: i32, all: i32, part: f32| from + (all as f32 * part).round() as i32;
    let edge = |part: f32| part < 0.01 || part > 0.99;
    let air = |part: f32| if edge(part) { gap } else { gap / 2 };
    let (x, y, r, b) = (a[0], a[1], a[0] + a[2], a[1] + a[3]);
    RECT {
        left: at(work.left, w, x) + air(x),
        top: at(work.top, h, y) + air(y),
        right: at(work.left, w, r) - air(r),
        bottom: at(work.top, h, b) - air(b),
    }
}
/// El marco invisible que hay que sumar para que lo visible quede en `to`.
fn outer(to: RECT, seen: RECT, all: RECT) -> RECT {
    RECT {
        left: to.left - (seen.left - all.left),
        top: to.top - (seen.top - all.top),
        right: to.right + (all.right - seen.right),
        bottom: to.bottom + (all.bottom - seen.bottom),
    }
}
fn same(a: RECT, b: RECT) -> bool {
    let near = |a: i32, b: i32| (a - b).abs() <= 2;
    near(a.left, b.left) && near(a.top, b.top) && near(a.right, b.right) && near(a.bottom, b.bottom)
}
/// Mueve la parte visible de una ventana. Falso si Windows no deja, como con las de administrador.
fn put(id: WindowId, to: RECT) -> bool {
    let h = id.hwnd as HWND;
    // La segunda vuelta corrige: otro monitor puede tener otra escala y otro marco.
    for turn in 0..2 {
        let mut all = RECT::default();
        let Some(seen) = shell::frame(id) else {
            return false;
        };
        if turn == 1 && same(seen, to) {
            break;
        }
        unsafe {
            if GetWindowRect(h, &mut all) == 0 {
                return false;
            }
            let r = outer(to, seen, all);
            let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
            let (w, tall) = (r.right - r.left, r.bottom - r.top);
            if SetWindowPos(h, std::ptr::null_mut(), r.left, r.top, w, tall, flags) == 0 {
                return false;
            }
        }
    }
    true
}
fn responds(id: WindowId) -> bool {
    unsafe { IsHungAppWindow(id.hwnd as HWND) == 0 }
}
/// Lleva una ventana a su zona. Toda la pantalla es maximizada.
fn settle(m: &Move) -> bool {
    let h = m.id.hwnd as HWND;
    unsafe {
        if IsIconic(h) != 0 || IsZoomed(h) != 0 {
            ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        if whole(m.area) {
            // Primero al monitor que corresponde: se maximiza en el que está.
            return put(m.id, place([0.1, 0.1, 0.8, 0.8], m.work, 0)) && {
                ShowWindow(h, SW_MAXIMIZE);
                IsZoomed(h) != 0
            };
        }
    }
    put(m.id, place(m.area, m.work, m.gap))
}
fn placement(id: WindowId) -> Option<WINDOWPLACEMENT> {
    let mut p = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    (unsafe { GetWindowPlacement(id.hwnd as HWND, &mut p) } != 0).then_some(p)
}
/// Una ventana movida y cómo estaba. El lugar de una acoplada solo lo dice su rectángulo.
#[derive(Clone, Copy)]
pub struct Before {
    id: WindowId,
    was: WINDOWPLACEMENT,
    seen: Option<RECT>,
}
fn before(id: WindowId) -> Option<Before> {
    Some(Before {
        id,
        was: placement(id)?,
        seen: shell::frame(id),
    })
}
impl Before {
    fn restore(&self) {
        if !self.id.valid() || !responds(self.id) {
            return;
        }
        unsafe {
            SetWindowPlacement(self.id.hwnd as HWND, &self.was);
        }
        let normal = self.was.showCmd == SW_SHOWNORMAL as u32;
        if let Some(seen) = self.seen.filter(|_| normal) {
            put(self.id, seen);
        }
    }
}

const ADMIN: &str = "es de administrador y Windows no deja moverla";
/// Un movimiento pedido. `turn` distingue lo que pidió algo ya cancelado.
#[derive(Clone, Copy)]
struct Move {
    turn: u32,
    index: usize,
    id: WindowId,
    area: Area,
    work: RECT,
    gap: i32,
}
enum Order {
    Move(Move),
    Restore(Vec<Before>),
    /// De atrás hacia adelante.
    Raise(Vec<WindowId>),
}
struct Report {
    turn: u32,
    index: usize,
    id: WindowId,
    /// Cómo estaba, o por qué no se pudo.
    result: Result<Option<Before>, &'static str>,
    /// Ya se revisó que se haya quedado en su lugar.
    checked: bool,
}
/// Mover una ventana espera a su programa. Va en un hilo para no detener la interfaz.
struct Mover {
    orders: Sender<Order>,
    reports: Receiver<Report>,
}
impl Mover {
    fn new(dock: isize) -> Self {
        let (orders, work) = channel();
        let (out, reports) = channel();
        std::thread::spawn(move || {
            move_windows(&work, |r| {
                let _ = out.send(r);
                crate::events::ready(dock)
            })
        });
        Self { orders, reports }
    }
}
fn move_windows(work: &Receiver<Order>, tell: impl Fn(Report)) {
    let mut checks: Vec<(Instant, Move)> = vec![];
    loop {
        let wait = checks.first().map_or(Duration::from_secs(3600), |c| {
            c.0.saturating_duration_since(Instant::now())
        });
        let report = |m: &Move, result, checked| Report {
            turn: m.turn,
            index: m.index,
            id: m.id,
            result,
            checked,
        };
        match work.recv_timeout(wait) {
            Ok(Order::Move(m)) => {
                // Lo que se pidió antes para esta ventana ya no vale.
                checks.retain(|c| c.1.id != m.id);
                let old = before(m.id);
                let result = if !m.id.valid() || !responds(m.id) {
                    Err(tr!("no responde"))
                } else if settle(&m) {
                    checks.push((Instant::now() + SETTLE, m));
                    Ok(old)
                } else {
                    Err(tr!(ADMIN))
                };
                tell(report(&m, result, false))
            }
            Ok(Order::Restore(all)) => {
                checks.clear();
                for b in all {
                    b.restore()
                }
            }
            Ok(Order::Raise(all)) => {
                for id in all.into_iter().filter(|id| id.valid() && responds(*id)) {
                    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                    unsafe {
                        SetWindowPos(id.hwnd as HWND, HWND_TOP, 0, 0, 0, 0, flags);
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = Instant::now();
        while checks.first().is_some_and(|c| c.0 <= now) {
            let (_, m) = checks.remove(0);
            let to = place(m.area, m.work, m.gap);
            let moved = shell::frame(m.id).is_some_and(|r| !same(r, to));
            // Una vez más y listo: si tiene tamaño fijo, se respeta.
            if moved && !whole(m.area) && m.id.valid() && responds(m.id) {
                settle(&m);
            }
            tell(report(&m, Ok(None), true))
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Falta su ventana.
    Waiting,
    Moving(WindowId),
    Done(WindowId),
    Failed(&'static str),
}
/// Un espacio que se está abriendo.
pub struct Opening {
    pub name: String,
    steps: Vec<(Place, String, Step)>,
    since: Instant,
}
/// Lo que muestra la página mientras se abre y al terminar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub text: String,
    pub running: bool,
    pub undo: bool,
}
type Known = Vec<(String, WindowId)>;
impl Opening {
    fn new(s: &Space, now: Instant) -> Self {
        let step = |p: &Place| (p.clone(), shell::pinned(&p.app).key, Step::Waiting);
        Self {
            name: s.name.clone(),
            steps: s.windows.iter().map(step).collect(),
            since: now,
        }
    }
    /// Reparte las ventanas que todavía no tienen lugar. Cada una se usa una sola vez.
    fn match_up(&mut self, open: &Known) -> Vec<(usize, WindowId)> {
        let mut used: Vec<WindowId> = vec![];
        for s in &self.steps {
            if let Step::Moving(id) | Step::Done(id) = s.2 {
                used.push(id)
            }
        }
        let mut out = vec![];
        for (i, (_, key, step)) in self.steps.iter().enumerate() {
            if *step != Step::Waiting {
                continue;
            }
            let free = |w: &&(String, WindowId)| w.0 == *key && !used.contains(&w.1);
            if let Some((_, id)) = open.iter().find(free) {
                used.push(*id);
                out.push((i, *id))
            }
        }
        out
    }
    /// Aplicaciones que hay que iniciar: una vez por ventana que falta.
    fn missing(&self) -> Vec<String> {
        let waiting = self.steps.iter().filter(|s| s.2 == Step::Waiting);
        waiting.map(|s| s.0.app.clone()).collect()
    }
    fn expire(&mut self, now: Instant) {
        if now.duration_since(self.since) >= PATIENCE {
            for s in self.steps.iter_mut().filter(|s| s.2 == Step::Waiting) {
                s.2 = Step::Failed(tr!("no abrió otra ventana"))
            }
        }
    }
    fn done(&self) -> usize {
        let ready = |s: &&(Place, String, Step)| matches!(s.2, Step::Done(_));
        self.steps.iter().filter(ready).count()
    }
    fn finished(&self) -> bool {
        let end = |s: &(Place, String, Step)| matches!(s.2, Step::Done(_) | Step::Failed(_));
        self.steps.iter().all(end)
    }
    fn summary(&self) -> String {
        let failed: Vec<_> = self
            .steps
            .iter()
            .filter_map(|(p, _, s)| match s {
                Step::Failed(why) => Some(format!("{} {why}", shell::pinned(&p.app).name)),
                _ => None,
            })
            .collect();
        match failed.as_slice() {
            [] => say!("«{}» está listo", "“{}” is ready", self.name),
            list => format!("«{}»: {}", self.name, list.join(" · ")),
        }
    }
}
/// Lo que se está abriendo y lo que se puede deshacer.
#[derive(Default)]
pub struct Spaces {
    mover: Option<Mover>,
    turn: u32,
    opening: Option<Opening>,
    undo: Vec<Before>,
    keys: Vec<i32>,
}
/// Primer identificador de las flechas. No choca con el mapa de atajos ni con el cambiador.
const ARROWS: usize = 910;
const DIRS: [Dir; 4] = [Dir::Left, Dir::Right, Dir::Up, Dir::Down];
pub fn arrow(id: usize) -> Option<Dir> {
    DIRS.get(id.checked_sub(ARROWS)?).copied()
}
impl Ui {
    fn order_windows(&mut self, order: Order) {
        let dock = self.dock as isize;
        let mover = self.spaces.mover.get_or_insert_with(|| Mover::new(dock));
        let _ = mover.orders.send(order);
    }
    fn known_windows(&self) -> Known {
        let list = self.apps.iter();
        list.flat_map(|a| a.windows.iter().map(|w| (a.key.clone(), w.id)))
            .collect()
    }
    /// Ventanas a la vista, de atrás hacia adelante.
    fn capture(&self) -> Vec<Place> {
        let mut order = vec![];
        unsafe {
            let mut h = GetTopWindow(std::ptr::null_mut());
            while !h.is_null() {
                order.push(h as isize);
                h = GetWindow(h, GW_HWNDNEXT)
            }
        }
        let depth = |id: WindowId| order.iter().position(|h| *h == id.hwnd);
        let mut found = vec![];
        for d in displays() {
            let key = monitor_key(d.id);
            let gap = (self.c.tiling.gap as f32 * d.scale).round() as i32;
            // La ventana de VEIL no es parte del lugar de trabajo de nadie.
            for a in self.apps.iter().filter(|a| !shell::own(&a.path)) {
                for w in &a.windows {
                    if w.minimized || w.id.monitor() != d.id {
                        continue;
                    }
                    let Some(seen) = shell::frame(w.id) else {
                        continue;
                    };
                    let full = unsafe { IsZoomed(w.id.hwnd as HWND) } != 0;
                    let area = if full {
                        [0., 0., 1., 1.]
                    } else {
                        fraction(seen, d.work, gap)
                    };
                    let app = a.path.clone();
                    if area[2] >= 0.02 && area[3] >= 0.02 && crate::apps::pinnable(&app) {
                        let place = Place {
                            app,
                            screen: key.clone(),
                            area,
                        };
                        found.push((depth(w.id), place))
                    }
                }
            }
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        found.into_iter().map(|f| f.1).take(24).collect()
    }
    /// Nombres de lo que abre cada uno. Leer un acceso directo es lento para hacerlo al dibujar.
    pub fn fill_spaces(&mut self) {
        let list = self.c.spaces.iter();
        self.panel.space_apps = list.map(|s| describe(s, &self.c)).collect()
    }
    pub fn space(&mut self, what: Do) {
        let mut c = self.c.clone();
        match what {
            Do::Keep => {
                if c.spaces.len() >= MOST {
                    self.panel.spaces.text = say!(
                        "Se pueden guardar hasta {MOST}",
                        "You can save up to {MOST}"
                    )
                } else {
                    let mut n = c.spaces.len() + 1;
                    let taken = |n: usize| {
                        let name = say!("Espacio {n}", "Space {n}");
                        c.spaces.iter().any(|s| s.name == name)
                    };
                    while taken(n) {
                        n += 1
                    }
                    let windows = self.capture();
                    if windows.is_empty() {
                        self.panel.spaces.text = tr!("No hay ventanas a la vista").into()
                    } else {
                        c.spaces.push(Space {
                            name: say!("Espacio {n}", "Space {n}"),
                            profile: String::new(),
                            windows,
                        });
                        self.save(c)
                    }
                }
            }
            Do::Again(i) => {
                let windows = self.capture();
                if let Some(s) = c.spaces.get_mut(i).filter(|_| !windows.is_empty()) {
                    self.panel.spaces.text = say!("«{}» actualizado", "“{}” updated", s.name);
                    s.windows = windows;
                    self.save(c)
                }
            }
            Do::Drop(i) => {
                if i < c.spaces.len() {
                    c.spaces.remove(i);
                    self.panel.editing = None;
                    self.save(c)
                }
            }
            Do::Profile(i) => {
                let ids: Vec<_> = self.panel.profiles.iter().map(|p| p.0.clone()).collect();
                if let Some(s) = c.spaces.get_mut(i) {
                    let next = ids
                        .iter()
                        .position(|id| *id == s.profile)
                        .map_or(0, |p| p + 1);
                    s.profile = ids.get(next).cloned().unwrap_or_default();
                    self.save(c)
                }
            }
            Do::Open(i) => self.open_space(i),
            Do::Cancel => {
                if let Some(o) = self.spaces.opening.take() {
                    self.panel.spaces = Progress {
                        text: say!("«{}» quedó por la mitad", "“{}” was left halfway", o.name),
                        running: false,
                        undo: !self.spaces.undo.is_empty(),
                    }
                }
                self.stop_space_timer()
            }
            Do::Undo => {
                let undo = std::mem::take(&mut self.spaces.undo);
                self.order_windows(Order::Restore(undo));
                self.panel.spaces = Progress {
                    text: tr!("Cada ventana volvió a su lugar").into(),
                    ..Default::default()
                }
            }
            Do::Zone(a) => self.arrange(|_| a),
            Do::Nudge(dir) => self.arrange(|now| step(now, dir)),
        }
        if self.on_page(Page::Spaces) {
            self.refit()
        }
    }
    /// Acomoda la última ventana usada.
    fn arrange(&mut self, to: impl Fn(Area) -> Area) {
        let mut windows = self.apps.iter().flat_map(|a| &a.windows);
        let Some(id) = windows.find(|w| w.id.hwnd == self.active).map(|w| w.id) else {
            return self.tell("\u{e737}", tr!("Elegí primero una ventana"), None);
        };
        self.arrange_one(id, to)
    }
    /// Acomoda una ventana dada.
    pub fn arrange_one(&mut self, id: WindowId, to: impl Fn(Area) -> Area) {
        let screens = displays();
        let on = id.monitor();
        let Some(d) = screens.iter().find(|d| d.id == on) else {
            return;
        };
        let gap = (self.c.tiling.gap as f32 * d.scale).round() as i32;
        let now = shell::frame(id).map_or([0.1, 0.1, 0.3, 0.3], |r| fraction(r, d.work, gap));
        let full = unsafe { IsZoomed(id.hwnd as HWND) } != 0;
        let now = if full { [0., 0., 1., 1.] } else { now };
        self.spaces.turn += 1;
        let (turn, area, work) = (self.spaces.turn, to(now), d.work);
        self.spaces.undo = vec![];
        self.order_windows(Order::Move(Move {
            turn,
            index: 0,
            id,
            area,
            work,
            gap,
        }))
    }
    /// Lo que contó el hilo que mueve ventanas.
    pub fn spaces_ready(&mut self) {
        let Some(mover) = &self.spaces.mover else {
            return;
        };
        let mut all: Vec<_> = mover.reports.try_iter().collect();
        all.retain(|r| r.turn == self.spaces.turn);
        for r in all {
            let step = self.spaces.opening.as_mut();
            let step = step.and_then(|o| o.steps.get_mut(r.index));
            match (r.result, step) {
                (Ok(_), Some(s)) if r.checked => s.2 = Step::Done(r.id),
                (Ok(old), _) => {
                    self.spaces.undo.extend(old);
                    self.panel.spaces.undo |= self.spaces.opening.is_none() && old.is_some()
                }
                (Err(why), Some(s)) => s.2 = Step::Failed(why),
                (Err(why), None) => {
                    let text = say!("Esa ventana {why}", "That window {why}");
                    self.tell("\u{e7ba}", &text, None)
                }
            }
        }
        if self.spaces.opening.is_some() {
            self.space_tick()
        } else if self.on_page(Page::Spaces) {
            self.panel()
        }
    }
    fn open_space(&mut self, i: usize) {
        let Some(s) = self.c.spaces.get(i).cloned() else {
            return;
        };
        if !s.profile.is_empty() && s.profile != self.c.profile {
            self.action(Action::Profile(s.profile.clone()))
        }
        self.spaces.turn += 1;
        self.spaces.undo = vec![];
        self.spaces.opening = Some(Opening::new(&s, Instant::now()));
        self.space_tick();
        // Lo que ya estaba abierto tomó su lugar. El resto se inicia una sola vez.
        let missing = self.spaces.opening.as_ref().map(Opening::missing);
        for app in missing.into_iter().flatten() {
            shell::launch(&app)
        }
        if self.spaces.opening.is_some() {
            unsafe {
                SetTimer(self.dock, TICK, 150, None);
            }
        }
    }
    fn stop_space_timer(&self) {
        unsafe {
            KillTimer(self.dock, TICK);
        }
    }
    pub fn space_tick(&mut self) {
        let Some(mut o) = self.spaces.opening.take() else {
            return self.stop_space_timer();
        };
        let now = Instant::now();
        let screens = displays();
        let find = |p: &Place| {
            let own = screens.iter().find(|d| monitor_key(d.id) == p.screen);
            *own.unwrap_or(&screens[0])
        };
        for (i, id) in o.match_up(&self.known_windows()) {
            let p = &o.steps[i].0;
            let d = find(p);
            let order = Move {
                turn: self.spaces.turn,
                index: i,
                id,
                area: p.area,
                work: d.work,
                gap: (self.c.tiling.gap as f32 * d.scale).round() as i32,
            };
            o.steps[i].2 = Step::Moving(id);
            self.order_windows(Order::Move(order))
        }
        o.expire(now);
        let end = o.finished();
        let progress = Progress {
            text: if end {
                o.summary()
            } else {
                say!(
                    "Abriendo «{}» · {} de {}",
                    "Opening “{}” · {} of {}",
                    o.name,
                    o.done(),
                    o.steps.len()
                )
            },
            running: !end,
            undo: end && !self.spaces.undo.is_empty(),
        };
        if end {
            self.stop_space_timer();
            let placed = o.steps.iter().filter_map(|s| match s.2 {
                Step::Done(id) => Some(id),
                _ => None,
            });
            self.order_windows(Order::Raise(placed.collect()));
            if !self.on_page(Page::Spaces) {
                self.tell("\u{e737}", &progress.text, None)
            }
        } else {
            self.spaces.opening = Some(o)
        }
        if progress != self.panel.spaces {
            self.panel.spaces = progress;
            if self.on_page(Page::Spaces) {
                self.refit()
            }
        }
    }
    /// Toma o suelta `Ctrl + Alt` con las flechas.
    pub fn arrow_keys(&mut self) {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        let on = self.c.tiling.keys && !crate::paths::isolated();
        if on == !self.spaces.keys.is_empty() {
            return;
        }
        for id in std::mem::take(&mut self.spaces.keys) {
            unsafe {
                UnregisterHotKey(self.dock, id);
            }
        }
        if on {
            let keys = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN];
            for (i, key) in keys.into_iter().enumerate() {
                let id = (ARROWS + i) as i32;
                let with = MOD_CONTROL | MOD_ALT;
                if unsafe { RegisterHotKey(self.dock, id, with, key.into()) } != 0 {
                    self.spaces.keys.push(id)
                }
            }
        }
        self.panel.arrows_taken = on && self.spaces.keys.len() < 4
    }
}
/// Cómo se cuenta un espacio en su fila.
pub fn describe(s: &Space, c: &Config) -> String {
    let mut names: Vec<String> = vec![];
    for w in &s.windows {
        let e = shell::pinned(&w.app);
        let name = c.names.get(&e.key).cloned().unwrap_or(e.name);
        if !names.contains(&name) {
            names.push(name)
        }
    }
    names.join(", ")
}
#[cfg(test)]
mod test {
    use super::*;
    const MAIN: RECT = RECT {
        left: 0,
        top: 40,
        right: 1920,
        bottom: 1080,
    };
    /// Otro monitor, a la izquierda y con otra escala.
    const SIDE: RECT = RECT {
        left: -3840,
        top: -200,
        right: 0,
        bottom: 1900,
    };
    #[test]
    fn a_place_comes_back_on_another_monitor() {
        for (_, zones) in LAYOUTS {
            for a in zones {
                for (work, gap) in [(MAIN, 8), (SIDE, 16), (MAIN, 0), (SIDE, 0)] {
                    let r = place(*a, work, gap);
                    assert!(r.left >= work.left + gap && r.right <= work.right - gap);
                    assert!(r.top >= work.top + gap && r.bottom <= work.bottom - gap);
                    let back = fraction(r, work, gap);
                    for (a, b) in a.iter().zip(back) {
                        assert!((a - b).abs() < 0.003, "{a} {b}")
                    }
                }
            }
        }
    }
    #[test]
    fn neighbours_share_the_gap() {
        for gap in [0, 8, 24] {
            let [a, b] = [LAYOUTS[0].1[0], LAYOUTS[0].1[1]].map(|z| place(z, MAIN, gap));
            assert_eq!(b.left - a.right, gap);
            assert_eq!(a.left - MAIN.left, gap);
            assert_eq!(MAIN.right - b.right, gap);
        }
    }
    #[test]
    fn invisible_border() {
        let r = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let out = outer(
            r(100, 100, 500, 400),
            r(17, 10, 310, 303),
            r(10, 10, 317, 310),
        );
        assert!(same(out, r(93, 100, 507, 407)));
    }
    #[test]
    fn arrows_walk_the_zones() {
        let free = [0.2, 0.2, 0.4, 0.4];
        let left = step(free, Dir::Left);
        assert_eq!(left, [0., 0., 0.5, 1.]);
        let third = step(left, Dir::Left);
        assert_eq!(third, [0., 0., 1. / 3., 1.]);
        let more = step(third, Dir::Left);
        assert_eq!(more[2], 2. / 3.);
        assert_eq!(step(more, Dir::Left), left);
        let right = step(left, Dir::Right);
        assert_eq!(right, [0.5, 0., 0.5, 1.]);
        let corner = step(right, Dir::Up);
        assert_eq!(corner, [0.5, 0., 0.5, 0.5]);
        assert_eq!(step(corner, Dir::Down), right);
        assert_eq!(step(corner, Dir::Up), [0., 0., 1., 1.]);
        let low = step(right, Dir::Down);
        assert_eq!(low, [0.5, 0.5, 0.5, 0.5]);
        assert_eq!(step(low, Dir::Down), low);
        assert_eq!(step(low, Dir::Up), right);
        assert_eq!(step(low, Dir::Left), [0., 0.5, 0.5, 0.5]);
        assert_eq!(step([0., 0., 1., 1.], Dir::Right), right);
        assert!(!whole(step([0., 0., 1., 1.], Dir::Down)));
    }
    #[test]
    fn reuses_waits_and_gives_up() {
        let id = |hwnd| WindowId {
            hwnd,
            pid: 1,
            thread: 1,
        };
        let place = |app: &str| Place {
            app: app.into(),
            screen: String::new(),
            area: [0., 0., 0.5, 1.],
        };
        let s = Space {
            name: "Trabajo".into(),
            profile: String::new(),
            windows: vec![
                place(r"C:\uno.exe"),
                place(r"C:\dos.exe"),
                place(r"C:\uno.exe"),
            ],
        };
        assert!(valid(std::slice::from_ref(&s)));
        let start = Instant::now();
        let mut o = Opening::new(&s, start);
        let mut open: Known = vec![(r"c:\uno.exe".into(), id(1))];
        assert_eq!(o.match_up(&open), [(0, id(1))]);
        o.steps[0].2 = Step::Moving(id(1));
        // La misma ventana no ocupa dos lugares.
        assert!(o.match_up(&open).is_empty());
        assert_eq!(o.missing(), [r"C:\dos.exe", r"C:\uno.exe"]);
        open.push((r"c:\dos.exe".into(), id(2)));
        assert_eq!(o.match_up(&open), [(1, id(2))]);
        o.steps[1].2 = Step::Done(id(2));
        o.expire(start + PATIENCE / 2);
        assert_eq!((o.done(), o.finished()), (1, false));
        o.steps[0].2 = Step::Done(id(1));
        o.expire(start + PATIENCE);
        assert!(o.finished() && o.summary().contains("no abrió otra ventana"));
        let mut bad = s;
        bad.windows[0].area = [0.8, 0., 0.5, 1.];
        assert!(!valid(&[bad]));
    }
}
