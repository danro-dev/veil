//! El color como se percibe: luz, intensidad y tono (OKLCH). Dos colores con la misma luz se ven
//! igual de claros aunque uno sea amarillo y otro azul: así una fila de iconos queda pareja.

/// Luz de 0 a 1, intensidad de 0 a 0,37 y tono en grados.
pub type Lch = [f32; 3];

pub fn split(color: u32) -> Lch {
    let [_, r, g, b] = color.to_be_bytes().map(|v| {
        let v = f32::from(v) / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let light = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    [light, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.)]
}
fn linear([light, chroma, hue]: Lch) -> [f32; 3] {
    let (sin, cos) = hue.to_radians().sin_cos();
    let (a, b) = (chroma * cos, chroma * sin);
    let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}
/// El color opaco más parecido que la pantalla puede mostrar: si no llega, baja la intensidad.
pub fn join([light, chroma, hue]: Lch) -> u32 {
    let light = light.clamp(0., 1.);
    let fits = |c: f32| {
        let rgb = linear([light, c, hue]);
        // Cerca del negro hasta un resto mínimo tiñe.
        let slack = 0.0005 * (light * 4.).min(1.);
        rgb.iter().all(|v| (-slack..=1. + slack).contains(v))
    };
    let mut chroma = chroma.max(0.);
    if !fits(chroma) {
        let (mut low, mut high) = (0., chroma);
        for _ in 0..14 {
            let mid = (low + high) / 2.;
            if fits(mid) {
                low = mid
            } else {
                high = mid
            }
        }
        chroma = low
    }
    let [r, g, b] = linear([light, chroma, hue]).map(|v| {
        let v = v.clamp(0., 1.);
        let v = if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        };
        (v * 255.).round() as u8
    });
    u32::from_be_bytes([255, r, g, b])
}
/// El mismo tono con otra luz y otra intensidad.
pub fn at(color: u32, light: f32, chroma: f32) -> u32 {
    join([light, chroma, split(color)[2]])
}
/// Corre el tono unos grados sin tocar lo demás.
pub fn turn(color: u32, degrees: f32) -> u32 {
    let [l, c, h] = split(color);
    join([l, c, (h + degrees).rem_euclid(360.)])
}
/// Un gris no tiene tono del que partir.
pub fn gray(color: u32) -> bool {
    split(color)[1] < 0.03
}

#[test]
fn colors_come_back() {
    for color in [
        0xff00_0000,
        0xffff_ffff,
        0xff2f_7ae5,
        0xffff_c35c,
        0xff0b_6b50,
        0xffb8_006c,
        0xff80_8080,
    ] {
        let back = join(split(color));
        for shift in [0, 8, 16] {
            let part = |c: u32| (c >> shift & 255) as i32;
            assert!((part(color) - part(back)).abs() <= 1, "{color:x} {back:x}");
        }
    }
    // Un color imposible queda en el más intenso posible, con su luz y su tono.
    let [l, c, h] = split(join([0.7, 0.9, 250.]));
    assert!((l - 0.7).abs() < 0.01 && c < 0.3 && (h - 250.).abs() < 2.);
    assert!(gray(0xff70_7274) && !gray(0xff2f_7ae5));
    let turned = split(turn(0xff2f_7ae5, 120.))[2];
    let from = split(0xff2f_7ae5)[2];
    assert!(((turned - from).rem_euclid(360.) - 120.).abs() < 3.);
}
