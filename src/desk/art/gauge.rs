//! Lo que mide y lo que se gira: agujas, anillos, pilas y perillas.
use super::*;

/// Vuelta en que arranca la escala de un medidor y cuánto recorre.
pub const SWEEP: [f32; 2] = [0.64, 0.72];
/// Verde, amarillo y rojo según lo cargado que esté.
pub fn heat(v: f32) -> Color {
    ramp(
        &[
            (0.45, rgb(0x34c785)),
            (0.7, rgb(0xf6b92e)),
            (0.92, rgb(0xf0503c)),
        ],
        v,
    )
}
/// Un medidor sin su aguja ni sus letras.
pub fn meter(s: &mut Slab, c: At, r: f32, skin: &Skin) {
    let rim = Form::Disc(c, r);
    s.shadow(rim, [0., r * 0.05], r * 0.1, thin(BLACK, 0.4));
    let metal = rgb(if skin.dark { 0x888d96 } else { 0xcfd2d8 });
    s.fill(rim, |p, _| {
        lit(
            spun(c, p, metal),
            1.16 - 0.5 * part(c[1] - r, c[1] + r, p[1]),
        )
    });
    let ring = Form::Disc(c, r * 0.93);
    s.fill(ring, |p, _| {
        lit(metal, 0.5 + 0.6 * part(c[1] - r, c[1] + r, p[1]))
    });
    let face = Form::Disc(c, r * 0.88);
    let (mid, edge) = if skin.dark {
        (rgb(0x23262c), rgb(0x101215))
    } else {
        (rgb(0xfcfbf7), rgb(0xe2dfd7))
    };
    s.fill(face, |_, d| mix(mid, edge, part(-r * 0.7, 0., d).powi(2)));
    s.sunk(
        face,
        [0., r * 0.05],
        r * 0.17,
        thin(BLACK, if skin.dark { 0.7 } else { 0.36 }),
    );
    let ink = rgb(if skin.dark { 0xe9ebee } else { 0x2a2c31 });
    // La zona de riesgo se ve antes de llegar.
    let [from, sweep] = SWEEP;
    for i in 0..24 {
        let (a, b) = (i as f32 / 24., 1. / 24.);
        let arc = Form::Arc(
            c,
            r * 0.76,
            r * 0.055,
            [(from + a * sweep).rem_euclid(1.), b * sweep],
        );
        let near = heat(a + b);
        s.flat(arc, if a > 0.62 { near } else { thin(ink, 0.2) })
    }
    for i in 0..=10 {
        let turn = from + sweep * i as f32 / 10.;
        let long = if i % 5 == 0 { 0.56 } else { 0.62 };
        let wide = if i % 5 == 0 { 0.032 } else { 0.018 };
        s.flat(
            Form::Line(
                around(c, r * 0.69, turn),
                around(c, r * long, turn),
                r * wide,
            ),
            ink,
        )
    }
}
pub fn needle(s: &mut Slab, c: At, r: f32, value: f32, skin: &Skin) {
    let turn = SWEEP[0] + SWEEP[1] * value.clamp(0., 1.);
    let red = rgb(0xe8432f);
    let form = Form::Cone(
        around(c, -r * 0.16, turn),
        r * 0.036,
        around(c, r * 0.72, turn),
        r * 0.011,
    );
    s.shadow(form, [r * 0.02, r * 0.055], r * 0.04, thin(BLACK, 0.4));
    s.flat(form, red);
    let cap = Form::Disc(c, r * 0.12);
    s.shadow(cap, [0., r * 0.03], r * 0.05, thin(BLACK, 0.5));
    let metal = rgb(if skin.dark { 0x6c7079 } else { 0xc3c6cc });
    s.fill(cap, |p, _| spun(c, p, metal));
    s.bevel(cap, r * 0.03, thin(WHITE, 0.6), thin(BLACK, 0.45))
}

/// Un anillo grueso con cuerpo de tubo, lleno hasta `value`.
pub fn hoop(s: &mut Slab, c: At, r: f32, wide: f32, value: f32, col: Color, skin: &Skin) {
    let track = Form::Ring(c, r, wide);
    s.flat(
        track,
        thin(
            if skin.dark { BLACK } else { rgb(0x8c93a0) },
            if skin.dark { 0.42 } else { 0.24 },
        ),
    );
    s.sunk(
        track,
        [0., wide * 0.12],
        wide * 0.35,
        thin(BLACK, if skin.dark { 0.5 } else { 0.22 }),
    );
    let v = value.clamp(0.012, 1.);
    // La punta tira sombra sobre el comienzo cuando casi cierra la vuelta.
    let arc = Form::Arc(c, r, wide, [0., v.min(0.9999)]);
    s.shadow(arc, [0., wide * 0.12], wide * 0.24, thin(BLACK, 0.3));
    s.fill(arc, |p, _| {
        let far = (p[0] - c[0]).hypot(p[1] - c[1]) - r;
        let across = far / wide * 2.;
        let out = [(p[0] - c[0]) / r, (p[1] - c[1]) / r];
        // Un tubo iluminado desde arriba: el brillo cambia de lado al dar la vuelta.
        let l = -out[1] * across * 0.55 + (1. - across * across).max(0.).sqrt() * 0.5;
        let along = turn_of(c, p) / v.max(0.2);
        let base = mix(lit(col, 0.78), lit(col, 1.08), along);
        let c = lit(base, 0.62 + l * 0.72);
        mix(c, WHITE, (l - 0.72).max(0.) * 1.3)
    });
    let tip = around(c, r, v);
    s.fill(Form::Disc(tip, wide * 0.22), |_, d| {
        thin(WHITE, 0.5 * part(0., -wide * 0.2, d))
    })
}

/// Una pila de vidrio acostada o parada, con la carga adentro. `t` mueve las burbujas.
pub fn cell(s: &mut Slab, [x, y, w, h]: [f32; 4], value: f32, col: Color, stand: bool) {
    let (long, thick) = if stand { (h, w) } else { (w, h) };
    // Se dibuja siempre acostada y se gira si va parada.
    let at = [x + w / 2., y + h / 2.];
    let (left, top) = (at[0] - long / 2., at[1] - thick / 2.);
    let cap = long * 0.055;
    let body = [left, top, long - cap, thick];
    let r = thick * 0.24;
    let paint = |s: &mut Slab| {
        let form = Form::Box(body, r);
        let nub = Form::Box(
            [
                left + long - cap - 2.,
                top + thick * 0.3,
                cap + 2.,
                thick * 0.4,
            ],
            cap * 0.4,
        );
        // Con el cuerpo girado la luz de arriba queda de costado.
        let light = |p: At, y0: f32, y1: f32| {
            if stand {
                part(left, left + long, p[0])
            } else {
                part(y0, y1, p[1])
            }
        };
        let round = |p: At| {
            let v = (p[1] - top) / thick;
            let a = (1. - ((v - 0.27) * 2.6).abs()).max(0.);
            let b = (1. - ((v - 0.93) * 7.).abs()).max(0.) * 0.35;
            0.5 + a * 0.85 + b
        };
        ground(s, form, 4.);
        s.shadow(nub, [0., 2.], 3., thin(BLACK, 0.4));
        s.fill(nub, |p, _| lit(rgb(0xb9bec6), round(p)));
        s.bevel(nub, 1., thin(WHITE, 0.6), thin(BLACK, 0.4));
        // Vidrio: casi transparente, más oscuro en los cantos.
        s.fill(form, |p, d| {
            let edge = part(-thick * 0.22, 0., d);
            thin(
                mix(rgb(0x5a6472), rgb(0x20252c), light(p, top, top + thick)),
                0.5 + 0.28 * edge,
            )
        });
        s.sunk(form, [0., 3.], thick * 0.24, thin(BLACK, 0.45));
        let gap = thick * 0.09;
        let ends = long * 0.075;
        let room = [
            left + ends,
            top + gap,
            long - cap - ends * 2.,
            thick - gap * 2.,
        ];
        let full = room[2] * value.clamp(0.035, 1.);
        let gel = Form::Box([room[0], room[1], full, room[3]], r * 0.7);
        s.glow(gel, thick * 0.2, thin(col, 0.55));
        s.fill(gel, |p, _| {
            let v = (p[1] - top) / thick;
            let u = (p[0] - room[0]) / full.max(1.);
            let c = mix(lit(col, 0.72), lit(col, 1.12), round(p) - 0.3);
            // El frente del líquido se enciende.
            let c = mix(c, lit(mix(col, WHITE, 0.4), 1.05), part(0.9, 1., u) * 0.5);
            thin(lit(c, 1.05 - 0.2 * v), 0.94)
        });
        for i in 0..(full / 7.) as i32 {
            let c = [
                room[0] + 4. + hash(i, 1) * (full - 8.).max(0.),
                room[1] + 3. + hash(i, 2) * (room[3] - 6.),
            ];
            let b = thick * (0.012 + hash(i, 4) * 0.026);
            s.flat(Form::Ring(c, b, 0.7), thin(WHITE, 0.4));
            s.flat(
                Form::Disc([c[0] - b * 0.3, c[1] - b * 0.4], b * 0.3),
                thin(WHITE, 0.6),
            )
        }
        // Tapas de metal en las puntas.
        for (from, wide) in [
            (left, ends * 0.86),
            (left + long - cap - ends * 0.86, ends * 0.86),
        ] {
            let area = Form::Box([from, top, wide, thick], 0.);
            s.fill(form, |p, _| {
                let a = (0.5 - area.far(p) * 1.6).clamp(0., 1.);
                thin(lit(rgb(0xaab0b9), round(p)), a)
            });
            let edge = if from == left { from + wide } else { from };
            s.flat(
                Form::Box([edge - 0.5, top + 1., 1., thick - 2.], 0.),
                thin(BLACK, 0.4),
            )
        }
        // Reflejo largo del vidrio.
        let streak = Form::Box(
            [room[0] - 2., top + thick * 0.13, room[2] + 4., thick * 0.13],
            thick * 0.065,
        );
        s.fill(streak, |p, _| {
            thin(
                WHITE,
                0.5 * part(top + thick * 0.27, top + thick * 0.13, p[1]),
            )
        });
        let low = Form::Box(
            [room[0], top + thick * 0.88, room[2], thick * 0.05],
            thick * 0.025,
        );
        s.flat(low, thin(WHITE, 0.2));
        s.bevel(form, 1.6, thin(WHITE, 0.6), thin(BLACK, 0.3))
    };
    if stand {
        s.turned(at, -0.25, paint)
    } else {
        paint(s)
    }
}
/// El rayo de que está cargando.
pub fn spark(s: &mut Slab, c: At, h: f32, col: Color) {
    let v = [
        [0.12, -0.5],
        [-0.3, 0.08],
        [-0.02, 0.08],
        [-0.14, 0.5],
        [0.3, -0.1],
        [0.03, -0.1],
    ]
    .map(|[x, y]: At| [c[0] + x * h, c[1] + y * h]);
    let form = Form::Poly(&v, h * 0.03);
    s.shadow(form, [0., 1.], h * 0.1, thin(BLACK, 0.5));
    s.flat(form, col)
}

/// Una perilla torneada, con sus estrías y su marca. `turn` es hacia dónde apunta.
pub fn knob(s: &mut Slab, c: At, r: f32, turn: f32, metal: Color, mark: Color) {
    let skirt = Form::Disc(c, r);
    s.shadow(skirt, [0., r * 0.16], r * 0.26, thin(BLACK, 0.5));
    s.shadow(skirt, [0., r * 0.05], r * 0.07, thin(BLACK, 0.5));
    // El costado moleteado: estrías que toman la luz según hacia dónde miran.
    s.fill(skirt, |p, _| {
        let a = turn_of(c, p) - turn;
        let rib = (a * 72. * std::f32::consts::TAU).sin();
        let up = (c[1] - p[1]) / r;
        lit(metal, 0.62 + 0.24 * rib + 0.34 * up)
    });
    s.bevel(skirt, r * 0.05, thin(WHITE, 0.4), thin(BLACK, 0.5));
    let top = Form::Disc(c, r * 0.84);
    s.shadow(top, [0., r * 0.02], r * 0.05, thin(BLACK, 0.6));
    s.fill(top, |p, _| spun(c, p, metal));
    s.bevel(top, r * 0.05, thin(WHITE, 0.75), thin(BLACK, 0.4));
    let dish = Form::Disc(c, r * 0.7);
    s.bevel(dish, r * 0.03, thin(BLACK, 0.16), thin(WHITE, 0.26));
    let line = Form::Line(
        around(c, r * 0.5, turn),
        around(c, r * 0.74, turn),
        r * 0.07,
    );
    s.shadow(line, [0., 0.6], 1.2, thin(BLACK, 0.4));
    s.flat(line, mark);
    s.glow(line, r * 0.16, thin(mark, 0.5))
}
/// Lucecitas alrededor de una perilla: cuántas van encendidas, de 0 a 1.
pub fn lamps(s: &mut Slab, c: At, r: f32, many: i32, value: f32, col: Color, skin: &Skin) {
    let [from, sweep] = SWEEP;
    for i in 0..many {
        let part = i as f32 / (many - 1) as f32;
        let at = around(c, r, from + sweep * part);
        let on = value > 0. && part <= value + 1e-3;
        let dot = Form::Disc(at, r * 0.034);
        if on {
            s.glow(dot, r * 0.12, thin(col, 0.75));
            s.flat(dot, mix(col, WHITE, 0.3))
        } else {
            s.flat(
                dot,
                thin(if skin.dark { BLACK } else { rgb(0x565b65) }, 0.45),
            );
            s.bevel(dot, r * 0.02, thin(BLACK, 0.4), thin(WHITE, 0.35))
        }
    }
}
/// Un temporizador de cocina: el cuerpo esmaltado. El aro numerado va aparte y gira.
pub fn cooker(s: &mut Slab, c: At, r: f32, col: Color) {
    let body = Form::Disc(c, r);
    s.shadow(body, [0., r * 0.1], r * 0.16, thin(BLACK, 0.42));
    s.shadow(body, [0., r * 0.03], r * 0.05, thin(BLACK, 0.4));
    s.fill(body, |p, d| {
        let up = part(c[1] - r, c[1] + r, p[1]);
        let edge = part(-r * 0.16, 0., d);
        lit(col, 1.16 - 0.42 * up - 0.2 * edge)
    });
    s.bevel(body, r * 0.05, thin(WHITE, 0.55), thin(BLACK, 0.35));
    // Brillo de esmalte.
    s.minus(
        Form::Disc(c, r * 0.965),
        Form::Disc([c[0] + r * 0.05, c[1] + r * 0.14], r * 0.98),
        |p, _| thin(WHITE, 0.5 * part(c[1] + r * 0.2, c[1] - r, p[1])),
    )
}
/// La escala que gira y su perilla. `turn` es cuánto falta, en vueltas.
pub fn timer(s: &mut Slab, c: At, r: f32, turn: f32, col: Color) {
    let plate = Form::Disc(c, r);
    s.shadow(plate, [0., r * 0.03], r * 0.08, thin(BLACK, 0.45));
    s.fill(plate, |p, _| {
        let up = part(c[1] - r, c[1] + r, p[1]);
        lit(rgb(0xfbf8f1), 1.02 - 0.1 * up)
    });
    s.bevel(plate, r * 0.03, thin(WHITE, 0.8), thin(BLACK, 0.25));
    // Lo que falta, como un gajo.
    if turn > 0.001 {
        let form = Form::Disc(c, r * 0.96);
        s.fill(form, |p, _| {
            let a = turn_of(c, p);
            thin(col, if a <= turn { 0.24 } else { 0. })
        })
    }
    for i in 0..60 {
        // Los minutos crecen al revés de las agujas: al girarla, el que se elige sube hasta la marca.
        let t = turn - i as f32 / 60.;
        let (long, wide) = if i % 5 == 0 {
            (0.82, 0.02)
        } else {
            (0.88, 0.011)
        };
        let form = Form::Line(around(c, r * 0.94, t), around(c, r * long, t), r * wide);
        s.flat(form, rgb(0x33353a))
    }
}
