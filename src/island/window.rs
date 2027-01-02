//! La isla en la pantalla. Una sola ventana: `Layer` es el dibujo quieto de un estado, `compose` lo
//! pone dentro de la silueta de ese instante y `Ui` decide a qué estado ir y atiende la mano.
use super::{
    drop,
    facts::Facts,
    motion::{self, Pace, Shape},
    paint::{self, Face, Hit, Level, Now, Out, Own, Pen},
    Do, Hold, Island, Part, Tab, Toast,
};
use crate::{
    active, bar, cursor, display, displays,
    draw::Cache,
    glass,
    mascot::stage,
    media,
    menu::{Origin, Side},
    menus::{Command, Item},
    monitor_at, osd,
    panel::section,
    raise, recovery, shade, short, system,
    theme::alpha,
    track_leave, uia, visible, Action, Canvas, Display, Theme, Ui, WindowId,
};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Barras de la música, segundos de una cuenta, fin de un aviso, salida del puntero, espera con el
/// puntero encima y borde de la pantalla.
const BEAT: usize = 60;
const SECOND: usize = 61;
const TOAST: usize = 62;
const SHUT: usize = 63;
const HOVER: usize = 64;
const EDGE: usize = 65;
pub const TIMERS: std::ops::RangeInclusive<usize> = BEAT..=EDGE;
/// Milisegundos.
const DWELL: u32 = 90;
const READY: u32 = 320;
const LEAVE: u32 = 220;
const PATIENCE: u32 = 700;
const LEVEL: u32 = 1500;
/// Un aviso que tenía el puntero encima se queda un poco más al soltarlo.
const AFTER: u32 = 1600;
/// Lo que dura el fundido entre un dibujo y otro, en segundos.
const FADE: f32 = 0.34;
/// Lo que hay que arrastrar para que sea un gesto, en unidades.
const PULL: i32 = 22;
const LEFT: u32 = 0x02a3;

fn timer(dock: HWND, id: usize, wait: Option<u32>) {
    unsafe {
        match wait {
            Some(ms) => {
                SetTimer(dock, id, ms, None);
            }
            None => {
                KillTimer(dock, id);
            }
        }
    }
}
fn smooth(v: f32) -> f32 {
    let v = v.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
/// Con un lado par, el eje cae siempre entre dos píxeles y los costados quedan nítidos.
fn even(v: f32) -> i32 {
    ((v / 2.).round() * 2.) as i32
}
/// Con qué se dibuja un estado.
pub struct Look<'a> {
    pub t: &'a Theme,
    pub f: &'a Facts,
    pub c: &'a Island,
    pub now: Now<'a>,
    pub own: Own<'a>,
    /// Escala de los estados abiertos y la del reposo, que acompaña a la barra.
    pub k: [f32; 2],
    pub over: Option<usize>,
    pub held: bool,
    pub focus: Option<usize>,
    pub scroll: i32,
}
/// Un estado dibujado, sin su fondo.
pub struct Layer {
    pub canvas: Canvas,
    /// Desenfocado, para fundirlo mientras la forma cambia.
    haze: Option<Canvas>,
    hero: Option<Canvas>,
    pub size: [i32; 2],
    pub k: f32,
    /// Radio de abajo, en píxeles.
    r: f32,
    pub out: Out,
    face: Face,
}
impl Layer {
    pub fn new(face: Face, look: &Look, icons: &mut Cache) -> Self {
        let k = if matches!(face, Face::Rest | Face::Gone) {
            look.k[1]
        } else {
            look.k[0]
        };
        let probe = Canvas::new(1, 1);
        let [w, h, r] = paint::size(face, &probe, look.f, look.c, &look.now);
        let (pw, ph) = (even(w as f32 * k).max(2), (h as f32 * k).round() as i32);
        let canvas = Canvas::new(pw, ph.max(1));
        canvas.clear();
        canvas.scale(k);
        // Una nota anterior de textos no puede quedar en el lector.
        let mut pen = Pen {
            b: &canvas,
            t: look.t,
            f: look.f,
            c: look.c,
            cache: icons,
            out: Out::default(),
            over: look.over,
            held: look.held,
            focus: look.focus,
            scroll: look.scroll,
            own: look.own,
        };
        match face {
            Face::Gone => {}
            Face::Rest => pen.rest([w, h]),
            Face::Peek => pen.peek([w, h]),
            Face::Toast => {
                if let Some(n) = look.now.toast {
                    pen.toast([w, h], n)
                }
            }
            Face::Level => {
                if let Some(l) = look.now.level {
                    pen.level([w, h], l)
                }
            }
            Face::Open(tab) => pen.open(tab),
        }
        let out = pen.out;
        let hero = out.hero.as_ref().map(|hero| {
            let side = ((hero.area[2] as f32) * k).round().max(1.) as i32;
            let b = Canvas::new(side, side);
            b.clear();
            b.cover(
                &hero.cover,
                [0, 0, side, side],
                (hero.r as f32 * k) as i32,
                look.t,
            );
            b
        });
        Self {
            canvas,
            haze: None,
            hero,
            size: [w, h],
            k,
            r: r as f32 * k,
            out,
            face,
        }
    }
    /// Prepara la versión desenfocada, para aparecer fundiéndose.
    pub fn melt(&mut self) {
        self.haze = Some(self.canvas.haze(5))
    }
    /// Medidas en píxeles, como las sigue el resorte.
    pub fn target(&self) -> [f32; 3] {
        let h = if self.face == Face::Gone {
            0.
        } else {
            self.canvas.h as f32
        };
        [self.canvas.w as f32, h, self.r]
    }
    /// Lugar de la tapa desde el borde izquierdo y el de arriba, y su lado.
    fn hero_area(&self) -> Option<[f32; 3]> {
        let a = self.out.hero.as_ref()?.area;
        let k = self.k;
        let side = self.hero.as_ref()?.w as f32;
        Some([(a[0] as f32 * k).round(), (a[1] as f32 * k).round(), side])
    }
}
/// Un instante de la isla.
pub struct Scene<'a> {
    pub t: &'a Theme,
    pub c: &'a Island,
    pub shape: [f32; 3],
    pub new: &'a Layer,
    /// Lo que se va, y cuánto se veía al empezar a irse.
    pub old: Option<(&'a Layer, f32)>,
    /// Avance del fundido, de 0 a 1.
    pub at: f32,
    /// Hacia dónde pasan las solapas: 1 si la nueva viene de la derecha.
    pub turn: i32,
    pub beats: Option<[f32; 5]>,
    /// El cristal de verdad está debajo, y cuánto se desplegó: abierta lleva más tinte, porque
    /// tiene letra chica.
    pub glass: Option<f32>,
}
/// Cuánto creció desde el reposo, de 0 a 1.
pub fn depth(h: f32, k: f32) -> f32 {
    let rest = 40. * k;
    ((h - rest) / rest).clamp(0., 1.)
}
/// La curva con la que un notch nace del borde. Crece con el radio de abajo.
pub fn flare(c: &Island, r: f32) -> f32 {
    if c.glued() {
        r * 0.55
    } else {
        0.
    }
}
/// Dibuja un instante con el eje en `axis`. Devuelve lo que ocupa la silueta.
pub fn compose(b: &Canvas, axis: i32, s: &Scene) -> [i32; 4] {
    b.clear();
    let [w, h, r] = s.shape;
    let (x, k) = (axis as f32, s.new.k);
    if h < 1. {
        return [axis, 0, 0, 0];
    }
    let f = flare(s.c, r);
    let (left, wide) = ((x - w / 2.).round() as i32, w.round() as i32);
    let tall = h.round() as i32;
    let fill = match s.glass {
        // La que flota con los colores de la barra puede tener una ventana detrás: va como un panel.
        Some(open) => {
            let [low, high] = [s.t.bar, s.t.panel].map(|c| (c >> 24) as f32 / 255.);
            let open = if s.c.color == "bar" && !s.c.glued() {
                1.
            } else {
                open
            };
            alpha(s.t.panel, low + (high - low) * open)
        }
        None => s.t.panel | 0xff00_0000,
    };
    let themed = !s.c.black() && !s.t.contrast;
    if themed && !s.c.glued() {
        let r = (r as i32).min(tall / 2);
        b.pane([left, 0, wide, tall], r, fill, s.t, k)
    } else {
        let line = motion::outline(x, 0., [w, h, r], f);
        if themed {
            b.skin(&line, [left, 0, wide, tall], fill, s.t)
        } else {
            b.shape(&line, fill)
        }
        // Abierta se despega de una ventana oscura con un filo apenas visible.
        let edge = match () {
            _ if s.t.contrast => Some((s.t.edge, 2.)),
            _ if themed && s.t.border > 0. && h > 48. * k => {
                Some((s.t.rim, (s.t.border * k).max(1.)))
            }
            _ if h > 48. * k => Some((alpha(0xffff_ffff, 0.1), 1.)),
            _ => None,
        };
        if let Some((col, width)) = edge {
            // Pegada al borde de la pantalla no lleva línea arriba: el recorrido queda abierto.
            if s.c.glued() {
                b.trail(&line, width, col)
            } else {
                b.contour(&line, width, col)
            }
        }
    }
    let clip = match s.c.glued() {
        true => [left, -(r as i32), wide, tall + r as i32],
        false => [left, 0, wide, tall],
    };
    let r = (r as i32).min(tall / 2 + if s.c.glued() { tall / 2 } else { 0 });
    let p = s.at;
    let still = s.old.is_none() || p >= 1.;
    let tabs = matches!(
        (s.new.face, s.old.map(|o| o.0.face)),
        (Face::Open(_), Some(Face::Open(_)))
    );
    let (seen, sharp) = match still {
        true => (1., 1.),
        false => (smooth((p - 0.1) / 0.6), smooth((p - 0.3) / 0.55)),
    };
    let lay = |l: &Layer, at: [i32; 2], seen: f32, sharp: f32, clip: [i32; 4], r: i32| {
        let at = [axis - l.canvas.w / 2 + at[0], at[1]];
        let level = |v: f32| (v * 255.).round() as u8;
        match &l.haze {
            Some(haze) if sharp < 0.99 => {
                b.drape(haze, at, level(seen * (1. - sharp)), clip, r);
                b.drape(&l.canvas, at, level(seen * sharp), clip, r)
            }
            _ => b.drape(&l.canvas, at, level(seen), clip, r),
        }
    };
    let gone = |from: f32| from * (1. - smooth(p / 0.42));
    if tabs && !still {
        // Las solapas de arriba quedan en su lugar: pasa solo lo de abajo.
        let cut = (paint::HEAD as f32 * k) as i32;
        let head = [clip[0], clip[1], clip[2], cut - clip[1]];
        let body = [clip[0], cut, clip[2], (tall - cut).max(0)];
        let far = 34. * k * s.turn as f32;
        let ease = 1. - (1. - p).powi(3);
        if let Some((old, from)) = s.old {
            let v = gone(from);
            lay(old, [0, 0], v, 1., head, r);
            lay(old, [(-far * ease) as i32, 0], v, 1. - p, body, r)
        }
        lay(s.new, [0, 0], smooth(p / 0.5), 1., head, r);
        lay(
            s.new,
            [(far * (1. - ease)).round() as i32, 0],
            seen,
            sharp,
            body,
            r,
        )
    } else {
        if let Some((old, from)) = s.old.filter(|_| !still) {
            lay(old, [0, 0], gone(from), 1. - smooth(p / 0.3), clip, r)
        }
        // Al abrirse el contenido baja con la forma; al cerrarse ya está en su lugar.
        let grows = s.old.is_some_and(|o| o.0.canvas.h < s.new.canvas.h);
        let up = if grows && !still {
            (1. - smooth(p / 0.8)) * 10. * k
        } else {
            0.
        };
        lay(s.new, [0, -up as i32], seen, sharp, clip, r)
    }
    heroes(
        b,
        axis,
        s,
        clip,
        r,
        [
            seen,
            if still {
                0.
            } else {
                gone(s.old.map_or(0., |o| o.1))
            },
        ],
    );
    if let (Some((area, col)), Some(beats)) = (s.new.out.beat, s.beats) {
        let start = axis - s.new.canvas.w / 2;
        let px = |v: i32| (v as f32 * k).round() as i32;
        let [x, y, w, h] = area.map(px);
        let n = beats.len() as i32;
        let bar = (2.5 * k).round().max(2.) as i32;
        let gap = (w - n * bar) / (n - 1).max(1);
        // Sobre negro no hace falta transparencia: alcanza con acercar el color al fondo.
        let ink = crate::theme::mix(s.t.panel | 0xff00_0000, col, seen);
        for (i, v) in beats.iter().enumerate() {
            let tall = ((h as f32 * v).round() as i32).max(bar);
            let left = start + x + i as i32 * (bar + gap);
            b.rect(left, y + (h - tall) / 2, bar, tall, bar / 2, ink)
        }
    }
    if let Some(area) = s.new.out.pet {
        let start = (axis - s.new.canvas.w / 2) as f32;
        let [x, y, side] = area.map(|v| v as f32 * k);
        stage::mark(b, s.t, [start + x, y, side], 0, 0, seen)
    }
    let f = f.ceil() as i32 + 1;
    [left - f, 0, wide + 2 * f, tall + 1]
}
/// La tapa del disco: si está en los dos dibujos viaja de un lugar al otro; si no, aparece o se va.
fn heroes(b: &Canvas, axis: i32, s: &Scene, clip: [i32; 4], r: i32, [seen, left]: [f32; 2]) {
    let level = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    let put = |l: &Layer, v: f32| {
        if let (Some(own), Some([x, y, ..])) = (&l.hero, l.hero_area()) {
            b.drape(
                own,
                [axis - l.canvas.w / 2 + x as i32, y as i32],
                level(v),
                clip,
                r,
            )
        }
    };
    let old = s.old.map(|o| o.0).filter(|o| o.out.hero.is_some());
    let same = old.is_some_and(|o| {
        let key = |l: &Layer| l.out.hero.as_ref().map(|h| h.cover.key);
        key(o) == key(s.new)
    });
    let (Some(from), Some(to), true) = (old.and_then(Layer::hero_area), s.new.hero_area(), same)
    else {
        if let Some(old) = old {
            put(old, left)
        }
        return put(s.new, seen);
    };
    if s.at >= 1. && s.old.is_none() {
        return put(s.new, 1.);
    }
    // Va con la forma, medida desde su borde: así nunca asoma por afuera de la silueta.
    let (start, end) = (old.map_or([0.; 3], Layer::target), s.new.target());
    let part = |i: usize| {
        let way = end[i] - start[i];
        (way.abs() > 8.).then(|| ((s.shape[i] - start[i]) / way).clamp(0., 1.))
    };
    let ease = 1. - (1. - (s.at / 0.85).min(1.)).powi(3);
    let p = part(0)
        .into_iter()
        .chain(part(1))
        .fold(None, |a: Option<f32>, v| {
            Some(a.map_or(v, |a| {
                if way_grows(start, end) {
                    a.min(v)
                } else {
                    a.max(v)
                }
            }))
        });
    let p = p.unwrap_or(ease);
    let edge = -s.shape[0] / 2.;
    let mut at = [0, 1, 2].map(|i| (from[i] + (to[i] - from[i]) * p).round() as i32);
    at[0] += edge.round() as i32;
    // Se achica la más grande: agrandar la chica se vería borrosa.
    let big = if from[2] > to[2] {
        old.and_then(|o| o.hero.as_ref())
    } else {
        s.new.hero.as_ref()
    };
    if let Some(big) = big {
        b.place(big, [axis + at[0], at[1], at[2], at[2]])
    }
}
fn way_grows(from: [f32; 3], to: [f32; 3]) -> bool {
    to[0] * to[1] >= from[0] * from[1]
}
/// Dónde vive la isla en una pantalla.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub id: isize,
    /// Centro y borde de arriba, en píxeles de la pantalla.
    pub axis: i32,
    pub top: i32,
    pub k: [f32; 2],
    /// No hay otra pantalla arriba que se quede con la sombra.
    pub clear: bool,
}
/// Lo que se aprieta con el botón izquierdo.
struct Grip {
    at: POINT,
    hit: Option<usize>,
    moved: bool,
}
pub struct View {
    pub hwnd: HWND,
    pub pace: Pace,
    stage: Canvas,
    pub face: Face,
    shape: Shape,
    new: Layer,
    old: Option<(Layer, f32)>,
    at: f32,
    turn: i32,
    last: Instant,
    since: Instant,
    pub spot: Spot,
    t: Theme,
    pub facts: Facts,
    /// Lo pintado en la ventana, para llevar solo lo que cambió.
    seen: [i32; 4],
    shown: bool,
    inside: bool,
    /// Windows dijo que el puntero salió y todavía está encima: se mira cada tanto.
    loose: bool,
    /// El puntero se quedó: se asoma.
    near: bool,
    /// Escondida, pero alguien la buscó en el borde.
    called: bool,
    over: Option<usize>,
    pub focus: Option<usize>,
    grip: Option<Grip>,
    scroll: i32,
    typing: bool,
    /// Windows le avisa cuando se copia algo.
    listens: bool,
    /// Tiene el teclado, y quién lo tenía antes.
    front: Option<isize>,
    high: Option<u16>,
    icons: Cache,
    pub inbox: drop::Shared,
    _door: Option<drop::Registration>,
    /// Lo que tardó cada cuadro, en milisegundos. Solo lo juntan las comprobaciones.
    #[cfg(debug_assertions)]
    /// Milisegundos de cada cuadro: armarlo, lo de abajo y llevarlo a la pantalla.
    pub times: Vec<[f64; 3]>,
}
impl std::ops::Drop for View {
    fn drop(&mut self) {
        glass::forget(self.hwnd);
        self._door = None;
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
impl View {
    pub fn layer(&self) -> &Layer {
        &self.new
    }
    #[cfg(debug_assertions)]
    pub fn shown(&self) -> bool {
        self.shown
    }
    /// El fondo tapa lo de atrás. Se mira abajo y al medio, donde el reposo no dibuja nada.
    #[cfg(debug_assertions)]
    pub fn solid(&self) -> bool {
        let y = self.shape.h.at as i32 - 3;
        self.stage.pixel(self.stage.w / 2, y) >> 24 == 255
    }
    /// Una zona del dibujo en píxeles de la pantalla.
    pub fn on_screen(&self, [x, y, w, h]: [i32; 4]) -> [i32; 4] {
        let k = self.new.k;
        let px = |v: i32| (v as f32 * k).round() as i32;
        let left = self.spot.axis - self.new.canvas.w / 2;
        [left + px(x), self.spot.top + px(y), px(w), px(h)]
    }
    /// Un punto de la pantalla en unidades del dibujo.
    fn local(&self, p: POINT) -> [i32; 2] {
        let left = self.spot.axis - self.new.canvas.w / 2;
        let k = self.new.k;
        [
            ((p.x - left) as f32 / k) as i32,
            ((p.y - self.spot.top) as f32 / k) as i32,
        ]
    }
    fn hit(&self, p: POINT) -> Option<usize> {
        let [x, y] = self.local(p);
        let own = |h: &Hit| {
            let [l, t, w, tall] = h.area;
            (l..l + w).contains(&x) && (t..t + tall).contains(&y)
        };
        self.new.out.hits.iter().rposition(own)
    }
    /// Silueta de ahora, en píxeles de la pantalla.
    pub fn area(&self) -> [i32; 4] {
        let (w, h) = (self.shape.w.at as i32, self.shape.h.at as i32);
        [self.spot.axis - w / 2, self.spot.top, w, h]
    }
    /// El puntero está sobre la isla y ninguna otra ventana se la tapa.
    fn beneath(&self) -> bool {
        let (p, [x, y, w, h]) = (cursor(), self.area());
        (x..x + w).contains(&p.x)
            && (y..y + h).contains(&p.y)
            && unsafe { WindowFromPoint(p) } == self.hwnd
    }
    /// La barra pudo volver a mostrarse después: la isla va por encima.
    fn under_bar(&self, bar: HWND) -> bool {
        let mut h = self.hwnd;
        for _ in 0..200 {
            h = unsafe { GetWindow(h, GW_HWNDPREV) };
            if h.is_null() || h == bar {
                break;
            }
        }
        h == bar && !bar.is_null()
    }
    fn moving(&self) -> bool {
        self.shape.moving() || self.old.is_some() && self.at < 1.
    }
    /// Un lienzo con lugar para la forma de ahora, la que viene y lo que se pasa al rebotar.
    fn fit(&mut self) {
        let [w, h, r] = self.new.target();
        let (w, h) = (w.max(self.shape.w.at), h.max(self.shape.h.at));
        let slack = if self.moving() { 1.09 } else { 1. };
        let w = even(w * slack + 2. * r.max(self.shape.r.at) + 8.);
        let h = (h * slack) as i32 + 6;
        let (now, spare) = (&self.stage, self.stage.w * self.stage.h);
        let small = now.w < w || now.h < h;
        // En reposo no se guarda el lienzo grande de cuando estuvo abierta.
        if small || !self.moving() && spare > w * h * 2 {
            self.stage = Canvas::new(w, h);
            self.seen = [0, 0, w, h]
        }
    }
    fn beats(&self) -> Option<[f32; 5]> {
        self.new.out.beat?;
        Some(paint::beats(self.since))
    }
    /// Dibuja este instante y lo lleva a la pantalla.
    fn show(&mut self, c: &Island) {
        #[cfg(debug_assertions)]
        let start = Instant::now();
        #[cfg(debug_assertions)]
        let lap = || start.elapsed().as_secs_f64() * 1000.;
        self.fit();
        let axis = self.stage.w / 2;
        let shape = [self.shape.w.at, self.shape.h.at, self.shape.r.at.max(0.)];
        let real = self.t.glass && glass::active();
        let open = depth(shape[1], self.spot.k[0]);
        let scene = Scene {
            t: &self.t,
            c,
            shape,
            new: &self.new,
            old: self.old.as_ref().map(|(l, from)| (l, *from)),
            at: self.at,
            turn: self.turn,
            beats: self.beats(),
            glass: real.then_some(open),
        };
        let body = compose(&self.stage, axis, &scene);
        let seat = [self.spot.axis - axis, self.spot.top];
        #[cfg(debug_assertions)]
        let made = lap();
        self.under(c, seat, open, real);
        #[cfg(debug_assertions)]
        let shaded = lap();
        // Lo de antes también se lleva: ahí quedó algo que borrar.
        let [x, y, w, h] = body;
        let old = self.seen;
        let left = x.min(old[0]).max(0);
        let right = (x + w).max(old[0] + old[2]).min(self.stage.w);
        let tall = (y + h).max(old[1] + old[3]).min(self.stage.h);
        let part = [left, 0, (right - left).max(1), tall.max(1)];
        self.stage.present_part(self.hwnd, seat, part, 255);
        self.seen = body;
        #[cfg(debug_assertions)]
        self.times.push([made, shaded - made, lap() - shaded]);
    }
    /// Lo que va debajo: la sombra y, si deja ver, el cristal.
    fn under(&self, c: &Island, seat: [i32; 2], open: f32, real: bool) {
        let (w, h) = (
            self.shape.w.at.round() as i32,
            self.shape.h.at.round() as i32,
        );
        let area = [seat[0], seat[1], self.stage.w, self.stage.h];
        let left = self.stage.w / 2 - w / 2;
        // Lo que falta crecer desde el reposo es lo que le falta a la sombra.
        let depth = if self.spot.clear {
            (open * 255.) as u8
        } else {
            0
        };
        if !real {
            glass::bare(self.hwnd)
        }
        if !c.black() && !c.glued() {
            let r = glass::Shape::Round((self.shape.r.at as i32).min(h / 2));
            return glass::place(
                self.hwnd,
                area,
                [left, 0, w, h],
                r,
                if real { 255 } else { depth },
            );
        }
        if depth == 0 && !real {
            return shade::show(self.hwnd, self.hwnd, false);
        }
        // La que está pegada al borde sigue hacia arriba, fuera de la pantalla. Un radio fijo deja
        // reusar las esquinas en cada cuadro.
        let up = if c.glued() {
            (30. * self.spot.k[0]) as i32
        } else {
            0
        };
        if real {
            // Se ve a través: la sombra sigue el radio de verdad y no asoma por las esquinas.
            let r = self.shape.r.at.max(0.);
            let curve = flare(c, r);
            let side = curve.ceil() as i32;
            let part = [left - side, 0, w + 2 * side, h];
            let dark = ([left, -up, w, h + up], glass::Shape::Round(r as i32), depth);
            let cut = (part, glass::Shape::Island([r, curve]), 255);
            return glass::cast(self.hwnd, area, cut, (depth > 0).then_some(dark));
        }
        let r = glass::Shape::Round((26. * self.spot.k[0]) as i32);
        if shade::place(self.hwnd, area, [left, -up, w, h + up], r).is_some() {
            shade::present(self.hwnd, self.hwnd, depth)
        }
    }
}
/// Dónde va en cada pantalla. `bar` es dónde empieza la barra y lo que ocupa su franja.
fn spot(d: &Display, c: &Island, text: f32, bar: Option<[i32; 2]>, free: i32) -> Spot {
    let r = d.bounds;
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    // Abierta entra siempre, también con texto grande en una pantalla chica.
    let most = (w * 0.94 / (paint::OPEN[0] as f32 + 40.)).min(h * 0.88 / paint::OPEN[1] as f32);
    let k = (d.scale * text).min(most);
    let tall = match (c.glued(), c.size.as_str()) {
        (true, "small") => 28.,
        (true, "large") => 38.,
        (true, _) => 32.,
        (false, "small") => 30.,
        (false, "large") => 44.,
        _ => 36.,
    };
    let rest = match bar.filter(|_| c.glued()) {
        Some([_, face]) => face as f32,
        None => (tall * k).round(),
    };
    Spot {
        id: d.id,
        axis: d.middle(),
        top: match (c.glued(), bar) {
            (true, Some([y, _])) => y,
            (true, None) => d.work.top,
            _ => free + (7. * d.scale).round() as i32,
        },
        k: [k, rest / paint::TALL as f32],
        clear: true,
    }
}
impl Ui {
    fn island_spot(&self) -> Spot {
        let c = &self.c.island;
        let all = displays();
        let busy = self
            .island
            .view
            .as_ref()
            .filter(|v| v.inside || self.island.open);
        // Con algo entre manos no cambia de pantalla.
        let id = match busy {
            Some(v) => v.spot.id,
            None if c.screen == "pointer" => monitor_at(cursor()),
            None => self.screen.0,
        };
        let d = all.iter().find(|d| d.id == id).copied();
        let d = d.unwrap_or_else(|| display(self.c.monitor));
        let slot = if d.id == self.screen.0 {
            self.reservation.as_ref()
        } else {
            self.extra
                .iter()
                .find(|e| e.display.id == d.id)
                .and_then(|e| e.slot.as_ref())
        };
        let on = self.c.bar && (self.c.all_displays || d.id == self.screen.0);
        let bar = on.then(|| {
            let y = slot.map_or(d.work.top, crate::appbar::Reservation::top);
            [y, bar::Metrics::new(&self.c, d.scale).face()]
        });
        let mut s = spot(&d, c, self.c.text(), bar, self.free(&d).top);
        let above = |o: &Display| {
            let (a, b) = (o.bounds, d.bounds);
            a.bottom <= b.top && a.left < b.right && b.left < a.right
        };
        s.clear = !all.iter().any(above);
        s
    }
    /// Ancho que la barra de una pantalla le deja en el medio, en píxeles.
    pub fn island_gap(&self, monitor: isize, scale: f32) -> i32 {
        let c = &self.c.island;
        let here = match self.island.view.as_ref() {
            _ if c.screen != "pointer" => monitor == self.screen.0,
            Some(v) => v.spot.id == monitor,
            None => false,
        };
        if !c.on || !c.glued() || c.hide || !here {
            return 0;
        }
        let face = bar::Metrics::new(&self.c, scale).face() as f32;
        let k = face / paint::TALL as f32;
        // Con las curvas de los costados y un poco de aire.
        even((paint::reserve(c) as f32 + 2. * 7. + 16.) * k)
    }
    /// Una pantalla ocupada entera, la sesión bloqueada o la calma: la isla no está.
    /// Se puede abrir ahora: no hay nada a pantalla completa en su lugar.
    pub fn island_free(&self) -> bool {
        self.island.view.is_some() && !self.island_barred(self.island_spot().id)
    }
    fn island_barred(&self, id: isize) -> bool {
        if !self.c.island.on || self.sleep_mask != 0 || self.quiet.on() || self.rest.open() {
            return true;
        }
        if id == self.screen.0 {
            return self.full;
        }
        let fg = active();
        let Some(d) = displays().into_iter().find(|d| d.id == id) else {
            return true;
        };
        let (mut r, b) = (RECT::default(), d.bounds);
        let read = unsafe { GetWindowRect(fg as HWND, &mut r) } != 0;
        read && (r.left, r.top, r.right, r.bottom) == (b.left, b.top, b.right, b.bottom)
            && self.someones(fg)
    }
    /// Crea o suelta lo que la isla necesita según la configuración.
    pub fn island_start(&mut self) {
        let on = self.c.island.on;
        let ears = on && self.c.island.rest.iter().any(|k| k == "devices");
        self.island.privacy.set(ears, self.dock as isize);
        if !on {
            for id in TIMERS {
                timer(self.dock, id, None)
            }
            if let Some(v) = self.island.view.take() {
                uia::gone_window(v.hwnd as isize)
            }
            let s = &mut self.island;
            (s.open, s.toast, s.level) = (false, None, None);
            s.line.clear();
            return;
        }
        if self.island.view.is_none() {
            let hwnd = crate::window(tr!("VEIL · Isla"), false, true);
            uia::own(hwnd as isize);
            let mut icons = Cache::default();
            icons.lazy(self.dock as isize);
            let inbox = drop::Shared::default();
            let door = drop::listen(hwnd as isize, self.dock as isize, inbox.clone()).ok();
            let spot = self.island_spot();
            let t = paint::dress(&self.t, &self.c.island);
            let facts = Facts::default();
            let look = Look {
                t: &t,
                f: &facts,
                c: &self.c.island,
                now: Now::default(),
                own: Own::default(),
                k: spot.k,
                over: None,
                held: false,
                focus: None,
                scroll: 0,
            };
            let new = Layer::new(Face::Gone, &look, &mut icons);
            self.island.view = Some(View {
                hwnd,
                pace: Pace::new(self.dock as isize),
                stage: Canvas::new(2, 2),
                face: Face::Gone,
                shape: Shape::still(new.target()),
                new,
                old: None,
                at: 1.,
                turn: 0,
                last: Instant::now(),
                since: Instant::now(),
                spot,
                t,
                facts,
                seen: [0; 4],
                shown: false,
                inside: false,
                loose: false,
                near: false,
                called: false,
                over: None,
                focus: None,
                grip: None,
                scroll: 0,
                typing: false,
                listens: false,
                front: None,
                high: None,
                icons,
                inbox,
                _door: door,
                #[cfg(debug_assertions)]
                times: vec![],
            })
        }
        // Una prueba no se entera de lo que copia la persona.
        let listen = self.c.island.tells("copied") && !crate::paths::isolated();
        if let Some(v) = self.island.view.as_mut().filter(|v| v.listens != listen) {
            use windows_sys::Win32::System::DataExchange::*;
            v.listens = listen;
            unsafe {
                if listen {
                    AddClipboardFormatListener(v.hwnd);
                } else {
                    RemoveClipboardFormatListener(v.hwnd);
                }
            }
        }
        self.island_changed()
    }
    /// A qué estado toca ir.
    fn island_face(&self, alive: bool) -> Face {
        let s = &self.island;
        let Some(v) = &s.view else { return Face::Gone };
        match () {
            _ if s.open => Face::Open(s.tab),
            _ if s.level.is_some() => Face::Level,
            _ if s.toast.is_some() => Face::Toast,
            _ if v.near => Face::Peek,
            _ if self.c.island.hide && !alive && !v.called => Face::Gone,
            _ => Face::Rest,
        }
    }
    /// Cambió algo de lo que se muestra: lee de nuevo y va hacia donde toque.
    pub fn island_changed(&mut self) {
        self.voice_left();
        if self.island.view.is_none() {
            return;
        }
        let spot = self.island_spot();
        let barred = self.island_barred(spot.id);
        let facts = Facts::read(self);
        let alive = !facts.alive(&self.c.island).is_empty();
        let face = if barred {
            Face::Gone
        } else {
            self.island_face(alive)
        };
        let t = paint::dress(&self.t, &self.c.island);
        let Some(v) = &mut self.island.view else {
            return;
        };
        (v.facts, v.t) = (facts, t);
        let moved = v.spot.id != spot.id;
        if v.spot != spot {
            // En otra pantalla nace de nuevo: no cruza de una a la otra.
            if v.spot.id != spot.id {
                v.shape.set([v.shape.w.at, 0., v.shape.r.at])
            }
            v.spot = spot
        }
        if barred {
            self.island_vanish()
        } else {
            self.island_go(face)
        }
        // La barra de la otra pantalla le hace lugar y la de esta lo recupera.
        if moved && self.c.island.glued() {
            self.topbar()
        }
    }
    /// Desaparece ya: hay algo a pantalla completa o la sesión se bloqueó.
    fn island_vanish(&mut self) {
        let s = &mut self.island;
        (s.open, s.toast, s.level) = (false, None, None);
        // Al volver no se despliegan viejos: quedaron en la bandeja.
        s.line.clear();
        self.island_unfocus();
        for id in TIMERS {
            timer(self.dock, id, None)
        }
        if let Some(v) = &mut self.island.view {
            v.pace.run(false);
            (v.old, v.at, v.near, v.inside, v.called) = (None, 1., false, false, false);
            v.shape.set([v.shape.w.at, 0., v.shape.r.at]);
            v.face = Face::Gone;
            if std::mem::take(&mut v.shown) {
                visible(v.hwnd, false);
                uia::forget(v.hwnd as isize)
            }
        }
    }
    /// Dibuja un estado y arranca el cambio desde el que hay ahora.
    fn island_go(&mut self, face: Face) {
        let animate = crate::motion::allowed(&self.c);
        let c = self.c.island.clone();
        let State {
            toast,
            level,
            find,
            ask,
            fresh,
            view,
            ..
        } = &mut self.island;
        let Some(v) = view else { return };
        if v.face != face {
            (v.over, v.focus, v.scroll) = (None, None, 0);
        }
        let own = Own {
            text: match face {
                Face::Open(Tab::Tray) => Some(&*find),
                Face::Open(Tab::Mind) => Some(&*ask),
                _ => None,
            },
            typing: v.typing,
            fresh: *fresh,
            drop: v.inbox.borrow().over,
        };
        let look = Look {
            t: &v.t,
            f: &v.facts,
            c: &c,
            now: Now {
                toast: toast.as_ref(),
                level: *level,
            },
            own,
            k: v.spot.k,
            over: v.over,
            held: v.grip.as_ref().is_some_and(|g| !g.moved),
            focus: v.focus,
            scroll: v.scroll,
        };
        let mut new = Layer::new(face, &look, &mut v.icons);
        // El seguimiento del final se guarda como un lugar de verdad.
        v.scroll = v.scroll.clamp(0, (new.out.long - new.out.room).max(0));
        let (was, now) = (v.face, new.target());
        let turned = was != face;
        let (from, to) = (v.new.size, new.size);
        let resized = from != to || v.new.target() != now;
        v.face = face;
        if turned && animate {
            new.melt();
            v.turn = match (was, face) {
                (Face::Open(a), Face::Open(b)) => {
                    let place = |t: Tab| Tab::ALL.iter().position(|v| *v == t);
                    if place(b) > place(a) {
                        1
                    } else {
                        -1
                    }
                }
                _ => 0,
            };
            // Se va desde lo que se veía: a mitad de un cambio todavía no era todo.
            let seen = if v.at < 1. {
                smooth((v.at - 0.1) / 0.6)
            } else {
                1.
            };
            v.old = Some((std::mem::replace(&mut v.new, new), seen));
            v.at = 0.
        } else {
            v.new = new
        }
        let feel = match () {
            _ if !turned => motion::NUDGE,
            _ if now[0] * now[1] >= v.shape.w.at * v.shape.h.at => motion::GROW,
            _ => motion::SHRINK,
        };
        if animate && (turned || resized || v.shape.moving()) {
            v.shape.go(now, feel);
            if !v.pace.running() {
                v.last = Instant::now()
            }
            v.pace.run(true)
        } else {
            v.shape.set(now);
            (v.old, v.at) = (None, 1.);
        }
        let first = !v.shown && face != Face::Gone;
        if v.shown || first {
            v.show(&c)
        }
        if first {
            v.shown = true;
            visible(v.hwnd, true);
            raise(v.hwnd);
            glass::restack(v.hwnd)
        }
        if face == Face::Gone && !v.pace.running() {
            v.shown = false;
            visible(v.hwnd, false)
        }
        uia::touch(uia::ISLAND);
        self.island_clocks()
    }
    /// Prende solo los relojes que hacen falta para lo que se ve.
    fn island_clocks(&mut self) {
        let animate = crate::motion::allowed(&self.c);
        let c = &self.c.island;
        let Some(v) = &self.island.view else { return };
        let lively = v.new.out.beat.is_some() || v.new.out.pet.is_some();
        let beat = v.shown && lively && animate && !v.pace.running();
        timer(self.dock, BEAT, beat.then_some(66));
        // Lo que avanza por segundo: la canción mientras se ve su recorrido.
        let song = v.facts.song.as_ref().is_some_and(|s| s.playing) && v.new.out.track.is_some();
        let count = v.facts.dial.as_ref().is_some_and(|d| d.running);
        let near = matches!(v.face, Face::Peek | Face::Open(_));
        let every = match () {
            _ if !v.shown => None,
            _ if song || count => Some(1000),
            _ if near => Some(5000),
            _ => None,
        };
        timer(self.dock, SECOND, every);
        // Escondida no recibe el puntero: se mira el borde, y solo entonces.
        let edge = c.hide && v.face == Face::Gone;
        timer(self.dock, EDGE, edge.then_some(120))
    }
    /// La pantalla pidió otro cuadro.
    pub fn island_frame(&mut self) {
        let c = &self.c.island;
        let Some(v) = &mut self.island.view else {
            return;
        };
        v.pace.taken();
        if !v.pace.running() {
            return;
        }
        let now = Instant::now();
        let dt = now.duration_since(v.last).as_secs_f32().min(0.25);
        v.last = now;
        v.shape.tick(dt);
        v.at = (v.at + dt / FADE).min(1.);
        let end = !v.moving();
        if end {
            (v.old, v.at) = (None, 1.);
            v.new.haze = None;
            v.pace.run(false);
            let to = v.new.target();
            v.shape.set(to)
        }
        v.show(c);
        if !end {
            return;
        }
        if v.face == Face::Gone {
            v.shown = false;
            visible(v.hwnd, false);
            uia::forget(v.hwnd as isize)
        }
        // La forma pudo crecer o irse debajo de un puntero quieto.
        if v.shown && v.inside {
            let p = cursor();
            if v.over != v.hit(p) {
                v.over = v.hit(p);
                let face = v.face;
                return self.island_go(face);
            }
        }
        self.island_clocks()
    }
    fn island_redraw(&mut self) {
        if let Some(face) = self
            .island
            .view
            .as_ref()
            .filter(|v| v.shown)
            .map(|v| v.face)
        {
            self.island_go(face)
        }
    }
    /// Atiende sus relojes. Devuelve si era uno de los suyos.
    pub fn island_timer(&mut self, id: usize) -> bool {
        if !TIMERS.contains(&id) {
            return false;
        }
        let menu = self.menu.opened();
        let dock = self.dock;
        match id {
            BEAT => {
                let c = &self.c.island;
                if let Some(v) = self
                    .island
                    .view
                    .as_mut()
                    .filter(|v| v.shown && !v.pace.running())
                {
                    v.show(c)
                }
            }
            SECOND => self.island_changed(),
            TOAST => {
                let inside = self.island.view.as_ref().is_some_and(|v| v.inside);
                if self.island.level.take().is_some() {
                    self.island_wait();
                    self.island_changed()
                } else if inside || menu {
                    timer(dock, TOAST, Some(AFTER))
                } else {
                    self.island.toast = None;
                    self.island_next()
                }
            }
            SHUT => {
                timer(dock, SHUT, None);
                if self.voice_holds() && self.island.open {
                    timer(dock, SHUT, Some(PATIENCE));
                    return true;
                }
                let Some(v) = &mut self.island.view else {
                    return true;
                };
                if v.loose {
                    if v.beneath() {
                        timer(dock, SHUT, Some(LEAVE));
                        return true;
                    }
                    self.island_left();
                    return true;
                }
                if v.inside {
                    return true;
                }
                if menu || v.inbox.borrow().over {
                    timer(dock, SHUT, Some(PATIENCE));
                    return true;
                }
                (v.near, v.called) = (false, false);
                // Con el teclado adentro la cierra quien escribe.
                if v.front.is_none() {
                    self.island.open = false
                }
                self.island_changed()
            }
            HOVER => {
                timer(dock, HOVER, None);
                let hover = self.c.island.open == "hover";
                let free = self.island.toast.is_none() && self.island.level.is_none();
                let Some(v) = &mut self.island.view else {
                    return true;
                };
                if !v.inside || self.island.open || !free || v.grip.is_some() {
                    return true;
                }
                if !v.near {
                    v.near = true;
                    if hover {
                        timer(dock, HOVER, Some(READY))
                    }
                    self.island_changed()
                } else if hover {
                    self.island_open(None, false)
                }
            }
            _ => self.island_edge(),
        }
        true
    }
    /// Escondida: vuelve cuando el puntero llega al borde, arriba en el centro.
    fn island_edge(&mut self) {
        let p = cursor();
        let Some(v) = &mut self.island.view else {
            return;
        };
        let half = (90. * v.spot.k[0]) as i32;
        let near = (v.spot.axis - half..v.spot.axis + half).contains(&p.x)
            && (v.spot.top..v.spot.top + 3).contains(&p.y);
        if near && !v.called {
            v.called = true;
            timer(self.dock, SHUT, Some(PATIENCE * 2));
            self.island_changed()
        }
    }
    /// Un pulso cada dos segundos: lo que nadie avisa.
    pub fn island_pulse(&mut self) {
        self.island_power();
        let Some(v) = &self.island.view else { return };
        let spot = self.island_spot();
        let barred = self.island_barred(spot.id);
        let gone = !v.shown && v.face == Face::Gone;
        if v.spot != spot || barred != gone && !(gone && self.c.island.hide) {
            return self.island_changed();
        }
        if !v.shown {
            return;
        }
        if v.under_bar(self.top) {
            raise(v.hwnd);
            glass::restack(v.hwnd)
        }
        // Lo que sigue y lo que falta para que VEIL deje dormir al equipo cambian con el reloj.
        let new = Facts::read(self);
        let c = &self.c.island;
        let tell = |f: &Facts| {
            let each = f.alive(c);
            let each = each
                .iter()
                .map(|a| format!("{}{}{}", a.key, a.title, a.detail));
            (each.collect::<Vec<_>>(), f.silent, f.ears, f.eyes)
        };
        if tell(&v.facts) != tell(&new) {
            self.island_changed()
        }
    }
    /// Avisa cuando se enchufa, cuando se desenchufa y cuando queda poca batería.
    fn island_power(&mut self) {
        let Some((level, plugged)) = system::battery() else {
            return;
        };
        let Some((was, before)) = self.island.power.replace((plugged, level)) else {
            return;
        };
        if !self.c.island.tells("battery") {
            return;
        }
        let text = power((was, before), (plugged, level), &mut self.island.warned);
        if let Some((glyph, title, color)) = text {
            self.unfold(Toast::new(super::News {
                key: "battery".into(),
                glyph,
                title,
                color: Some(color),
                ..Default::default()
            }))
        }
    }
    /// Abre la isla. `keys` es que se la pidió con el teclado o con una acción: se lleva el foco.
    pub fn island_open(&mut self, tab: Option<Tab>, keys: bool) {
        if self.island.view.is_none() || self.island_barred(self.island_spot().id) {
            return;
        }
        self.give_way(false);
        self.hide_hint();
        self.peek.hide();
        self.menu.hide(false);
        let s = &mut self.island;
        s.tab = tab.unwrap_or(s.tab);
        if s.tab == Tab::Tray {
            s.fresh = 0
        }
        s.shelf.look();
        (s.open, s.toast, s.level) = (true, None, None);
        s.since = Some(Instant::now());
        timer(self.dock, TOAST, None);
        timer(self.dock, HOVER, None);
        // Con la tapa de la canción a la vista hay que saber cuánto falta: se pregunta de nuevo.
        if keys {
            self.island_front()
        }
        self.island_changed()
    }
    pub fn island_close(&mut self) {
        self.island.open = false;
        if let Some(v) = &mut self.island.view {
            (v.near, v.called) = (false, false)
        }
        self.island_unfocus();
        self.island_next()
    }
    /// Se lleva el teclado.
    fn island_front(&mut self) {
        let Some(v) = &mut self.island.view else {
            return;
        };
        if v.front.is_some() {
            return;
        }
        v.front = Some(active());
        unsafe {
            let style = GetWindowLongW(v.hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE as i32);
            SetWindowLongW(v.hwnd, GWL_EXSTYLE, style);
            if v.shown {
                SetForegroundWindow(v.hwnd);
                SetFocus(v.hwnd);
            }
        }
    }
    /// Lo devuelve a quien lo tenía.
    fn island_unfocus(&mut self) {
        let Some(v) = &mut self.island.view else {
            return;
        };
        (v.typing, v.focus, v.high) = (false, None, None);
        let Some(before) = v.front.take() else { return };
        unsafe {
            let style = GetWindowLongW(v.hwnd, GWL_EXSTYLE) | WS_EX_NOACTIVATE as i32;
            SetWindowLongW(v.hwnd, GWL_EXSTYLE, style);
            if active() == v.hwnd as isize {
                if let Some(id) = WindowId::get(before).filter(|id| id.valid()) {
                    SetForegroundWindow(id.hwnd as HWND);
                    // Una ventana de VEIL lo recibe aunque Windows no cambie la de adelante.
                    SetFocus(id.hwnd as HWND);
                }
            }
        }
    }
    /// El teclado se fue a otra ventana: la isla abierta se cierra, salvo que esté el puntero.
    pub fn island_blur(&mut self) {
        let menu = self.menu.opened();
        let Some(v) = &mut self.island.view else {
            return;
        };
        if v.front.is_none() || active() == v.hwnd as isize || menu {
            return;
        }
        // Recién pedida, Windows puede tardar en dársela.
        if self
            .island
            .since
            .is_some_and(|t| t.elapsed() < Duration::from_millis(400))
        {
            return;
        }
        (v.front, v.typing) = (None, false);
        unsafe {
            let style = GetWindowLongW(v.hwnd, GWL_EXSTYLE) | WS_EX_NOACTIVATE as i32;
            SetWindowLongW(v.hwnd, GWL_EXSTYLE, style);
        }
        let inside = v.inside;
        if self.voice_holds() {
            // Se puede hablar y seguir en otra ventana: se cierra al terminar.
            timer(self.dock, SHUT, Some(PATIENCE));
            self.island_redraw()
        } else if inside {
            self.island_redraw()
        } else {
            self.island_close()
        }
    }
    pub fn island_focus(&mut self, i: Option<usize>) {
        self.island_front();
        if let Some(v) = &mut self.island.view {
            v.focus = i;
            v.typing = i.is_some_and(|i| v.new.out.hits.get(i).is_some_and(|h| h.what == WRITE))
        }
        self.island_redraw()
    }
    /// Empezar a escribir.
    pub fn island_write(&mut self) {
        let field = self
            .island
            .view
            .as_ref()
            .and_then(|v| v.new.out.hits.iter().position(|h| h.what == WRITE));
        if field.is_some() {
            self.island_focus(field)
        }
    }
    pub fn island_text(&mut self, text: &str) {
        let short: String = text.chars().take(4000).collect();
        match self.island.view.as_ref().map(|v| v.face) {
            Some(Face::Open(Tab::Tray)) => self.island.find = crate::desk::Text::new(&short),
            Some(Face::Open(Tab::Mind)) => self.island.ask = crate::desk::Text::new(&short),
            _ => return,
        }
        self.island_changed()
    }
    pub fn island_ask(&mut self) {
        let text = self.island.ask.get().trim().to_owned();
        if text.is_empty() || self.mind.busy {
            return;
        }
        self.island.ask = Default::default();
        self.ask_mind(&text);
        self.island_changed()
    }
    fn island_seek(&mut self, p: POINT) {
        let Some(v) = &self.island.view else { return };
        let (Some([x, _, w, _]), Some(s)) = (v.new.out.track, &v.facts.song) else {
            return;
        };
        let part = (v.local(p)[0] - x) as f64 / w.max(1) as f64;
        self.island_seek_to(part.clamp(0., 1.) * s.length)
    }
    pub fn island_seek_to(&mut self, to: f64) {
        let song = self
            .island
            .view
            .as_ref()
            .and_then(|v| v.facts.song.as_ref());
        let Some(s) = song.filter(|s| s.can.seek) else {
            return;
        };
        let to = to.clamp(0., s.length);
        let order = media::Order::Seek(s.id.clone(), to);
        self.action(Action::Player(order))
    }
    /// Cumple el control `i` del dibujo que está a la vista.
    pub fn island_hit(&mut self, i: usize) {
        let what = self
            .island
            .view
            .as_ref()
            .and_then(|v| v.new.out.hits.get(i));
        let Some(what) = what.map(|h| h.what.clone()) else {
            return;
        };
        // Lo que abre otra cosa la cierra antes: si no, quedaría tapándola.
        let away = matches!(
            what,
            Action::Page(_)
                | Action::Settings(_)
                | Action::Short(short::Do::Dropper | short::Do::Note)
                | Action::Notice(crate::notices::Do::Open(_))
        );
        if away {
            self.island_close()
        }
        match what {
            // Con el puntero se abre sin sacarle el teclado a nadie; el atajo sí lo trae.
            Action::Island(Do::Toggle) if !self.island.open => {
                return self.island_open(None, false);
            }
            Action::Island(Do::Show(tab)) => return self.island_open(Some(tab), false),
            what => self.action(what),
        }
        self.island_changed()
    }
    /// Un botón del aviso desplegado.
    pub fn island_press(&mut self, i: usize) {
        let Some(t) = &self.island.toast else { return };
        let what = t.news.acts.get(i).map(|a| a.1.clone());
        let notice = t.notice.and_then(|id| {
            let own = self.panel.notices.list.iter().find(|n| n.id == id);
            own.map(|n| Action::Notice(crate::notices::Do::Open(n.app.clone())))
        });
        if let Some(id) = t.kept.filter(|_| what.is_some()) {
            self.island.kept.retain(|k| k.id != id)
        }
        self.island_fold();
        if let Some(what) = what.or(notice) {
            self.action(what)
        }
    }
    /// Guarda el aviso que está a la vista y sigue con el que espera.
    pub fn island_fold(&mut self) {
        self.island.toast = None;
        if let Some(v) = &mut self.island.view {
            v.near = false
        }
        self.island_next()
    }
    /// Despliega el siguiente de la fila, si hay.
    fn island_next(&mut self) {
        if self.island.toast.is_none() && !self.island.open {
            self.island.toast = self.island.line.pop_front();
            if self.island.toast.is_some() {
                self.island_sound()
            }
        }
        self.island_wait();
        self.island_changed()
    }
    /// Cuánto se queda lo que está desplegado.
    fn island_wait(&self) {
        let wait = match &self.island.toast {
            Some(t) if t.news.stays => None,
            // Un renglón corto se lee de un vistazo.
            Some(t) if t.short() => Some(u32::from(self.c.island.stay).min(3) * 1000),
            Some(_) => Some(u32::from(self.c.island.stay) * 1000),
            None => None,
        };
        timer(self.dock, TOAST, wait)
    }
    fn island_sound(&self) {
        use windows::{
            core::PCWSTR,
            Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT},
        };
        // Una prueba no hace ruido.
        if self.c.island.sound && !crate::paths::isolated() {
            let name = crate::wide("Notification.Default");
            unsafe {
                let how = SND_ALIAS | SND_ASYNC | SND_NODEFAULT;
                let _ = PlaySoundW(PCWSTR(name.as_ptr()), None, how);
            }
        }
    }
    /// Despliega un aviso, o lo deja en la bandeja si ahora no se puede molestar.
    pub fn unfold(&mut self, new: Toast) {
        let c = &self.c.island;
        let own = new.short();
        let quiet = !own && (self.silent() || c.muted(&new.news.from));
        let barred = self.island.view.is_none() || self.island_barred(self.island_spot().id);
        if quiet || barred || self.island.open {
            // Lo que se está mirando no cuenta como nuevo.
            if !own && !(self.island.open && self.island.tab == Tab::Tray) {
                self.island.fresh = self.island.fresh.saturating_add(1)
            }
            return self.island_changed();
        }
        if !own {
            self.island.fresh = self.island.fresh.saturating_add(1)
        }
        let count = self.island.toast.as_ref().map(|t| t.count);
        self.island.queue(new);
        if self.island.toast.is_none() || self.island.toast.as_ref().map(|t| t.count) != count {
            return self.island_next();
        }
        self.island_changed()
    }
    /// Lo que iba al indicador breve. Devuelve si la isla lo mostró.
    pub fn island_takes(&mut self, what: &osd::Show) -> bool {
        self.c.island.osd && self.island_shows(what)
    }
    /// Una canción nueva, si se pidió que avise.
    pub fn island_song(&mut self, what: &osd::Show) -> bool {
        self.c.island.tells("song") && self.island_shows(what)
    }
    /// Se pasó a escuchar por otro lado.
    pub fn island_output(&mut self, name: String, worn: bool) {
        if self.c.island.tells("audio") {
            self.unfold(Toast::new(super::News {
                key: "audio".into(),
                glyph: if worn { "\u{e7f6}" } else { "\u{e7f5}" },
                title: name,
                ..Default::default()
            }))
        }
    }
    /// Se copió algo. Lo copiado no se lee ni se muestra: solo si es texto o un archivo.
    fn island_copied(&mut self) {
        use windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable as has;
        const TEXT: u32 = 13;
        const FILES: u32 = 15;
        let title = match unsafe { (has(FILES), has(TEXT)) } {
            (0, 0) => return,
            (0, _) => tr!("Copiado"),
            _ => tr!("Archivo copiado"),
        };
        self.unfold(Toast::new(super::News {
            key: "copied".into(),
            glyph: "\u{e8c8}",
            title: title.into(),
            ..Default::default()
        }))
    }
    pub fn island_window(&self) -> Option<isize> {
        self.island.view.as_ref().map(|v| v.hwnd as isize)
    }
    fn island_shows(&mut self, what: &osd::Show) -> bool {
        let ready = self.island.view.is_some() && !self.island.open;
        if !ready || self.island_barred(self.island_spot().id) {
            return false;
        }
        if let Some((glyph, value, off)) = what.level() {
            self.island.level = Some(Level { glyph, value, off });
            timer(self.dock, TOAST, Some(LEVEL));
            self.island_changed();
            return true;
        }
        let mut toast = Toast::new(super::News::default());
        match what {
            osd::Show::Song(s) => {
                toast.news = super::News {
                    key: "song".into(),
                    from: tr!("Sonando").into(),
                    glyph: "\u{e8d6}",
                    title: s.title.clone(),
                    text: s.artist.clone(),
                    ..Default::default()
                };
                toast.cover = s.cover.clone()
            }
            _ => {
                let (glyph, title, color) = what.said();
                toast.news = super::News {
                    glyph,
                    title,
                    color,
                    ..Default::default()
                }
            }
        }
        self.unfold(toast);
        true
    }
    /// Avisos de Windows que no estaban la vez anterior.
    pub fn island_notices(&mut self) {
        let ids: Vec<u32> = self.panel.notices.list.iter().map(|n| n.id).collect();
        let old = self.island.seen.replace(ids);
        // Los que había al encender ya se vieron en Windows.
        if let Some(old) = old.filter(|_| self.c.island.tells("windows")) {
            let hide = self.c.notices.hide;
            let list = self.panel.notices.list.iter().rev();
            let new = list.filter(|n| !old.contains(&n.id)).take(12).map(|n| {
                let app = self.apps.iter().find(|a| crate::notices::belongs(n, a));
                Toast {
                    icon: app.map(|a| a.path.clone()),
                    notice: Some(n.id),
                    ..Toast::new(super::News {
                        from: n.name.clone(),
                        glyph: "\u{ea8f}",
                        title: if n.title.is_empty() {
                            n.name.clone()
                        } else {
                            n.title.clone()
                        },
                        text: if hide {
                            tr!("Texto oculto").into()
                        } else {
                            n.text.clone()
                        },
                        ..Default::default()
                    })
                }
            });
            for toast in new.collect::<Vec<_>>() {
                self.unfold(toast)
            }
        }
        self.island_changed()
    }
    /// Entró, salió o se soltó un archivo.
    pub fn island_dropped(&mut self) {
        let Some(v) = &mut self.island.view else {
            return;
        };
        let (over, files) = {
            let mut b = v.inbox.borrow_mut();
            (b.over, std::mem::take(&mut b.files))
        };
        if !files.is_empty() {
            timer(self.dock, SHUT, Some(PATIENCE * 3));
            return self.shelf_add(files);
        }
        if over && !(self.island.open && self.island.tab == Tab::Shelf) {
            return self.island_open(Some(Tab::Shelf), false);
        }
        if !over {
            timer(self.dock, SHUT, Some(PATIENCE))
        }
        self.island_changed()
    }
    fn island_menu(&mut self, p: POINT) {
        let c = &self.c.island;
        let run = |title: &str, icon, what: Do| {
            Item::new("", title, icon, Command::Run(Action::Island(what)))
        };
        let check = |title: &str, on: bool, what: Action| {
            let mut row = Item::new(
                "",
                title,
                if on { "\u{e73e}" } else { "" },
                Command::Run(what),
            );
            row.on = Some(on);
            row
        };
        let part = |part: Part, own: &[String], all: &[(&'static str, &'static str)]| {
            let each = all.iter().map(|(key, name)| {
                let on = own.iter().any(|v| v == key);
                check(name, on, Action::Island(Do::Flip(part, key)))
            });
            Command::Sub(each.collect())
        };
        let style = [("notch", tr!("Muesca")), ("pill", tr!("Píldora"))];
        let style =
            style.map(|(v, name)| check(name, c.style == v, Action::Set("island.style", v)));
        let color = super::colors();
        let color =
            color.map(|(v, name)| check(name, c.color == v, Action::Set("island.color", v)));
        let rest = part(Part::Rest, &c.rest, &super::rests());
        let hush = [
            (30, tr!("30 minutos")),
            (60, tr!("1 hora")),
            (120, tr!("2 horas")),
            (480, tr!("8 horas")),
        ];
        let hush = hush.map(|(n, name)| run(name, "\u{e823}", Do::Hush(n)));
        let mut rows = vec![
            run(tr!("Abrir"), "\u{e70d}", Do::Show(self.island.tab)),
            check(
                tr!("No molestar"),
                self.silent(),
                Action::Island(Do::Silent),
            ),
            Item::new(
                "",
                tr!("No molestar por un rato"),
                "\u{e823}",
                Command::Sub(hush.into()),
            ),
            Item::new("", tr!("Mostrar en reposo"), "\u{e7b3}", rest).at(1),
            Item::new("", tr!("Estilo"), "\u{e790}", Command::Sub(style.into())).at(1),
            Item::new("", "Color", "\u{e2b1}", Command::Sub(color.into())).at(1),
        ];
        if let Some(from) = self.island.toast.as_ref().map(|t| t.news.from.clone()) {
            if !from.is_empty() {
                let name = say!("Silenciar {from}", "Mute {from}");
                rows.push(run(&name, "\u{e7ed}", Do::Mute(from)).at(1))
            }
        }
        rows.push(
            Item::new(
                "",
                tr!("Opciones de la isla"),
                "\u{e713}",
                Command::Run(Action::Settings(section::ISLAND)),
            )
            .at(2),
        );
        let Some(v) = &self.island.view else { return };
        let from = Origin {
            anchor: [p.x, p.y, 1, 1],
            side: Side::Below,
            monitor: v.spot.id,
            over: true,
        };
        self.open_menu("", rows, None, from)
    }
    /// Los mensajes de su ventana. Devuelve si el mensaje ya está atendido.
    pub fn island_input(&mut self, msg: &MSG) -> bool {
        let Some(v) = &mut self.island.view else {
            return false;
        };
        if msg.hwnd != v.hwnd {
            return false;
        }
        let dock = self.dock;
        let at = cursor();
        match msg.message {
            WM_MOUSEMOVE => {
                if !v.inside || v.loose {
                    (v.inside, v.loose) = (true, false);
                    track_leave(v.hwnd);
                    timer(dock, SHUT, None);
                    timer(dock, HOVER, Some(DWELL))
                }
                self.island_move(at);
                true
            }
            LEFT => {
                if v.grip.is_none() {
                    v.loose = v.beneath();
                    if v.loose {
                        timer(dock, SHUT, Some(LEAVE))
                    } else {
                        self.island_left()
                    }
                }
                true
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                unsafe {
                    SetCapture(v.hwnd);
                }
                let hit = v.hit(at);
                v.over = hit;
                v.grip = Some(Grip {
                    at,
                    hit,
                    moved: false,
                });
                v.focus = None;
                // Tocar fuera del campo deja de escribir.
                let field = hit.is_some_and(|i| v.new.out.hits[i].what == WRITE);
                v.typing &= field;
                self.island_redraw();
                true
            }
            WM_LBUTTONUP => {
                self.island_release(at);
                true
            }
            WM_RBUTTONUP => {
                self.island_menu(at);
                true
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let delta = (msg.wParam >> 16) as i16 as i32;
                self.island_wheel(delta, msg.message == WM_MOUSEHWHEEL);
                true
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => self.island_key(msg.wParam as u16, msg.message),
            WM_CHAR => {
                self.island_char(msg.wParam as u16);
                true
            }
            crate::view::CLIPBOARD => {
                self.island_copied();
                true
            }
            m if m == WM_APP + 3 => {
                let own = unsafe { GetCapture() } == v.hwnd;
                if !own && v.grip.take().is_some() {
                    v.inside = false;
                    timer(dock, SHUT, Some(PATIENCE));
                    self.island_changed()
                }
                true
            }
            _ => false,
        }
    }
    /// El puntero se fue.
    fn island_left(&mut self) {
        let wait = if self.island.open { PATIENCE } else { LEAVE };
        timer(self.dock, SHUT, Some(wait));
        timer(self.dock, HOVER, None);
        let Some(v) = &mut self.island.view else {
            return;
        };
        (v.inside, v.loose) = (false, false);
        if v.over.take().is_some() {
            self.island_redraw()
        }
    }
    fn island_move(&mut self, at: POINT) {
        let Some(v) = &mut self.island.view else {
            return;
        };
        let k = v.spot.k[0];
        if let Some(g) = &mut v.grip {
            let far = [
                ((at.x - g.at.x) as f32 / k) as i32,
                ((at.y - g.at.y) as f32 / k) as i32,
            ];
            if !g.moved && far[0].abs().max(far[1].abs()) < 6 {
                return;
            }
            let (hit, first) = (g.hit, !std::mem::replace(&mut g.moved, true));
            let what = hit
                .and_then(|i| v.new.out.hits.get(i))
                .map(|h| h.what.clone());
            match what {
                Some(Action::Island(Do::Seek)) => return,
                // Un archivo del estante se lleva a donde haga falta.
                Some(Action::Island(Do::Hold(Hold::Open(i)))) if first => {
                    return self.island_carry(i);
                }
                _ => {}
            }
            // La pieza cede un poco hacia donde la llevan.
            if matches!(v.face, Face::Rest | Face::Peek | Face::Toast) {
                let [w, h, r] = v.new.target();
                let down = (far[1] as f32 * k * 0.4).clamp(-h * 0.35, 46. * k);
                v.shape.go([w, (h + down).max(4.), r], motion::NUDGE);
                if !v.pace.running() {
                    v.last = Instant::now()
                }
                v.pace.run(crate::motion::allowed(&self.c))
            }
            return;
        }
        let over = v.hit(at);
        if over != v.over {
            v.over = over;
            // Mientras cambia de forma no se vuelve a dibujar: se mira al terminar.
            if !v.moving() {
                self.island_redraw()
            }
        }
    }
    /// Lleva un archivo del estante hacia afuera.
    fn island_carry(&mut self, i: usize) {
        let file = self.island.shelf.files().get(i).cloned();
        let Some(v) = &mut self.island.view else {
            return;
        };
        v.grip = None;
        unsafe {
            ReleaseCapture();
        }
        if let Some((path, true)) = file {
            let (hwnd, inbox) = (v.hwnd as isize, v.inbox.clone());
            if !crate::paths::tame() {
                drop::out(hwnd, &path, &inbox);
            }
        }
        if let Some(v) = &mut self.island.view {
            v.inside = false
        }
        timer(self.dock, SHUT, Some(PATIENCE * 2));
        self.island.shelf.look();
        self.island_changed()
    }
    fn island_release(&mut self, at: POINT) {
        let Some(v) = &mut self.island.view else {
            return;
        };
        let Some(g) = v.grip.take() else { return };
        unsafe {
            ReleaseCapture();
        }
        let k = v.spot.k[0];
        let far = [
            ((at.x - g.at.x) as f32 / k) as i32,
            ((at.y - g.at.y) as f32 / k) as i32,
        ];
        let hit = v.hit(at);
        let what = g
            .hit
            .and_then(|i| v.new.out.hits.get(i))
            .map(|h| h.what.clone());
        if what == Some(Action::Island(Do::Seek)) {
            return self.island_seek(at);
        }
        if g.moved {
            let face = v.face;
            return match swipe(face, far) {
                Some(Swipe::Open) => self.island_open(None, false),
                Some(Swipe::Away) => self.island_fold(),
                Some(Swipe::Close) => self.island_close(),
                Some(Swipe::Turn(by)) => self.island_turn(by),
                None => self.island_changed(),
            };
        }
        match hit.filter(|h| Some(*h) == g.hit) {
            Some(i) => self.island_hit(i),
            None => self.island_redraw(),
        }
    }
    fn island_turn(&mut self, by: i32) {
        let to = self.island.tab.step(by);
        if to == self.island.tab {
            return self.island_redraw();
        }
        self.island.tab = to;
        if to == Tab::Tray {
            self.island.fresh = 0
        }
        if let Some(v) = &mut self.island.view {
            v.typing = false
        }
        self.island_changed()
    }
    fn island_wheel(&mut self, delta: i32, flat: bool) {
        let Some(v) = &mut self.island.view else {
            return;
        };
        let up = delta > 0;
        match v.face {
            Face::Toast => self.island_fold(),
            Face::Rest | Face::Peek if !up && !flat => self.island_open(None, false),
            Face::Open(_) => {
                let head = v.local(cursor())[1] < paint::HEAD;
                let most = (v.new.out.long - v.new.out.room).max(0);
                if !flat && !head && most > 0 {
                    v.scroll = (v.scroll - delta * 54 / 120).clamp(0, most);
                    return self.island_redraw();
                }
                // Un gesto del panel táctil manda muchos avisos chicos: cuenta uno.
                let since = &mut self.island.since;
                if since.is_some_and(|t| t.elapsed() < Duration::from_millis(260)) {
                    return;
                }
                *since = Some(Instant::now());
                let next = if flat { up } else { !up };
                self.island_turn(if next { 1 } else { -1 })
            }
            _ => {}
        }
    }
    fn island_key(&mut self, key: u16, message: u32) -> bool {
        let down = |k: u16| unsafe { GetKeyState(k as i32) } < 0;
        let (shift, ctrl) = (down(VK_SHIFT), down(VK_CONTROL) && !down(VK_MENU));
        if message == WM_SYSKEYDOWN {
            // Alt+F4 cierra la isla, no VEIL.
            if key == VK_F4 {
                self.island_close();
                return true;
            }
            return false;
        }
        // Hablando, Enter manda lo dicho y Escape lo descarta.
        let show = &self.voice.show;
        let on = show.hearing();
        if self.island.open && self.island.tab == Tab::Mind {
            let talk = crate::voice::Do::Talk;
            match key {
                VK_ESCAPE if on || show.big() || show.phase != crate::voice::Phase::Off => {
                    self.voice_hush();
                    return true;
                }
                VK_RETURN if on && self.island.view.as_ref().is_some_and(|v| v.focus.is_none()) => {
                    self.speech(talk);
                    return true;
                }
                _ => {}
            }
        }
        let Some(v) = &mut self.island.view else {
            return false;
        };
        let n = v.new.out.hits.len();
        if v.typing && !matches!(key, VK_TAB | VK_ESCAPE | VK_RETURN) && !(ctrl && key == VK_TAB) {
            return self.island_edit(crate::desk::Key {
                code: key,
                shift,
                ctrl,
            });
        }
        match key {
            VK_ESCAPE if v.typing => {
                v.typing = false;
                self.island_redraw()
            }
            VK_ESCAPE => self.island_close(),
            VK_TAB if ctrl => self.island_turn(if shift { -1 } else { 1 }),
            VK_TAB if n > 0 => {
                let last = n - 1;
                let next = match (v.focus, shift) {
                    (None, false) => 0,
                    (None, true) => last,
                    (Some(i), false) if i >= last => {
                        // Más abajo hay más: se baja en vez de volver arriba.
                        let most = (v.new.out.long - v.new.out.room).max(0);
                        if v.scroll < most {
                            v.scroll = (v.scroll + 54).min(most);
                            last
                        } else {
                            v.scroll = 0;
                            0
                        }
                    }
                    (Some(i), false) => i + 1,
                    (Some(0), true) => last,
                    (Some(i), true) => i - 1,
                };
                self.island_focus(Some(next))
            }
            VK_RETURN if v.typing && matches!(v.face, Face::Open(Tab::Mind)) => self.island_ask(),
            VK_RETURN | VK_SPACE => {
                if let Some(i) = v.focus {
                    self.island_hit(i)
                }
            }
            VK_LEFT | VK_RIGHT => {
                let by = if key == VK_LEFT { -1 } else { 1 };
                let song = v.focus.and_then(|i| v.new.out.hits.get(i));
                if song.is_some_and(|h| h.what == Action::Island(Do::Seek)) {
                    let at = v.facts.song.as_ref().map(|s| s.at(Instant::now()));
                    if let Some(at) = at {
                        self.island_seek_to(at + 10. * f64::from(by))
                    }
                } else {
                    self.island_turn(by)
                }
            }
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT => {
                let most = (v.new.out.long - v.new.out.room).max(0);
                let step = if matches!(key, VK_UP | VK_DOWN) {
                    54
                } else {
                    v.new.out.room.max(54)
                };
                let by = if matches!(key, VK_UP | VK_PRIOR) {
                    -step
                } else {
                    step
                };
                v.scroll = (v.scroll + by).clamp(0, most);
                self.island_redraw()
            }
            _ => return false,
        }
        true
    }
    /// Una tecla en el campo. Las letras siguen su camino para llegar como `WM_CHAR`.
    fn island_edit(&mut self, key: crate::desk::Key) -> bool {
        use crate::desk::Reply;
        let s = &mut self.island;
        let Some(v) = &s.view else { return false };
        let hwnd = v.hwnd;
        let text = match v.face {
            Face::Open(Tab::Tray) => &mut s.find,
            Face::Open(Tab::Mind) => &mut s.ask,
            _ => return false,
        };
        match text.key(key) {
            None | Some(Reply::None) => return false,
            Some(Reply::Copy(what)) => {
                recovery::copy(hwnd, &what);
            }
            Some(Reply::Cut(what)) => {
                if recovery::copy(hwnd, &what) {
                    text.cut();
                }
            }
            Some(Reply::Paste) => {
                if let Some(what) = crate::clips::paste(hwnd) {
                    let line: String = what
                        .chars()
                        .map(|c| if c.is_control() { ' ' } else { c })
                        .collect();
                    let short: String = line.chars().take(4000).collect();
                    text.insert(&short, Instant::now());
                }
            }
            Some(_) => {}
        }
        self.island_changed();
        true
    }
    fn island_char(&mut self, unit: u16) {
        let s = &mut self.island;
        let Some(v) = s.view.as_mut().filter(|v| v.typing) else {
            return;
        };
        let units = match (unit, v.high.take()) {
            (0xd800..=0xdbff, _) => {
                v.high = Some(unit);
                return;
            }
            (0xdc00..=0xdfff, Some(high)) => vec![high, unit],
            _ => vec![unit],
        };
        let letter = char::decode_utf16(units).next().and_then(|c| c.ok());
        let Some(letter) = letter.filter(|c| !c.is_control()) else {
            return;
        };
        let text = match v.face {
            Face::Open(Tab::Tray) => &mut s.find,
            Face::Open(Tab::Mind) => &mut s.ask,
            _ => return,
        };
        text.insert(letter.encode_utf8(&mut [0; 4]), Instant::now());
        self.island_changed()
    }
    /// Los iconos llegaron de su hilo.
    pub fn island_ready(&mut self) {
        let ears = self.island.privacy.now();
        let Some(v) = &mut self.island.view else {
            return;
        };
        let new = v.icons.settle();
        if ears != (v.facts.ears, v.facts.eyes) {
            self.island_changed()
        } else if new && !v.moving() {
            self.island_redraw()
        }
    }
}
use super::State;
const WRITE: Action = Action::Island(Do::Write);
#[derive(Clone, Copy, Debug, PartialEq)]
enum Swipe {
    Open,
    Away,
    Close,
    Turn(i32),
}
/// Qué quiere decir haber arrastrado tanto en cada estado.
fn swipe(face: Face, [x, y]: [i32; 2]) -> Option<Swipe> {
    let flat = x.abs() > y.abs();
    match face {
        Face::Rest | Face::Peek if !flat && y > PULL => Some(Swipe::Open),
        Face::Toast if !flat && y > PULL * 2 => Some(Swipe::Open),
        Face::Toast if flat && x.abs() > PULL * 2 || !flat && y < -PULL / 2 => Some(Swipe::Away),
        Face::Open(_) if flat && x.abs() > PULL * 3 => Some(Swipe::Turn(-x.signum())),
        Face::Open(_) if !flat && y < -PULL * 2 => Some(Swipe::Close),
        _ => None,
    }
}
/// Verde al enchufar, y un aviso al bajar de 20 y otro al bajar de 10.
fn power(
    (was, _): (bool, u8),
    (plugged, level): (bool, u8),
    warned: &mut Option<u8>,
) -> Option<(&'static str, String, u32)> {
    const GREEN: u32 = 0xff3d_d16f;
    const RED: u32 = 0xffff_6961;
    if plugged {
        *warned = None;
        return (!was).then(|| {
            (
                "\u{ea93}",
                say!("Cargando · {level} %", "Charging · {level}%"),
                GREEN,
            )
        });
    }
    let mark = [10, 20].into_iter().find(|m| level <= *m);
    if let Some(mark) = mark.filter(|m| warned.is_none_or(|w| *m < w)) {
        *warned = Some(mark);
        return Some((
            "\u{e851}",
            say!("Batería baja · {level} %", "Low battery · {level}%"),
            RED,
        ));
    }
    was.then(|| {
        (
            "\u{e83e}",
            say!("Con batería · {level} %", "On battery · {level}%"),
            GREEN,
        )
    })
}
#[cfg(test)]
mod test {
    use super::*;
    use crate::theme::{mix, ratio, Config};
    fn screen(w: i32, h: i32, scale: f32) -> Display {
        let r = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        Display {
            id: 1,
            work: r,
            free: r,
            bounds: r,
            scale,
        }
    }
    #[test]
    fn it_fits_and_matches_the_bar() {
        for (w, h, scale) in [
            (1920, 1080, 1.),
            (2560, 1440, 1.25),
            (1366, 768, 1.),
            (1280, 720, 1.5),
        ] {
            for text in [1., 1.5, 2.] {
                let d = screen(w, h, scale);
                for style in ["notch", "pill"] {
                    let c = Island {
                        style: style.into(),
                        ..Default::default()
                    };
                    let s = spot(&d, &c, text, Some([0, 41]), 41);
                    let [ow, oh] = paint::OPEN.map(|v| (v as f32 * s.k[0]) as i32);
                    assert!(ow < w && s.top + oh < h, "{style} {w}x{h} {text}");
                    if c.glued() {
                        assert_eq!((s.top, (s.k[1] * paint::TALL as f32).round()), (0, 41.));
                    } else {
                        assert!(s.top > 41)
                    }
                }
            }
        }
    }
    /// Con cualquier color y opacidad se lee, haya detrás algo blanco o algo negro.
    #[test]
    fn every_color_can_be_read() {
        let over = |layer: u32, behind| mix(behind, layer, (layer >> 24) as f32 / 255.);
        let mut own = Config::factory();
        own.wallpaper = false;
        let themes = ["", "rosa", "liquido", "neon"];
        for (theme, mode) in themes.iter().flat_map(|t| [(t, "dark"), (t, "light")]) {
            (own.mode, own.theme) = (mode.into(), theme.to_string());
            let t = Theme::with(&own, "", true);
            for color in ["black", "glass"] {
                for tint in [0.55, 0.7, 0.9] {
                    let c = Island {
                        color: color.into(),
                        tint,
                        ..Default::default()
                    };
                    let i = paint::dress(&t, &c);
                    let name = format!("{color} {tint} {mode} {theme}");
                    assert!(i.glass && i.bar >> 24 <= i.panel >> 24, "{name}");
                    assert!((i.bar >> 24) as f32 >= tint * 255. - 1., "{name}");
                    for behind in [0xff_ffff, 0] {
                        for (ink, back) in [(i.fg, i.bar), (i.accent, i.panel), (i.alert, i.panel)]
                        {
                            let seen = ratio(ink, over(back, behind));
                            assert!(seen >= 4.45, "{name}: {seen:.2}");
                        }
                    }
                }
            }
            // Opaca de fábrica: negra entera, con transparencia en Windows o sin ella.
            let i = paint::dress(&t, &Island::default());
            assert!(!i.glass && i.panel == 0xff00_0000);
            let bar = Island {
                color: "bar".into(),
                ..Default::default()
            };
            let i = paint::dress(&t, &bar);
            assert_eq!((i.bar, i.panel, i.fg), (t.bar, t.panel, t.fg));
        }
    }
    #[test]
    fn it_sits_on_the_second_screen() {
        // Una a la izquierda, más abajo y con otra escala: cuenta desde su propio borde.
        let r = RECT {
            left: -2560,
            top: 300,
            right: 0,
            bottom: 1740,
        };
        let d = Display {
            id: 2,
            work: r,
            free: r,
            bounds: r,
            scale: 1.5,
        };
        for style in ["notch", "pill"] {
            let c = Island {
                style: style.into(),
                ..Default::default()
            };
            for bar in [None, Some([300, 60])] {
                let s = spot(&d, &c, 1., bar, 300);
                assert_eq!((s.id, s.axis), (2, -1280));
                assert_eq!(s.top, if c.glued() { 300 } else { 311 });
                assert_eq!(s.k[0], 1.5)
            }
        }
    }
    #[test]
    fn gestures() {
        assert_eq!(swipe(Face::Rest, [3, 40]), Some(Swipe::Open));
        assert_eq!(swipe(Face::Rest, [60, 10]), None);
        assert_eq!(swipe(Face::Toast, [0, -20]), Some(Swipe::Away));
        assert_eq!(swipe(Face::Toast, [-80, 5]), Some(Swipe::Away));
        assert_eq!(swipe(Face::Toast, [0, 10]), None);
        assert_eq!(swipe(Face::Open(Tab::Now), [-90, 0]), Some(Swipe::Turn(1)));
        assert_eq!(swipe(Face::Open(Tab::Now), [0, -60]), Some(Swipe::Close));
    }
    #[test]
    fn battery_speaks_only_when_it_matters() {
        crate::lang::set("es");
        let mut w = None;
        let mut say = |a, b| power(a, b, &mut w).map(|v| v.1);
        assert_eq!(say((true, 80), (true, 81)), None);
        assert_eq!(
            say((false, 40), (true, 40)).as_deref(),
            Some("Cargando · 40 %")
        );
        assert_eq!(
            say((true, 90), (false, 90)).as_deref(),
            Some("Con batería · 90 %")
        );
        assert_eq!(
            say((false, 21), (false, 20)).as_deref(),
            Some("Batería baja · 20 %")
        );
        assert_eq!(say((false, 20), (false, 19)), None);
        assert_eq!(
            say((false, 11), (false, 10)).as_deref(),
            Some("Batería baja · 10 %")
        );
        assert_eq!(say((false, 10), (false, 9)), None);
        assert!(say((false, 9), (true, 9)).is_some());
        assert_eq!(
            say((false, 21), (false, 20)).as_deref(),
            Some("Batería baja · 20 %")
        );
    }
}
