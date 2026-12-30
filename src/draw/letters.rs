//! Letras con otra tipografía y puntos ya listos: lo que necesitan los objetos del escritorio.
use super::*;
use crate::desk::craft::Film;

/// Con qué se escribe. `face` es una familia de Windows; si no está, vale la de VEIL.
#[derive(Clone, Copy, Debug)]
pub struct Ink<'a> {
    pub face: &'a str,
    pub size: f32,
    pub bold: bool,
    pub slant: bool,
    pub color: u32,
    /// Dónde se apoya en su lugar: 0 a la izquierda, 0,5 en el medio y 1 a la derecha.
    pub side: f32,
}
impl Default for Ink<'_> {
    fn default() -> Self {
        Self {
            face: "",
            size: 14.,
            bold: false,
            slant: false,
            color: 0xffff_ffff,
            side: 0.5,
        }
    }
}
/// Familia, y alto de una mayúscula y distancia a su pie, con el cuerpo como medida.
type Face = (*mut GpFontFamily, [f32; 2]);
thread_local! {
    static FACES: RefCell<HashMap<(String, bool), Option<Face>>> = RefCell::default();
}
unsafe fn face(name: &str, bold: bool) -> Option<Face> {
    if name.is_empty() {
        return None;
    }
    FACES.with_borrow_mut(|all| {
        if let Some(f) = all.get(&(name.to_owned(), bold)) {
            return *f;
        }
        let mut family = null_mut();
        let found = GdipCreateFontFamilyFromName(wide(name).as_ptr(), null_mut(), &mut family) == 0;
        let f = found.then(|| (family, tall(family, bold)));
        all.insert((name.into(), bold), f);
        f
    })
}
/// Alto de una mayúscula y distancia desde arriba de la línea hasta su pie.
unsafe fn tall(family: *mut GpFontFamily, bold: bool) -> [f32; 2] {
    let (mut path, mut own, mut fmt) = (null_mut(), null_mut(), null_mut());
    GdipCreatePath(0, &mut path);
    GdipStringFormatGetGenericTypographic(&mut own);
    GdipCloneStringFormat(own, &mut fmt);
    let area = RectF {
        Width: 4000.,
        Height: 4000.,
        ..Default::default()
    };
    let text = wide("H");
    let style = bold as i32;
    GdipAddPathString(path, text.as_ptr(), 1, family, style, 1000., &area, fmt);
    let mut r = RectF::default();
    GdipGetPathWorldBounds(path, &mut r, null_mut(), null_mut());
    GdipDeleteStringFormat(fmt);
    GdipDeletePath(path);
    if r.Height < 100. {
        return [0.7, 1.08];
    }
    [r.Height / 1000., (r.Y + r.Height) / 1000.]
}
impl Canvas {
    /// Cambia la letra de todo lo que se escriba desde ahora. Vacío vuelve a la de VEIL, y también
    /// queda la de VEIL si Windows no tiene la pedida.
    pub fn hand(&self, name: &str) {
        unsafe {
            let mut own = null_mut();
            let found = !name.is_empty()
                && GdipCreateFontFamilyFromName(wide(name).as_ptr(), null_mut(), &mut own) == 0;
            GdipDeleteFontFamily(self.family.replace(if found { own } else { family() }));
        }
    }
    unsafe fn inked<T>(
        &self,
        ink: &Ink,
        size: f32,
        f: impl FnOnce(*mut GpFont, *mut GpStringFormat, [f32; 2]) -> T,
    ) -> T {
        let (family, high) = face(ink.face, ink.bold).unwrap_or_else(|| {
            let own = self.family.get();
            (own, tall(own, ink.bold))
        });
        let (mut font, mut own, mut fmt) = (null_mut(), null_mut(), null_mut());
        let style = ink.bold as i32 | (ink.slant as i32) << 1;
        GdipCreateFont(family, size, style, UnitPixel, &mut font);
        GdipStringFormatGetGenericTypographic(&mut own);
        GdipCloneStringFormat(own, &mut fmt);
        GdipSetStringFormatFlags(fmt, 0x1000 | 0x800);
        let out = f(font, fmt, high);
        GdipDeleteStringFormat(fmt);
        GdipDeleteFont(font);
        out
    }
    /// Ancho de una línea.
    pub fn span(&self, s: &str, ink: &Ink) -> f32 {
        let area = RectF {
            Width: 9000.,
            Height: 900.,
            ..Default::default()
        };
        let mut out = RectF::default();
        unsafe {
            self.inked(ink, ink.size, |font, fmt, _| {
                let (text, g) = (wide(s), self.g);
                let (none, rows) = (null_mut(), null_mut());
                GdipMeasureString(g, text.as_ptr(), -1, font, &area, fmt, &mut out, none, rows);
            })
        }
        out.Width
    }
    /// Una línea con esa tinta, centrada en el alto de su lugar por la altura de las mayúsculas.
    /// Si no entra se achica, y recién después se corta.
    pub fn print(&self, s: &str, [x, y, w, h]: [f32; 4], ink: &Ink) {
        if s.is_empty() || w <= 0. {
            return;
        }
        self.told([x, y, w, h].map(|v| v as i32), s);
        let mut size = ink.size;
        let mut long = self.span(s, ink);
        if long > w {
            let k = (w / long).max(0.62);
            size *= k;
            long *= k
        }
        let mut text = s.to_owned();
        if long > w + 0.5 {
            let mut keep: Vec<char> = s.chars().collect();
            while keep.len() > 1 && long > w {
                keep.pop();
                text = keep.iter().collect::<String>().trim_end().to_owned() + "…";
                long = self.span(&text, &Ink { size, ..*ink })
            }
        }
        unsafe {
            self.inked(ink, size, |font, fmt, [cap, foot]| {
                let area = RectF {
                    X: x + (w - long) * ink.side,
                    Y: y + (h + cap * size) / 2. - foot * size,
                    Width: 9000.,
                    Height: size * 3.,
                };
                let mut brush = null_mut();
                GdipCreateSolidFill(ink.color, &mut brush);
                let text = wide(&text);
                GdipDrawString(self.g, text.as_ptr(), -1, font, &area, fmt, brush.cast());
                GdipDeleteBrush(brush.cast());
            })
        }
    }
    /// Un texto en renglones de este ancho. Lo que sobra se corta con puntos.
    pub fn broken(&self, s: &str, w: f32, most: usize, ink: &Ink) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for row in s.lines() {
            let mut line = String::new();
            for word in row.split_whitespace() {
                let next = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if !line.is_empty() && self.span(&next, ink) > w {
                    out.push(std::mem::replace(&mut line, word.into()))
                } else {
                    line = next
                }
            }
            out.push(line);
            if out.len() > most {
                break;
            }
        }
        if out.len() > most {
            out.truncate(most);
            if let Some(last) = out.last_mut() {
                while !last.is_empty() && self.span(&format!("{last}…"), ink) > w {
                    last.pop();
                }
                last.push('…')
            }
        }
        out
    }
    /// Dibuja girado, en vueltas, alrededor de un punto.
    pub fn spun(&self, [x, y]: [f32; 2], turns: f32, f: impl FnOnce()) {
        unsafe {
            let mut state = 0;
            GdipSaveGraphics(self.g, &mut state);
            GdipTranslateWorldTransform(self.g, x, y, MatrixOrderPrepend);
            GdipRotateWorldTransform(self.g, turns * 360., MatrixOrderPrepend);
            GdipTranslateWorldTransform(self.g, -x, -y, MatrixOrderPrepend);
            f();
            GdipRestoreGraphics(self.g, state);
        }
    }
    /// Pone puntos ya listos, uno por píxel, con la esquina en este lugar en unidades. Sin pasar por
    /// GDI+: es lo que permite mover una aguja sobre un fondo guardado sin que cueste.
    pub fn lay(&self, data: &[u8], [w, h]: [i32; 2], [x, y]: [f32; 2], alpha: f32) {
        if w < 1 || h < 1 || data.len() < (w * h * 4) as usize || alpha <= 0. {
            return;
        }
        let mut at = [PointF { X: x, Y: y }];
        // Con decimales: la versión de enteros pierde la última columna si algo se corrió.
        let mut clip = RectF::default();
        unsafe {
            GdipGetVisibleClipBounds(self.g, &mut clip);
            let corner = |x: f32, y: f32| PointF { X: x, Y: y };
            let mut edge = [
                corner(clip.X, clip.Y),
                corner(clip.X + clip.Width, clip.Y + clip.Height),
            ];
            let (device, world) = (CoordinateSpaceDevice, CoordinateSpaceWorld);
            GdipTransformPoints(self.g, device, world, at.as_mut_ptr(), 1);
            GdipTransformPoints(self.g, device, world, edge.as_mut_ptr(), 2);
            GdipFlush(self.g, 1);
            // GDI+ cuenta desde el centro de cada píxel: el borde está medio más allá.
            let [left, top] = [at[0].X, at[0].Y].map(|v| (v + 0.5).round() as i32);
            // Lo visible se redondea hacia afuera: nunca falta una fila.
            let from = [
                left.max(0).max(edge[0].X.floor() as i32),
                top.max(0).max(edge[0].Y.floor() as i32),
            ];
            let to = [
                (left + w).min(self.w).min(edge[1].X.ceil() as i32),
                (top + h).min(self.h).min(edge[1].Y.ceil() as i32),
            ];
            if to[0] <= from[0] || to[1] <= from[1] {
                return;
            }
            let k = (alpha.min(1.) * 256.) as u32;
            let long = (to[0] - from[0]) as usize * 4;
            for y in from[1]..to[1] {
                let a = ((y - top) * w + from[0] - left) as usize * 4;
                let b = (y * self.w + from[0]) as usize * 4;
                let line = std::slice::from_raw_parts_mut(self.bits.add(b), long);
                let source = data[a..a + long].as_chunks::<4>().0;
                for (p, q) in line.as_chunks_mut::<4>().0.iter_mut().zip(source) {
                    if q[3] == 0 {
                        continue;
                    }
                    if q[3] == 255 && k == 256 {
                        *p = *q;
                        continue;
                    }
                    let keep = 255 - u32::from(q[3]) * k / 256;
                    for i in 0..4 {
                        let over = u32::from(q[i]) * k / 256;
                        let under = (u32::from(p[i]) * keep + 127) / 255;
                        p[i] = (over + under).min(255) as u8
                    }
                }
            }
        }
    }
    /// Copia un pedazo tal como está, para poder devolverlo después de pintarle encima.
    pub fn cut(&self, area: [i32; 4]) -> Film {
        let [x, y, w, h] = self.device(area);
        let mut out = Film::new(w, h);
        let data = self.data();
        for line in 0..h {
            let a = ((y + line) * self.w + x) as usize * 4;
            let b = (line * w) as usize * 4;
            let long = w as usize * 4;
            out.data[b..b + long].copy_from_slice(&data[a..a + long])
        }
        out
    }
    /// Devuelve un pedazo copiado con `cut` al mismo lugar.
    pub fn uncut(&self, area: [i32; 4], film: &Film) {
        let [x, y, w, h] = self.device(area);
        if film.size() != [w, h] {
            return;
        }
        for line in 0..h {
            let a = ((y + line) * self.w + x) as usize * 4;
            let b = (line * w) as usize * 4;
            let long = w as usize * 4;
            unsafe {
                GdipFlush(self.g, 1);
                std::slice::from_raw_parts_mut(self.bits.add(a), long)
                    .copy_from_slice(&film.data[b..b + long])
            }
        }
    }
    fn device(&self, [x, y, w, h]: [i32; 4]) -> [i32; 4] {
        let k = self.factor.get();
        let at = |v: i32, most: i32| ((v as f32 * k).round() as i32).clamp(0, most);
        let (l, t) = (at(x, self.w), at(y, self.h));
        [l, t, at(x + w, self.w) - l, at(y + h, self.h) - t]
    }
    /// Lo pintado hasta ahora, para guardarlo y volver a ponerlo con `lay`.
    pub fn kept(&self) -> Vec<u8> {
        self.data()
    }
}
#[test]
fn ready_pixels_land_where_they_should() {
    super::init();
    let b = Canvas::new(40, 30);
    b.clear();
    b.scale(2.);
    let red = [0u8, 0, 255, 255].repeat(16);
    b.lay(&red, [4, 4], [5., 5.], 1.);
    b.moved([10, 0], || b.lay(&red, [4, 4], [8., 0.], 1.));
    b.clip([0, 0, 3, 3]);
    b.lay(&red, [4, 4], [2., 2.], 1.);
    b.unclip();
    let data = b.kept();
    let at = |x: usize, y: usize| data[(y * 40 + x) * 4 + 2];
    assert_eq!(
        (at(10, 10), at(13, 13), at(14, 14), at(9, 9)),
        (255, 255, 0, 0)
    );
    // Corrido: 10 + 8 unidades son 36 píxeles, y entran cuatro.
    assert_eq!((at(36, 0), at(39, 3), at(35, 0)), (255, 255, 0));
    assert_eq!((at(5, 5), at(6, 6)), (255, 0));
    // Afuera del lienzo, o con menos puntos de los que dice, no pasa nada.
    b.lay(&red, [4, 4], [-50., 90.], 1.);
    b.lay(&red[..8], [4, 4], [0., 0.], 1.)
}
