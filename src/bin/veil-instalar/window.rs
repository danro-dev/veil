//! La ventana del instalador. Los botones y los textos son controles de Windows de verdad, para que
//! anden Tab, Espacio y el lector de pantalla; lo que muestran es su pedazo del dibujo de `stage`.
//! Con contraste alto, o si algo falla, se usan los avisos comunes de Windows.
use crate::{
    lang, setup,
    stage::{self, Page, Stage, Touch},
};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, SystemServices::SS_OWNERDRAW, Threading::INFINITE},
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        Controls::DRAWITEMSTRUCT,
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::*,
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};

thread_local! {
    /// Lo último dibujado, lo que se pidió, y el control que está bajo el puntero.
    static BACK: Cell<HDC> = const { Cell::new(null_mut()) };
    static ASKED: Cell<i32> = const { Cell::new(0) };
    static HOT: Cell<HWND> = const { Cell::new(null_mut()) };
    static DPI: Cell<u32> = const { Cell::new(0) };
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let RECT {
                left: x,
                top: y,
                right,
                bottom,
            } = p.rcPaint;
            BitBlt(dc, x, y, right - x, bottom - y, BACK.get(), x, y, SRCCOPY);
            EndPaint(h, &p);
            return 0;
        }
        WM_DRAWITEM => {
            let d = &*(l as *const DRAWITEMSTRUCT);
            let mut at = POINT::default();
            MapWindowPoints(d.hwndItem, h, &mut at, 1);
            let (w, tall) = (d.rcItem.right, d.rcItem.bottom);
            BitBlt(d.hDC, 0, 0, w, tall, BACK.get(), at.x, at.y, SRCCOPY);
            return 1;
        }
        WM_COMMAND if (w >> 16) as u32 == BN_CLICKED && w & 0xffff != 0 => {
            ASKED.set((w & 0xffff) as i32);
            return 0;
        }
        WM_CLOSE => {
            ASKED.set(stage::CLOSE);
            return 0;
        }
        WM_SETCURSOR => {
            let over = w as HWND;
            let id = GetDlgCtrlID(over);
            let button = over != h && !matches!(id, 0 | stage::HEAD | stage::TEXT);
            HOT.set(if button { over } else { null_mut() });
            SetCursor(LoadCursorW(
                null_mut(),
                if button { IDC_HAND } else { IDC_ARROW },
            ));
            return 1;
        }
        // Se arrastra desde cualquier lugar que no sea un botón.
        WM_NCHITTEST if DefWindowProcW(h, msg, w, l) == HTCLIENT as isize => {
            return HTCAPTION as isize
        }
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            DPI.set((w & 0xffff) as u32);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(h, msg, w, l)
}
/// Las animaciones que la persona dejó encendidas en Windows.
fn moves() -> bool {
    let mut on = 1i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut on as *mut i32).cast(),
            0,
        );
    }
    on != 0
}
fn contrast() -> bool {
    let mut c = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            c.cbSize,
            (&mut c as *mut HIGHCONTRASTW).cast(),
            0,
        );
    }
    c.dwFlags & HCF_HIGHCONTRASTON != 0
}
pub fn browse(link: &str) {
    if cfg!(debug_assertions) && std::env::args().any(|a| a == "--probar") {
        return println!("Enlace {link}");
    }
    unsafe {
        let (verb, link) = (wide("open"), wide(link));
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            link.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}
/// Un valor que va de un lugar a otro frenando al final.
struct Slide {
    from: f32,
    to: f32,
    since: Instant,
    millis: f32,
}
impl Slide {
    fn at(v: f32) -> Self {
        Self {
            from: v,
            to: v,
            since: Instant::now(),
            millis: 1.,
        }
    }
    fn now(&self) -> f32 {
        let t = (self.since.elapsed().as_secs_f32() * 1000. / self.millis).min(1.);
        self.from + (self.to - self.from) * (1. - (1. - t).powi(3))
    }
    fn go(&mut self, to: f32, millis: f32) {
        *self = Self {
            from: self.now(),
            to,
            since: Instant::now(),
            millis: millis.max(1.),
        }
    }
    fn still(&self) -> bool {
        self.since.elapsed().as_secs_f32() * 1000. >= self.millis
    }
}
struct Window {
    hwnd: HWND,
    dpi: u32,
    stage: Stage,
    page: Page,
    kids: Vec<(HWND, i32)>,
    open: Slide,
    there: Slide,
    /// Se está usando el teclado: se marca el control que lo tiene.
    keys: bool,
    last: Option<Touch>,
    moves: bool,
}
impl Window {
    fn new() -> Option<Self> {
        if contrast() || !stage::ready() {
            return None;
        }
        unsafe {
            let here = GetModuleHandleW(null());
            let class = wide("VeilInstalar");
            let icon = LoadIconW(here, std::ptr::without_provenance(1));
            RegisterClassW(&WNDCLASSW {
                style: CS_DROPSHADOW,
                lpfnWndProc: Some(proc),
                hInstance: here,
                hIcon: icon,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW | WS_EX_CONTROLPARENT,
                class.as_ptr(),
                wide("VEIL").as_ptr(),
                WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                here,
                null(),
            );
            if hwnd.is_null() {
                return None;
            }
            // En Windows 10 no existe: quedan las esquinas rectas, que son las suyas.
            let round = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&round as *const i32).cast(),
                4,
            );
            let mut at = POINT::default();
            GetCursorPos(&mut at);
            let screen = MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(screen, &mut info);
            let area = info.rcWork;
            let keep = SWP_NOZORDER | SWP_NOACTIVATE;
            // Primero se mueve a esa pantalla: recién ahí tiene su escala.
            SetWindowPos(
                hwnd,
                null_mut(),
                area.left,
                area.top,
                0,
                0,
                keep | SWP_NOSIZE,
            );
            let dpi = GetDpiForWindow(hwnd).max(96);
            DPI.set(dpi);
            let stage = Stage::new(dpi);
            let [w, h] = stage.size();
            SetWindowPos(
                hwnd,
                null_mut(),
                (area.left + area.right - w) / 2,
                (area.top + area.bottom - h) / 2,
                w,
                h,
                keep,
            );
            BACK.set(stage.dc());
            let moves = moves();
            let mut out = Self {
                hwnd,
                dpi,
                stage,
                page: Page::default(),
                kids: vec![],
                open: Slide::at(if moves { -0.5 } else { 0. }),
                there: Slide::at(1.),
                keys: false,
                last: None,
                moves,
            };
            out.open.go(0., if moves { 900. } else { 1. });
            Some(out)
        }
    }
    /// Pone los controles de una pantalla y deja el teclado en el botón principal.
    fn show(&mut self, page: Page, fresh: bool) {
        let first = self.page.head.is_empty();
        self.page = page;
        let millis = |v| if self.moves { v } else { 1. };
        if fresh {
            self.there = Slide::at(0.);
            self.there.go(1., millis(420.));
            let to = if self.page.open { 1. } else { 0. };
            if self.open.to != to {
                self.open.go(to, millis(1300.))
            }
        }
        self.place(if fresh { stage::BUTTON } else { stage::TONGUE });
        self.last = None;
        if first {
            self.step();
            unsafe {
                ShowWindow(self.hwnd, SW_SHOWNORMAL);
                SetForegroundWindow(self.hwnd);
            }
        }
    }
    fn place(&mut self, focus: i32) {
        unsafe {
            let old = std::mem::take(&mut self.kids);
            let (button, text) = (wide("BUTTON"), wide("STATIC"));
            for p in self.stage.layout(&self.page) {
                let told = matches!(p.id, stage::HEAD | stage::TEXT);
                let style = if told {
                    SS_OWNERDRAW as u32
                } else {
                    BS_OWNERDRAW as u32 | WS_TABSTOP
                };
                let [x, y, w, h] = p.area;
                let kid = CreateWindowExW(
                    0,
                    if told { &text } else { &button }.as_ptr(),
                    wide(&p.name).as_ptr(),
                    WS_CHILD | WS_VISIBLE | style,
                    x,
                    y,
                    w,
                    h,
                    self.hwnd,
                    std::ptr::without_provenance_mut(p.id as usize),
                    null_mut(),
                    null(),
                );
                self.kids.push((kid, p.id))
            }
            // El título es lo primero que dice un lector de pantalla.
            SetWindowTextW(self.hwnd, wide(&self.page.head).as_ptr());
            HOT.set(null_mut());
            let to = self.kids.iter().find(|k| k.1 == focus);
            SetFocus(to.map_or(self.hwnd, |k| k.0));
            for (kid, _) in old {
                DestroyWindow(kid);
            }
        }
    }
    fn id(&self, h: HWND) -> i32 {
        self.kids.iter().find(|k| k.0 == h).map_or(0, |k| k.1)
    }
    /// Avanza lo que se mueve y dibuja si algo cambió. Dice si hay que seguir.
    fn step(&mut self) -> bool {
        if DPI.get() != self.dpi {
            self.dpi = DPI.get();
            self.stage = Stage::new(self.dpi);
            BACK.set(self.stage.dc());
            let [w, h] = self.stage.size();
            let keep = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            unsafe { SetWindowPos(self.hwnd, null_mut(), 0, 0, w, h, keep) };
            self.place(stage::BUTTON);
            self.last = None
        }
        let still = self.open.still() && self.there.still();
        let touch = unsafe {
            let held = self
                .kids
                .iter()
                .find(|k| SendMessageW(k.0, BM_GETSTATE, 0, 0) as u32 & BST_PUSHED != 0);
            Touch {
                hot: self.id(HOT.get()),
                down: held.map_or(0, |k| k.1),
                ring: if self.keys { self.id(GetFocus()) } else { 0 },
            }
        };
        if !still || self.last != Some(touch) {
            // Un cuadro más con todo en su lugar.
            self.last = still.then_some(touch);
            let (open, there) = (self.open.now(), self.there.now());
            self.stage.paint(&self.page, open, there, touch);
            unsafe {
                let how = RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_NOERASE | RDW_UPDATENOW;
                RedrawWindow(self.hwnd, null(), null_mut(), how);
            }
        }
        !still
    }
    /// Atiende la ventana hasta que se pida algo, o hasta que `done` diga que sí.
    fn wait(&mut self, done: Option<&dyn Fn() -> bool>) -> i32 {
        loop {
            let busy = self.step();
            let asked = ASKED.take();
            if done.is_some_and(|d| !busy && d()) || done.is_none() && asked != 0 {
                return asked;
            }
            unsafe {
                let hot = HOT.get();
                let pause = match (busy || done.is_some(), hot.is_null()) {
                    (true, _) => 12,
                    // Al salir de la ventana, Windows no avisa.
                    (_, false) => 80,
                    _ => INFINITE,
                };
                // También despierta por lo que ya estaba esperando en la cola.
                MsgWaitForMultipleObjectsEx(0, null(), pause, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                let mut at = POINT::default();
                if !hot.is_null() && GetCursorPos(&mut at) != 0 && WindowFromPoint(at) != hot {
                    HOT.set(null_mut())
                }
                let mut m: MSG = std::mem::zeroed();
                // De a un pedido por vez: el siguiente espera su pantalla.
                while ASKED.get() == 0 && PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    match m.message {
                        WM_KEYDOWN => {
                            self.keys = true;
                            if m.wParam == VK_RETURN as usize {
                                ASKED.set(self.id(GetFocus()));
                                continue;
                            }
                        }
                        WM_LBUTTONDOWN => self.keys = false,
                        _ => {}
                    }
                    if IsDialogMessageW(self.hwnd, &m) == 0 {
                        TranslateMessage(&m);
                        DispatchMessageW(&m);
                    }
                }
            }
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
        BACK.set(null_mut())
    }
}
/// Con lo que el instalador habla: su ventana o los avisos de Windows.
pub struct Face(Option<Window>);
impl Face {
    pub fn new() -> Self {
        Self(Window::new())
    }
    /// Muestra una pantalla y espera. Devuelve el botón, o nada si se cerró. La pantalla se vuelve
    /// a escribir si la persona cambia de idioma.
    pub fn ask(&mut self, page: &dyn Fn() -> Page) -> Option<usize> {
        let Some(w) = &mut self.0 else {
            let p = page();
            let buttons: Vec<_> = p.buttons.iter().map(String::as_str).collect();
            return setup::ask(&p.head, &p.text, &buttons, None).0;
        };
        w.show(page(), true);
        #[cfg(debug_assertions)]
        trial(w);
        loop {
            match w.wait(None) {
                stage::CLOSE => return None,
                stage::AUTHOR => browse(setup::PROFILE),
                stage::TONGUE => {
                    lang::set(if lang::spanish() { "en" } else { "es" });
                    w.show(page(), false)
                }
                n @ stage::BUTTON.. => return Some((n - stage::BUTTON) as usize),
                _ => {}
            }
        }
    }
    /// Hace un trabajo en otro hilo mientras el velo se corre.
    pub fn work<T: Send>(&mut self, page: Page, f: impl FnOnce() -> T + Send) -> T {
        let Some(w) = &mut self.0 else { return f() };
        w.show(page, true);
        std::thread::scope(|s| {
            let job = s.spawn(|| {
                // Los accesos directos se crean con COM, que se inicia en cada hilo.
                let com = windows::Win32::System::Com::COINIT_APARTMENTTHREADED;
                let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, com) };
                f()
            });
            w.wait(Some(&|| job.is_finished()));
            job.join().unwrap()
        })
    }
}
/// `--probar`: aprieta sola cada botón principal, después de pasar por el cambio de idioma.
#[cfg(debug_assertions)]
fn trial(w: &mut Window) {
    if !std::env::args().any(|a| a == "--probar") {
        return;
    }
    while w.step() {
        std::thread::sleep(std::time::Duration::from_millis(10))
    }
    unsafe {
        let mut client = RECT::default();
        GetClientRect(w.hwnd, &mut client);
        assert_eq!([client.right, client.bottom], w.stage.size());
        for (kid, id) in &w.kids {
            assert!(IsWindowVisible(*kid) != 0, "{id}");
        }
        let focus = w.id(GetFocus());
        println!("{} · teclado en {focus}", w.page.head);
        assert_eq!(focus, stage::BUTTON);
        for id in [stage::TONGUE, stage::TONGUE, stage::AUTHOR, stage::BUTTON] {
            PostMessageW(w.hwnd, WM_COMMAND, id as usize, 0);
        }
    }
}
