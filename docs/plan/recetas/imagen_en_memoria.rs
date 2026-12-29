//! Receta probada: decodifica una imagen desde memoria con GDI+ y la dibuja recortada a cuadrado.
//! El flujo tiene que vivir tanto como la imagen: GDI+ lee de él cuando dibuja.
use std::{ptr::*, time::*};
use windows_sys::Win32::{Graphics::GdiPlus::*, UI::Shell::SHCreateMemStream};
fn main() {
    unsafe {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..std::mem::zeroed()
        };
        assert_eq!(GdiplusStartup(&mut token, &input, null_mut()), 0);
        let data = std::fs::read(std::env::args().nth(1).expect("falta la imagen")).unwrap();
        let t = Instant::now();
        let stream = SHCreateMemStream(data.as_ptr(), data.len() as u32);
        let mut source = null_mut();
        assert_eq!(GdipCreateBitmapFromStream(stream.cast(), &mut source), 0);
        let (mut w, mut h) = (0, 0);
        GdipGetImageWidth(source.cast(), &mut w);
        GdipGetImageHeight(source.cast(), &mut h);
        // Copia reducida: después de esto se pueden soltar el original y el flujo.
        let side = 96;
        let (mut copy, mut g) = (null_mut(), null_mut());
        GdipCreateBitmapFromScan0(side, side, 0, 0x000E200B, null_mut(), &mut copy);
        GdipGetImageGraphicsContext(copy.cast(), &mut g);
        GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        // Sin esto el borde de la imagen se mezcla con transparente.
        let mut wrap = null_mut();
        GdipCreateImageAttributes(&mut wrap);
        GdipSetImageAttributesWrapMode(wrap, WrapModeTileFlipXY, 0, 0);
        let cut = w.min(h) as i32;
        let (x, y) = ((w as i32 - cut) / 2, (h as i32 - cut) / 2);
        let drawn = GdipDrawImageRectRectI(
            g,
            source.cast(),
            0,
            0,
            side,
            side,
            x,
            y,
            cut,
            cut,
            UnitPixel,
            wrap,
            0,
            null_mut(),
        );
        let mut pixel = 0;
        GdipBitmapGetPixel(copy, side / 2, side / 2, &mut pixel);
        println!(
            "{w}×{h} reducida a {side}, estado {drawn}, centro #{pixel:08x}, {:?}",
            t.elapsed()
        );
        rounded(copy, side);
        GdipDisposeImageAttributes(wrap);
        GdipDeleteGraphics(g);
        GdipDisposeImage(source.cast());
        GdipDisposeImage(copy.cast());
        GdiplusShutdown(token);
    }
}

/// Esquinas redondeadas con borde suave: se rellena un trazado con la imagen como textura.
/// Un recorte con `GdipSetClipPath` deja las esquinas dentadas.
unsafe fn rounded(image: *mut GpBitmap, side: i32) {
    // Mismo caso que un panel de VEIL: lienzo escalado y medidas lógicas.
    let (factor, x, y, size, r) = (1.25f32, 10, 10, 60, 14);
    let (mut canvas, mut g) = (null_mut(), null_mut());
    GdipCreateBitmapFromScan0(100, 100, 0, 0x000E200B, null_mut(), &mut canvas);
    GdipGetImageGraphicsContext(canvas.cast(), &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    GdipScaleWorldTransform(g, factor, factor, MatrixOrderPrepend);
    let mut brush = null_mut();
    assert_eq!(
        GdipCreateTexture(image.cast(), WrapModeTileFlipXY, &mut brush),
        0
    );
    // Primero mover, después encoger: con «Prepend» la última orden se aplica antes.
    GdipTranslateTextureTransform(brush, x as f32, y as f32, MatrixOrderPrepend);
    let k = size as f32 / side as f32;
    GdipScaleTextureTransform(brush, k, k, MatrixOrderPrepend);
    let (mut path, d) = (null_mut(), r * 2);
    GdipCreatePath(0, &mut path);
    for (l, t, a) in [
        (x, y, 180.),
        (x + size - d, y, 270.),
        (x + size - d, y + size - d, 0.),
        (x, y + size - d, 90.),
    ] {
        GdipAddPathArcI(path, l, t, d, d, a, 90.);
    }
    GdipClosePathFigure(path);
    assert_eq!(GdipFillPath(g, brush.cast(), path), 0);
    let at = |x, y| {
        let mut c = 0;
        GdipBitmapGetPixel(canvas, x, y, &mut c);
        c >> 24
    };
    let edge = (12..32).filter(|&i| (1..255).contains(&at(i, 13))).count();
    println!(
        "esquina {}, centro {}, borde derecho {}, fuera {}, píxeles suaves {edge}",
        at(13, 13),
        at(50, 50),
        at(86, 50),
        at(89, 50)
    );
    assert!(at(13, 13) == 0 && at(50, 50) == 255 && at(86, 50) == 255 && at(89, 50) == 0);
    assert!(edge > 0);
    GdipDeletePath(path);
    GdipDeleteBrush(brush.cast());
    GdipDeleteGraphics(g);
    GdipDisposeImage(canvas.cast());
}
