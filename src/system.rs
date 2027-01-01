use crate::{paths, shell};
use windows::{
    core::Result,
    Networking::Connectivity::{
        NetworkConnectivityLevel as Level, NetworkCostType as Cost, NetworkInformation,
    },
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::*,
    },
};
use windows_sys::Win32::{
    Foundation::{HWND, SYSTEMTIME},
    Globalization::LCIDToLocaleName,
    System::{Power::*, SystemInformation::*, Threading::GetSystemTimes, Time::*},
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
    /// El historial del portapapeles de Windows.
    Clipboard,
}
/// Espera a que se suelte la tecla que impide mandar un atajo.
pub const HELD: usize = 28;
/// Una tecla que cambiaría el atajo que se va a mandar, con su nombre.
pub fn held() -> Option<&'static str> {
    #[cfg(debug_assertions)]
    if let Some(key) = crate::check::held() {
        return key;
    }
    [
        (VK_LWIN, "Windows"),
        (VK_RWIN, "Windows"),
        (VK_CONTROL, "Ctrl"),
        (VK_MENU, "Alt"),
        (VK_SHIFT, tr!("Mayús")),
    ]
    .into_iter()
    .find(|(key, _)| unsafe { GetAsyncKeyState(*key as i32) } < 0)
    .map(|v| v.1)
}
impl Command {
    fn keys(self) -> Vec<u16> {
        use Command::*;
        match self {
            Start => vec![VK_CONTROL, VK_ESCAPE],
            TaskManager => vec![VK_CONTROL, VK_SHIFT, VK_ESCAPE],
            Sound => vec![VK_LWIN, VK_CONTROL, b'V' as u16],
            Clipboard => vec![VK_LWIN, b'V' as u16],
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
        if held().is_some() || paths::tame() {
            return false;
        }
        unsafe {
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
/// Estado y nombre de la red en uso.
fn network() -> (&'static str, String) {
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return ("Sin red", String::new());
    };
    let name = profile.ProfileName().map(|n| n.to_string());
    let state = match profile.GetNetworkConnectivityLevel() {
        Ok(Level::InternetAccess) if profile.IsWlanConnectionProfile().unwrap_or(false) => "Wi-Fi",
        Ok(Level::InternetAccess) => "Internet",
        Ok(Level::LocalAccess) => "Red local",
        Ok(Level::ConstrainedInternetAccess) => "Limitada",
        Ok(_) => "Sin red",
        Err(_) => tr!("Red"),
    };
    (state, name.unwrap_or_default())
}
/// La conexión se cobra por lo que se baja, o la persona le pidió a Windows que la cuide.
pub fn metered() -> bool {
    let cost = NetworkInformation::GetInternetConnectionProfile()
        .and_then(|p| p.GetConnectionCost())
        .and_then(|c| c.NetworkCostType());
    matches!(cost, Ok(Cost::Fixed | Cost::Variable))
}
/// Carga y si está enchufado. Nada en un equipo sin batería.
pub fn battery() -> Option<(u8, bool)> {
    let mut p = SYSTEM_POWER_STATUS::default();
    let read = unsafe { GetSystemPowerStatus(&mut p) } != 0;
    let real = p.BatteryLifePercent <= 100 && p.BatteryFlag & 128 == 0;
    (read && real).then_some((p.BatteryLifePercent, p.ACLineStatus != 0))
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
pub fn level(value: u8, muted: bool) -> String {
    if muted {
        "Silencio".into()
    } else {
        format!("Vol {value}%")
    }
}
#[derive(Default, Clone, PartialEq)]
pub struct Status {
    pub sound: String,
    pub net: &'static str,
    /// Nombre de la red en uso.
    pub network: String,
    pub power: String,
    pub language: String,
    pub layouts: i32,
    /// Porcentajes. Se miden solo si la barra los muestra.
    pub cpu: u8,
    pub memory: u8,
}
impl Status {
    pub fn read(hwnd: isize) -> Self {
        let (net, network) = network();
        let mut p = SYSTEM_POWER_STATUS::default();
        let power = if unsafe { GetSystemPowerStatus(&mut p) } == 0 {
            tr!("Energía").into()
        } else if p.BatteryLifePercent > 100 || p.BatteryFlag & 128 != 0 {
            "CA".into()
        } else {
            format!(
                "{}{}%",
                if p.ACLineStatus == 1 { "⚡ " } else { "" },
                p.BatteryLifePercent
            )
        };
        let sound = volume().map_or_else(|_| "Audio".into(), |(v, m)| level(v, m));
        Self {
            power,
            sound,
            net,
            network,
            language: language(hwnd),
            layouts: unsafe { GetKeyboardLayoutList(0, std::ptr::null_mut()) },
            cpu: 0,
            memory: 0,
        }
    }
}
/// Uso del procesador entre dos lecturas y memoria ocupada.
#[derive(Default)]
pub struct Meter {
    last: Option<(std::time::Instant, u64, u64)>,
    cpu: u8,
}
impl Meter {
    pub fn read(&mut self) -> (u8, u8) {
        // Un intervalo muy corto da valores sin sentido.
        if self.last.is_none_or(|l| l.0.elapsed().as_millis() > 900) {
            let zero = windows_sys::Win32::Foundation::FILETIME::default;
            let (mut idle, mut kernel, mut user) = (zero(), zero(), zero());
            if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
                let join = |t: windows_sys::Win32::Foundation::FILETIME| {
                    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
                };
                // El tiempo del núcleo ya incluye el inactivo.
                let (idle, total) = (join(idle), join(kernel) + join(user));
                if let Some((_, i, t)) = self.last {
                    self.cpu = usage(idle.saturating_sub(i), total.saturating_sub(t))
                }
                self.last = Some((std::time::Instant::now(), idle, total));
            }
        }
        let mut m = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let memory = if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 {
            m.dwMemoryLoad.min(100) as u8
        } else {
            0
        };
        (self.cpu, memory)
    }
}
fn usage(idle: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    (100 * total.saturating_sub(idle) / total).min(100) as u8
}
#[test]
fn processor_usage() {
    assert_eq!((usage(0, 0), usage(50, 200), usage(0, 10)), (0, 75, 100));
    assert_eq!(usage(30, 10), 0);
    let mut m = Meter::default();
    let (cpu, memory) = m.read();
    assert!(cpu == 0 && (1..=100).contains(&memory));
}
struct Zone {
    key: String,
    name: String,
    data: DYNAMIC_TIME_ZONE_INFORMATION,
}
/// Zonas horarias que trae Windows, de oeste a este. Se leen una sola vez.
fn all_zones() -> &'static [Zone] {
    static LIST: std::sync::OnceLock<Vec<Zone>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        let mut list = vec![];
        for i in 0..400 {
            let mut data = DYNAMIC_TIME_ZONE_INFORMATION::default();
            if unsafe { EnumDynamicTimeZoneInformation(i, &mut data) } != 0 {
                break;
            }
            let mut name = shell::string(&data.StandardName);
            for (start, end) in [
                ("Hora estándar de ", ""),
                ("Hora est. ", ""),
                ("", " Standard Time"),
            ] {
                if let Some(short) = name.strip_prefix(start).and_then(|n| n.strip_suffix(end)) {
                    name = short.into();
                    break;
                }
            }
            let shift = -data.Bias;
            let sign = if shift < 0 { '−' } else { '+' };
            let mut offset = format!("UTC{sign}{}", shift.abs() / 60);
            if shift % 60 != 0 {
                offset += &format!(":{:02}", shift.abs() % 60)
            }
            list.push(Zone {
                key: shell::string(&data.TimeZoneKeyName),
                name: format!("{name} · {offset}"),
                data,
            })
        }
        list.sort_by(|a, b| (b.data.Bias, &a.name).cmp(&(a.data.Bias, &b.name)));
        list
    })
}
/// Clave para config.toml y nombre visible.
pub fn zones() -> Vec<(String, String)> {
    all_zones()
        .iter()
        .map(|z| (z.key.clone(), z.name.clone()))
        .collect()
}
/// Minutos que una zona le lleva a la hora universal: los de siempre y los de verano.
pub fn zone_shifts(key: &str) -> [i32; 2] {
    all_zones()
        .iter()
        .find(|z| z.key == key)
        .map_or([i32::MAX; 2], |z| {
            let summer = match z.data.DaylightDate.wMonth {
                0 => z.data.StandardBias,
                _ => z.data.DaylightBias,
            };
            [z.data.StandardBias, summer].map(|own| -(z.data.Bias + own))
        })
}
/// Hora y minuto en otra zona. Nada si la clave está vacía o Windows no la conoce.
pub fn zone_time(key: &str) -> Option<(u16, u16)> {
    let key = crate::zones::base(key);
    if key.is_empty() {
        return None;
    }
    let zone = all_zones().iter().find(|z| z.key == key)?;
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        GetSystemTime(&mut utc);
        (SystemTimeToTzSpecificLocalTimeEx(&zone.data, &utc, &mut local) != 0)
            .then_some((local.wHour, local.wMinute))
    }
}
#[test]
fn other_zones() {
    let list = zones();
    assert!(list.len() > 50);
    let (h, m) = zone_time("UTC").unwrap();
    assert!(h < 24 && m < 60);
    // Tokio no cambia de hora en verano.
    let (tokyo, _) = zone_time("Tokyo Standard Time").unwrap();
    assert!([(h + 9) % 24, (h + 10) % 24].contains(&tokyo));
    assert!(zone_time("").is_none() && zone_time("Inventada").is_none());
}
pub fn now() -> SYSTEMTIME {
    let mut t = SYSTEMTIME::default();
    #[cfg(debug_assertions)]
    if let Some(at) = crate::ambient::held() {
        use windows_sys::Win32::System::Time::{
            FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime,
        };
        let ticks = (at + 11_644_473_600) as u64 * 10_000_000;
        let file = windows_sys::Win32::Foundation::FILETIME {
            dwLowDateTime: ticks as u32,
            dwHighDateTime: (ticks >> 32) as u32,
        };
        unsafe {
            FileTimeToSystemTime(&file, &mut t);
            let utc = t;
            SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut t);
        }
        return t;
    }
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
    for (_, command) in crate::catalog::LINKS {
        assert!(command.keys().len() >= 2)
    }
}

pub fn power(n: usize) {
    if paths::tame() {
        return;
    }
    use windows_sys::Win32::System::Shutdown::LockWorkStation;
    match n {
        0 => unsafe {
            LockWorkStation();
        },
        1 => unsafe {
            SetSuspendState(false, false, false);
        },
        2 | 3 => {
            let _ = std::process::Command::new("shutdown.exe")
                .args([if n == 2 { "/r" } else { "/s" }, "/t", "0"])
                .spawn();
        }
        _ => {}
    }
}
