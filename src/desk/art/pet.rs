//! La mascota: un gato o un conejo hechos de bolas de pelo. Todo se mide en su alto.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Cat,
    Rabbit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Sit,
    Sleep,
    Walk,
    /// Con auriculares, siguiendo la canción.
    Listen,
    /// Le acaban de hacer un mimo.
    Happy,
}
/// Pelo, panza, manchas y ojos.
#[derive(Clone, Copy)]
pub struct Coat(pub Color, pub Color, pub Color);
pub const COATS: [(&str, &str, [u32; 3]); 5] = [
    ("ginger", "Naranja", [0xf5a855, 0xfff0db, 0xd97a2b]),
    ("grey", "Gris", [0x9aa3b2, 0xeef1f6, 0x6c7586]),
    ("cream", "Crema", [0xf4e3cb, 0xfffaf1, 0xdab98f]),
    ("black", "Negro", [0x3a3d49, 0xf2f2f5, 0x23252e]),
    ("brown", "Marrón", [0xb98a63, 0xf8e9d8, 0x8a5f3e]),
];
pub fn coat(id: &str) -> Coat {
    let c = COATS.iter().find(|c| c.0 == id).unwrap_or(&COATS[0]).2;
    Coat(rgb(c[0]), rgb(c[1]), rgb(c[2]))
}
/// Lo que hace falta para dibujarlo en un instante.
#[derive(Clone, Copy)]
pub struct Look {
    pub kind: Kind,
    pub coat: Coat,
    pub pose: Pose,
    /// Segundos.
    pub t: f32,
    /// Mira hacia la izquierda.
    pub flip: bool,
    pub accent: Color,
}
struct Hand<'a> {
    s: &'a mut Slab,
    at: At,
    k: f32,
    way: f32,
    look: Look,
}
const PINK: u32 = 0xf79aa8;
const INK: u32 = 0x2a2430;
impl Hand<'_> {
    fn p(&self, [x, y]: At) -> At {
        [self.at[0] + x * self.k * self.way, self.at[1] + y * self.k]
    }
    fn egg(&self, a: At, ra: f32, b: At, rb: f32) -> Form<'static> {
        Form::Cone(self.p(a), ra * self.k, self.p(b), rb * self.k)
    }
    /// Una parte con pelo: luz de arriba, borde blando y una sombra corta sobre lo de atrás.
    fn fur(&mut self, form: Form, col: Color, drop: f32) {
        let k = self.k;
        if drop > 0. {
            self.s.shadow(
                form,
                [0., drop * k],
                drop * k * 1.6,
                thin(lit(self.look.coat.2, 0.45), 0.34),
            )
        }
        self.s.fill(form, |p, d| {
            let deep = part(0., -0.13 * k, d);
            let tuft = (noise(p[0] / k * 34., p[1] / k * 16.) - 0.5) * 0.07;
            lit(col, 0.88 + 0.12 * deep + tuft)
        });
        self.s.bevel(
            form,
            0.1 * k,
            thin(WHITE, 0.34),
            thin(lit(self.look.coat.2, 0.55), 0.3),
        )
    }
    fn dot(&mut self, at: At, r: f32, col: Color) {
        let form = Form::Disc(self.p(at), r * self.k);
        self.s.flat(form, col)
    }
    fn line(&mut self, a: At, b: At, wide: f32, col: Color) {
        let form = Form::Line(self.p(a), self.p(b), wide * self.k);
        self.s.flat(form, col)
    }
    /// Una cola: bolas a lo largo de una curva, de la base a la punta.
    fn tail(&mut self, points: &[At; 4], from: f32, to: f32) {
        let (col, tip) = (self.look.coat.0, self.look.coat.2);
        let mut last = points[0];
        for i in 1..=14 {
            let t = i as f32 / 14.;
            let u = 1. - t;
            let at: At = std::array::from_fn(|n| {
                u * u * u * points[0][n]
                    + 3. * u * u * t * points[1][n]
                    + 3. * u * t * t * points[2][n]
                    + t * t * t * points[3][n]
            });
            let r = from + (to - from) * t;
            let form = self.egg(last, r, at, r);
            self.fur(form, if t > 0.76 { tip } else { col }, 0.);
            last = at
        }
    }
    fn ears(&mut self, c: At, r: f32, tilt: f32) {
        let Coat(col, ..) = self.look.coat;
        let pink = mix(rgb(PINK), col, 0.25);
        for side in [-1f32, 1.] {
            if self.look.kind == Kind::Rabbit {
                let root = [c[0] + side * r * 0.42, c[1] - r * 0.78];
                // Una oreja un poco caída: le da cara de curioso.
                let lean = if side > 0. { 0.34 + tilt } else { -0.1 + tilt };
                let tip = [
                    root[0] + lean * r * 0.9,
                    root[1] - r * (1.42 - lean.abs() * 0.4),
                ];
                let ear = self.egg(root, r * 0.2, tip, r * 0.24);
                self.fur(ear, col, 0.012);
                let inner = self.egg(
                    [root[0], root[1] - r * 0.1],
                    r * 0.08,
                    [tip[0], tip[1] + r * 0.02],
                    r * 0.13,
                );
                self.s.flat(inner, thin(pink, 0.85))
            } else {
                let twitch = side * tilt * 0.3;
                let v = [
                    [c[0] + side * r * 1.16, c[1] - r * 0.34],
                    [c[0] + side * r * 1.14 + twitch * r, c[1] - r * 1.5],
                    [c[0] + side * r * 0.24, c[1] - r * 0.94],
                ];
                let outer = v.map(|p| self.p(p));
                self.fur(Form::Poly(&outer, r * 0.09 * self.k), col, 0.012);
                let mid = [
                    (v[0][0] + v[1][0] + v[2][0]) / 3.,
                    (v[0][1] + v[1][1] + v[2][1]) / 3. + r * 0.06,
                ];
                let inner = v.map(|p| {
                    self.p([
                        mid[0] + (p[0] - mid[0]) * 0.56,
                        mid[1] + (p[1] - mid[1]) * 0.6,
                    ])
                });
                self.s
                    .flat(Form::Poly(&inner, r * 0.05 * self.k), thin(pink, 0.9))
            }
        }
    }
    /// La cara. `turn` la corre hacia adonde mira y `shut` cierra los ojos: 0 abiertos, 1 cerrados.
    fn face(&mut self, c: At, r: f32, turn: f32, shut: f32, joy: bool) {
        let Coat(col, pale, dark) = self.look.coat;
        let x = |v: f32| c[0] + (v + turn) * r;
        let y = |v: f32| c[1] + v * r;
        if self.look.kind == Kind::Cat {
            // Rayas en la frente.
            for (dx, long) in [(-0.2, 0.2), (0., 0.3), (0.2, 0.2)] {
                self.line(
                    [x(dx * 0.8), y(-0.86)],
                    [x(dx), y(-0.86 + long)],
                    r * 0.075,
                    thin(dark, 0.75),
                )
            }
        }
        // Hocico claro.
        for side in [-1f32, 1.] {
            let form = self.egg(
                [x(side * 0.1), y(0.36)],
                r * 0.21,
                [x(side * 0.19), y(0.4)],
                r * 0.17,
            );
            self.s.fill(form, |_, d| {
                thin(pale, part(0., -r * 0.05 * 1., d).max(0.35) * 0.95)
            })
        }
        for side in [-1f32, 1.] {
            let blush = Form::Disc(self.p([x(side * 0.78), y(0.36)]), r * 0.2 * self.k);
            self.s.shadow(
                blush,
                [0., 0.],
                r * 0.16 * self.k,
                thin(rgb(0xff8fa0), 0.42),
            )
        }
        let ink = rgb(if light(col) < 0.35 { 0x101015 } else { INK });
        for side in [-1f32, 1.] {
            let (ex, ey) = (x(side * 0.5), y(0.06));
            if joy || shut > 0.7 {
                // Contento, el arco va para arriba; dormido, para abajo.
                let up = if joy { -1. } else { 1. };
                let line = if light(col) < 0.35 { pale } else { ink };
                let mut last = [ex - r * 0.17, ey - up * r * 0.02];
                for i in 1..=6 {
                    let t = i as f32 / 6.;
                    let bow = (t * std::f32::consts::PI).sin() * r * 0.13 * up;
                    let at = [ex - r * 0.17 + r * 0.34 * t, ey - up * r * 0.02 + bow];
                    self.line(last, at, r * 0.075, line);
                    last = at
                }
                continue;
            }
            let tall = 0.1 * (1. - shut);
            let eye = |s: &Self, grow: f32| {
                let r1 = (0.17 + grow) * r * s.k * (1. - shut * 0.5);
                Form::Cone(s.p([ex, ey - tall * r]), r1, s.p([ex, ey + tall * r]), r1)
            };
            if light(col) < 0.35 {
                let rim = eye(self, 0.05);
                self.s.flat(rim, rgb(0xf6c948))
            }
            let form = eye(self, 0.);
            let k = self.k;
            let (top, low) = (
                self.p([0., ey - 0.26 * r])[1],
                self.p([0., ey + 0.26 * r])[1],
            );
            self.s.fill(form, |p, _| {
                mix(ink, rgb(0x6a4a3a), part(top, low, p[1]) * 0.6)
            });
            let _ = k;
            if shut < 0.3 {
                self.dot([ex - r * 0.055 * self.way, ey - r * 0.12], r * 0.068, WHITE);
                self.dot(
                    [ex + r * 0.06 * self.way, ey + r * 0.1],
                    r * 0.033,
                    thin(WHITE, 0.85),
                )
            }
        }
        // Nariz y boca.
        let nose = [[x(-0.09), y(0.25)], [x(0.09), y(0.25)], [x(0.), y(0.345)]].map(|p| self.p(p));
        self.s
            .flat(Form::Poly(&nose, r * 0.028 * self.k), rgb(0xf0788c));
        for side in [-1f32, 1.] {
            let mut last = [x(0.), y(0.36)];
            for i in 1..=5 {
                let t = i as f32 / 5.;
                let at = [x(side * 0.17 * t), y(0.4 + 0.075 * (t * 2.6).sin())];
                self.line(last, at, r * 0.036, thin(ink, 0.85));
                last = at
            }
        }
        if self.look.kind == Kind::Rabbit {
            let teeth = [
                [x(-0.055), y(0.45)],
                [x(0.055), y(0.45)],
                [x(0.05), y(0.55)],
                [x(-0.05), y(0.55)],
            ]
            .map(|p| self.p(p));
            self.s.flat(Form::Poly(&teeth, r * 0.012 * self.k), WHITE)
        }
        // Bigotes.
        for side in [-1f32, 1.] {
            for (a, b) in [(0.3, 0.22), (0.4, 0.42), (0.5, 0.6)] {
                self.line(
                    [x(side * 0.52), y(a)],
                    [x(side * 1.14), y(b)],
                    r * 0.018,
                    thin(if light(col) < 0.35 { WHITE } else { ink }, 0.4),
                )
            }
        }
    }
    fn head(&mut self, c: At, r: f32) {
        let form = self.egg(
            [c[0] - r * 0.36, c[1]],
            r * 0.9,
            [c[0] + r * 0.36, c[1]],
            r * 0.9,
        );
        self.fur(form, self.look.coat.0, 0.03)
    }
    fn phones(&mut self, c: At, r: f32) {
        let accent = self.look.accent;
        let mut last = None;
        for i in 0..=12 {
            let a = std::f32::consts::PI * (1. + i as f32 / 12.);
            let at = [
                c[0] + a.cos() * r * 1.22,
                c[1] + a.sin() * r * 1.06 + r * 0.08,
            ];
            if let Some(last) = last {
                let form = Form::Line(self.p(last), self.p(at), r * 0.13 * self.k);
                self.s.flat(form, rgb(0x32353d));
                self.s
                    .bevel(form, r * 0.05 * self.k, thin(WHITE, 0.4), thin(BLACK, 0.3))
            }
            last = Some(at)
        }
        for side in [-1f32, 1.] {
            let form = self.egg(
                [c[0] + side * r * 1.22, c[1] - r * 0.08],
                r * 0.24,
                [c[0] + side * r * 1.22, c[1] + r * 0.24],
                r * 0.24,
            );
            let k = self.k;
            self.s
                .shadow(form, [0., 0.012 * k], 0.03 * k, thin(BLACK, 0.4));
            self.s.flat(form, accent);
            self.s
                .bevel(form, r * 0.12 * k, thin(WHITE, 0.55), thin(BLACK, 0.34))
        }
    }
    fn note(&mut self, at: At, size: f32, a: f32) {
        let col = thin(self.look.accent, a);
        self.dot(at, size * 0.3, col);
        self.line(
            [at[0] + size * 0.24, at[1]],
            [at[0] + size * 0.24, at[1] - size],
            size * 0.13,
            col,
        );
        self.line(
            [at[0] + size * 0.24, at[1] - size],
            [at[0] + size * 0.62, at[1] - size * 0.72],
            size * 0.17,
            col,
        )
    }
}
/// Dibuja la mascota apoyada en `at`, con este alto sin contar las orejas del conejo.
pub fn pet(s: &mut Slab, at: At, k: f32, look: Look) {
    let mut h = Hand {
        s,
        at,
        k,
        way: if look.flip { -1. } else { 1. },
        look,
    };
    let Coat(col, pale, dark) = look.coat;
    let t = look.t;
    let blink = {
        let p = t.rem_euclid(4.3);
        if p < 0.22 {
            (p / 0.22 * std::f32::consts::PI).sin()
        } else {
            0.
        }
    };
    let twitch = if t.rem_euclid(7.1) < 0.3 { 0.22 } else { 0. };
    let wide = if look.pose == Pose::Sleep { 0.44 } else { 0.27 };
    let floor = Form::Line(h.p([-wide, 0.]), h.p([wide, 0.]), 0.07 * k);
    h.s.shadow(floor, [0., 0.01 * k], 0.07 * k, thin(BLACK, 0.4));
    match look.pose {
        Pose::Sit | Pose::Listen | Pose::Happy => {
            let beat = match look.pose {
                Pose::Listen => (t * std::f32::consts::TAU * 1.6).sin(),
                Pose::Happy => (t * std::f32::consts::TAU * 2.2).sin() * 0.6,
                _ => 0.,
            };
            let sway = (t * 1.5).sin();
            if look.kind == Kind::Cat {
                let c = [0.18, -0.08];
                h.tail(
                    &[
                        c,
                        [0.42, -0.02],
                        [0.5, -0.22 - sway * 0.05],
                        [0.4 + sway * 0.07, -0.42],
                    ],
                    0.05,
                    0.045,
                )
            } else {
                let puff = Form::Disc(h.p([0.24, -0.13]), 0.09 * k);
                h.fur(puff, pale, 0.)
            }
            let body = h.egg([0., -0.31], 0.17, [0., -0.19], 0.205);
            h.fur(body, col, 0.);
            let belly = h.egg([0., -0.3], 0.085, [0., -0.17], 0.13);
            h.s.shadow(belly, [0., 0.], 0.04 * k, thin(pale, 0.95));
            for side in [-1f32, 1.] {
                // Patas de atrás a los costados y manitos adelante.
                let back = h.egg([side * 0.17, -0.07], 0.07, [side * 0.22, -0.05], 0.055);
                h.fur(back, col, 0.01);
                let front = h.egg([side * 0.07, -0.2], 0.05, [side * 0.075, -0.045], 0.052);
                h.fur(front, mix(col, pale, 0.25), 0.012);
                for toe in [-0.018, 0.018] {
                    h.line(
                        [side * 0.075 + toe, -0.045],
                        [side * 0.075 + toe, -0.018],
                        0.008,
                        thin(dark, 0.6),
                    )
                }
            }
            let head = [beat * 0.018, -0.62 + beat.abs() * 0.022];
            h.ears(head, 0.235, twitch);
            h.head(head, 0.235);
            let joy = look.pose != Pose::Sit;
            h.face(head, 0.235, 0.02, blink, joy);
            if look.pose == Pose::Listen {
                h.phones(head, 0.235);
                for i in 0..2 {
                    let p = (t * 0.42 + i as f32 * 0.5).fract();
                    let x = if i == 0 { 0.44 } else { -0.5 };
                    let at = [x + (p * 6. + i as f32).sin() * 0.04, -0.62 - p * 0.34];
                    h.note(at, 0.1, (p * std::f32::consts::PI).sin())
                }
            }
            if look.pose == Pose::Happy {
                for i in 0..3 {
                    let p = (t * 0.7 + i as f32 * 0.33).fract();
                    let at = h.p([(i as f32 - 1.) * 0.34, -0.86 - p * 0.2]);
                    let a = (p * std::f32::consts::PI).sin();
                    let v = [
                        [0., 0.5],
                        [-0.5, -0.1],
                        [-0.25, -0.42],
                        [0., -0.2],
                        [0.25, -0.42],
                        [0.5, -0.1],
                    ]
                    .map(|[x, y]: At| [at[0] + x * 0.1 * k, at[1] + y * 0.1 * k]);
                    let v = smooth(&v);
                    h.s.flat(Form::Poly(&v, 0.006 * k), thin(rgb(0xff5d7a), a))
                }
            }
        }
        Pose::Sleep => {
            let breath = (t * 1.6).sin() * 0.008;
            let body = h.egg([0.13, -0.2 - breath], 0.2 + breath, [-0.12, -0.17], 0.165);
            h.fur(body, col, 0.);
            if look.kind == Kind::Cat {
                for (x, y) in [(0.06, -0.385), (0.15, -0.4), (0.24, -0.375)] {
                    h.line(
                        [x, y - breath],
                        [x + 0.03, y + 0.1 - breath],
                        0.028,
                        thin(dark, 0.6),
                    )
                }
            }
            let thigh = h.egg([0.2, -0.13], 0.125, [0.24, -0.1], 0.1);
            h.fur(thigh, col, 0.014);
            if look.kind == Kind::Cat {
                h.tail(
                    &[[0.31, -0.08], [0.4, 0.02], [0.1, 0.], [-0.06, -0.035]],
                    0.05,
                    0.04,
                )
            } else {
                let puff = Form::Disc(h.p([0.35, -0.17]), 0.075 * k);
                h.fur(puff, pale, 0.)
            }
            let paw = h.egg([-0.3, -0.04], 0.045, [-0.18, -0.035], 0.042);
            h.fur(paw, mix(col, pale, 0.3), 0.01);
            let head = [-0.24, -0.2 - breath * 0.4];
            h.ears(head, 0.185, twitch * 0.5);
            h.head(head, 0.185);
            h.face(head, 0.185, -0.04, 1., false);
            for i in 0..3 {
                let p = (t * 0.22 + i as f32 / 3.).fract();
                let size = 0.05 + p * 0.05;
                let at = [-0.3 - p * 0.12 + (p * 5.).sin() * 0.02, -0.46 - p * 0.34];
                let a = (p * std::f32::consts::PI).sin() * 0.85;
                let ink = thin(mix(look.accent, WHITE, 0.35), a);
                let q = |x: f32, y: f32| [at[0] + x * size * look_way(look), at[1] + y * size];
                h.line(q(-0.5, -0.5), q(0.5, -0.5), 0.017, ink);
                h.line(q(0.5, -0.5), q(-0.5, 0.5), 0.017, ink);
                h.line(q(-0.5, 0.5), q(0.5, 0.5), 0.017, ink)
            }
        }
        Pose::Walk => {
            let step = t * std::f32::consts::TAU * 1.35;
            let hop = if look.kind == Kind::Rabbit {
                (step.sin().max(0.)) * 0.1
            } else {
                (step * 2.).sin().abs() * 0.012
            };
            let legs = [(-0.2, 0.), (0.17, 0.5), (-0.13, 0.5), (0.24, 0.)];
            let leg = |h: &mut Hand, i: usize| {
                let (x, phase) = legs[i];
                let a = step + phase * std::f32::consts::TAU;
                let (fore, up) = (a.sin() * 0.075, (a.cos().max(0.)) * 0.05);
                let form = h.egg([x, -0.24 - hop], 0.06, [x + fore, -0.045 - up - hop], 0.046);
                let col = if i < 2 {
                    lit(col, 0.84)
                } else {
                    mix(col, pale, 0.12)
                };
                h.fur(form, col, 0.01)
            };
            leg(&mut h, 0);
            leg(&mut h, 1);
            if look.kind == Kind::Cat {
                let w = (step * 0.5).sin() * 0.05;
                h.tail(
                    &[
                        [-0.26, -0.36 - hop],
                        [-0.46, -0.36],
                        [-0.42 + w, -0.62],
                        [-0.5 + w, -0.76],
                    ],
                    0.045,
                    0.04,
                )
            } else {
                let puff = Form::Disc(h.p([-0.34, -0.36 - hop]), 0.085 * k);
                h.fur(puff, pale, 0.)
            }
            let body = h.egg([-0.17, -0.31 - hop], 0.165, [0.16, -0.33 - hop], 0.15);
            h.fur(body, col, 0.);
            if look.kind == Kind::Cat {
                for x in [-0.2, -0.1, 0.] {
                    h.line(
                        [x, -0.465 - hop],
                        [x + 0.025, -0.36 - hop],
                        0.028,
                        thin(dark, 0.6),
                    )
                }
            }
            leg(&mut h, 2);
            leg(&mut h, 3);
            let head = [0.27, -0.58 - hop + (step * 2.).sin() * 0.008];
            h.ears(head, 0.205, twitch - 0.08);
            h.head(head, 0.205);
            h.face(head, 0.205, 0.17, blink, false)
        }
    }
}
fn look_way(l: Look) -> f32 {
    if l.flip {
        -1.
    } else {
        1.
    }
}
/// Un almohadón para dormir.
pub fn cushion(s: &mut Slab, [x, y, w, h]: [f32; 4], col: Color) {
    let form = Form::Box([x, y, w, h], h * 0.5);
    s.shadow(form, [0., h * 0.14], h * 0.3, thin(BLACK, 0.4));
    s.fill(form, |p, _| {
        let v = part(y, y + h, p[1]);
        lit(cloth(p, col), 1.16 - 0.46 * v)
    });
    s.bevel(form, h * 0.24, thin(WHITE, 0.3), thin(BLACK, 0.26));
    let dip = Form::Box([x + w * 0.14, y + h * 0.04, w * 0.72, h * 0.34], h * 0.17);
    s.shadow(dip, [0., 0.], h * 0.12, thin(BLACK, 0.2));
    let seam = Form::Line(
        [x + h * 0.3, y + h * 0.62],
        [x + w - h * 0.3, y + h * 0.62],
        0.9,
    );
    s.flat(seam, thin(BLACK, 0.22))
}
