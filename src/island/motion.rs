//! La forma de la isla y cómo llega a otra. Cada medida es un resorte que conserva su velocidad:
//! cambiar de destino a mitad de camino dobla el movimiento en vez de cortarlo.
use std::{
    f32::consts::TAU,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Graphics::Dwm::DwmFlush,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

/// La pantalla terminó un cuadro y la isla se está moviendo.
pub const FRAME: u32 = WM_APP + 40;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub at: f32,
    pub speed: f32,
    pub to: f32,
    /// Segundos de una oscilación entera y cuánto se frena: con 1 llega sin pasarse.
    pace: f32,
    brake: f32,
}
impl Spring {
    pub fn still(at: f32) -> Self {
        Self {
            at,
            to: at,
            speed: 0.,
            pace: 0.4,
            brake: 1.,
        }
    }
    pub fn go(&mut self, to: f32, [pace, brake]: [f32; 2]) {
        (self.to, self.pace, self.brake) = (to, pace.max(0.05), brake.clamp(0.2, 0.999))
    }
    pub fn set(&mut self, at: f32) {
        (self.at, self.to, self.speed) = (at, at, 0.)
    }
    /// La solución exacta del resorte: da lo mismo con un cuadro largo que con diez cortos.
    pub fn tick(&mut self, dt: f32) {
        if !self.moving() {
            return self.set(self.to);
        }
        let own = TAU / self.pace;
        let (away, speed) = (self.at - self.to, self.speed);
        let wave = own * (1. - self.brake * self.brake).sqrt();
        let fade = (-self.brake * own * dt).exp();
        let (sin, cos) = (wave * dt).sin_cos();
        let push = (speed + self.brake * own * away) / wave;
        self.at = self.to + fade * (away * cos + push * sin);
        self.speed =
            fade * (speed * cos - (own * own * away + self.brake * own * speed) / wave * sin)
    }
    /// Menos de un tercio de píxel y casi quieto ya no se nota.
    pub fn moving(&self) -> bool {
        (self.at - self.to).abs() > 0.3 || self.speed.abs() > 6.
    }
}
/// Ancho, alto y radio de abajo, en píxeles. Con el tiempo y el freno de cada cambio.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape {
    pub w: Spring,
    pub h: Spring,
    pub r: Spring,
}
/// Abrir tiene un poco de rebote; cerrar es más corto y llega sin pasarse.
pub const GROW: [f32; 2] = [0.44, 0.74];
pub const SHRINK: [f32; 2] = [0.36, 0.92];
pub const NUDGE: [f32; 2] = [0.32, 0.78];

impl Shape {
    pub fn still([w, h, r]: [f32; 3]) -> Self {
        Self {
            w: Spring::still(w),
            h: Spring::still(h),
            r: Spring::still(r),
        }
    }
    pub fn go(&mut self, [w, h, r]: [f32; 3], feel: [f32; 2]) {
        self.w.go(w, feel);
        // El alto llega apenas después que el ancho: se estira antes de caer.
        self.h.go(h, [feel[0] * 1.08, feel[1]]);
        self.r.go(r, [feel[0], 0.95])
    }
    pub fn set(&mut self, [w, h, r]: [f32; 3]) {
        self.w.set(w);
        self.h.set(h);
        self.r.set(r)
    }
    pub fn tick(&mut self, dt: f32) {
        self.w.tick(dt);
        self.h.tick(dt);
        self.r.tick(dt)
    }
    pub fn moving(&self) -> bool {
        self.w.moving() || self.h.moving() || self.r.moving()
    }
}
/// Esquina de abajo a la derecha, con el centro del arco en `[x, y]`. Con un radio grande la curva
/// empieza más suave que un círculo; en una punta de cápsula es un círculo.
fn corner([x, y]: [f32; 2], r: f32, soft: f32, out: &mut Vec<[f32; 2]>) {
    let power = 2. / (2. + soft);
    let n = (r / 2.5).clamp(6., 18.) as i32;
    for i in 0..=n {
        let (sin, cos) = (TAU / 4. * i as f32 / n as f32).sin_cos();
        out.push([
            x + r * cos.max(0.).powf(power),
            y + r * sin.max(0.).powf(power),
        ])
    }
}
/// Contorno de la isla dentro de su lienzo, con el eje en `x` y el borde de arriba en `top`.
/// `flare` es la curva hacia afuera con la que un notch nace del borde de la pantalla: sin ella es
/// una pieza suelta, redonda de los cuatro lados.
pub fn outline(x: f32, top: f32, [w, h, r]: [f32; 3], flare: f32) -> Vec<[f32; 2]> {
    let (w, h) = (w.max(2.), h.max(0.));
    let half = w / 2.;
    let mut right = vec![];
    let r = r
        .min(half)
        .min(if flare > 0. { h * 0.9 } else { h / 2. })
        .max(0.);
    // En una cápsula las puntas son medios círculos.
    let soft = (1. - r / (h / 2.).max(1.)).clamp(0., 0.6);
    if flare > 0. {
        let s = flare.min(h - r).max(0.);
        // De la pantalla a la pared, girando hacia adentro.
        for i in 0..=8 {
            let (sin, cos) = (TAU / 4. * i as f32 / 8.).sin_cos();
            right.push([half + s - s * sin, s - s * cos])
        }
    } else {
        let mut first = vec![];
        corner([half - r, 0.], r, soft, &mut first);
        first.reverse();
        right.extend(first.iter().map(|p| [p[0], r - p[1]]))
    }
    corner([half - r, h - r], r, soft, &mut right);
    let left = right.iter().rev().map(|p| [x - p[0], top + p[1]]);
    let left: Vec<_> = left.collect();
    right
        .iter()
        .map(|p| [x + p[0], top + p[1]])
        .chain(left)
        .collect()
}
/// Avisa cada cuadro de la pantalla mientras haga falta. Dormido no gasta nada.
pub struct Pace {
    inner: Arc<Inner>,
}
struct Inner {
    on: Mutex<bool>,
    wake: Condvar,
    /// Ya hay un aviso en la cola: no se junta otro.
    asked: AtomicBool,
    end: AtomicBool,
}
impl Pace {
    pub fn new(hwnd: isize) -> Self {
        let inner = Arc::new(Inner {
            on: Mutex::new(false),
            wake: Condvar::new(),
            asked: AtomicBool::new(false),
            end: AtomicBool::new(false),
        });
        let own = inner.clone();
        std::thread::spawn(move || loop {
            {
                let mut on = own.on.lock().unwrap_or_else(|e| e.into_inner());
                while !*on && !own.end.load(Ordering::Relaxed) {
                    on = own.wake.wait(on).unwrap_or_else(|e| e.into_inner())
                }
            }
            if own.end.load(Ordering::Relaxed) {
                return;
            }
            let start = Instant::now();
            unsafe {
                DwmFlush();
            }
            // Sin nada en pantalla vuelve enseguida: se marca un ritmo parecido.
            if start.elapsed() < Duration::from_millis(2) {
                std::thread::sleep(Duration::from_millis(7))
            }
            if !own.asked.swap(true, Ordering::AcqRel) {
                unsafe {
                    PostMessageW(hwnd as _, FRAME, 0, 0);
                }
            }
        });
        Self { inner }
    }
    pub fn run(&self, on: bool) {
        // Un aviso perdido dentro de otro bucle, como al arrastrar, no la deja quieta para siempre.
        self.inner.asked.store(false, Ordering::Release);
        let mut now = self.inner.on.lock().unwrap_or_else(|e| e.into_inner());
        if *now != on {
            *now = on;
            self.inner.wake.notify_one()
        }
    }
    pub fn running(&self) -> bool {
        *self.inner.on.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Se atendió el aviso: puede salir el siguiente.
    pub fn taken(&self) {
        self.inner.asked.store(false, Ordering::Release)
    }
}
impl Drop for Pace {
    fn drop(&mut self) {
        self.inner.end.store(true, Ordering::Relaxed);
        self.inner.wake.notify_one()
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn a_spring_arrives_and_can_turn_around() {
        for feel in [GROW, SHRINK, NUDGE] {
            let mut s = Spring::still(100.);
            s.go(640., feel);
            let (mut most, mut n) = (0f32, 0);
            while s.moving() {
                s.tick(1. / 60.);
                most = most.max(s.at);
                n += 1;
                assert!(n < 90, "{feel:?} no se queda quieto")
            }
            assert!(most < 640. + 540. * 0.08, "{feel:?} se pasa: {most}");
            // Al dar la vuelta no pega un salto: sigue un poco y vuelve.
            let mut s = Spring::still(100.);
            s.go(640., feel);
            for _ in 0..6 {
                s.tick(1. / 60.)
            }
            let (before, speed) = (s.at, s.speed);
            s.go(100., SHRINK);
            s.tick(1. / 240.);
            assert!((s.at - before).abs() < 14. && s.speed < speed && s.speed > 0.);
        }
    }
    #[test]
    fn long_frames_end_in_the_same_place() {
        let mut a = Spring::still(0.);
        a.go(300., GROW);
        let mut b = a;
        for _ in 0..12 {
            a.tick(1. / 120.)
        }
        b.tick(0.1);
        assert!((a.at - b.at).abs() < 0.05 && (a.speed - b.speed).abs() < 1.);
    }
    #[test]
    fn the_shape_is_closed_and_even() {
        for (size, flare) in [
            ([168., 34., 12.], 8.),
            ([640., 360., 32.], 14.),
            ([200., 0., 12.], 8.),
            ([120., 36., 18.], 0.),
            ([640., 360., 30.], 0.),
        ] {
            let all = outline(400., 0., size, flare);
            assert!(all.len() > 20);
            let (low, high) = all
                .iter()
                .fold((f32::MAX, 0f32), |(l, h), p| (l.min(p[1]), h.max(p[1])));
            assert!(
                low >= -0.01 && high <= size[1] + 0.01,
                "{size:?} {low} {high}"
            );
            let wide = size[0] / 2. + flare.min(size[1]);
            assert!(all.iter().all(|p| (p[0] - 400.).abs() <= wide + 0.01));
            for p in &all {
                let twin = [800. - p[0], p[1]];
                let near =
                    |q: &&[f32; 2]| (q[0] - twin[0]).abs() < 0.01 && (q[1] - twin[1]).abs() < 0.01;
                assert!(all.iter().any(|q| near(&q)), "{size:?} {p:?}");
            }
        }
    }
}
