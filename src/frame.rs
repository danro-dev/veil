//! Personalización como una ventana más de Windows: se mueve, se minimiza, se amplía, cambia de
//! tamaño, figura en la barra de tareas y en el dock, y sigue abierta mientras se usa otra cosa.
//! Los demás paneles siguen saliendo de la barra y del dock: por eso hay dos lugares y `swap_to` elige
//! cuál es el de ahora.
use crate::{
    display, displays, paths, uia, visible, wide, Canvas, Display, Page, Panel, Presence, Ui,
};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub const CLASS: &str = "VeilWindow";
/// Cambió de medida, la cerraron, y pasó a ser la ventana en uso o dejó de serlo.
pub const SIZED: u32 = WM_APP + 50;
pub const CLOSED: u32 = WM_APP + 51;
pub const TURNED: u32 = WM_APP + 52;
/// Volver a dibujar el otro lugar, si los dos están a la vista.
pub const ECHO: usize = 71;
/// Lo menos que se puede achicar, sobre el ancho con el que todo entra.
const LEAST: f32 = 0.72;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Minimize,
    Maximize,
    Close,
}
/// Lo que la ventana necesita saber para dibujarse y responder sin esperar a `Ui`.
#[derive(Default)]
struct Face {
    dc: isize,
    size: [i32; 2],
    fill: u32,
    /// Alto de la franja de arriba, dónde empieza cada botón de Windows y qué hay en ella.
    head: i32,
    caption: [i32; 4],
    spots: Vec<[i32; 4]>,
    /// Zonas que se pueden tocar, para la mano del puntero.
    hits: Vec<[i32; 4]>,
    least: [i32; 2],
}
thread_local! {
    static FACE: RefCell<Face> = RefCell::default();
    static LENT: Cell<*mut Ui> = const { Cell::new(null_mut()) };
    /// Windows está moviendo la ventana o mostrando su menú, y reparte él los mensajes.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}
/// Deja a mano la aplicación mientras Windows reparte los mensajes por su cuenta. Con nulo, se acaba.
pub fn lend(ui: *mut Ui) {
    LENT.set(ui)
}
/// Le pasa un mensaje a la aplicación. Nada si no está a mano, que es cuando ya atiende otro.
pub fn handle(msg: &MSG) -> Option<bool> {
    with(|ui| ui.handle(msg))
}
fn with<T>(f: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    let ui = LENT.replace(null_mut());
    if ui.is_null() {
        return None;
    }
    // Mientras dura queda en nulo: nadie más puede tomarla.
    let out = f(unsafe { &mut *ui });
    LENT.set(ui);
    Some(out)
}
/// Con la ventana agarrada, lo demás no se detiene: el reloj sigue y el dock se dibuja.
pub fn meanwhile(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> bool {
    let ours = msg == WM_TIMER || (WM_APP..WM_APP + 0x100).contains(&msg);
    if !BUSY.get() || !ours {
        return false;
    }
    let msg = MSG {
        hwnd: h,
        message: msg,
        wParam: w,
        lParam: l,
        ..Default::default()
    };
    handle(&msg) == Some(true)
}
/// Lo que Windows le suma a cada lado de una ventana con borde.
fn thick(h: HWND) -> i32 {
    unsafe {
        let dpi = GetDpiForWindow(h).max(96);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}
/// Qué parte de la ventana hay en un punto de la pantalla.
fn test(h: HWND, p: POINT) -> u32 {
    unsafe {
        let at = ((p.y as u32) << 16 | p.x as u32 & 0xffff) as LPARAM;
        let own = DefWindowProcW(h, WM_NCHITTEST, 0, at) as u32;
        if own != HTCLIENT {
            return own;
        }
        let (mut q, mut r) = (p, RECT::default());
        ScreenToClient(h, &mut q);
        GetClientRect(h, &mut r);
        let edge = thick(h);
        if IsZoomed(h) == 0 && q.y < edge {
            // El borde de arriba quedó adentro: sin título, lo atiende la ventana.
            return match q.x {
                x if x < edge => HTTOPLEFT,
                x if x >= r.right - edge => HTTOPRIGHT,
                _ => HTTOP,
            };
        }
        FACE.with_borrow(|f| f.part([q.x, q.y]))
    }
}
impl Face {
    fn part(&self, [x, y]: [i32; 2]) -> u32 {
        let within = |[l, t, w, h]: &[i32; 4]| (*l..l + w).contains(&x) && (*t..t + h).contains(&y);
        if y >= self.head {
            return HTCLIENT;
        }
        let c = self.caption;
        for (i, code) in [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].into_iter().enumerate() {
            // Con el código de ampliar, Windows 11 ofrece sus mosaicos.
            if (c[i]..c[i + 1]).contains(&x) {
                return code;
            }
        }
        if self.spots.iter().any(within) {
            return HTCLIENT;
        }
        HTCAPTION
    }
}
fn button(code: WPARAM) -> bool {
    [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].contains(&(code as u32))
}
/// Los botones de arriba los dibuja VEIL pero Windows los cuenta como del marco: llegan con otros
/// mensajes. `Err` es para Windows.
pub fn plain(msg: &MSG) -> Result<MSG, bool> {
    let over = button(msg.wParam);
    let (message, w) = match msg.message {
        WM_NCMOUSEMOVE if over => (WM_MOUSEMOVE, 0),
        // Sobre la franja no hay nada señalado.
        WM_NCMOUSEMOVE | WM_NCMOUSELEAVE => (WM_MOUSELEAVE, 0),
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if over => (WM_LBUTTONDOWN, 1),
        WM_NCLBUTTONUP if over => (WM_LBUTTONUP, 0),
        WM_KEYFIRST..=WM_KEYLAST | WM_MOUSEFIRST..=WM_MOUSELAST | WM_MOUSELEAVE => return Ok(*msg),
        WM_APP.. => return Ok(*msg),
        _ => return Err(false),
    };
    Ok(MSG {
        message,
        wParam: w,
        ..*msg
    })
}
/// El puntero que pasa por el marco: se atiende y además sigue su camino.
pub fn passing(message: u32) -> bool {
    [WM_NCMOUSEMOVE, WM_NCMOUSELEAVE].contains(&message)
}
/// Pide el aviso de salida, esté el puntero adentro o sobre los botones de arriba.
pub fn track(h: HWND, p: POINT) {
    let edge = test(h, p) != HTCLIENT;
    let mut tr = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE | if edge { TME_NONCLIENT } else { 0 },
        hwndTrack: h,
        dwHoverTime: 0,
    };
    unsafe {
        TrackMouseEvent(&mut tr);
    }
}
unsafe fn draw(h: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(h, &mut ps);
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    FACE.with_borrow(|f| {
        let [w, tall] = f.size;
        if f.dc != 0 {
            BitBlt(dc, 0, 0, w, tall, f.dc as HDC, 0, 0, SRCCOPY);
        }
        // Lo que todavía no se dibujó de este tamaño, con el color de fondo.
        let c = f.fill;
        let brush = CreateSolidBrush((c & 0xff) << 16 | c & 0xff00 | (c >> 16) & 0xff);
        for rest in [
            RECT {
                left: w.min(r.right),
                ..r
            },
            RECT {
                top: tall.min(r.bottom),
                ..r
            },
        ] {
            FillRect(dc, &rest, brush);
        }
        DeleteObject(brush);
    });
    EndPaint(h, &ps);
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        uia::MESSAGE => {
            if let Some(r) = uia::answer(h as isize, w, l) {
                return r;
            }
        }
        WM_DESTROY => uia::gone_window(h as isize),
        WM_NCCALCSIZE if w != 0 => {
            let p = l as *mut NCCALCSIZE_PARAMS;
            let top = (*p).rgrc[0].top;
            let r = DefWindowProcW(h, msg, w, l);
            if r == 0 {
                // Sin título. Ampliada, Windows la pasa de la pantalla y hay que volver a entrar.
                (*p).rgrc[0].top = top + if IsZoomed(h) != 0 { thick(h) } else { 0 }
            }
            return r;
        }
        WM_NCHITTEST => {
            let p = POINT {
                x: l as u16 as i16 as i32,
                y: (l >> 16) as u16 as i16 as i32,
            };
            return test(h, p) as LRESULT;
        }
        // Con −1 no dibuja el título viejo encima.
        WM_NCACTIVATE => return DefWindowProcW(h, msg, w, -1),
        WM_ACTIVATE => {
            PostMessageW(h, TURNED, 0, 0);
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            draw(h);
            return 0;
        }
        WM_SETCURSOR if (l & 0xffff) as u32 == HTCLIENT => {
            let mut p = crate::cursor();
            ScreenToClient(h, &mut p);
            let over = FACE.with_borrow(|f| {
                f.hits
                    .iter()
                    .any(|[x, y, w, h]| (*x..x + w).contains(&p.x) && (*y..y + h).contains(&p.y))
            });
            let shape = if crate::picker::covers(h) {
                IDC_CROSS
            } else if over {
                IDC_HAND
            } else {
                IDC_ARROW
            };
            SetCursor(LoadCursorW(null_mut(), shape));
            return 1;
        }
        WM_GETMINMAXINFO => {
            let least = FACE.with_borrow(|f| f.least);
            let m = l as *mut MINMAXINFO;
            if least[0] > 0 {
                (*m).ptMinTrackSize = POINT {
                    x: least[0],
                    y: least[1],
                }
            }
            return 0;
        }
        WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => BUSY.set(true),
        WM_EXITSIZEMOVE | WM_EXITMENULOOP => {
            BUSY.set(false);
            PostMessageW(h, SIZED, 0, 0);
        }
        WM_SIZE => {
            if with(Ui::window_sized).is_none() {
                PostMessageW(h, SIZED, 0, 0);
            }
            return 0;
        }
        WM_DPICHANGED => {
            let r = *(l as *const RECT);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return 0;
        }
        // Alt solo no abre ningún menú; Alt y espacio, el de la ventana.
        WM_SYSCOMMAND if w & 0xfff0 == SC_KEYMENU as usize && l != 0x20 => return 0,
        WM_CAPTURECHANGED => {
            PostMessageW(h, WM_APP + 3, 0, 0);
        }
        WM_CLOSE => {
            PostMessageW(h, CLOSED, 0, 0);
            return 0;
        }
        _ if meanwhile(h, msg, w, l) => return 0,
        _ => {}
    }
    DefWindowProcW(h, msg, w, l)
}
/// La ventana, escondida hasta que se la pida.
pub fn window() -> HWND {
    unsafe {
        let own = GetModuleHandleW(null());
        let name = wide(CLASS);
        let icon = |side| LoadImageW(own, 1 as _, IMAGE_ICON, side, side, LR_SHARED);
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: own,
            lpszClassName: name.as_ptr(),
            hIcon: icon(GetSystemMetrics(SM_CXICON)),
            ..Default::default()
        };
        RegisterClassW(&class);
        let h = CreateWindowExW(
            WS_EX_APPWINDOW,
            name.as_ptr(),
            wide(&title()).as_ptr(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            900,
            700,
            null_mut(),
            null_mut(),
            own,
            null(),
        );
        assert!(!h.is_null());
        for (kind, side) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let image = icon(GetSystemMetrics(side));
            SendMessageW(h, WM_SETICON, kind as usize, image as isize);
        }
        h
    }
}
fn title() -> String {
    let name = tr!("VEIL · Personalización");
    if paths::isolated() {
        format!("{name} · prueba")
    } else {
        name.into()
    }
}
/// Dónde quedó, para la próxima vez. Son las coordenadas que da y recibe Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    maximized: bool,
}
fn file() -> std::path::PathBuf {
    paths::root().join("ventana.toml")
}
/// El lugar libre de una pantalla en esas coordenadas: Windows las cuenta desde su esquina, así que
/// no son las de la pantalla si una barra ocupa arriba o a la izquierda.
fn home(free: RECT, bounds: RECT) -> RECT {
    let (x, y) = (free.left - bounds.left, free.top - bounds.top);
    RECT {
        left: free.left - x,
        top: free.top - y,
        right: free.right - x,
        bottom: free.bottom - y,
    }
}
impl Place {
    fn read() -> Option<Self> {
        let text = std::fs::read_to_string(file()).ok()?;
        toml::from_str(&text).ok()
    }
    fn rect(self) -> RECT {
        RECT {
            left: self.x,
            top: self.y,
            right: self.x + self.width,
            bottom: self.y + self.height,
        }
    }
    /// Sirve si de la franja de arriba queda bastante a la vista para agarrarla.
    fn fits(self, screens: &[RECT]) -> bool {
        let head = [self.x, self.y, self.width, 32];
        self.width > 200
            && self.height > 200
            && screens.iter().any(|s| {
                let wide = (head[0] + head[2]).min(s.right) - head[0].max(s.left);
                wide >= 160 && head[1] >= s.top - 16 && head[1] + head[3] <= s.bottom
            })
    }
}
/// El panel que no es el de ahora, con todo lo suyo.
pub struct Away {
    popup: HWND,
    card: Canvas,
    pos: POINT,
    scale: f32,
    from: [i32; 2],
    enter: Presence,
    screen: Option<isize>,
    anchor: i32,
    told: Option<(String, usize)>,
    face: crate::panel::Face,
}
impl Away {
    pub fn new(popup: HWND) -> Self {
        Self {
            popup,
            card: Canvas::new(1, 1),
            pos: POINT::default(),
            scale: 1.,
            from: [0; 2],
            enter: Presence::new(true),
            screen: None,
            anchor: 0,
            told: None,
            face: Default::default(),
        }
    }
    pub fn page(&self) -> Page {
        self.face.page()
    }
    pub fn screen(&self) -> Option<isize> {
        self.screen
    }
    pub fn card(&self) -> &Canvas {
        &self.card
    }
}
impl Ui {
    /// Pasa a la ventana de Personalización o al panel que sale de la barra. Todo lo que dice
    /// «panel» se refiere desde acá a ese.
    pub fn swap_to(&mut self, window: bool) {
        if self.framed != window {
            self.framed = window;
            let a = &mut self.away;
            std::mem::swap(&mut self.popup, &mut a.popup);
            std::mem::swap(&mut self.card, &mut a.card);
            std::mem::swap(&mut self.pos, &mut a.pos);
            std::mem::swap(&mut self.panel_scale, &mut a.scale);
            std::mem::swap(&mut self.panel_from, &mut a.from);
            std::mem::swap(&mut self.panel_in, &mut a.enter);
            std::mem::swap(&mut self.panel_screen, &mut a.screen);
            std::mem::swap(&mut self.panel_anchor, &mut a.anchor);
            std::mem::swap(&mut self.told, &mut a.told);
            self.panel.trade(&mut a.face)
        }
        if window {
            self.pos = POINT::default();
            unsafe {
                ClientToScreen(self.window, &mut self.pos);
            }
        }
    }
    /// Hace algo en uno de los dos y vuelve al que estaba.
    pub fn on<T>(&mut self, window: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.framed;
        self.swap_to(window);
        let out = f(self);
        self.swap_to(was);
        out
    }
    /// La ventana está a la vista. Minimizada no cuenta.
    pub fn window_on(&self) -> bool {
        unsafe { IsWindowVisible(self.window) != 0 && IsIconic(self.window) == 0 }
    }
    /// Está abierta, aunque sea minimizada.
    pub fn window_up(&self) -> bool {
        unsafe { IsWindowVisible(self.window) != 0 }
    }
    pub fn float_on(&self) -> bool {
        unsafe { IsWindowVisible(self.float) != 0 }
    }
    /// Hay un panel o una vista por encima de todo, que se cierra al tocar afuera.
    pub fn floating(&self) -> bool {
        self.view_on() || self.float_on()
    }
    pub fn page_at(&self, window: bool) -> Page {
        if self.framed == window {
            self.panel.page
        } else {
            self.away.page()
        }
    }
    /// A cuál se refiere lo que no viene de ninguno: un reloj, un atajo, algo que terminó.
    pub fn resting(&self) -> bool {
        if unsafe { GetCapture() } == self.window {
            return true;
        }
        !self.floating() && self.window_on()
    }
    /// Hace algo en cada uno de los que están a la vista.
    pub fn each(&mut self, mut f: impl FnMut(&mut Self)) {
        for window in [true, false] {
            let on = if window {
                self.window_on()
            } else {
                self.float_on()
            };
            if on {
                self.on(window, &mut f)
            }
        }
    }
    /// Lo que cambió en uno puede verse en el otro: se dibuja enseguida, y una sola vez.
    pub fn echo(&self) {
        let other = if self.framed {
            self.float_on()
        } else {
            self.floating() && self.window_on()
        };
        if other {
            unsafe {
                SetTimer(self.dock, ECHO, 40, None);
            }
        }
    }
    pub fn echoed(&mut self) {
        unsafe {
            KillTimer(self.dock, ECHO);
        }
        let other = !self.framed;
        let on = if other {
            self.window_on()
        } else {
            self.float_on()
        };
        if on {
            self.on(other, Self::paint_panel)
        }
    }
    fn window_screen(&self) -> Display {
        let id = unsafe { MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST) } as isize;
        let found = displays().into_iter().find(|d| d.id == id);
        found.unwrap_or_else(|| display(self.c.monitor))
    }
    /// Pantalla en la que está y el medio de la ventana.
    pub fn window_spot(&self) -> (isize, i32) {
        let mut r = RECT::default();
        unsafe {
            GetWindowRect(self.window, &mut r);
        }
        (self.window_screen().id, (r.left + r.right) / 2)
    }
    /// El tamaño de una unidad en la pantalla de la ventana.
    fn window_unit(&self, d: &Display) -> f32 {
        d.scale * self.c.panel_scale * self.c.text()
    }
    /// Acomoda Personalización al lugar que le da su ventana. Sin ventana, al de fábrica.
    pub fn window_layout(&mut self) {
        let d = if self.framed {
            self.window_screen()
        } else {
            display(self.c.monitor)
        };
        let unit = self.window_unit(&d);
        let mut r = RECT::default();
        if self.framed {
            unsafe {
                GetClientRect(self.window, &mut r);
            }
        }
        let size = match self.room {
            Some(size) => size.map(|v| (v as f32 * unit) as i32),
            None if r.right > 0 => [r.right, r.bottom],
            None => Panel::natural(d.work, unit),
        };
        let size = size.map(|v| v.max(64));
        let scale = self.panel.span(size, unit);
        if [self.card.w, self.card.h] != size {
            // El que se suelta puede ser el que la ventana está mostrando.
            FACE.with_borrow_mut(|f| f.dc = 0);
            self.card = Canvas::new(size[0], size[1])
        }
        self.card.scale(scale);
        self.panel_scale = scale;
        self.panel.zoomed = self.framed && unsafe { IsZoomed(self.window) } != 0;
        let [w, h] = Panel::least().map(|v| (v as f32 * unit * LEAST) as i32);
        let edge = thick(self.window);
        let work = [d.work.right - d.work.left, d.work.bottom - d.work.top];
        FACE.with_borrow_mut(|f| {
            f.least = [
                (w + 2 * edge).min(work[0] * 9 / 10),
                (h + edge).min(work[1] * 9 / 10),
            ]
        })
    }
    /// Lleva lo dibujado a la ventana y le cuenta dónde está cada cosa.
    pub fn present_window(&self) {
        let k = self.panel_scale;
        let px = |v: i32| (v as f32 * k).round() as i32;
        let head = crate::panel::HEAD;
        let (spots, hits) = self.panel.spots();
        let real = |list: Vec<[i32; 4]>| list.into_iter().map(|r| r.map(px)).collect();
        FACE.with_borrow_mut(|f| {
            *f = Face {
                dc: self.card.dc() as isize,
                size: [self.card.w, self.card.h],
                fill: self.t.panel,
                head: px(head),
                caption: self.panel.buttons().map(px),
                spots: real(spots),
                hits: real(hits),
                least: f.least,
            }
        });
        unsafe {
            InvalidateRect(self.window, null(), 0);
            UpdateWindow(self.window);
        }
    }
    /// El borde y los mosaicos de Windows, claros u oscuros como el tema.
    pub fn dress_window(&self) {
        let dark = i32::from(self.t.dark());
        unsafe {
            DwmSetWindowAttribute(self.window, 20, (&dark as *const i32).cast(), 4);
            SetWindowTextW(self.window, wide(&title()).as_ptr());
        }
    }
    /// Cambió de medida: mientras se la estira, las miniaturas esperan.
    pub fn window_sized(&mut self) {
        if !self.window_on() {
            return;
        }
        self.on(true, |ui| {
            ui.panel.pulled = BUSY.get();
            ui.card_layout();
            ui.paint_panel();
        });
        if !BUSY.get() {
            self.keep_place()
        }
    }
    /// Anota dónde quedó, si cambió.
    fn keep_place(&mut self) {
        let mut p = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if unsafe { GetWindowPlacement(self.window, &mut p) } == 0 {
            return;
        }
        let r = p.rcNormalPosition;
        let now = Place {
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
            maximized: p.showCmd == SW_SHOWMAXIMIZED as u32
                || p.showCmd == SW_SHOWMINIMIZED as u32 && p.flags & WPF_RESTORETOMAXIMIZED != 0,
        };
        if self.place.replace(now) != Some(now) {
            if let Ok(text) = toml::to_string(&now) {
                let _ = std::fs::write(file(), text);
            }
        }
    }
    /// La pone donde estaba la última vez o, si no se puede, en el medio de la pantalla pedida.
    /// Devuelve si estaba ampliada.
    fn put_window(&mut self, screen: Option<isize>) -> bool {
        let all = displays();
        let homes: Vec<RECT> = all.iter().map(|d| home(d.free, d.bounds)).collect();
        self.place = self.place.or_else(Place::read);
        let old = self.place.filter(|p| p.fits(&homes));
        let d = screen.and_then(|id| all.into_iter().find(|d| d.id == id));
        let d = d.unwrap_or_else(|| display(self.c.monitor));
        if let Some(old) = old {
            let p = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                showCmd: SW_HIDE as u32,
                rcNormalPosition: old.rect(),
                ..Default::default()
            };
            unsafe {
                SetWindowPlacement(self.window, &p);
            }
            return old.maximized;
        }
        let a = d.work;
        let (w, h) = (a.right - a.left, a.bottom - a.top);
        let put = |x, y, size: [i32; 2], flags| unsafe {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE | flags;
            SetWindowPos(self.window, null_mut(), x, y, size[0], size[1], flags);
        };
        // Primero a esa pantalla: el borde mide según su escala.
        put(a.left + 40, a.top + 40, [0; 2], SWP_NOSIZE);
        let edge = thick(self.window);
        let own = Panel::natural(a, self.window_unit(&d));
        let size = [own[0] + 2 * edge, own[1] + edge];
        let (x, y) = ((w - size[0]) / 2, (h - size[1]) / 2);
        put(a.left + x, a.top + y, size, 0);
        false
    }
    /// Abre Personalización o la trae adelante, en la página pedida.
    pub fn open_window(&mut self, page: Page) {
        let asked = if self.framed { None } else { self.panel_screen };
        self.swap_to(true);
        let fresh = unsafe { IsWindowVisible(self.window) } == 0;
        self.end_slide(false);
        self.untry(true);
        self.leave_walls();
        self.commit_text();
        self.hide_hint();
        self.peek.hide();
        self.hover(None);
        self.leave_page(Some(page));
        self.panel.open(page);
        if page == Page::Settings {
            self.fill_settings();
            if self.panel.section == crate::panel::section::ADVANCED {
                self.compat_seen()
            }
        } else {
            self.enter_walls()
        }
        self.panel.undo = self.history.can();
        self.sync_music();
        self.enter_page(page);
        if page == Page::Settings && !self.invalid {
            self.panel.status = crate::config::warning()
        }
        if self.invalid {
            self.panel.status = tr!("Configuración inválida").into()
        }
        if fresh {
            self.dress_window()
        }
        let zoomed = fresh && self.put_window(asked);
        if unsafe { IsIconic(self.window) } != 0 {
            unsafe {
                ShowWindow(self.window, SW_RESTORE);
            }
        }
        // Se dibuja antes de mostrarla: así no aparece vacía.
        self.swap_to(true);
        self.card_layout();
        self.paint_panel();
        if fresh {
            unsafe {
                let way = if zoomed {
                    SW_SHOWMAXIMIZED
                } else {
                    SW_SHOWNOACTIVATE
                };
                ShowWindow(self.window, way);
            }
            self.window_sized()
        }
        unsafe {
            SetForegroundWindow(self.window);
            SetFocus(self.window);
        }
        if self.floating() && !self.stays() {
            self.dismiss(false)
        } else if !self.floating() {
            self.on(false, |ui| ui.panel_screen = None)
        }
        uia::touch(uia::PANEL);
        self.mind_light()
    }
    /// Cerrarla suelta todo lo que ocupaba. Nadie más la cierra.
    pub fn shut_window(&mut self) {
        self.swap_to(true);
        self.end_slide(false);
        self.untry(true);
        self.leave_walls();
        self.leave_page(None);
        self.commit_text();
        self.hide_hint();
        if unsafe { IsWindowVisible(self.window) } != 0 {
            self.keep_place()
        }
        self.panel.recording = None;
        self.panel.samples.clear();
        visible(self.window, false);
        // Un ejemplo de voz se escucha desde acá.
        self.voice_left();
        FACE.with_borrow_mut(|f| f.dc = 0);
        self.card = Canvas::new(1, 1);
        uia::touch(uia::PANEL);
        self.swap_to(self.resting())
    }
    pub fn window_do(&mut self, what: Do) {
        if what == Do::Close {
            return self.shut_window();
        }
        unsafe {
            let zoomed = IsZoomed(self.window) != 0;
            let way = match what {
                Do::Minimize => SW_MINIMIZE,
                Do::Maximize if zoomed => SW_RESTORE,
                _ => SW_MAXIMIZE,
            };
            self.hide_hint();
            self.panel.over = None;
            ShowWindow(self.window, way);
        }
    }
    /// La usan o pasaron a otra. Devuelve el teclado a lo que se estaba escribiendo.
    pub fn window_turned(&mut self) {
        let away = crate::active() != self.window as isize;
        if self.panel.dim != away && self.window_on() {
            self.panel.dim = away;
            self.paint_panel()
        }
    }
    /// El mismo botón que la abre la minimiza cuando ya es la que se está usando.
    pub fn toggle_window(&mut self, page: Page) {
        let front = self.window_on() && crate::active() == self.window as isize;
        if front && self.page_at(true) == page {
            self.window_do(Do::Minimize)
        } else {
            self.open(page)
        }
    }
    /// Va a una página de Personalización si no está ahí, y desde acá «panel» es la ventana.
    pub fn settle_on(&mut self, page: Page) {
        if self.on_page(page) && self.window_on() {
            self.swap_to(true)
        } else {
            self.open(page)
        }
    }
    /// Lo que quedó por encima del escritorio la aparta, y al terminar vuelve como estaba.
    pub fn set_aside(&mut self, aside: bool) {
        if aside {
            self.aside = self.window_on();
            if self.aside {
                unsafe {
                    ShowWindow(self.window, SW_SHOWMINNOACTIVE);
                }
            }
        } else if std::mem::take(&mut self.aside) && unsafe { IsIconic(self.window) } != 0 {
            unsafe {
                ShowWindow(self.window, SW_RESTORE);
            }
        }
    }
    /// Mientras se cambia cómo es el dock conviene verlo.
    pub fn window_shows_dock(&self) -> bool {
        use crate::panel::section;
        self.window_on()
            && crate::active() == self.window as isize
            && self.page_at(true) == Page::Settings
            && matches!(self.panel.section, section::DOCK | section::LOOK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_remembered_place_has_to_be_on_screen() {
        let screen = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let one = [screen(0, 0, 1920, 1040)];
        let at = |x, y| Place {
            x,
            y,
            width: 900,
            height: 700,
            maximized: false,
        };
        assert!(at(100, 100).fits(&one) && at(-700, 20).fits(&one));
        // Apagaron la pantalla en la que estaba, o quedó agarrable por nada.
        assert!(!at(2400, 100).fits(&one) && !at(-880, 20).fits(&one));
        assert!(!at(100, 1030).fits(&one) && !at(100, -300).fits(&one));
        assert!(at(2400, 100).fits(&[one[0], screen(1920, 0, 3840, 1040)]));
        assert!(!Place::default().fits(&one));
        // Con una barra arriba de 32, pegada a ella es la posición 0 y no la 32.
        let bar = home(screen(0, 32, 1920, 1080), screen(0, 0, 1920, 1080));
        assert_eq!((bar.top, bar.bottom), (0, 1048));
        assert!(at(100, 0).fits(&[bar]) && !at(100, 1040).fits(&[bar]));
        let side = home(screen(1984, 0, 3840, 1080), screen(1920, 0, 3840, 1080));
        assert_eq!((side.left, side.right), (1920, 3776));
        let text = toml::to_string(&at(100, 100)).unwrap();
        assert_eq!(toml::from_str::<Place>(&text).unwrap(), at(100, 100));
    }
    #[test]
    fn the_strip_moves_the_window_and_its_buttons_do_not() {
        let f = Face {
            head: 46,
            caption: [700, 746, 792, 838],
            spots: vec![[400, 8, 36, 34]],
            ..Default::default()
        };
        assert_eq!(f.part([200, 20]), HTCAPTION);
        assert_eq!(f.part([410, 20]), HTCLIENT);
        assert_eq!(f.part([200, 60]), HTCLIENT);
        let codes = [710, 750, 800].map(|x| f.part([x, 10]));
        assert_eq!(codes, [HTMINBUTTON, HTMAXBUTTON, HTCLOSE]);
    }
}
