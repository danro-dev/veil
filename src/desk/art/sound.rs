//! Música: el plato, el brazo y el casete.
use super::*;

/// Una tapa cuadrada: puntos en azul, verde, rojo y nada, y su lado.
pub type Art<'a> = Option<(&'a [u8], i32)>;
fn cover(art: Art, u: f32, v: f32, tint: Color) -> Color {
    match art {
        Some((data, side)) => sample(data, [side, side], u, v),
        // Sin tapa, una etiqueta de dos tonos.
        None => {
            let c = lit(tint, 0.92 - 0.25 * v);
            if (u - 0.5).hypot(v - 0.5) > 0.36 {
                lit(c, 1.18)
            } else {
                c
            }
        }
    }
}
/// El plato con el disco, quieto. Lo que gira se dibuja aparte con `label`.
pub fn record(s: &mut Slab, c: At, r: f32, skin: &Skin) {
    let plate = Form::Disc(c, r * 1.045);
    s.shadow(plate, [0., r * 0.04], r * 0.07, thin(BLACK, 0.5));
    // El canto del plato tiene puntos, como los de estudio.
    s.fill(plate, |p, _| {
        let up = part(c[1] - r, c[1] + r, p[1]);
        let dots = (turn_of(c, p) * 120.).fract();
        let k = if (0.25..0.75).contains(&dots) {
            1.12
        } else {
            0.8
        };
        lit(
            rgb(if skin.dark { 0x8c9098 } else { 0xb9bdc4 }),
            k - 0.4 * up,
        )
    });
    let disc = Form::Disc(c, r);
    s.fill(disc, |p, _| {
        let far = (p[0] - c[0]).hypot(p[1] - c[1]) / r;
        let a = turn_of(c, p);
        // Los surcos juntan la luz en dos abanicos enfrentados.
        let fan = |at: f32| {
            let d = ((a - at + 0.5).rem_euclid(1.) - 0.5).abs();
            (1. - d / 0.12).max(0.).powi(2)
        };
        let groove = 0.5 + 0.5 * (far * r * 2.6).sin();
        let gap = [0.52, 0.66, 0.83].iter().any(|g| (far - g).abs() < 0.006);
        let shine = (fan(0.105) + fan(0.605) * 0.8) * (0.2 + 0.1 * groove);
        let base = if gap { 0.03 } else { 0.055 + groove * 0.02 };
        let v = base + shine * part(0.38, 0.5, far) * part(1.01, 0.96, far);
        [v, v, v * 1.05, 1.]
    });
    s.bevel(disc, 1.3, thin(WHITE, 0.4), thin(BLACK, 0.3))
}
/// La etiqueta del disco, girada. Es lo único que se mueve además del brazo.
pub fn label(s: &mut Slab, c: At, r: f32, turn: f32, art: Art, tint: Color) {
    let form = Form::Disc(c, r);
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    s.fill(form, |p, _| {
        let d = [(p[0] - c[0]) / r, (p[1] - c[1]) / r];
        let q = [d[0] * cos + d[1] * sin, d[1] * cos - d[0] * sin];
        cover(art, q[0] * 0.5 + 0.5, q[1] * 0.5 + 0.5, tint)
    });
    s.sunk(form, [0., 0.8], 1.6, thin(BLACK, 0.35));
    s.flat(Form::Disc(c, r * 0.13), rgb(0x0c0c0e));
    let pin = Form::Disc(c, r * 0.085);
    s.fill(pin, |p, _| spun(c, p, rgb(0xd7dade)))
}
/// Dónde queda el brazo: levantado y al costado, o recorriendo el disco de afuera hacia adentro.
pub fn arm_turn(playing: f32, progress: f32) -> f32 {
    let on = 0.553 + 0.052 * progress.clamp(0., 1.);
    0.5 + (on - 0.5) * ease(playing)
}
/// El brazo entero. `base` es el eje y `long` su largo; `lift` lo separa del disco.
pub fn arm(s: &mut Slab, base: At, long: f32, turn: f32, lift: f32) {
    let k = long / 100.;
    let ring = Form::Disc(base, 12. * k);
    s.shadow(ring, [0., 2. * k], 4. * k, thin(BLACK, 0.5));
    s.fill(ring, |p, _| spun(base, p, rgb(0x9da1a8)));
    s.bevel(ring, 1.6 * k, thin(WHITE, 0.6), thin(BLACK, 0.45));
    let bend = around(base, long * 0.78, turn);
    let tip = around(bend, long * 0.24, turn + 0.065);
    let tail = around(base, -long * 0.2, turn);
    let tube = [
        Form::Line(tail, bend, 3.4 * k),
        Form::Line(bend, tip, 3.4 * k),
    ];
    let head = Form::Line(
        around(tip, -3. * k, turn + 0.065),
        around(tip, 9. * k, turn + 0.065),
        8.5 * k,
    );
    let weight = Form::Line(
        around(base, -long * 0.13, turn),
        around(base, -long * 0.24, turn),
        11. * k,
    );
    let drop = [(1.2 + lift * 2.) * k, (2.4 + lift * 5.) * k];
    for f in [tube[0], tube[1], head, weight] {
        s.shadow(f, drop, (2.4 + lift * 3.) * k, thin(BLACK, 0.4))
    }
    for f in tube {
        s.flat(f, rgb(0xd5d8dd));
        s.bevel(f, 1.7 * k, thin(WHITE, 0.95), thin(BLACK, 0.5))
    }
    s.fill(weight, |p, _| rubber(p, rgb(0x3a3c42)));
    s.bevel(weight, 2.6 * k, thin(WHITE, 0.4), thin(BLACK, 0.5));
    s.fill(head, |p, _| rubber(p, rgb(0x26282d)));
    s.bevel(head, 2. * k, thin(WHITE, 0.45), thin(BLACK, 0.5));
    let hub = Form::Disc(base, 6. * k);
    s.shadow(hub, [0., 1.2 * k], 2. * k, thin(BLACK, 0.5));
    s.fill(hub, |p, _| spun(base, p, rgb(0xc9ccd1)));
    s.bevel(hub, 1.2 * k, thin(WHITE, 0.7), thin(BLACK, 0.4))
}
/// Una pantalla oscura metida en el cuerpo, para escribir encima.
pub fn screen(s: &mut Slab, area: [f32; 4], r: f32) {
    let form = Form::Box(area, r);
    well(s, form, rgb(0x0f1114));
    let [_, y, _, h] = area;
    s.down(form, rgb(0x191c21), rgb(0x0c0d10));
    s.sunk(form, [0., 2.], 5., thin(BLACK, 0.7));
    s.fill(form, |p, _| thin(WHITE, 0.07 * part(y + h * 0.5, y, p[1])))
}

/// Un casete sin sus ruedas. Devuelve dónde van las ruedas, dónde se escribe y la ventana.
pub fn tape(
    s: &mut Slab,
    [x, y, w, h]: [f32; 4],
    tint: Color,
    skin: &Skin,
) -> ([At; 2], [f32; 4], [f32; 4]) {
    let k = w / 160.;
    let r = 6. * k;
    let form = Form::Box([x, y, w, h], r);
    ground(s, form, 4.);
    let body = rgb(if skin.dark { 0x3b3e46 } else { 0xe9e6df });
    s.fill(form, |p, _| {
        lit(rubber(p, body), 1.08 - 0.18 * part(y, y + h, p[1]))
    });
    s.bevel(form, 1.6 * k, thin(WHITE, 0.6), thin(BLACK, 0.4));
    // Etiqueta de papel con dos franjas del color de la canción.
    let paper_area = [x + 9. * k, y + 8. * k, w - 18. * k, h * 0.62];
    let label = Form::Box(paper_area, 3. * k);
    s.shadow(label, [0., 0.6], 1.2, thin(BLACK, 0.3));
    s.fill(label, |p, _| paper(p, rgb(0xfbf6ea)));
    let [lx, ly, lw, lh] = paper_area;
    for (i, a) in [(0, 1.), (1, 0.62), (2, 0.34)] {
        let top = ly + lh * 0.42 + i as f32 * lh * 0.11;
        s.fill(Form::Box([lx, top, lw, lh * 0.085], 0.), |p, _| {
            thin(paper(p, tint), a)
        })
    }
    // Ventana con la cinta enrollada adentro.
    let win = [x + w * 0.24, ly + lh * 0.45, w * 0.52, h * 0.235];
    let hole = Form::Box(win, win[3] / 2.);
    well(s, hole, rgb(0x17181b));
    let mid = win[1] + win[3] / 2.;
    let hubs = [
        [win[0] + win[3] * 0.5, mid],
        [win[0] + win[2] - win[3] * 0.5, mid],
    ];
    // Base ancha donde asoma la cinta.
    let foot = [
        [x + w * 0.2, y + h],
        [x + w * 0.24, y + h * 0.8],
        [x + w * 0.76, y + h * 0.8],
        [x + w * 0.8, y + h],
    ];
    let base = Form::Poly(&foot, 0.);
    s.fill(base, |p, _| lit(rubber(p, body), 1.12));
    s.bevel(base, 1.4 * k, thin(WHITE, 0.5), thin(BLACK, 0.35));
    for (dx, r) in [(0.31, 2.6), (0.42, 3.4), (0.58, 3.4), (0.69, 2.6)] {
        let form = Form::Disc([x + w * dx, y + h * 0.91], r * k);
        s.flat(form, rgb(0x15161a));
        s.sunk(form, [0., 1.], 2., thin(BLACK, 0.8))
    }
    for c in [
        [x + 6. * k, y + h - 6. * k],
        [x + w - 6. * k, y + h - 6. * k],
        [x + 5. * k, y + 5. * k],
        [x + w - 5. * k, y + 5. * k],
    ] {
        screw(s, c, 2.3 * k, 0.1 + c[0] * 0.07)
    }
    (
        hubs,
        [lx + 6. * k, ly + 2. * k, lw - 12. * k, lh * 0.4],
        win,
    )
}
/// Una rueda del casete, con lo que lleva enrollado, de 0 a 1.
pub fn reel(s: &mut Slab, c: At, r: f32, turn: f32, wound: f32, room: [f32; 4]) {
    let on = Form::Box(room, room[3] / 2.);
    let roll = r * (1.1 + wound * 1.5);
    s.cast(Form::Disc(c, roll), on, [0., 0.], 0.7, rgb(0x4a2f22));
    let hub = Form::Disc(c, r);
    s.fill(hub, |p, _| {
        lit(rgb(0xf0eee8), 1.04 - 0.2 * part(c[1] - r, c[1] + r, p[1]))
    });
    s.flat(Form::Disc(c, r * 0.62), rgb(0x17181b));
    for i in 0..6 {
        let t = turn + i as f32 / 6.;
        let tooth = Form::Line(around(c, r * 0.72, t), around(c, r * 0.42, t), r * 0.17);
        s.flat(tooth, rgb(0xf0eee8))
    }
}
