//! Cómo se viste un icono: la placa, su color y lo que lleva encima, sea un signo de `signs.rs` o
//! el icono de siempre. Se calcula una vez por icono, en el hilo que los lee, y queda guardado.
use crate::{
    draw::{self, Canvas, Track},
    signs,
    theme::mix,
    themes,
    tone::{at, gray, split, turn},
};
use std::collections::BTreeMap;

pub const STYLES: [(&str, &str); 9] = [
    ("original", "Original"),
    ("gradient", "Degradado"),
    ("glass", "Cristal"),
    ("pastel", "Pastel"),
    ("clay", "Arcilla"),
    ("neon", "Neón"),
    ("outline", "Contorno"),
    ("plate", "Con placa"),
    ("mono", "Un color"),
];
pub const SHAPES: [(&str, &str); 6] = [
    ("squircle", "Superelipse"),
    ("rounded", "Redondeada"),
    ("circle", "Círculo"),
    ("flower", "Flor"),
    ("heart", "Corazón"),
    ("hexagon", "Hexágono"),
];
/// Ruta inventada de un signo, para las muestras.
pub const SAMPLE: &str = "veil:signo/";
/// Ruta inventada de un símbolo de la letra de Windows, para lo que VEIL suma al dock.
pub const GLYPH: &str = "veil:simbolo/";
const S: usize = 192;
pub type Pixels = (i32, i32, Vec<u8>);

/// Lo que una aplicación pide para sí.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    /// Se ve siempre como es.
    pub plain: bool,
    /// Su propio icono, aunque haya un signo para ella.
    pub icon: bool,
    pub sign: Option<&'static str>,
    pub color: Option<u32>,
}
impl Mark {
    pub fn read(text: &str) -> Option<Self> {
        let mut out = Self::default();
        for word in text.split_whitespace() {
            match word {
                "original" => out.plain = true,
                "icono" => out.icon = true,
                word => match signs::SIGNS.iter().find(|s| s.0 == word) {
                    Some(s) => out.sign = Some(s.0),
                    None => out.color = Some(themes::hex(word)?),
                },
            }
        }
        Some(out)
    }
    pub fn text(&self) -> String {
        let mut out = vec![];
        if self.plain {
            out.push("original".to_owned())
        } else if self.icon {
            out.push("icono".into())
        }
        out.extend(self.sign.map(String::from));
        out.extend(self.color.map(themes::text));
        out.join(" ")
    }
}
pub fn valid_marks(marks: &BTreeMap<String, String>) -> bool {
    let ok = |v: &String| v.len() <= 60 && Mark::read(v).is_some();
    marks.len() <= 500 && marks.values().all(ok)
}

/// Qué icono lleva cada aplicación y con qué estilo.
#[derive(Clone, Default, PartialEq)]
pub struct IconLook {
    /// Uno de `STYLES`. Vacío es el original.
    pub style: String,
    pub shape: String,
    /// `icon`, `accent`, `theme` o un color propio. Vacío es el acento.
    pub color: String,
    /// Parte de la placa que ocupa lo de adentro. Cero es la de siempre.
    pub scale: f32,
    pub signs: bool,
    /// Colores del tema: texto, placa lisa, acento, segundo y fondo.
    pub ink: u32,
    pub plate: u32,
    pub accent: u32,
    pub second: u32,
    pub ground: u32,
    /// Archivo propio por ruta de la aplicación.
    pub own: BTreeMap<String, String>,
    /// Signo y color propios por ruta.
    pub marks: BTreeMap<String, String>,
}
impl IconLook {
    pub fn of(c: &crate::Config, t: &crate::Theme) -> Self {
        Self {
            style: c.icon_style.clone(),
            shape: c.icon_shape.clone(),
            color: c.icon_color.clone(),
            scale: c.icon_scale,
            signs: c.icon_signs,
            ink: t.fg,
            plate: mix(t.bg, t.accent, 0.26),
            accent: t.accent,
            second: t.second,
            ground: t.bg | 0xff00_0000,
            ..Default::default()
        }
    }
    /// Olvida lo que su estilo no usa: con los iconos originales, otro color de tema no cambia nada.
    pub fn trim(&mut self) {
        let marked = self.marks.values().any(|v| !v.starts_with("original"));
        match self.style.as_str() {
            "" | "original" => {
                *self = Self {
                    own: std::mem::take(&mut self.own),
                    marks: std::mem::take(&mut self.marks),
                    signs: self.signs,
                    ..Default::default()
                }
            }
            "mono" if !marked => {
                (self.plate, self.accent, self.second, self.ground) = (0, 0, 0, 0);
                (self.scale, self.shape, self.color) = (0., String::new(), String::new())
            }
            _ => {}
        }
    }
    /// Lo que necesita el hilo que lee para un solo icono.
    pub fn just(&self, path: &str) -> Self {
        let mark = self.marks.get_key_value(path);
        Self {
            own: BTreeMap::new(),
            marks: mark
                .map(|(k, v)| (k.clone(), v.clone()))
                .into_iter()
                .collect(),
            ..self.clone()
        }
    }
    /// Viste un icono. `own` avisa que la imagen la eligió la persona: no se cambia por un signo.
    pub fn wear(&self, path: &str, found: Option<Pixels>, own: bool) -> Option<Pixels> {
        let sample = path.strip_prefix(SAMPLE);
        let glyph = path.strip_prefix(GLYPH);
        let mark = self.marks.get(path).and_then(|v| Mark::read(v));
        let mark = mark.unwrap_or_default();
        let raw = matches!(self.style.as_str(), "" | "original");
        if mark.plain || raw && mark.sign.is_none() && sample.is_none() && glyph.is_none() {
            return found;
        }
        if raw {
            // Un dibujo elegido a mano se ve aunque los demás iconos sean los de siempre.
            let look = Self {
                style: "gradient".into(),
                shape: "squircle".into(),
                color: "icon".into(),
                scale: 0.,
                ..self.clone()
            };
            return look.wear(path, found, own);
        }
        let known = || signs::category(&[path]).filter(|_| self.signs && !own && !mark.icon);
        let sign = sample.or(mark.sign).or_else(known);
        let sign = sign.and_then(|id| Some((signs::SIGNS.iter().find(|s| s.0 == id)?.0, id)));
        let sign = sign.map(|s| s.0);
        if sign.is_none() && found.is_none() && glyph.is_none() {
            return None;
        }
        let style = self.style.as_str();
        if style == "mono" {
            return Some(match (sign, found) {
                _ if glyph.is_some() => {
                    let b = blank();
                    b.glyph(glyph?, [0, 0, S as i32, S as i32], 150, self.ink);
                    (S as i32, S as i32, b.snapshot())
                }
                (Some(id), _) => {
                    let b = blank();
                    let side = S as f32;
                    signs::draw(&b, signs::drawing(id)?, [0., 0., side], self.ink);
                    (S as i32, S as i32, b.snapshot())
                }
                (None, Some((w, h, mut data))) => {
                    draw::ink(&mut data, self.ink);
                    (w, h, data)
                }
                _ => return None,
            });
        }
        let base = mark
            .color
            .unwrap_or_else(|| self.base(path, sign, found.as_ref()));
        let scale = if self.scale > 0. { self.scale } else { 0.74 };
        let face = match glyph {
            Some(glyph) => Face::glyph(glyph, scale, &self.shape),
            None => Face::new(sign, found.as_ref(), scale, &self.shape)?,
        };
        let mut b = Board::new();
        let form = Form::new(&self.shape, if style == "neon" { 16. } else { 10. });
        match style {
            "glass" => self.glass(&mut b, &form, &face, base),
            "pastel" => self.pastel(&mut b, &form, &face, base),
            "neon" => self.neon(&mut b, &form, &face, base),
            "clay" => self.clay(&mut b, &form, &face, base),
            "outline" => self.outline(&mut b, &form, &face, base),
            "plate" => self.flat(&mut b, &form, &face, base),
            _ => self.gradient(&mut b, &form, &face, base),
        }
        Some((S as i32, S as i32, b.done()))
    }
    /// El color del que sale la placa.
    fn base(&self, path: &str, sign: Option<&str>, found: Option<&Pixels>) -> u32 {
        match self.color.as_str() {
            "icon" => {
                let own = found.and_then(|(_, _, data)| dominant(data));
                let usual = || match sign {
                    Some(id) => Some(usual(id)),
                    None if path.starts_with(GLYPH) => Some(self.accent),
                    None => None,
                };
                own.or_else(usual).unwrap_or(0xff6b_7280)
            }
            "theme" => {
                // Una vuelta por la paleta: siempre el mismo color para la misma aplicación.
                let family = [
                    self.accent,
                    self.second,
                    turn(self.accent, 34.),
                    turn(self.second, -34.),
                    mix(self.accent, self.second, 0.5),
                ];
                let seed = path.bytes().fold(7u32, |h, b| {
                    h.wrapping_mul(31)
                        .wrapping_add(b.to_ascii_lowercase().into())
                });
                family[(seed ^ seed >> 13) as usize % family.len()]
            }
            "" | "accent" => self.accent,
            own => themes::hex(own).unwrap_or(self.accent),
        }
    }
    fn dark(&self) -> bool {
        split(self.ground)[0] < 0.6
    }
    /// El más parecido a los iconos de un teléfono: color pleno, luz arriba y signo blanco.
    fn gradient(&self, b: &mut Board, f: &Form, face: &Face, base: u32) {
        let [_, c, h] = split(base);
        let soft = gray(base);
        // El amarillo oscuro es marrón y el claro no deja leer el blanco: se corre al naranja.
        let warm = if soft {
            0.
        } else {
            (1. - ((h - 85.).abs() / 45.)).clamp(0., 1.)
        };
        let h = h - 24. * warm;
        let force = if soft {
            0.012
        } else {
            c.clamp(0.13, 0.2) + 0.03 * warm
        };
        let join = crate::tone::join;
        let top = join([0.735 + 0.065 * warm, force * 0.92, h - 6. + 14. * warm]);
        let low = join([0.545 + 0.125 * warm, force * 1.08, h + 10. - 18. * warm]);
        let deep = join([0.32, force * 0.7, h + 8.]);
        b.lay(&f.body.drop(6, 0, 5), |_, _| (deep, 0.36));
        if face.full {
            return self.photo(b, f, face);
        }
        if let Some(picture) = &face.picture {
            // Un icono de varios colores sobre su propio color se perdería: va sobre una placa clara.
            let pale = join([0.945, force * 0.22, h]);
            b.lay(&f.body, |_, y| (mix(0xffff_ffff, pale, y), 1.));
            b.lay(&f.ring(2.), |_, y| (deep, 0.1 + 0.1 * y));
            b.lay(&face.mask.blur(5).shift(0, 4), |_, _| (deep, 0.2));
            return b.picture(picture);
        }
        b.lay(&f.body, |_, y| (mix(top, low, y), 1.));
        b.lay(&f.gloss(), |_, y| {
            (0xffff_ffff, 0.17 * (1. - y * 1.6).max(0.))
        });
        b.lay(&f.ring(2.6), |_, y| {
            (0xffff_ffff, 0.46 * (1. - y).powi(2) + 0.05)
        });
        b.lay(&face.mask.blur(5).shift(0, 4), |_, _| (deep, 0.4));
        b.lay(&face.mask, |_, y| (mix(0xffff_ffff, top, 0.1 * y), 1.))
    }
    /// Un icono que ya trae su cuadrado de lado a lado toma la forma de la placa.
    fn photo(&self, b: &mut Board, f: &Form, face: &Face) {
        if let Some(picture) = &face.picture {
            b.cut(picture, &f.body);
            b.lay(&f.ring(2.6), |_, y| {
                (0xffff_ffff, 0.4 * (1. - y).powi(2) + 0.06)
            })
        }
    }
    fn glass(&self, b: &mut Board, f: &Form, face: &Face, base: u32) {
        let dark = self.dark();
        let c = if gray(base) {
            0.01
        } else {
            split(base)[1].clamp(0.09, 0.17)
        };
        let deep = at(base, 0.3, c * 0.6);
        // La sombra queda solo afuera: el vidrio deja ver lo que tiene detrás.
        let under = f.body.drop(6, 0, 5).without(&f.body);
        b.lay(&under, |_, _| (deep, if dark { 0.42 } else { 0.24 }));
        let tint = at(base, if dark { 0.66 } else { 0.8 }, c);
        b.lay(&f.body, |_, y| {
            (tint, if dark { 0.5 - 0.2 * y } else { 0.62 - 0.2 * y })
        });
        b.lay(&f.body, |_, y| {
            (0xffff_ffff, if dark { 0.13 } else { 0.42 } * (1. - y))
        });
        b.lay(&f.gloss(), |_, _| {
            (0xffff_ffff, if dark { 0.13 } else { 0.32 })
        });
        // El filo se enciende en dos puntas opuestas.
        let edge = |x: f32, y: f32| {
            let d = (x + y) / 2.;
            let near = (1. - d * 2.4).max(0.) + (d * 2.4 - 1.45).max(0.) * 0.75;
            (0xffff_ffff, (0.2 + 0.75 * near).min(0.95))
        };
        b.lay(&f.ring(3.), edge);
        if face.full {
            return self.photo(b, f, face);
        }
        b.lay(&face.mask.blur(5).shift(0, 4), |_, _| {
            (deep, if dark { 0.42 } else { 0.16 })
        });
        match &face.picture {
            Some(picture) => b.picture(picture),
            None if dark => b.lay(&face.mask, |_, y| (mix(0xffff_ffff, tint, 0.16 * y), 0.97)),
            None => {
                let strong = at(base, 0.42, if gray(base) { 0.01 } else { c.max(0.12) });
                b.lay(&face.mask, |_, _| (strong, 1.))
            }
        }
    }
    fn pastel(&self, b: &mut Board, f: &Form, face: &Face, base: u32) {
        let c = if gray(base) { 0.012 } else { 1. };
        let tone = |light: f32, chroma: f32| at(base, light, chroma * c);
        let deep = tone(0.46, 0.125);
        b.lay(&f.body.drop(6, 0, 4), |_, _| (tone(0.4, 0.08), 0.22));
        if face.full {
            return self.photo(b, f, face);
        }
        let (top, low) = (tone(0.94, 0.04), tone(0.865, 0.078));
        b.lay(&f.body, |_, y| (mix(top, low, y), 1.));
        b.lay(&f.ring(3.), |_, y| (0xffff_ffff, 0.75 * (1. - y) + 0.1));
        match &face.picture {
            Some(picture) => {
                b.lay(&face.mask.blur(5).shift(0, 3), |_, _| (deep, 0.2));
                b.picture(picture)
            }
            None => b.lay(&face.mask, |_, y| (mix(tone(0.55, 0.135), deep, y), 1.)),
        }
    }
    fn neon(&self, b: &mut Board, f: &Form, face: &Face, base: u32) {
        let c = if gray(base) { 0.02 } else { 0.2 };
        let (lit, pale) = (at(base, 0.79, c), at(base, 0.95, c * 0.3));
        let ring = f.ring(4.5);
        b.lay(&f.body, |_, y| (at(base, 0.2 - 0.06 * y, c * 0.24), 0.88));
        if let Some(picture) = face.picture.as_ref().filter(|_| face.full) {
            b.cut(picture, &f.body)
        }
        // El halo sale para los dos lados del tubo.
        b.lay(&ring.drop(9, 0, 0), |_, _| (lit, 0.95));
        b.lay(&ring.blur(3), |_, _| (lit, 0.9));
        b.lay(&ring, |_, _| (lit, 1.));
        b.lay(&f.ring(4.5).without(&f.ring(1.6)).blur(1), |_, _| {
            (pale, 0.55)
        });
        if face.full {
            return;
        }
        let halo = face.mask.blur(10);
        b.lay(&halo, |_, _| (lit, 0.75));
        match &face.picture {
            Some(picture) => b.picture(picture),
            None => {
                b.lay(&face.mask.blur(3), |_, _| (lit, 0.9));
                b.lay(&face.mask, |_, _| (pale, 1.))
            }
        }
    }
    fn clay(&self, b: &mut Board, f: &Form, face: &Face, base: u32) {
        let c = if gray(base) {
            0.012
        } else {
            split(base)[1].clamp(0.095, 0.135)
        };
        let (fill, shade) = (at(base, 0.79, c), at(base, 0.5, c * 1.15));
        b.lay(&f.body.drop(6, 2, 6), |_, _| {
            (at(base, 0.36, c * 0.8), 0.42)
        });
        if face.full {
            self.photo(b, f, face)
        } else {
            b.lay(&f.body, |_, y| (mix(at(base, 0.835, c * 0.9), fill, y), 1.))
        }
        // Blando como la arcilla: sombra que entra por abajo y luz que entra por arriba.
        let out = f.body.inverse();
        let dark = out.blur(15).shift(-8, -12).with(&f.body);
        let light = out.blur(8).shift(6, 8).with(&f.body);
        b.lay(&dark, |_, _| (shade, 0.75));
        b.lay(&light, |_, _| (0xffff_ffff, 0.85));
        if face.full {
            return;
        }
        b.lay(&face.mask.blur(5).shift(2, 5), |_, _| {
            (at(base, 0.42, c), 0.55)
        });
        match &face.picture {
            Some(picture) => b.picture(picture),
            None => {
                b.lay(&face.mask, |_, _| (0xffff_ffff, 1.));
                let low = face.mask.inverse().blur(5).shift(-2, -5).with(&face.mask);
                b.lay(&low, |_, _| (at(base, 0.78, c * 0.7), 0.6))
            }
        }
    }
    fn outline(&self, b: &mut Board, f: &Form, face: &Face, base: u32) {
        let c = if gray(base) { 0.004 } else { 0.115 };
        let line = at(base, if self.dark() { 0.86 } else { 0.42 }, c);
        b.lay(&f.body, |_, y| (line, 0.1 - 0.05 * y));
        if let Some(picture) = face.picture.as_ref().filter(|_| face.full) {
            b.cut(picture, &f.body);
            return b.lay(&f.ring(6.5), |_, _| (line, 1.));
        }
        b.lay(&f.ring(6.5), |_, _| (line, 1.));
        match &face.picture {
            Some(picture) => b.picture(picture),
            None => b.lay(&face.mask, |_, _| (line, 1.)),
        }
    }
    fn flat(&self, b: &mut Board, f: &Form, face: &Face, base: u32) {
        let plate = match self.color.as_str() {
            "" | "accent" if base == self.accent => self.plate,
            _ => mix(self.ground, base, 0.3),
        };
        b.lay(&f.body, |_, _| (plate, 1.));
        if face.full {
            return self.photo(b, f, face);
        }
        let c = if gray(base) { 0.004 } else { 0.1 };
        let ink = at(base, if self.dark() { 0.89 } else { 0.42 }, c);
        match &face.picture {
            Some(picture) => b.picture(picture),
            None => b.lay(&face.mask, |_, _| (ink, 1.)),
        }
    }
}
/// Color que se espera de cada clase cuando el icono no dice nada.
fn usual(sign: &str) -> u32 {
    let (hue, chroma) = match sign {
        "navegador" => (252., 0.16),
        "carpeta" => (78., 0.15),
        "musica" => (8., 0.18),
        "correo" => (238., 0.15),
        "chat" => (150., 0.16),
        "codigo" => (275., 0.16),
        "terminal" => (285., 0.05),
        "ajustes" => (255., 0.03),
        "fotos" => (45., 0.16),
        "video" => (25., 0.19),
        "juegos" => (300., 0.17),
        "documento" => (260., 0.16),
        "hoja" => (155., 0.14),
        "calendario" => (22., 0.18),
        "notas" => (70., 0.15),
        "tienda" => (225., 0.14),
        "camara" => (320., 0.15),
        "calculadora" => (190., 0.11),
        "diseno" => (345., 0.18),
        "nube" => (232., 0.13),
        "equipo" => (180., 0.11),
        "reloj" => (285., 0.15),
        "mapa" => (145., 0.15),
        "clave" => (265., 0.13),
        "descarga" => (210., 0.13),
        _ => (290., 0.17),
    };
    crate::tone::join([0.62, chroma, hue])
}
/// El color que más pesa en un icono, o nada si es gris.
fn dominant(data: &[u8]) -> Option<u32> {
    let mut hues = [[0f32; 5]; 24];
    let mut all = 0.;
    for p in data.as_chunks::<4>().0.iter().step_by(7) {
        if p[3] < 160 {
            continue;
        }
        let a = f32::from(p[3]) / 255.;
        let [b, g, r] = [p[0], p[1], p[2]].map(|v| (f32::from(v) / a).min(255.) as u8);
        let color = u32::from_be_bytes([255, r, g, b]);
        let [l, c, h] = split(color);
        all += 1.;
        if c < 0.045 || !(0.2..0.97).contains(&l) {
            continue;
        }
        let bin = &mut hues[(h / 15.) as usize % 24];
        // Lo intenso pesa más: un fondo apenas teñido no le gana a un signo de color.
        let weight = c * (1. - (l - 0.62).abs());
        let (sin, cos) = h.to_radians().sin_cos();
        for (to, v) in bin.iter_mut().zip([1., l, c, sin, cos]) {
            *to += v * weight
        }
    }
    // Dos franjas vecinas son el mismo color partido por la mitad.
    let pair = |i: usize| hues[i][0] + 0.6 * (hues[(i + 1) % 24][0] + hues[(i + 23) % 24][0]);
    let best = (0..24).max_by(|a, b| pair(*a).total_cmp(&pair(*b)))?;
    let [w, l, c, sin, cos] = hues[best];
    (w > all * 0.004 && w > 0.).then(|| {
        let hue = sin.atan2(cos).to_degrees().rem_euclid(360.);
        crate::tone::join([l / w, c / w, hue])
    })
}
fn blank() -> Canvas {
    let b = Canvas::new(S as i32, S as i32);
    b.clear();
    b
}
/// La placa, sin color.
struct Form {
    body: Mask,
    track: Track,
}
impl Form {
    fn new(shape: &str, margin: f32) -> Self {
        let track = outline(shape, [margin, margin, S as f32 - 2. * margin]);
        let b = blank();
        b.paint(&track, &(!0u32).into());
        Self {
            body: Mask::of(&b),
            track,
        }
    }
    /// Un filo por dentro del borde.
    fn ring(&self, width: f32) -> Mask {
        let b = blank();
        b.follow(&self.track, width * 2., &(!0u32).into());
        Mask::of(&b).with(&self.body)
    }
    /// El reflejo de arriba.
    fn gloss(&self) -> Mask {
        let b = blank();
        let p = Track::new();
        let s = S as f32;
        p.add_oval([-0.3 * s, -0.62 * s, 1.6 * s, 1.08 * s]);
        b.paint(&p, &(!0u32).into());
        Mask::of(&b).with(&self.body)
    }
}
/// Silueta de una placa dentro de un cuadrado: esquina y lado.
pub fn outline(shape: &str, [left, top, side]: [f32; 3]) -> Track {
    let half = side / 2.;
    let mid = [left + half, top + half];
    let tau = std::f32::consts::TAU;
    let polar = |n: usize, f: &dyn Fn(f32) -> [f32; 2]| {
        let points: Vec<_> = (0..n)
            .map(|i| f(i as f32 / n as f32 * tau))
            .map(|[x, y]| [mid[0] + x * half, mid[1] + y * half])
            .collect();
        Track::points(&points)
    };
    match shape {
        "circle" => polar(180, &|a| [a.cos(), a.sin()]),
        "squircle" => polar(240, &|a| {
            let (sin, cos) = a.sin_cos();
            let bend = |v: f32| v.signum() * v.abs().powf(2. / 4.6);
            [bend(cos), bend(sin)]
        }),
        "flower" => polar(360, &|a| {
            // Ocho pétalos que se tocan sin llegar a hacer esquina.
            let r = 0.86 + 0.14 * (4. * (a + tau / 16.)).cos().abs().powf(0.8);
            [r * a.cos(), r * a.sin()]
        }),
        "heart" => {
            let points: Vec<_> = crate::charm::heart(120)
                .into_iter()
                .map(|[x, y]| [mid[0] + x * half, mid[1] + y * half * 0.98])
                .collect();
            Track::points(&points)
        }
        "hexagon" => {
            let corner = |i: usize| {
                let a = (i as f32 * 60.).to_radians();
                [
                    mid[0] + half * 1.04 * a.sin(),
                    mid[1] - half * 1.04 * a.cos(),
                ]
            };
            let toward = |a: [f32; 2], b: [f32; 2]| {
                let k = 0.3;
                [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
            };
            let p = Track::new();
            let mut last = None;
            for i in 0..6 {
                let here = corner(i);
                let (from, to) = (
                    toward(here, corner((i + 5) % 6)),
                    toward(here, corner((i + 1) % 6)),
                );
                if let Some(last) = last {
                    p.line(last, from)
                }
                let pull = |v: [f32; 2]| {
                    [
                        v[0] + (here[0] - v[0]) * 0.66,
                        v[1] + (here[1] - v[1]) * 0.66,
                    ]
                };
                p.bend(from, pull(from), pull(to), to);
                last = Some(to)
            }
            p.close();
            p
        }
        _ => Track::round([left, top, side, side], side * 0.24),
    }
}
/// Dónde cae el centro de lo que lleva cada forma, y cuánto se achica para entrar.
fn room(shape: &str) -> (f32, f32) {
    match shape {
        "heart" => (-0.045, 0.72),
        "hexagon" => (0., 0.9),
        "flower" => (0., 0.92),
        "circle" => (0., 0.92),
        _ => (0., 1.),
    }
}
/// Lo que va sobre la placa: una silueta de un color o una imagen.
struct Face {
    mask: Mask,
    /// Píxeles del icono, cuando no se puede volver silueta sin arruinarlo.
    picture: Option<Vec<u8>>,
    /// La imagen llena todo su cuadrado.
    full: bool,
}
impl Face {
    fn glyph(glyph: &str, scale: f32, shape: &str) -> Self {
        let (lift, fit) = room(shape);
        let b = blank();
        let (s, y) = (S as i32, (lift * S as f32) as i32);
        b.glyph(
            glyph,
            [0, y, s, s],
            (s as f32 * scale * fit * 0.7) as i32,
            !0,
        );
        Self {
            mask: Mask::of(&b),
            picture: None,
            full: false,
        }
    }
    fn new(
        sign: Option<&'static str>,
        found: Option<&Pixels>,
        scale: f32,
        shape: &str,
    ) -> Option<Self> {
        let (lift, fit) = room(shape);
        let s = S as f32;
        let place = |part: f32| {
            let side = s * part * fit;
            [(s - side) / 2., (s - side) / 2. + lift * s, side]
        };
        let b = blank();
        if let Some(id) = sign {
            // Los signos ya traen aire: lo que se ve de ellos es cuatro quintos del cuadrado.
            signs::draw(&b, signs::drawing(id)?, place(scale), !0);
            return Some(Self {
                mask: Mask::of(&b),
                picture: None,
                full: false,
            });
        }
        let (w, h, data) = found?;
        let glyph = silhouette(*w as usize, *h as usize, data);
        let full = glyph.is_none() && solid(*w as usize, *h as usize, data);
        let [x, y, side] = if full {
            [0., 0., s]
        } else if glyph.is_some() {
            place(scale * 0.76)
        } else {
            place(scale * 0.96)
        };
        let area = [x, y, side, side].map(|v| v.round() as i32);
        b.pixels(glyph.as_ref().unwrap_or(data), [*w, *h], area);
        Some(Self {
            mask: Mask::of(&b),
            picture: glyph.is_none().then(|| b.snapshot()),
            full,
        })
    }
}
/// Si la imagen ocupa su cuadrado entero, esquinas incluidas o casi.
fn solid(w: usize, h: usize, data: &[u8]) -> bool {
    let full = data.as_chunks::<4>().0.iter().filter(|p| p[3] > 200);
    full.count() * 100 >= w * h * 90
}
/// El dibujo de un icono en blanco, si se distingue de su fondo. Devuelve píxeles.
fn silhouette(w: usize, h: usize, data: &[u8]) -> Option<Vec<u8>> {
    let pixels = data.as_chunks::<4>().0;
    let lab = |p: &[u8; 4]| {
        let a = f32::from(p[3]) / 255.;
        let [b, g, r] = [p[0], p[1], p[2]].map(|v| (f32::from(v) / a).min(255.) as u8);
        let [l, c, h] = split(u32::from_be_bytes([255, r, g, b]));
        let (sin, cos) = h.to_radians().sin_cos();
        [l, c * cos, c * sin]
    };
    let far = |a: [f32; 3], b: [f32; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    let inside: Vec<(usize, [f32; 3])> = pixels
        .iter()
        .enumerate()
        .filter(|(_, p)| p[3] > 128)
        .map(|(i, p)| (i, lab(p)))
        .collect();
    let cover = inside.len() as f32 / (w * h).max(1) as f32;
    if inside.len() < 40 {
        return None;
    }
    // Colores que hay: cada uno junta a los que se le parecen.
    let mut groups: Vec<([f32; 3], usize)> = vec![];
    for (_, color) in inside.iter().step_by((inside.len() / 900).max(1)) {
        match groups.iter_mut().find(|g| far(g.0, *color) < 0.16) {
            Some(g) => {
                g.1 += 1;
                let k = 1. / g.1.min(40) as f32;
                for (to, v) in g.0.iter_mut().zip(color) {
                    *to += (v - *to) * k
                }
            }
            None => groups.push((*color, 1)),
        }
    }
    let total: usize = groups.iter().map(|g| g.1).sum();
    groups.sort_by_key(|g| std::cmp::Reverse(g.1));
    let part = |i: usize| groups.get(i).map_or(0., |g| g.1 as f32 / total as f32);
    let white = |alpha: &dyn Fn(usize, &[u8; 4]) -> f32| {
        let mut out = vec![0u8; w * h * 4];
        for (i, (to, p)) in out
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(pixels)
            .enumerate()
        {
            *to = [(alpha(i, p).clamp(0., 1.) * 255.).round() as u8; 4]
        }
        out
    };
    // Trazos sueltos sobre nada: su propia silueta ya es el signo.
    if cover < 0.5 && part(0) > 0.8 {
        return Some(white(&|_, p| f32::from(p[3]) / 255.));
    }
    // Un fondo parejo y encima un dibujo de un solo color, claro u oscuro.
    let (ground, figure) = (groups[0], *groups.get(1)?);
    let two = part(0) + part(1) > 0.9 && (0.08..0.48).contains(&part(1));
    // Solo lo casi blanco o casi negro es un dibujo; un segundo color es parte del icono.
    let [l, a, b] = figure.0;
    let plain = a.hypot(b) < 0.06 && !(0.3..0.88).contains(&l);
    if cover < 0.6 || !two || !plain || far(ground.0, figure.0) < 0.3 {
        return None;
    }
    let gap = far(ground.0, figure.0);
    let mut toward = vec![0f32; w * h];
    for (i, color) in &inside {
        let (a, b) = (far(*color, ground.0), far(*color, figure.0));
        toward[*i] = ((a - b) / gap * 0.5 + 0.5).clamp(0., 1.)
    }
    // El borde del fondo también se aparta de su color: lo que toca el contorno no cuenta.
    let edge = (w / 32).max(1);
    let open = |i: usize| {
        let (x, y) = (i % w, i / w);
        x >= edge && y >= edge && x + edge < w && y + edge < h
    };
    Some(white(&|i, p| {
        if open(i) && p[3] > 128 {
            ((toward[i] - 0.3) / 0.4).clamp(0., 1.)
        } else {
            0.
        }
    }))
}
/// Cuánto tapa cada punto, de 0 a 1.
#[derive(Clone)]
struct Mask(Vec<f32>);
impl Mask {
    fn of(b: &Canvas) -> Self {
        let data = b.snapshot();
        Self(
            data.as_chunks::<4>()
                .0
                .iter()
                .map(|p| f32::from(p[3]) / 255.)
                .collect(),
        )
    }
    fn blur(&self, r: usize) -> Self {
        let mut out = self.0.clone();
        let mut line = [0f32; S];
        let mut pass = |out: &mut [f32], start: usize, step: usize| {
            for (i, v) in line.iter_mut().enumerate() {
                *v = out[start + i * step]
            }
            let mut sum: f32 = line[..r.min(S)].iter().sum();
            for i in 0..S {
                sum += line.get(i + r).copied().unwrap_or(0.);
                out[start + i * step] = sum / (2 * r + 1) as f32;
                sum -= i.checked_sub(r).map_or(0., |j| line[j])
            }
        };
        for _ in 0..3 {
            for i in 0..S {
                pass(&mut out, i * S, 1)
            }
            for i in 0..S {
                pass(&mut out, i, S)
            }
        }
        Self(out)
    }
    fn shift(&self, dx: i32, dy: i32) -> Self {
        let s = S as i32;
        let at = |i: i32| {
            let (x, y) = (i % s - dx, i / s - dy);
            let inside = (0..s).contains(&x) && (0..s).contains(&y);
            // Lo que entra desde afuera sigue como el borde.
            let (x, y) = (x.clamp(0, s - 1), y.clamp(0, s - 1));
            let v = self.0[(y * s + x) as usize];
            if inside || v > 0.5 {
                v
            } else {
                0.
            }
        };
        Self((0..s * s).map(at).collect())
    }
    /// La sombra de esta silueta. Se apaga antes del borde del lienzo: cortada se vería un cuadrado.
    fn drop(&self, r: usize, dx: i32, dy: i32) -> Self {
        let mut out = self.blur(r).shift(dx, dy);
        for (i, v) in out.0.iter_mut().enumerate() {
            let (x, y) = (i % S, i / S);
            let near = x.min(y).min(S - 1 - x).min(S - 1 - y);
            let k = (near as f32 / 9.).min(1.);
            *v *= k * k * (3. - 2. * k)
        }
        out
    }
    fn map(&self, other: &Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self(
            self.0
                .iter()
                .zip(&other.0)
                .map(|(a, b)| f(*a, *b))
                .collect(),
        )
    }
    fn with(&self, other: &Self) -> Self {
        self.map(other, |a, b| a * b)
    }
    fn without(&self, other: &Self) -> Self {
        self.map(other, |a, b| a * (1. - b))
    }
    fn inverse(&self) -> Self {
        Self(self.0.iter().map(|v| 1. - v).collect())
    }
}
/// Donde se van encimando las capas, con el color ya multiplicado por su transparencia.
struct Board(Vec<[f32; 4]>);
impl Board {
    fn new() -> Self {
        Self(vec![[0.; 4]; S * S])
    }
    /// Encima una capa. El color y su fuerza dependen del lugar, de 0 a 1.
    fn lay(&mut self, m: &Mask, ink: impl Fn(f32, f32) -> (u32, f32)) {
        let mut row = (usize::MAX, vec![]);
        for (i, (to, a)) in self.0.iter_mut().zip(&m.0).enumerate() {
            if *a <= 0.001 {
                continue;
            }
            let (x, y) = (i % S, i / S);
            if row.0 != y {
                // Cambia poco a lo ancho: se calcula cada ocho puntos.
                let v = y as f32 / S as f32;
                row = (
                    y,
                    (0..=S / 8)
                        .map(|x| ink(x as f32 * 8. / S as f32, v))
                        .collect(),
                )
            }
            let (color, force) = row.1[x / 8];
            let a = (a * force).clamp(0., 1.);
            let [_, r, g, b] = color.to_be_bytes().map(|v| f32::from(v) / 255.);
            for (to, v) in to.iter_mut().zip([b, g, r, 1.]) {
                *to = v * a + *to * (1. - a)
            }
        }
    }
    fn picture(&mut self, data: &[u8]) {
        for (to, p) in self.0.iter_mut().zip(data.as_chunks::<4>().0) {
            let a = f32::from(p[3]) / 255.;
            for (to, v) in to.iter_mut().zip(p) {
                *to = f32::from(*v) / 255. + *to * (1. - a)
            }
        }
    }
    /// Una imagen recortada por una silueta.
    fn cut(&mut self, data: &[u8], m: &Mask) {
        for ((to, p), k) in self.0.iter_mut().zip(data.as_chunks::<4>().0).zip(&m.0) {
            let a = f32::from(p[3]) / 255. * k;
            for (to, v) in to.iter_mut().zip(p) {
                *to = f32::from(*v) / 255. * k + *to * (1. - a)
            }
        }
    }
    fn done(self) -> Vec<u8> {
        self.0
            .iter()
            .flat_map(|p| p.map(|v| (v.clamp(0., 1.) * 255.).round() as u8))
            .collect()
    }
}
#[cfg(test)]
fn look(style: &str) -> IconLook {
    IconLook {
        style: style.into(),
        shape: "squircle".into(),
        color: "icon".into(),
        scale: 0.72,
        signs: true,
        ink: 0xffff_ffff,
        plate: 0xff30_3440,
        accent: 0xff8f_bdff,
        second: 0xffff_b594,
        ground: 0xff14_161f,
        ..Default::default()
    }
}
#[test]
fn every_style_and_shape_draws() {
    draw::init();
    let sample = |id: &str| format!("{SAMPLE}{id}");
    for (style, _) in STYLES {
        for (shape, _) in SHAPES {
            let mut look = look(style);
            look.shape = shape.into();
            let (w, h, data) = look.wear(&sample("musica"), None, false).unwrap();
            assert_eq!((w, h, data.len()), (S as i32, S as i32, S * S * 4));
            let alpha = |x: usize, y: usize| data[(y * S + x) * 4 + 3];
            // Las esquinas quedan libres y el dibujo no se sale del lienzo.
            assert!(alpha(0, 0) < 60 && alpha(S - 1, 0) < 60, "{style} {shape}");
            let seen = data.as_chunks::<4>().0.iter().filter(|p| p[3] > 60).count();
            assert!(seen > S * S / 12, "{style} {shape}: {seen}");
            // Sin color ya multiplicado de más: rompería los bordes al mezclarse.
            let sane = |p: &[u8; 4]| p[..3].iter().all(|c| *c <= p[3].saturating_add(1));
            assert!(data.as_chunks::<4>().0.iter().all(sane), "{style} {shape}");
        }
    }
}
#[test]
fn marks_decide_for_one_app() {
    draw::init();
    let icon = || {
        let b = Canvas::new(64, 64);
        b.clear();
        b.rect(0, 0, 64, 64, 32, 0xffd0_3020);
        Some((64, 64, b.snapshot()))
    };
    let mut look = look("gradient");
    look.marks.insert("a".into(), "original".into());
    look.marks.insert("b".into(), "musica #20c060".into());
    assert_eq!(look.wear("a", icon(), false), icon());
    let (_, _, data) = look.wear("b", icon(), false).unwrap();
    // El color pedido manda sobre el del icono: verde arriba de la placa.
    let p = &data[(30 * S + 96) * 4..][..4];
    assert!(p[1] > p[2] && p[1] > p[0], "{p:?}");
    // Con los iconos de siempre, un signo elegido igual se ve; lo demás no cambia.
    look.style = "original".into();
    assert_eq!(look.wear("c", icon(), false), icon());
    assert!(look.wear("b", icon(), false).unwrap().0 == S as i32);
    for text in [
        "",
        "original",
        "icono",
        "correo",
        "#20c060",
        "correo #20c060",
    ] {
        assert_eq!(Mark::read(text).unwrap().text(), text)
    }
    assert!(Mark::read("gatos").is_none() && Mark::read("#20c0").is_none());
    let one = look.just("b");
    assert!(one.marks.len() == 1 && one.marks.contains_key("b"));
}
#[test]
fn icons_give_their_color_and_their_shape() {
    draw::init();
    let make = |f: &dyn Fn(&Canvas)| {
        let b = Canvas::new(128, 128);
        b.clear();
        f(&b);
        (128, 128, b.snapshot())
    };
    // Un cuadrado azul con un círculo blanco: el círculo es el signo y el azul, su color.
    let simple = make(&|b| {
        b.rect(0, 0, 128, 128, 30, 0xff25_63eb);
        b.rect(36, 36, 56, 56, 28, 0xffff_ffff)
    });
    let color = dominant(&simple.2).unwrap();
    assert!((split(color)[2] - split(0xff25_63eb)[2]).abs() < 8.);
    let glyph = silhouette(128, 128, &simple.2).unwrap();
    let alpha = |x: usize, y: usize| glyph[(y * 128 + x) * 4 + 3];
    assert!(alpha(64, 64) > 240 && alpha(20, 64) < 10 && alpha(64, 8) < 10);
    // Muchos colores: se queda como es.
    let busy = make(&|b| {
        for (i, color) in [0xffe0_3030, 0xff30_c060, 0xff30_60e0, 0xfff0_c020]
            .into_iter()
            .enumerate()
        {
            b.rect(i as i32 % 2 * 64, i as i32 / 2 * 64, 64, 64, 0, color)
        }
    });
    assert!(silhouette(128, 128, &busy.2).is_none() && solid(128, 128, &busy.2));
    let dull = make(&|b| b.rect(0, 0, 128, 128, 20, 0xff80_8080));
    assert!(dominant(&dull.2).is_none());
}
