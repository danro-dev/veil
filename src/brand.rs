//! La flor de VEIL y su icono. `assets/veil.ico` sale de acá: si cambia el dibujo, hay que
//! volver a escribirlo con `build.cmd test --locked write_icon -- --ignored`.
use crate::Canvas;

/// La flor en un cuadrado, con sus dos colores.
pub fn flower(b: &Canvas, [x, y, side]: [i32; 3], petals: u32, heart: u32) {
    let (s, cx, cy) = (side as f32, x + side / 2, y + side / 2);
    // Pétalos sueltos y separados: a 16 píxeles todavía se cuentan las puntas.
    let (reach, d) = ((s * 0.335) as i32, (s * 0.31) as i32);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let at = |v: f32, c: i32| c + (v * reach as f32).round() as i32 - d / 2;
        b.rect(at(a.cos(), cx), at(a.sin(), cy), d, d, d, petals)
    }
    let core = (s * 0.52) as i32;
    b.rect(cx - core / 2, cy - core / 2, core, core, core, petals);
    let core = (s * 0.26) as i32;
    b.rect(cx - core / 2, cy - core / 2, core, core, core, heart)
}

#[cfg(test)]
mod icon {
    use super::*;
    pub const SIZES: [i32; 7] = [16, 20, 24, 32, 48, 64, 256];
    const PETALS: u32 = 0xffb29cff;
    const HEART: u32 = 0xff2b2340;
    fn draw(side: i32) -> Canvas {
        crate::draw::init();
        let b = Canvas::new(side, side);
        b.clear();
        // Se piensa en 1024 para que las cuentas enteras no se noten.
        b.scale(side as f32 / 1024.);
        flower(&b, [0, 0, 1024], PETALS, HEART);
        b
    }
    /// Color sin multiplicar por la transparencia, de arriba abajo.
    fn straight(b: &Canvas) -> Vec<u8> {
        let mut data = b.snapshot();
        for p in data.as_chunks_mut::<4>().0 {
            let a = p[3].max(1) as u16;
            for c in &mut p[..3] {
                *c = (*c as u16 * 255 / a).min(255) as u8
            }
        }
        data
    }
    /// Hasta 64 va como mapa de bits, que entienden todos; 256 va como PNG.
    fn image(side: i32) -> Vec<u8> {
        let b = draw(side);
        if side > 64 {
            let file = std::env::temp_dir().join(format!("veil-icono-{}.png", std::process::id()));
            b.export(&file).unwrap();
            let data = std::fs::read(&file).unwrap();
            let _ = std::fs::remove_file(file);
            return data;
        }
        let mut out = vec![];
        for v in [40, side, side * 2] {
            out.extend((v as u32).to_le_bytes())
        }
        out.extend([1, 0, 32, 0]);
        out.extend([0; 24]);
        let pixels = straight(&b);
        let row = side as usize * 4;
        pixels.chunks(row).rev().for_each(|r| out.extend(r));
        // La máscara va vacía: con 32 bits manda la transparencia.
        out.extend(vec![0; (side as usize).div_ceil(32) * 4 * side as usize]);
        out
    }
    pub fn file() -> Vec<u8> {
        let images: Vec<_> = SIZES.map(|s| (s, image(s))).into();
        let mut out = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
        let mut at = 6 + 16 * SIZES.len();
        for (side, data) in &images {
            out.extend([*side as u8, *side as u8, 0, 0, 1, 0, 32, 0]);
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((at as u32).to_le_bytes());
            at += data.len()
        }
        images.iter().for_each(|i| out.extend(&i.1));
        out
    }
    #[test]
    #[ignore = "reescribe assets/veil.ico"]
    fn write_icon() {
        std::fs::write(
            concat!(env!("CARGO_MANIFEST_DIR"), "/assets/veil.ico"),
            file(),
        )
        .unwrap();
        for side in SIZES {
            draw(side).save(&format!("icono-{side}.preview.png"))
        }
    }
    #[test]
    fn the_icon_is_the_flower() {
        let ico = include_bytes!("../assets/veil.ico");
        assert_eq!(ico[4] as usize, SIZES.len());
        for (i, side) in SIZES.into_iter().enumerate() {
            assert_eq!(ico[6 + 16 * i] as i32, side % 256);
            let b = draw(side);
            // Las esquinas quedan libres y el centro se distingue de los pétalos.
            assert_eq!(b.pixel(0, 0) >> 24, 0, "{side}");
            let (heart, petal) = (b.pixel(side / 2, side / 2), b.pixel(side / 2, side / 5));
            assert!(petal >> 24 > 200 && heart >> 24 > 200, "{side}");
            let light = |c: u32| (c >> 8 & 255) as i32;
            assert!(
                light(petal) - light(heart) > 60,
                "{side}: {petal:x} {heart:x}"
            );
        }
    }
}
