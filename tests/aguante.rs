//! Se mata cada proceso de VEIL en distintos momentos y la barra de Windows tiene que volver.
//! La barra es de mentira y la pone esta prueba: la de verdad no se toca.
//! `cargo test --test aguante -- --ignored --nocapture`
use std::{
    fs,
    path::PathBuf,
    process::{Child, Command},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Sender},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, Threading::*},
    UI::WindowsAndMessaging::*,
};

const MAIN: &str = "Veil.Prueba.Barra";
const OTHER: &str = "Veil.Prueba.Barra2";
/// Lo que la persona tenía puesto antes: ABS_ALWAYSONTOP.
const OWN: usize = 2;
const LIMIT: Duration = Duration::from_secs(2);
/// Lo que tarda VEIL en insistir y darse por vencido, con las esperas cortas de la prueba.
const GIVES_UP: Duration = Duration::from_secs(45);
/// La barra vuelve a mostrarse sola, como con un programa que la quiere a la vista.
static STUBBORN: AtomicBool = AtomicBool::new(false);

#[link(name = "imm32")]
extern "system" {
    fn ImmDisableIME(thread: u32) -> i32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
/// El Explorer de mentira: dos barras fuera de la pantalla, con su propio hilo de mensajes.
struct Explorer {
    thread: u32,
    bars: [isize; 2],
}
impl Explorer {
    fn open() -> Self {
        let (send, back) = channel();
        std::thread::spawn(move || Self::live(send));
        let (thread, bars) = back.recv().unwrap();
        Self { thread, bars }
    }
    fn live(send: Sender<(u32, [isize; 2])>) {
        unsafe {
            // Nadie escribe en esta barra. En un escritorio que no se muestra, la primera ventana de
            // cada hilo esperaba dos segundos al servicio de escritura.
            ImmDisableIME(0);
            let bars = [MAIN, OTHER].map(|name| {
                let name = wide(name);
                let class = WNDCLASSW {
                    lpfnWndProc: Some(DefWindowProcW),
                    lpszClassName: name.as_ptr(),
                    ..Default::default()
                };
                RegisterClassW(&class);
                let h = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    name.as_ptr(),
                    null(),
                    WS_POPUP | WS_VISIBLE,
                    -4000,
                    -4000,
                    200,
                    48,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                );
                assert!(!h.is_null());
                SetPropW(h, wide("estado").as_ptr(), OWN as HANDLE);
                h as isize
            });
            SetTimer(null_mut(), 0, 30, None);
            send.send((GetCurrentThreadId(), bars)).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.message == WM_TIMER && STUBBORN.load(Ordering::Relaxed) {
                    for h in bars {
                        ShowWindow(h as HWND, SW_SHOWNOACTIVATE);
                    }
                }
                DispatchMessageW(&msg);
            }
            for h in bars {
                DestroyWindow(h as HWND);
            }
        }
    }
    fn hidden(&self) -> bool {
        self.bars
            .iter()
            .all(|&h| unsafe { IsWindowVisible(h as HWND) } == 0)
    }
    /// A la vista y como la tenía la persona.
    fn back(&self) -> bool {
        self.shown() && self.state() == OWN
    }
    fn shown(&self) -> bool {
        self.bars
            .iter()
            .all(|&h| unsafe { IsWindowVisible(h as HWND) } != 0)
    }
    fn state(&self) -> usize {
        unsafe { GetPropW(self.bars[0] as HWND, wide("estado").as_ptr()) as usize }
    }
    fn put(&self, state: usize) {
        unsafe {
            SetPropW(
                self.bars[0] as HWND,
                wide("estado").as_ptr(),
                state as HANDLE,
            );
        }
    }
    /// Windows se lo avisa a todas las ventanas; acá, solo a las de esta copia.
    fn announce() {
        unsafe {
            let created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            let dock = FindWindowW(wide("VeilNative").as_ptr(), wide("VEIL · prueba").as_ptr());
            PostMessageW(dock, created, 0, 0);
        }
    }
    /// Se cae y vuelve con barras nuevas, como cuando Windows reinicia Explorer.
    fn restart(self) -> Self {
        let old = self.bars;
        drop(self);
        until("cerrar Explorer", LIMIT, || unsafe {
            old.iter().all(|&h| IsWindow(h as HWND) == 0)
        });
        Self::open()
    }
}
impl Drop for Explorer {
    fn drop(&mut self) {
        unsafe {
            PostThreadMessageW(self.thread, WM_QUIT, 0, 0);
        }
    }
}
fn until(what: &str, limit: Duration, mut done: impl FnMut() -> bool) -> Duration {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < limit, "{what}: más de {limit:?}");
        std::thread::sleep(Duration::from_millis(5))
    }
    start.elapsed()
}
struct Veil {
    child: Child,
    folder: PathBuf,
}
impl Veil {
    fn folder() -> PathBuf {
        std::env::temp_dir().join(format!("veil-aguante-{}", std::process::id()))
    }
    fn open() -> Self {
        Self::open_as("1")
    }
    fn open_as(mode: &str) -> Self {
        let folder = Self::folder();
        fs::create_dir_all(&folder).unwrap();
        let text = include_str!("../config.example.toml");
        let own = text.replace("replace_taskbar = false", "replace_taskbar = true");
        assert_ne!(own, text);
        fs::write(folder.join("config.toml"), own).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_veil"))
            .arg("--aislado")
            .arg(&folder)
            .env("VEIL_BARRA_DE_PRUEBA", mode)
            .spawn()
            .unwrap();
        Self { child, folder }
    }
    /// El acompañante: un `veil.exe` que abrió este VEIL.
    fn guard(&self) -> Option<u32> {
        unsafe {
            let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            let mut p = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut found = None;
            let mut more = Process32FirstW(all, &mut p) != 0;
            while more && found.is_none() {
                let end = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
                let name = String::from_utf16_lossy(&p.szExeFile[..end]);
                let own = p.th32ParentProcessID == self.child.id();
                found = (own && name == "veil.exe").then_some(p.th32ProcessID);
                more = Process32NextW(all, &mut p) != 0
            }
            CloseHandle(all);
            found
        }
    }
    fn kill_guard(&self) {
        let pid = self.guard().expect("no hay acompañante");
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            assert!(!h.is_null() && TerminateProcess(h, 1) != 0);
            CloseHandle(h);
        }
    }
    fn state(&self) -> bool {
        self.folder.join("veil.taskbar.state").exists()
    }
    /// Un fallo de VEIL no es un pedido de la persona: su ajuste sigue igual.
    fn still_wanted(&self) {
        let text = fs::read_to_string(self.folder.join("config.toml")).unwrap();
        assert!(text.contains("replace_taskbar = true"), "apagó el ajuste");
    }
    /// Cuántas veces anotó ese motivo.
    fn noted(&self, why: &str) -> usize {
        let text = fs::read_to_string(self.folder.join("veil.log")).unwrap_or_default();
        text.matches(&format!("barra de Windows: {why}")).count()
    }
    fn wait_hidden(&self, e: &Explorer) {
        until("ocultar la barra", Duration::from_secs(15), || {
            e.hidden() && self.state()
        });
    }
    /// La cierra a la fuerza y espera a que todo quede como estaba: nada para la prueba que sigue.
    fn close(mut self, e: &Explorer) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
        until("dejar todo como estaba", LIMIT, || {
            e.back() && !self.state() && self.guard().is_none()
        });
    }
    fn restore_file(&self) {
        // Lo mismo que hace «Restaurar barra.cmd».
        let done = Command::new(env!("CARGO_BIN_EXE_veil"))
            .arg("--restore-taskbar")
            .arg("--aislado")
            .arg(&self.folder)
            .env("VEIL_BARRA_DE_PRUEBA", "1")
            .status()
            .unwrap();
        assert!(done.success())
    }
}
impl Drop for Veil {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
/// Mata el proceso principal, también a mitad del arranque.
fn kill_main() {
    let e = Explorer::open();
    let mut worst = Duration::ZERO;
    for i in 0..10 {
        let mut veil = Veil::open();
        if i % 2 == 0 {
            veil.wait_hidden(&e);
            std::thread::sleep(Duration::from_millis(i * 37))
        } else {
            std::thread::sleep(Duration::from_millis(150 * i))
        }
        veil.child.kill().unwrap();
        veil.child.wait().unwrap();
        // Al principio puede no haberla ocultado: que siga a la vista también vale.
        let mut calm = 0;
        let took = until("volver tras matar VEIL", LIMIT, || {
            calm = if e.back() && !veil.state() {
                calm + 1
            } else {
                0
            };
            calm > 40
        });
        worst = worst.max(took);
        until("cerrar el acompañante", LIMIT, || veil.guard().is_none());
    }
    println!("VEIL muerto 10 veces: la barra volvió en {worst:?} como mucho, con 200 ms de margen")
}
fn kill_guards() {
    let e = Explorer::open();
    let mut worst = Duration::ZERO;
    for i in 0..5 {
        let mut veil = Veil::open();
        veil.wait_hidden(&e);
        std::thread::sleep(Duration::from_millis(i * 90));
        veil.kill_guard();
        let took = until("volver tras matar al acompañante", LIMIT, || {
            e.back() && !veil.state()
        });
        worst = worst.max(took);
        assert!(veil.child.try_wait().unwrap().is_none(), "VEIL se cerró");
        // Y se la vuelve a ocultar sin que nadie lo pida.
        veil.wait_hidden(&e);
        veil.still_wanted();
    }
    println!(
        "Acompañante muerto 5 veces: la barra volvió en {worst:?} como mucho, y se ocultó de nuevo"
    )
}
/// Prueba y vuelve a probar, se da por vencido sin tocar el ajuste y arranca cuando se puede.
fn gives_up(why: &str, e: Explorer, state: usize, fix: impl FnOnce(&Explorer)) {
    let _ = fs::remove_file(Veil::folder().join("veil.log"));
    let veil = Veil::open();
    let took = until(why, GIVES_UP, || veil.noted(why) >= 4);
    until("quedarse sin acompañante", LIMIT, || {
        veil.guard().is_none()
    });
    until("dejarla a la vista", LIMIT, || {
        e.shown() && e.state() == state
    });
    veil.still_wanted();
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(veil.noted(why), 4, "{why}: no dejó de insistir");
    fix(&e);
    let e = e.restart();
    Explorer::announce();
    until("ocultar la nueva", Duration::from_secs(6), || e.hidden());
    println!("{why}: lo intentó 4 veces en {took:?}; al arreglarse, la ocultó");
    veil.close(&e)
}
/// Cada motivo por el que antes se rendía para siempre.
fn obstacles() {
    let folder = Veil::folder();
    fs::create_dir_all(&folder).unwrap();
    STUBBORN.store(true, Ordering::Relaxed);
    gives_up("stubborn", Explorer::open(), OWN, |_| {
        STUBBORN.store(false, Ordering::Relaxed)
    });
    // Donde iría el archivo hay una carpeta: no se puede anotar cómo estaba.
    let file = folder.join("veil.taskbar.state");
    let _ = fs::remove_file(&file);
    fs::create_dir(&file).unwrap();
    gives_up("disk", Explorer::open(), OWN, |_| {
        fs::remove_dir(&file).unwrap()
    });
    unknown_windows();
    let twin = unsafe {
        let name = wide(r"Local\Veil.Taskbar.Stop.Prueba");
        CreateEventW(null(), 1, 0, name.as_ptr())
    };
    assert!(!twin.is_null());
    gives_up("twin", Explorer::open(), OWN, |_| unsafe {
        CloseHandle(twin);
    })
}
/// Windows contesta algo que VEIL no conoce: la comprobación lo ve y no se la toca.
fn unknown_windows() {
    let e = Explorer::open();
    e.put(40);
    let veil = Veil::open();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(8) {
        assert!(e.shown() && e.state() == 40, "tocó una barra que no conoce");
        std::thread::sleep(Duration::from_millis(20))
    }
    veil.still_wanted();
    assert!(veil.guard().is_none());
    let e = e.restart();
    Explorer::announce();
    until("ocultar la conocida", Duration::from_secs(12), || {
        e.hidden()
    });
    println!("Con una barra desconocida: no la tocó; con una conocida, la ocultó");
    veil.close(&e)
}
/// VEIL se abre antes que la barra, que es lo que pasa al entrar a Windows. La primera vez tampoco
/// conoce a este Windows: espera a comprobarlo. Las demás, el acompañante ya está esperando.
fn before_the_bar() {
    for (round, known) in [false, true].into_iter().enumerate() {
        let veil = Veil::open();
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(veil.guard().is_some(), known, "vuelta {round}");
        let e = Explorer::open();
        let limit = if known { LIMIT } else { 3 * LIMIT };
        let took = until("ocultar la que apareció", limit, || {
            e.hidden() && veil.state()
        });
        println!(
            "VEIL antes que la barra, vuelta {round}: la ocultó en {took:?} sin que le avisen"
        );
    }
}
/// Lo que quedó de una vez que se cortó la luz.
fn leftovers() {
    let e = Explorer::open();
    // Oculta sola porque lo pidió VEIL, y el original anotado.
    e.put(OWN | 1);
    fs::write(Veil::folder().join("veil.taskbar.state"), OWN.to_string()).unwrap();
    let mut veil = Veil::open();
    veil.wait_hidden(&e);
    veil.child.kill().unwrap();
    veil.child.wait().unwrap();
    until("volver a como estaba", LIMIT, || e.back() && !veil.state());
    println!("Con un archivo de antes: volvió a como la tenía la persona")
}
/// Otro programa usa los dos atajos para volver.
fn without_a_shortcut() {
    let e = Explorer::open();
    let veil = Veil::open_as("sin atajo");
    veil.wait_hidden(&e);
    println!("Sin atajo libre: la ocultó igual");
    veil.close(&e)
}
fn restarts() {
    let mut e = Explorer::open();
    let mut veil = Veil::open();
    veil.wait_hidden(&e);
    let mut worst = Duration::ZERO;
    for _ in 0..20 {
        e = e.restart();
        Explorer::announce();
        worst = worst.max(until("ocultar la nueva", LIMIT, || e.hidden()))
    }
    assert!(veil.child.try_wait().unwrap().is_none(), "VEIL se cerró");
    assert!(veil.guard().is_some(), "se quedó sin acompañante");
    println!("Explorer reiniciado 20 veces: la barra nueva se ocultó en {worst:?} como mucho");
    veil.child.kill().unwrap();
    let took = until("volver al final", LIMIT, || e.back() && !veil.state());
    println!("Y al matar VEIL volvió en {took:?}");
    veil.child.wait().unwrap();
}
/// Los dos a la vez: nadie queda para devolverla, y para eso está el archivo.
fn kill_both() {
    let e = Explorer::open();
    let mut veil = Veil::open();
    veil.wait_hidden(&e);
    veil.kill_guard();
    veil.child.kill().unwrap();
    veil.child.wait().unwrap();
    std::thread::sleep(Duration::from_millis(400));
    if !e.back() {
        let start = Instant::now();
        veil.restore_file();
        assert!(
            e.back() && !veil.state(),
            "Restaurar barra.cmd no la devolvió"
        );
        println!(
            "Los dos muertos: Restaurar barra.cmd la devolvió en {:?}",
            start.elapsed()
        )
    }
}
#[test]
#[ignore = "abre VEIL en una carpeta de prueba y lo mata muchas veces"]
fn the_windows_bar_always_comes_back() {
    kill_main();
    kill_guards();
    restarts();
    kill_both();
    let _ = fs::remove_dir_all(Veil::folder());
}
#[test]
#[ignore = "abre VEIL en una carpeta de prueba, en un equipo donde ocultar la barra cuesta"]
fn hiding_it_never_gives_up_for_good() {
    before_the_bar();
    leftovers();
    without_a_shortcut();
    obstacles();
    let _ = fs::remove_dir_all(Veil::folder());
}
