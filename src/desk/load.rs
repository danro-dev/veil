//! Lo que mide el widget de Sistema y la carga de la batería. Solo se mide si alguien lo muestra.
use super::Charge;
use crate::{events, system::Meter, wide};
use std::{
    collections::VecDeque,
    sync::mpsc::{channel, Receiver},
    time::Instant,
};
use windows_sys::Win32::{
    NetworkManagement::IpHelper::*,
    Storage::FileSystem::GetDiskFreeSpaceExW,
    System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
};

/// Un minuto, de a dos segundos.
const KEPT: usize = 31;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// En porcentaje.
    pub cpu: u8,
    pub memory: u8,
    /// Disco de Windows: ocupado en porcentaje y libre en bytes.
    pub disk: u8,
    pub free: u64,
    /// Bytes por segundo.
    pub down: u64,
    pub up: u64,
}
#[derive(Default)]
pub struct Loads {
    meter: Meter,
    last: Option<(Instant, u64, u64)>,
    wait: Option<Receiver<Slow>>,
    pub list: VecDeque<Sample>,
}
/// Disco y red. Windows puede tardar en contestar: se piden desde un hilo.
type Slow = (Option<(u8, u64)>, Option<(u64, u64)>);
impl Loads {
    /// Pide una medida. Cuando está, avisa a la ventana del dock.
    pub fn ask(&mut self, dock: isize) {
        if self.wait.is_some() {
            return;
        }
        let (send, wait) = channel();
        std::thread::spawn(move || {
            let _ = send.send((disk(), traffic()));
            events::ready(dock)
        });
        self.wait = Some(wait)
    }
    /// Una curva inventada, para las vistas previas.
    pub fn pretend(&mut self) {
        self.list = (0..KEPT as u32)
            .map(|i| Sample {
                cpu: 22 + (i * 37 % 41) as u8,
                memory: 58,
                disk: 71,
                free: 128 << 30,
                down: 2_400_000,
                up: 180_000,
            })
            .collect()
    }
    /// Suma la medida que se pidió. Devuelve si había llegado.
    pub fn settle(&mut self) -> bool {
        let Some(slow) = self.wait.as_ref().and_then(|w| w.try_recv().ok()) else {
            return false;
        };
        self.wait = None;
        self.add(slow);
        true
    }
    fn add(&mut self, (disk, traffic): Slow) {
        let (cpu, memory) = self.meter.read();
        let (disk, free) = disk.unwrap_or_default();
        let (mut down, mut up) = (0, 0);
        if let Some((received, sent)) = traffic {
            let now = Instant::now();
            if let Some((at, r, s)) = self.last.replace((now, received, sent)) {
                let secs = now.duration_since(at).as_secs_f64().max(0.2);
                let rate = |new: u64, old: u64| (new.saturating_sub(old) as f64 / secs) as u64;
                (down, up) = (rate(received, r), rate(sent, s))
            }
        }
        // La primera lectura del procesador siempre da cero.
        if self.list.is_empty() && cpu == 0 && self.last.is_none() {
            return;
        }
        self.list.push_back(Sample {
            cpu,
            memory,
            disk,
            free,
            down,
            up,
        });
        while self.list.len() > KEPT {
            self.list.pop_front();
        }
    }
    /// Después de una pausa la curva empieza de nuevo: juntar los extremos mentiría.
    pub fn forget(&mut self) {
        self.list.clear();
        (self.last, self.wait) = (None, None)
    }
}
fn disk() -> Option<(u8, u64)> {
    let root = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
    let (mut free, mut total) = (0u64, 0u64);
    unsafe {
        let none = std::ptr::null_mut();
        if GetDiskFreeSpaceExW(wide(&root).as_ptr(), none, &mut total, &mut free) == 0 {
            return None;
        }
    }
    let used = total.checked_sub(free)?;
    Some(((used * 100).checked_div(total)? as u8, free))
}
/// Bytes recibidos y enviados por las placas de red. Las virtuales repiten a las de verdad.
fn traffic() -> Option<(u64, u64)> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2Ex(MibIfTableRaw, &mut table) != 0 || table.is_null() {
            return None;
        }
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let sum = rows
            .iter()
            .filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0)
            .fold((0, 0), |(a, b), r| (a + r.InOctets, b + r.OutOctets));
        FreeMibTable(table.cast());
        Some(sum)
    }
}
pub fn charge() -> Charge {
    let mut p = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut p) } == 0 {
        return Charge::default();
    }
    let there = p.BatteryLifePercent <= 100 && p.BatteryFlag & 128 == 0;
    Charge {
        percent: there.then_some(p.BatteryLifePercent),
        plugged: p.ACLineStatus == 1,
        left: (p.BatteryLifeTime != u32::MAX).then_some(p.BatteryLifeTime),
    }
}
/// «1,2 MB». Un número corto y una unidad.
pub fn size(bytes: u64) -> String {
    let mut v = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if v < 999.5 {
            let digits = usize::from(v < 9.95 && unit != "B");
            return crate::lang::decimal(format!("{v:.digits$} {unit}"));
        }
        v /= 1024.
    }
    crate::lang::decimal(format!("{v:.1} TB"))
}
#[test]
fn readings() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
    assert_eq!(size(0), "0 B");
    assert_eq!(size(1_300_000), "1,2 MB");
    assert_eq!(size(1023), "1,0 KB");
    assert_eq!(size(120 << 30), "120 GB");
    assert_eq!(size(2 << 40), "2,0 TB");
    let mut l = Loads::default();
    // El trabajo de este hilo, no lo que espera: otras pruebas corren a la vez.
    let spent = || unsafe {
        let mut t = [windows_sys::Win32::Foundation::FILETIME::default(); 4];
        let [a, b, kernel, user] = &mut t;
        let own = GetCurrentThread();
        GetThreadTimes(own, a, b, kernel, user);
        let ms = |t: &windows_sys::Win32::Foundation::FILETIME| {
            (u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)) as f32 / 1e4
        };
        ms(kernel) + ms(user)
    };
    let start = spent();
    for _ in 0..40 {
        l.add((disk(), traffic()))
    }
    let each = (spent() - start) / 40.;
    println!("{each:.2} ms por lectura");
    // Se lee cada dos segundos: 20 ms ya serían el 1 % de un núcleo.
    assert!(each < 20., "{each}");
    assert_eq!(l.list.len(), KEPT);
    let s = l.list.back().unwrap();
    assert!((1..=100).contains(&s.memory) && (1..=100).contains(&s.disk) && s.free > 0);
}
