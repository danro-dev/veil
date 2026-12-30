//! Materia dibujada por código. Cada figura se mide por su distancia al borde: de ahí salen el filo
//! suave, el bisel, la sombra y el hueco. La luz viene siempre de arriba. Aquí no hay ventanas ni
//! letras: solo puntos, para poder pintar una capa una vez y guardarla.
use std::f32::consts::TAU;

/// Rojo, verde, azul y opacidad, de 0 a 1.
pub type Color = [f32; 4];
pub type At = [f32; 2];

pub const WHITE: Color = [1., 1., 1., 1.];
pub const BLACK: Color = [0., 0., 0., 1.];

/// De un color de la paleta, `0xAARRGGBB`.
pub const fn rgb(c: u32) -> Color {
    [
        ((c >> 16) & 255) as f32 / 255.,
        ((c >> 8) & 255) as f32 / 255.,
        (c & 255) as f32 / 255.,
        1.,
    ]
}
/// Con otra opacidad.
pub const fn thin(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], a]
}
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
/// Más claro o más oscuro, sin tocar la opacidad.
pub fn lit(c: Color, k: f32) -> Color {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}
/// Cuánto se ve de claro, de 0 a 1.
pub fn light(c: Color) -> f32 {
    c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114
}
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Lugar de `v` entre dos bordes, de 0 a 1.
pub fn part(from: f32, to: f32, v: f32) -> f32 {
    ((v - from) / (to - from)).clamp(0., 1.)
}
/// Color en una escala de paradas.
pub fn ramp(stops: &[(f32, Color)], t: f32) -> Color {
    let mut last = stops[0];
    for s in stops {
        if t <= s.0 {
            return mix(last.1, s.1, part(last.0, s.0.max(last.0 + 1e-4), t));
        }
        last = *s
    }
    last.1
}
fn length(p: At) -> f32 {
    (p[0] * p[0] + p[1] * p[1]).sqrt()
}
fn sub(a: At, b: At) -> At {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: At, b: At) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
/// Punto a esta distancia del centro, en vueltas desde las doce.
pub fn around(c: At, r: f32, turn: f32) -> At {
    let a = turn * TAU;
    [c[0] + a.sin() * r, c[1] - a.cos() * r]
}
/// En qué vuelta queda un punto mirado desde el centro, de 0 a 1 desde las doce.
pub fn turn_of(c: At, p: At) -> f32 {
    ((p[0] - c[0]).atan2(c[1] - p[1]) / TAU).rem_euclid(1.)
}

#[derive(Clone, Copy)]
pub enum Form<'a> {
    /// Rectángulo y radio de sus esquinas.
    Box([f32; 4], f32),
    Disc(At, f32),
    /// Centro, radio del medio y ancho.
    Ring(At, f32, f32),
    /// Trazo de puntas redondas.
    Line(At, At, f32),
    /// Trazo que se afina: cada punta con su radio.
    Cone(At, f32, At, f32),
    /// Centro, radio, ancho, vuelta en que empieza y cuánto recorre.
    Arc(At, f32, f32, [f32; 2]),
    /// Un disco mordido por otro, y cuánto se redondean las dos puntas.
    Moon((At, f32), (At, f32), f32),
    /// Figura cerrada y cuánto se redondea.
    Poly(&'a [At], f32),
}
impl Form<'_> {
    /// Distancia al borde: negativa adentro.
    pub fn far(&self, p: At) -> f32 {
        match *self {
            Form::Box([x, y, w, h], r) => {
                let r = r.min(w / 2.).min(h / 2.);
                let q = [
                    (p[0] - x - w / 2.).abs() - w / 2. + r,
                    (p[1] - y - h / 2.).abs() - h / 2. + r,
                ];
                length([q[0].max(0.), q[1].max(0.)]) + q[0].max(q[1]).min(0.) - r
            }
            Form::Disc(c, r) => length(sub(p, c)) - r,
            Form::Ring(c, r, w) => (length(sub(p, c)) - r).abs() - w / 2.,
            Form::Line(a, b, w) => {
                let (pa, ba) = (sub(p, a), sub(b, a));
                let h = (dot(pa, ba) / dot(ba, ba).max(1e-6)).clamp(0., 1.);
                length([pa[0] - ba[0] * h, pa[1] - ba[1] * h]) - w / 2.
            }
            Form::Cone(a, ra, b, rb) => {
                let ba = sub(b, a);
                let (l2, rr) = (dot(ba, ba).max(1e-6), ra - rb);
                let (a2, il2) = (l2 - rr * rr, 1. / l2);
                let pa = sub(p, a);
                let y = dot(pa, ba);
                let z = y - l2;
                let x = [pa[0] * l2 - ba[0] * y, pa[1] * l2 - ba[1] * y];
                let x2 = dot(x, x);
                let (y2, z2) = (y * y * l2, z * z * l2);
                let k = rr.signum() * rr * rr * x2;
                if z.signum() * a2 * z2 > k {
                    (x2 + z2).sqrt() * il2 - rb
                } else if y.signum() * a2 * y2 < k {
                    (x2 + y2).sqrt() * il2 - ra
                } else {
                    ((x2 * a2 * il2).max(0.).sqrt() + y * rr) * il2 - ra
                }
            }
            Form::Arc(c, r, w, [from, sweep]) => {
                let t = (turn_of(c, p) - from).rem_euclid(1.);
                if t <= sweep {
                    return (length(sub(p, c)) - r).abs() - w / 2.;
                }
                let end = |turn: f32| length(sub(p, around(c, r, turn)));
                end(from).min(end(from + sweep)) - w / 2.
            }
            Form::Moon((c, ra), (bite, rb), round) => {
                // Se afina hacia adentro y se vuelve a engordar: la distancia a la punta es la de
                // verdad, y por eso queda roma en vez de estirarse en un pico.
                let (ra, rb) = (ra - round, rb + round);
                let to = sub(bite, c);
                let d = length(to).max(1e-6);
                let e = [to[0] / d, to[1] / d];
                let q = sub(p, c);
                let (x, y) = (dot(q, e), (q[1] * e[0] - q[0] * e[1]).abs());
                let a = (ra * ra - rb * rb + d * d) / (2. * d);
                let b = (ra * ra - a * a).max(0.).sqrt();
                let far = if d * (x * b - y * a) > d * d * (b - y).max(0.) {
                    length([x - a, y - b])
                } else {
                    (length([x, y]) - ra).max(rb - length([x - d, y]))
                };
                far - round
            }
            Form::Poly(v, r) => {
                let mut d = f32::MAX;
                let mut s = 1.;
                let mut j = v.len() - 1;
                for i in 0..v.len() {
                    let (e, w) = (sub(v[j], v[i]), sub(p, v[i]));
                    let h = (dot(w, e) / dot(e, e).max(1e-6)).clamp(0., 1.);
                    let b = [w[0] - e[0] * h, w[1] - e[1] * h];
                    d = d.min(dot(b, b));
                    let (a, c) = (p[1] >= v[i][1], p[1] < v[j][1]);
                    let o = e[0] * w[1] > e[1] * w[0];
                    if a && c && o || !a && !c && !o {
                        s = -s
                    }
                    j = i
                }
                s * d.sqrt() - r
            }
        }
    }
    fn bounds(&self) -> [f32; 4] {
        let around = |c: At, r: f32| [c[0] - r, c[1] - r, c[0] + r, c[1] + r];
        let join = |a: [f32; 4], b: [f32; 4]| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        };
        match *self {
            Form::Box([x, y, w, h], _) => [x, y, x + w, y + h],
            Form::Disc(c, r) | Form::Moon((c, r), ..) => around(c, r),
            Form::Ring(c, r, w) | Form::Arc(c, r, w, _) => around(c, r + w / 2.),
            Form::Line(a, b, w) => join(around(a, w / 2.), around(b, w / 2.)),
            Form::Cone(a, ra, b, rb) => join(around(a, ra), around(b, rb)),
            Form::Poly(v, r) => {
                let first = around(v[0], r);
                v.iter().fold(first, |all, p| join(all, around(*p, r)))
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Sin pintar: las pruebas de medidas no necesitan los puntos.
    pub static DRY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Una lámina transparente en unidades, con la escala de la pantalla.
pub struct Slab {
    pub w: i32,
    pub h: i32,
    k: f32,
    /// Ya multiplicados por su opacidad.
    px: Vec<Color>,
    /// Giro: seno, coseno y centro.
    turn: Option<([f32; 2], At)>,
}
impl Slab {
    pub fn new([w, h]: [i32; 2], k: f32) -> Self {
        let size = [w, h].map(|v| ((v as f32 * k).round() as i32).max(1));
        Self {
            w: size[0],
            h: size[1],
            k,
            px: vec![[0.; 4]; (size[0] * size[1]) as usize],
            turn: None,
        }
    }
    /// Lo que se pinte adentro queda girado, en vueltas, alrededor de un punto.
    pub fn turned(&mut self, c: At, turns: f32, f: impl FnOnce(&mut Self)) {
        let a = turns * TAU;
        let old = self.turn.replace(([a.sin(), a.cos()], c));
        f(self);
        self.turn = old
    }
    /// Recorre los puntos de un recuadro, con su lugar en unidades.
    fn each(&mut self, [l, t, r, b]: [f32; 4], f: impl Fn(At, &mut Color) + Sync) {
        #[cfg(test)]
        if DRY.get() {
            return;
        }
        let k = self.k;
        let (mut l, mut t, mut r, mut b) = (l, t, r, b);
        if let Some(([s, c], o)) = self.turn {
            let corners = [[l, t], [r, t], [r, b], [l, b]].map(|p| {
                let d = sub(p, o);
                [o[0] + d[0] * c - d[1] * s, o[1] + d[0] * s + d[1] * c]
            });
            (l, t, r, b) = corners.iter().fold(
                (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
                |(l, t, r, b), p| (l.min(p[0]), t.min(p[1]), r.max(p[0]), b.max(p[1])),
            )
        }
        let from = [l, t].map(|v| ((v * k).floor() as i32 - 1).max(0));
        let to = [
            ((r * k).ceil() as i32 + 1).min(self.w),
            ((b * k).ceil() as i32 + 1).min(self.h),
        ];
        if to[0] <= from[0] || to[1] <= from[1] {
            return;
        }
        let (wide, turn) = (self.w as usize, self.turn);
        let row = |y: i32, line: &mut [Color]| {
            for x in from[0]..to[0] {
                let mut p = [(x as f32 + 0.5) / k, (y as f32 + 0.5) / k];
                if let Some(([s, c], o)) = turn {
                    let d = sub(p, o);
                    p = [o[0] + d[0] * c + d[1] * s, o[1] - d[0] * s + d[1] * c]
                }
                f(p, &mut line[x as usize])
            }
        };
        let rows = &mut self.px[from[1] as usize * wide..to[1] as usize * wide];
        let tall = (to[1] - from[1]) as usize;
        // Lo grande se reparte: una capa entera se pinta de una vez, mientras alguien espera.
        if tall * (to[0] - from[0]) as usize > 30_000 {
            let each = tall.div_ceil(4);
            std::thread::scope(|s| {
                for (i, part) in rows.chunks_mut(each * wide).enumerate() {
                    let row = &row;
                    s.spawn(move || {
                        for (n, line) in part.chunks_mut(wide).enumerate() {
                            row(from[1] + (i * each + n) as i32, line)
                        }
                    });
                }
            })
        } else {
            for (n, line) in rows.chunks_mut(wide).enumerate() {
                row(from[1] + n as i32, line)
            }
        }
    }
    /// Rellena una figura. El color depende del lugar y de lo adentro que se esté.
    pub fn fill(&mut self, s: Form, paint: impl Fn(At, f32) -> Color + Sync) {
        let k = self.k;
        self.each(s.bounds(), |p, px| {
            let d = s.far(p);
            let a = (0.5 - d * k).clamp(0., 1.);
            if a > 0. {
                over(px, paint(p, d), a)
            }
        })
    }
    /// Rellena lo que una figura tiene y otra no.
    pub fn minus(&mut self, s: Form, not: Form, paint: impl Fn(At, f32) -> Color + Sync) {
        let k = self.k;
        self.each(s.bounds(), |p, px| {
            let d = s.far(p);
            let a = (0.5 - d * k).clamp(0., 1.) * (0.5 + not.far(p) * k).clamp(0., 1.);
            if a > 0. {
                over(px, paint(p, d), a)
            }
        })
    }
    pub fn flat(&mut self, s: Form, c: Color) {
        self.fill(s, |_, _| c)
    }
    /// De un color arriba a otro abajo.
    pub fn down(&mut self, s: Form, a: Color, b: Color) {
        let [_, top, _, low] = s.bounds();
        self.fill(s, |p, _| mix(a, b, part(top, low, p[1])))
    }
    /// Sombra de una figura, corrida y difusa.
    pub fn shadow(&mut self, s: Form, [dx, dy]: At, blur: f32, c: Color) {
        let [l, t, r, b] = s.bounds();
        let area = [l + dx - blur, t + dy - blur, r + dx + blur, b + dy + blur];
        self.each(area, |p, px| {
            let d = s.far([p[0] - dx, p[1] - dy]);
            let a = ease(0.5 - d / (2. * blur));
            if a > 0. {
                over(px, c, a)
            }
        })
    }
    /// Sombra de lo que cae sobre otra cosa: solo se ve dentro de `on`.
    pub fn cast(&mut self, s: Form, on: Form, [dx, dy]: At, blur: f32, c: Color) {
        let [l, t, r, b] = s.bounds();
        let k = self.k;
        let area = [l + dx - blur, t + dy - blur, r + dx + blur, b + dy + blur];
        self.each(area, |p, px| {
            let a = ease(0.5 - s.far([p[0] - dx, p[1] - dy]) / (2. * blur));
            let a = a * (0.5 - on.far(p) * k).clamp(0., 1.);
            if a > 0. {
                over(px, c, a)
            }
        })
    }
    /// Sombra hacia adentro: lo que está hundido.
    pub fn sunk(&mut self, s: Form, [dx, dy]: At, blur: f32, c: Color) {
        let k = self.k;
        self.each(s.bounds(), |p, px| {
            let a = (0.5 - s.far(p) * k).clamp(0., 1.);
            if a > 0. {
                let deep = -s.far([p[0] - dx, p[1] - dy]);
                let t = (1. - deep / blur).clamp(0., 1.);
                over(px, c, a * t * t)
            }
        })
    }
    /// Luz que sale de una figura.
    pub fn glow(&mut self, s: Form, blur: f32, c: Color) {
        let [l, t, r, b] = s.bounds();
        self.each([l - blur, t - blur, r + blur, b + blur], |p, px| {
            let a = (1. - s.far(p).max(0.) / blur).clamp(0., 1.);
            if a > 0. {
                over(px, c, a * a * a)
            }
        })
    }
    /// Filo de un borde: claro donde mira a la luz y oscuro donde le da la espalda.
    pub fn bevel(&mut self, s: Form, width: f32, up: Color, down: Color) {
        let k = self.k;
        self.each(s.bounds(), |p, px| {
            let d = s.far(p);
            let a = (0.5 - d * k).clamp(0., 1.) * (1. + d / width).clamp(0., 1.);
            if a > 0. {
                let e = 0.35;
                let n = [
                    s.far([p[0] + e, p[1]]) - s.far([p[0] - e, p[1]]),
                    s.far([p[0], p[1] + e]) - s.far([p[0], p[1] - e]),
                ];
                let long = length(n).max(1e-4);
                // Un poco desde la izquierda: el borde derecho no queda igual que el izquierdo.
                let l = (-n[1] * 0.94 - n[0] * 0.34) / long;
                let c = if l > 0. { up } else { down };
                over(px, c, a * l.abs())
            }
        })
    }
    /// Puntos listos para el lienzo: azul, verde, rojo y opacidad.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for (i, p) in self.px.iter().enumerate() {
            if p[3] <= 0. {
                out.extend([0; 4]);
                continue;
            }
            let (x, y) = ((i as i32) % self.w, (i as i32) / self.w);
            // Un degradado largo sin esto se ve a franjas.
            let d = hash(x, y);
            let a = (p[3] * 255. + 0.5).min(255.);
            let v = |c: f32| (c * 255. + d).min(a) as u8;
            out.extend([v(p[2]), v(p[1]), v(p[0]), a as u8])
        }
        out
    }
}
/// Puntos ya listos para el lienzo, uno por píxel: una capa guardada.
#[derive(Clone, Default)]
pub struct Film {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}
impl Film {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            w,
            h,
            data: vec![0; (w.max(0) * h.max(0) * 4) as usize],
        }
    }
    pub fn size(&self) -> [i32; 2] {
        [self.w, self.h]
    }
    /// Pone otra encima, con la esquina en este píxel.
    pub fn lay(&mut self, top: &Film, x: i32, y: i32, alpha: f32) {
        let k = (alpha.clamp(0., 1.) * 256.) as u32;
        let (from, to) = (x.max(0), (x + top.w).min(self.w));
        if to <= from || k == 0 {
            return;
        }
        for line in y.max(0)..(y + top.h).min(self.h) {
            let a = ((line - y) * top.w + from - x) as usize * 4;
            let b = (line * self.w + from) as usize * 4;
            let long = (to - from) as usize * 4;
            let under = self.data[b..b + long].as_chunks_mut::<4>().0;
            for (p, q) in under
                .iter_mut()
                .zip(top.data[a..a + long].as_chunks::<4>().0)
            {
                if q[3] == 0 {
                    continue;
                }
                let keep = 255 - u32::from(q[3]) * k / 256;
                for i in 0..4 {
                    let low = (u32::from(p[i]) * keep + 127) / 255;
                    p[i] = (u32::from(q[i]) * k / 256 + low).min(255) as u8
                }
            }
        }
    }
    /// La misma con otro alto: lo que se ve de una tarjeta mientras gira.
    pub fn squash(&self, h: i32) -> Film {
        let mut out = Film::new(self.w, h);
        let k = self.h as f32 / h.max(1) as f32;
        for y in 0..h {
            let (a, b) = (y as f32 * k, ((y + 1) as f32 * k).min(self.h as f32));
            let (from, to) = (a as i32, (b.ceil() as i32).clamp(a as i32 + 1, self.h));
            for x in 0..self.w * 4 {
                let mut sum = 0u32;
                for line in from..to {
                    sum += u32::from(self.data[(line * self.w * 4 + x) as usize])
                }
                out.data[(y * self.w * 4 + x) as usize] = (sum / (to - from) as u32) as u8
            }
        }
        out
    }
    /// Un pedazo de alto a alto.
    pub fn band(&self, from: i32, to: i32) -> Film {
        let (from, to) = (from.clamp(0, self.h), to.clamp(0, self.h));
        let row = self.w as usize * 4;
        Film {
            w: self.w,
            h: (to - from).max(0),
            data: self.data[from as usize * row..to.max(from) as usize * row].to_vec(),
        }
    }
    /// Lo mismo en un solo color y desenfocado: la luz que echa algo encendido, o su sombra.
    pub fn haze(&self, radius: i32, c: Color) -> Film {
        let (w, h) = (self.w as usize, self.h as usize);
        let mut a: Vec<f32> = self.data.chunks(4).map(|p| f32::from(p[3])).collect();
        let r = radius.max(1) as usize;
        let mut line = vec![0.; w.max(h)];
        for _ in 0..2 {
            for y in 0..h {
                smear(&mut a, y * w, 1, w, r, &mut line)
            }
            for x in 0..w {
                smear(&mut a, x, w, h, r, &mut line)
            }
        }
        let mut data = Vec::with_capacity(a.len() * 4);
        for v in a {
            let v = v * c[3];
            data.extend([c[2] * v, c[1] * v, c[0] * v, v].map(|v| v.clamp(0., 255.) as u8))
        }
        Film {
            w: self.w,
            h: self.h,
            data,
        }
    }
    /// La oscurece, como si le diera menos la luz.
    pub fn shade(&mut self, k: f32) {
        let keep = ((1. - k).clamp(0., 1.) * 256.) as u32;
        for p in self.data.as_chunks_mut::<4>().0 {
            for c in &mut p[..3] {
                *c = (u32::from(*c) * keep / 256) as u8
            }
        }
    }
    /// Deja solo lo que cubre otra capa del mismo tamaño.
    pub fn mask(&mut self, by: &Film) {
        let list = by.data.as_chunks::<4>().0;
        for (p, m) in self.data.as_chunks_mut::<4>().0.iter_mut().zip(list) {
            if m[3] < 255 {
                *p = p.map(|v| (u16::from(v) * u16::from(m[3]) / 255) as u8)
            }
        }
    }
}
impl Slab {
    pub fn film(&self) -> Film {
        Film {
            w: self.w,
            h: self.h,
            data: self.bytes(),
        }
    }
}
fn over(px: &mut Color, c: Color, a: f32) {
    let a = a * c[3];
    let keep = 1. - a;
    *px = [
        c[0].clamp(0., 1.) * a + px[0] * keep,
        c[1].clamp(0., 1.) * a + px[1] * keep,
        c[2].clamp(0., 1.) * a + px[2] * keep,
        a + px[3] * keep,
    ]
}

/// Promedio corrido de una fila o de una columna.
fn smear(a: &mut [f32], start: usize, step: usize, n: usize, r: usize, line: &mut [f32]) {
    for i in 0..n {
        line[i] = a[start + i * step]
    }
    let mut sum: f32 = line[..r.min(n)].iter().sum();
    for i in 0..n {
        if i + r < n {
            sum += line[i + r]
        }
        if i > r {
            sum -= line[i - r - 1]
        }
        a[start + i * step] = sum / (2 * r + 1) as f32
    }
}

/// Siempre lo mismo para el mismo punto, de 0 a 1.
pub fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(0x9e37_79b1)
        .wrapping_add((y as u32).wrapping_mul(0x85eb_ca77));
    n ^= n >> 15;
    n = n.wrapping_mul(0x2c1b_3c6d);
    n ^= n >> 12;
    (n >> 8) as f32 / 16_777_216.
}
/// Ruido suave, de 0 a 1.
pub fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (ease(x - i), ease(y - j));
    let (i, j) = (i as i32, j as i32);
    let top = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u;
    let low = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * u;
    top + (low - top) * v
}
/// Varias capas de ruido, cada una más fina.
pub fn fog(x: f32, y: f32, layers: i32) -> f32 {
    let (mut sum, mut k, mut size) = (0., 0.5, 1.);
    for i in 0..layers {
        let shift = i as f32 * 17.3;
        sum += noise(x * size + shift, y * size - shift) * k;
        size *= 2.03;
        k *= 0.5
    }
    sum / (1. - 0.5f32.powi(layers))
}

/// Vetas a lo largo, con sus poros.
pub fn wood([x, y]: At, dark: Color, pale: Color) -> Color {
    let bend = fog(x * 0.011, y * 0.035, 3) * 9.;
    let ring = ((y * 0.13 + bend) * 1.9).sin() * 0.5 + 0.5;
    let fine = noise(x * 0.05 + 40., y * 2.1);
    let pore = part(0.74, 0.95, noise(x * 0.11, y * 2.9 + 9.));
    let c = mix(dark, pale, ring * 0.5 + fine * 0.4);
    lit(c, 1.02 - pore * 0.22)
}
/// Metal cepillado de lado a lado.
pub fn brushed([x, y]: At, base: Color) -> Color {
    let grain = noise(x * 0.035, y * 2.6) * 0.6 + noise(x * 0.12 + 7., y * 5.1) * 0.4;
    lit(base, 0.955 + grain * 0.09)
}
/// Metal torneado: los brillos salen del centro, como en una perilla.
pub fn spun(c: At, p: At, base: Color) -> Color {
    let a = turn_of(c, p);
    let r = length(sub(p, c));
    let shine = |at: f32, tight: f32| {
        let d = ((a - at + 0.5).rem_euclid(1.) - 0.5).abs();
        (1. - d / tight).max(0.).powi(2)
    };
    let streak = noise(a * 90., 3.) * 0.05 + noise(r * 2.4, 11.) * 0.07;
    let k = 0.8 + 0.42 * shine(0.06, 0.2) + 0.3 * shine(0.56, 0.2) - 0.1 * shine(0.31, 0.12);
    lit(base, k + streak - 0.05)
}
/// Papel: fibras apenas visibles y un tono que no es parejo.
pub fn paper([x, y]: At, base: Color) -> Color {
    let grain = noise(x * 1.7, y * 1.7) * 0.5 + noise(x * 3.9, y * 3.1) * 0.5;
    let wide = fog(x * 0.018, y * 0.018, 2);
    lit(base, 0.965 + grain * 0.035 + wide * 0.028)
}
/// Goma o plástico mate.
pub fn rubber([x, y]: At, base: Color) -> Color {
    lit(base, 0.95 + noise(x * 2.7, y * 2.7) * 0.1)
}
/// Tela gruesa, trama cruzada.
pub fn cloth([x, y]: At, base: Color) -> Color {
    let weave = ((x * 2.2).sin() * (y * 2.2).sin()) * 0.05;
    lit(base, 0.95 + weave + noise(x * 1.3, y * 1.3) * 0.1)
}
/// Una imagen cuadrada de cuatro bytes por punto, en azul, verde y rojo. `u` y `v` van de 0 a 1.
pub fn sample(data: &[u8], [w, h]: [i32; 2], u: f32, v: f32) -> Color {
    if w < 1 || h < 1 || data.len() < (w * h * 4) as usize {
        return thin(BLACK, 0.);
    }
    let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let at = |x: f32, y: f32| {
        let (x, y) = ((x as i32).clamp(0, w - 1), (y as i32).clamp(0, h - 1));
        let p = &data[((y * w + x) * 4) as usize..][..4];
        [p[2], p[1], p[0], 255].map(|v| f32::from(v) / 255.)
    };
    let top = mix(at(i, j), at(i + 1., j), x - i);
    let low = mix(at(i, j + 1.), at(i + 1., j + 1.), x - i);
    mix(top, low, y - j)
}
/// Curva suave que pasa cerca de estos puntos, cerrada, para dibujar siluetas.
pub fn smooth(points: &[At]) -> Vec<At> {
    let n = points.len();
    let mut out = Vec::with_capacity(n * 6);
    for i in 0..n {
        let p = |k: usize| points[(i + k) % n];
        let (a, b, c, d) = (p(0), p(1), p(2), p(3));
        for s in 0..6 {
            let t = s as f32 / 6.;
            let (t2, t3) = (t * t, t * t * t);
            out.push(std::array::from_fn(|i| {
                0.5 * (2. * b[i]
                    + (c[i] - a[i]) * t
                    + (2. * a[i] - 5. * b[i] + 4. * c[i] - d[i]) * t2
                    + (3. * b[i] - a[i] - 3. * c[i] + d[i]) * t3)
            }))
        }
    }
    out
}
#[test]
fn distances_and_paint() {
    let far = |f: Form, p| (f.far(p) * 100.).round() / 100.;
    let plate = Form::Box([10., 10., 40., 20.], 5.);
    assert_eq!(
        (far(plate, [30., 20.]), far(plate, [60., 20.])),
        (-10., 10.)
    );
    assert_eq!(far(Form::Line([0., 0.], [10., 0.], 2.), [5., 4.]), 3.);
    assert_eq!(far(Form::Cone([0., 0.], 2., [10., 0.], 1.), [-5., 0.]), 3.);
    let square = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]];
    assert_eq!(far(Form::Poly(&square, 0.), [5., 5.]), -5.);
    assert_eq!(far(Form::Poly(&square, 1.), [15., 5.]), 4.);
    let quarter = Form::Arc([0., 0.], 10., 2., [0., 0.25]);
    assert_eq!(
        (far(quarter, [10., 0.]), far(quarter, [0., 13.]).floor()),
        (-1., 15.)
    );
    let mut s = Slab::new([20, 10], 1.5);
    s.flat(Form::Box([0., 0., 20., 10.], 0.), rgb(0x336699));
    let data = s.bytes();
    assert_eq!((s.w, s.h, data.len()), (30, 15, 30 * 15 * 4));
    assert_eq!(data[3], 255);
    // Nunca más color que opacidad: así lo espera el lienzo.
    let mut s = Slab::new([20, 10], 1.5);
    s.flat(Form::Disc([10., 5.], 4.), rgb(0x336699));
    assert!(s
        .bytes()
        .chunks(4)
        .all(|p| p[..3].iter().all(|v| *v <= p[3])));
}
