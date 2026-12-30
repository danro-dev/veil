//! Papel, corcho y madera: notas, blocs, fotos, agenda y tarjetas.
use super::*;

/// Colores de una nota adhesiva.
pub const NOTES: [(&str, &str, u32); 6] = [
    ("yellow", "Amarillo", 0xfbe67a),
    ("pink", "Rosa", 0xfbb3cb),
    ("green", "Verde", 0xbfe59a),
    ("blue", "Celeste", 0xa9d8f5),
    ("lilac", "Lila", 0xd3bdf2),
    ("white", "Blanco", 0xfaf8f2),
];
pub fn note(id: &str) -> Color {
    let found = NOTES.iter().find(|n| n.0 == id).unwrap_or(&NOTES[0]);
    rgb(found.2)
}
/// La tela o el cartón que hace juego con ese papel, bastante más oscura para escribir en blanco.
pub fn cover(id: &str) -> Color {
    rgb(match id {
        "pink" => 0xb8416a,
        "green" => 0x4d7a2f,
        "blue" => 0x2f6aa8,
        "white" => 0x4a4d55,
        "lilac" => 0x6b4aa0,
        _ => 0xa8432f,
    })
}
/// Una nota adhesiva: el borde de arriba pegado y el de abajo despegándose.
pub fn sticky(s: &mut Slab, [x, y, w, h]: [f32; 4], col: Color) {
    // Las puntas de abajo se levantan: la sombra es más ancha ahí que en el medio.
    let lift = [
        [x + 3., y + h * 0.5],
        [x + w - 3., y + h * 0.5],
        [x + w - 1., y + h * 0.8],
        [x + w * 0.88, y + h + 2.],
        [x + w * 0.7, y + h - 2.],
        [x + w * 0.3, y + h - 2.],
        [x - 1., y + h + 3.],
    ];
    s.shadow(Form::Poly(&lift, 0.), [0., 2.], 6., thin(BLACK, 0.36));
    let fold = (w.min(h) * 0.15).min(24.);
    let sheet = [
        [x, y],
        [x + w, y],
        [x + w, y + h - fold],
        [x + w - fold, y + h],
        [x, y + h],
    ];
    let form = Form::Poly(&sheet, 0.);
    s.shadow(form, [0., 0.8], 1.6, thin(BLACK, 0.3));
    s.fill(form, |p, _| {
        let (u, v) = ((p[0] - x) / w, (p[1] - y) / h);
        // Donde está el pegamento queda un poco más oscura; abajo se curva y toma luz.
        let glue = part(0.16, 0.1, v) * 0.045;
        let bend = part(0.62, 1., v);
        let k = 1. - glue + bend * 0.055 * (1. - (u - 0.45).abs());
        lit(paper(p, col), k)
    });
    // La punta doblada, por detrás.
    let c = [
        [x + w - fold, y + h],
        [x + w - fold * 0.92, y + h - fold * 0.92],
        [x + w, y + h - fold],
    ];
    let flap = Form::Poly(&c, 0.);
    s.cast(flap, form, [-1.6, -0.6], 4., thin(BLACK, 0.3));
    s.fill(flap, |p, _| {
        let t = ((p[0] - (x + w - fold)) + (p[1] - (y + h - fold))) / fold - 0.9;
        lit(paper(p, col), 0.8 + 0.2 * t.clamp(0., 1.))
    });
    s.bevel(form, 0.8, thin(WHITE, 0.35), thin(BLACK, 0.08))
}
/// Hoja de cuaderno rayada, con espiral arriba o al costado. `step` separa los renglones.
pub fn notebook(s: &mut Slab, [x, y, w, h]: [f32; 4], first: f32, step: f32, cover: Color) {
    let back = Form::Box([x, y + 2., w, h - 2.], 7.);
    ground(s, back, 4.);
    s.fill(back, |p, _| lit(rubber(p, cover), 0.95));
    s.bevel(back, 1.4, thin(WHITE, 0.4), thin(BLACK, 0.4));
    for i in (0..3).rev() {
        let i = i as f32;
        let page = Form::Box([x + 4., y + 5. + i * 1.3, w - 8., h - 12.], 4.);
        s.fill(page, |p, _| lit(paper(p, rgb(0xfdfbf4)), 1. - i * 0.07));
        s.bevel(page, 0.7, thin(WHITE, 0.), thin(BLACK, 0.2))
    }
    let page = Form::Box([x + 4., y + 5., w - 8., h - 12.], 4.);
    let mut line = y + first;
    while line < y + h - 12. {
        s.flat(
            Form::Box([x + 5., line, w - 10., 0.8], 0.),
            thin(rgb(0x7fa6d8), 0.5),
        );
        line += step
    }
    s.flat(
        Form::Box([x + 24., y + 5., 0.9, h - 12.], 0.),
        thin(rgb(0xe0708a), 0.55),
    );
    s.sunk(page, [0., 3.], 7., thin(BLACK, 0.12));
    let n = ((w - 20.) / 13.) as i32;
    let gap = (w - 20.) / n as f32;
    for i in 0..n {
        let cx = x + 10. + gap * (i as f32 + 0.5);
        s.flat(Form::Disc([cx, y + 11.], 2.3), rgb(0x2b2b2e));
        for dx in [-1.5, 1.5] {
            let wire = Form::Line([cx + dx, y - 1.5], [cx + dx, y + 10.5], 1.5);
            s.shadow(wire, [0.8, 0.8], 1.2, thin(BLACK, 0.4));
            s.fill(wire, |p, _| {
                lit(rgb(0xd2d5da), 1.15 - 0.6 * part(y - 2., y + 11., p[1]))
            })
        }
    }
}
/// Un bloc: el lomo pegado arriba y las hojas apiladas. Devuelve el alto del lomo.
pub fn pad(s: &mut Slab, [x, y, w, h]: [f32; 4], first: f32, step: f32, head: Color) -> f32 {
    let top = 24f32.min(h * 0.14);
    for i in (1..5).rev() {
        let i = i as f32;
        let page = Form::Box([x + i * 0.5, y + i * 1.2, w - i, h - 5.], 4.);
        if i > 3. {
            ground(s, page, 4.)
        }
        s.fill(page, |p, _| lit(paper(p, rgb(0xf7efd9)), 0.97 - i * 0.05));
        s.bevel(page, 0.7, thin(WHITE, 0.), thin(BLACK, 0.22))
    }
    let page = Form::Box([x, y, w, h - 5.], 4.);
    s.fill(page, |p, _| paper(p, rgb(0xfffaea)));
    let mut line = y + first;
    while line < y + h - 10. {
        s.flat(
            Form::Box([x + 1., line, w - 2., 0.8], 0.),
            thin(rgb(0xc9b98c), 0.55),
        );
        line += step
    }
    let band = Form::Box([x, y, w, top], 0.);
    s.fill(page, |p, _| {
        let a = (0.5 - band.far(p) * 1.6).clamp(0., 1.);
        thin(lit(cloth(p, head), 1.12 - 0.3 * part(y, y + top, p[1])), a)
    });
    // Perforado para arrancar la hoja.
    let mut at = x + 5.;
    while at < x + w - 4. {
        s.flat(Form::Disc([at, y + top + 3.2], 0.75), thin(BLACK, 0.25));
        at += 4.2
    }
    s.fill(Form::Box([x, y + top, w, 3.], 0.), |p, _| {
        thin(BLACK, 0.2 * part(y + top + 3., y + top, p[1]))
    });
    s.bevel(page, 1., thin(WHITE, 0.5), thin(BLACK, 0.14));
    top
}
/// El marco de una foto instantánea, sin la foto. Devuelve dónde va.
pub fn polaroid(s: &mut Slab, [x, y, w, h]: [f32; 4], foot: f32) -> [f32; 4] {
    let form = Form::Box([x, y, w, h], 2.5);
    s.shadow(form, [0., 3.], 5.5, thin(BLACK, 0.34));
    s.shadow(form, [0., 0.8], 1.6, thin(BLACK, 0.34));
    s.fill(form, |p, _| {
        let c = paper(p, rgb(0xfbfaf6));
        lit(c, 1.01 - 0.05 * part(y, y + h, p[1]))
    });
    s.bevel(form, 1., thin(WHITE, 0.9), thin(BLACK, 0.18));
    let side = (w * 0.055).max(4.);
    let hole = [x + side, y + side, w - side * 2., h - side - foot];
    let well = Form::Box(hole, 1.);
    s.flat(well, rgb(0x1a1b1e));
    s.bevel(
        Form::Box(
            [hole[0] - 0.8, hole[1] - 0.8, hole[2] + 1.6, hole[3] + 1.6],
            1.5,
        ),
        1.,
        thin(BLACK, 0.25),
        thin(WHITE, 0.6),
    );
    hole
}
/// Lo que va encima de una foto metida en un marco: su sombra y el brillo del papel.
pub fn gloss(s: &mut Slab, hole: [f32; 4], glass: bool) {
    let form = Form::Box(hole, 1.);
    s.sunk(form, [0., 1.4], 3.6, thin(BLACK, 0.4));
    sheen(s, form, hole, if glass { 0.2 } else { 0.1 })
}
/// Un portarretrato de madera con paspartú. Devuelve dónde va la foto.
pub fn frame(s: &mut Slab, [x, y, w, h]: [f32; 4], stuff: Stuff, skin: &Skin) -> [f32; 4] {
    let t = (w.min(h) * 0.085).clamp(8., 17.);
    let whole = Form::Box([x, y, w, h], 3.);
    ground(s, whole, 5.);
    // Cuatro listones cortados a inglete: cada uno con su veta y su luz.
    let (l, r) = (x + w, y + h);
    let bars: [([At; 4], bool, f32); 4] = [
        (
            [[x, y], [l, y], [l - t, y + t], [x + t, y + t]],
            false,
            1.16,
        ),
        ([[l, y], [l, r], [l - t, r - t], [l - t, y + t]], true, 0.9),
        ([[x, r], [l, r], [l - t, r - t], [x + t, r - t]], false, 0.8),
        ([[x, y], [x, r], [x + t, r - t], [x + t, y + t]], true, 1.02),
    ];
    for (points, tall, k) in &bars {
        s.fill(Form::Poly(points, 0.), |p, _| {
            let q = if *tall { [p[1] + 60., p[0]] } else { p };
            lit(stuff.at(q, skin), *k)
        });
        s.flat(Form::Line(points[0], points[3], 0.7), thin(BLACK, 0.3))
    }
    s.bevel(whole, 1.6, thin(WHITE, 0.45), thin(BLACK, 0.4));
    let inner = [x + t, y + t, w - t * 2., h - t * 2.];
    let mat = Form::Box(inner, 0.);
    s.fill(mat, |p, _| paper(p, rgb(0xf6f3ec)));
    s.sunk(mat, [0., 2.], 5., thin(BLACK, 0.45));
    let m = t * 0.95;
    let hole = [
        inner[0] + m,
        inner[1] + m,
        inner[2] - m * 2.,
        inner[3] - m * 2.,
    ];
    let cut = Form::Box(
        [hole[0] - 1.5, hole[1] - 1.5, hole[2] + 3., hole[3] + 3.],
        0.,
    );
    s.fill(cut, |p, _| {
        lit(
            rgb(0xfffdf8),
            if p[1] < hole[1] + hole[3] / 2. {
                0.86
            } else {
                1.
            },
        )
    });
    s.flat(Form::Box(hole, 0.), rgb(0x1a1b1e));
    hole
}
/// Una cinta de papel pegada, medio transparente y con las puntas cortadas en zigzag.
pub fn tape(s: &mut Slab, c: At, long: f32, wide: f32, turn: f32, col: Color, dots: bool) {
    let mut v: Vec<At> = vec![];
    let (l, r) = (c[0] - long / 2., c[0] + long / 2.);
    let teeth = 5;
    for i in 0..=teeth * 2 {
        let y = c[1] - wide / 2. + wide * i as f32 / (teeth * 2) as f32;
        v.push([r + if i % 2 == 0 { 0. } else { 1.6 }, y])
    }
    for i in (0..=teeth * 2).rev() {
        let y = c[1] - wide / 2. + wide * i as f32 / (teeth * 2) as f32;
        v.push([l - if i % 2 == 0 { 0. } else { 1.6 }, y])
    }
    s.turned(c, turn, |s| {
        let form = Form::Poly(&v, 0.);
        s.shadow(form, [0., 1.], 2., thin(BLACK, 0.28));
        s.fill(form, |p, _| {
            let fiber = noise(p[0] * 0.25, p[1] * 2.6) * 0.12;
            let mut c = lit(col, 0.95 + fiber);
            if dots {
                let (u, v) = (p[0] / 7., p[1] / 7.);
                let far = (u.fract() - 0.5).hypot(v.fract() - 0.5);
                c = mix(c, WHITE, part(0.27, 0.2, far) * 0.75)
            }
            thin(c, 0.84)
        });
        s.bevel(form, 0.8, thin(WHITE, 0.5), thin(BLACK, 0.12))
    })
}
/// Una tarjeta de cartulina.
pub fn card(s: &mut Slab, [x, y, w, h]: [f32; 4], r: f32, col: Color) {
    let form = Form::Box([x, y, w, h], r);
    ground(s, form, 4.);
    s.fill(form, |p, _| {
        lit(paper(p, col), 1.02 - 0.06 * part(y, y + h, p[1]))
    });
    s.bevel(form, 1.1, thin(WHITE, 0.7), thin(BLACK, 0.16))
}
/// Un marcapáginas de tela que asoma por arriba.
pub fn ribbon(s: &mut Slab, [x, y]: At, w: f32, h: f32, col: Color) {
    let v = [
        [x, y],
        [x + w, y],
        [x + w, y + h],
        [x + w / 2., y + h - w * 0.45],
        [x, y + h],
    ];
    let form = Form::Poly(&v, 0.);
    s.shadow(form, [0.6, 1.2], 2.4, thin(BLACK, 0.4));
    s.fill(form, |p, _| {
        lit(cloth(p, col), 1.1 - 0.2 * part(y, y + h, p[1]))
    });
    s.bevel(form, 0.8, thin(WHITE, 0.35), thin(BLACK, 0.25))
}
