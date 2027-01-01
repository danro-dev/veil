//! Trazos, degradados y el material de las superficies: relleno, luz de arriba, filo y borde.
//! Paneles, menús, widgets, dock y barra pasan por acá, así cambian todos juntos con el tema.
use super::Canvas;
use crate::theme::{alpha, Material, Theme};
use std::{cell::RefCell, ptr::*};
use windows_sys::Win32::Graphics::GdiPlus::*;

/// Cómo se pinta: un color parejo o un degradado que cruza una zona con cierto ángulo.
#[derive(Clone, Debug)]
pub enum Fill {
    Flat(u32),
    Fade([f32; 4], Vec<(f32, u32)>, f32),
}
impl From<u32> for Fill {
    fn from(color: u32) -> Self {
        Self::Flat(color)
    }
}
impl Fill {
    /// De un color a otro, de arriba abajo.
    pub fn down(area: [f32; 4], from: u32, to: u32) -> Self {
        Self::Fade(area, vec![(0., from), (1., to)], 90.)
    }
    unsafe fn brush(&self) -> *mut GpBrush {
        match self {
            Self::Flat(color) => solid(*color),
            Self::Fade([x, y, w, h], stops, angle) => {
                let flat = solid(stops.first().map_or(0, |s| s.1));
                if *w <= 0. || *h <= 0. || stops.len() < 2 {
                    return flat;
                }
                // Un punto de más: en el borde justo GDI+ repite el otro extremo.
                let area = RectF {
                    X: x - 0.5,
                    Y: y - 0.5,
                    Width: w + 1.,
                    Height: h + 1.,
                };
                let mut brush = null_mut();
                let (first, last) = (stops[0].1, stops[stops.len() - 1].1);
                let made = GdipCreateLineBrushFromRectWithAngle(
                    &area,
                    first,
                    last,
                    *angle,
                    0,
                    WrapModeTileFlipXY,
                    &mut brush,
                );
                if made != 0 {
                    return flat;
                }
                GdipDeleteBrush(flat);
                if stops.len() > 2 {
                    let colors: Vec<u32> = stops.iter().map(|s| s.1).collect();
                    let places: Vec<f32> = stops.iter().map(|s| s.0).collect();
                    let n = stops.len() as i32;
                    GdipSetLinePresetBlend(brush, colors.as_ptr(), places.as_ptr(), n);
                }
                brush.cast()
            }
        }
    }
}
unsafe fn solid(color: u32) -> *mut GpBrush {
    let mut brush = null_mut();
    GdipCreateSolidFill(color, &mut brush);
    brush.cast()
}
/// Una silueta para rellenar o repasar.
pub struct Track(*mut GpPath);
impl Drop for Track {
    fn drop(&mut self) {
        unsafe {
            GdipDeletePath(self.0);
        }
    }
}
impl Track {
    pub fn new() -> Self {
        let mut p = null_mut();
        // Con relleno por vueltas, dos partes encimadas se suman en vez de hacer un agujero.
        unsafe { GdipCreatePath(FillModeWinding, &mut p) };
        Self(p)
    }
    /// Una figura cerrada por estos puntos.
    pub fn points(at: &[[f32; 2]]) -> Self {
        let out = Self::new();
        let at: Vec<_> = at.iter().map(|[x, y]| PointF { X: *x, Y: *y }).collect();
        unsafe { GdipAddPathPolygon(out.0, at.as_ptr(), at.len() as i32) };
        out
    }
    pub fn round([x, y, w, h]: [f32; 4], r: f32) -> Self {
        let out = Self::new();
        out.add_round([x, y, w, h], r);
        out
    }
    pub fn add_round(&self, [x, y, w, h]: [f32; 4], r: f32) {
        let d = (r * 2.).min(w).min(h);
        unsafe {
            if d > 0.01 {
                for (left, top, angle) in [
                    (x, y, 180.),
                    (x + w - d, y, 270.),
                    (x + w - d, y + h - d, 0.),
                    (x, y + h - d, 90.),
                ] {
                    GdipAddPathArc(self.0, left, top, d, d, angle, 90.);
                }
            } else {
                GdipAddPathRectangle(self.0, x, y, w, h);
            }
            GdipClosePathFigure(self.0);
        }
    }
    pub fn add_oval(&self, [x, y, w, h]: [f32; 4]) {
        unsafe {
            GdipAddPathEllipse(self.0, x, y, w, h);
        }
    }
    pub fn start(&self) {
        unsafe {
            GdipStartPathFigure(self.0);
        }
    }
    pub fn close(&self) {
        unsafe {
            GdipClosePathFigure(self.0);
        }
    }
    pub fn line(&self, [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) {
        unsafe {
            GdipAddPathLine(self.0, ax, ay, bx, by);
        }
    }
    pub fn bend(&self, a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) {
        unsafe {
            GdipAddPathBezier(self.0, a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1]);
        }
    }
}
/// Grano del vidrio esmerilado: rompe lo liso sin llegar a verse como ruido.
const GRAIN: i32 = 96;
thread_local! {static DUST:RefCell<Option<Canvas>>=const{RefCell::new(None)};}
fn dust() -> Canvas {
    let b = Canvas::new(GRAIN, GRAIN);
    b.clear();
    let mut seed = 0x9e37_79b9_u32;
    let size = (GRAIN * GRAIN * 4) as usize;
    let data = unsafe { std::slice::from_raw_parts_mut(b.bits, size) };
    for p in data.as_chunks_mut::<4>().0 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        // Mitad claro y mitad oscuro: el promedio no aclara ni oscurece.
        let a = (seed >> 8 & 15) as u8;
        *p = if seed & 1 == 0 {
            [a, a, a, a]
        } else {
            [0, 0, 0, a]
        }
    }
    b
}
impl Canvas {
    pub fn paint(&self, p: &Track, ink: &Fill) {
        unsafe {
            let brush = ink.brush();
            GdipFillPath(self.g, brush, p.0);
            GdipDeleteBrush(brush);
        }
    }
    /// Repasa una silueta con las puntas y las esquinas redondeadas.
    pub fn follow(&self, p: &Track, width: f32, ink: &Fill) {
        if width <= 0. {
            return;
        }
        unsafe {
            let (brush, mut pen) = (ink.brush(), null_mut());
            GdipCreatePen2(brush, width, UnitWorld, &mut pen);
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawPath(self.g, pen, p.0);
            GdipDeletePen(pen);
            GdipDeleteBrush(brush);
        }
    }
    /// Lo que se dibuje adentro borra en vez de pintar.
    pub fn erase(&self, f: impl FnOnce()) {
        unsafe {
            GdipSetCompositingMode(self.g, CompositingModeSourceCopy);
            f();
            GdipSetCompositingMode(self.g, CompositingModeSourceOver);
        }
    }
    /// Dibuja solo dentro de una silueta. El corte no suaviza: conviene taparlo con un filo.
    pub fn within(&self, p: &Track, f: impl FnOnce()) {
        let mut state = 0;
        unsafe {
            GdipSaveGraphics(self.g, &mut state);
            GdipSetClipPath(self.g, p.0, CombineModeIntersect);
        }
        f();
        unsafe {
            GdipRestoreGraphics(self.g, state);
        }
    }
    /// Relleno de una superficie: su color o el degradado del tema y, encima, la luz del material.
    fn coat(&self, p: &Track, area: [f32; 4], fill: u32, t: &Theme) {
        // Solo la superficie del tema lleva su degradado: un aviso de otro color sigue siendo suyo.
        let own = (fill ^ t.bg) & 0xff_ffff == 0;
        match t.sky.filter(|_| own && !t.contrast) {
            Some(sky) => {
                let [from, to] = sky.map(|c| c & 0xff_ffff | fill & 0xff00_0000);
                self.paint(p, &Fill::Fade(area, vec![(0., from), (1., to)], 58.))
            }
            None => self.paint(p, &fill.into()),
        }
        let light = t.sheen();
        if light <= 0. || fill >> 24 == 0 {
            return;
        }
        let white = |a: f32| alpha(0xff_ffff, a);
        let stops = match t.material {
            // El líquido junta la luz arriba y vuelve a tomarla abajo, como una gota.
            Material::Liquid => vec![
                (0., white(light)),
                (0.34, white(light * 0.16)),
                (0.72, white(0.)),
                (1., white(light * 0.42)),
            ],
            Material::Frost => vec![(0., white(light)), (1., white(light * 0.35))],
            _ => vec![
                (0., white(light)),
                (0.42, white(light * 0.3)),
                (1., white(0.)),
            ],
        };
        self.paint(p, &Fill::Fade(area, stops, 90.));
        if t.material == Material::Frost {
            DUST.with_borrow_mut(|d| self.tiled(d.get_or_insert_with(dust), p))
        }
    }
    /// Repite otro lienzo dentro de una silueta.
    fn tiled(&self, tile: &Canvas, p: &Track) {
        unsafe {
            GdipFlush(tile.g, 1);
            let mut brush = null_mut();
            if GdipCreateTexture(tile.image.cast(), WrapModeTile, &mut brush) != 0 {
                return;
            }
            // El grano mide un píxel aunque el lienzo esté ampliado.
            let k = 1. / self.factor.get().max(0.1);
            GdipScaleTextureTransform(brush, k, k, MatrixOrderPrepend);
            GdipFillPath(self.g, brush.cast(), p.0);
            GdipDeleteBrush(brush.cast());
        }
    }
    /// Una superficie entera: fondo, reflejo y borde. La usan paneles, menús, widgets y la isla, así
    /// todas cambian juntas con el tema.
    pub fn pane(&self, area: [i32; 4], r: i32, fill: u32, t: &Theme, k: f32) {
        let [_, _, w, h] = area;
        if w <= 0 || h <= 0 {
            return;
        }
        let real = area.map(|v| v as f32);
        self.coat(&Track::round(real, r as f32), real, fill, t);
        self.frame(area, r, t, k)
    }
    /// El fondo de una ventana entera: el de los paneles, sin nada que se vea detrás.
    pub fn back(&self, area: [i32; 4], t: &Theme) {
        let real = area.map(|v| v as f32);
        self.coat(&Track::round(real, 0.), real, t.panel | 0xff00_0000, t)
    }
    /// El fondo de una superficie con cualquier contorno, sin borde.
    pub fn skin(&self, line: &[[f32; 2]], area: [i32; 4], fill: u32, t: &Theme) {
        self.coat(&Track::points(line), area.map(|v| v as f32), fill, t)
    }
    /// Borde de una superficie según el tema. `k` es la escala de lo que se dibuja en píxeles.
    pub fn frame(&self, area: [i32; 4], r: i32, t: &Theme, k: f32) {
        let width = if k == 1. {
            t.border
        } else {
            (t.border * k).round().max((t.border * k).min(1.))
        };
        let [x, y, w, h] = area;
        if t.glow {
            let inset = width.ceil() as i32;
            let area = [x + inset, y + inset, w - 2 * inset, h - 2 * inset];
            self.shine(area, (r - inset).max(0), k.max(1.))
        }
        self.edge_light(area.map(|v| v as f32), r as f32, width, t, k);
        if width > 0. {
            self.stroke(area, r, width, t.rim)
        }
    }
    /// El filo del cristal: una línea de luz por dentro del borde, más fuerte arriba.
    fn edge_light(&self, [x, y, w, h]: [f32; 4], r: f32, border: f32, t: &Theme, k: f32) {
        let force = t.rim_light();
        if force <= 0. || w < 8. || h < 8. {
            return;
        }
        let k = k.max(1.);
        let white = |a: f32| alpha(0xff_ffff, (a * force).clamp(0., 1.));
        let ring = |inset: f32| {
            let area = [x + inset, y + inset, w - 2. * inset, h - 2. * inset];
            (Track::round(area, (r - inset).max(0.)), area)
        };
        // Con fondo claro el filo tiene que ser casi blanco para notarse.
        let (top, side) = match (t.dark(), t.material) {
            (true, Material::Frost) => (0.2, 0.11),
            (true, _) => (0.26, 0.085),
            (false, _) => (0.95, 0.5),
        };
        // Lo que tarda en apagarse el brillo de arriba, sin pasar de un tercio del alto.
        let reach = ((r.max(10.) * 1.5) / h).min(0.36);
        let stops = |k: f32| match t.material {
            Material::Liquid => vec![
                (0., white(top * 2.3 * k)),
                (0.2, white(side * 2. * k)),
                (0.5, white(side * 0.5 * k)),
                (0.8, white(side * 1.4 * k)),
                (1., white(top * 1.5 * k)),
            ],
            _ => vec![
                (0., white(top * k)),
                (reach, white(side * k)),
                (1., white(side * k)),
            ],
        };
        let angle = if t.material == Material::Liquid {
            64.
        } else {
            90.
        };
        let line = self.crisp(k);
        if t.material == Material::Liquid {
            // El borde de una gota desvía la luz: unas líneas cada vez más tenues hacia adentro.
            for i in 1..6 {
                let fade = (1. - i as f32 / 6.).powi(2) * 0.42;
                let (p, area) = ring(border + (i as f32 + 0.5) * line);
                self.follow(&p, line * 1.2, &Fill::Fade(area, stops(fade), angle))
            }
        }
        let (p, area) = ring(border + line / 2.);
        self.follow(&p, line, &Fill::Fade(area, stops(1.), angle))
    }
    /// Barra de borde a borde que se abre en curva hacia los lados de la pantalla.
    pub fn hug(&self, h: i32, r: i32, t: &Theme, width: f32) {
        let w = self.w as f32;
        let (h, r) = (h as f32, r as f32);
        let body = Track::new();
        // El filo recorre solo el borde inferior; los laterales tocan la pantalla.
        let along = |lift: f32| {
            let p = Track::new();
            unsafe {
                if r > 0. {
                    let d = 2. * r + 2. * lift;
                    GdipAddPathArc(p.0, w - 2. * r - lift, h - lift, d, d, 0., -90.);
                    GdipAddPathArc(p.0, -lift, h - lift, d, d, 270., -90.);
                } else {
                    GdipAddPathLine(p.0, w, h - lift, 0., h - lift);
                }
            }
            p
        };
        unsafe {
            GdipAddPathLine(body.0, 0., 0., w, 0.);
            if r > 0. {
                GdipAddPathArc(body.0, w - 2. * r, h, 2. * r, 2. * r, 0., -90.);
                GdipAddPathArc(body.0, 0., h, 2. * r, 2. * r, 270., -90.);
            } else {
                GdipAddPathLine(body.0, w, h, 0., h);
            }
            GdipClosePathFigure(body.0);
        }
        self.coat(&body, [0., 0., w, h + r], t.bar, t);
        let light = t.rim_light();
        if light > 0. && h > 8. {
            let a = if t.dark() { 0.1 } else { 0.55 };
            let color = alpha(0xff_ffff, (a * light).min(1.));
            self.follow(&along(width + 0.5), 1., &color.into())
        }
        self.follow(&along(width / 2.), width, &t.rim.into())
    }
}
#[test]
fn material_keeps_the_surface() {
    super::init();
    let c = crate::Config::factory();
    for mode in ["dark", "light"] {
        for material in ["plain", "glass", "liquid", "frost"] {
            let mut c = c.clone();
            (c.mode, c.material) = (mode.into(), material.into());
            let t = Theme::with(&c, "", true);
            let b = Canvas::new(200, 120);
            b.clear();
            b.pane([10, 10, 180, 100], 20, t.panel, &t, 1.);
            // Las esquinas quedan afuera y el centro nunca tapa menos que el tinte pedido.
            assert_eq!(b.pixel(10, 10) >> 24, 0, "{material}");
            assert_eq!(b.pixel(4, 60), 0);
            let center = b.pixel(100, 60) >> 24;
            assert!(center + 3 >= t.panel >> 24, "{mode} {material}: {center}");
            // La luz viene de arriba.
            let bright = |c: u32| (c & 255) + (c >> 8 & 255) + (c >> 16 & 255);
            if material != "plain" {
                assert!(bright(b.pixel(100, 14)) >= bright(b.pixel(100, 60)));
            }
        }
    }
    // Con contraste alto no hay luces ni degradados: un solo color y el borde.
    let t = Theme::plain();
    let b = Canvas::new(100, 60);
    b.clear();
    b.pane([0, 0, 100, 60], 10, t.panel, &t, 1.);
    assert_eq!(b.pixel(50, 5), t.panel);
    assert_eq!(b.pixel(50, 50), t.panel);
}
