use crate::{paths, wide};
use std::{
    fs,
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*, Recovery::RegisterApplicationRestart},
};
static SAFE: AtomicBool = AtomicBool::new(false);
thread_local! {
    /// Lo que falle ahora se contiene: no hay que reiniciar.
    static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Corre algo que puede fallar sin llevarse a toda la aplicación. Nada si falló.
pub fn guarded<T>(f: impl FnOnce() -> T) -> Option<T> {
    let before = HELD.replace(true);
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    HELD.set(before);
    out.ok()
}
pub fn safe() -> bool {
    SAFE.load(Ordering::Relaxed)
}
fn recent(times: &mut Vec<i64>, now: i64) -> usize {
    times.retain(|t| (0..60).contains(&now.saturating_sub(*t)));
    times.push(now);
    times.len()
}
fn crashes() -> usize {
    let history = paths::root().join("arranques.toml");
    let mut times = fs::read_to_string(&history)
        .ok()
        .and_then(|s| s.parse::<toml::Table>().ok())
        .and_then(|t| {
            t.get("fallos")?
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_integer()).collect())
        })
        .unwrap_or_default();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let n = recent(&mut times, now);
    if fs::write(history, format!("fallos = {times:?}\n")).is_err() {
        return 3;
    }
    n
}
fn log(msg: &str) {
    let path = paths::root().join("veil.log");
    let full = fs::metadata(&path).is_ok_and(|m| m.len() + msg.len() as u64 + 1 > 262144);
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .truncate(full)
        .append(!full)
        .write(true)
        .open(path)
    {
        let _ = writeln!(file, "{msg}");
    }
}
pub fn install(restarting: bool) -> bool {
    if paths::isolated() {
        return true;
    }
    if restarting {
        match crashes() {
            2 => SAFE.store(true, Ordering::Relaxed),
            3.. => return false,
            _ => {}
        }
    }
    let ui = std::thread::current().id();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| {
                format!(
                    "{}:{}",
                    std::path::Path::new(l.file())
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                    l.line()
                )
            })
            .unwrap_or_default();
        // Los mensajes de bibliotecas pueden contener rutas, títulos o datos de redes.
        let held = HELD.get();
        let message = if held {
            tr!("Fallo de un widget")
        } else if std::thread::current().id() == ui {
            tr!("Fallo del hilo de ventanas")
        } else {
            tr!("Fallo de un hilo auxiliar")
        };
        log(&format!(
            "VEIL {} {location} {message}",
            env!("CARGO_PKG_VERSION")
        ));
        // Una copia de prueba no vuelve: abriría la de verdad.
        if std::thread::current().id() == ui && !held && !crate::paths::isolated() {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).arg("--tras-fallo").spawn();
            }
        }
    }));
    unsafe {
        RegisterApplicationRestart(wide("--tras-fallo").as_ptr(), 0);
    }
    true
}
/// Lo que ayuda a entender un fallo, sin títulos, rutas ni nombres de aplicaciones.
pub fn diagnostic(ui: &crate::Ui) -> String {
    let c = &ui.c;
    let mut text = say!(
        "VEIL {} · Windows compilación {}\nBarra {} · Desenfoque {} · Animaciones {} · Modo seguro {}", "VEIL {} · Windows build {}\nTaskbar {} · Blur {} · Animations {} · Safe mode {}",
        env!("CARGO_PKG_VERSION"),
        crate::compat::build(),
        c.bar,
        c.blur,
        c.motion,
        safe()
    );
    for (i, d) in crate::displays().iter().enumerate() {
        text.push_str(&say!(
            "\nPantalla {} · {} × {} · {:.0} %",
            "\nDisplay {} · {} × {} · {:.0}%",
            i + 1,
            d.bounds.right - d.bounds.left,
            d.bounds.bottom - d.bounds.top,
            d.scale * 100.
        ))
    }
    text.push_str(&format!("\n{}", ui.compat.summary()));
    let taken: Vec<_> = ui.binding.taken().collect();
    if !taken.is_empty() {
        text.push_str(&say!(
            "\nAtajos ocupados: {}",
            "\nShortcuts taken: {}",
            taken.join(", ")
        ))
    }
    text
}
pub fn copy(owner: HWND, text: &str) -> bool {
    put(owner, text, &[])
}
/// Copia algo secreto: ni el historial de Windows, ni otro equipo, ni un programa que guarde lo
/// copiado tienen que quedarse con él.
pub fn copy_private(owner: HWND, text: &str) -> bool {
    const KEEP_OUT: [&str; 3] = [
        "ExcludeClipboardContentFromMonitorProcessing",
        "CanIncludeInClipboardHistory",
        "CanUploadToCloudClipboard",
    ];
    put(owner, text, &KEEP_OUT)
}
unsafe fn block<T: Copy>(data: &[T]) -> HGLOBAL {
    let mem = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data));
    if mem.is_null() {
        return mem;
    }
    let p = GlobalLock(mem);
    if p.is_null() {
        GlobalFree(mem);
        return std::ptr::null_mut();
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
    GlobalUnlock(mem);
    mem
}
/// `marks` son formatos con un cero adentro.
fn put(owner: HWND, text: &str, marks: &[&str]) -> bool {
    if crate::paths::tame() {
        return true;
    }
    unsafe {
        let mem = block(&wide(text));
        if mem.is_null() {
            return false;
        }
        if OpenClipboard(owner) == 0 {
            GlobalFree(mem);
            return false;
        }
        let mut ok = EmptyClipboard() != 0;
        // Las marcas van antes que el texto: si una no entra, no se copia nada.
        for name in marks {
            let zero = block(&[0u32]);
            let format = RegisterClipboardFormatW(wide(name).as_ptr());
            if zero.is_null() || format == 0 || SetClipboardData(format, zero).is_null() {
                GlobalFree(zero);
                ok = false
            }
        }
        ok = ok && !SetClipboardData(13, mem).is_null();
        CloseClipboard();
        if !ok {
            GlobalFree(mem);
        }
        ok
    }
}
#[test]
fn loop_breaker() {
    let mut times = vec![0];
    assert_eq!(recent(&mut times, 60), 1);
    assert_eq!(recent(&mut times, 70), 2);
    assert_eq!(recent(&mut times, 71), 3);
    assert_eq!(recent(&mut times, 150), 1)
}
