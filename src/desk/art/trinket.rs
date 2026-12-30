//! Cosas sueltas: papelera, teclas de consola, casilleros y adornos.
use super::*;

/// Un cesto de alambre, vacío o con papeles arrugados.
pub fn bin(s: &mut Slab, [x, y, w, h]: [f32; 4], full: f32, skin: &Skin) {
    let mouth = h * 0.17;
    let c = [x + w / 2., y + mouth / 2.];
    let narrow = w * 0.13;
    let floor = y + h;
    s.fill(
        Form::Box([x, floor - h * 0.06, w, h * 0.12], h * 0.06),
        |_, _| thin(BLACK, 0.),
    );
    s.shadow(
        Form::Box([x + narrow, floor - 6., w - narrow * 2., 8.], 4.),
        [0., 2.],
        7.,
        thin(BLACK, 0.45),
    );
    let oval = |s: &mut Slab, cy: f32, rx: f32, ry: f32, wide: f32, col: Color| {
        // Un óvalo es un disco aplastado: se mide en la escala del disco.
        s.fill(
            Form::Box(
                [c[0] - rx - 2., cy - ry - 2., rx * 2. + 4., ry * 2. + 4.],
                0.,
            ),
            |p, _| {
                let q = [(p[0] - c[0]) / rx, (p[1] - cy) / ry];
                let far = q[0].hypot(q[1]);
                let slope =
                    ((q[0] / rx).powi(2) + (q[1] / ry).powi(2)).sqrt().max(1e-4) / far.max(1e-3);
                let d = (far - 1.) / slope;
                let a = if wide > 0. {
                    (0.5 - (d.abs() - wide / 2.) * 1.6).clamp(0., 1.)
                } else {
                    (0.5 - d * 1.6).clamp(0., 1.)
                };
                let up = part(cy + ry, cy - ry, p[1]);
                thin(lit(col, 0.7 + 0.5 * up), a * col[3])
            },
        )
    };
    let metal = rgb(if skin.dark { 0xa3a8b1 } else { 0x8b9099 });
    // El interior, y lo que asoma.
    oval(
        s,
        y + mouth / 2.,
        w / 2.,
        mouth / 2.,
        0.,
        thin(rgb(0x14161a), 0.62),
    );
    let side = [
        [x + 0.5, y + mouth / 2.],
        [x + w - 0.5, y + mouth / 2.],
        [x + w - narrow, floor - h * 0.05],
        [x + narrow, floor - h * 0.05],
    ];
    let wall = Form::Poly(&side, 1.);
    s.fill(wall, |p, _| {
        let u = ((p[0] - x) / w - 0.5).abs() * 2.;
        thin(rgb(0x22252b), 0.4 + 0.25 * u * u)
    });
    if full > 0. {
        let many = (3. + full * 9.) as i32;
        for i in 0..many {
            let layer = i / 4;
            let r = w * (0.135 + hash(i, 3) * 0.05);
            let up = floor - h * 0.14 - layer as f32 * h * 0.21 - hash(i, 5) * h * 0.05;
            let room = w * (0.24 + 0.05 * layer as f32);
            let at = [c[0] + ((i % 4) as f32 / 1.5 - 1.) * room, up];
            crumple(s, at, r, i)
        }
        if full > 0.6 {
            for i in 0..3 {
                let at = [
                    c[0] + (i as f32 - 1.) * w * 0.22,
                    y + mouth * (0.42 - 0.3 * (i % 2) as f32),
                ];
                crumple(s, at, w * 0.15, i + 40)
            }
        }
    }
    // Trama de alambre delante.
    s.fill(wall, |p, _| {
        let v = (p[1] - y) / h;
        let squeeze = 1. - v * narrow * 2. / w;
        let u = (p[0] - c[0]) / (w * squeeze);
        let bend = (1. - (u * 2.).powi(2)).max(0.).sqrt();
        let around = u.clamp(-0.5, 0.5).asin() * 9.5;
        let (a, b) = (around + v * 7., around - v * 7.);
        let near = |t: f32| (t - t.round()).abs();
        let wire = near(a).min(near(b));
        let k = part(0.12, 0.045, wire);
        thin(
            lit(metal, 0.72 + 0.62 * bend - 0.2 * v),
            k * (0.55 + 0.45 * bend),
        )
    });
    let foot = Form::Box(
        [
            x + narrow - 2.,
            floor - h * 0.075,
            w - narrow * 2. + 4.,
            h * 0.075,
        ],
        h * 0.03,
    );
    s.fill(foot, |p, _| {
        let u = (p[0] - x) / w;
        lit(metal, 0.6 + 0.8 * (1. - ((u - 0.36) * 2.4).abs()).max(0.))
    });
    s.bevel(foot, 1., thin(WHITE, 0.5), thin(BLACK, 0.4));
    let rim = (h * 0.035).max(2.4);
    oval(
        s,
        y + mouth / 2. + 0.8,
        w / 2.,
        mouth / 2.,
        rim,
        thin(BLACK, 0.3),
    );
    oval(s, y + mouth / 2., w / 2., mouth / 2., rim, lit(metal, 1.2))
}
/// Un bollo de papel: un disco irregular con pliegues.
fn crumple(s: &mut Slab, c: At, r: f32, seed: i32) {
    let v: Vec<At> = (0..11)
        .map(|i| around(c, r * (0.86 + hash(i, seed) * 0.24), i as f32 / 11.))
        .collect();
    let form = Form::Poly(&v, 0.);
    s.shadow(form, [0., r * 0.12], r * 0.25, thin(BLACK, 0.4));
    let shift = seed as f32 * 5.7;
    s.fill(form, |p, _| {
        let q = [(p[0] - c[0]) / r, (p[1] - c[1]) / r];
        // Facetas: cada celda del ruido mira para un lado.
        let (mut best, mut tone) = (9., 0.);
        for i in 0..9 {
            let at = [hash(i, seed + 7) * 2. - 1., hash(i, seed + 9) * 2. - 1.];
            let d = (q[0] - at[0]).hypot(q[1] - at[1]);
            if d < best {
                best = d;
                tone = hash(i, seed + 11)
            }
        }
        let grain = noise(q[0] * 6. + shift, q[1] * 6.) * 0.08;
        lit(rgb(0xf6f3ea), 0.76 + tone * 0.24 + grain - q[1] * 0.12)
    });
    s.bevel(form, r * 0.12, thin(WHITE, 0.5), thin(BLACK, 0.2))
}

/// Una tecla de consola con su pantallita: el marco de goma y el vidrio encendido.
pub fn tile(s: &mut Slab, area: [f32; 4], r: f32, lamp: Color, down: bool) {
    let form = Form::Box(area, r);
    let [x, y, w, h] = area;
    s.shadow(
        form,
        [0., if down { 0.6 } else { 2. }],
        if down { 1.4 } else { 3.4 },
        thin(BLACK, 0.65),
    );
    s.fill(form, |p, _| {
        lit(rubber(p, rgb(0x1d1f23)), 1.2 - 0.5 * part(y, y + h, p[1]))
    });
    s.bevel(form, 1.6, thin(WHITE, 0.4), thin(BLACK, 0.5));
    let m = (w * 0.07).clamp(2.5, 5.);
    let face = Form::Box([x + m, y + m, w - m * 2., h - m * 2.], r - m * 0.5);
    s.fill(face, |p, _| {
        let v = part(y, y + h, p[1]);
        lit(lamp, 1.12 - 0.42 * v)
    });
    s.sunk(face, [0., 1.], 3., thin(BLACK, 0.35));
    // Lente: una luz curva arriba.
    s.minus(
        face,
        Form::Disc([x + w / 2., y + h * 1.32], w * 1.02),
        |p, _| thin(WHITE, 0.24 * part(y + h * 0.55, y, p[1])),
    );
    if down {
        s.fill(form, |_, _| thin(BLACK, 0.22))
    }
}

/// Un casillero de hábitos: apagado, un hueco; cumplido, una pieza de esmalte.
pub fn peg(s: &mut Slab, area: [f32; 4], on: f32, col: Color, skin: &Skin) {
    let [x, y, w, h] = area;
    let r = w * 0.26;
    let form = Form::Box(area, r);
    let low = if skin.dark {
        rgb(0x15171b)
    } else {
        rgb(0xd7d2c7)
    };
    s.flat(form, low);
    s.sunk(
        form,
        [0., 1.],
        2.6,
        thin(BLACK, if skin.dark { 0.8 } else { 0.4 }),
    );
    s.bevel(
        Form::Box([x - 0.6, y - 0.6, w + 1.2, h + 1.2], r),
        0.8,
        thin(BLACK, 0.3),
        thin(WHITE, if skin.dark { 0.16 } else { 0.8 }),
    );
    if on > 0. {
        let gem = Form::Box([x + 1., y + 0.7, w - 2., h - 2.], r * 0.9);
        s.shadow(gem, [0., 0.8], 1.6, thin(BLACK, 0.45));
        s.fill(gem, |p, _| lit(col, 1.2 - 0.38 * part(y, y + h, p[1])));
        s.bevel(gem, 1.3, thin(WHITE, 0.7), thin(BLACK, 0.3))
    }
}

/// Un corazón, una estrella o una flor de papel, con su borde blanco como una calcomanía.
pub fn sticker(s: &mut Slab, c: At, r: f32, turn: f32, kind: Sticker, col: Color) {
    s.turned(c, turn, |s| match kind {
        Sticker::Heart => {
            let v = heart(c, r);
            puffy(s, &v, c, r, col)
        }
        Sticker::Star => {
            let v: Vec<At> = (0..10)
                .map(|i| around(c, if i % 2 == 0 { r } else { r * 0.52 }, i as f32 / 10.))
                .collect();
            puffy(s, &smooth(&v), c, r, col)
        }
        Sticker::Flower => {
            let many = 5;
            for pass in 0..2 {
                for i in 0..many {
                    let t = i as f32 / many as f32;
                    let at = around(c, r * 0.52, t);
                    if pass == 0 {
                        let edge = Form::Disc(at, r * 0.52);
                        s.shadow(edge, [0., r * 0.08], r * 0.14, thin(BLACK, 0.3));
                        continue;
                    }
                    let leaf = Form::Disc(at, r * 0.45);
                    s.flat(Form::Disc(at, r * 0.52), WHITE);
                    s.fill(leaf, |p, _| {
                        let far = (p[0] - c[0]).hypot(p[1] - c[1]) / r;
                        mix(lit(col, 0.86), mix(col, WHITE, 0.35), part(0.2, 0.95, far))
                    })
                }
            }
            for i in 0..many {
                // Los pétalos se repasan sin el borde: así no se cortan entre ellos.
                let at = around(c, r * 0.52, i as f32 / many as f32);
                s.fill(Form::Disc(at, r * 0.43), |p, _| {
                    let far = (p[0] - c[0]).hypot(p[1] - c[1]) / r;
                    mix(lit(col, 0.86), mix(col, WHITE, 0.35), part(0.2, 0.95, far))
                });
                s.flat(
                    Form::Line(
                        around(c, r * 0.32, i as f32 / 5.),
                        around(c, r * 0.56, i as f32 / 5.),
                        r * 0.03,
                    ),
                    thin(lit(col, 0.7), 0.5),
                )
            }
            let heart = Form::Disc(c, r * 0.24);
            s.shadow(heart, [0., r * 0.04], r * 0.08, thin(BLACK, 0.4));
            s.fill(heart, |p, _| {
                lit(
                    rgb(0xffcf4a),
                    1.14 - 0.3 * part(c[1] - r * 0.24, c[1] + r * 0.24, p[1]),
                )
            });
            for i in 0..7 {
                let at = around(c, r * 0.14, i as f32 / 7.);
                s.flat(Form::Disc(at, r * 0.025), thin(rgb(0xb57a10), 0.7))
            }
        }
    })
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sticker {
    Heart,
    Star,
    Flower,
}
fn heart(c: At, r: f32) -> Vec<At> {
    (0..40)
        .map(|i| {
            let t = i as f32 / 40. * std::f32::consts::TAU;
            let x = 16. * t.sin().powi(3);
            let y = 13. * t.cos() - 5. * (2. * t).cos() - 2. * (3. * t).cos() - (4. * t).cos();
            [c[0] + x / 17. * r, c[1] - (y + 2.) / 17. * r]
        })
        .collect()
}
/// Una calcomanía con volumen: borde blanco, color y un brillo.
fn puffy(s: &mut Slab, v: &[At], c: At, r: f32, col: Color) {
    let edge = Form::Poly(v, r * 0.12);
    s.shadow(edge, [0., r * 0.1], r * 0.18, thin(BLACK, 0.34));
    s.flat(edge, WHITE);
    let form = Form::Poly(v, 0.);
    s.fill(form, |p, _| {
        let up = part(c[1] - r, c[1] + r, p[1]);
        lit(col, 1.14 - 0.3 * up)
    });
    s.bevel(form, r * 0.22, thin(WHITE, 0.45), thin(BLACK, 0.16));
    let shine = Form::Line(
        [c[0] - r * 0.5, c[1] - r * 0.2],
        [c[0] - r * 0.36, c[1] - r * 0.42],
        r * 0.15,
    );
    s.flat(shine, thin(WHITE, 0.75))
}
/// Una hoja o un ramito.
pub fn sprig(s: &mut Slab, from: At, turn: f32, long: f32, col: Color) {
    let to = around(from, long, turn);
    let stem = Form::Cone(from, long * 0.022, to, long * 0.01);
    s.shadow(stem, [0., 1.], 1.6, thin(BLACK, 0.3));
    s.flat(stem, lit(col, 0.72));
    for i in 0..5 {
        let at = around(from, long * (0.24 + i as f32 * 0.17), turn);
        for side in [-1f32, 1.] {
            let t = turn + side * 0.13;
            let size = long * (0.27 - i as f32 * 0.032);
            let tip = around(at, size, t);
            let mid = around(at, size * 0.5, t);
            let half = around([0., 0.], size * 0.23, t + 0.25);
            let v = [
                at,
                [mid[0] + half[0], mid[1] + half[1]],
                tip,
                [mid[0] - half[0], mid[1] - half[1]],
            ];
            let leaf = smooth(&v);
            let form = Form::Poly(&leaf, 0.);
            s.shadow(form, [0., 1.2], 2., thin(BLACK, 0.28));
            s.fill(form, |p, _| {
                lit(
                    col,
                    0.86 + 0.32 * hash(i, side as i32 + 3)
                        - 0.1 * part(at[1] - size, at[1] + size, p[1]),
                )
            });
            s.flat(
                Form::Line(at, around(at, size * 0.86, t), 0.7),
                thin(WHITE, 0.3),
            )
        }
    }
}
