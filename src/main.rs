#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod dock;
mod draw;
mod panel;
mod shell;
mod theme;
use dock::{Hit, Layout, Motion};
use draw::{Cache, Canvas};
use panel::{Action, Page, Panel};
use shell::{wide, Entry};
use std::{
    ptr::{null, null_mut},
    time::Instant,
};
use theme::{Config, Theme};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Com::CoInitializeEx, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy)]
struct Display {
    work: RECT,
    bounds: RECT,
    scale: f32,
}
fn displays() -> Vec<Display> {
    unsafe extern "system" fn add(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(h, &mut info) != 0 {
            let mut dpi = 96;
            let mut y = 96;
            GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dpi, &mut y);
            let monitor = Display {
                work: info.rcWork,
                bounds: info.rcMonitor,
                scale: dpi as f32 / 96.,
            };
            let list = &mut *(data as *mut Vec<Display>);
            if info.dwFlags & 1 != 0 {
                list.insert(0, monitor)
            } else {
                list.push(monitor)
            }
        }
        1
    }
    let mut list = Vec::<Display>::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(add),
            (&mut list as *mut Vec<Display>) as isize,
        );
    }
    if list.is_empty() {
        let mut work = RECT::default();
        unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        }
        list.push(Display {
            work,
            bounds: work,
            scale: 1.,
        });
    }
    list
}
fn display(index: usize) -> Display {
    let list = displays();
    *list.get(index).unwrap_or(&list[0])
}
fn cursor() -> POINT {
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p);
    }
    p
}
fn active() -> isize {
    unsafe { GetForegroundWindow() as isize }
}
fn window(title: &str, interactive: bool) -> HWND {
    unsafe {
        let flags = WS_EX_LAYERED
            | WS_EX_TOOLWINDOW
            | WS_EX_TOPMOST
            | if interactive { 0 } else { WS_EX_NOACTIVATE };
        let hwnd = CreateWindowExW(
            flags,
            wide("VeilNative").as_ptr(),
            wide(title).as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        hwnd
    }
}
fn visible(h: HWND, show: bool) {
    unsafe {
        if (IsWindowVisible(h) != 0) != show {
            ShowWindow(h, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}
fn pins(c: &Config, data: &[u8]) -> Vec<Entry> {
    let mut p = if c.sync_taskbar {
        shell::pins(data, &c.pinned)
    } else {
        c.pinned.iter().cloned().map(shell::shortcut).collect()
    };
    p.retain(|a| !c.hidden.contains(&a.path));
    p.sort_by_key(|a| {
        c.order
            .iter()
            .position(|s| *s == a.path)
            .unwrap_or(usize::MAX)
    });
    p
}
fn stamp(path: &str) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
struct Ui {
    dock: HWND,
    top: HWND,
    popup: HWND,
    c: Config,
    t: Theme,
    wall: String,
    modified: Option<std::time::SystemTime>,
    data: Vec<u8>,
    pins: Vec<Entry>,
    apps: Vec<Entry>,
    cache: Cache,
    m: Motion,
    l: Layout,
    canvas: Canvas,
    bar: Canvas,
    card: Canvas,
    panel: Panel,
    origin: POINT,
    pos: POINT,
    work: RECT,
    scale: f32,
    active: isize,
    clock: String,
    invalid: bool,
    hidden: bool,
    pressed: Option<Hit>,
    last: Instant,
    ticks: u32,
}
impl Ui {
    fn new(c: Config) -> Self {
        let Display { work, scale, .. } = display(c.monitor);
        let data = shell::favorites();
        let pins = pins(&c, &data);
        let apps = shell::running(&pins);
        let wall = draw::wallpaper();
        let t = Theme::new(&c, &wall);
        let modified = stamp(&wall);
        let l = Layout::new(&c, apps.len(), work.right - work.left - 12, scale);
        let canvas = Canvas::new(l.width, l.height);
        let bar = Canvas::new(work.right - work.left - 28, 38);
        let mut ui = Self {
            dock: window("VEIL", false),
            top: window("VEIL · Barra", false),
            popup: window("VEIL · Panel", true),
            c,
            t,
            wall,
            modified,
            data,
            pins,
            apps,
            cache: Cache::default(),
            m: Motion::default(),
            l,
            canvas,
            bar,
            card: Canvas::new(600, 580),
            panel: Panel::default(),
            origin: POINT::default(),
            pos: POINT::default(),
            work,
            scale,
            active: active(),
            clock: dock::time(),
            invalid: false,
            hidden: false,
            pressed: None,
            last: Instant::now(),
            ticks: 0,
        };
        ui.layout();
        ui
    }
    fn layout(&mut self) {
        let monitor = display(self.c.monitor);
        self.work = monitor.work;
        let a = self.work;
        self.scale = monitor.scale;
        self.l = Layout::new(&self.c, self.apps.len(), a.right - a.left - 12, self.scale);
        let l = &self.l;
        if (l.width, l.height) != (self.canvas.w, self.canvas.h) {
            self.canvas = Canvas::new(l.width, l.height)
        }
        if self.bar.w != a.right - a.left - 28 {
            self.bar = Canvas::new(a.right - a.left - 28, 38)
        }
        self.origin = POINT {
            x: (a.left + a.right - l.width) / 2,
            y: a.bottom - l.height - (self.c.margin as f32 * self.scale) as i32,
        };
        self.m.offset = self.m.offset.min(self.apps.len().saturating_sub(l.count));
        self.l.tick(&mut self.m, &self.c, 1.);
        self.pos = POINT {
            x: (a.left + a.right - 600) / 2,
            y: ((a.bottom + a.top - 580) / 2 - 24).max(a.top),
        };
    }
    fn render(&mut self) {
        self.l.paint(
            &self.canvas,
            &mut self.cache,
            &self.m,
            &self.apps,
            &self.c,
            &self.t,
            self.active,
            self.invalid,
        );
        self.canvas.display(self.dock, self.origin.x, self.origin.y);
    }
    fn topbar(&self) {
        if self.c.bar {
            panel::bar(&self.bar, &self.t, &self.apps, self.active);
            self.bar
                .display(self.top, self.work.left + 14, self.work.top + 6);
        }
    }
    fn opened(&self) -> bool {
        unsafe { IsWindowVisible(self.popup) != 0 }
    }
    fn panel(&mut self) {
        self.panel
            .paint(&self.card, &mut self.cache, &self.t, &self.c, &self.apps);
        self.card.display(self.popup, self.pos.x, self.pos.y);
    }
    fn open(&mut self, page: Page) {
        self.panel.open(page);
        if self.invalid {
            self.panel.status = "Configuración inválida: revisá config.toml".into()
        }
        self.panel();
        visible(self.popup, true);
        unsafe {
            SetForegroundWindow(self.popup);
            SetFocus(self.popup);
        }
        self.hover(None);
    }
    fn hover(&mut self, v: Option<f32>) {
        if self.m.hover != v {
            self.m.hover = v;
            self.last = Instant::now();
            unsafe {
                SetTimer(self.dock, 2, 12, None);
            }
        }
    }
    fn pointer(&self) -> (Hit, Option<f32>) {
        let p = cursor();
        self.l
            .hit(&self.m, p.x - self.origin.x, p.y - self.origin.y)
    }
    fn frame(&mut self) {
        let dt = self.last.elapsed().as_secs_f32().clamp(0.001, 0.05);
        self.last = Instant::now();
        if self.m.hover.is_some() {
            self.m.hover = self.pointer().1
        }
        let moving = self.l.tick(&mut self.m, &self.c, dt);
        self.render();
        if !moving {
            unsafe {
                KillTimer(self.dock, 2);
            }
        }
    }
    fn save(&mut self, c: Config) {
        if self.invalid || Config::load().as_ref() != Ok(&self.c) || c.save().is_err() {
            self.panel.status = "No se pudo guardar. Revisá config.toml.".into();
        } else {
            self.apply(c);
            self.panel.status = "Cambios guardados".into();
        }
        if self.opened() {
            self.panel()
        }
    }
    fn apply(&mut self, c: Config) {
        if self.c.wallpaper != c.wallpaper
            || self.c.dark != c.dark
            || self.c.style != c.style
            || self.c.seed != c.seed
        {
            self.t = Theme::new(&c, &self.wall);
        }
        self.c = c;
        self.pins = pins(&self.c, &self.data);
        self.apps = shell::running(&self.pins);
        self.m = Motion::default();
        self.layout();
        self.render();
        self.topbar();
        visible(self.top, self.c.bar);
    }
    fn set(&mut self, key: &str) {
        let mut c = self.c.clone();
        match key {
            "glass" | "material" | "minimal" => {
                c.style = key.into();
                c.radius = match key {
                    "glass" => 22,
                    "minimal" => 12,
                    _ => 40,
                };
                c.opacity = if key == "glass" { 0.87 } else { 0.98 };
            }
            "dark" => c.dark = !c.dark,
            "wall" => c.wallpaper = !c.wallpaper,
            "clock" => c.clock = !c.clock,
            "motion" => c.motion = !c.motion,
            "sync" => c.sync_taskbar = !c.sync_taskbar,
            "hide" => c.auto_hide = !c.auto_hide,
            "bar" => c.bar = !c.bar,
            "zoom" => c.zoom = if c.zoom > 1. { 1. } else { 1.7 },
            "monitor" => c.monitor = c.monitor.wrapping_add(1) % displays().len(),
            color if color.starts_with('#') => {
                c.seed = color.into();
                c.wallpaper = false
            }
            "smaller" => c.size = (c.size - 3).max(22),
            "larger" => c.size = (c.size + 3).min(72),
            "up" | "down" => {
                c.zoom = ((c.zoom * 10.).round() + if key == "up" { 1. } else { -1. })
                    .clamp(10., 23.)
                    / 10.
            }
            _ => return,
        }
        self.save(c);
    }
    fn action(&mut self, act: Action) {
        match act {
            Action::Page(i) => self.open(
                [
                    Page::Settings,
                    Page::Apps,
                    Page::Windows,
                    Page::Controls,
                    Page::Sidebar,
                ][i],
            ),
            Action::Set(key) => self.set(key),
            Action::Media(k) => unsafe {
                keybd_event(k, 0, 0, 0);
                keybd_event(k, 0, KEYEVENTF_KEYUP, 0);
            },
            Action::Exit => unsafe { PostQuitMessage(0) },
            a => {
                visible(self.popup, false);
                match a {
                    Action::Launch(path) => shell::launch(&path),
                    Action::Focus(id) => shell::focus(id, false),
                    Action::Edit => {
                        let _ = std::process::Command::new("notepad.exe")
                            .arg("config.toml")
                            .spawn();
                    }
                    _ => {}
                }
            }
        }
    }
    fn click(&mut self, hit: Hit, right: bool) {
        match hit {
            Hit::Logo => self.open(if right { Page::Apps } else { Page::Settings }),
            Hit::Clock => self.open(Page::Controls),
            Hit::App(i) => {
                let Some(app) = self.apps.get(i).cloned() else {
                    return;
                };
                if !right && app.windows.len() <= 1 {
                    if let Some((id, _)) = app.windows.first() {
                        shell::focus(*id, true)
                    } else {
                        shell::launch(&app.path)
                    }
                    return;
                }
                self.hover(None);
                let p = cursor();
                let cmd = unsafe {
                    let menu = CreatePopupMenu();
                    for (j, (_, title)) in app.windows.iter().enumerate() {
                        AppendMenuW(
                            menu,
                            MF_STRING,
                            j + 10,
                            wide(&title.replace('&', "&&")).as_ptr(),
                        );
                    }
                    if !app.windows.is_empty() {
                        AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    }
                    AppendMenuW(
                        menu,
                        MF_STRING,
                        1,
                        wide(&format!("Abrir · {}", app.name)).as_ptr(),
                    );
                    AppendMenuW(
                        menu,
                        MF_STRING,
                        2,
                        wide(if app.pinned {
                            "Desanclar de VEIL"
                        } else {
                            "Anclar en VEIL"
                        })
                        .as_ptr(),
                    );
                    AppendMenuW(
                        menu,
                        MF_STRING,
                        3,
                        wide("Restaurar orden y anclados de Windows").as_ptr(),
                    );
                    AppendMenuW(menu, MF_STRING, 4, wide("Ajustes de VEIL").as_ptr());
                    let cmd = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON,
                        p.x,
                        p.y,
                        0,
                        self.dock,
                        null(),
                    );
                    DestroyMenu(menu);
                    cmd
                };
                match cmd {
                    1 => shell::launch(&app.path),
                    2 | 3 => {
                        let mut c = self.c.clone();
                        if cmd == 3 {
                            c.order.clear();
                            c.hidden.clear();
                            c.sync_taskbar = true
                        } else if app.pinned {
                            c.pinned.retain(|s| *s != app.path);
                            c.hidden.push(app.path);
                        } else {
                            c.hidden.retain(|s| *s != app.path);
                            if !self.pins.iter().any(|a| a.key == app.key) {
                                c.pinned.push(app.path)
                            }
                        }
                        self.save(c);
                    }
                    4 => self.open(Page::Settings),
                    n if n >= 10 => shell::focus(app.windows[n as usize - 10].0, false),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn refresh(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        let mut dirty = false;
        let monitor = display(self.c.monitor);
        let a = monitor.work;
        if monitor.scale != self.scale
            || (a.left, a.top, a.right, a.bottom)
                != (
                    self.work.left,
                    self.work.top,
                    self.work.right,
                    self.work.bottom,
                )
        {
            self.layout();
            dirty = true;
        }
        if self.ticks.is_multiple_of(4) {
            let valid = Config::load();
            if valid.is_err() != self.invalid {
                self.invalid = valid.is_err();
                dirty = true
            }
            if let Ok(c) = valid {
                if c != self.c {
                    self.apply(c);
                    dirty = true
                }
            }
            let wall = draw::wallpaper();
            let modified = stamp(&wall);
            if self.wall != wall || self.modified != modified {
                self.wall = wall;
                self.modified = modified;
                self.t = Theme::new(&self.c, &self.wall);
                dirty = true;
            }
            if self.c.sync_taskbar {
                let data = shell::favorites();
                if data != self.data {
                    self.data = data;
                    self.pins = pins(&self.c, &self.data);
                    dirty = true
                }
            }
        }
        let fg = active();
        if self.opened() && fg != self.popup as isize && fg != 0 {
            visible(self.popup, false)
        }
        let now = dock::time();
        if now != self.clock {
            self.clock = now;
            dirty = true
        }
        if fg != self.active && !self.opened() {
            self.active = fg;
            dirty = true
        }
        let apps = shell::running(&self.pins);
        if self.apps != apps && self.pressed.is_none() {
            let resize = self.apps.len() != apps.len();
            self.apps = apps;
            if resize {
                self.layout()
            }
            dirty = true
        }
        let mut r = RECT::default();
        let (full, max) = unsafe {
            let h = fg as HWND;
            let ok = GetWindowRect(h, &mut r) != 0
                && self
                    .apps
                    .iter()
                    .any(|a| a.windows.iter().any(|win| win.0 == fg));
            let b = monitor.bounds;
            (
                ok && (r.left, r.top, r.right, r.bottom) == (b.left, b.top, b.right, b.bottom),
                ok && IsZoomed(h) != 0
                    && r.left < self.work.right
                    && r.right > self.work.left
                    && r.top < self.work.bottom
                    && r.bottom > self.work.top,
            )
        };
        let p = cursor();
        let reveal = p.y >= self.work.bottom - if self.hidden { 6 } else { self.l.size + 60 }
            && p.y < self.work.bottom
            && p.x >= self.work.left
            && p.x < self.work.right;
        let hide = full || (self.c.auto_hide && max && !reveal && !self.opened());
        if self.hidden != hide {
            self.hidden = hide;
            visible(self.dock, !hide);
            dirty = true
        }
        visible(self.top, self.c.bar && !full);
        if dirty {
            self.render()
        }
        if dirty || self.ticks.is_multiple_of(4) {
            self.topbar();
            if self.opened() {
                self.panel()
            }
        }
    }
    fn handle(&mut self, msg: &MSG) -> bool {
        let p = cursor();
        let panel = msg.hwnd == self.popup;
        match msg.message {
            WM_TIMER if msg.wParam == 2 => self.frame(),
            WM_TIMER if msg.wParam == 1 => self.refresh(),
            WM_MOUSEMOVE if msg.hwnd == self.dock => {
                unsafe {
                    let mut tr = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.dock,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tr);
                }
                self.hover(self.pointer().1);
            }
            0x02a3 if msg.hwnd == self.dock => self.hover(None),
            WM_LBUTTONDOWN if msg.hwnd == self.dock => {
                self.pressed = Some(self.pointer().0);
                unsafe {
                    SetCapture(self.dock);
                }
            }
            WM_LBUTTONUP if msg.hwnd == self.dock => {
                unsafe {
                    ReleaseCapture();
                }
                let over = self.pointer().0;
                if let Some(from) = self.pressed.take() {
                    if from == over {
                        self.click(over, false)
                    } else if let (Hit::App(i), Hit::App(j)) = (from, over) {
                        if i < self.pins.len() && j < self.pins.len() {
                            let mut c = self.c.clone();
                            c.order = self.pins.iter().map(|e| e.path.clone()).collect();
                            let path = c.order.remove(i);
                            c.order.insert(j, path);
                            self.save(c);
                        }
                    }
                }
            }
            WM_RBUTTONUP if msg.hwnd == self.dock => self.click(self.pointer().0, true),
            WM_LBUTTONUP if msg.hwnd == self.top => {
                let x = p.x - self.work.left - 14;
                self.open(if x < 145 {
                    Page::Apps
                } else if x > self.bar.w - 370 {
                    Page::Controls
                } else {
                    Page::Windows
                });
            }
            WM_LBUTTONUP if panel => {
                if let Some(a) = self.panel.hit(p.x - self.pos.x, p.y - self.pos.y) {
                    self.action(a)
                }
            }
            WM_MOUSEWHEEL => {
                let d = if ((msg.wParam >> 16) as i16) > 0 {
                    -1
                } else {
                    1
                };
                if panel {
                    self.panel.scroll(d);
                    self.panel()
                } else {
                    self.m.offset = (self.m.offset as i32 + d)
                        .clamp(0, self.apps.len().saturating_sub(self.l.count) as i32)
                        as usize;
                    self.render();
                }
            }
            WM_KEYDOWN if panel => match msg.wParam as u16 {
                VK_ESCAPE => self.action(Action::Close),
                VK_UP | VK_DOWN => {
                    self.panel
                        .scroll(if msg.wParam == VK_UP as usize { -1 } else { 1 });
                    self.panel()
                }
                VK_RETURN => {
                    if let Some(a) = self.panel.results.get(self.panel.selected).cloned() {
                        self.action(a)
                    }
                }
                _ => return false,
            },
            WM_CHAR if panel && matches!(self.panel.page, Page::Apps | Page::Windows) => {
                if let Some(ch) = char::from_u32(msg.wParam as u32) {
                    if ch == '\u{8}' {
                        self.panel.query.pop();
                    } else if !ch.is_control() {
                        self.panel.query.push(ch)
                    }
                    self.panel.selected = 0;
                    self.panel.offset = 0;
                    self.panel();
                }
            }
            WM_CLOSE => {
                if panel {
                    visible(self.popup, false)
                } else {
                    unsafe { PostQuitMessage(0) }
                }
            }
            _ => return false,
        }
        true
    }
    fn preview(&mut self) {
        self.m.hover = Some((self.l.count.saturating_sub(1) / 2) as f32);
        self.l.tick(&mut self.m, &self.c, 1.);
        self.render();
        self.canvas.save("rust.preview.png");
        self.panel();
        self.card.save("panel.preview.png");
        for page in [Page::Apps, Page::Windows, Page::Controls, Page::Sidebar] {
            self.panel.open(page);
            self.panel();
            assert_eq!(self.panel.hit(30, 65), Some(Action::Page(0)));
            if page == Page::Apps {
                self.panel.query = "veil-no-match-9a7b".into();
                self.panel();
                assert!(self.panel.results.is_empty());
            }
        }
        panel::bar(&self.bar, &self.t, &self.apps, self.active);
        let count = self
            .apps
            .iter()
            .filter(|a| self.cache.get(&a.path).is_some())
            .count();
        println!(
            "Anclados: {}, apps: {}, iconos: {}, visibles: {}",
            self.pins.len(),
            self.apps.len(),
            count,
            self.l.count
        );
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_CLOSE {
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0 {
            PostQuitMessage(0)
        } else {
            ShowWindow(h, SW_HIDE);
        }
        return 0;
    }
    DefWindowProcW(h, msg, w, l)
}
fn main() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let dir = if dir.parent().is_some_and(|p| p.ends_with("target")) {
                dir.parent().unwrap().parent().unwrap_or(dir)
            } else {
                dir
            };
            if std::env::set_current_dir(dir).is_err() {
                return;
            }
        }
    }
    let preview = std::env::args().any(|s| s == "--preview");
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if !preview {
            let lock = CreateMutexW(null(), 0, wide("Local\\Veil.Native.Dock").as_ptr());
            if lock.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
                return;
            }
        }
        CoInitializeEx(null(), 2);
        draw::init();
        let name = wide("VeilNative");
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: name.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            ..Default::default()
        };
        RegisterClassW(&class);
        if !preview {
            use std::io::Write;
            if let Ok(mut file) = std::fs::File::create_new("config.toml") {
                let _ = file.write_all(include_bytes!("../config.example.toml"));
            }
        }
        let loaded = if preview && !std::path::Path::new("config.toml").exists() {
            Config::parse(include_str!("../config.example.toml"))
        } else {
            Config::load()
        };
        let config = match loaded {
            Ok(c) => c,
            Err(e) => {
                MessageBoxW(
                    null_mut(),
                    wide(&e).as_ptr(),
                    wide("VEIL · config.toml").as_ptr(),
                    MB_ICONERROR,
                );
                return;
            }
        };
        let mut ui = Ui::new(config);
        if preview {
            ui.preview();
            return;
        }
        ui.render();
        ui.topbar();
        visible(ui.dock, true);
        ui.refresh();
        SetTimer(ui.dock, 1, 500, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !ui.handle(&msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
