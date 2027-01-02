//! La mascota del asistente: Vel, un robot, y Tul, un gato. Cada una es un títere de resortes: el
//! estado dice adónde va cada parte y los resortes la llevan, así nada salta de una pose a otra.
//!
//! No usa imágenes. Las medidas son en «pasos»: el personaje mide unos 110 de alto y se apoya en el
//! cero. Con el mismo estado y la misma semilla hace siempre lo mismo, y eso permite probarlo.
pub mod cast;
pub mod stage;
use std::f32::consts::TAU;

/// Lo que se puede elegir y cómo se llama.
pub const CHOICES: [(&str, &str); 4] = [
    ("robot", "Vel, el robot"),
    ("cat", "Tul, el gato"),
    ("logo", "El logo"),
    ("icon", "Un icono"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Robot,
    Cat,
}
impl Who {
    /// Según lo que dicen los ajustes. Con el logo o el icono no hay mascota.
    pub fn read(id: &str) -> Option<Self> {
        match id {
            "robot" => Some(Who::Robot),
            "cat" => Some(Who::Cat),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Who::Robot => "Vel",
            Who::Cat => "Tul",
        }
    }
}
/// En qué anda el asistente.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub enum Mood {
    #[default]
    Idle,
    Hello,
    Listen,
    Think,
    /// Está escribiendo la respuesta: mira lo que escribe.
    Write,
    Talk,
    /// Terminó de hacer algo: salta.
    Joy,
    /// Terminó de contestar.
    Glad,
    Fail,
    Sleep,
    /// La tocaron.
    Poke,
}
#[cfg(debug_assertions)]
pub const MOODS: [Mood; 11] = [
    Mood::Idle,
    Mood::Hello,
    Mood::Listen,
    Mood::Think,
    Mood::Write,
    Mood::Talk,
    Mood::Joy,
    Mood::Glad,
    Mood::Fail,
    Mood::Sleep,
    Mood::Poke,
];
/// Un resorte: va adonde le dicen, con su dureza y su freno.
#[derive(Clone, Copy, Debug)]
struct Spring {
    at: f32,
    to: f32,
    speed: f32,
    hard: f32,
    soft: f32,
}
impl Spring {
    fn step(&mut self, dt: f32) {
        self.speed += ((self.to - self.at) * self.hard - self.speed * self.soft) * dt;
        self.at += self.speed * dt
    }
    fn calm(&self) -> bool {
        (self.to - self.at).abs() < 0.004 * self.at.abs().max(1.) && self.speed.abs() < 0.03
    }
}
macro_rules! rig {
    ($($name:ident: $start:expr, $hard:expr, $soft:expr;)*) => {
        /// Las partes que se mueven.
        #[derive(Clone, Debug)]
        struct Rig { $($name: Spring,)* }
        impl Default for Rig {
            fn default() -> Self {
                Self { $($name: Spring { at: $start, to: $start, speed: 0., hard: $hard, soft: $soft },)* }
            }
        }
        impl Rig {
            fn step(&mut self, dt: f32) { $(self.$name.step(dt);)* }
            fn calm(&self) -> bool { $(self.$name.calm())&&* }
            fn arrive(&mut self) { $(self.$name.at = self.$name.to; self.$name.speed = 0.;)* }
        }
    };
}
// Los ojos llegan enseguida, el cuerpo rebota un poco y lo que cuelga llega tarde.
rig! {
    x: 0., 150., 17.;
    y: 0., 150., 17.;
    // Aplastado, o estirado si es negativo.
    squash: 0., 420., 17.;
    tilt: 0., 120., 13.;
    look: 0., 260., 26.;
    lift: 0., 260., 26.;
    open: 1., 900., 52.;
    joy: 0., 420., 36.;
    sad: 0., 160., 24.;
    talk: 0., 900., 50.;
    big: 0., 260., 18.;
    ear: 0., 210., 11.;
    pair: 0., 180., 10.;
    lag: 0., 130., 6.5;
    hang: 0., 150., 8.;
    left: 0., 120., 13.;
    left_up: 0., 120., 13.;
    right: 0., 110., 12.;
    right_up: 0., 110., 12.;
    glow: 0., 90., 16.;
    tail: 0.35, 60., 9.;
    rest: 0., 40., 11.;
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Un número entre 0 y 1 que siempre es el mismo para el mismo `n`.
fn chance(n: f32) -> f32 {
    let s = (n * 127.1 + 311.7).sin() * 43758.547;
    s - s.floor()
}
#[derive(Clone, Debug)]
pub struct Puppet {
    pub who: Who,
    pub mood: Mood,
    /// Volumen de lo que se oye o se dice, de 0 a 1.
    pub level: f32,
    /// Hacia dónde está el puntero, de -1 a 1 en cada eje.
    pub pointer: Option<[f32; 2]>,
    /// Sin esto no respira ni mira alrededor: solo llega a su pose.
    pub alive: bool,
    rig: Rig,
    t: f32,
    since: f32,
    seed: f32,
    /// Mirada: cuándo cambia, y adónde va.
    gaze: (f32, [f32; 2], f32),
    /// Parpadeo: cuándo es el próximo, cuándo fue el último y cuántos van.
    blink: (f32, f32, f32),
    act: (f32, f32),
    /// El salto: en qué parte va, altura y velocidad.
    hop: Option<f32>,
    high: f32,
    speed: f32,
    air: bool,
}
impl Puppet {
    pub fn new(who: Who) -> Self {
        Self {
            who,
            mood: Mood::Idle,
            level: 0.,
            pointer: None,
            alive: true,
            rig: Rig::default(),
            t: 0.,
            since: 0.,
            seed: 1.,
            gaze: (0.6, [0.; 2], 0.),
            blink: (1.4, -9., 0.),
            act: (5., 0.),
            hop: None,
            high: 0.,
            speed: 0.,
            air: false,
        }
    }
    /// Una pose ya alcanzada, para una imagen quieta.
    pub fn posed(who: Who, mood: Mood) -> Self {
        let mut p = Self::new(who);
        p.level = if mood == Mood::Talk { 0.55 } else { 0.3 };
        p.alive = false;
        p.set(mood);
        p.hop = None;
        // Las que tienen un principio se muestran por la mitad.
        p.since = if mood == Mood::Hello { 0.72 } else { 0.8 };
        p.t = 0.9;
        // Dos veces: lo que cuelga depende de dónde quedó el cuerpo.
        for _ in 0..2 {
            p.aim(0.);
            p.rig.arrive()
        }
        p
    }
    pub fn set(&mut self, mood: Mood) {
        if mood == self.mood {
            return;
        }
        self.mood = mood;
        self.since = 0.;
        self.hop = (mood == Mood::Joy && self.alive).then_some(0.);
        if mood == Mood::Poke {
            self.rig.squash.speed += 7.;
            self.rig.lag.speed += 9.
        }
    }
    /// Ya llegó a su pose y no le falta ningún gesto.
    pub fn calm(&self) -> bool {
        !self.air && self.hop.is_none() && self.rig.calm()
    }
    /// Cierra los ojos un instante.
    pub fn wink(&mut self) {
        self.blink.1 = self.t
    }
    pub fn step(&mut self, dt: f32) {
        // Un resorte duro no aguanta pasos largos.
        let mut left = dt.clamp(0., 0.1);
        while left > 1e-6 {
            let d = left.min(1. / 240.);
            self.t += d;
            self.since += d;
            self.aim(d);
            self.rig.step(d);
            left -= d
        }
    }
    /// Adónde tiene que ir cada parte.
    fn aim(&mut self, dt: f32) {
        use Mood::*;
        let (t, m, mood) = (self.t, self.since, self.mood);
        let live = if self.alive { 1. } else { 0. };
        // Respira: el pecho sube, no crece parejo.
        let (slow, deep) = match mood {
            Sleep => (0.55, 0.026),
            _ => (1., 0.012),
        };
        let mut squash = (t * TAU * 0.27 * slow).sin() * deep * live;
        let (mut x, mut y, mut tilt) = (0., 0., 0.);
        let (mut open, mut joy, mut sad, mut talk, mut big) = (1., 0., 0., 0., 0.);
        let (mut ear, mut pair, mut glow, mut tail, mut rest) = (0., 0., 0., 0.35, 0.);
        let (mut left, mut right) = ([0.; 2], [0.; 2]);
        // Mirada: saltos cortos y quietud. Cada tanto vuelve al frente.
        if self.alive && t > self.gaze.0 {
            let n = self.gaze.2 + 1.;
            let (a, b, c) = (
                chance(n + self.seed),
                chance(n * 3. + self.seed),
                chance(n * 7. + self.seed),
            );
            let to = if a < 0.45 {
                [0.; 2]
            } else {
                [(c - 0.5) * 1.3, (b - 0.5) * 0.6]
            };
            self.gaze = (t + mix(1.1, 3.2, b), to, n)
        }
        let [mut look, mut lift] = self.gaze.1;
        if let Some([px, py]) = self.pointer {
            (look, lift) = (px.clamp(-1., 1.), py.clamp(-1., 1.));
            big = 0.06;
            tilt = look * 0.05
        }
        if self.alive && t > self.blink.0 {
            let n = self.blink.2 + 1.;
            let r = chance(n * 5. + self.seed * 2.);
            // A veces son dos seguidos.
            let next = if r < 0.18 { 0.24 } else { mix(2.2, 5.4, r) };
            self.blink = (t + next, t, n)
        }
        if t - self.blink.1 < 0.11 {
            open = 0.
        }
        // Un gesto suelto cada tanto.
        if self.alive && mood == Idle && t > self.act.0 {
            let n = self.act.1 + 1.;
            let r = chance(n * 13. + self.seed);
            self.act = (t + mix(5., 10., chance(n * 11. + self.seed)), n);
            match r {
                r if r < 0.5 => self.rig.ear.speed += 9.,
                r if r < 0.8 => self.rig.pair.speed -= 9.,
                _ => self.rig.squash.speed += 1.6,
            }
            self.rig.lag.speed += 2.4
        }
        match mood {
            Idle => {}
            Hello => {
                let w = (m * TAU * 2.1).sin() * (m * 4.).min(1.);
                (tilt, big, y, ear) = (0.1, 0.08, -2., 0.25);
                joy = if m > 0.25 && m < 1.6 { 1. } else { 0. };
                right = [25. + w * 4., -27. - w.abs() * 2.]
            }
            Listen => {
                big = 0.13;
                tilt = -0.07 + (t * 1.3).sin() * 0.015 * live;
                look *= 0.25;
                lift = -0.12;
                (ear, pair) = (0.5, 0.5);
                squash += self.level * 0.045;
                glow = 0.35 + self.level * 0.65;
                (left, right) = ([5., -9.], [-5., -9.])
            }
            Think => {
                let s = (t * 0.9).sin() * live;
                look = 0.55 + s * 0.14;
                lift = -0.62 + (t * 1.3).cos() * 0.08 * live;
                tilt = 0.1 + s * 0.03;
                x = s * 1.2;
                right = [-16., -17. + (t * 3.).sin() * 1.4 * live];
                (ear, pair, tail) = (-0.15, 0.3, 0.9);
                glow = 0.5 + 0.5 * (t * TAU * 0.8).sin()
            }
            Write => {
                // Recorre el renglón con los ojos y vuelve.
                let p = (t * 0.7).fract();
                look = if p < 0.85 {
                    mix(-0.45, 0.45, p / 0.85)
                } else {
                    -0.45
                };
                lift = 0.5;
                tilt = 0.03;
                let tap = (t * TAU * 2.6).sin() * live;
                (left, right) = ([7., -6. + tap * 2.2], [-7., -6. - tap * 2.2]);
                (ear, pair, tail, glow) = (0.15, 0.15, 0.7, 0.55)
            }
            Talk => {
                let v = self.level;
                talk = v;
                squash -= v * 0.03;
                y = -v * 1.6;
                tilt = (t * 1.7).sin() * 0.05 * live;
                left = [-3. - v * 4., -7. - (t * 2.3).sin() * 5. * live];
                right = [3. + v * 4., -8. + (t * 2.9).sin() * 5. * live];
                (ear, pair, glow) = (v * 0.25, v * 0.25, v)
            }
            Joy => {
                (joy, tail, glow) = (1., 1.2, 1.);
                (left, right) = ([-5., -26.], [5., -26.]);
                (ear, pair) = (0.5, 0.5);
                (look, lift) = (0., -0.15)
            }
            Glad => {
                (joy, tail, glow) = (1., 1., 0.8);
                (ear, pair, lift) = (0.3, 0.3, 0.1);
                y = -1.5;
                (left, right) = ([-2., -5.], [2., -5.])
            }
            Fail => {
                let d = (-m * 2.2).exp() * live;
                sad = 1.;
                x = (m * TAU * 3.2).sin() * 5. * d;
                tilt = -0.07;
                (look, lift) = (-0.2, 0.42);
                squash += 0.035;
                y = 1.;
                (ear, pair, tail) = (-1., -1., 0.06);
                (left, right) = ([5., 5.], [-5., 5.])
            }
            Sleep => {
                (open, rest) = (0., 1.);
                squash += 0.07;
                (look, lift, tilt) = (0., 0.35, 0.07);
                (ear, pair, tail) = (-0.45, -0.4, 0.1);
                (left, right) = ([7., 5.], [-7., 5.])
            }
            Poke => {
                if m < 0.28 {
                    open = 0.
                } else if m < 1.1 {
                    joy = 1.
                }
                (left, right) = ([-5., -6.], [5., -6.])
            }
        }
        // El salto: junta fuerza, se estira en el aire y aplasta al caer.
        if let Some(h) = self.hop {
            let h = h + dt;
            self.hop = Some(h);
            if !self.air {
                let push = match h {
                    h if h < 0.15 => {
                        squash += 0.2;
                        0.
                    }
                    h if h < 1. => 255.,
                    h if h > 1.13 && h < 2. => 165.,
                    _ => 0.,
                };
                if push > 0. {
                    self.air = true;
                    self.speed = push;
                    self.hop = Some(if push > 200. { 1. } else { 2. })
                }
            }
        }
        if self.air {
            self.speed -= 980. * dt;
            self.high += self.speed * dt;
            squash -= (self.speed.abs() / 255.).min(1.) * 0.11;
            if self.high <= 0. {
                self.high = 0.;
                self.air = false;
                self.rig.squash.speed += self.speed.abs() * 0.022;
                self.rig.ear.speed -= 7.;
                self.rig.pair.speed -= 7.;
                self.rig.lag.speed += 3.;
                self.hop = self.hop.filter(|h| *h < 2.).map(|_| 1.)
            }
        }
        let fall = if self.air { -self.speed * 0.02 } else { 0. };
        let r = &mut self.rig;
        // Lo que cuelga persigue la inclinación y el envión del cuerpo.
        r.lag.to = -r.tilt.at * 1.4 - r.x.speed * 0.012 - r.look.at * 0.1;
        r.hang.to = fall.clamp(-5., 5.) + r.squash.at * 30.;
        for (s, v) in [
            (&mut r.x, x),
            (&mut r.y, y),
            (&mut r.squash, squash),
            (&mut r.tilt, tilt),
            (&mut r.look, look),
            (&mut r.lift, lift),
            (&mut r.open, open),
            (&mut r.joy, joy),
            (&mut r.sad, sad),
            (&mut r.talk, talk),
            (&mut r.big, big),
            (&mut r.ear, ear),
            (&mut r.pair, pair),
            (&mut r.left, left[0]),
            (&mut r.left_up, left[1]),
            (&mut r.right, right[0]),
            (&mut r.right_up, right[1]),
            (&mut r.glow, glow),
            (&mut r.tail, tail),
            (&mut r.rest, rest),
        ] {
            s.to = v
        }
    }
}
#[cfg(test)]
mod test {
    use super::*;
    /// Sin movimiento se muestra la pose y nada más: si le faltara algo, pediría cuadros para siempre.
    #[test]
    fn a_pose_is_already_there() {
        for who in [Who::Robot, Who::Cat] {
            for mood in MOODS {
                let p = Puppet::posed(who, mood);
                assert!(p.calm(), "{who:?} {mood:?}")
            }
        }
    }
    /// Nada se dispara ni se queda temblando, por más que cambie de estado a cada rato o que un
    /// cuadro tarde mucho.
    #[test]
    fn springs_stay_in_place() {
        for who in [Who::Robot, Who::Cat] {
            let mut p = Puppet::new(who);
            for n in 0..4000 {
                if n % 7 == 0 {
                    p.set(MOODS[(chance(n as f32) * 11.) as usize % 11]);
                    p.level = chance(n as f32 + 0.5);
                    p.pointer = (n % 3 == 0).then(|| [chance(n as f32) * 9. - 4., -7.])
                }
                p.step([0.016, 0.1, 5., 0.][n % 4]);
                let r = &p.rig;
                let worst = [
                    r.x.at / 20.,
                    r.squash.at,
                    r.tilt.at,
                    r.look.at / 3.,
                    r.open.at / 2.,
                    r.left_up.at / 60.,
                    r.right_up.at / 60.,
                    r.lag.at / 2.,
                    r.hang.at / 30.,
                    p.high / 60.,
                ];
                assert!(
                    worst.iter().all(|v| v.is_finite() && v.abs() < 1.),
                    "{who:?} {:?} {worst:?}",
                    p.mood
                )
            }
        }
    }
    /// Con el movimiento apagado llega a su pose y se queda quieta: no hay nada más que dibujar.
    #[test]
    fn without_motion_it_settles() {
        for mood in MOODS {
            let mut p = Puppet::new(Who::Robot);
            p.alive = false;
            p.set(mood);
            for _ in 0..400 {
                p.step(0.016)
            }
            // Pensar, escribir y saludar se mueven solos: esos piden una pose.
            if !matches!(mood, Mood::Think | Mood::Write | Mood::Hello) {
                assert!(p.calm(), "{mood:?}")
            }
            assert!(Puppet::posed(Who::Cat, mood).calm(), "{mood:?}")
        }
    }
    #[test]
    fn it_jumps_twice_and_lands() {
        let mut p = Puppet::new(Who::Cat);
        p.set(Mood::Joy);
        let (mut jumps, mut before, mut top) = (0, false, 0_f32);
        for _ in 0..200 {
            p.step(0.016);
            jumps += i32::from(p.air && !before);
            before = p.air;
            top = top.max(p.high)
        }
        assert_eq!((jumps, p.high), (2, 0.));
        assert!((25. ..40.).contains(&top), "{top}")
    }
}
