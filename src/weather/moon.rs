//! La luna, calculada: qué fase tiene y cuándo está llena. Alcanza con las correcciones más grandes
//! de Meeus; el error queda en minutos.
const HALF: i64 = 43_200;

/// Fase de 0 (nueva) a 1, con 0,25 en cuarto creciente y 0,5 en llena.
pub fn phase(unix: i64) -> f32 {
    // Siglos desde el mediodía del primero de enero de 2000.
    let t = (unix - 946_728_000) as f64 / 86_400. / 36_525.;
    let rad = |v: f64| v.rem_euclid(360.).to_radians();
    let d = 297.850_192_1 + 445_267.111_403_4 * t;
    let m = 357.529_109_2 + 35_999.050_290_9 * t;
    let n = 134.963_396_4 + 477_198.867_505_5 * t;
    // Separación entre la luna y el sol vista desde aquí.
    let angle = d + 6.289 * rad(n).sin() - 2.1 * rad(m).sin()
        + 1.274 * rad(2. * d - n).sin()
        + 0.658 * rad(2. * d).sin()
        + 0.214 * rad(2. * n).sin()
        + 0.11 * rad(d).sin();
    (angle.rem_euclid(360.) / 360.) as f32
}
/// Cuánto se ve iluminado, de 0 a 1.
pub fn lit(phase: f32) -> f32 {
    (1. - (phase * std::f32::consts::TAU).cos()) / 2.
}
pub fn name(phase: f32) -> &'static str {
    // Las cuatro fases con nombre propio duran más o menos un día.
    match phase {
        p if !(0.018..0.982).contains(&p) => tr!("Luna nueva"),
        p if p < 0.232 => tr!("Luna creciente"),
        p if p < 0.268 => tr!("Cuarto creciente"),
        p if p < 0.482 => tr!("Gibosa creciente"),
        p if p < 0.518 => tr!("Luna llena"),
        p if p < 0.732 => tr!("Gibosa menguante"),
        p if p < 0.768 => tr!("Cuarto menguante"),
        _ => tr!("Luna menguante"),
    }
}
/// Cuándo vuelve a estar en esa fase.
pub fn next(unix: i64, goal: f32) -> i64 {
    let left = |t: i64| (goal - phase(t)).rem_euclid(1.);
    let (mut a, mut last) = (unix, left(unix));
    // De a medio día hasta pasarse, y después se afina por mitades.
    for _ in 0..70 {
        let b = a + HALF;
        let now = left(b);
        if now > last {
            let (mut low, mut high) = (a, b);
            while high - low > 60 {
                let mid = (low + high) / 2;
                if left(mid) > last {
                    high = mid
                } else {
                    low = mid
                }
            }
            return high;
        }
        (a, last) = (b, now)
    }
    unix
}
/// Si la región de Windows queda en el hemisferio sur: desde ahí la luna se ve al revés.
pub fn south() -> bool {
    use std::sync::OnceLock;
    use windows_sys::Win32::Globalization::*;
    static SOUTH: OnceLock<bool> = OnceLock::new();
    *SOUTH.get_or_init(|| {
        let mut out = [0u16; 32];
        let n = unsafe {
            let id = GetUserGeoID(GEOCLASS_NATION);
            GetGeoInfoW(id, GEO_LATITUDE as _, out.as_mut_ptr(), out.len() as i32, 0)
        };
        let text = String::from_utf16_lossy(&out[..(n - 1).clamp(0, 31) as usize]);
        text.trim().starts_with('-')
    })
}
#[test]
fn known_moons() {
    // Lunas publicadas: nueva el 6/1/2000 18:14, llena el 21/1/2000 4:40, llena el 24/12/2026 1:28.
    let near = |a: f32, b: f32| ((a - b + 0.5).rem_euclid(1.) - 0.5).abs() < 0.004;
    for (at, want) in [
        (947_182_440, 0.),
        (948_429_600, 0.5),
        (1_798_075_680, 0.5),
        (1_786_556_220, 0.),
    ] {
        assert!(near(phase(at), want), "{at}: {}", phase(at));
        assert!((next(at - 5 * 86_400, want) - at).abs() < 3 * 3600, "{at}")
    }
    assert!((lit(0.5) - 1.).abs() < 1e-6 && lit(0.) < 1e-6);
    for i in 0..200 {
        assert!(!name(i as f32 / 200.).is_empty())
    }
}
