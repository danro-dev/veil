//! La barra de Explorer sólo se modifica desde un acompañante de la sesión real.
use crate::wide;
use std::{
    fs,
    io::{self, Write},
    process::{Child, Command},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
const STATE: &str = "veil.taskbar.state";
/// La barra se oculta sola porque VEIL lo pidió.
const AUTO: &str = "veil.taskbar.auto";
/// Cada cuánto mira el acompañante.
const STEP: u32 = 160;
/// Vueltas seguidas con la barra a la vista: Windows no deja ocultarla.
const STUBBORN: u32 = 60;
/// Vueltas con la barra oculta y su franja todavía apartada: se le recuerda a Windows, dos veces.
const PINCHED: [u32; 2] = [12, 60];
const STOP: &str = r"Local\Veil.Taskbar.Stop";
/// El acompañante avisa con qué atajo se lo detiene: el lugar en `KEYS`, o el que sigue si ninguno.
pub const KEY: u32 = WM_APP + 17;
/// Los atajos para recuperar la barra. El segundo es por si otro programa ya usa el primero.
pub const KEYS: [&str; 2] = ["Ctrl+Alt+Shift+T", "Ctrl+Alt+Shift+B"];
static TAKEN: AtomicBool = AtomicBool::new(false);
/// Por qué terminó el acompañante. El número es su código de salida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Lo pidió la persona, con el atajo o con «Restaurar barra».
    Asked = 0,
    /// Se cerró solo o lo cerraron.
    Fell = 1,
    /// Sigue a la vista por más que se la oculte.
    Stubborn = 10,
    /// La maneja otra copia de VEIL.
    Twin = 11,
    /// Windows contestó algo que VEIL no conoce.
    Strange = 12,
    /// No se pudo anotar cómo estaba, y sin eso no se la toca.
    Disk = 13,
    /// Windows no dejó abrir el acompañante.
    Blocked = 14,
}
impl Why {
    fn from(code: Option<i32>) -> Self {
        use Why::*;
        [Asked, Stubborn, Twin, Strange, Disk, Blocked]
            .into_iter()
            .find(|w| Some(*w as i32) == code)
            .unwrap_or(Fell)
    }
    /// Un nombre corto para el registro y el diagnóstico.
    pub fn id(self) -> &'static str {
        match self {
            Why::Asked => "asked",
            Why::Fell => "fell",
            Why::Stubborn => "stubborn",
            Why::Twin => "twin",
            Why::Strange => "strange",
            Why::Disk => "disk",
            Why::Blocked => "blocked",
        }
    }
    pub fn says(self) -> &'static str {
        match self {
            Why::Asked => tr!("Pediste que volviera."),
            Why::Fell => tr!("El programa que la oculta se cerró."),
            Why::Stubborn => tr!("Otro programa la vuelve a mostrar."),
            Why::Twin => tr!("La está manejando otra copia de VEIL."),
            Why::Strange => tr!("Windows contestó algo que no conozco."),
            Why::Disk => tr!("No pude guardar cómo estaba. Revisá si el disco está lleno."),
            Why::Blocked => tr!("Windows no me dejó abrir el programa que la oculta."),
        }
    }
}
/// Una barra de mentira, de otro proceso: así se matan los de VEIL sin tocar la de la persona.
fn pretend() -> bool {
    cfg!(debug_assertions)
        && crate::paths::isolated()
        && std::env::var_os("VEIL_BARRA_DE_PRUEBA").is_some()
}
/// Con la barra de mentira se insiste menos, para que la prueba no dure una eternidad.
pub fn hurried() -> bool {
    pretend()
}
/// Una copia de prueba no toca la barra de Windows.
pub fn barred() -> bool {
    crate::paths::isolated() && !pretend()
}
fn stop_name() -> String {
    format!("{STOP}{}", if pretend() { ".Prueba" } else { "" })
}
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn bars() -> Vec<HWND> {
    let mut rows = vec![];
    unsafe {
        let [first, other] = if pretend() {
            ["Veil.Prueba.Barra", "Veil.Prueba.Barra2"]
        } else {
            ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"]
        };
        let main = FindWindowW(wide(first).as_ptr(), null());
        if main.is_null() {
            return rows;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(main, &mut pid);
        rows.push(main);
        let class = wide(other);
        let mut h = null_mut();
        loop {
            h = FindWindowExW(null_mut(), h, class.as_ptr(), null());
            if h.is_null() || rows.contains(&h) {
                break;
            }
            let mut owner = 0;
            GetWindowThreadProcessId(h, &mut owner);
            if owner == pid {
                rows.push(h)
            }
        }
    }
    rows
}
fn flags(h: HWND, value: Option<u32>) -> u32 {
    if pretend() {
        // Lo que Windows recuerda de su barra, la de mentira lo lleva pegado.
        let name = wide("estado");
        return unsafe {
            match value {
                Some(v) => SetPropW(h, name.as_ptr(), v as usize as HANDLE) as u32,
                None => GetPropW(h, name.as_ptr()) as usize as u32,
            }
        };
    }
    let mut data = APPBARDATA {
        hWnd: h,
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        lParam: value.unwrap_or_default() as isize,
        ..Default::default()
    };
    unsafe {
        SHAppBarMessage(
            if value.is_some() {
                ABM_SETSTATE
            } else {
                ABM_GETSTATE
            },
            &mut data,
        ) as u32
    }
}
fn place(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r) };
    r
}
/// El área útil sin la franja de una barra de Windows que no se ve. Solo devuelve un espacio que mide
/// lo mismo que ella: lo que apartó otro programa queda apartado.
pub fn reclaim(mut work: RECT, full: RECT, bars: &[RECT]) -> RECT {
    let near = |a: i32, b: i32| (a - b).abs() <= 2;
    let same = |gap: i32, size: i32| size > 0 && near(gap, size);
    for b in bars {
        // La que se oculta sola espera corrida hacia afuera: cuenta lo que mide, no dónde quedó.
        let (w, h) = (b.right - b.left, b.bottom - b.top);
        if near(b.left, full.left) && near(b.right, full.right) {
            if b.bottom < full.top || b.top > full.bottom {
                continue;
            }
            if b.top > (full.top + full.bottom) / 2 {
                if same(full.bottom - work.bottom, h) {
                    work.bottom = full.bottom
                }
            } else if same(work.top - full.top, h) {
                work.top = full.top
            }
        } else if near(b.top, full.top) && near(b.bottom, full.bottom) {
            if b.right < full.left || b.left > full.right {
                continue;
            }
            if b.left > (full.left + full.right) / 2 {
                if same(full.right - work.right, w) {
                    work.right = full.right
                }
            } else if same(work.left - full.left, w) {
                work.left = full.left
            }
        }
    }
    work
}
/// Las barras de Windows que VEIL tiene ocultas, para no dejarles un lugar que nadie usa.
pub fn hidden() -> Vec<RECT> {
    if !TAKEN.load(Ordering::Relaxed) {
        return vec![];
    }
    bars()
        .into_iter()
        .filter(|&h| unsafe { IsWindowVisible(h) } == 0)
        .map(place)
        .collect()
}
/// Windows sigue apartando la franja de una barra que ya no se ve.
fn pinched(bars: &[HWND]) -> bool {
    bars.iter().any(|&h| unsafe {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let screen = MonitorFromWindow(h, MONITOR_DEFAULTTONULL);
        if screen.is_null() || GetMonitorInfoW(screen, &mut info) == 0 {
            return false;
        }
        let (work, full) = (info.rcWork, info.rcMonitor);
        let free = reclaim(work, full, &[place(h)]);
        (free.left, free.top, free.right, free.bottom)
            != (work.left, work.top, work.right, work.bottom)
    })
}
/// Cuántas barras hay, qué contesta la principal y si está oculta. Solo mira.
pub fn look() -> (usize, Option<u32>, bool) {
    let bars = bars();
    let Some(&main) = bars.first() else {
        return (0, None, false);
    };
    let hidden = unsafe { IsWindowVisible(main) == 0 };
    (bars.len(), Some(flags(main, None)), hidden)
}
/// La barra de Windows está ahí, a la vista, y VEIL la puede ocultar.
pub fn in_view() -> bool {
    let (bars, state, hidden) = look();
    bars > 0 && !hidden && !barred() && state.is_some_and(|f| f & ABS_AUTOHIDE == 0)
}
/// Windows ya oculta su barra sola.
pub fn hides_itself() -> bool {
    look().1.is_some_and(|f| f & ABS_AUTOHIDE != 0)
}
/// Le pide a Windows que oculte su barra sola, o que deje de hacerlo. Queda anotado si fue VEIL,
/// para devolverla al desinstalar.
pub fn auto_hide(on: bool) -> bool {
    if barred() {
        return false;
    }
    let bars = bars();
    let Some(&main) = bars.first() else {
        return false;
    };
    let now = flags(main, None);
    if now > 3 {
        return false;
    }
    let wanted = if on {
        now | ABS_AUTOHIDE
    } else {
        now & !ABS_AUTOHIDE
    };
    let mark = crate::paths::root().join(AUTO);
    if now != wanted {
        flags(main, Some(wanted));
        if on {
            let _ = fs::write(&mark, "");
        }
    }
    if !on {
        let _ = fs::remove_file(mark);
    }
    flags(main, None) == wanted
}
/// Al desinstalar: la barra vuelve a verse y deja de ocultarse sola si lo había pedido VEIL.
pub fn give_back() {
    restore();
    // Si la oculta un acompañante, tarda un momento en soltarla.
    for _ in 0..40 {
        let hidden = bars().iter().any(|&h| unsafe { IsWindowVisible(h) } == 0);
        if !hidden && !state_path().exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if crate::paths::root().join(AUTO).exists() {
        auto_hide(false);
    }
}
fn state_path() -> std::path::PathBuf {
    crate::paths::root().join(STATE)
}
fn recover() {
    if barred() {
        return;
    }
    recover_file(&state_path());
    if let Ok(dir) = crate::paths::portable() {
        if dir != crate::paths::root() {
            recover_file(&dir.join(STATE))
        }
    }
}
fn recover_file(file: &std::path::Path) {
    let Ok(data) = fs::read_to_string(file) else {
        return;
    };
    let Ok(original) = data.parse::<u32>() else {
        return;
    };
    if original > 3 {
        return;
    }
    let bars = bars();
    let Some(&main) = bars.first() else { return };
    if flags(main, None) != original {
        flags(main, Some(original));
    }
    for &bar in &bars {
        unsafe {
            ShowWindowAsync(bar, SW_SHOWNOACTIVATE);
        }
    }
    for _ in 0..20 {
        if bars.iter().all(|&bar| unsafe { IsWindowVisible(bar) != 0 })
            && flags(main, None) == original
        {
            let _ = fs::remove_file(file);
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}
pub fn restore() {
    if barred() {
        return;
    }
    unsafe {
        let stop = OpenEventW(EVENT_MODIFY_STATE, 0, wide(&stop_name()).as_ptr());
        if !stop.is_null() {
            SetEvent(stop);
            CloseHandle(stop);
            return;
        }
    }
    recover()
}
pub struct Guard(Child);
impl Guard {
    /// Si el acompañante termina, avisa a `dock`: cada segundo sin él es un segundo sin barra.
    pub fn start(dock: isize) -> io::Result<Self> {
        if barred() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let child = Command::new(std::env::current_exe()?)
            .arg("--guard-taskbar")
            .arg(std::process::id().to_string())
            .arg(if pretend() { "--aislado" } else { "--datos" })
            .arg(crate::paths::root())
            .spawn()?;
        let pid = child.id();
        std::thread::spawn(move || unsafe {
            let it = Handle(OpenProcess(PROCESS_SYNCHRONIZE, 0, pid));
            if !it.0.is_null() {
                WaitForSingleObject(it.0, INFINITE);
            }
            crate::events::ready(dock)
        });
        TAKEN.store(true, Ordering::Relaxed);
        Ok(Self(child))
    }
    /// Nada mientras siga en marcha.
    pub fn ended(&mut self) -> Option<Why> {
        let end = self.0.try_wait().ok()??;
        Some(Why::from(end.code()))
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        TAKEN.store(false, Ordering::Relaxed);
        // El proceso también observa el identificador del padre si el evento aún no existe.
        if self.ended().is_none() {
            restore()
        }
    }
}
struct Backup;
impl Drop for Backup {
    fn drop(&mut self) {
        recover()
    }
}
/// El original de la barra, guardado antes de tocarla por primera vez.
fn note(main: HWND) -> Result<u32, Why> {
    let file = state_path();
    // Una vez anterior se cortó antes de devolverla: vale lo que se anotó entonces.
    if let Some(v) = fs::read_to_string(&file).ok().and_then(|s| s.parse().ok()) {
        if v <= 3 {
            return Ok(v);
        }
    }
    let state = flags(main, None);
    if state > 3 {
        return Err(Why::Strange);
    }
    let write = || -> io::Result<()> {
        let mut f = fs::File::create(&file)?;
        write!(f, "{state}")?;
        f.sync_all()
    };
    write().map(|_| state).map_err(|_| {
        let _ = fs::remove_file(&file);
        Why::Disk
    })
}
/// El evento que lo detiene. Si el acompañante anterior todavía está terminando, se lo espera.
unsafe fn stop_event(parent: HANDLE) -> Result<Handle, Why> {
    let name = wide(&stop_name());
    for _ in 0..30 {
        let stop = Handle(CreateEventW(null(), 1, 0, name.as_ptr()));
        let twin = GetLastError() == ERROR_ALREADY_EXISTS;
        if !stop.0.is_null() && !twin {
            return Ok(stop);
        }
        drop(stop);
        if WaitForSingleObject(parent, 100) != WAIT_TIMEOUT {
            return Err(Why::Asked);
        }
    }
    Err(Why::Twin)
}
/// El atajo que quedó libre para pedir la barra de vuelta. Sin ninguno igual se la oculta: también
/// vuelve desde el logo, al cerrar VEIL y con «Restaurar barra».
unsafe fn key() -> usize {
    if pretend() {
        // La prueba no toca los atajos del equipo.
        let busy = std::env::var_os("VEIL_BARRA_DE_PRUEBA").is_some_and(|v| v == "sin atajo");
        return if busy { KEYS.len() } else { 0 };
    }
    let mods = MOD_NOREPEAT | MOD_CONTROL | MOD_SHIFT | MOD_ALT;
    [VK_T, VK_B]
        .iter()
        .position(|&k| RegisterHotKey(null_mut(), 91, mods, k as u32) != 0)
        .unwrap_or(KEYS.len())
}
/// El acompañante. Espera a que la barra aparezca, la oculta y la devuelve al terminar. No cambia
/// nada hasta tener una barra a la vista y haber anotado cómo estaba.
pub fn run(pid: u32) -> Why {
    unsafe {
        let title = if pretend() { "VEIL · prueba" } else { "VEIL" };
        let dock = FindWindowW(wide("VeilNative").as_ptr(), wide(title).as_ptr());
        let mut owner = 0;
        GetWindowThreadProcessId(dock, &mut owner);
        if owner != pid || pid == 0 {
            return Why::Fell;
        }
        let parent = Handle(OpenProcess(PROCESS_SYNCHRONIZE, 0, pid));
        if parent.0.is_null() {
            return Why::Fell;
        }
        let stop = match stop_event(parent.0) {
            Ok(h) => h,
            Err(why) => return why,
        };
        if !crate::Config::load().is_ok_and(|c| c.replace_taskbar) {
            return Why::Fell;
        }
        PostMessageW(dock, KEY, key(), 0);
        recover();
        let _backup = Backup;
        let handles = [parent.0, stop.0];
        let patience = if pretend() { STUBBORN / 8 } else { STUBBORN };
        let mut state = None;
        let mut last = null_mut();
        let (mut tick, mut shown, mut tight) = (0u32, 0, 0);
        while WaitForMultipleObjects(2, handles.as_ptr(), 0, if tick == 0 { 0 } else { STEP })
            == WAIT_TIMEOUT
        {
            if PeekMessageW(
                &mut MSG::default(),
                null_mut(),
                WM_HOTKEY,
                WM_HOTKEY,
                PM_REMOVE,
            ) != 0
            {
                break;
            }
            tick = tick.wrapping_add(1);
            // Al entrar a Windows puede no haber barra todavía: se la espera lo que haga falta.
            let current = bars();
            let Some(&main) = current.first() else {
                last = null_mut();
                continue;
            };
            let any = current.iter().any(|&h| IsWindowVisible(h) != 0);
            let original = match state {
                Some(v) => v,
                // La ocultó otro programa, o Explorer no terminó de armarla: no hay nada que hacer.
                None if !any => continue,
                None => match note(main) {
                    Ok(v) => *state.insert(v),
                    Err(why) => return why,
                },
            };
            if main != last {
                // Una barra nueva, después de reiniciar Explorer, no carga con la cuenta de la anterior.
                (shown, tight) = (0, 0)
            }
            let wanted = original | ABS_AUTOHIDE;
            if main != last || tick.is_multiple_of(20) {
                if flags(main, None) != wanted {
                    flags(main, Some(wanted));
                }
                last = main;
            }
            for &bar in &current {
                if IsWindowVisible(bar) != 0 {
                    ShowWindowAsync(bar, SW_HIDE);
                }
            }
            shown = if any { shown + 1 } else { 0 };
            if shown > patience {
                return Why::Stubborn;
            }
            if !any && tight < PINCHED[1] && pinched(&current) {
                tight += 1;
                if PINCHED.contains(&tight) {
                    // Explorer no soltó la franja: se le vuelve a pedir, de un estado al otro.
                    flags(main, Some(original & !ABS_AUTOHIDE));
                    flags(main, Some(wanted));
                }
            }
        }
        Why::Asked
    }
}
pub fn status() {
    let trays = bars();
    println!(
        "Barras: {}, visibles: {}, estado guardado: {}",
        trays.len(),
        trays
            .iter()
            .filter(|h| unsafe { IsWindowVisible(**h) != 0 })
            .count(),
        state_path().exists()
    );
    unsafe {
        let mut r = RECT::default();
        let top = FindWindowW(
            wide("VeilNative").as_ptr(),
            wide(tr!("VEIL · Barra")).as_ptr(),
        );
        GetWindowRect(top, &mut r);
        let screen = crate::display(0);
        println!(
            "Barra VEIL visible: {}, límites: {},{}-{},{}; área útil: {},{}-{},{}",
            IsWindowVisible(top) != 0,
            r.left,
            r.top,
            r.right,
            r.bottom,
            screen.work.left,
            screen.work.top,
            screen.work.right,
            screen.work.bottom
        );
        for app in crate::shell::running(&[], true) {
            for win in app.windows {
                let h = win.id.hwnd as HWND;
                if win.monitor == screen.id && IsZoomed(h) != 0 && !win.minimized {
                    let mut frame = RECT::default();
                    if windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
                        h,
                        9,
                        (&mut frame as *mut RECT).cast(),
                        std::mem::size_of::<RECT>() as u32,
                    ) == 0
                    {
                        println!(
                            "{} maximizada: borde visible {}, solapamiento {} px",
                            if app.name.eq_ignore_ascii_case("chrome") {
                                "Chrome"
                            } else {
                                tr!("Aplicación")
                            },
                            frame.top,
                            (r.bottom - frame.top).max(0)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn only_its_own_strip_comes_back() {
    let r = |left, top, right, bottom| RECT {
        left,
        top,
        right,
        bottom,
    };
    let same = |a: RECT, b: RECT| {
        assert_eq!(
            [a.left, a.top, a.right, a.bottom],
            [b.left, b.top, b.right, b.bottom]
        )
    };
    let full = r(0, 0, 1920, 1080);
    let bar = r(0, 1032, 1920, 1080);
    // Explorer no soltó la franja de la barra oculta: el dock no le deja lugar.
    same(
        reclaim(r(0, 28, 1920, 1032), full, &[bar]),
        r(0, 28, 1920, 1080),
    );
    // La que se oculta sola espera corrida hacia abajo.
    let away = r(0, 1078, 1920, 1126);
    same(
        reclaim(r(0, 0, 1920, 1032), full, &[away]),
        r(0, 0, 1920, 1080),
    );
    // Ya la soltó, la apartó otro programa o no hay ninguna oculta: queda como está.
    for work in [full, r(0, 0, 1920, 990), r(60, 0, 1920, 1080)] {
        same(reclaim(work, full, &[bar]), work)
    }
    same(reclaim(r(0, 0, 1920, 1032), full, &[]), r(0, 0, 1920, 1032));
    // Cada pantalla con la suya, también a la izquierda de la principal y en los otros bordes.
    let left = r(-1280, 0, 0, 1024);
    let short = r(-1280, 0, 0, 976);
    same(reclaim(short, left, &[bar]), short);
    same(reclaim(short, left, &[r(-1280, 976, 0, 1024), bar]), left);
    same(
        reclaim(r(0, 48, 1920, 1080), full, &[r(0, 0, 1920, 48)]),
        full,
    );
    same(
        reclaim(r(62, 0, 1920, 1080), full, &[r(0, 0, 62, 1080)]),
        full,
    );
    same(
        reclaim(r(0, 0, 1858, 1080), full, &[r(1858, 0, 1920, 1080)]),
        full,
    );
}
#[test]
fn exit_codes_go_and_come_back() {
    use Why::*;
    for why in [Asked, Fell, Stubborn, Twin, Strange, Disk, Blocked] {
        assert_eq!(Why::from(Some(why as i32)), why)
    }
    // Cerrado a la fuerza, o con un código que nadie eligió.
    assert_eq!((Why::from(None), Why::from(Some(-1))), (Fell, Fell));
}
