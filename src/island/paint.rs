//! Los estados chicos de la isla: el reposo, lo que se ve al asomarse, un aviso y un nivel. Todo en
//! unidades lógicas y dentro del lienzo que le dan; la silueta la pone `window` por debajo.
use super::{
    facts::{until, Alive, Facts, Mark},
    Do, Island, Tab, Toast,
};
use crate::{
    desk::Text,
    draw::{Cache, Lean},
    media::{self, Cover},
    short,
    theme::{alpha, mix, Material},
    themes,
    uia::{Kind, State},
    Action, Canvas, Theme,
};
use std::{sync::Arc, time::Instant};

/// Alto lógico del reposo. El de verdad lo pone la barra: el dibujo se agranda con él.
pub const TALL: i32 = 34;
pub const OPEN: [i32; 2] = [640, 360];
/// Alto de la franja de las solapas.
pub const HEAD: i32 = 52;
const PEEK: [i32; 2] = [344, 84];
const TOAST: i32 = 400;
const LEVEL: [i32; 2] = [288, 52];

pub use super::Level;
/// Lo que la isla está siendo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    /// Escondida.
    Gone,
    Rest,
    Peek,
    Toast,
    Level,
    Open(Tab),
}
/// Un control dibujado.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub area: [i32; 4],
    pub what: Action,
    pub name: String,
    pub kind: Kind,
    pub state: State,
}
/// La tapa del disco. Va aparte del dibujo: viaja de un estado a otro sin desaparecer.
#[derive(Clone)]
pub struct Hero {
    pub area: [i32; 4],
    pub r: i32,
    pub cover: Arc<Cover>,
}
#[derive(Default)]
pub struct Out {
    pub hits: Vec<Hit>,
    pub hero: Option<Hero>,
    /// Dónde van las barras de la música y su color.
    pub beat: Option<([i32; 4], u32)>,
    /// Dónde va la mascota.
    pub pet: Option<[i32; 3]>,
    /// El recorrido de la canción.
    pub track: Option<[i32; 4]>,
    /// Alto de lo que se desplaza y de su ventana.
    pub long: i32,
    pub room: i32,
    /// Dónde se escribe.
    pub field: Option<[i32; 4]>,
}
/// Los colores de la isla. De fábrica es negra con cualquier tema, como la pieza que imita; también
/// puede ser igual a la barra o un cristal con su propia opacidad. El contraste alto manda siempre.
pub fn dress(t: &Theme, c: &Island) -> Theme {
    let mut own = t.clone();
    if t.contrast || c.color == "bar" {
        return own;
    }
    if !c.black() {
        own.soak(c.tint);
        // Con menos tinte que los paneles, un acento que ahí se leía puede no leerse acá.
        let layers = own.layers(own.panel);
        own.accent = themes::readable(own.accent, own.fg, &layers);
        own.alert = themes::readable(own.alert, own.fg, &layers);
        return own;
    }
    own.glass = t.glass && c.tint < 0.995;
    own.bg = 0xff00_0000;
    (own.panel, own.bar) = (own.bg, own.bg);
    own.fg = 0xfff5_f5f7;
    own.muted = 0xff9c_9ca6;
    own.edge = 0xff3a_3a42;
    own.tile = 0xff17_171b;
    if own.glass {
        // Negro liso: sin el degradado ni la luz del tema.
        (own.sky, own.material) = (None, Material::Plain);
        own.soak(c.tint);
        own.tile = alpha(0xffff_ffff, 0.09)
    }
    own.accent = themes::readable(t.accent, own.fg, &[own.panel]);
    own.alert = themes::readable(t.alert, own.fg, &[own.panel]);
    (own.border, own.glow) = (0., false);
    own
}
pub struct Pen<'a> {
    pub b: &'a Canvas,
    pub t: &'a Theme,
    pub f: &'a Facts,
    pub c: &'a Island,
    pub cache: &'a mut Cache,
    pub out: Out,
    /// El control bajo el puntero, si está apretado, y el que tiene el teclado.
    pub over: Option<usize>,
    pub held: bool,
    pub focus: Option<usize>,
    /// Lo desplazado en la solapa.
    pub scroll: i32,
    pub own: Own<'a>,
}
/// Lo que la isla abierta tiene de propio, además de los datos.
#[derive(Clone, Copy, Default)]
pub struct Own<'a> {
    /// Lo escrito en el campo de la solapa, y si se está escribiendo.
    pub text: Option<&'a Text>,
    pub typing: bool,
    /// Avisos que no se miraron.
    pub fresh: u32,
    /// Hay archivos encima, por soltarse.
    pub drop: bool,
}
/// Fondo de un botón.
#[derive(Clone, Copy, PartialEq)]
pub enum Fill {
    /// Nada hasta que se pasa por encima.
    None,
    Soft,
    /// El color del texto, para lo principal.
    Full,
    /// Prendido.
    On,
}
impl Pen<'_> {
    /// Anota un control y devuelve cuánto se realza: 0, 1 con el puntero encima, 2 apretado.
    pub fn hit(&mut self, area: [i32; 4], name: &str, what: Action) -> i32 {
        self.control(area, name, what, Kind::Button, State::Plain)
    }
    pub fn control(
        &mut self,
        area: [i32; 4],
        name: &str,
        what: Action,
        kind: Kind,
        state: State,
    ) -> i32 {
        let i = self.out.hits.len();
        self.out.hits.push(Hit {
            area,
            what,
            name: name.into(),
            kind,
            state,
        });
        self.b.stop();
        match self.over == Some(i) {
            true if self.held => 2,
            true => 1,
            _ => 0,
        }
    }
    /// El último control anotado tiene el teclado.
    fn chosen(&self) -> bool {
        self.focus.is_some() && self.focus == self.out.hits.len().checked_sub(1)
    }
    pub fn ring(&self, [x, y, w, h]: [i32; 4], r: i32) {
        if self.chosen() {
            let area = [x - 2, y - 2, w + 4, h + 4];
            self.b.stroke(area, r + 2, 2., self.t.accent)
        }
    }
    pub fn semi(&self, s: &str, area: [i32; 4], size: i32, col: u32) {
        self.b.fine(s, area, size, col, false, Lean::Left)
    }
    /// Lo secundario, alineado con lo seminegro: el texto común trae un margen que el otro no.
    pub fn note(&self, s: &str, [x, y, w, h]: [i32; 4], size: i32) {
        let pad = (size as f32 / 6.).round() as i32;
        let area = [x - pad, y, w + 2 * pad, h];
        self.b.text(s, area, size, self.t.muted, false, false)
    }
    /// Un botón redondo o redondeado con un símbolo.
    pub fn round(
        &mut self,
        area: [i32; 4],
        icon: (&str, i32),
        name: &str,
        what: Action,
        fill: Fill,
    ) {
        let on = match fill {
            Fill::On => State::Toggle(true),
            _ => State::Plain,
        };
        let glow = self.control(area, name, what, Kind::Button, on);
        let ([x, y, w, h], t) = (area, self.t);
        let r = w.min(h) / 2;
        let lift = [0., 0.08, 0.02][glow as usize];
        let (back, ink) = match fill {
            Fill::None => ((glow > 0).then(|| t.soft(0.06 + lift)), t.fg),
            Fill::Soft => (Some(t.soft(0.1 + lift)), t.fg),
            Fill::Full => (Some(mix(t.fg, t.bg, lift)), solid(t.bg)),
            Fill::On => (Some(mix(solid(t.accent), t.fg, lift)), on_top(t.accent, t)),
        };
        if let Some(back) = back {
            self.b.rect(x, y, w, h, r, back)
        }
        // El triángulo pesa a la izquierda: su centro óptico está más a la derecha.
        let nudge = i32::from(icon.0 == "\u{e768}") * icon.1 / 12;
        self.b.glyph(icon.0, [x + nudge, y, w, h], icon.1, ink);
        self.ring(area, r)
    }
    /// Un botón con palabras.
    pub fn chip(&mut self, area: [i32; 4], text: &str, name: &str, what: Action, fill: Fill) {
        let glow = self.hit(area, name, what);
        let ([x, y, w, h], t) = (area, self.t);
        let lift = [0., 0.08, 0.02][glow as usize];
        let (back, ink) = match fill {
            Fill::Full => (mix(t.fg, t.bg, lift), solid(t.bg)),
            Fill::On => (mix(solid(t.accent), t.fg, lift), on_top(t.accent, t)),
            _ => (t.soft(0.1 + lift), t.fg),
        };
        self.b.rect(x, y, w, h, h / 2, back);
        self.b
            .fine(text, [x + 8, y, w - 16, h], 12, ink, false, Lean::Middle);
        self.ring(area, h / 2)
    }
    /// Lo que ocupa un botón con este texto.
    pub fn chip_width(&self, text: &str) -> i32 {
        self.b.breadth(text, 12, false) + 28
    }
    pub fn tint(&self, color: Option<u32>) -> u32 {
        match color {
            Some(c) if !self.t.contrast => {
                themes::readable(0xff00_0000 | c, self.t.fg, &[self.t.panel])
            }
            _ => self.t.accent,
        }
    }
    /// Símbolo sobre una pastilla de su color.
    pub fn badge(&self, [x, y, side]: [i32; 3], r: i32, glyph: &str, color: u32) {
        let back = if self.t.contrast {
            self.t.tile
        } else {
            alpha(color, 0.2)
        };
        self.b.rect(x, y, side, side, r, back);
        self.b
            .glyph(glyph, [x, y, side, side], side * 9 / 20, color)
    }
    fn mark(&mut self, a: &Alive, [x, y, side]: [i32; 3]) {
        let (b, t) = (self.b, self.t);
        let color = self.tint(a.color);
        let half = side / 2;
        match &a.mark {
            Mark::Cover(cover) => {
                let r = if self.c.glued() { side * 6 / 22 } else { half };
                self.out.hero = Some(Hero {
                    area: [x, y, side, side],
                    r,
                    cover: cover.clone(),
                })
            }
            Mark::Glyph(g) => b.glyph(g, [x, y, side, side], side * 8 / 11, color),
            Mark::Ring(part) => {
                let (inset, width) = (side as f32 * 0.09, side as f32 * 0.13);
                let area = [x as f32 + inset, y as f32 + inset, side as f32 - 2. * inset];
                b.arc(area, width, [0., 360.], alpha(color, 0.28));
                if *part > 0.004 {
                    b.arc(area, width, [0., 360. * part.min(1.)], color)
                }
            }
            Mark::Pet => self.out.pet = Some([x - 3, y - 3, side + 6]),
            Mark::Dots => {
                let d = (side / 5).max(3);
                for i in 0..3 {
                    let left = x + half - d / 2 + (i - 1) * (d + d / 2 + 1);
                    let fade = [0.9, 0.65, 0.4][i as usize];
                    b.rect(left, y + half - d / 2, d, d, d / 2, t.soft(fade))
                }
            }
            Mark::Lamps(ears, eyes) => {
                let lamps = [(*ears, MIC), (*eyes, CAMERA)];
                let lit: Vec<_> = lamps.iter().filter(|l| l.0).collect();
                let d = side * 7 / 22;
                let wide = d * lit.len() as i32 + 4 * (lit.len() as i32 - 1);
                for (i, (_, col)) in lit.iter().enumerate() {
                    let left = x + (side - wide) / 2 + i as i32 * (d + 4);
                    let col = if t.contrast { t.accent } else { *col };
                    b.rect(left, y + half - d / 2, d, d, d / 2, col)
                }
            }
        }
    }
}
/// Los avisos de privacidad de siempre: naranja para el micrófono, verde para la cámara.
const MIC: u32 = 0xffff_9f45;
const CAMERA: u32 = 0xff3d_d16f;
pub fn solid(c: u32) -> u32 {
    c | 0xff00_0000
}
/// Tinta que se lee sobre un color lleno.
pub fn on_top(back: u32, t: &Theme) -> u32 {
    let ends = [solid(t.fg), solid(t.bg)];
    let worth = |c: &u32| (crate::theme::ratio(*c, solid(back)) * 100.) as i32;
    ends.into_iter().max_by_key(|c| worth(c)).unwrap_or(ends[0])
}
/// Cómo se reparte el reposo.
struct Row {
    left: Vec<Alive>,
    right: Vec<Alive>,
    more: usize,
    /// Un costado, y el aire del medio.
    side: i32,
    core: i32,
    detail: bool,
    title: bool,
}
const PAD: i32 = 9;
const MARK: i32 = 22;
const BEATS: i32 = 20;

fn rest_row(b: &Canvas, f: &Facts, c: &Island) -> Row {
    let mut all = f.alive(c);
    let more = all.len().saturating_sub(2);
    all.truncate(2);
    let right = if all.len() > 1 {
        all.split_off(1)
    } else {
        vec![]
    };
    let (small, large) = (c.size == "small", c.size == "large");
    let alone = right.is_empty();
    let detail = alone || !small;
    let tail = |a: &Alive| match a.beats {
        true => BEATS,
        false if detail && !a.detail.is_empty() => {
            b.breadth(&crate::draw::steady(&a.detail), 12, false)
        }
        false => 0,
    };
    let mut side = 0;
    if let Some(a) = all.first() {
        side = MARK.max(if alone { tail(a) } else { 0 });
        // La música que comparte la isla también se mueve.
        if !alone && a.beats {
            side = MARK + 6 + BEATS
        }
    }
    if let Some(a) = right.first() {
        let tail = tail(a);
        let own = MARK + if tail > 0 { tail + 6 } else { 0 } + if more > 0 { 24 } else { 0 };
        side = side.max(own)
    }
    let title = large && alone && !all.is_empty();
    let core = match c.size.as_str() {
        "small" => 34,
        "large" => 84,
        _ => 56,
    };
    let core = match all.first() {
        Some(a) if title => (b.breadth(&a.title, 12, false) + 24).clamp(core, 190),
        Some(_) => core,
        None => 0,
    };
    Row {
        left: all,
        right,
        more,
        side,
        core,
        detail,
        title,
    }
}
/// Ancho del reposo con lo que hay vivo.
pub fn rest_width(b: &Canvas, f: &Facts, c: &Island) -> i32 {
    let row = rest_row(b, f, c);
    if row.left.is_empty() {
        return idle(c);
    }
    let full = (2 * (PAD + row.side) + row.core) / 2 * 2;
    // La muesca vacía ya es ancha: mostrar algo no la achica.
    if c.glued() {
        full.max(idle(c))
    } else {
        full
    }
}
/// Sin nada vivo. La que flota queda en un hilo: una cápsula vacía no dice nada.
fn idle(c: &Island) -> i32 {
    match (c.glued(), c.size.as_str()) {
        (true, "small") => 96,
        (true, "large") => 200,
        (true, _) => 148,
        (false, "small") => 48,
        (false, "large") => 96,
        _ => 72,
    }
}
/// Ancho que la barra le deja: el del reposo más lleno, para que nada se corra al llegar algo.
pub fn reserve(c: &Island) -> i32 {
    let core = match c.size.as_str() {
        "small" => 34 + 2 * (PAD + 48),
        "large" => 84 + 2 * (PAD + 90),
        _ => 56 + 2 * (PAD + 78),
    };
    core.max(idle(c))
}
/// Alto del hilo en el que queda la que flota sin nada vivo.
pub const THREAD: i32 = 7;

/// Medidas lógicas y radio de abajo de cada estado.
pub fn size(face: Face, b: &Canvas, f: &Facts, c: &Island, now: &Now) -> [i32; 3] {
    let glued = c.glued();
    match face {
        Face::Gone => [if glued { 96 } else { 60 }, 0, if glued { 12 } else { 0 }],
        Face::Rest => {
            let w = rest_width(b, f, c);
            match glued {
                true => [w, TALL, 12],
                false if f.alive(c).is_empty() => [w, THREAD, THREAD / 2],
                false => [w, TALL, TALL / 2],
            }
        }
        Face::Peek => [PEEK[0], PEEK[1], 24],
        Face::Level => [LEVEL[0], LEVEL[1], if glued { 20 } else { LEVEL[1] / 2 }],
        Face::Toast => match now.toast {
            Some(t) if t.short() => {
                let w = b.breadth(&t.news.title, 13, false) + 74;
                [w.clamp(150, TOAST), 46, if glued { 18 } else { 23 }]
            }
            Some(t) => [TOAST, toast_rows(b, t).3, 24],
            None => [TOAST, 72, 24],
        },
        Face::Open(_) => [OPEN[0], OPEN[1], 32],
    }
}
/// Lo que está desplegado ahora.
#[derive(Clone, Copy, Default)]
pub struct Now<'a> {
    pub toast: Option<&'a Toast>,
    pub level: Option<Level>,
}
/// Dónde empiezan el título y el texto de un aviso, cuántos renglones lleva y su alto.
fn toast_rows(b: &Canvas, t: &Toast) -> (i32, i32, i32, i32) {
    let head = if t.news.from.is_empty() { 0 } else { 16 };
    let wide = TOAST - 70 - 48;
    let text = t.news.text.trim();
    let lines = match b.measure(text, 13, false) {
        _ if text.is_empty() => 0,
        w if w <= wide => 1,
        _ => 2,
    };
    let body = head + 20 + lines * 18;
    // Un aviso corto se centra con su icono.
    let top = 14 + (40 - body).max(0) / 2;
    let buttons = if t.news.acts.len() > 1 { 44 } else { 0 };
    let tall = (top + body).max(54) + 15 + buttons;
    (top, top + head, lines, tall)
}
impl Pen<'_> {
    pub fn rest(&mut self, [w, h]: [i32; 2]) {
        let row = rest_row(self.b, self.f, self.c);
        self.hit(
            [0, 0, w, h],
            tr!("Abrir la isla"),
            Action::Island(Do::Toggle),
        );
        let t = self.t;
        let Some(first) = row.left.first().cloned() else {
            if !self.c.glued() {
                self.b.rect(0, 0, w, h, h / 2, t.soft(0.55))
            }
            return;
        };
        let y = (h - MARK) / 2;
        let alone = row.right.is_empty();
        let tail = !first.detail.is_empty() || first.beats;
        // Algo sin nada más que decir, solo, va en el medio.
        let left = if alone && !tail && !row.title {
            (w - MARK) / 2
        } else {
            PAD
        };
        self.mark(&first, [left, y, MARK]);
        let ink = |p: &Self, a: &Alive| match a.color {
            Some(_) => p.tint(a.color),
            None => t.fg,
        };
        let beat = |x: i32| [x, (h - 14) / 2, BEATS, 14];
        if alone {
            let color = ink(self, &first);
            if first.beats {
                self.out.beat = Some((beat(w - PAD - 1 - BEATS), color))
            } else {
                self.figure(&first.detail, [0, 0, w - PAD - 3, h], color)
            }
            if row.title {
                let x = PAD + MARK + 9;
                let room =
                    w - x - PAD - row.side.min(if first.beats { BEATS } else { row.side }) - 8;
                self.b
                    .fine(&first.title, [x, 0, room, h], 12, t.fg, false, Lean::Left)
            }
            return;
        }
        if first.beats {
            self.out.beat = Some((beat(PAD + MARK + 6), ink(self, &first)))
        }
        let Some(second) = row.right.first().cloned() else {
            return;
        };
        let mut x = w - PAD;
        if row.more > 0 {
            x -= 20;
            self.b.rect(x, (h - 18) / 2, 20, 18, 9, t.soft(0.16));
            let text = format!("+{}", row.more);
            self.b
                .fine(&text, [x, 0, 20, h], 10, t.fg, false, Lean::Middle);
            x -= 4
        }
        // La música guarda la tapa para el lado izquierdo: acá alcanza con sus barras.
        if second.beats {
            self.out.beat = Some((beat(x - BEATS), ink(self, &second)));
            return;
        }
        x -= MARK;
        self.mark(&second, [x, y, MARK]);
        if row.detail {
            let color = ink(self, &second);
            self.figure(&second.detail, [0, 0, x - 6, h], color)
        }
    }
    /// Un número chico contra la derecha, con las cifras del mismo ancho.
    fn figure(&self, s: &str, [x, y, w, h]: [i32; 4], color: u32) {
        let wide = self.b.breadth(&crate::draw::steady(s), 12, false);
        self.b.fine(
            s,
            [x + w - wide, y, wide + 1, h],
            12,
            color,
            false,
            Lean::Left,
        )
    }
    /// Al acercar el puntero: lo más importante, un poco más contado y con qué hacer.
    pub fn peek(&mut self, [w, h]: [i32; 2]) {
        self.hit(
            [0, 0, w, h],
            tr!("Abrir la isla"),
            Action::Island(Do::Toggle),
        );
        let Some(a) = self.f.alive(self.c).into_iter().next() else {
            return self.idle([w, h]);
        };
        let t = self.t;
        let side = 52;
        let top = (h - side) / 2;
        let mut right = w - 16;
        match a.key {
            "music" => {
                if let Some(s) = self.f.song.clone() {
                    right = self.transport([right, h / 2], &s, 32, false)
                }
            }
            "timer" => {
                let go = self.f.dial.as_ref().is_some_and(|d| d.running);
                let icon = if go { "\u{e769}" } else { "\u{e768}" };
                let name = if go { tr!("Pausar") } else { tr!("Seguir") };
                let y = h / 2 - 17;
                let stop = Action::Short(short::Do::Stop);
                let turn = Action::Short(short::Do::Go);
                self.round(
                    [right - 34, y, 34, 34],
                    ("\u{e711}", 11),
                    tr!("Quitar"),
                    stop,
                    Fill::Soft,
                );
                self.round([right - 74, y, 34, 34], (icon, 14), name, turn, Fill::Soft);
                right -= 80
            }
            "agenda" => {
                let link = self.f.next.iter().find(|h| h.title == a.title);
                if let Some(link) = link.map(|h| h.link.clone()).filter(|l| !l.is_empty()) {
                    let wide = self.chip_width(tr!("Unirse"));
                    let area = [right - wide, h / 2 - 17, wide, 34];
                    let what = Action::Island(Do::Join(link));
                    self.chip(area, tr!("Unirse"), tr!("Unirse"), what, Fill::Full);
                    right -= wide + 8
                }
            }
            _ => {
                if let Some(act) = a.act.clone() {
                    self.hit([16, top, right - 16, side], &a.title, act);
                }
            }
        }
        match &a.mark {
            Mark::Cover(cover) => {
                self.out.hero = Some(Hero {
                    area: [16, top, side, side],
                    r: 11,
                    cover: cover.clone(),
                })
            }
            Mark::Glyph(g) => {
                let color = self.tint(a.color);
                self.badge([16, top, side], 15, g, color)
            }
            _ => self.mark(&a, [16 + 4, top + 4, side - 8]),
        }
        let (x, wide) = (82, right - 82 - 8);
        let (detail, big) = match a.key {
            "timer" => (a.title.clone(), a.detail.clone()),
            "agenda" => {
                let e = self.f.next.iter().find(|h| h.title == a.title);
                let when = e.map_or_else(String::new, |h| until(h.start - self.f.now));
                (when, a.title.clone())
            }
            _ => (a.detail.clone(), a.title.clone()),
        };
        if a.key == "timer" {
            self.b
                .fine(&big, [x, h / 2 - 25, wide, 32], 26, t.fg, true, Lean::Left);
            self.note(&detail, [x, h / 2 + 8, wide, 16], 12);
            return;
        }
        if detail.is_empty() {
            return self.semi(&big, [x, 0, wide, h], 14, t.fg);
        }
        self.semi(&big, [x, h / 2 - 20, wide, 20], 14, t.fg);
        self.note(&detail, [x, h / 2 + 1, wide, 18], 12)
    }
    /// Sin nada vivo se asoma la hora, y lo que sigue.
    fn idle(&mut self, [_, h]: [i32; 2]) {
        let (f, t) = (self.f, self.t);
        let size = if f.clock.len() > 5 { 28 } else { 38 };
        let wide = self.b.breadth(&f.clock, size, true);
        self.b
            .fine(&f.clock, [22, 0, wide + 2, h], size, t.fg, true, Lean::Left);
        let x = 22 + wide + 20;
        self.b.rect(x - 11, h / 2 - 16, 1, 32, 0, t.soft(0.16));
        let room = PEEK[0] - x - 18;
        self.semi(&f.day, [x, h / 2 - 19, room, 18], 13, t.fg);
        let next = f.next.iter().find(|e| !e.whole && e.start > f.now);
        let more = match (next, &f.sky) {
            (Some(e), _) => format!("{} · {}", e.title, until(e.start - f.now)),
            (None, Some(s)) => format!("{} · {}", s.place, f.degrees(s.now.temp)),
            _ => tr!("Todo tranquilo").into(),
        };
        self.note(&more, [x, h / 2 + 1, room, 17], 12)
    }
    /// Anterior, tocar y siguiente, contra la derecha y centrados en `y`. Devuelve dónde empiezan.
    pub fn transport(
        &mut self,
        [right, y]: [i32; 2],
        s: &media::Session,
        side: i32,
        big: bool,
    ) -> i32 {
        use media::Order;
        let id = || s.id.clone();
        let go = if s.playing { s.can.pause } else { s.can.play };
        let (icon, name) = match s.playing {
            true => ("\u{e769}", tr!("Pausar")),
            false => ("\u{e768}", tr!("Reproducir")),
        };
        let main = side + if big { 8 } else { 0 };
        let all = [
            (
                s.can.previous,
                "\u{e892}",
                tr!("Anterior"),
                Order::Previous(id()),
                side,
            ),
            (go, icon, name, Order::Toggle(id()), main),
            (
                s.can.next,
                "\u{e893}",
                tr!("Siguiente"),
                Order::Next(id()),
                side,
            ),
        ];
        let gap = if big { 14 } else { 2 };
        let shown: Vec<_> = all.into_iter().filter(|b| b.0).collect();
        let wide: i32 = shown.iter().map(|b| b.4 + gap).sum::<i32>() - gap.min(0);
        let start = right - (wide - gap).max(0);
        let mut x = start;
        for (_, icon, name, order, side) in shown {
            let first = side == main && big;
            let fill = if first { Fill::Full } else { Fill::None };
            let size = if big { 17 } else { 14 };
            let area = [x, y - side / 2, side, side];
            self.round(area, (icon, size), name, Action::Player(order), fill);
            x += side + gap
        }
        start - 4
    }
    pub fn level(&mut self, [w, h]: [i32; 2], l: Level) {
        let t = self.t;
        let color = if l.off { t.muted } else { t.fg };
        self.b.glyph(l.glyph, [14, 0, 28, h], 17, color);
        let (x, wide) = (52, w - 52 - 56);
        self.b.rect(x, h / 2 - 3, wide, 6, 3, t.soft(0.2));
        let full = wide * i32::from(l.value) / 100;
        if full > 0 {
            self.b.rect(
                x,
                h / 2 - 3,
                full.max(6),
                6,
                3,
                if l.off { t.muted } else { t.accent },
            )
        }
        let text = l.value.to_string();
        self.b
            .fine(&text, [w - 50, 0, 32, h], 14, color, false, Lean::Right)
    }
    pub fn toast(&mut self, [w, h]: [i32; 2], n: &Toast) {
        let (t, news) = (self.t, &n.news);
        let tint = self.tint(news.color);
        let whole = Action::Island(Do::Press(0));
        let name = [&news.from, &news.title, &news.text];
        let name: Vec<_> = name
            .iter()
            .filter(|s| !s.is_empty())
            .map(|s| s.as_str())
            .collect();
        self.hit([0, 0, w, h], &name.join(". "), whole);
        if n.short() {
            match news.color {
                // Una muestra de color: el cuentagotas.
                Some(color) if news.glyph.is_empty() => {
                    self.b.rect(18, h / 2 - 10, 20, 20, 10, solid(color));
                    self.b.outline([18, h / 2 - 10, 20, 20], 10, t.soft(0.4))
                }
                _ => self.b.glyph(news.glyph, [16, 0, 24, h], 16, tint),
            }
            return self.semi(&news.title, [50, 0, w - 66, h], 13, t.fg);
        }
        match (&n.icon, &n.cover) {
            (_, Some(cover)) => {
                self.out.hero = Some(Hero {
                    area: [16, 15, 40, 40],
                    r: 9,
                    cover: cover.clone(),
                })
            }
            (Some(path), _) => self.b.icon(self.cache, path, &news.from, 16, 15, 40),
            _ => self.badge([16, 15, 40], 12, news.glyph, tint),
        }
        let (x, wide) = (70, w - 70 - 48);
        let (top, title, lines, _) = toast_rows(self.b, n);
        if !news.from.is_empty() {
            let from = match n.count {
                0 | 1 => news.from.clone(),
                n => say!("{} · {n} avisos", "{} · {n} notifications", news.from),
            };
            self.note(&from, [x, top, wide, 15], 11)
        }
        self.semi(&news.title, [x, title, wide, 20], 14, t.fg);
        if lines > 0 {
            let area = [x - 2, title + 20, wide + 4, lines * 18 + 2];
            self.b
                .paragraph(news.text.trim(), area, lines, 13, mix(t.muted, t.fg, 0.35))
        }
        let close = Action::Island(Do::Fold);
        self.round(
            [w - 42, 10, 32, 32],
            ("\u{e711}", 9),
            tr!("Sacar"),
            close,
            Fill::None,
        );
        if news.acts.len() < 2 {
            return;
        }
        let n = news.acts.len().min(3) as i32;
        let (gap, left) = (8, 16);
        let own = (w - 2 * left - gap * (n - 1)) / n;
        for (i, (name, _)) in news.acts.iter().take(3).enumerate() {
            let area = [left + i as i32 * (own + gap), h - 46, own, 32];
            let fill = if i == 0 { Fill::Full } else { Fill::Soft };
            self.chip(area, name, name, Action::Island(Do::Press(i)), fill)
        }
    }
}
/// Alto de las cinco barras de la música en este momento, de 0 a 1. Es un dibujo: no escucha nada.
pub fn beats(since: Instant) -> [f32; 5] {
    let t = since.elapsed().as_secs_f32();
    let each = [(2.9, 0.0), (4.1, 1.7), (3.4, 4.0), (4.7, 2.6), (3.1, 5.2)];
    each.map(|(speed, start)| {
        let a = (t * speed + start).sin();
        let b = (t * speed * 1.73 + start * 2.1).sin();
        (0.52 + 0.3 * a + 0.22 * b).clamp(0.16, 1.)
    })
}
