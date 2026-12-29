use crate::shell::{self, wide};
use std::{collections::HashMap, mem::size_of, ptr::*};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus::*},
    UI::WindowsAndMessaging::*,
};

const PARGB: i32 = 0xe200b;
pub fn init() {
    unsafe {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        assert_eq!(GdiplusStartup(&mut token, &input, null_mut()), 0);
    }
}
fn info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    }
}
struct Icon {
    image: *mut GpBitmap,
    _pixels: Vec<u8>,
}
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.image.cast());
        }
    }
}
impl Icon {
    fn load(path: &str) -> Option<Self> {
        unsafe {
            let h = shell::bitmap(path)?;
            let mut b = BITMAP::default();
            GetObjectW(
                h,
                size_of::<BITMAP>() as i32,
                (&mut b as *mut BITMAP).cast(),
            );
            let (w, hgt) = (b.bmWidth, b.bmHeight);
            if !(1..=1024).contains(&w) || !(1..=1024).contains(&hgt) {
                DeleteObject(h);
                return None;
            }
            let mut data = vec![0u8; (w * hgt * 4) as usize];
            let dc = GetDC(null_mut());
            let ok = GetDIBits(
                dc,
                h,
                0,
                hgt as u32,
                data.as_mut_ptr().cast(),
                &mut info(w, hgt),
                DIB_RGB_COLORS,
            );
            ReleaseDC(null_mut(), dc);
            DeleteObject(h);
            if ok == 0 {
                return None;
            }
            let mut image = null_mut();
            if GdipCreateBitmapFromScan0(w, hgt, 4 * w, PARGB, data.as_ptr(), &mut image) != 0 {
                return None;
            }
            Some(Self {
                image,
                _pixels: data,
            })
        }
    }
}
#[derive(Default)]
pub struct Cache(HashMap<String, Option<Icon>>);
impl Cache {
    pub fn get(&mut self, path: &str) -> Option<*mut GpBitmap> {
        if self.0.len() > 300 {
            self.0.clear()
        }
        self.0
            .entry(path.into())
            .or_insert_with(|| Icon::load(path))
            .as_ref()
            .map(|i| i.image)
    }
}
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    dc: HDC,
    old: HGDIOBJ,
    dib: HBITMAP,
    bits: *mut u8,
    image: *mut GpBitmap,
    g: *mut GpGraphics,
    family: *mut GpFontFamily,
    symbols: *mut GpFontFamily,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteFontFamily(self.family);
            if !self.symbols.is_null() {
                GdipDeleteFontFamily(self.symbols);
            }
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.image.cast());
            SelectObject(self.dc, self.old);
            DeleteObject(self.dib);
            DeleteDC(self.dc);
        }
    }
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut data = null_mut();
            let dib = CreateDIBSection(dc, &info(w, h), DIB_RGB_COLORS, &mut data, null_mut(), 0);
            assert!(!dib.is_null());
            let old = SelectObject(dc, dib);
            let bits = data.cast::<u8>();
            let mut image = null_mut();
            let mut g = null_mut();
            assert_eq!(
                GdipCreateBitmapFromScan0(w, h, w * 4, PARGB, bits, &mut image),
                0
            );
            GdipGetImageGraphicsContext(image.cast(), &mut g);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            let mut family = null_mut();
            GdipCreateFontFamilyFromName(wide("Segoe UI").as_ptr(), null_mut(), &mut family);
            let mut symbols = null_mut();
            if GdipCreateFontFamilyFromName(
                wide("Segoe Fluent Icons").as_ptr(),
                null_mut(),
                &mut symbols,
            ) != 0
            {
                GdipCreateFontFamilyFromName(
                    wide("Segoe MDL2 Assets").as_ptr(),
                    null_mut(),
                    &mut symbols,
                );
            }
            Self {
                w,
                h,
                dc,
                old,
                dib,
                bits,
                image,
                g,
                family,
                symbols,
            }
        }
    }
    pub fn clear(&self) {
        unsafe {
            GdipGraphicsClear(self.g, 0);
        }
    }
    pub fn scale(&self, factor: f32) {
        unsafe {
            GdipResetWorldTransform(self.g);
            GdipScaleWorldTransform(self.g, factor, factor, 0);
        }
    }
    pub fn paint_window(&self, hwnd: HWND) {
        unsafe {
            GdipFlush(self.g, 1);
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            BitBlt(dc, 0, 0, self.w, self.h, self.dc, 0, 0, SRCCOPY);
            EndPaint(hwnd, &paint);
        }
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, r: i32, col: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(col, &mut brush);
            let d = (r * 2).min(w).min(h);
            if d <= 0 {
                GdipFillRectangleI(self.g, brush.cast(), x, y, w, h);
            } else if d == w && d == h {
                GdipFillEllipseI(self.g, brush.cast(), x, y, w, h);
            } else {
                let mut p = null_mut();
                GdipCreatePath(0, &mut p);
                for (left, top, angle) in [
                    (x, y, 180.),
                    (x + w - d, y, 270.),
                    (x + w - d, y + h - d, 0.),
                    (x, y + h - d, 90.),
                ] {
                    GdipAddPathArcI(p, left, top, d, d, angle, 90.);
                }
                GdipClosePathFigure(p);
                GdipFillPath(self.g, brush.cast(), p);
                GdipDeletePath(p);
            }
            GdipDeleteBrush(brush.cast());
        }
    }
    pub fn text(&self, s: &str, area: [i32; 4], size: i32, color: u32, bold: bool, center: bool) {
        unsafe {
            let mut font = null_mut();
            let mut brush = null_mut();
            let mut fmt = null_mut();
            let symbol = s
                .chars()
                .next()
                .is_some_and(|ch| ('\u{e000}'..='\u{f8ff}').contains(&ch));
            GdipCreateFont(
                if symbol { self.symbols } else { self.family },
                size as f32,
                (bold && !symbol) as i32,
                UnitPixel,
                &mut font,
            );
            GdipCreateSolidFill(color, &mut brush);
            GdipCreateStringFormat(0x1000, 0, &mut fmt);
            GdipSetStringFormatAlign(fmt, center as i32);
            GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
            GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
            let [x, y, w, h] = area;
            let rect = RectF {
                X: x as f32,
                Y: y as f32,
                Width: w as f32,
                Height: h as f32,
            };
            GdipDrawString(self.g, wide(s).as_ptr(), -1, font, &rect, fmt, brush.cast());
            GdipDeleteStringFormat(fmt);
            GdipDeleteFont(font);
            GdipDeleteBrush(brush.cast());
        }
    }
    pub fn icon(&self, cache: &mut Cache, path: &str, name: &str, x: i32, y: i32, s: i32) {
        if let Some(img) = cache.get(path) {
            unsafe {
                GdipDrawImageRectI(self.g, img.cast(), x, y, s, s);
            }
        } else {
            self.rect(x, y, s, s, s / 4, 0xff434958);
            self.text(
                &name.chars().take(1).collect::<String>(),
                [x, y, s, s],
                s / 2,
                0xffffffff,
                true,
                true,
            );
        }
    }
    pub fn display(&self, h: HWND, x: i32, y: i32) {
        unsafe {
            GdipFlush(self.g, 1);
            let blend = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            };
            UpdateLayeredWindow(
                h,
                null_mut(),
                &POINT { x, y },
                &SIZE {
                    cx: self.w,
                    cy: self.h,
                },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
    pub fn save(&self, path: &str) {
        let mut data = unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize)
        }
        .to_vec();
        for p in data.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            let a = p[3].max(1) as u16;
            for c in &mut p[..3] {
                *c = ((*c as u16 * 255 / a).min(255)) as u8
            }
        }
        let mut enc = png::Encoder::new(
            std::fs::File::create(path).unwrap(),
            self.w as u32,
            self.h as u32,
        );
        enc.set_color(png::ColorType::Rgba);
        enc.write_header().unwrap().write_image_data(&data).unwrap();
    }
}
pub fn wallpaper() -> String {
    let mut buf = [0; 2048];
    unsafe {
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, 2048, buf.as_mut_ptr().cast(), 0);
    }
    shell::string(&buf)
}
pub fn sample(path: &str) -> Option<u32> {
    unsafe {
        let mut img = null_mut();
        if GdipLoadImageFromFile(wide(path).as_ptr(), &mut img) != 0 {
            return None;
        }
        let (mut w, mut h) = (0, 0);
        GdipGetImageWidth(img, &mut w);
        GdipGetImageHeight(img, &mut h);
        let mut bins = [[0u32; 4]; 512];
        for i in 0..48 {
            for j in 0..32 {
                let mut color = 0;
                GdipBitmapGetPixel(
                    img.cast(),
                    (i * w / 48) as i32,
                    (j * h / 32) as i32,
                    &mut color,
                );
                let [_, r, g, b] = color.to_be_bytes().map(u32::from);
                let chroma = r.max(g).max(b) - r.min(g).min(b);
                if chroma < 28 || r.max(g).max(b) < 60 {
                    continue;
                }
                let weight = chroma;
                let bin = &mut bins[((r >> 5) * 64 + (g >> 5) * 8 + (b >> 5)) as usize];
                for (v, c) in bin.iter_mut().zip([1, r, g, b]) {
                    *v += weight * c
                }
            }
        }
        GdipDisposeImage(img);
        let [n, r, g, b] = *bins.iter().max_by_key(|x| x[0])?;
        if n == 0 {
            return None;
        }
        Some(0xff000000 | ((r / n) << 16) | ((g / n) << 8) | (b / n))
    }
}
