//! Las figuras del cielo: sol, luna con su fase, nubes con volumen, gotas, copos y rayo; y el cielo
//! entero, con su paisaje. Sin letras ni ventanas: se pintan una vez y se guardan.
use super::Sky;
use crate::desk::craft::*;

/// Bulto de una nube: centro y radio, con el ancho de la nube como medida.
type Puff = [f32; 3];
const PLUMP: [Puff; 7] = [
    [0.13, 0.47, 0.115],
    [0.27, 0.36, 0.165],
    [0.47, 0.245, 0.225],
    [0.68, 0.315, 0.18],
    [0.85, 0.45, 0.135],
    [0.40, 0.43, 0.17],
    [0.64, 0.45, 0.15],
];
const LONG: [Puff; 8] = [
    [0.08, 0.33, 0.07],
    [0.20, 0.27, 0.1],
    [0.34, 0.2, 0.135],
    [0.52, 0.155, 0.15],
    [0.68, 0.22, 0.12],
    [0.82, 0.27, 0.1],
    [0.93, 0.33, 0.065],
    [0.45, 0.29, 0.11],
];
/// Tonos de una nube: donde le da la luz, el medio y la panza.
#[derive(Clone, Copy)]
pub struct Tones(pub Color, pub Color, pub Color);
fn shape([x, y]: At, puffs: &[Puff]) -> f32 {
    // Unión suave: sin esto se ven los círculos.
    let mut sum = 0f32;
    for [cx, cy, r] in puffs {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r;
        sum += (-d * 34.).exp()
    }
    -(sum.max(1e-12)).ln() / 34.
}
/// Una nube con volumen. `fluff` deshace el borde: 0 es una nube de juguete.
pub fn cloud(s: &mut Slab, [x, y, w]: [f32; 3], long: bool, tones: Tones, fluff: f32) {
    let puffs: &[Puff] = if long { &LONG } else { &PLUMP };
    let base = if long { 0.4 } else { 0.585 };
    let area = Form::Box([x - w * 0.04, y - w * 0.04, w * 1.08, w * 0.72], 0.);
    let far = move |p: At| {
        let q = [(p[0] - x) / w, (p[1] - y) / w];
        let q = if fluff > 0. {
            let n = |a: f32| fog(q[0] * 9. + a, q[1] * 9. - a, 3) - 0.5;
            [q[0] + n(w) * 0.09 * fluff, q[1] + n(w + 50.) * 0.09 * fluff]
        } else {
            q
        };
        // Por abajo es casi plana.
        let flat = q[1] - base;
        let d = shape(q, puffs);
        let k = 0.05;
        let h = (0.5 + 0.5 * (d - flat) / k).clamp(0., 1.);
        (flat + (d - flat) * h + k * h * (1. - h), q)
    };
    let soft = if fluff > 0. { 0.05 * fluff } else { 0. };
    s.fill(area, move |p, _| {
        let (d, q) = far(p);
        let a = if soft > 0. {
            ease(-d / soft)
        } else {
            // El filo se mide en puntos: `d` está en anchos de nube.
            (0.5 - d * w * 1.25).clamp(0., 1.)
        };
        if a <= 0. {
            return thin(BLACK, 0.);
        }
        let (mut sum, mut n) = (1e-4, [0f32; 3]);
        for [cx, cy, r] in puffs {
            let (dx, dy) = ((q[0] - cx) / r, (q[1] - cy) / r);
            let z = 1. - dx * dx - dy * dy;
            if z > -0.4 {
                let z = z.max(0.02).sqrt();
                let k = (z * r * 30.).exp();
                sum += k;
                n = [n[0] + dx * k, n[1] + dy * k, n[2] + z * k]
            }
        }
        let n = n.map(|v| v / sum);
        let l = -n[0] * 0.38 - n[1] * 0.72 + n[2] * 0.5;
        let low = part(base - 0.26, base, q[1]);
        let t = (0.5 + l * 0.52 - low * 0.42).clamp(0., 1.);
        let Tones(up, mid, down) = tones;
        thin(ramp(&[(0., down), (0.52, mid), (0.95, up)], t), a)
    })
}
/// El sol, como una bola encendida. Los rayos ayudan a reconocerlo en chico.
pub fn sun(s: &mut Slab, c: At, r: f32, rays: bool) {
    if rays {
        for i in 0..8 {
            let turn = i as f32 / 8.;
            let long = if r < 6. { 1.72 } else { 1.66 };
            let (a, b) = (around(c, r * 1.36, turn), around(c, r * long, turn));
            s.flat(Form::Line(a, b, (r * 0.24).max(1.1)), rgb(0xffb52e))
        }
    } else {
        s.glow(Form::Disc(c, r), r * 1.1, thin(rgb(0xffc64d), 0.55))
    }
    let body = Form::Disc(c, r);
    s.fill(body, |p, _| {
        let d = [(p[0] - c[0]) / r, (p[1] - c[1]) / r];
        let near = ((d[0] + 0.32).powi(2) + (d[1] + 0.42).powi(2)).sqrt();
        ramp(
            &[
                (0., rgb(0xfff3b0)),
                (0.45, rgb(0xffd84a)),
                (1., rgb(0xffae1f)),
                (1.45, rgb(0xf58a12)),
            ],
            near,
        )
    });
    if r > 9. {
        s.bevel(body, r * 0.16, thin(WHITE, 0.55), thin(rgb(0xd96a00), 0.4))
    }
}
/// Manchas grandes de la luna: centro y tamaño, con el radio como medida.
const SEAS: [[f32; 4]; 8] = [
    [-0.36, -0.36, 0.34, 0.28],
    [0.12, -0.42, 0.22, 0.19],
    [0.34, -0.16, 0.25, 0.22],
    [0.6, -0.3, 0.13, 0.17],
    [0.55, 0.12, 0.18, 0.22],
    [-0.6, 0.02, 0.26, 0.42],
    [-0.2, 0.3, 0.26, 0.17],
    [-0.12, -0.02, 0.2, 0.14],
];
const HOLES: [[f32; 3]; 12] = [
    [-0.12, 0.72, 0.09],
    [-0.3, 0.1, 0.07],
    [-0.58, -0.12, 0.05],
    [0.22, 0.52, 0.08],
    [0.42, 0.62, 0.06],
    [-0.42, 0.62, 0.07],
    [0.05, 0.42, 0.055],
    [0.7, 0.42, 0.06],
    [-0.05, 0.9, 0.05],
    [0.3, 0.8, 0.05],
    [-0.62, 0.42, 0.05],
    [0.02, -0.75, 0.05],
];
/// La luna. `phase` va de 0 (nueva) a 1, con 0,5 en llena. Desde el sur se la ve al revés.
pub fn moon(s: &mut Slab, c: At, r: f32, phase: f32, south: bool) {
    let flip = if south { -1. } else { 1. };
    let a = phase * std::f32::consts::TAU;
    // De dónde viene la luz: nueva, desde atrás; llena, desde quien mira.
    let sun = [a.sin(), -a.cos()];
    let body = Form::Disc(c, r);
    let detail = r > 11.;
    s.fill(body, |p, _| {
        let q = [(p[0] - c[0]) / r * flip, (p[1] - c[1]) / r * flip];
        let z = (1. - q[0] * q[0] - q[1] * q[1]).max(0.).sqrt();
        let mut tone = 0.93;
        let mut bump = 0.;
        if detail {
            let n = fog(q[0] * 5. + 9., q[1] * 5. + 4., 3) - 0.5;
            for [x, y, w, h] in SEAS {
                let d = (((q[0] - x) / w).powi(2) + ((q[1] - y) / h).powi(2)).sqrt();
                tone -= ease(1.25 - d + n * 0.9) * 0.2
            }
            for [x, y, w] in HOLES {
                let d = [(q[0] - x) / w, (q[1] - y) / w];
                let far = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if far < 1.4 {
                    let edge = (1. - (far - 1.).abs() / 0.4).max(0.);
                    bump += d[0] * edge * 0.06 * if far < 1. { -1. } else { 1. };
                    tone += edge * 0.02 - ease(1. - far) * 0.05
                }
            }
            tone = tone.max(0.6) + (fog(q[0] * 14., q[1] * 14., 2) - 0.5) * 0.1
        }
        let l = q[0] * sun[0] + z * sun[1] + bump * sun[0].abs();
        let day = ease(l * 3.4 + 0.12);
        let edge = 0.72 + 0.28 * z;
        let lit_side = lit(rgb(0xfdf4dd), tone * edge);
        let dark = if detail {
            lit(rgb(0x3b4260), tone * (0.5 + 0.3 * z))
        } else {
            rgb(0x59628a)
        };
        mix(dark, lit_side, day)
    });
    if detail {
        s.bevel(body, r * 0.05, thin(WHITE, 0.16), thin(BLACK, 0.3))
    }
}
/// Una luna finita, para los iconos: en chico, una fase cualquiera parece una mancha.
fn crescent(s: &mut Slab, c: At, r: f32) {
    let bite = ([c[0] + r * 0.5, c[1] - r * 0.34], r * 0.8);
    s.fill(Form::Moon((c, r), bite, r * 0.055), |p, d| {
        let up = part(c[1] - r, c[1] + r, p[1]);
        let c = mix(rgb(0xfff3c4), rgb(0xf4bd45), up);
        // El borde de afuera brilla: le da cuerpo.
        mix(c, WHITE, part(-r * 0.3, 0., d) * 0.35)
    })
}
pub fn drop(s: &mut Slab, [x, y]: At, long: f32, wide: f32) {
    let form = Form::Cone([x + long * 0.24, y], wide * 0.16, [x, y + long], wide * 0.5);
    s.down(form, rgb(0x9bd4ff), rgb(0x2f8df5))
}
pub fn flake(s: &mut Slab, c: At, r: f32, dark: bool) {
    let col = rgb(if dark { 0xeaf6ff } else { 0x6fb2ea });
    for i in 0..3 {
        let turn = i as f32 / 6.;
        let ends = (around(c, r, turn), around(c, -r, turn));
        s.flat(Form::Line(ends.0, ends.1, (r * 0.26).max(1.)), col);
        if r > 5. {
            for side in [-1., 1.] {
                let from = around(c, r * 0.55 * side, turn);
                for bend in [-0.125, 0.125] {
                    let to = around(from, r * 0.34 * side, turn + bend);
                    s.flat(Form::Line(from, to, (r * 0.18).max(0.8)), col)
                }
            }
        }
    }
}
pub fn bolt(s: &mut Slab, [x, y]: At, h: f32) {
    let v = [
        [0.56, 0.],
        [0.1, 0.56],
        [0.42, 0.56],
        [0.26, 1.],
        [0.84, 0.38],
        [0.5, 0.38],
        [0.74, 0.],
    ]
    .map(|[a, b]: At| [x + (a - 0.46) * h * 0.74, y + b * h]);
    s.down(Form::Poly(&v, h * 0.02), rgb(0xffe978), rgb(0xffa51c))
}
fn tones(sky: Sky, dark: bool) -> Tones {
    let pick = |a: [u32; 3], b: [u32; 3]| {
        let v = if dark { a } else { b }.map(rgb);
        Tones(v[0], v[1], v[2])
    };
    match sky {
        Sky::Storm => pick(
            [0xc6cede, 0x8793ab, 0x535f78],
            [0xaab5c9, 0x6f7c95, 0x465169],
        ),
        Sky::Rain | Sky::Drizzle => pick(
            [0xf1f5fb, 0xb9c5d8, 0x7c8ba6],
            [0xd3dcea, 0x98a8c1, 0x667694],
        ),
        _ => pick(
            [0xffffff, 0xdce7f6, 0x9fb3d1],
            [0xf4f8ff, 0xbccee8, 0x88a0c5],
        ),
    }
}
/// El icono de un cielo, en un cuadrado. Se reconoce a 16 puntos y se disfruta a 200.
pub fn icon(s: &mut Slab, [x, y, side]: [f32; 3], sky: Sky, night: bool, dark: bool) {
    let u = |v: f32| v * side;
    let at = |a: f32, b: f32| [x + a * side, y + b * side];
    let small = side * 1. < 26.;
    let body = |s: &mut Slab, c: At, r: f32| {
        if night {
            crescent(s, c, r * 1.14)
        } else {
            sun(s, c, r, side < 64.)
        }
    };
    let shade = |s: &mut Slab, area: [f32; 3], t: Tones| {
        if !dark && side > 30. {
            let [cx, cy, w] = area;
            let form = Form::Box([cx + w * 0.1, cy + w * 0.3, w * 0.8, w * 0.28], w * 0.14);
            s.shadow(form, [0., w * 0.05], w * 0.1, thin(rgb(0x4a628c), 0.28))
        }
        cloud(s, area, false, t, 0.)
    };
    let t = tones(sky, dark);
    match sky {
        Sky::Clear if night => crescent(s, at(0.5, 0.5), u(0.42)),
        Sky::Clear => sun(s, at(0.5, 0.5), u(0.27), true),
        Sky::Few => {
            let c = at(if night { 0.62 } else { 0.64 }, 0.36);
            body(s, c, u(if small { 0.2 } else { 0.215 }));
            shade(s, [x + u(0.03), y + u(0.33), u(0.8)], t)
        }
        Sky::Cloudy => {
            let back = Tones(lit(t.0, 0.86), lit(t.1, 0.84), lit(t.2, 0.84));
            cloud(s, [x + u(0.36), y + u(0.12), u(0.6)], false, back, 0.);
            shade(s, [x + u(0.02), y + u(0.27), u(0.86)], t)
        }
        Sky::Fog => {
            cloud(s, [x + u(0.1), y + u(0.08), u(0.78)], false, t, 0.);
            let col = mix(t.1, t.2, 0.45);
            for (i, [a, b]) in [[0.12, 0.8], [0.24, 0.92], [0.08, 0.7]]
                .into_iter()
                .enumerate()
            {
                let top = 0.655 + i as f32 * 0.125;
                let form = Form::Line(at(a, top), at(b, top), u(0.062).max(1.2));
                s.flat(form, thin(col, 1. - i as f32 * 0.2))
            }
        }
        Sky::Drizzle | Sky::Rain => {
            shade(s, [x + u(0.06), y + u(0.05), u(0.86)], t);
            let many: &[At] = if sky == Sky::Drizzle {
                &[[0.34, 0.68], [0.62, 0.72]]
            } else {
                &[[0.24, 0.67], [0.47, 0.73], [0.7, 0.67]]
            };
            for [a, b] in many {
                drop(s, at(*a, *b), u(0.19), u(0.115).max(1.8))
            }
        }
        Sky::Snow => {
            shade(s, [x + u(0.06), y + u(0.03), u(0.86)], t);
            for ([a, b], r) in [
                ([0.26, 0.76], 0.1),
                ([0.52, 0.86], 0.105),
                ([0.76, 0.74], 0.09),
            ] {
                flake(s, at(a, b), u(r).max(1.8), dark)
            }
        }
        Sky::Storm => {
            shade(s, [x + u(0.06), y + u(0.03), u(0.86)], t);
            bolt(s, at(0.49, 0.5), u(0.47));
            drop(s, at(0.2, 0.68), u(0.16), u(0.1).max(1.6));
            drop(s, at(0.76, 0.68), u(0.16), u(0.1).max(1.6))
        }
    }
}

/// Un cielo entero: qué pasa, dónde está el sol y qué luna hay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    pub sky: Sky,
    /// Lo que va del día, de 0 en la salida del sol a 1 en la puesta. De noche, de 1 a 2.
    pub day: f32,
    pub phase: f32,
    pub south: bool,
}
impl Air {
    /// Altura del sol, de -1 a 1.
    pub fn height(&self) -> f32 {
        (self.day * std::f32::consts::PI).sin()
    }
    pub fn night(&self) -> bool {
        self.day > 1.
    }
    fn grey(&self) -> f32 {
        match self.sky {
            Sky::Clear => 0.,
            Sky::Few => 0.08,
            Sky::Cloudy => 0.55,
            Sky::Fog => 0.7,
            Sky::Drizzle => 0.62,
            Sky::Rain => 0.78,
            Sky::Snow => 0.66,
            Sky::Storm => 0.92,
        }
    }
    /// Arriba, en el medio y junto al horizonte.
    pub fn colors(&self) -> [Color; 3] {
        const NIGHT: [u32; 3] = [0x080c22, 0x131d45, 0x2c3b72];
        const DUSK: [u32; 3] = [0x27306e, 0x8a5596, 0xf79a63];
        const GOLD: [u32; 3] = [0x3f78c4, 0x8fb0dc, 0xfbd09a];
        const DAY: [u32; 3] = [0x2169c9, 0x4f9fec, 0xb4dcfa];
        let h = self.height();
        let stops = [(-0.32, NIGHT), (0.02, DUSK), (0.26, GOLD), (0.6, DAY)];
        let grey = self.grey();
        std::array::from_fn(|i| {
            let list = stops.map(|(at, c)| (at, rgb(c[i])));
            let own = ramp(&list, h);
            let dull = ramp(
                &[
                    (-0.3, rgb([0x10141f, 0x1b2130, 0x2c3446][i])),
                    (0.1, rgb([0x3d4458, 0x5a6074, 0x857f8c][i])),
                    (0.5, rgb([0x5f7187, 0x8496aa, 0xb2bfcb][i])),
                ],
                h,
            );
            let dull = if self.sky == Sky::Storm {
                lit(dull, 0.62)
            } else {
                dull
            };
            mix(own, dull, grey)
        })
    }
    /// Dónde va el sol, o la luna de noche, en un cielo de este tamaño.
    pub fn star(&self, w: f32, h: f32) -> At {
        let t = self.day.fract();
        let up = (t * std::f32::consts::PI).sin();
        // Hacia la derecha: a la izquierda van las letras.
        [w * (0.45 + 0.46 * t), h * (0.64 - 0.44 * up)]
    }
}
/// Fondo del cielo: el degradado, las estrellas y el sol o la luna en su lugar.
pub fn heaven(s: &mut Slab, [w, h]: [f32; 2], air: &Air) {
    let [top, mid, low] = air.colors();
    let c = air.star(w, h);
    let height = air.height();
    let grey = air.grey();
    // Cerca del horizonte, la luz se junta del lado del sol.
    let warm = (1. - (height - 0.08).abs() * 3.2).clamp(0., 1.) * (1. - grey);
    s.fill(Form::Box([0., 0., w, h], 0.), |p, _| {
        let col = ramp(&[(0., top), (0.48, mid), (0.86, low)], p[1] / h);
        let d = (((p[0] - c[0]) / w).powi(2) + ((p[1] - c[1]) / h * 0.7).powi(2)).sqrt();
        let near = (1. - d * 1.7).max(0.).powi(2);
        mix(col, rgb(0xffc27a), near * warm * 0.75)
    });
    let dark = part(0.12, -0.25, height) * (1. - grey * 0.96);
    if dark > 0.02 {
        for i in 0..150 {
            let at = [hash(i, 3) * w, hash(i, 7).powf(1.3) * h * 0.72];
            let big = hash(i, 11).powi(6);
            let r = 0.45 + big * 0.75;
            let a = (0.25 + hash(i, 13) * 0.6) * dark;
            if big > 0.45 {
                s.glow(Form::Disc(at, r), r * 5., thin(rgb(0xbcd0ff), a * 0.5))
            }
            s.flat(Form::Disc(at, r), thin(rgb(0xf4f6ff), a))
        }
    }
    let r = (w.min(h) * 0.085).clamp(9., 30.);
    let seen = 1. - part(0.4, 0.75, grey);
    if air.night() {
        s.glow(
            Form::Disc(c, r),
            r * 3.4,
            thin(rgb(0xb7c6ff), 0.3 * (1. - grey)),
        );
        if seen > 0.05 {
            moon(s, c, r, air.phase, air.south)
        }
    } else {
        s.glow(
            Form::Disc(c, r),
            r * 5.,
            thin(rgb(0xffe6ae), 0.55 * (1. - grey * 0.75)),
        );
        if seen > 0.05 {
            let warm = mix(rgb(0xffb057), rgb(0xfff6d8), part(0.05, 0.6, height));
            s.glow(Form::Disc(c, r * 0.9), r * 0.7, thin(warm, 0.9));
            s.fill(Form::Disc(c, r), |p, d| {
                let up = part(c[1] + r, c[1] - r, p[1]);
                mix(warm, WHITE, 0.35 + 0.35 * up + (d / r + 1.) * -0.2)
            })
        }
    }
}
/// Nubes sueltas, para correrlas despacio. Se repiten: la lámina empalma con ella misma.
pub fn clouds(s: &mut Slab, [w, h]: [f32; 2], air: &Air, near: bool) {
    let many = match (air.sky, near) {
        (Sky::Clear, _) => return,
        (Sky::Few, false) => 2,
        (Sky::Few, true) => 1,
        (_, false) => 5,
        (_, true) => 4,
    };
    let [_, mid, low] = air.colors();
    let height = air.height();
    let lift = part(-0.3, 0.45, height);
    let grey = air.grey();
    let warm = (1. - (height - 0.08).abs() * 3.6).clamp(0., 1.) * (1. - grey);
    let bright = mix(rgb(0x6a77a4), WHITE, lift);
    let up = lit(
        mix(bright, mid, grey * 0.45),
        1. - part(0.6, 1., grey) * 0.24,
    );
    let up = mix(up, rgb(0xffc79a), warm * 0.7);
    let down = mix(mix(mid, low, 0.35), rgb(0x7a6a92), warm * 0.4);
    let down = lit(down, 1. - grey * 0.26);
    let mid = mix(up, down, 0.45);
    let a = if near { 0.95 } else { 0.72 };
    let tones = Tones(thin(up, a), thin(mid, a), thin(down, a));
    for i in 0..many {
        let n = i * 5 + i32::from(near) * 40;
        let size = w * (0.34 + hash(n, 1) * 0.26) * if near { 1.25 } else { 0.8 };
        let x = (i as f32 + hash(n, 2) * 0.55) * w / many as f32;
        let y = h * (0.03 + hash(n, 4) * if near { 0.2 } else { 0.32 }) - size * 0.05;
        let long = hash(n, 5) > 0.5;
        for shift in [-w, 0., w] {
            let left = x + shift;
            if left < w && left + size * 1.1 > 0. {
                cloud(s, [left, y, size], long, tones, 1.)
            }
        }
    }
}
/// Montañas, bosque y una cabaña, con el aire del momento.
pub fn land(s: &mut Slab, [w, h]: [f32; 2], air: &Air) {
    let [_, _, low] = air.colors();
    let height = air.height();
    let lift = part(-0.25, 0.5, height);
    let snow = air.sky == Sky::Snow;
    let deep = mix(rgb(0x070b18), rgb(0x1f4a4a), lift);
    let wood = deep;
    let deep = if snow {
        mix(deep, rgb(0xe6eef7), 0.22 + lift * 0.6)
    } else {
        deep
    };
    let unit = h.min(w * 0.8);
    for (i, (base, tall, far)) in [(0.74, 0.17, 0.62), (0.83, 0.11, 0.36), (0.92, 0.065, 0.1)]
        .into_iter()
        .enumerate()
    {
        let seed = i as f32 * 31.7 + 4.;
        let wide = [0.011, 0.014, 0.017][i] * 300. / unit;
        let top = move |x: f32| {
            let v = fog(x * wide + seed, seed, 3);
            // Las de atrás tienen puntas; las de adelante son lomas.
            let v = if i == 0 {
                1. - ((v * 2. - 1.).powi(2) * 2.9 + 0.016).sqrt()
            } else {
                v
            };
            h * base - v * tall * unit
        };
        let col = mix(deep, low, far);
        let foot = mix(col, low, 0.34);
        let white = snow && i > 0;
        s.fill(Form::Box([0., h * 0.45, w, h * 0.55], 0.), move |p, _| {
            let d = p[1] - top(p[0]);
            let a = (d * 1.4 + 0.5).clamp(0., 1.);
            let down = part(h * (base - tall), h * (base + 0.1), p[1]);
            let c = mix(col, foot, down * (1. - i as f32 * 0.4));
            // La nieve junta luz en el filo de la loma.
            let c = if white {
                mix(c, WHITE, part(9., 0., d) * 0.35)
            } else {
                c
            };
            thin(c, a)
        });
        if i == 0 {
            continue;
        }
        let trees = [0, 26, 17][i];
        for n in 0..trees {
            let x = (n as f32 + hash(n, i as i32 + 20) * 0.9) / trees as f32 * w;
            let size = unit * [0., 0.055, 0.115][i] * (0.65 + hash(n, i as i32 + 30) * 0.7);
            // Entre los árboles de adelante queda un claro para la cabaña.
            if i == 2 && (0.6..0.8).contains(&(x / w)) {
                continue;
            }
            let tree = if snow { mix(wood, low, far * 1.5) } else { col };
            pine(s, [x, top(x) + size * 0.12], size, lit(tree, 0.86), snow)
        }
        if i == 2 {
            let x = w * 0.7;
            let wall = if snow { mix(wood, low, 0.2) } else { col };
            cabin(
                s,
                [x, top(x) + unit * 0.012],
                unit * 0.085,
                lit(wall, 0.78),
                1. - lift,
            )
        }
    }
    if air.sky == Sky::Fog {
        for i in 0..3 {
            let y = h * (0.6 + i as f32 * 0.12);
            let form = Form::Box([-20., y, w + 40., h * 0.1], h * 0.05);
            s.shadow(form, [0., 0.], h * 0.09, thin(mix(low, WHITE, 0.2), 0.5))
        }
    }
}
fn pine(s: &mut Slab, [x, y]: At, h: f32, col: Color, snow: bool) {
    let row = |a: f32, b: f32, w: f32| {
        [
            [x, y - h * b],
            [x + h * w, y - h * a],
            [x - h * w, y - h * a],
        ]
    };
    s.flat(
        Form::Box([x - h * 0.035, y - h * 0.2, h * 0.07, h * 0.22], 0.),
        lit(col, 0.8),
    );
    for (a, b, w) in [(0.1, 0.6, 0.27), (0.34, 0.8, 0.21), (0.58, 1., 0.145)] {
        s.flat(Form::Poly(&row(a, b, w), h * 0.012), col);
        if snow {
            let tip = [
                [x, y - h * b],
                [x + h * w * 0.5, y - h * (a + b) / 2.],
                [x - h * w * 0.5, y - h * (a + b) / 2.],
            ];
            s.flat(Form::Poly(&tip, h * 0.01), thin(WHITE, 0.55))
        }
    }
}
fn cabin(s: &mut Slab, [x, y]: At, h: f32, col: Color, dark: f32) {
    let (w, wall) = (h * 1.15, h * 0.52);
    s.flat(
        Form::Box([x + w * 0.2, y - h * 1.02, h * 0.13, h * 0.4], 0.),
        col,
    );
    s.flat(
        Form::Box([x - w / 2., y - wall, w, wall + h * 0.2], 0.),
        col,
    );
    let roof = [
        [x - w * 0.66, y - wall * 0.94],
        [x, y - h * 1.02],
        [x + w * 0.66, y - wall * 0.94],
    ];
    s.flat(Form::Poly(&roof, h * 0.02), lit(col, 0.75));
    let glass = mix(lit(col, 1.5), rgb(0xffcf73), dark);
    for dx in [-0.24, 0.12] {
        let pane = Form::Box([x + w * dx, y - wall * 0.72, w * 0.15, wall * 0.36], 0.5);
        s.glow(pane, h * 0.5, thin(rgb(0xffb347), 0.55 * dark));
        s.flat(pane, glass)
    }
}
