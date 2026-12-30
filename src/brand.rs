//! La marca de VEIL: un sol y, en diagonal, un velo de vidrio que lo tapa a medias. Los dibujos y el
//! icono los escribe `docs/desarrollo/plan/recetas/logo.py`, que también da estas curvas.
use crate::{Canvas, Theme};

const ICON: &[u8] = include_bytes!("../assets/veil.ico");
/// Punto de partida y curvas en un cuadrado de 100.
pub struct Shape(pub [f32; 2], pub &'static [[f32; 6]]);
/// La parte del sol que queda a la vista.
const SUN: Shape = Shape(
    [35.4, 95.7],
    &[
        [14.6, 89.1, 0.9, 69.3, 2.1, 47.5],
        [3.2, 25.7, 18.9, 7.5, 40.2, 3.0],
        [61.5, -1.4, 83.2, 9.0, 92.9, 28.5],
        [64.2, 40.5, 44.7, 64.8, 35.4, 95.7],
    ],
);
/// La que está detrás del velo.
const VEILED: Shape = Shape(
    [44.1, 97.6],
    &[
        [51.8, 71.3, 69.0, 50.6, 96.5, 38.2],
        [100.4, 53.6, 96.5, 69.9, 86.0, 81.7],
        [75.5, 93.6, 59.9, 99.6, 44.1, 97.6],
    ],
);
/// Con un solo color, para el dock y el contraste alto: lo tapado va a media tinta.
pub fn mark(b: &Canvas, area: [i32; 3], color: u32) {
    b.curves(&SUN, area, color);
    b.curves(&VEILED, area, crate::theme::alpha(color, 0.45))
}
/// Las imágenes del icono, con su lado.
fn images(ico: &[u8]) -> impl Iterator<Item = (i32, &[u8])> {
    (0..ico[4] as usize).map(|i| {
        let row = &ico[6 + 16 * i..][..16];
        let number = |at: usize| u32::from_le_bytes(row[at..at + 4].try_into().unwrap()) as usize;
        let side = if row[0] == 0 { 256 } else { row[0] as i32 };
        (side, &ico[number(12)..][..number(8)])
    })
}
/// Con sus colores, dentro de una ventana. Con contraste alto manda el tema.
pub fn logo(b: &Canvas, area: [i32; 3], t: &Theme) {
    let png = images(ICON).find(|i| i.0 == 256);
    if t.contrast || !png.is_some_and(|(_, png)| b.stamp(png, area)) {
        mark(b, area, t.accent)
    }
}

#[cfg(test)]
mod icon {
    use super::*;
    /// Cada tamaño del icono: las puntas libres, el sol arriba a la izquierda y el velo abajo.
    #[test]
    fn every_size_shows_the_sun_and_the_veil() {
        crate::draw::init();
        let sides: Vec<_> = images(ICON).map(|i| i.0).collect();
        assert_eq!(sides, [16, 20, 24, 32, 40, 48, 64, 256]);
        for (side, data) in images(ICON) {
            let at: Box<dyn Fn(i32, i32) -> [i32; 4]> = if side == 256 {
                let (pixels, _) = crate::draw::decode(data, side).unwrap();
                Box::new(move |x, y| {
                    let i = ((y * side + x) * 4) as usize;
                    [0, 1, 2, 3].map(|c| pixels[i + c] as i32)
                })
            } else {
                // De abajo arriba, detrás de un encabezado de 40.
                Box::new(move |x, y| {
                    let i = (40 + ((side - 1 - y) * side + x) * 4) as usize;
                    [0, 1, 2, 3].map(|c| data[i + c] as i32)
                })
            };
            assert_eq!(at(0, 0)[3], 0, "{side}");
            let [b, g, r, a] = at(side * 2 / 5, side * 2 / 5);
            assert!(a == 255 && r > 230 && r - b > 60 && g > 130, "sol {side}");
            let [b, g, r, a] = at(side * 3 / 4, side * 13 / 16);
            assert!(
                a > 200 && b > 90 && b > r && b > g,
                "velo {side}: {r} {g} {b} {a}"
            );
        }
    }
    /// Con un color se ven las dos partes, separadas, y nada se sale del cuadrado.
    #[test]
    fn one_colour_keeps_the_veil() {
        crate::draw::init();
        for side in [16, 24, 37, 48] {
            let b = Canvas::new(side, side);
            b.clear();
            mark(&b, [0, 0, side], 0xffffffff);
            let at =
                |x: f32, y: f32| b.pixel((side as f32 * x) as i32, (side as f32 * y) as i32) >> 24;
            let (sun, veiled) = (at(0.3, 0.4), at(0.76, 0.72));
            // De una parte a la otra se cruza la separación, que en 16 píxeles es de medio.
            let gap = (0..=40).map(|i| i as f32 / 40.);
            let gap = gap
                .map(|k| at(0.3 + 0.46 * k, 0.4 + 0.32 * k))
                .min()
                .unwrap();
            let seen = format!("{side}: {sun} {veiled} {gap}");
            assert!(sun > 240 && (90..150).contains(&veiled), "{seen}");
            assert!(gap + if side < 24 { 0 } else { 30 } < veiled, "{seen}");
            assert_eq!(at(0.02, 0.02), 0);
        }
    }
    #[test]
    fn the_logo_fills_its_place() {
        crate::draw::init();
        let c = crate::Config::factory();
        let mut t = Theme::with(&c, "", true);
        for contrast in [false, true] {
            t.contrast = contrast;
            let b = Canvas::new(144, 144);
            b.clear();
            b.scale(2.);
            logo(&b, [0, 0, 72], &t);
            assert!(b.pixel(50, 50) >> 24 > 240 && b.pixel(0, 0) >> 24 == 0);
            assert_eq!(b.pixel(128, 90) >> 24 > 250, !contrast);
        }
    }
}
