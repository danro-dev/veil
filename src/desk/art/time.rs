//! Relojes: de agujas, de paletas, de cristal líquido y de válvulas; la luna y el taco de calendario.
use super::*;

/// Un reloj de agujas sin sus agujas. `c` y `r` son los del cuadrante.
pub fn dial(s: &mut Slab, c: At, r: f32, dark: bool, accent: Color, marks: bool) {
    let rim = Form::Disc(c, r);
    s.shadow(rim, [0., r * 0.05], r * 0.09, thin(BLACK, 0.42));
    // Aro de metal: claro arriba, oscuro abajo, y al revés por dentro.
    let metal = if dark { rgb(0x9a9fa8) } else { rgb(0xd4d7dc) };
    s.fill(rim, |p, _| {
        let up = part(c[1] - r, c[1] + r, p[1]);
        lit(spun(c, p, metal), 1.14 - 0.5 * up)
    });
    let inner = Form::Disc(c, r * 0.945);
    s.fill(inner, |p, _| {
        let up = part(c[1] - r, c[1] + r, p[1]);
        lit(metal, 0.5 + 0.62 * up)
    });
    let face = Form::Disc(c, r * 0.9);
    let (mid, edge) = if dark {
        (rgb(0x2b2e35), rgb(0x15171b))
    } else {
        (rgb(0xfdfcf9), rgb(0xe4e1da))
    };
    s.fill(face, |_, d| mix(mid, edge, part(-r * 0.7, 0., d).powi(2)));
    s.sunk(
        face,
        [0., r * 0.045],
        r * 0.16,
        thin(BLACK, if dark { 0.75 } else { 0.4 }),
    );
    let ink = if dark { rgb(0xeef0f3) } else { rgb(0x24262b) };
    for i in 0..60 {
        let turn = i as f32 / 60.;
        let hour = i % 5 == 0;
        if !hour {
            if r > 38. {
                let ends = (around(c, r * 0.85, turn), around(c, r * 0.815, turn));
                s.flat(Form::Line(ends.0, ends.1, r * 0.009), thin(ink, 0.6))
            }
            continue;
        }
        if !marks && i % 15 != 0 && r > 60. {
            let ends = (around(c, r * 0.85, turn), around(c, r * 0.79, turn));
            s.flat(Form::Line(ends.0, ends.1, r * 0.022), ink);
            continue;
        }
        if !marks {
            continue;
        }
        // Índices aplicados: barras de metal con su propia sombra.
        let long = if i % 15 == 0 { 0.68 } else { 0.725 };
        let wide = if i % 15 == 0 { 0.052 } else { 0.036 };
        let bar = Form::Line(
            around(c, r * 0.83, turn),
            around(c, r * long, turn),
            r * wide,
        );
        s.shadow(bar, [0., r * 0.018], r * 0.022, thin(BLACK, 0.5));
        s.flat(bar, if dark { rgb(0xd9dce1) } else { rgb(0x3a3d44) });
        s.bevel(bar, r * 0.02, thin(WHITE, 0.8), thin(BLACK, 0.4))
    }
    let top = around(c, r * 0.6, 0.);
    if marks && r > 60. {
        s.flat(Form::Disc(top, r * 0.02), thin(accent, 0.9))
    }
}
/// Las tres agujas, cada una con su sombra: el largo de la caída no depende de para dónde apunta.
/// `second` puede faltar.
pub fn hands(
    s: &mut Slab,
    c: At,
    r: f32,
    turns: [f32; 2],
    second: Option<f32>,
    dark: bool,
    accent: Color,
) {
    let steel = if dark { rgb(0xf0f2f5) } else { rgb(0x23252a) };
    for (i, (turn, long, wide)) in [(turns[0], 0.5, 0.062), (turns[1], 0.76, 0.044)]
        .into_iter()
        .enumerate()
    {
        let (tail, tip) = (around(c, -r * 0.12, turn), around(c, r * long, turn));
        let form = Form::Cone(tail, r * wide * 0.62, tip, r * wide * 0.36);
        let drop = r * (0.022 + 0.012 * i as f32);
        s.shadow(form, [drop * 0.35, drop], r * 0.03, thin(BLACK, 0.42));
        s.flat(form, steel);
        // Media aguja recibe la luz y la otra mitad no: así parece plegada.
        let side = around([0., 0.], 1., turn + 0.25);
        let lit_side = -side[1] * 0.94 - side[0] * 0.34;
        s.fill(form, |p, _| {
            let across = (p[0] - c[0]) * side[0] + (p[1] - c[1]) * side[1];
            let k = across.signum() * lit_side;
            if k > 0. {
                thin(WHITE, 0.34 * k)
            } else {
                thin(BLACK, -0.3 * k)
            }
        })
    }
    if let Some(turn) = second {
        let form = Form::Cone(
            around(c, -r * 0.2, turn),
            r * 0.02,
            around(c, r * 0.8, turn),
            r * 0.008,
        );
        let weight = Form::Disc(around(c, -r * 0.18, turn), r * 0.036);
        for f in [form, weight] {
            s.shadow(f, [r * 0.018, r * 0.05], r * 0.028, thin(BLACK, 0.34))
        }
        s.flat(form, accent);
        s.flat(weight, accent)
    }
    let cap = Form::Disc(c, r * 0.052);
    s.shadow(cap, [0., r * 0.02], r * 0.03, thin(BLACK, 0.5));
    s.fill(cap, |p, _| {
        spun(
            c,
            p,
            if second.is_some() {
                lit(accent, 1.05)
            } else {
                rgb(0xc6c9ce)
            },
        )
    });
    s.bevel(cap, r * 0.02, thin(WHITE, 0.7), thin(BLACK, 0.4))
}

/// Segmentos de una cifra de cristal líquido: a, b, c, d, e, f, g.
const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
/// Una cifra de siete segmentos. Los apagados quedan como un fantasma. `10` no enciende ninguno.
pub fn segments(s: &mut Slab, [x, y, w, h]: [f32; 4], digit: usize, ink: Color, ghost: f32) {
    let on = DIGITS.get(digit).copied().unwrap_or(0);
    let t = w * 0.19;
    let (g, half) = (t * 0.1, h / 2.);
    let lean = |p: At| [p[0] + (h - (p[1] - y)) * 0.06 - h * 0.03, p[1]];
    let flat = |cy: f32| {
        let (a, b, k) = (x + t * 0.5 + g, x + w - t * 0.5 - g, t / 2.);
        [
            [a, cy],
            [a + k, cy - k],
            [b - k, cy - k],
            [b, cy],
            [b - k, cy + k],
            [a + k, cy + k],
        ]
        .map(lean)
    };
    let tall = |cx: f32, from: f32| {
        let (a, b, k) = (from + g, from + half - t * 0.5 - g, t / 2.);
        [
            [cx, a],
            [cx + k, a + k],
            [cx + k, b - k],
            [cx, b],
            [cx - k, b - k],
            [cx - k, a + k],
        ]
        .map(lean)
    };
    let (left, right, k) = (x + t / 2., x + w - t / 2., t / 2.);
    let parts = [
        flat(y + k),
        tall(right, y + k),
        tall(right, y + half),
        flat(y + h - k),
        tall(left, y + half),
        tall(left, y + k),
        flat(y + half),
    ];
    for (i, part) in parts.iter().enumerate() {
        let form = Form::Poly(part, 0.);
        if on >> i & 1 == 1 {
            // La tinta flota sobre el fondo del cristal: deja una sombra corrida.
            s.shadow(form, [t * 0.16, t * 0.3], t * 0.3, thin(BLACK, 0.2));
            s.flat(form, ink)
        } else if ghost > 0. {
            s.flat(form, thin(ink, ghost))
        }
    }
}
/// Vidrio de cristal líquido, encendido desde atrás o no.
pub fn lcd(s: &mut Slab, area: [f32; 4], r: f32, lamp: Color) {
    let form = Form::Box(area, r);
    well(s, form, lamp);
    let [x, y, w, h] = area;
    s.fill(form, |p, _| {
        let c = mix(lit(lamp, 1.06), lit(lamp, 0.86), part(y, y + h, p[1]));
        let side = ((p[0] - x) / w - 0.5).abs() * 2.;
        lit(
            c,
            1.03 - 0.09 * side * side + (noise(p[0] * 3.1, p[1] * 3.1) - 0.5) * 0.02,
        )
    });
    s.sunk(form, [0., 2.4], 6., thin(BLACK, 0.4))
}

/// Una paleta entera, con el corte del medio. Va sobre un hueco oscuro.
pub fn flap(s: &mut Slab, area: [f32; 4], c: Color) {
    let [x, y, w, h] = area;
    let r = (w * 0.09).min(7.);
    let form = Form::Box(area, r);
    // Las de atrás asoman por abajo: hay un mazo.
    for i in (1..4).rev() {
        let i = i as f32;
        let back = Form::Box([x + i * 0.7, y + i * 1.3, w - i * 1.4, h], r);
        s.fill(back, |_, _| lit(c, 0.62 - i * 0.09));
        s.bevel(back, 0.9, thin(WHITE, 0.), thin(WHITE, 0.16))
    }
    s.fill(form, |p, _| {
        let v = (p[1] - y) / h;
        let k = if v < 0.5 {
            1.12 - v * 0.42
        } else {
            1.02 - (v - 0.5) * 0.3
        };
        lit(rubber(p, c), k)
    });
    s.bevel(form, 1.2, thin(WHITE, 0.4), thin(BLACK, 0.4))
}
/// El corte entre las dos mitades y los ejes de los costados. Va encima de las cifras.
pub fn hinge(s: &mut Slab, [x, y, w, h]: [f32; 4]) {
    let mid = y + h / 2.;
    s.fill(Form::Box([x, mid - h * 0.12, w, h * 0.12], 0.), |p, _| {
        thin(BLACK, 0.16 * part(mid - h * 0.12, mid, p[1]))
    });
    s.flat(Form::Box([x, mid - 0.8, w, 1.6], 0.), rgb(0x08090b));
    s.flat(
        Form::Box([x + 1., mid + 0.8, w - 2., 0.7], 0.),
        thin(WHITE, 0.16),
    );
    let tall = (h * 0.17).max(5.);
    for at in [x - 1.4, x + w - 1.8] {
        let pin = Form::Box([at, mid - tall / 2., 3.2, tall], 1.2);
        s.fill(pin, |p, _| {
            mix(rgb(0x8f949c), rgb(0x3d4046), part(at, at + 3.2, p[0]))
        });
        s.bevel(pin, 0.8, thin(WHITE, 0.6), thin(BLACK, 0.6))
    }
}

/// Una válvula sin su cifra: el vidrio de atrás, la malla y la base.
pub fn tube(s: &mut Slab, [x, y, w, h]: [f32; 4]) {
    let glass = Form::Box([x, y, w, h], w * 0.46);
    let foot = [x + w * 0.05, y + h * 0.86, w * 0.9, h * 0.15];
    s.fill(glass, |_, d| {
        let edge = part(-w * 0.3, 0., d);
        mix(
            thin(rgb(0x1a0d08), 0.86),
            thin(rgb(0x3a2a24), 0.92),
            edge * edge,
        )
    });
    // Malla de alambre delante de las cifras.
    let mesh = Form::Box([x + w * 0.12, y + h * 0.16, w * 0.76, h * 0.68], w * 0.1);
    let cell = (w * 0.085).max(2.4);
    s.fill(mesh, |p, _| {
        let (u, v) = (p[0] / cell, p[1] / cell * 1.1547);
        let u = if (v.floor() as i32) & 1 == 0 {
            u
        } else {
            u + 0.5
        };
        let d = [(u.fract() - 0.5).abs(), (v.fract() - 0.5).abs()];
        thin(rgb(0xc98a5a), part(0.38, 0.5, d[0].max(d[1])) * 0.16)
    });
    let base = Form::Box(foot, w * 0.08);
    s.fill(base, |p, _| {
        let u = (p[0] - x) / w;
        lit(
            rgb(0x2c2624),
            0.6 + 1.1 * (1. - ((u - 0.34) * 2.2).abs()).max(0.),
        )
    });
    s.bevel(base, 1., thin(WHITE, 0.3), thin(BLACK, 0.5))
}
/// El vidrio de adelante de una válvula: brillos a los costados y la punta sellada.
pub fn glint(s: &mut Slab, [x, y, w, h]: [f32; 4]) {
    let glass = Form::Box([x, y, w, h], w * 0.46);
    s.fill(glass, |p, _| {
        let u = (p[0] - x) / w;
        let v = (p[1] - y) / h;
        let left = part(0.07, 0.12, u) * part(0.24, 0.15, u);
        let right = part(0.86, 0.9, u) * part(0.96, 0.93, u) * 0.6;
        thin(
            WHITE,
            (left + right) * 0.42 * part(0.03, 0.2, v) * part(0.95, 0.75, v),
        )
    });
    s.bevel(glass, 1.4, thin(WHITE, 0.45), thin(WHITE, 0.16));
    s.minus(
        Form::Disc([x + w * 0.5, y + w * 0.5], w * 0.4),
        Form::Disc([x + w * 0.53, y + w * 0.62], w * 0.42),
        |_, _| thin(WHITE, 0.3),
    );
    let tip = Form::Cone(
        [x + w * 0.5, y + 1.],
        w * 0.07,
        [x + w * 0.5, y - h * 0.045],
        w * 0.02,
    );
    s.flat(tip, thin(rgb(0xd8c8c0), 0.55))
}

/// Taco de calendario: tapa de color, anillas y hojas abajo. Devuelve dónde se escribe.
pub fn block(s: &mut Slab, [x, y, w, h]: [f32; 4], head: Color) -> [[f32; 4]; 2] {
    let r = (h * 0.08).clamp(5., 12.);
    let band = h * 0.27;
    for i in (1..4).rev() {
        let i = i as f32;
        let page = Form::Box([x + i * 0.9, y + i * 1.9, w - i * 1.8, h - 7.], r);
        if i > 2. {
            ground(s, page, 4.)
        }
        s.fill(page, |p, _| lit(paper(p, rgb(0xe9e4d8)), 0.98 - i * 0.07));
        s.bevel(page, 0.8, thin(WHITE, 0.), thin(BLACK, 0.3))
    }
    let page = Form::Box([x, y, w, h - 6.], r);
    s.fill(page, |p, _| {
        let c = paper(p, rgb(0xfdfaf3));
        lit(c, 1. - 0.07 * part(y + h * 0.6, y + h, p[1]))
    });
    let top = Form::Box([x, y, w, band], 0.);
    let k = page;
    s.fill(k, |p, _| {
        let a = (0.5 - top.far(p) * 1.6).clamp(0., 1.);
        thin(lit(head, 1.1 - 0.24 * part(y, y + band, p[1])), a)
    });
    s.fill(Form::Box([x, y + band, w, 3.], 0.), |p, _| {
        thin(BLACK, 0.2 * part(y + band + 3., y + band, p[1]))
    });
    s.bevel(page, 1.2, thin(WHITE, 0.45), thin(BLACK, 0.16));
    let rings = if w > 120. { 4 } else { 2 };
    for i in 0..rings {
        let cx = x + w * (i as f32 + 0.5) / rings as f32;
        let hole = Form::Disc([cx, y + band * 0.3], 2.6);
        s.flat(hole, thin(BLACK, 0.55));
        let ring = Form::Box([cx - 1.7, y - 4.5, 3.4, band * 0.3 + 5.5], 1.7);
        s.shadow(ring, [0.8, 1.], 1.4, thin(BLACK, 0.45));
        s.fill(ring, |p, _| {
            let u = (p[0] - cx + 1.7) / 3.4;
            lit(
                rgb(0xc9cdd3),
                0.55 + 0.8 * (1. - ((u - 0.35) * 2.).abs()).max(0.),
            )
        })
    }
    [
        [x + 4., y + band * 0.16, w - 8., band * 0.84],
        [x + 4., y + band, w - 8., h - 6. - band],
    ]
}
