//! Cómo se ven. Todo son curvas con un degradado de arriba abajo, en la posición que dice el títere.
use super::{mix, Puppet, Who};
use crate::{
    draw::{Canvas, Fill, Track},
    theme::{alpha, Theme},
    tone,
};
use std::f32::consts::TAU;

/// Una silueta: dónde empieza y las curvas que siguen, de a seis números.
type Line = Vec<f32>;
/// Cómo se corre, se estira y gira lo que se dibuje adentro.
#[derive(Clone, Copy)]
struct Put {
    to: [f32; 2],
    size: [f32; 2],
    turn: f32,
    /// El punto que no se mueve al girar.
    pin: [f32; 2],
}
impl Default for Put {
    fn default() -> Self {
        Self {
            to: [0.; 2],
            size: [1.; 2],
            turn: 0.,
            pin: [0.; 2],
        }
    }
}
struct Pen<'a> {
    b: &'a Canvas,
    m: [f32; 6],
    /// Cuánto se ve, de 0 a 1.
    seen: f32,
}
impl Pen<'_> {
    fn put(&mut self, p: Put, f: impl FnOnce(&mut Self)) {
        let (o, (s, c)) = (self.m, p.turn.sin_cos());
        let [a, b, d, e] = [c * p.size[0], s * p.size[0], -s * p.size[1], c * p.size[1]];
        let x = p.to[0] + p.pin[0] - a * p.pin[0] - d * p.pin[1];
        let y = p.to[1] + p.pin[1] - b * p.pin[0] - e * p.pin[1];
        self.m = [
            o[0] * a + o[2] * b,
            o[1] * a + o[3] * b,
            o[0] * d + o[2] * e,
            o[1] * d + o[3] * e,
            o[0] * x + o[2] * y + o[4],
            o[1] * x + o[3] * y + o[5],
        ];
        f(self);
        self.m = o
    }
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let m = self.m;
        [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
    }
    fn track(&self, line: &[f32], closed: bool) -> Track {
        let out = Track::new();
        out.start();
        let mut from = self.at(line[0], line[1]);
        for c in line[2..].as_chunks::<6>().0 {
            let to = self.at(c[4], c[5]);
            out.bend(from, self.at(c[0], c[1]), self.at(c[2], c[3]), to);
            from = to
        }
        if closed {
            out.close()
        }
        out
    }
    fn tone(&self, c: u32) -> u32 {
        let a = (c >> 24) as f32 * self.seen;
        c & 0xff_ffff | (a.round() as u32) << 24
    }
    /// Un color parejo, o varios de `span.0` a `span.1` en la altura del dibujo.
    fn ink(&self, colors: &[u32], (top, low): (f32, f32)) -> Fill {
        if colors.len() < 2 {
            return Fill::Flat(self.tone(colors[0]));
        }
        let ([ax, ay], [bx, by]) = (self.at(0., top), self.at(0., low));
        let (dx, dy) = (bx - ax, by - ay);
        let long = dx.hypot(dy).max(0.5);
        let area = [(ax + bx) / 2. - 0.5, (ay + by) / 2. - long / 2., 1., long];
        let last = (colors.len() - 1) as f32;
        let stops = colors.iter().enumerate();
        let stops = stops.map(|(i, c)| (i as f32 / last, self.tone(*c)));
        Fill::Fade(area, stops.collect(), dy.atan2(dx).to_degrees())
    }
    fn fill(&self, line: &[f32], colors: &[u32], span: (f32, f32)) {
        self.b
            .paint(&self.track(line, true), &self.ink(colors, span))
    }
    fn flat(&self, line: &[f32], color: u32) {
        self.fill(line, &[color], (0., 1.))
    }
    fn line(&self, line: &[f32], width: f32, colors: &[u32], span: (f32, f32)) {
        let ink = self.ink(colors, span);
        self.b
            .follow(&self.track(line, false), self.thick(width), &ink)
    }
}
/// `k` va de óvalo (0.55) a almohadón (0.8).
fn blob(x: f32, y: f32, w: f32, h: f32, k: f32) -> Line {
    let (u, v) = (w * k, h * k);
    let (l, r, t, d) = (x - w, x + w, y - h, y + h);
    vec![
        x,
        t,
        x + u,
        t,
        r,
        y - v,
        r,
        y,
        r,
        y + v,
        x + u,
        d,
        x,
        d,
        x - u,
        d,
        l,
        y + v,
        l,
        y,
        l,
        y - v,
        x - u,
        t,
        x,
        t,
    ]
}
fn dot(x: f32, y: f32, w: f32, h: f32) -> Line {
    blob(x, y, w, h, 0.5523)
}
fn arc(x: f32, y: f32, w: f32, bow: f32) -> Line {
    let (low, half) = (y + bow * 1.33, w / 2.);
    vec![x - w, y, x - half, low, x + half, low, x + w, y]
}
const fn solid(c: u32) -> u32 {
    c | 0xff00_0000
}
const EYE: [u32; 2] = [solid(0xffe9bd), solid(0xffb07f)];
const BALL: [u32; 2] = [solid(0xffdf9f), solid(0xff8a6b)];
const GLOW: u32 = 0xffb280;
/// Los colores del robot. El tono es el del tema; el sol es siempre el mismo.
struct Shell {
    white: [u32; 3],
    body: [u32; 2],
    /// El borde, sobre un fondo claro: blanco sobre blanco no se ve.
    edge: Option<u32>,
    trim: [u32; 2],
    glass: [u32; 2],
    veil: u32,
}
impl Shell {
    fn of(t: &Theme) -> Self {
        let [_, chroma, hue] = tone::split(t.accent);
        // Un acento sin color deja el violeta de la casa, apenas.
        let (hue, k) = if chroma < 0.03 {
            (290., 0.25)
        } else {
            (hue, 1.)
        };
        let c = |light: f32, chroma: f32| tone::join([light, chroma * k, hue]) | 0xff00_0000;
        Self {
            white: [solid(0xffffff), c(0.97, 0.014), c(0.84, 0.068)],
            body: [c(0.94, 0.03), c(0.77, 0.092)],
            edge: (tone::split(t.bg)[0] > 0.6).then(|| c(0.7, 0.1)),
            trim: [c(0.73, 0.145), c(0.56, 0.19)],
            glass: [c(0.29, 0.085), c(0.19, 0.055)],
            veil: c(0.82, 0.1),
        }
    }
}
impl Pen<'_> {
    /// Una parte blanca del robot.
    fn shell(&self, line: &[f32], colors: &[u32], span: (f32, f32), edge: Option<u32>) {
        if let Some(edge) = edge {
            self.b.follow(
                &self.track(line, true),
                self.thick(2.4),
                &self.tone(edge).into(),
            )
        }
        self.fill(line, colors, span)
    }
    fn thick(&self, width: f32) -> f32 {
        let m = self.m;
        width * (m[0] * m[3] - m[1] * m[2]).abs().sqrt()
    }
}
const COAT: [u32; 3] = [solid(0xffd49b), solid(0xffb277), solid(0xf78f62)];
const BACK: [u32; 2] = [solid(0xf9a670), solid(0xe97c55)];
const PAW: [u32; 2] = [solid(0xfff6ea), solid(0xffe3c4)];
const INNER: [u32; 2] = [solid(0xff9c94), solid(0xffb9a0)];
const INK: u32 = solid(0x3a2140);

/// Dónde cae un punto de la cara apoyado en una bola: al girar se corre y se angosta.
fn ball(q: &Puppet, x: f32, y: f32, r: f32) -> (f32, f32, f32) {
    let own = (x / r).clamp(-1., 1.).asin();
    let a = own + q.rig.look.at * 0.34;
    let b = (y / r).clamp(-1., 1.).asin() + q.rig.lift.at * 0.26;
    (a.sin() * r, b.sin() * r, a.cos().max(0.3) / own.cos())
}
fn shade(pen: &Pen, q: &Puppet, wide: f32, up: f32) {
    let k = 1. / (1. + (q.high + up) * 0.018);
    let w = wide * k * (1. + q.rig.squash.at * 0.6);
    for i in 0..4 {
        let i = i as f32;
        let line = dot(
            q.rig.x.at,
            1.5,
            w * (1. - i * 0.15),
            4.4 * k * (1. - i * 0.17),
        );
        pen.flat(&line, alpha(0x160e30, 0.085 * k))
    }
}
/// Lo que le pasa a todo el cuerpo.
fn whole(q: &Puppet, small: bool) -> Put {
    let sq = q.rig.squash.at.clamp(-0.3, 0.4);
    // En un lugar chico el salto no puede irse del borde.
    let high = q.high * if small { 0.25 } else { 1. };
    Put {
        to: [q.rig.x.at, q.rig.y.at - high],
        size: [1. + sq, 1. / (1. + sq)],
        turn: q.rig.tilt.at,
        ..Default::default()
    }
}
fn robot(pen: &mut Pen, q: &Puppet, t: &Theme, small: bool) {
    let (r, c) = (&q.rig, Shell::of(t));
    let rest = r.rest.at;
    // Flota: de noche baja hasta el piso.
    let sway = if q.alive {
        (q.t * TAU * 0.27).sin()
    } else {
        0.
    };
    let up = if small { sway } else { 7. + sway * 1.2 } * (1. - rest);
    let (look, lift) = (r.look.at, r.lift.at);
    if !small {
        shade(pen, q, 24., up)
    }
    let high = Put {
        to: [0., -up],
        ..Default::default()
    };
    let hand = |pen: &mut Pen, side: f32, x: f32, y: f32| {
        let put = Put {
            to: [side * 24. + x, -24. + y],
            turn: side * 0.35 - side * y * 0.02,
            ..Default::default()
        };
        pen.put(put, |pen| {
            pen.shell(&blob(0., 0., 6.6, 5.6, 0.62), &c.white, (-6., 6.), c.edge)
        })
    };
    pen.put(high, |pen| {
        pen.put(whole(q, small), |pen| {
            // Antena: un tallo blando con el sol en la punta.
            let (sway, hang) = (r.lag.at * 22., r.hang.at);
            let (tx, ty) = (look * 3. + sway, -103. + hang + rest * 5.);
            let (foot, mid) = (look * 2., -97. + hang * 0.6);
            let stem = [foot, -86., foot, -94., tx * 0.5, mid, tx, ty];
            pen.line(&stem, 2.6, &c.trim, (-103., -86.));
            let g = r.glow.at;
            if g > 0.02 {
                for i in 1..=3 {
                    let own = 5. + i as f32 * 3.2 * g;
                    pen.flat(&dot(tx, ty, own, own), alpha(GLOW, 0.13 * g.min(1.)))
                }
            }
            pen.fill(&dot(tx, ty, 5.2, 5.2), &BALL, (ty - 5., ty + 5.));
            pen.flat(&dot(tx - 1.6, ty - 1.8, 1.4, 1.2), alpha(0xffffff, 0.75));
            if !small {
                pen.shell(
                    &blob(0., -20., 15.5, 15.5, 0.66),
                    &c.body,
                    (-36., -4.),
                    c.edge,
                );
                pen.fill(&dot(look * 2., -17., 4., 4.), &BALL, (-21., -13.))
            }
            for s in [-1., 1.] {
                let ear = blob(s * 37.5 - look * 3., -61., 5.4, 9.4, 0.72);
                pen.fill(&ear, &c.trim, (-71., -51.))
            }
            pen.shell(
                &blob(0., -61., 37., 28.5, 0.79),
                &c.white,
                (-90., -32.),
                c.edge,
            );
            let (ox, oy) = (look * 3.6, -60. + lift * 2.6);
            let glass = blob(ox, oy, 29.5, 20.6, 0.78);
            pen.fill(&glass, &c.glass, (oy - 20., oy + 20.));
            if !small {
                // El velo: una luz en diagonal sobre el visor, con la misma curva arriba.
                let line = [
                    ox - 23.,
                    oy - 15.,
                    ox - 17.,
                    oy - 19.8,
                    ox - 8.,
                    oy - 19.8,
                    ox + 2.,
                    oy - 19.8,
                    ox - 9.,
                    oy - 11.,
                    ox - 18.,
                    oy + 1.,
                    ox - 21.,
                    oy + 17.,
                    ox - 27.6,
                    oy + 12.,
                    ox - 29.,
                    oy - 6.,
                    ox - 23.,
                    oy - 15.,
                ];
                let light = [
                    c.veil & 0xff_ffff | 0x50 << 24,
                    c.veil & 0xff_ffff | 0x0c << 24,
                ];
                pen.fill(&line, &light, (oy - 20., oy + 16.))
            }
            eyes(pen, q, [ox, oy], &c);
            if !small {
                hand(pen, -1., r.left.at, r.left_up.at);
                hand(pen, 1., r.right.at, r.right_up.at)
            }
        })
    });
    if rest > 0.5 && !small {
        zeds(pen, q, 30., -84., c.trim[0])
    }
}
fn eyes(pen: &mut Pen, q: &Puppet, [ox, oy]: [f32; 2], c: &Shell) {
    let r = &q.rig;
    let (big, open) = (1. + r.big.at, r.open.at.clamp(0., 1.1));
    let (joy, sad) = (r.joy.at.clamp(0., 1.), r.sad.at.max(0.));
    for s in [-1., 1.] {
        let (x, y, n) = ball(q, s * 12., -1., 34.);
        let (ex, ey) = (x + ox * 0.5, oy + y - r.lift.at * 1.5);
        let (w, h) = (4.1 * big * n, (6.7 * big * open).max(1.1));
        if joy > 0.5 || open < 0.35 {
            let bow = if joy > 0.5 { -4.6 * joy } else { 2.2 };
            let line = arc(ex, ey - bow * 0.45, 5.4 * n, bow);
            pen.line(&line, 2.9, &EYE, (ey - 5., ey + 4.));
            continue;
        }
        pen.flat(&blob(ex, ey, w + 3.4, h + 3.4, 0.7), alpha(GLOW, 0.16));
        let own = |turn: f32| Put {
            to: [ex, ey],
            turn,
            ..Default::default()
        };
        pen.put(own(s * sad * 0.38), |pen| {
            pen.fill(&blob(0., 0., w, h, 0.72), &EYE, (-7., 7.))
        });
        if sad > 0.05 {
            // El párpado caído es un pedazo de visor.
            pen.put(own(s * sad * 0.42), |pen| {
                let lid = blob(0., -h - 3.4 + sad * 3.6, w + 4., 4., 0.7);
                pen.flat(&lid, c.glass[0])
            })
        }
    }
    for s in [-1., 1.] {
        let (x, y, n) = ball(q, s * 20., 8., 34.);
        let cheek = dot(x + ox * 0.4, oy + y, 3.9 * n, 2.3);
        pen.flat(&cheek, alpha(0xff808c, 0.34 + joy * 0.3))
    }
    let (mx, my, _) = ball(q, 0., 7.5, 34.);
    let (cx, cy, talk) = (mx + ox * 0.5, oy + my, r.talk.at.clamp(0., 1.));
    if talk > 0.06 {
        let mouth = blob(cx, cy + 0.6, 3.4 - talk * 0.3, 0.9 + talk * 4., 0.66);
        pen.fill(&mouth, &EYE, (cy - 4., cy + 5.))
    } else {
        let bow = mix(mix(1.5, 2.8, joy), -1.7, sad);
        let line = arc(cx, cy, 3.2 + joy * 1.4, bow);
        pen.line(&line, 1.75, &[solid(0xffc692)], (0., 1.))
    }
}
fn cat(pen: &mut Pen, q: &Puppet, small: bool) {
    let r = &q.rig;
    let (look, lift, rest) = (r.look.at, r.lift.at, r.rest.at);
    let (joy, sad) = (r.joy.at.clamp(0., 1.), r.sad.at.max(0.));
    if !small {
        shade(pen, q, 30., 0.)
    }
    pen.put(whole(q, small), |pen| {
        // La cola llega tarde a todo: cada tramo repite al anterior un poco después.
        let e = r.tail.at;
        let wave = |n: f32| (q.t * (1.5 + e * 2.2) - n).sin() * e;
        let up = 1. - rest * 0.8 - sad * 0.7;
        if !small {
            let end = [38. + wave(1.8) * 12. - rest * 6., -18. - 22. * up];
            let tail = [
                18.,
                -7.,
                36. + wave(0.) * 3.,
                -4.,
                45. + wave(0.9) * 7.,
                -15. - 12. * up,
                end[0],
                end[1],
            ];
            pen.line(&tail, 9.4, &BACK, (-44., -4.));
            pen.fill(
                &dot(end[0], end[1], 4.7, 4.7),
                &PAW,
                (end[1] - 5., end[1] + 5.),
            )
        }
        let body = [
            0., -46., 15., -46., 24., -32., 26., -16., 27.4, -4., 21., 0., 11., 0., 5., 0., -5.,
            0., -11., 0., -21., 0., -27.4, -4., -26., -16., -24., -32., -15., -46., 0., -46.,
        ];
        if !small {
            pen.fill(&body, &[COAT[2], COAT[1], COAT[0]], (-40., 2.));
            for (s, [x, y]) in [
                (-1., [r.left.at, r.left_up.at]),
                (1., [r.right.at, r.right_up.at]),
            ] {
                let paw = blob(s * 9.5 + x * 0.8, -4.2 + y.min(0.), 6.4, 4.6, 0.68);
                let top = y.min(0.);
                pen.fill(&paw, &PAW, (-9. + top, 1. + top))
            }
        }
        let head = Put {
            to: [look * 1.6, lift * 1.4 + if small { 2. } else { 11. } * rest],
            turn: look * 0.02 + rest * 0.05,
            ..Default::default()
        };
        pen.put(head, |pen| {
            for (s, lean) in [(-1., r.ear.at), (1., r.pair.at)] {
                let x = s * 23. + look * 1.4;
                let fold = if lean < 0. { -lean * 0.55 } else { 0. };
                let ear = Put {
                    pin: [s * 20., -68.],
                    turn: s * (fold - lean * 0.15),
                    size: [1., 1. + lean.max(0.) * 0.1],
                    ..Default::default()
                };
                let (k, tip) = (s * 1.5, s * 4.5);
                let out = [
                    x - 12.,
                    -66.,
                    x - 11. + k,
                    -79.,
                    x + tip - 5.,
                    -90.,
                    x + s * 6.,
                    -90.,
                    x + tip + 5.,
                    -90.,
                    x + 11. + k,
                    -77.,
                    x + 12.,
                    -64.,
                    x + 6.,
                    -58.,
                    x - 6.,
                    -58.,
                    x - 12.,
                    -66.,
                ];
                let inner = [
                    x - 5.6,
                    -69.,
                    x - 5. + k,
                    -76.,
                    x + tip - 2.6,
                    -82.5,
                    x + s * 5.,
                    -82.5,
                    x + tip + 2.6,
                    -82.5,
                    x + 5. + k,
                    -75.,
                    x + 5.6,
                    -69.,
                    x + 3.,
                    -65.,
                    x - 3.,
                    -65.,
                    x - 5.6,
                    -69.,
                ];
                pen.put(ear, |pen| {
                    pen.fill(&out, &COAT, (-90., -40.));
                    pen.fill(&inner, &INNER, (-84., -66.))
                })
            }
            pen.fill(&blob(0., -52., 38., 26., 0.74), &COAT, (-88., -30.));
            muzzle(pen, q, joy, sad)
        })
    });
    if rest > 0.5 && !small {
        zeds(pen, q, 30., -80., solid(0xa795ff))
    }
}
fn muzzle(pen: &mut Pen, q: &Puppet, joy: f32, sad: f32) {
    const R: f32 = 42.;
    const TOP: f32 = -48.;
    let r = &q.rig;
    let (big, open) = (1. + r.big.at, r.open.at.clamp(0., 1.1));
    for s in [-1., 1.] {
        let (x, y, n) = ball(q, s * 25.5, 6.5, R);
        let cheek = dot(x, TOP + y, 5.2 * n, 2.9);
        pen.flat(&cheek, alpha(0xff606e, 0.36 + joy * 0.24))
    }
    for s in [-1., 1.] {
        let (x, y, n) = ball(q, s * 17.5, -1., R);
        let ey = TOP + y;
        let (w, h) = (4.2 * big * n, (5.7 * big * open).max(0.9));
        if joy > 0.5 || open < 0.35 {
            let bow = if joy > 0.5 { -4.6 * joy } else { 2.4 };
            pen.line(&arc(x, ey - bow * 0.4, 5.2 * n, bow), 2.6, &[INK], (0., 1.));
            continue;
        }
        let dark = [solid(0x4b2b52), solid(0x2b1733)];
        pen.fill(&blob(x, ey, w, h, 0.6), &dark, (ey - 5., ey + 5.));
        let shine = dot(
            x - 1.2 + r.look.at * 0.5,
            ey - h * 0.4,
            1.6 * n,
            1.7 * open.min(1.),
        );
        pen.flat(&shine, alpha(0xffffff, 0.95));
        if sad > 0.05 {
            let lid = Put {
                to: [x, ey],
                turn: s * sad * 0.4,
                ..Default::default()
            };
            pen.put(lid, |pen| {
                let lid = blob(0., -h - 3.7 + sad * 3.4, w + 3.2, 3.6, 0.7);
                pen.flat(&lid, solid(0xffbf86))
            })
        }
    }
    let (mx, my, mn) = ball(q, 0., 3.6, R);
    let (ny, talk) = (TOP + my, r.talk.at.clamp(0., 1.));
    if talk > 0.06 {
        let mouth = blob(mx, ny + 3.4 + talk * 1.8, 2.9, 0.7 + talk * 3.4, 0.62);
        pen.fill(
            &mouth,
            &[solid(0x7c2a3f), solid(0xd9566a)],
            (ny + 2., ny + 10.),
        )
    }
    pen.flat(&blob(mx, ny - 0.4, 2., 1.35, 0.7), solid(0xe8636a));
    let bow = mix(mix(1.6, 2.4, joy), -1., sad);
    let low = ny + 2.1 + if sad > 0.3 { 1.6 } else { 0. };
    for s in [-1., 1.] {
        let line = arc(mx + s * 2.5 * mn, low, 2.5, bow);
        pen.line(&line, 1.5, &[INK], (0., 1.))
    }
}
/// Dos zetas que suben y se van.
fn zeds(pen: &mut Pen, q: &Puppet, x: f32, y: f32, color: u32) {
    let seen = pen.seen;
    for i in 0..2 {
        let p = (q.t * 0.28 + i as f32 * 0.5).fract();
        let s = 2. + p * 3.4;
        let (l, t) = (x + p * 12. + (p * 7.).sin() * 2. - s, y - p * 22. - s);
        let (r, d) = (l + 2. * s, t + 2. * s);
        pen.seen = seen * (p * std::f32::consts::PI).sin() * 0.9;
        let line = [l, t, l, t, r, t, r, t, r, t, l, d, l, d, l, d, r, d, r, d];
        pen.line(&line, 1.7, &[color], (0., 1.))
    }
    pen.seen = seen
}
/// Cuántos «pasos» entran en el alto: la antena del robot y el salto piden lugar arriba.
pub const TALL: f32 = 112.;
/// La dibuja entera, parada en `foot` y con ese alto.
pub fn paint(b: &Canvas, q: &Puppet, t: &Theme, foot: [f32; 2], tall: f32) {
    let k = tall / TALL;
    let m = [k, 0., 0., k, foot[0], foot[1]];
    cast(&mut Pen { b, m, seen: 1. }, q, t, false)
}
/// Solo la cara, en un cuadrado con ese medio y ese lado: a este tamaño el cuerpo es una mancha.
/// `seen` de 0 a 1.
pub fn face(b: &Canvas, q: &Puppet, t: &Theme, at: [f32; 2], side: f32, seen: f32) {
    let (k, middle) = match q.who {
        Who::Robot => (side / 88., -68.),
        Who::Cat => (side / 80., -58.),
    };
    let m = [k, 0., 0., k, at[0], at[1] - middle * k];
    cast(&mut Pen { b, m, seen }, q, t, true)
}
fn cast(pen: &mut Pen, q: &Puppet, t: &Theme, small: bool) {
    match q.who {
        Who::Robot => robot(pen, q, t, small),
        Who::Cat => cat(pen, q, small),
    }
}
