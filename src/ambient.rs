//! Lo que Windows decide por la persona: claro u oscuro, tamaño del texto y la hora del día.
use crate::{events, wide};
use std::{
    cell::RefCell,
    ptr::null_mut,
    sync::atomic::{AtomicU32, Ordering},
};
use windows::{Foundation::TypedEventHandler, UI::ViewManagement::UISettings};
use windows_sys::Win32::{Foundation::HWND, System::Registry::*, UI::WindowsAndMessaging::*};

/// Centésimas, para poder leerlo desde cualquier hilo.
static TEXT: AtomicU32 = AtomicU32::new(100);
thread_local! {static WATCH: RefCell<Option<UISettings>> = const { RefCell::new(None) };}

pub fn text_factor() -> f32 {
    TEXT.load(Ordering::Relaxed) as f32 / 100.
}
fn read_text(settings: &UISettings) {
    if let Ok(v) = settings.TextScaleFactor() {
        TEXT.store(
            (v * 100.).round().clamp(100., 225.) as u32,
            Ordering::Relaxed,
        )
    }
}
/// Avisa a la ventana cuando cambian los colores o el tamaño de texto de Windows.
pub fn watch(dock: HWND) {
    let Ok(settings) = UISettings::new() else {
        return;
    };
    read_text(&settings);
    let dock = dock as isize;
    let tell = move || unsafe {
        PostMessageW(dock as HWND, events::LOOK, 0, 0);
    };
    let _ = settings.ColorValuesChanged(&TypedEventHandler::new(move |_, _| {
        tell();
        Ok(())
    }));
    let _ = settings.TextScaleFactorChanged(&TypedEventHandler::new(
        move |s: windows::core::Ref<UISettings>, _| {
            if let Some(s) = s.as_ref() {
                read_text(s)
            }
            tell();
            Ok(())
        },
    ));
    WATCH.set(Some(settings))
}
/// Si las aplicaciones de Windows están en modo claro. Solo lectura.
pub fn light_apps() -> bool {
    let (mut value, mut size) = (1u32, 4u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        ) != 0
            || value != 0
    }
}
/// «07:30» en minutos desde medianoche.
pub fn minutes(text: &str) -> Option<u32> {
    let (h, m) = text.split_once(':')?;
    let digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(h) || !digits(m) {
        return None;
    }
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
/// Hora fija de las capturas, en segundos desde 1970. Cero es la de verdad.
#[cfg(debug_assertions)]
static HELD: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
/// Para el reloj de VEIL a esta hora de hoy, solo en las capturas.
#[cfg(debug_assertions)]
pub fn hold(hour: u16, minute: u16, second: u16) {
    HELD.store(0, std::sync::atomic::Ordering::Relaxed);
    let (t, clock) = (crate::system::now(), |h: u16, m: u16, s: u16| {
        h as i64 * 3600 + m as i64 * 60 + s as i64
    });
    let at = unix() - clock(t.wHour, t.wMinute, t.wSecond) + clock(hour, minute, second);
    HELD.store(at, std::sync::atomic::Ordering::Relaxed)
}
/// Y ese día, contado desde 1970: el calendario de muestra tiene el suyo.
#[cfg(debug_assertions)]
pub fn hold_day(day: i64) {
    let at = unix();
    let at = at + (day - at.div_euclid(86_400)) * 86_400;
    HELD.store(at, std::sync::atomic::Ordering::Relaxed)
}
#[cfg(debug_assertions)]
pub fn held() -> Option<i64> {
    Some(HELD.load(std::sync::atomic::Ordering::Relaxed)).filter(|v| *v != 0)
}
/// Segundos desde 1970.
pub fn unix() -> i64 {
    #[cfg(debug_assertions)]
    if let Some(at) = held() {
        return at;
    }
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
pub fn clock(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}
pub fn now() -> u32 {
    let t = crate::system::now();
    t.wHour as u32 * 60 + t.wMinute as u32
}
/// Si a esa hora corresponde el modo oscuro. Los horarios pueden cruzar la medianoche.
pub fn night(at: u32, light: &str, dark: &str) -> bool {
    let (light, dark) = (minutes(light).unwrap_or(420), minutes(dark).unwrap_or(1140));
    if light <= dark {
        !(light..dark).contains(&at)
    } else {
        (dark..light).contains(&at)
    }
}
#[test]
fn schedule() {
    let at = |t: &str, l: &str, d: &str| night(minutes(t).unwrap(), l, d);
    assert!(at("06:59", "07:00", "19:00") && !at("07:00", "07:00", "19:00"));
    assert!(at("19:00", "07:00", "19:00") && at("23:59", "07:00", "19:00"));
    // Claro de noche: quien trabaja a contraturno.
    assert!(at("12:00", "20:00", "04:00") && !at("23:00", "20:00", "04:00"));
    for bad in ["7:00", "24:00", "07:60", "", "0700", "+7:00"] {
        assert!(minutes(bad).is_none(), "{bad}")
    }
    assert_eq!(clock(minutes("08:05").unwrap()), "08:05");
}
