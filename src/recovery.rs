use crate::{paths, wide};
use std::{
    fs,
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{
        DataExchange::*, Memory::*, Recovery::RegisterApplicationRestart,
        SystemInformation::GetLocalTime,
    },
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
pub fn log(msg: &str) {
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
/// Algo que no salió bien pero no cierra nada: qué fue, en qué línea y cuándo.
pub fn note(what: &str, at: &std::panic::Location) {
    if paths::known() {
        log(&line(what, Some(at)))
    }
}
/// Fecha, versión, archivo sin carpetas y línea.
fn line(what: &str, at: Option<&std::panic::Location>) -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    let at = at.map_or(String::new(), |l| {
        let file = std::path::Path::new(l.file()).file_name();
        format!(
            "{}:{}",
            file.unwrap_or_default().to_string_lossy(),
            l.line()
        )
    });
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} VEIL {} {at} {what}",
        t.wYear,
        t.wMonth,
        t.wDay,
        t.wHour,
        t.wMinute,
        t.wSecond,
        env!("CARGO_PKG_VERSION")
    )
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
    let born = std::time::Instant::now();
    let watched = std::env::args().any(|a| a == crate::setup::FRESH);
    std::panic::set_hook(Box::new(move |info| {
        // Los mensajes de bibliotecas pueden contener rutas, títulos o datos de redes.
        let held = HELD.get();
        let message = if held {
            tr!("Fallo de un widget")
        } else if std::thread::current().id() == ui {
            tr!("Fallo del hilo de ventanas")
        } else {
            tr!("Fallo de un hilo auxiliar")
        };
        log(&line(message, info.location()));
        // Recién actualizada la mira el instalador, que pone la versión de antes.
        let watched = watched && born.elapsed() < crate::setup::TRIAL;
        // Una copia de prueba no vuelve: abriría la de verdad.
        let own = std::thread::current().id() == ui && !held;
        if own && !watched && !crate::paths::isolated() {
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
            "\nPantalla {} · {} × {} · {:.0} % · ocupado arriba {} y abajo {}; para VEIL, abajo {}",
            "\nDisplay {} · {} × {} · {:.0}% · taken at top {} and bottom {}; for VEIL, bottom {}",
            i + 1,
            d.bounds.right - d.bounds.left,
            d.bounds.bottom - d.bounds.top,
            d.scale * 100.,
            d.free.top - d.bounds.top,
            d.bounds.bottom - d.free.bottom,
            d.bounds.bottom - d.work.bottom
        ))
    }
    text.push_str(&format!("\n{}", taskbar(ui)));
    text.push_str(&format!("\n{}", opening()));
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
/// Lo que hace falta para entender a distancia por qué se ve la barra de Windows.
fn taskbar(ui: &crate::Ui) -> String {
    let yes = |v: bool| if v { tr!("sí") } else { tr!("no") };
    let (bars, state, hidden) = crate::taskbar::look();
    let mut text = say!(
        "Ocultar la barra de Windows {} · acompañante {} · barras {bars} · oculta {} · se oculta sola {}",
        "Hide the Windows taskbar {} · helper {} · bars {bars} · hidden {} · hides itself {}",
        yes(ui.c.replace_taskbar),
        yes(ui.guard.is_some()),
        yes(hidden),
        // Uno es «ocultar automáticamente».
        yes(state.is_some_and(|f| f & 1 != 0))
    );
    if let Some(last) = ui.keeper.summary() {
        text.push_str(&say!(" · último fallo {last}", " · last failure {last}"))
    }
    let key = ui.compat.key().map(crate::hotkey::shown);
    text.push_str(&say!(
        " · para volver {}",
        " · to get it back {}",
        key.as_deref().unwrap_or(tr!("sin atajo"))
    ));
    text
}
/// Cómo se abre VEIL y cuánto tardó esta vez.
fn opening() -> String {
    let way = match crate::logon::way() {
        Some(crate::logon::Way::Task) => tr!("con una tarea"),
        Some(crate::logon::Way::Link) => tr!("con un acceso directo"),
        None => tr!("no"),
    };
    let mut text = say!("Se abre con Windows: {way}", "Opens with Windows: {way}");
    if let Some(o) = crate::logon::opened() {
        text.push_str(&say!(" · listo en {} ms", " · ready in {} ms", o.took));
        if let Some(s) = o.after {
            text.push_str(&say!(
                " · a los {s} s de entrar",
                " · {s} s after signing in"
            ))
        }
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
