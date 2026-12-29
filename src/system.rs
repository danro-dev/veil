use crate::shell;
use std::ptr::null;
use windows::{
    core::Result,
    Networking::Connectivity::{NetworkConnectivityLevel as Level, NetworkInformation},
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::*,
    },
};
use windows_sys::Win32::{
    Foundation::{HWND, SYSTEMTIME},
    Globalization::LCIDToLocaleName,
    System::{Power::*, SystemInformation::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::GetWindowThreadProcessId},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Start,
    Advanced,
    Search,
    Tasks,
    Widgets,
    Desktop,
    Notifications,
    Quick,
    Tray,
    Language,
    Sound,
    Cast,
    Project,
    Emoji,
    Accessibility,
    TaskManager,
    Previous,
    Next,
    NewDesktop,
    Touch,
    TaskButtons,
}
impl Command {
    fn keys(self) -> Vec<u16> {
        use Command::*;
        match self {
            Start => vec![VK_CONTROL, VK_ESCAPE],
            TaskManager => vec![VK_CONTROL, VK_SHIFT, VK_ESCAPE],
            Sound => vec![VK_LWIN, VK_CONTROL, b'V' as u16],
            Previous => vec![VK_LWIN, VK_CONTROL, VK_LEFT],
            Next => vec![VK_LWIN, VK_CONTROL, VK_RIGHT],
            NewDesktop => vec![VK_LWIN, VK_CONTROL, b'D' as u16],
            Touch => vec![VK_LWIN, VK_CONTROL, b'O' as u16],
            _ => vec![
                VK_LWIN,
                match self {
                    Tasks => VK_TAB,
                    Language => VK_SPACE,
                    Emoji => VK_OEM_PERIOD,
                    Advanced => VK_X,
                    Search => VK_S,
                    Widgets => VK_W,
                    Desktop => VK_D,
                    Notifications => VK_N,
                    Quick => VK_A,
                    Tray => VK_B,
                    Cast => VK_K,
                    Project => VK_P,
                    Accessibility => VK_U,
                    TaskButtons => VK_T,
                    _ => unreachable!(),
                },
            ],
        }
    }
    pub fn invoke(self) -> bool {
        let keys = self.keys();
        let mut events = vec![];
        // No liberar teclas que el usuario estaba manteniendo pulsadas.
        unsafe {
            if [VK_LWIN, VK_RWIN, VK_CONTROL, VK_MENU, VK_SHIFT]
                .iter()
                .any(|key| GetAsyncKeyState(*key as i32) < 0)
            {
                return false;
            }
            for (key, up) in keys
                .iter()
                .map(|v| (v, false))
                .chain(keys.iter().rev().map(|v| (v, true)))
            {
                let ext = if matches!(*key, VK_LWIN | VK_LEFT | VK_RIGHT) {
                    KEYEVENTF_EXTENDEDKEY
                } else {
                    0
                };
                events.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: *key,
                            dwFlags: ext | if up { KEYEVENTF_KEYUP } else { 0 },
                            ..Default::default()
                        },
                    },
                });
            }
            SendInput(
                events.len() as u32,
                events.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            ) == events.len() as u32
        }
    }
}
pub const LINKS: [(&str, Command); 20] = [
    ("Inicio", Command::Start),
    ("Buscar en Windows", Command::Search),
    ("Vista de tareas", Command::Tasks),
    ("Escritorio anterior", Command::Previous),
    ("Nuevo escritorio", Command::NewDesktop),
    ("Escritorio siguiente", Command::Next),
    ("Mostrar escritorio", Command::Desktop),
    ("Widgets", Command::Widgets),
    ("Menú avanzado", Command::Advanced),
    ("Ajustes rápidos", Command::Quick),
    ("Notificaciones", Command::Notifications),
    ("Mezclador y salida", Command::Sound),
    ("Cambiar idioma", Command::Language),
    ("Teclado en pantalla", Command::Touch),
    ("Emojis", Command::Emoji),
    ("Proyectar", Command::Project),
    ("Transmitir", Command::Cast),
    ("Accesibilidad", Command::Accessibility),
    ("Administrador de tareas", Command::TaskManager),
    ("Botones de Windows", Command::TaskButtons),
];
fn endpoint() -> Result<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
        enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)
    }
}
pub fn volume() -> Result<(u8, bool)> {
    unsafe {
        let d = endpoint()?;
        Ok((
            (d.GetMasterVolumeLevelScalar()? * 100.).round() as u8,
            d.GetMute()?.as_bool(),
        ))
    }
}
pub fn adjust(delta: i32) -> Result<()> {
    unsafe {
        let d = endpoint()?;
        if delta == 0 {
            return d.SetMute(!d.GetMute()?.as_bool(), null());
        }
        let n = d.GetMasterVolumeLevelScalar()? + delta as f32 / 100.;
        d.SetMasterVolumeLevelScalar(n.clamp(0., 1.), null())
    }
}
fn network() -> &'static str {
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return "Sin red";
    };
    match profile.GetNetworkConnectivityLevel() {
        Ok(Level::InternetAccess) if profile.IsWlanConnectionProfile().unwrap_or(false) => "Wi-Fi",
        Ok(Level::InternetAccess) => "Internet",
        Ok(Level::LocalAccess) => "Red local",
        Ok(Level::ConstrainedInternetAccess) => "Limitada",
        Ok(_) => "Sin red",
        Err(_) => "Red",
    }
}
fn language(hwnd: isize) -> String {
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd as HWND, std::ptr::null_mut());
        let locale = GetKeyboardLayout(thread) as usize as u32 & 0xffff;
        let mut buf = [0; 85];
        if LCIDToLocaleName(locale, buf.as_mut_ptr(), 85, 0) == 0 {
            return "ABC".into();
        }
        shell::string(&buf)
            .split('-')
            .next()
            .unwrap_or("ABC")
            .to_uppercase()
    }
}
#[derive(Default, Clone, PartialEq)]
pub struct Status {
    pub sound: String,
    pub net: &'static str,
    pub power: String,
    pub language: String,
}
impl Status {
    pub fn read(hwnd: isize) -> Self {
        let mut p = SYSTEM_POWER_STATUS::default();
        let power = if unsafe { GetSystemPowerStatus(&mut p) } == 0 {
            "Energía".into()
        } else if p.BatteryLifePercent > 100 || p.BatteryFlag & 128 != 0 {
            "CA".into()
        } else {
            format!(
                "{}{}%",
                if p.ACLineStatus == 1 { "⚡ " } else { "" },
                p.BatteryLifePercent
            )
        };
        let sound = volume().map_or_else(
            |_| "Audio".into(),
            |(v, m)| {
                if m {
                    "Silencio".into()
                } else {
                    format!("Vol {v}%")
                }
            },
        );
        Self {
            power,
            sound,
            net: network(),
            language: language(hwnd),
        }
    }
}
pub fn now() -> SYSTEMTIME {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) }
    t
}
pub const MONTHS: [&str; 12] = [
    "Enero",
    "Febrero",
    "Marzo",
    "Abril",
    "Mayo",
    "Junio",
    "Julio",
    "Agosto",
    "Septiembre",
    "Octubre",
    "Noviembre",
    "Diciembre",
];
pub fn month(y: i32, m: i32, delta: i32) -> (i32, usize, i32, i32) {
    let n = y * 12 + m - 1 + delta;
    let y = n.div_euclid(12);
    let m = n.rem_euclid(12) as usize;
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ][m];
    let a = y - i32::from(m < 2);
    let monday =
        (a + a / 4 - a / 100 + a / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m]).rem_euclid(7);
    (y, m, days, monday)
}
#[test]
fn calendar_boundaries() {
    assert_eq!(month(2025, 1, -1), (2024, 11, 31, 6));
    assert_eq!(month(2023, 12, 2), (2024, 1, 29, 3));
    assert_eq!(month(2100, 2, 0).2, 28);
    assert_eq!(month(2026, 12, 1), (2027, 0, 31, 4));
}
#[test]
fn system_shortcuts() {
    assert_eq!(Command::Tasks.keys(), [VK_LWIN, VK_TAB]);
    for (_, command) in LINKS {
        assert!(command.keys().len() >= 2)
    }
}
