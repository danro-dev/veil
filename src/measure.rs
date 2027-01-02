use std::{cell::RefCell, collections::BTreeMap, time::Instant};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{ProcessStatus::*, Threading::*},
    UI::WindowsAndMessaging::{MSG, WM_TIMER},
};
struct Run {
    start: Instant,
    cpu: f64,
    gdi: u32,
    user: u32,
    times: [Vec<f64>; 6],
    /// Por qué despertó: cuántas veces y cuántos milisegundos llevó en total.
    wakes: BTreeMap<(u32, usize), (u32, f64)>,
}
thread_local! {static RUN:RefCell<Option<Run>>=const{RefCell::new(None)};}
pub struct Scope(usize, Instant);
/// Se está midiendo el consumo de una copia aislada.
pub fn on() -> bool {
    RUN.with_borrow(Option::is_some)
}
/// Se mide en la pantalla de verdad: el fondo va detrás de los iconos y no fuera de la vista, que es
/// la única forma de contar lo que gasta Windows al difuminarlo.
pub fn on_screen() -> bool {
    on() && std::env::args().any(|a| a == "--en-pantalla")
}
/// Cuenta lo que lleva atender un mensaje, separado por reloj.
pub struct Wake((u32, usize), Instant);
pub fn wake(msg: &MSG) -> Option<Wake> {
    let clock = if msg.message == WM_TIMER {
        msg.wParam
    } else {
        0
    };
    on().then(|| Wake((msg.message, clock), Instant::now()))
}
impl Drop for Wake {
    fn drop(&mut self) {
        RUN.with_borrow_mut(|r| {
            if let Some(run) = r {
                let w = run.wakes.entry(self.0).or_default();
                w.0 += 1;
                w.1 += self.1.elapsed().as_secs_f64() * 1000.
            }
        })
    }
}
pub fn scope(i: usize) -> Option<Scope> {
    RUN.with_borrow(|r| r.as_ref().map(|_| Scope(i, Instant::now())))
}
impl Drop for Scope {
    fn drop(&mut self) {
        RUN.with_borrow_mut(|r| {
            if let Some(run) = r {
                run.times[self.0].push(self.1.elapsed().as_secs_f64() * 1000.)
            }
        })
    }
}
fn cpu() -> f64 {
    unsafe {
        let [mut a, mut b, mut k, mut u] = [FILETIME::default(); 4];
        GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
        let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
        (ticks(k) + ticks(u)) as f64 / 1e7
    }
}
/// Cuenta los repintados desde ahora, para las pruebas.
#[cfg(debug_assertions)]
pub fn begin() {
    RUN.set(Some(Run::new()))
}
#[cfg(debug_assertions)]
pub fn paints() -> usize {
    RUN.with_borrow(|r| {
        r.as_ref()
            .map_or(0, |r| r.times.iter().map(Vec::len).sum::<usize>())
    })
}
#[cfg(debug_assertions)]
pub fn cancel() {
    RUN.set(None)
}
impl Run {
    fn new() -> Self {
        unsafe {
            Self {
                start: Instant::now(),
                cpu: cpu(),
                gdi: GetGuiResources(GetCurrentProcess(), 0),
                user: GetGuiResources(GetCurrentProcess(), 1),
                times: Default::default(),
                wakes: Default::default(),
            }
        }
    }
}
pub fn start() -> Option<u32> {
    let mut args = std::env::args_os();
    if !crate::paths::isolated() || !args.any(|s| s == "--medir") {
        return None;
    }
    let seconds = args.next()?.to_str()?.parse::<u32>().ok()?.clamp(1, 3600);
    RUN.set(Some(Run::new()));
    Some(seconds * 1000)
}
fn p95(values: &mut [f64]) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    values
        .get((values.len() * 95).div_ceil(100).checked_sub(1)?)
        .copied()
}
pub fn finish() {
    let Some(mut r) = RUN.take() else { return };
    let seconds = r.start.elapsed().as_secs_f64();
    let cpu_seconds = cpu() - r.cpu;
    let percent = 100. * cpu_seconds
        / seconds
        / std::thread::available_parallelism().map_or(1, usize::from) as f64;
    let mut report = toml::Table::new();
    unsafe {
        let p = GetCurrentProcess();
        let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = std::mem::size_of_val(&mem) as u32;
        if K32GetProcessMemoryInfo(
            p,
            (&mut mem as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size,
        ) != 0
        {
            report.insert("bytes_privados".into(), (mem.PrivateUsage as i64).into());
        }
        for (key, v) in [
            ("gdi_inicial", r.gdi),
            ("user_inicial", r.user),
            ("gdi_final", GetGuiResources(p, 0)),
            ("user_final", GetGuiResources(p, 1)),
        ] {
            report.insert(key.into(), (v as i64).into());
        }
    }
    for (k, v) in [
        ("segundos", seconds),
        ("cpu_segundos", cpu_seconds),
        ("cpu_porcentaje_equipo", percent),
    ] {
        report.insert(k.into(), v.into());
    }
    for (name, values) in ["dock", "barra", "panel", "vista", "apertura", "widget"]
        .into_iter()
        .zip(&mut r.times)
    {
        report.insert(format!("muestras_{name}"), (values.len() as i64).into());
        if let Some(v) = p95(values) {
            report.insert(format!("p95_ms_{name}"), v.into());
        }
    }
    report.insert(
        "cuadros_dock_fuera_de_16ms".into(),
        (r.times[0].iter().filter(|v| **v > 1000. / 60.).count() as i64).into(),
    );
    let mut wakes: Vec<_> = r.wakes.into_iter().collect();
    wakes.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    let rows = wakes.iter().take(16).map(|((kind, clock), (n, ms))| {
        let name = if *kind == WM_TIMER {
            format!("reloj {clock}")
        } else {
            format!("mensaje {kind:#x}")
        };
        format!("{name}: {n} veces, {ms:.1} ms").into()
    });
    report.insert("despertares".into(), toml::Value::Array(rows.collect()));
    if let Err(e) = std::fs::write(
        crate::paths::root().join("medicion.toml"),
        report.to_string(),
    ) {
        eprintln!("No se pudo guardar la medición: {e}")
    }
}
#[test]
fn percentile() {
    assert_eq!(p95(&mut []), None);
    assert_eq!(
        p95(&mut (1..=100).rev().map(f64::from).collect::<Vec<_>>()),
        Some(95.)
    );
}
