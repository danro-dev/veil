//! Dónde se la ve: arriba de la conversación, en la barra y en la isla. Hay una sola, y todos los
//! lugares la muestran en el mismo instante.
//!
//! Moverla no vuelve a dibujar nada más: de cada lugar se guarda el pedazo de atrás, se lo repone y
//! se la dibuja encima. Con el panel cerrado y nada que contar queda quieta; solo parpadea cada
//! tanto, y dormida ni eso.
use super::{cast, mix, Mood, Puppet, Who};
use crate::{
    bar, brand, cursor,
    draw::{Canvas, Patch},
    motion,
    panel::Page,
    theme::Theme,
    voice::Phase,
    Ui,
};
use std::{cell::RefCell, time::Instant};
use windows_sys::Win32::{Foundation::*, System::SystemInformation::*, UI::WindowsAndMessaging::*};

pub const TIMER: usize = 77;
/// Milisegundos entre cuadros: en movimiento, y cuando solo se la ve en la barra.
const FAST: u32 = 16;
const SLOW: u32 = 33;
const BAR: u32 = 50;
/// Segundos sin que pase nada hasta que se queda quieta con el panel abierto.
const STIR: f32 = 20.;

/// Con qué se muestra el asistente.
#[derive(Clone)]
#[allow(clippy::large_enum_variant)]
enum Face {
    Pet(Puppet),
    Logo,
    Icon,
}
thread_local! {static FACE: RefCell<Face> = const { RefCell::new(Face::Icon) };}

/// La que eligió la persona.
pub fn pick(id: &str, alive: bool) {
    FACE.with_borrow_mut(|f| match (Who::read(id), &mut *f) {
        (Some(who), Face::Pet(p)) if p.who == who => p.alive = alive,
        (Some(who), _) => {
            let mut p = Puppet::new(who);
            p.alive = alive;
            *f = Face::Pet(p)
        }
        (None, _) if id == "logo" => *f = Face::Logo,
        _ => *f = Face::Icon,
    })
}
pub fn who() -> Option<Who> {
    FACE.with_borrow(|f| match f {
        Face::Pet(p) => Some(p.who),
        _ => None,
    })
}
/// Para una imagen: en esa pose y sin esperar a que llegue.
#[cfg(debug_assertions)]
pub fn pose(mood: Mood) {
    FACE.with_borrow_mut(|f| {
        if let Face::Pet(p) = f {
            *p = Puppet::posed(p.who, mood)
        }
    })
}
/// Una muestra para elegirla, apoyada en ese punto.
pub fn sample(b: &Canvas, t: &Theme, id: &str, [x, foot]: [i32; 2], tall: i32) {
    let Some(who) = Who::read(id) else {
        let side = tall / 2;
        let at = [x - side / 2, foot - tall / 2 - side / 2];
        return if id == "logo" {
            brand::logo(b, [at[0], at[1], side], t)
        } else {
            let area = [at[0], at[1], side, side];
            b.glyph(crate::mind::GLYPH, area, side * 3 / 4, t.accent)
        };
    };
    let p = Puppet::posed(who, Mood::Idle);
    cast::paint(b, &p, t, [x as f32, foot as f32 - 2.], tall as f32)
}
#[cfg(debug_assertions)]
pub fn mood() -> Mood {
    FACE.with_borrow(|f| match f {
        Face::Pet(p) => p.mood,
        _ => Mood::Idle,
    })
}
/// El asistente en un lugar chico: la cara de la mascota, el logo o el icono.
pub fn mark(b: &Canvas, t: &Theme, [x, y, side]: [f32; 3], glyph: i32, color: u32, seen: f32) {
    let area = [x as i32, y as i32, side as i32];
    FACE.with_borrow(|f| match f {
        Face::Pet(p) => cast::face(b, p, t, [x + side / 2., y + side / 2.], side, seen),
        Face::Logo => brand::logo(b, area, t),
        Face::Icon => b.glyph(
            crate::mind::GLYPH,
            [area[0], area[1], area[2], area[2]],
            glyph,
            color,
        ),
    })
}
/// Un lugar del panel: de cuerpo entero, parada en un punto, o la cara en un círculo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// El medio de la figura y su alto.
    at: [f32; 3],
    ring: bool,
}
impl Seat {
    /// De cuerpo entero, con los pies en ese punto.
    pub fn whole(x: f32, foot: f32, tall: f32) -> Self {
        Self {
            at: [x, foot - tall / 2., tall],
            ring: false,
        }
    }
    pub fn ring([x, y, side]: [i32; 3]) -> Self {
        let [x, y, side] = [x, y, side].map(|v| v as f32);
        Self {
            at: [x + side / 2., y + side / 2., side],
            ring: true,
        }
    }
    /// Todo lo que puede llegar a tocar: el salto, las manos y las zetas.
    fn area(&self) -> [f32; 4] {
        let [x, y, tall] = self.at;
        let [wide, up, down] = if self.ring {
            [0.72, 0.8, 0.62]
        } else {
            [0.62, 0.9, 0.56]
        };
        [
            x - wide * tall,
            y - up * tall,
            2. * wide * tall,
            (up + down) * tall,
        ]
    }
    fn paint(&self, b: &Canvas, t: &Theme) {
        let [x, y, tall] = self.at;
        FACE.with_borrow(|f| {
            let Face::Pet(p) = f else { return };
            if !self.ring {
                return cast::paint(b, p, t, [x, y + tall / 2.], tall);
            }
            let [l, u, side] = [x - tall / 2., y - tall / 2., tall].map(|v| v.round() as i32);
            b.rect(l, u, side, side, side / 2, t.tile);
            if t.contrast {
                b.stroke([l, u, side, side], side / 2, 1., t.fg)
            }
            cast::face(b, p, t, [x, y + tall * 0.03], tall * 0.86, 1.)
        })
    }
}
/// Lo que el panel sabe de ella: dónde va, dónde está y qué hay atrás.
#[derive(Default)]
pub struct Place {
    seat: Option<Seat>,
    at: Option<Seat>,
    under: Option<Patch>,
}
impl Place {
    /// Va en otro lugar. Con movimiento, llega de a poco.
    pub fn put(&mut self, b: &Canvas, t: &Theme, seat: Seat, motion: bool) {
        self.seat = Some(seat);
        let at = *self.at.get_or_insert(seat);
        let at = if motion { at } else { seat };
        self.at = Some(at);
        let k = b.zoom();
        let [x, y, w, h] = at.area().map(|v| v * k);
        let area = [x.floor(), y.floor(), w.ceil() + 1., h.ceil() + 1.].map(|v| v as i32);
        self.under = Some(b.grab(area));
        at.paint(b, t)
    }
    /// Ya no se muestra: la próxima vez aparece en su lugar.
    pub fn away(&mut self) {
        *self = Self::default()
    }
    /// La trae desde otro punto, en unidades del panel.
    pub fn from(&mut self, at: [f32; 3]) {
        self.at = Some(Seat { at, ring: true })
    }
    /// Un paso hacia su lugar. Devuelve si todavía no llegó.
    fn step(&mut self, dt: f32) -> bool {
        let (Some(to), Some(at)) = (self.seat, &mut self.at) else {
            return false;
        };
        if *at == to {
            return false;
        }
        let k = 1. - (-dt * 11.).exp();
        for i in 0..3 {
            at.at[i] = mix(at.at[i], to.at[i], k)
        }
        let far = (0..3).any(|i| (at.at[i] - to.at[i]).abs() > 0.4);
        // A mitad de camino pasa de la cara al cuerpo entero, o al revés.
        if (at.at[2] - to.at[2]).abs() < (to.at[2] * 0.5).max(16.) {
            at.ring = to.ring
        }
        if !far {
            *at = to
        }
        true
    }
    /// La dibuja de nuevo sin tocar lo demás. Devuelve lo que cambió, en píxeles.
    fn again(&self, b: &Canvas, t: &Theme) -> Option<[i32; 4]> {
        let (at, under) = (self.at?, self.under.as_ref()?);
        b.put(under);
        at.paint(b, t);
        Some(under.area)
    }
    /// El medio de la cara, en unidades del panel.
    fn eyes(&self) -> Option<[f32; 2]> {
        let Seat { at, ring } = self.at?;
        Some([at[0], at[1] - if ring { 0. } else { at[2] * 0.04 }])
    }
}
/// Lo que le pasó últimamente.
pub struct Stage {
    born: Instant,
    /// Cada cuánto se dibuja. Cero: quieta.
    every: u32,
    last: Option<Instant>,
    poked: Option<Instant>,
    opened: Option<Instant>,
    /// Terminó de contestar, si hizo algo y si salió mal.
    ended: Option<(Instant, bool, bool)>,
    busy: bool,
    /// Lo último que pasó, y dónde estaba el puntero.
    stir: Option<Instant>,
    point: [i32; 2],
    /// Cuadros que faltan de un parpadeo en la barra.
    wink: u8,
    turns: u32,
    /// Cuadros dibujados y lo que llevaron.
    #[cfg(debug_assertions)]
    pub drawn: (u32, std::time::Duration),
}
impl Default for Stage {
    fn default() -> Self {
        Self {
            born: Instant::now(),
            every: 0,
            last: None,
            poked: None,
            opened: None,
            ended: None,
            busy: false,
            stir: None,
            point: [0; 2],
            wink: 0,
            turns: 0,
            #[cfg(debug_assertions)]
            drawn: Default::default(),
        }
    }
}
/// La voz que no dice su volumen: sílabas y pausas.
fn murmur(t: f32) -> f32 {
    let v = 0.5 + 0.5 * (t * 17.).sin() * (t * 5.3).sin() + 0.25 * (t * 29.).sin();
    if (t * 1.9).sin() > -0.72 {
        v.clamp(0., 1.)
    } else {
        0.
    }
}
/// De noche duerme, salvo que la estén usando.
fn late(hour: u16) -> bool {
    !(7..23).contains(&hour)
}
impl Ui {
    /// Cambió cuál es, o si puede moverse.
    pub fn pet_pick(&mut self) {
        pick(&self.c.mind.pet, motion::allowed(&self.c));
        self.pet_wake()
    }
    /// Pasó algo: se mueve hasta que no quede nada que contar.
    pub fn pet_wake(&mut self) {
        if who().is_none() {
            return self.pet_every(0);
        }
        self.pet.stir = Some(Instant::now());
        if self.pet.every != FAST {
            self.pet_every(FAST)
        }
    }
    fn pet_every(&mut self, ms: u32) {
        if self.pet.every == ms {
            return;
        }
        // Después de estar quieta, el primer paso es corto.
        if self.pet.every == 0 || self.pet.every > 200 {
            self.pet.last = None
        }
        self.pet.every = ms;
        unsafe {
            if ms == 0 {
                KillTimer(self.dock, TIMER);
            } else {
                SetTimer(self.dock, TIMER, ms, None);
            }
        }
    }
    /// La tocaron.
    pub fn pet_poke(&mut self) {
        self.pet.poked = Some(Instant::now());
        FACE.with_borrow_mut(|f| {
            if let Face::Pet(p) = f {
                // Dos toques seguidos son dos mimos.
                p.set(Mood::Idle)
            }
        });
        self.pet_wake()
    }
    /// Se abrió el panel: viene desde el icono de la barra, si está en esa pantalla.
    pub fn pet_enter(&mut self) {
        self.pet.opened = Some(Instant::now());
        self.panel.talk.pet.away();
        if let (Some((_, [x, y, side])), Some((o, _)), true) = (
            &self.targets.pet,
            self.bar_place(self.top),
            self.c.bar && motion::allowed(&self.c),
        ) {
            let k = self.panel_scale;
            let at = [
                (o.x as f32 + x + side / 2. - self.pos.x as f32) / k,
                (o.y as f32 + y + side / 2. - self.pos.y as f32) / k,
                side / k,
            ];
            // De otra pantalla no viene: aparece en su lugar.
            if at[0].abs() < 2400. && at[1].abs() < 1600. {
                self.panel.talk.pet.from(at)
            }
        }
        self.pet_wake()
    }
    fn pet_mood(&self, open: bool) -> Mood {
        let ago = |i: Option<Instant>| i.map_or(f32::MAX, |i| i.elapsed().as_secs_f32());
        let v = &self.voice.show;
        if v.hearing() {
            return Mood::Listen;
        }
        if v.phase == Phase::Saying {
            return Mood::Talk;
        }
        if self.mind.busy {
            let wrote = self.mind.chat.last().is_some_and(|t| !t.answer.is_empty());
            return if wrote { Mood::Write } else { Mood::Think };
        }
        if ago(self.pet.poked) < 1.3 {
            return Mood::Poke;
        }
        if let Some((at, did, wrong)) = self.pet.ended {
            let ago = at.elapsed().as_secs_f32();
            match () {
                _ if wrong && ago < 12. => return Mood::Fail,
                _ if !wrong && ago < 1.5 => return if did { Mood::Joy } else { Mood::Glad },
                _ => {}
            }
        }
        if open && self.mind.chat.is_empty() && ago(self.pet.opened) < 1.9 {
            return Mood::Hello;
        }
        let hour = unsafe {
            let mut now: SYSTEMTIME = std::mem::zeroed();
            GetLocalTime(&mut now);
            now.wHour
        };
        let used = ago(self.pet.stir);
        let hush = self.silent() || late(hour);
        if hush && (!open || used > 90.) || used > 600. && open {
            return Mood::Sleep;
        }
        Mood::Idle
    }
    /// Un cuadro. Decide también cuándo va el próximo.
    pub fn pet_frame(&mut self) {
        let Some(_) = who() else {
            return self.pet_every(0);
        };
        let now = Instant::now();
        let last = self.pet.last.replace(now);
        let dt = last.map_or(0.016, |l| (now - l).as_secs_f32()).min(0.1);
        let open = self.on_page(Page::Mind);
        // Cuándo terminó de contestar se nota acá, venga de donde venga.
        if std::mem::replace(&mut self.pet.busy, self.mind.busy) && !self.mind.busy {
            if let Some(t) = self.mind.chat.last() {
                self.pet.ended = Some((now, !t.did.is_empty(), t.error.is_some()));
                self.pet.stir = Some(now)
            }
        }
        if self.mind.busy {
            self.pet.ended = None
        }
        let p = cursor();
        let near = open.then(|| self.pet_pointer(p)).flatten();
        if near.is_some() && self.pet.point != [p.x, p.y] {
            self.pet.stir = Some(now)
        }
        self.pet.point = [p.x, p.y];
        let mood = self.pet_mood(open);
        let level = match mood {
            Mood::Talk if self.voice.show.level <= 0. => {
                murmur(self.pet.born.elapsed().as_secs_f32())
            }
            _ => self.voice.show.level,
        };
        let awake = self
            .pet
            .stir
            .map_or(f32::MAX, |s| s.elapsed().as_secs_f32());
        let moving = motion::allowed(&self.c);
        let wink = self.pet.wink;
        let (calm, changed, alive) = FACE.with_borrow_mut(|f| {
            let Face::Pet(p) = f else {
                return (true, false, false);
            };
            let mut changed = p.mood != mood;
            p.set(mood);
            p.level = level;
            p.pointer = near;
            // Mal, o sin nada que hacer, se queda quieta apenas llega a su pose.
            let still = match mood {
                Mood::Idle | Mood::Sleep => !open || awake >= STIR,
                Mood::Fail => p.since > 2.5,
                _ => false,
            };
            p.alive = moving && !still;
            if wink == 8 {
                p.wink()
            }
            if moving {
                p.step(dt)
            } else if changed || !p.calm() {
                // Sin movimiento salta a la pose, también si la apagaron en medio de un gesto.
                *p = Puppet::posed(p.who, mood);
                changed = true
            }
            (p.calm(), changed, p.alive)
        });
        self.pet.wink = wink.saturating_sub(1);
        let mut flying = false;
        if open {
            self.on(false, |ui| {
                flying = ui.panel.talk.pet.step(dt);
                ui.pet_draw(flying)
            })
        }
        if !self.quiet.on() && self.c.bar && (!calm || changed || wink > 0 || alive) {
            self.pet_bar()
        }
        let idle = calm && !flying && self.pet.wink == 0;
        let every = match () {
            _ if !moving && idle => 0,
            _ if flying => FAST,
            _ if open && awake < STIR => {
                // Las poses que se mueven mucho piden más cuadros.
                let quick = matches!(mood, Mood::Hello | Mood::Joy | Mood::Poke | Mood::Talk);
                if quick || awake < 1. {
                    FAST
                } else {
                    SLOW
                }
            }
            _ if alive || !idle => BAR,
            // Quieta: dormida vuelve a mirar la hora cada tanto; despierta, parpadea.
            _ if mood == Mood::Sleep || self.quiet.on() => 60_000,
            _ => {
                self.pet.turns = self.pet.turns.wrapping_add(1);
                self.pet.wink = 8;
                3500 + (super::chance(self.pet.turns as f32) * 5000.) as u32
            }
        };
        self.pet_every(every);
        #[cfg(debug_assertions)]
        {
            self.pet.drawn.0 += 1;
            self.pet.drawn.1 += now.elapsed()
        }
    }
    /// Hacia dónde está el puntero desde sus ojos, si está cerca.
    fn pet_pointer(&mut self, p: POINT) -> Option<[f32; 2]> {
        let mut out = None;
        self.on(false, |ui| {
            if let Some([x, y]) = ui.panel.talk.pet.eyes() {
                let k = ui.panel_scale;
                let dx = (p.x - ui.pos.x) as f32 / k - x;
                let dy = (p.y - ui.pos.y) as f32 / k - y;
                if dx.hypot(dy) < 620. {
                    out = Some([dx / 190., dy / 190.])
                }
            }
        });
        out
    }
    fn pet_draw(&mut self, whole: bool) {
        if self.card.w <= 1 || self.panel.page != Page::Mind {
            return;
        }
        if whole || self.fade.is_some() {
            return self.paint_panel();
        }
        if let Some(part) = self.panel.talk.pet.again(&self.card, &self.t) {
            if self.panel_in.moving() {
                self.present_panel()
            } else {
                let at = [self.pos.x, self.pos.y];
                self.card.present_part(self.popup, at, part, 255)
            }
        }
    }
    /// Solo el icono de la barra principal.
    fn pet_bar(&mut self) {
        let Some((under, at)) = &self.targets.pet else {
            return;
        };
        self.bar.put(under);
        mark(&self.bar, &self.t, *at, 0, 0, 1.);
        let Some((o, _)) = self.bar_place(self.top) else {
            return;
        };
        let m = bar::Metrics::new(&self.c, self.scale);
        crate::present_bar(&self.bar, &m, [self.top, self.fold], o.x, o.y)
    }
}
