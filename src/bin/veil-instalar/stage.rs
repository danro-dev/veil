//! Lo que se ve en el instalador: el sol, el velo de vidrio que se corre y, encima, el texto.
//! Dibuja en memoria y no sabe nada de la ventana, así las pruebas miran lo mismo que la persona.
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus::*},
};

/// Medidas a 96 puntos. Las dos escenas las escribe `recetas/instalador.py`.
pub const WIDE: i32 = 860;
pub const HIGH: i32 = 500;
const SUN: &[u8] = include_bytes!("../../../assets/instalador/sol.jpg");
const VEIL: &[u8] = include_bytes!("../../../assets/instalador/velo.jpg");
/// Filo del velo, cerrado y corrido del todo.
type Edge = [[f32; 2]; 7];
const SHUT: Edge = [
    [118., 510.],
    [150., 390.],
    [205., 285.],
    [290., 190.],
    [355., 117.],
    [420., 60.],
    [470., -10.],
];
const OPEN: Edge = [
    [318., 510.],
    [332., 400.],
    [358., 310.],
    [396., 225.],
    [424., 160.],
    [452., 80.],
    [486., -10.],
];
/// Columna del texto: el filo nunca llega hasta acá.
const LEFT: i32 = 500;
const RIGHT: i32 = WIDE - 44;
const WHITE: u32 = 0xffffff;
const SOFT: u32 = 0xcdc5ef;
const FAINT: u32 = 0xa79bea;
/// El color del vidrio detrás del texto, para que aparezca de a poco.
const GLASS: u32 = 0x1c1445;
const INK: u32 = 0x2a0f2e;

pub const AUTHOR: i32 = 10;
pub const TONGUE: i32 = 11;
/// El que Windows manda con Escape.
pub const CLOSE: i32 = 2;
pub const BUTTON: i32 = 100;
pub const HEAD: i32 = 20;
pub const TEXT: i32 = 21;

/// Una pantalla del instalador. Un botón puede llevar una aclaración en su segunda línea.
#[derive(Clone, Default)]
pub struct Page {
    pub head: String,
    pub text: String,
    pub buttons: Vec<String>,
    /// Está copiando: una barra en lugar de los botones, y no se puede cerrar.
    pub busy: bool,
    /// El velo se corre y queda el sol entero.
    pub open: bool,
}
/// Qué control está bajo el puntero, apretado o con el teclado.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Touch {
    pub hot: i32,
    pub down: i32,
    pub ring: i32,
}
pub struct Piece {
    pub id: i32,
    pub area: [i32; 4],
    pub name: String,
}

struct Sheet {
    dc: HDC,
    map: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}
impl Sheet {
    fn new(w: i32, h: i32) -> Self {
        unsafe {
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            };
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let map = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, map);
            Self {
                dc,
                map,
                old,
                bits: bits.cast(),
                w,
                h,
            }
        }
    }
    /// Una de las escenas, reducida una sola vez al tamaño de la ventana.
    fn scene(data: &[u8], w: i32, h: i32) -> Self {
        let sheet = Self::new(w, h);
        unsafe {
            use windows::core::{IUnknown, Interface};
            let stream =
                windows_sys::Win32::UI::Shell::SHCreateMemStream(data.as_ptr(), data.len() as u32);
            if stream.is_null() {
                return sheet;
            }
            let _stream = IUnknown::from_raw(stream.cast());
            let mut image = null_mut();
            if GdipCreateBitmapFromStream(stream.cast(), &mut image) == 0 {
                let mut g = null_mut();
                GdipCreateFromHDC(sheet.dc, &mut g);
                GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
                // Un píxel de más por lado: el borde no se mezcla con el fondo vacío.
                GdipDrawImageRectI(g, image.cast(), -1, -1, w + 2, h + 2);
                GdipDeleteGraphics(g);
                GdipDisposeImage(image.cast());
            }
            GdiFlush();
        }
        sheet
    }
}
impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.map);
            DeleteDC(self.dc);
        }
    }
}

pub struct Stage {
    k: f32,
    back: Sheet,
    sun: Sheet,
    veil: Sheet,
    fonts: [HFONT; 5],
}
/// Una ruta sin espacios también se corta para no salirse.
const WRAP: u32 = DT_WORDBREAK | DT_EDITCONTROL;
const TITLE: usize = 0;
const BODY: usize = 1;
const STRONG: usize = 2;
const SMALL: usize = 3;
const SIGNS: usize = 4;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn argb(alpha: f32, rgb: u32) -> u32 {
    ((alpha.clamp(0., 1.) * 255.) as u32) << 24 | rgb
}
fn mix(from: u32, to: u32, t: f32) -> u32 {
    let one = |s: u32| {
        let (a, b) = ((from >> s & 255) as f32, (to >> s & 255) as f32);
        ((a + (b - a) * t.clamp(0., 1.)) as u32) << s
    };
    one(0) | one(8) | one(16)
}
/// La primera letra que esté instalada: las de Windows 11 no están en Windows 10.
unsafe fn font(dc: HDC, names: &[&str], size: f32, weight: i32) -> HFONT {
    let mut made = null_mut();
    for name in names {
        made = CreateFontW(
            -size.round() as i32,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_TT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            0,
            wide(name).as_ptr(),
        );
        let old = SelectObject(dc, made);
        let mut real = [0u16; 64];
        let n = GetTextFaceW(dc, 64, real.as_mut_ptr()).max(1) as usize;
        SelectObject(dc, old);
        if String::from_utf16_lossy(&real[..n - 1]).eq_ignore_ascii_case(name) {
            break;
        }
        if Some(name) != names.last() {
            DeleteObject(made);
        }
    }
    made
}
impl Stage {
    pub fn new(dpi: u32) -> Self {
        let k = dpi as f32 / 96.;
        let (w, h) = ((WIDE as f32 * k) as i32, (HIGH as f32 * k) as i32);
        let back = Sheet::new(w, h);
        let fonts = unsafe {
            SetBkMode(back.dc, TRANSPARENT as i32);
            let display = ["Segoe UI Variable Display", "Segoe UI"];
            let text = ["Segoe UI Variable Text", "Segoe UI"];
            [
                font(back.dc, &display, 31. * k, 600),
                font(back.dc, &text, 15. * k, 400),
                font(back.dc, &text, 15. * k, 600),
                font(back.dc, &text, 12.5 * k, 400),
                font(
                    back.dc,
                    &["Segoe Fluent Icons", "Segoe MDL2 Assets"],
                    11. * k,
                    400,
                ),
            ]
        };
        Self {
            k,
            back,
            sun: Sheet::scene(SUN, w, h),
            veil: Sheet::scene(VEIL, w, h),
            fonts,
        }
    }
    pub fn size(&self) -> [i32; 2] {
        [self.back.w, self.back.h]
    }
    pub fn dc(&self) -> HDC {
        self.back.dc
    }
    fn px(&self, v: i32) -> i32 {
        (v as f32 * self.k).round() as i32
    }
    fn area(&self, [x, y, w, h]: [i32; 4]) -> [i32; 4] {
        let (l, t) = (self.px(x), self.px(y));
        [l, t, self.px(x + w) - l, self.px(y + h) - t]
    }
    /// Alto que ocupa un texto en ese ancho, en puntos de 96.
    fn tall(&self, text: &str, font: usize, width: i32) -> i32 {
        let mut r = RECT {
            right: self.px(width),
            ..Default::default()
        };
        unsafe {
            SelectObject(self.back.dc, self.fonts[font]);
            let flags = WRAP | DT_CALCRECT | DT_NOPREFIX;
            DrawTextW(self.back.dc, wide(text).as_ptr(), -1, &mut r, flags);
        }
        (r.bottom as f32 / self.k).ceil() as i32
    }
    fn wide(&self, text: &str, font: usize) -> i32 {
        let mut size = SIZE::default();
        unsafe {
            SelectObject(self.back.dc, self.fonts[font]);
            let text = wide(text);
            GetTextExtentPoint32W(
                self.back.dc,
                text.as_ptr(),
                text.len() as i32 - 1,
                &mut size,
            );
        }
        (size.cx as f32 / self.k).ceil() as i32
    }
    /// Dónde va cada cosa, en píxeles, en el orden en que se recorre con Tab.
    pub fn layout(&self, page: &Page) -> Vec<Piece> {
        let width = RIGHT - LEFT;
        let mut out = vec![];
        let mut add = |id, area, name: &str| {
            out.push(Piece {
                id,
                area: self.area(area),
                name: name.into(),
            })
        };
        let head = self.tall(&page.head, TITLE, width);
        add(HEAD, [LEFT, 92, width, head], &page.head);
        let text = self.tall(&page.text, BODY, width);
        add(TEXT, [LEFT, 92 + head + 14, width, text], &page.text);
        let heights = page.buttons.iter().map(|b| {
            b.split_once('\n')
                .map_or(46, |(_, note)| 48 + self.tall(note, SMALL, width - 32))
        });
        let heights = heights.collect::<Vec<_>>();
        let mut y = 432 - heights.iter().map(|h| h + 10).sum::<i32>() + 10;
        for (i, (name, h)) in page.buttons.iter().zip(heights).enumerate() {
            add(
                BUTTON + i as i32,
                [LEFT, y, width, h],
                &name.replace('\n', ". "),
            );
            y += h + 10
        }
        let author = author();
        add(
            AUTHOR,
            [LEFT - 4, 454, self.wide(&author, SMALL) + 8, 22],
            &author,
        );
        if !page.busy {
            let tongue = tongue();
            let w = self.wide(tongue, SMALL) + 20;
            add(TONGUE, [WIDE - 52 - w, 14, w, 30], tongue);
            add(CLOSE, [WIDE - 46, 14, 32, 30], tr!("Cerrar"));
        }
        out
    }
    fn write(&self, text: &str, font: usize, [x, y, w, h]: [i32; 4], color: u32, flags: u32) {
        let mut r = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            SelectObject(self.back.dc, self.fonts[font]);
            let [_, red, green, blue] = color.to_be_bytes();
            SetTextColor(self.back.dc, u32::from_le_bytes([red, green, blue, 0]));
            let flags = flags | DT_NOPREFIX;
            DrawTextW(self.back.dc, wide(text).as_ptr(), -1, &mut r, flags);
        }
    }
    /// `open` va de 0, cerrado, a 1. `there` dice cuánto se ve ya el texto.
    pub fn paint(&self, page: &Page, open: f32, there: f32, touch: Touch) {
        let pieces = self.layout(page);
        unsafe {
            GdiFlush();
            BitBlt(
                self.back.dc,
                0,
                0,
                self.back.w,
                self.back.h,
                self.sun.dc,
                0,
                0,
                SRCCOPY,
            );
            let mut g = null_mut();
            GdipCreateFromHDC(self.back.dc, &mut g);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            self.glass(g, open);
            for p in &pieces {
                self.plate(g, p, touch, there)
            }
            if page.busy {
                let whole = self.area([LEFT, 412, RIGHT - LEFT, 6]);
                round(g, whole, 3. * self.k, argb(0.16, WHITE), None);
                let mut done = whole;
                done[2] = ((whole[2] as f32) * open.clamp(0., 1.)) as i32;
                if done[2] > whole[3] {
                    round(
                        g,
                        done,
                        3. * self.k,
                        argb(1., 0xffb27a),
                        Some(argb(1., 0xff6a90)),
                    )
                }
            }
            GdipFlush(g, FlushIntentionSync);
            GdipDeleteGraphics(g);
        }
        for p in &pieces {
            self.words(p, page, touch, there)
        }
        unsafe {
            GdiFlush();
        }
    }
    unsafe fn glass(&self, g: *mut GpGraphics, open: f32) {
        let mut edge = SHUT;
        for (p, to) in edge.iter_mut().zip(OPEN) {
            // Al entrar viene de más allá: el velo termina de caer sobre el sol.
            *p = [0, 1].map(|i| (p[i] + (to[i] - p[i]) * open) * self.k)
        }
        let curve = |p: *mut GpPath| {
            for part in [&edge[..4], &edge[3..]] {
                let [a, b, c, d] = [part[0], part[1], part[2], part[3]];
                GdipAddPathBezier(p, a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1]);
            }
        };
        let mut line = null_mut();
        GdipCreatePath(FillModeAlternate, &mut line);
        curve(line);
        // La sombra que deja sobre el sol.
        for i in 1..=14 {
            stroke(g, line, 2. * i as f32 * self.k, argb(0.022, 0x3c0a2c))
        }
        let mut shape = null_mut();
        GdipCreatePath(FillModeAlternate, &mut shape);
        curve(shape);
        let (w, h) = (self.back.w as f32 + 20., self.back.h as f32 + 20.);
        GdipAddPathLine(shape, w, -20., w, h);
        GdipClosePathFigure(shape);
        let (mut image, mut brush) = (null_mut(), null_mut());
        let v = &self.veil;
        // 32 bits sin transparencia.
        GdipCreateBitmapFromScan0(v.w, v.h, v.w * 4, 0x22009, v.bits, &mut image);
        GdipCreateTexture(image.cast(), WrapModeTileFlipXY, &mut brush);
        GdipFillPath(g, brush.cast(), shape);
        GdipDeleteBrush(brush.cast());
        GdipDisposeImage(image.cast());
        GdipDeletePath(shape);
        // El brillo del filo: fuerte en el medio y apagado en las puntas.
        let bounds = windows_sys::Win32::Graphics::GdiPlus::Rect {
            X: 0,
            Y: -self.px(20),
            Width: self.back.w,
            Height: self.back.h + self.px(40),
        };
        let mut shine = null_mut();
        let (from, to) = (argb(0.12, WHITE), argb(0.95, WHITE));
        let mode = WrapModeTileFlipXY;
        if GdipCreateLineBrushFromRectWithAngleI(&bounds, from, to, 90., 0, mode, &mut shine) == 0 {
            GdipSetLineSigmaBlend(shine, 0.45, 1.);
            let mut pen = null_mut();
            GdipCreatePen2(shine.cast(), 1.8 * self.k, UnitPixel, &mut pen);
            GdipDrawPath(g, pen, line);
            GdipDeletePen(pen);
            GdipDeleteBrush(shine.cast());
        }
        GdipDeletePath(line);
    }
    /// El fondo de un botón.
    unsafe fn plate(&self, g: *mut GpGraphics, p: &Piece, touch: Touch, there: f32) {
        let r = 12. * self.k;
        let (hot, down) = (touch.hot == p.id, touch.down == p.id);
        match p.id {
            BUTTON => {
                let (a, b) = match (down, hot) {
                    (true, _) => (0xf39a63, 0xe9557d),
                    (_, true) => (0xffc794, 0xff85a4),
                    _ => (0xffb27a, 0xff6a90),
                };
                round(g, p.area, r, argb(there, a), Some(argb(there, b)))
            }
            id if id > BUTTON => {
                let fill = if down {
                    0.06
                } else if hot {
                    0.18
                } else {
                    0.1
                };
                round(g, p.area, r, argb(fill * there, WHITE), None);
                outline(g, p.area, r, self.k, argb(0.2 * there, WHITE))
            }
            TONGUE | CLOSE if hot || down => round(g, p.area, 8. * self.k, argb(0.14, WHITE), None),
            _ => {}
        }
        if touch.ring == p.id {
            let gap = self.px(3);
            let [x, y, w, h] = p.area;
            let area = [x - gap, y - gap, w + 2 * gap, h + 2 * gap];
            outline(g, area, r + gap as f32, 2. * self.k, argb(1., WHITE))
        }
    }
    fn words(&self, p: &Piece, page: &Page, touch: Touch, there: f32) {
        let fade = |c| mix(GLASS, c, there);
        let middle = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
        match p.id {
            HEAD => self.write(&p.name, TITLE, p.area, fade(WHITE), WRAP),
            TEXT => self.write(&p.name, BODY, p.area, fade(SOFT), WRAP),
            AUTHOR | TONGUE => {
                let hot = touch.hot == p.id;
                self.write(
                    &p.name,
                    SMALL,
                    p.area,
                    if hot { WHITE } else { FAINT },
                    middle,
                )
            }
            CLOSE => self.write("\u{e8bb}", SIGNS, p.area, SOFT, middle),
            _ => {
                let i = (p.id - BUTTON) as usize;
                let first = i == 0;
                let color = if first {
                    mix(0xff8e85, INK, there)
                } else {
                    fade(WHITE)
                };
                let Some((name, note)) = page.buttons[i].split_once('\n') else {
                    return self.write(&page.buttons[i], STRONG, p.area, color, middle);
                };
                let [x, y, w, h] = p.area;
                let (pad, top, line) = (self.px(16), self.px(12), self.px(22));
                self.write(
                    name,
                    STRONG,
                    [x + pad, y + top, w - 2 * pad, line],
                    color,
                    DT_SINGLELINE,
                );
                let color = if first { color } else { fade(SOFT) };
                let rest = [x + pad, y + top + line, w - 2 * pad, h - top - line];
                self.write(note, SMALL, rest, color, WRAP)
            }
        }
    }
    /// Los píxeles de ahora, para las pruebas.
    #[cfg(any(test, debug_assertions))]
    pub fn pixels(&self) -> Vec<u8> {
        let n = (self.back.w * self.back.h * 4) as usize;
        let mut data = unsafe { std::slice::from_raw_parts(self.back.bits, n) }.to_vec();
        for p in data.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255
        }
        data
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.back.dc, GetStockObject(SYSTEM_FONT));
            for f in self.fonts {
                DeleteObject(f);
            }
        }
    }
}
pub fn author() -> String {
    let at = crate::setup::PROFILE.trim_start_matches("https://");
    say!("Hecho por Danro · {at}", "Made by Danro · {at}")
}
/// El otro idioma, con su nombre: así lo encuentra quien no entiende este.
fn tongue() -> &'static str {
    crate::lang::pick("English", "Español")
}
unsafe fn shape([x, y, w, h]: [i32; 4], r: f32, inset: f32) -> *mut GpPath {
    let mut p = null_mut();
    GdipCreatePath(FillModeAlternate, &mut p);
    let (l, t) = (x as f32 + inset, y as f32 + inset);
    let (w, h) = (w as f32 - 2. * inset, h as f32 - 2. * inset);
    let d = (2. * r).min(w).min(h);
    for (left, top, angle) in [
        (l, t, 180.),
        (l + w - d, t, 270.),
        (l + w - d, t + h - d, 0.),
        (l, t + h - d, 90.),
    ] {
        GdipAddPathArc(p, left, top, d, d, angle, 90.);
    }
    GdipClosePathFigure(p);
    p
}
unsafe fn stroke(g: *mut GpGraphics, p: *mut GpPath, width: f32, color: u32) {
    let mut pen = null_mut();
    GdipCreatePen1(color, width, UnitPixel, &mut pen);
    GdipDrawPath(g, pen, p);
    GdipDeletePen(pen);
}
unsafe fn outline(g: *mut GpGraphics, area: [i32; 4], r: f32, width: f32, color: u32) {
    let p = shape(area, r, width / 2.);
    stroke(g, p, width, color);
    GdipDeletePath(p);
}
/// Un rectángulo redondeado, de un color o con un degradado de lado a lado.
unsafe fn round(g: *mut GpGraphics, area: [i32; 4], r: f32, from: u32, to: Option<u32>) {
    let p = shape(area, r, 0.);
    let mut brush = null_mut::<GpBrush>();
    match to {
        Some(to) => {
            let bounds = windows_sys::Win32::Graphics::GdiPlus::Rect {
                X: area[0],
                Y: area[1],
                Width: area[2],
                Height: area[3],
            };
            let mut line = null_mut();
            let mode = WrapModeTileFlipXY;
            GdipCreateLineBrushFromRectWithAngleI(&bounds, from, to, 12., 0, mode, &mut line);
            brush = line.cast()
        }
        None => {
            let mut solid = null_mut();
            GdipCreateSolidFill(from, &mut solid);
            if !solid.is_null() {
                brush = solid.cast()
            }
        }
    }
    if !brush.is_null() {
        GdipFillPath(g, brush, p);
        GdipDeleteBrush(brush);
    }
    GdipDeletePath(p);
}
/// GDI+ encendido por lo que dure el instalador. Si no se puede, quedan los avisos de Windows.
pub fn ready() -> bool {
    unsafe {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        GdiplusStartup(&mut token, &input, null_mut()) == 0
    }
}
