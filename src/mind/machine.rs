//! Cómo está este equipo, para contestar sobre él: Windows, procesador, memoria, discos, pantallas,
//! batería, red y programas abiertos. Solo se mira: acá no hay nada que cierre, cambie ni borre. No
//! se leen el nombre del equipo ni el de la cuenta, direcciones, el nombre de la red, rutas ni
//! archivos. Tampoco cómo se llama cada disco: Google Drive le pone el correo de la persona.
use crate::{
    net::Halt,
    shell::{string, wide},
    system,
};
use std::{collections::HashMap, ptr::null_mut, time::Duration};
use windows::Networking::Connectivity::{
    NetworkConnectivityLevel as Level, NetworkCostType as Cost, NetworkInformation,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE},
    Graphics::Gdi::{
        EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW,
        DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_PRIMARY_DEVICE, ENUM_CURRENT_SETTINGS,
    },
    Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
    System::{
        Diagnostics::{Debug::*, ToolHelp::*},
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
        },
        Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
        SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{
            GetActiveProcessorCount, GetProcessTimes, GetSystemTimes, OpenProcess,
            ALL_PROCESSOR_GROUPS, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
};

/// Cuánto se mira el procesador: menos que esto da cualquier número.
const LOOK: Duration = Duration::from_millis(1200);
/// Programas que se cuentan de cada lista.
const MOST: usize = 12;
const GIB: f64 = (1u64 << 30) as f64;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    pub letter: char,
    /// Se puede sacar: un pendrive o una tarjeta.
    pub loose: bool,
    pub free: u64,
    pub size: u64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub wide: u32,
    pub tall: u32,
    pub rate: u32,
    pub main: bool,
}
/// Todo lo que está abierto con un mismo nombre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    pub name: String,
    pub count: u32,
    pub memory: u64,
    /// Parte del procesador entero, de cero a cien.
    pub busy: f32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    pub windows: String,
    /// Segundos desde que arrancó.
    pub up: u64,
    pub chip: String,
    pub threads: u32,
    pub busy: Option<f32>,
    /// En uso y en total.
    pub memory: (u64, u64),
    /// Lo prometido a los programas y lo que hay contando el archivo de paginación.
    pub promised: (u64, u64),
    pub cards: Vec<String>,
    pub screens: Vec<Screen>,
    pub drives: Vec<Drive>,
    /// Carga, enchufado y segundos que quedan.
    pub battery: Option<(u8, bool, Option<u32>)>,
    pub network: String,
    pub programs: Vec<Program>,
}

fn registry(path: &str, name: &str) -> Option<String> {
    let mut buf = [0u16; 256];
    let mut size = size_of_val(&buf) as u32;
    let done = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let text = string(&buf).trim().to_owned();
    (done == 0 && !text.is_empty()).then_some(text)
}
fn version() -> String {
    const AT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = crate::compat::build();
    let number = build.split('.').next().and_then(|n| n.parse().ok());
    let mut name = registry(AT, "ProductName").unwrap_or("Windows".into());
    // Windows 11 se sigue anotando ahí como 10.
    if number.unwrap_or(0) >= 22_000 {
        name = name.replace("Windows 10", "Windows 11")
    }
    if let Some(v) = registry(AT, "DisplayVersion") {
        name += &format!(" {v}")
    }
    format!("{name}, build {build}")
}
fn ticks(t: FILETIME) -> u64 {
    u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)
}
/// Lo que trabajó y lo que descansó el procesador desde que arrancó, sumando todos sus núcleos.
fn worked() -> Option<(u64, u64)> {
    let mut t = [FILETIME::default(); 3];
    let [idle, kernel, user] = &mut t;
    let ok = unsafe { GetSystemTimes(idle, kernel, user) } != 0;
    // El tiempo del núcleo incluye el que estuvo sin hacer nada.
    let [idle, kernel, user] = t.map(ticks);
    ok.then(|| ((kernel + user).saturating_sub(idle), kernel + user))
}
fn memory() -> ((u64, u64), (u64, u64)) {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut m) };
    let used = |all: u64, free: u64| (all.saturating_sub(free), all);
    (
        used(m.ullTotalPhys, m.ullAvailPhys),
        used(m.ullTotalPageFile, m.ullAvailPageFile),
    )
}
fn drives() -> Vec<Drive> {
    const LOOSE: u32 = 2;
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let one = |i: u32| {
        let letter = char::from(b'A' + i as u8);
        let root = wide(&format!("{letter}:\\"));
        // Uno de red puede tardar mucho en contestar, y un lector vacío no tiene nada que contar.
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        if mask & 1 << i == 0 || !matches!(kind, LOOSE | FIXED) {
            return None;
        }
        let (mut free, mut size) = (0, 0);
        unsafe {
            if GetDiskFreeSpaceExW(root.as_ptr(), null_mut(), &mut size, &mut free) == 0 {
                return None;
            }
        }
        Some(Drive {
            letter,
            loose: kind == LOOSE,
            free,
            size,
        })
    };
    (0..26).filter_map(one).collect()
}
fn screens() -> (Vec<String>, Vec<Screen>) {
    let (mut cards, mut screens) = (vec![], vec![]);
    for i in 0..32 {
        let mut d = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        if unsafe { EnumDisplayDevicesW(null_mut(), i, &mut d, 0) } == 0 {
            break;
        }
        if d.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue;
        }
        let card = string(&d.DeviceString);
        if !card.is_empty() && !cards.contains(&card) {
            cards.push(card)
        }
        let mut m = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let name = d.DeviceName.as_ptr();
        if unsafe { EnumDisplaySettingsW(name, ENUM_CURRENT_SETTINGS, &mut m) } != 0 {
            screens.push(Screen {
                wide: m.dmPelsWidth,
                tall: m.dmPelsHeight,
                rate: m.dmDisplayFrequency,
                main: d.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0,
            })
        }
    }
    (cards, screens)
}
fn battery() -> Option<(u8, bool, Option<u32>)> {
    let (level, plugged) = system::battery()?;
    let mut p = SYSTEM_POWER_STATUS::default();
    let read = unsafe { GetSystemPowerStatus(&mut p) } != 0;
    let left = (read && !plugged && p.BatteryLifeTime != u32::MAX).then_some(p.BatteryLifeTime);
    Some((level, plugged, left))
}
fn network() -> String {
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else {
        return "not connected".into();
    };
    let mut out = if p.IsWlanConnectionProfile().unwrap_or(false) {
        "Wi-Fi"
    } else if p.IsWwanConnectionProfile().unwrap_or(false) {
        "mobile data"
    } else {
        "wired or virtual"
    }
    .to_owned();
    out += match p.GetNetworkConnectivityLevel() {
        Ok(Level::InternetAccess) => ", with internet",
        Ok(Level::LocalAccess) => ", local network only, no internet",
        Ok(Level::ConstrainedInternetAccess) => ", limited: it may need a sign-in page",
        _ => ", no internet",
    };
    if let Some(n) = p.GetSignalBars().ok().and_then(|b| b.Value().ok()) {
        out += &format!(", signal {n} of 5")
    }
    let cost = p.GetConnectionCost().and_then(|c| c.NetworkCostType());
    if matches!(cost, Ok(Cost::Fixed | Cost::Variable)) {
        out += ", metered"
    }
    out
}
struct Process {
    name: String,
    /// Cuándo empezó: Windows vuelve a usar los números de los que terminaron.
    born: u64,
    spent: Option<u64>,
    memory: u64,
}
fn processes() -> HashMap<u32, Process> {
    let mut out = HashMap::new();
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = Process32FirstW(all, &mut entry);
        while found != 0 {
            let pid = entry.th32ProcessID;
            // El cero es el tiempo libre del procesador, no un programa.
            if pid != 0 {
                let mut one = Process {
                    name: string(&entry.szExeFile),
                    born: 0,
                    spent: None,
                    memory: 0,
                };
                measure(pid, &mut one);
                out.insert(pid, one);
            }
            found = Process32NextW(all, &mut entry)
        }
        CloseHandle(all);
    }
    out
}
/// Lo que es solo suyo, como en el Administrador de tareas. Un Windows sin las actualizaciones de
/// 2023 no lo sabe: contesta que sí y lo deja en cero. Ahí va todo lo que ocupa, con lo compartido.
fn held(m: &PROCESS_MEMORY_COUNTERS_EX2) -> u64 {
    match m.PrivateWorkingSetSize {
        0 => m.WorkingSetSize as u64,
        own => own as u64,
    }
}
/// Lo que Windows deja saber de un programa sin entrar en él. Los protegidos quedan en cero.
fn measure(pid: u32, out: &mut Process) {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return;
        }
        let mut t = [FILETIME::default(); 4];
        let [born, end, kernel, user] = &mut t;
        if GetProcessTimes(process, born, end, kernel, user) != 0 {
            let [born, _, kernel, user] = t.map(ticks);
            (out.born, out.spent) = (born, Some(kernel + user))
        }
        let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
        let whole = size_of_val(&m) as u32;
        let old = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(process, (&raw mut m).cast(), whole) != 0
            || K32GetProcessMemoryInfo(process, (&raw mut m).cast(), old) != 0
        {
            out.memory = held(&m)
        }
        CloseHandle(process);
    }
}
/// Junta los que se llaman igual: un navegador son decenas de procesos.
fn grouped(before: &HashMap<u32, Process>, now: &HashMap<u32, Process>, all: u64) -> Vec<Program> {
    let mut out: HashMap<String, Program> = HashMap::new();
    for (pid, p) in now {
        let name = p.name.trim_end_matches(".exe").to_owned();
        let own = out.entry(name.to_lowercase()).or_insert_with(|| Program {
            name,
            ..Default::default()
        });
        own.count += 1;
        own.memory += p.memory;
        let old = before.get(pid).filter(|b| b.born == p.born);
        // El que recién arrancó gastó todo lo suyo en este rato.
        let since = old.and_then(|b| b.spent).unwrap_or(0);
        if let Some(spent) = p.spent.filter(|_| all > 0) {
            own.busy += spent.saturating_sub(since) as f32 * 100. / all as f32
        }
    }
    let mut out: Vec<_> = out.into_values().collect();
    out.sort_by(|a, b| b.memory.cmp(&a.memory).then(a.name.cmp(&b.name)));
    out
}
/// Tarda lo que se mira el procesador. Nada si hay que parar.
pub fn read(halt: &Halt) -> Option<Machine> {
    unsafe {
        // Un lector de tarjetas vacío no tiene que abrir un cartel de Windows.
        SetThreadErrorMode(SEM_FAILCRITICALERRORS, null_mut());
    }
    let (before, first) = (processes(), worked());
    if halt.rest(LOOK) {
        return None;
    }
    let (now, then) = (processes(), worked());
    let past = first.zip(then).map(|(a, b)| (b.0 - a.0, b.1 - a.1));
    let past = past.filter(|p| p.1 > 0);
    let (memory, promised) = memory();
    let (cards, screens) = screens();
    Some(Machine {
        windows: version(),
        up: unsafe { GetTickCount64() } / 1000,
        chip: registry(
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        )
        .unwrap_or("unknown".into()),
        threads: unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) },
        busy: past.map(|(busy, all)| (busy as f32 * 100. / all as f32).min(100.)),
        memory,
        promised,
        cards,
        screens,
        drives: drives(),
        battery: battery(),
        network: network(),
        programs: grouped(&before, &now, past.map_or(0, |p| p.1)),
    })
}
fn size(bytes: u64) -> String {
    let n = bytes as f64;
    if n >= GIB {
        format!("{:.1} GB", n / GIB)
    } else {
        format!("{:.0} MB", n / (1 << 20) as f64)
    }
}
fn span(seconds: u64) -> String {
    let (d, h, m) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m} min"),
        (0, _) => format!("{h} h {m} min"),
        _ => format!("{d} days {h} h"),
    }
}
impl Machine {
    /// Como se le cuenta al modelo. Con el nombre de un programa, también lo que haya de él.
    pub fn tell(&self, program: Option<&str>) -> String {
        let share = |(used, all): (u64, u64)| {
            let part = used as f64 * 100. / all.max(1) as f64;
            format!("{} of {} ({part:.0}%)", size(used), size(all))
        };
        let mut out = vec![
            format!("Windows: {}", self.windows),
            format!("Running since the last restart: {}", span(self.up)),
            format!(
                "Processor: {}, {} threads{}",
                self.chip,
                self.threads,
                self.busy
                    .map_or(String::new(), |b| format!(", {b:.0}% busy now"))
            ),
            format!("Memory in use: {}", share(self.memory)),
            format!(
                "Memory committed, counting the page file: {}",
                share(self.promised)
            ),
        ];
        if !self.cards.is_empty() {
            out.push(format!("Graphics: {}", self.cards.join(", ")))
        }
        for s in &self.screens {
            let main = if s.main { ", main" } else { "" };
            // Cero y uno son «la que tenga la pantalla».
            let rate = if s.rate > 1 {
                format!(" at {} Hz", s.rate)
            } else {
                String::new()
            };
            out.push(format!("Screen: {}x{}{rate}{main}", s.wide, s.tall))
        }
        for d in &self.drives {
            let kind = if d.loose { " (removable)" } else { "" };
            let part = d.free as f64 * 100. / d.size.max(1) as f64;
            out.push(format!(
                "Drive {}:{kind} {} free of {} ({part:.0}% free)",
                d.letter,
                size(d.free),
                size(d.size)
            ))
        }
        out.push(match self.battery {
            None => "Battery: none".into(),
            Some((n, true, _)) => format!("Battery: {n}%, plugged in"),
            Some((n, _, Some(left))) => {
                format!(
                    "Battery: {n}%, on battery, about {} left",
                    span(left.into())
                )
            }
            Some((n, ..)) => format!("Battery: {n}%, on battery"),
        });
        out.push(format!("Network: {}", self.network));
        let row = |p: &Program| {
            format!(
                "{} | {} | {} | {:.1}%",
                p.name,
                p.count,
                size(p.memory),
                p.busy
            )
        };
        let count: u32 = self.programs.iter().map(|p| p.count).sum();
        out.push(format!(
            "{} programs open in {count} processes, counting the ones of Windows.",
            self.programs.len()
        ));
        if let Some(name) = program {
            let name = name.trim().trim_end_matches(".exe").to_lowercase();
            let own = |p: &&Program| p.name.to_lowercase().contains(&name);
            let found: Vec<_> = self.programs.iter().filter(own).take(MOST).collect();
            if found.is_empty() {
                out.push(format!("No open program has “{name}” in its name."))
            } else {
                out.push(format!(
                    "Open with “{name}” in the name (name | processes | memory | processor):"
                ));
                out.extend(found.into_iter().map(row))
            }
        }
        out.push("Using the most memory (name | processes | memory | processor):".into());
        out.extend(self.programs.iter().take(MOST).map(row));
        let mut busy: Vec<_> = self.programs.iter().filter(|p| p.busy >= 0.5).collect();
        busy.sort_by(|a, b| b.busy.total_cmp(&a.busy));
        if !busy.is_empty() {
            out.push("Using the processor the most:".into());
            out.extend(busy.into_iter().take(MOST / 2).map(row))
        }
        out.join("\n")
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn reads_this_computer() {
        let m = read(&Halt::default()).unwrap();
        assert!(m.windows.starts_with("Windows"), "{}", m.windows);
        assert!(m.up > 0 && m.threads > 0 && !m.chip.is_empty());
        assert!(m.memory.0 > 0 && m.memory.0 < m.memory.1);
        assert!(m.promised.1 >= m.memory.1 / 2);
        assert!(m.busy.is_some_and(|b| (0. ..=100.).contains(&b)));
        assert!(m.drives.iter().any(|d| d.size > d.free && d.free > 0));
        // Este mismo programa está entre los abiertos y algo ocupa.
        let own = std::env::current_exe().unwrap();
        let own = own.file_stem().unwrap().to_string_lossy().to_lowercase();
        let found = m.programs.iter().find(|p| p.name.to_lowercase() == own);
        assert!(
            found.is_some_and(|p| p.memory > 1 << 20),
            "{own}: {found:?}"
        );
        assert!(m.programs.iter().map(|p| p.busy).sum::<f32>() <= 110.);
        // Nada que diga de quién es el equipo.
        let text = m.tell(Some(&own)).to_lowercase();
        for name in ["USERNAME", "COMPUTERNAME"] {
            let name = std::env::var(name).unwrap_or_default().to_lowercase();
            assert!(name.len() < 4 || !text.contains(&name))
        }
        assert!(text.contains("in the name (name"), "{text}")
    }
    #[test]
    fn an_older_windows_leaves_a_zero() {
        let mut m = PROCESS_MEMORY_COUNTERS_EX2 {
            WorkingSetSize: 50,
            ..Default::default()
        };
        assert_eq!(held(&m), 50);
        m.PrivateWorkingSetSize = 20;
        assert_eq!(held(&m), 20)
    }
    #[test]
    fn stops_at_once() {
        let halt = Halt::default();
        halt.raise();
        assert_eq!(read(&halt), None)
    }
    #[test]
    fn same_name_is_one_program() {
        let one = |name: &str, born, spent, memory| Process {
            name: name.into(),
            born,
            spent,
            memory,
        };
        let before = HashMap::from([
            (1, one("chrome.exe", 5, Some(100), 10)),
            (2, one("viejo.exe", 5, Some(900), 10)),
        ]);
        let now = HashMap::from([
            (1, one("chrome.exe", 5, Some(150), 20)),
            // El número es de otro que terminó: lo que gastó aquel no cuenta.
            (2, one("Chrome.exe", 9, Some(30), 30)),
            (3, one("System", 0, None, 0)),
        ]);
        let all = grouped(&before, &now, 1000);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].count, all[0].memory), (2, 50));
        assert!((all[0].busy - 8.).abs() < 0.01, "{}", all[0].busy);
        assert_eq!((all[1].name.as_str(), all[1].busy), ("System", 0.));
    }
    #[test]
    fn what_is_told() {
        let g = 1 << 30;
        let m = Machine {
            windows: "Windows 11 Pro 25H2, build 26300.1".into(),
            up: 2 * 86400 + 3 * 3600,
            threads: 16,
            busy: Some(23.4),
            memory: (24 * g, 32 * g),
            promised: (38 * g, 40 * g),
            screens: vec![Screen {
                wide: 2560,
                tall: 1440,
                rate: 144,
                main: true,
            }],
            drives: vec![Drive {
                letter: 'C',
                free: 119 * g,
                size: 476 * g,
                ..Default::default()
            }],
            battery: Some((80, false, Some(5400))),
            network: "Wi-Fi, with internet".into(),
            programs: (0..30)
                .map(|i| Program {
                    name: format!("programa{i}"),
                    count: 1,
                    memory: (40 - i) << 20,
                    busy: i as f32 / 10.,
                })
                .collect(),
            ..Default::default()
        };
        let text = m.tell(None);
        for line in [
            "Running since the last restart: 2 days 3 h",
            "Memory in use: 24.0 GB of 32.0 GB (75%)",
            "Screen: 2560x1440 at 144 Hz, main",
            "Drive C: 119.0 GB free of 476.0 GB (25% free)",
            "Battery: 80%, on battery, about 1 h 30 min left",
            "programa0 | 1 | 40 MB | 0.0%",
            "programa29 | 1 | 11 MB | 2.9%",
        ] {
            assert!(text.contains(line), "{line}\n{text}")
        }
        // Las listas tienen tope, y uno que se nombra se busca entre todos.
        assert!(!text.contains("programa15 "));
        assert!(m.tell(Some("PROGRAMA15.exe")).contains("programa15 | 1"));
        assert!(m
            .tell(Some("docker"))
            .contains("No open program has “docker”"));
    }
}
