#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod appbar;
mod bar;
#[cfg(debug_assertions)]
mod check;
mod dock;
mod drag;
mod draw;
mod hotkey;
mod monitor;
mod overview;
mod panel;
mod peek;
mod search;
mod shell;
mod system;
mod taskbar;
mod theme;
mod tray;
mod wifi;
use dock::{Hit, Layout, Motion};
use draw::{Cache, Canvas};
use overview::{Overview, Target};
use panel::{Action, Page, Panel};
use search::{Scope, SCOPES};
use shell::{wide, Entry, WindowId};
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
    id: isize,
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
                id: h as isize,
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
            id: 0,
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
fn window(title: &str, interactive: bool, layered: bool) -> HWND {
    unsafe {
        let flags = (if layered { WS_EX_LAYERED } else { 0 })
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
    guard: Option<taskbar::Guard>,
    sampler: Option<monitor::Sampler>,
    bounds: RECT,
    hint: HWND,
    hint_canvas: Canvas,
    hovering: Option<(HWND, Action, Instant)>,
    bar_pressed: Option<(HWND, Action)>,
    targets: bar::Targets,
    networks: Option<std::sync::mpsc::Receiver<wifi::Networks>>,
    panel_screen: Option<isize>,
    panel_anchor: i32,
    reservation: Option<appbar::Reservation>,
    extra: Vec<appbar::Extra>,
    drag: drag::Drag,
    peek: peek::Peek,
    shell_msg: u32,
    dock: HWND,
    top: HWND,
    popup: HWND,
    view: Overview,
    binding: hotkey::Binding,
    origin: Option<WindowId>,
    catalog: Option<std::sync::mpsc::Receiver<Vec<(String, String)>>>,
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
    tray: Option<tray::Session>,
    dock_origin: POINT,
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
        let apps = shell::running(&pins, c.group_windows);
        let wall = draw::wallpaper();
        let t = Theme::new(&c, &wall);
        let modified = stamp(&wall);
        let l = Layout::new(&c, apps.len(), work.right - work.left - 12, scale);
        let canvas = Canvas::new(l.width, l.height);
        let bar = Canvas::new(work.right - work.left, appbar::HEIGHT);
        let mut ui = Self {
            guard: None,
            sampler: None,
            bounds: work,
            hint: window("VEIL · Ayuda", false, true),
            hint_canvas: Canvas::new(1, 1),
            hovering: None,
            bar_pressed: None,
            targets: bar::Targets::default(),
            networks: None,
            panel_screen: None,
            panel_anchor: 0,
            reservation: None,
            extra: vec![],
            drag: drag::Drag::default(),
            peek: peek::Peek::new(),
            shell_msg: 0,
            dock: window("VEIL", false, true),
            top: window("VEIL · Barra", false, true),
            popup: window("VEIL · Panel", true, true),
            view: Overview::new(window("VEIL · Vista general", true, false)),
            binding: hotkey::Binding::default(),
            origin: None,
            catalog: None,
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
            tray: None,
            dock_origin: POINT::default(),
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
        self.peek.hide();
        let monitor = display(self.c.monitor);
        self.work = monitor.work;
        let a = self.work;
        self.scale = monitor.scale;
        self.l = Layout::new(&self.c, self.apps.len(), a.right - a.left - 12, self.scale);
        let l = &self.l;
        if (l.width, l.height) != (self.canvas.w, self.canvas.h) {
            self.canvas = Canvas::new(l.width, l.height)
        }
        if self.bar.w != a.right - a.left {
            self.bar = Canvas::new(a.right - a.left, appbar::HEIGHT)
        }
        self.dock_origin = POINT {
            x: match self.c.alignment.as_str() {
                "left" => a.left + 6,
                "right" => a.right - l.width - 6,
                _ => (a.left + a.right - l.width) / 2,
            },
            y: a.bottom - l.height - (self.c.margin as f32 * self.scale) as i32,
        };
        self.m.offset = self.m.offset.min(self.apps.len().saturating_sub(l.count));
        self.l.tick(&mut self.m, &self.c, 1.);
        self.card_layout();
    }
    fn card_layout(&mut self) {
        let (w, h) = self.panel.page.size();
        if (self.card.w, self.card.h) != (w, h) {
            self.card = Canvas::new(w, h)
        }
        let screen = self
            .panel_screen
            .and_then(|id| displays().into_iter().find(|d| d.id == id));
        let a = screen.map_or(self.work, |d| d.work);
        self.pos = if screen.is_some() {
            POINT {
                x: (self.panel_anchor - w / 2).clamp(a.left + 8, (a.right - w - 8).max(a.left + 8)),
                y: a.top
                    + 8
                    + if self.c.reserve_bar {
                        0
                    } else {
                        appbar::HEIGHT
                    },
            }
        } else if self.panel.page == Page::Calendar {
            POINT {
                x: (cursor().x - w / 2).clamp(a.left, (a.right - w).max(a.left)),
                y: (self.dock_origin.y - h + 26).max(a.top),
            }
        } else {
            POINT {
                x: (a.right + a.left - w) / 2,
                y: ((a.bottom + a.top - h) / 2).max(a.top),
            }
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
        self.canvas
            .display(self.dock, self.dock_origin.x, self.dock_origin.y);
    }
    fn topbar(&mut self) {
        if self.c.bar {
            self.targets = bar::paint(
                &self.bar,
                &self.t,
                &self.apps,
                self.active,
                &self.panel.system,
                self.c.seconds,
                &mut self.cache,
            );
            self.bar.display(
                self.top,
                self.work.left,
                self.reservation
                    .as_ref()
                    .map_or(self.work.top, appbar::Reservation::top),
            );
            for extra in &mut self.extra {
                let monitor = extra.display;
                let local = self
                    .apps
                    .iter()
                    .flat_map(|a| &a.windows)
                    .any(|w| w.id.hwnd == self.active && w.monitor == monitor.id);
                extra.targets = bar::paint(
                    &extra.canvas,
                    &self.t,
                    &self.apps,
                    if local { self.active } else { 0 },
                    &self.panel.system,
                    self.c.seconds,
                    &mut self.cache,
                );
                extra.canvas.display(
                    extra.hwnd,
                    monitor.work.left,
                    extra
                        .slot
                        .as_ref()
                        .map_or(monitor.work.top, appbar::Reservation::top),
                );
            }
        }
    }
    fn update_bars(&mut self, monitor: Display) -> bool {
        let mut change = appbar::changed();
        change.0 |= self.ticks.is_multiple_of(8);
        let reserve = self.c.bar && self.c.reserve_bar;
        appbar::update(&mut self.reservation, self.top, monitor, reserve, change);
        if !self.c.bar || !self.c.all_displays {
            self.extra.clear();
            return change.0 || change.1;
        }
        let screens = displays();
        self.extra.retain(|e| {
            screens
                .iter()
                .any(|d| d.id == e.display.id && d.id != monitor.id)
        });
        for d in screens.into_iter().filter(|d| d.id != monitor.id) {
            let width = (d.work.right - d.work.left).max(1);
            if !self.extra.iter().any(|e| e.display.id == d.id) {
                self.extra.push(appbar::Extra {
                    hwnd: window("VEIL · Pantalla", false, true),
                    canvas: Canvas::new(width, appbar::HEIGHT),
                    targets: bar::Targets::default(),
                    display: d,
                    slot: None,
                });
                change.0 = true;
            }
            let e = self
                .extra
                .iter_mut()
                .find(|e| e.display.id == d.id)
                .unwrap();
            if e.canvas.w != width {
                e.canvas = Canvas::new(width, appbar::HEIGHT);
                change.0 = true
            }
            e.display = d;
            appbar::update(&mut e.slot, e.hwnd, d, reserve, change);
            let mut r = RECT::default();
            let b = d.bounds;
            let full = unsafe { GetWindowRect(active() as HWND, &mut r) } != 0
                && (r.left, r.top, r.right, r.bottom) == (b.left, b.top, b.right, b.bottom)
                && self
                    .apps
                    .iter()
                    .any(|a| a.windows.iter().any(|w| w.id.hwnd == active()));
            let room = !reserve
                || e.slot
                    .as_ref()
                    .is_some_and(|s| s.top() + appbar::HEIGHT <= d.work.top);
            visible(e.hwnd, !full && room);
        }
        change.0 || change.1
    }
    fn bar_point(&self, h: HWND, x: i32, right: bool) -> Option<Action> {
        if h == self.top {
            return self.targets.hit(x - self.work.left, right);
        }
        self.extra
            .iter()
            .find(|e| e.hwnd == h)
            .and_then(|e| e.targets.hit(x - e.display.work.left, right))
    }
    fn opened(&self) -> bool {
        self.in_view() || unsafe { IsWindowVisible(self.popup) != 0 }
    }
    fn in_view(&self) -> bool {
        unsafe { IsWindowVisible(self.view.hwnd) != 0 }
    }
    fn bind(&mut self) {
        self.binding.update(self.dock, &self.c.overview_hotkey);
        self.panel.binding = self.binding.label();
    }
    fn load_links(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.catalog = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(search::catalog());
        });
    }
    fn place_view(&mut self) {
        let monitors = displays();
        let id = self.origin.map(WindowId::monitor);
        let screen = monitors
            .iter()
            .find(|d| Some(d.id) == id)
            .unwrap_or(&monitors[0]);
        self.view.layout(screen.work, screen.scale);
        self.view.search.monitors = monitors.iter().map(|d| d.id).collect();
    }
    fn draw_view(&mut self) {
        self.view
            .render(&mut self.cache, &self.t, self.c.live_previews);
    }
    fn dismiss(&mut self, restore: bool) {
        self.panel_screen = None;
        self.networks = None;
        self.panel.networks.clear();
        self.tray = None;
        self.panel.rows.clear();
        let origin = self.origin.take();
        let had_focus = [self.popup as isize, self.view.hwnd as isize].contains(&active());
        visible(self.popup, false);
        self.view.close();
        if restore && had_focus {
            if let Some(id) = origin {
                if active() != id.hwnd {
                    shell::focus(id, false);
                }
            }
        }
    }
    fn panel(&mut self) {
        if self.in_view() {
            self.view.search.rebuild(&self.apps, false);
            self.draw_view();
            return;
        }
        self.panel.paint(&self.card, &self.t, &self.c);
        self.card.display(self.popup, self.pos.x, self.pos.y);
    }
    fn open(&mut self, page: Page) {
        self.hide_hint();
        self.peek.hide();
        self.tray = (page == Page::Tray).then(tray::start);
        self.panel.rows.clear();
        let fg = active();
        if fg != self.popup as isize && fg != self.view.hwnd as isize {
            self.origin = WindowId::get(fg);
            self.active = fg;
        }
        self.hover(None);
        if matches!(page, Page::Overview | Page::Apps) {
            self.place_view();
            self.view.search.open(
                self.origin,
                &self.apps,
                if page == Page::Overview {
                    Scope::All
                } else {
                    Scope::Apps
                },
            );
            visible(self.view.hwnd, true);
            unsafe {
                SetForegroundWindow(self.view.hwnd);
                SetFocus(self.view.hwnd);
            }
            visible(self.popup, false);
            self.view.pending_focus = (active() != self.view.hwnd as isize).then(Instant::now);
            self.draw_view();
            return;
        }
        self.panel.open(page);
        self.card_layout();
        self.networks = None;
        if page == Page::Network {
            self.scan();
        }
        if self.invalid {
            self.panel.status = "Configuración inválida: revisá config.toml".into()
        }
        self.panel.paint(&self.card, &self.t, &self.c);
        self.card.display(self.popup, self.pos.x, self.pos.y);
        visible(self.popup, true);
        unsafe {
            SetForegroundWindow(self.popup);
            SetFocus(self.popup);
        }
        self.view.close();
    }
    fn scan(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.networks = Some(rx);
        self.panel.status = "Consultando redes…".into();
        std::thread::spawn(move || {
            let _ = tx.send(wifi::list());
        });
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
            .hit(&self.m, p.x - self.dock_origin.x, p.y - self.dock_origin.y)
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
        let switch = self.c.replace_taskbar != c.replace_taskbar;
        let rebind = self.c.overview_hotkey != c.overview_hotkey;
        if self.c.wallpaper != c.wallpaper
            || self.c.dark != c.dark
            || self.c.style != c.style
            || self.c.seed != c.seed
        {
            self.t = Theme::new(&c, &self.wall);
        }
        self.c = c;
        if switch {
            self.manage_taskbar();
        }
        self.sampler = Some(monitor::Sampler::new());
        if rebind {
            self.bind()
        }
        self.pins = pins(&self.c, &self.data);
        self.apps = shell::running(&self.pins, self.c.group_windows);
        self.m = Motion::default();
        self.layout();
        self.render();
        self.topbar();
        visible(
            self.top,
            self.c.bar && (!self.c.reserve_bar || self.reservation.is_some()),
        );
    }
    fn manage_taskbar(&mut self) {
        if self.c.replace_taskbar {
            self.guard = taskbar::Guard::start().ok();
            if self.guard.is_none() {
                self.restore_windows()
            }
        } else {
            self.guard = None
        }
    }
    fn restore_windows(&mut self) {
        self.guard = None;
        taskbar::restore();
        let unchanged = Config::load().as_ref() == Ok(&self.c);
        self.c.replace_taskbar = false;
        if unchanged {
            let _ = self.c.save();
        }
        self.panel.status = "Barra de Windows restaurada".into();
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
            "taskbar" => c.replace_taskbar = !c.replace_taskbar,
            "group" => c.group_windows = !c.group_windows,
            "touch" => c.touch = !c.touch,
            "seconds" => c.seconds = !c.seconds,
            "reserve" => c.reserve_bar = !c.reserve_bar,
            "displays" => c.all_displays = !c.all_displays,
            "widgets" => c.widgets = !c.widgets,
            "align" => {
                c.alignment = match c.alignment.as_str() {
                    "left" => "center",
                    "center" => "right",
                    _ => "left",
                }
                .into()
            }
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
            Action::System(system::Command::Quick) => self.open(Page::Controls),
            Action::Connect(i) => {
                if let Some(n) = self.panel.networks.get(i) {
                    self.panel.status = if wifi::connect(n).is_ok() {
                        "Conexión solicitada · actualizá para verificar".into()
                    } else {
                        "Windows no pudo conectar".into()
                    };
                    self.panel();
                }
            }
            Action::ShowTaskbar => {
                self.restore_windows();
                self.dismiss(false)
            }
            Action::System(command) => {
                self.dismiss(true);
                if !command.invoke() {
                    unsafe {
                        MessageBoxW(
                            self.dock,
                            wide("Soltá las teclas modificadoras y volvé a intentar.").as_ptr(),
                            wide("VEIL").as_ptr(),
                            MB_ICONWARNING,
                        );
                    }
                }
            }
            Action::Month(delta) => {
                self.panel.month = if delta == 0 {
                    0
                } else {
                    (self.panel.month + delta).clamp(-1200, 1200)
                };
                self.panel();
            }
            Action::Tray(index, menu) => {
                let session = self.tray.take();
                self.dismiss(false);
                if let Some(s) = session {
                    let _ = s.select.send((self.panel.revision, index, menu));
                }
            }
            Action::Scroll(delta) => {
                let (len, page) = if self.panel.page == Page::Network {
                    (self.panel.networks.len(), 5)
                } else {
                    (self.panel.rows.len(), 12)
                };
                self.panel.keyboard = None;
                self.panel.pressed = None;
                self.panel.offset = (self.panel.offset as i32 + delta)
                    .clamp(0, (len.saturating_sub(1) / page * page) as i32)
                    as usize;
                self.panel();
            }
            Action::Volume(delta) => {
                if system::adjust(delta).is_ok() {
                    self.panel.system = system::Status::read(self.active);
                    self.topbar();
                    if self.opened() {
                        self.panel()
                    }
                }
            }
            Action::Page(page) => self.open(page),
            Action::Set(key) => self.set(key),
            Action::Media(k) => unsafe {
                keybd_event(k, 0, 0, 0);
                keybd_event(k, 0, KEYEVENTF_KEYUP, 0);
            },
            Action::Exit => unsafe { PostQuitMessage(0) },
            Action::Close => self.dismiss(true),
            Action::Focus(id) if !id.valid() => {
                self.apps = shell::running(&self.pins, self.c.group_windows);
                self.layout();
                self.render();
                self.panel();
            }
            a => {
                self.dismiss(false);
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
        self.panel_screen = None;
        self.peek.hide();
        match hit {
            Hit::Logo => self.open(if right {
                Page::Overview
            } else {
                Page::Settings
            }),
            Hit::Clock => self.open(if right {
                Page::Controls
            } else {
                Page::Calendar
            }),
            Hit::App(i) => {
                let Some(app) = self.apps.get(i).cloned() else {
                    return;
                };
                let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
                let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
                if !right && shift {
                    shell::execute(&app.path, ctrl);
                    return;
                }
                if !right && (ctrl || app.windows.len() > 1) {
                    if let Some(id) = shell::cycle(&app.windows, active()) {
                        shell::focus(id, false);
                        return;
                    }
                }
                if !right && app.windows.len() <= 1 {
                    if let Some(win) = app.windows.first() {
                        shell::focus(win.id, true)
                    } else {
                        shell::launch(&app.path)
                    }
                    return;
                }
                self.hover(None);
                let p = cursor();
                let cmd = unsafe {
                    let menu = CreatePopupMenu();
                    for (j, win) in app.windows.iter().enumerate() {
                        AppendMenuW(
                            menu,
                            MF_STRING,
                            j + 10,
                            wide(&win.title.replace('&', "&&")).as_ptr(),
                        );
                    }
                    if !app.windows.is_empty() {
                        AppendMenuW(menu, MF_SEPARATOR, 0, null());
                        for (j, win) in app.windows.iter().enumerate() {
                            let sub = CreatePopupMenu();
                            let base = 10000 + j * 10;
                            for (id, label) in [
                                (5, "Minimizar"),
                                (6, "Maximizar"),
                                (7, "Restaurar"),
                                (8, "Cerrar ventana"),
                            ] {
                                AppendMenuW(sub, MF_STRING, base + id, wide(label).as_ptr());
                            }
                            AppendMenuW(
                                menu,
                                MF_POPUP,
                                sub as usize,
                                wide(&format!("Opciones · {}", win.title.replace('&', "&&")))
                                    .as_ptr(),
                            );
                        }
                        if app.windows.len() > 1 {
                            for (id, label) in [
                                (5, "Minimizar grupo"),
                                (6, "Maximizar grupo"),
                                (7, "Restaurar grupo"),
                                (8, "Cerrar todas…"),
                            ] {
                                AppendMenuW(menu, MF_STRING, id, wide(label).as_ptr());
                            }
                        }
                        AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    }
                    AppendMenuW(
                        menu,
                        MF_STRING,
                        9,
                        wide("Abrir como administrador…").as_ptr(),
                    );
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
                    5..=8 => {
                        if cmd != 8
                            || unsafe {
                                MessageBoxW(
                                    self.dock,
                                    wide(&format!(
                                        "¿Solicitar el cierre de {} ventanas de {}?",
                                        app.windows.len(),
                                        app.name
                                    ))
                                    .as_ptr(),
                                    wide("VEIL").as_ptr(),
                                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                                )
                            } == IDYES
                        {
                            for w in app.windows {
                                shell::control(w.id, cmd as usize)
                            }
                        }
                    }
                    9 => shell::execute(&app.path, true),
                    n if n >= 10000 => {
                        if let Some(w) = app.windows.get((n as usize - 10000) / 10) {
                            shell::control(w.id, n as usize % 10)
                        }
                    }
                    n if n >= 10 => {
                        if let Some(w) = app.windows.get(n as usize - 10) {
                            shell::focus(w.id, false)
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn refresh(&mut self) {
        self.drag_tick();
        self.ticks = self.ticks.wrapping_add(1);
        let mut dirty = false;
        if self.guard.as_mut().is_some_and(taskbar::Guard::ended) {
            self.restore_windows();
            dirty = true
        }
        if let Some(result) = self.networks.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.networks = None;
            self.panel.pressed = None;
            self.panel.keyboard = None;
            self.panel.status = match result {
                Ok(v) => {
                    let count = v.len();
                    self.panel.networks = v;
                    format!("{count} redes disponibles")
                }
                Err(5) => "Windows requiere permiso de ubicación para Wi-Fi".into(),
                Err(_) => "Wi-Fi no disponible".into(),
            };
            dirty = true;
        }
        if let Some((version, rows)) = self.tray.as_ref().and_then(|s| s.rows.try_recv().ok()) {
            self.panel.revision = version;
            self.panel.offset = self
                .panel
                .offset
                .min(rows.len().saturating_sub(1) / 12 * 12);
            self.panel.pressed = None;
            self.panel.rows = rows;
            self.panel.keyboard = None;
            dirty = true;
        }
        if let Some(links) = self.catalog.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.view.search.set_links(links);
            self.catalog = None;
            dirty = true;
        }
        let monitor = display(self.c.monitor);
        dirty |= self.update_bars(monitor);
        self.bounds = monitor.bounds;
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
            if self.in_view() {
                self.place_view()
            }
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
            if self.wall != wall
                || self.modified != modified
                || self.t.contrast != Theme::contrast()
            {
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
                    self.sampler = Some(monitor::Sampler::new());
                    dirty = true
                }
            }
        }
        let fg = active();
        if fg == self.view.hwnd as isize && self.view.pending_focus.take().is_some() {
            dirty = true
        }
        let waiting = self
            .view
            .pending_focus
            .is_some_and(|start| start.elapsed().as_secs() < 6)
            && self.origin.is_some_and(|id| id.hwnd == fg);
        if !waiting
            && self.opened()
            && fg != self.popup as isize
            && fg != self.view.hwnd as isize
            && fg != 0
        {
            self.dismiss(false)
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
        if let Some(worker) = &self.sampler {
            worker.sample(&self.pins, self.c.group_windows, self.active)
        }
        let before = self.m.attention.len();
        self.m.attention.retain(|id| id.hwnd != fg && id.valid());
        dirty |= before != self.m.attention.len();
        self.edge_tick();
        if dirty {
            self.render()
        }
        if dirty || self.c.seconds && self.ticks.is_multiple_of(2) {
            self.topbar();
            if self.opened() {
                self.panel()
            }
        }
    }
    fn fast_tick(&mut self) {
        self.show_hint();
        let fg = active();
        let changed = fg != self.active && !self.opened() && fg != 0;
        if changed {
            self.active = fg
        }
        let mut dirty = changed;
        if let Some((apps, status)) = self.sampler.as_ref().and_then(monitor::Sampler::take) {
            if self.panel.system != status {
                self.panel.system = status;
                if self.opened()
                    && matches!(
                        self.panel.page,
                        Page::Network | Page::Controls | Page::Sidebar
                    )
                {
                    self.panel()
                }
                if !dirty {
                    self.topbar()
                }
            }
            if self.apps != apps && self.pressed.is_none() {
                let resize = self.apps.len() != apps.len();
                self.apps = apps;
                if resize {
                    self.layout()
                }
                dirty = true;
                if self.in_view() {
                    self.panel()
                }
            }
        }
        self.edge_tick();
        if dirty {
            self.render();
            self.topbar()
        }
    }
    fn hide_hint(&mut self) {
        if self.hovering.take().is_some() {
            visible(self.hint, false)
        }
    }
    fn show_hint(&mut self) {
        let Some((h, a, since)) = &self.hovering else {
            return;
        };
        let p = cursor();
        if unsafe { WindowFromPoint(p) } != *h || self.bar_point(*h, p.x, false).as_ref() != Some(a)
        {
            self.hide_hint();
            return;
        }
        if since.elapsed().as_millis() < 320 || unsafe { IsWindowVisible(self.hint) } != 0 {
            return;
        }
        let label = match a {
            Action::Focus(id) => self
                .apps
                .iter()
                .flat_map(|app| &app.windows)
                .find(|w| w.id == *id)
                .map_or("", |w| w.title.as_str()),
            Action::Page(Page::Network) => "Red e Internet",
            Action::Media(177) => "Anterior",
            Action::Media(179) => "Reproducir o pausar",
            Action::Media(176) => "Siguiente",
            Action::Page(Page::Settings) => "Personalización",
            Action::Page(Page::System) => "Sistema y escritorios",
            Action::Page(Page::Tray) => "Bandeja",
            Action::Page(Page::Controls) => "Controles",
            Action::Page(Page::Overview) => "Vista general",
            Action::Page(Page::Calendar) => "Calendario",
            Action::System(system::Command::Start) => "Inicio",
            Action::System(system::Command::Language) => "Idioma del teclado",
            Action::Volume(_) => &self.panel.system.sound,
            _ => return,
        };
        let width = (label.chars().count() as i32 * 8 + 26).clamp(80, 420);
        self.hint_canvas = Canvas::new(width, 32);
        self.hint_canvas.clear();
        self.hint_canvas.rect(0, 0, width, 32, 12, self.t.bg);
        self.hint_canvas
            .text(label, [8, 0, width - 16, 32], 13, self.t.fg, false, true);
        let mut r = RECT::default();
        unsafe {
            GetWindowRect(*h, &mut r);
        }
        self.hint_canvas.display(
            self.hint,
            (p.x - width / 2).clamp(r.left, (r.right - width).max(r.left)),
            r.bottom + 5,
        );
        visible(self.hint, true);
    }
    fn edge_tick(&mut self) {
        let fg = active();
        let mut r = RECT::default();
        let (full, max) = unsafe {
            let h = fg as HWND;
            let ok = GetWindowRect(h, &mut r) != 0
                && self
                    .apps
                    .iter()
                    .any(|a| a.windows.iter().any(|win| win.id.hwnd == fg));
            let b = self.bounds;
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
        let edge = if self.guard.is_some() {
            self.bounds.bottom
        } else {
            self.work.bottom
        };
        let reveal = p.y
            >= self.work.bottom
                - if self.hidden {
                    7
                } else {
                    self.l.height + (self.c.margin as f32 * self.scale) as i32
                }
            && p.y < edge
            && p.x >= self.work.left
            && p.x < self.work.right;
        let hide = full
            || (self.c.auto_hide
                && max
                && !reveal
                && !self.opened()
                && !self.peek.shown()
                && self.pressed.is_none());
        if self.hidden != hide {
            self.hidden = hide;
            visible(self.dock, !hide);
            if !hide {
                self.render()
            }
        }
        let room = !self.c.reserve_bar
            || self
                .reservation
                .as_ref()
                .is_some_and(|s| s.top() + appbar::HEIGHT <= self.work.top);
        visible(self.top, self.c.bar && !full && room);
    }
    fn filter(&mut self, scope: Scope) {
        self.view.search.filter(scope, &self.apps);
        self.draw_view();
    }
    fn view_input(&mut self, msg: &MSG) -> bool {
        if msg.message == WM_PAINT {
            self.view.canvas.paint_window(self.view.hwnd);
            return true;
        }
        if !self.in_view() {
            return false;
        }
        match msg.message {
            WM_LBUTTONDOWN => {
                self.view.pressed = self.view.hit(msg.lParam);
                if self.view.pending_focus.take().is_some() {
                    self.draw_view()
                }
            }
            WM_LBUTTONUP => {
                let hit = self.view.hit(msg.lParam);
                if hit == self.view.pressed.take() {
                    match hit {
                        Some(Target::Filter(scope)) => self.filter(scope),
                        Some(Target::Run(a)) => self.action(a),
                        None => {}
                    }
                }
            }
            WM_MOUSEWHEEL => {
                let step = if self.view.search.grid() { 6 } else { 1 };
                self.view.search.step(if (msg.wParam >> 16) as i16 > 0 {
                    -step
                } else {
                    step
                });
                self.draw_view();
            }
            WM_KEYDOWN => {
                let key = msg.wParam as u16;
                match key {
                    VK_ESCAPE => self.dismiss(true),
                    VK_RETURN => {
                        if msg.lParam & (1 << 30) == 0 {
                            if let Some(action) = self.view.search.current() {
                                self.action(action)
                            }
                        }
                    }
                    VK_TAB => {
                        let i = SCOPES
                            .iter()
                            .position(|v| v.0 == self.view.search.scope)
                            .unwrap_or(0);
                        let add = if unsafe { GetKeyState(VK_SHIFT as i32) } < 0 {
                            SCOPES.len() - 1
                        } else {
                            1
                        };
                        self.filter(SCOPES[(i + add) % SCOPES.len()].0);
                    }
                    VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_PRIOR | VK_NEXT => {
                        let count = if self.view.search.grid() { 3 } else { 1 };
                        let delta = match key {
                            VK_UP => -count,
                            VK_DOWN => count,
                            VK_LEFT => -1,
                            VK_RIGHT => 1,
                            VK_PRIOR => -6,
                            _ => 6,
                        };
                        self.view.search.step(delta);
                        self.draw_view();
                    }
                    _ => return false,
                }
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(msg.wParam as u32) {
                    self.view.search.edit(ch, &self.apps);
                    self.draw_view();
                }
            }
            WM_CLOSE => self.dismiss(true),
            _ => return false,
        }
        true
    }
    fn native_menu(&mut self) {
        let mut items = vec![];
        let owner = if self.in_view() {
            for (label, page) in [
                ("Ajustes", Page::Settings),
                ("Sistema", Page::System),
                ("Bandeja", Page::Tray),
                ("Calendario", Page::Calendar),
            ] {
                items.push((label.to_owned(), Action::Page(page)))
            }
            for row in &self.view.search.rows {
                items.push((
                    format!("{} · {} · {}", row.verb(), row.title, row.detail),
                    row.action.clone(),
                ));
            }
            self.view.hwnd
        } else {
            items.extend(
                self.panel
                    .labels
                    .iter()
                    .cloned()
                    .zip(self.panel.hits.iter().map(|(_, a)| a.clone())),
            );
            self.popup
        };
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            for (i, (name, _)) in items.iter().enumerate() {
                AppendMenuW(
                    menu,
                    MF_STRING,
                    i + 1,
                    wide(&name.replace('&', "&&")).as_ptr(),
                );
            }
            let mut r = RECT::default();
            GetWindowRect(owner, &mut r);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD,
                r.left + 20,
                r.top + 45,
                0,
                owner,
                null(),
            );
            DestroyMenu(menu);
            if id > 0 {
                if let Some((_, a)) = items.get(id as usize - 1) {
                    self.action(a.clone())
                }
            }
        }
    }
    fn handle(&mut self, msg: &MSG) -> bool {
        if msg.message == WM_KEYDOWN
            && msg.wParam == VK_F6 as usize
            && [self.popup, self.view.hwnd].contains(&msg.hwnd)
        {
            self.native_menu();
            return true;
        }
        if msg.hwnd == self.peek.hwnd {
            return self.peek_input(msg);
        }
        if self.shell_msg != 0 && msg.message == self.shell_msg {
            if msg.wParam == 0x8006 {
                if let Some(id) = WindowId::get(msg.lParam) {
                    if id.hwnd != active() {
                        self.m.attention.insert(id);
                        self.render()
                    }
                }
            }
            return true;
        }
        if msg.message == WM_APP + 1 {
            self.dismiss(true);
            return true;
        }
        if msg.hwnd == self.view.hwnd {
            return self.view_input(msg);
        }
        let p = cursor();
        let panel = msg.hwnd == self.popup;
        match msg.message {
            WM_HOTKEY if self.binding.matches(msg.wParam) => {
                if self.in_view() {
                    self.dismiss(true)
                } else {
                    self.open(Page::Overview)
                }
            }
            WM_TIMER if msg.wParam == 2 => self.frame(),
            WM_TIMER if msg.wParam == 4 => self.drag_tick(),
            WM_TIMER if msg.wParam == 1 => self.refresh(),
            WM_TIMER if msg.wParam == 5 => self.fast_tick(),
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
                self.queue_peek();
            }
            0x02a3 if msg.hwnd == self.dock => self.hover(None),
            WM_LBUTTONDOWN if msg.hwnd == self.dock => {
                self.peek.hide();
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
            WM_MBUTTONUP if msg.hwnd == self.dock => {
                self.peek.hide();
                if let Hit::App(i) = self.pointer().0 {
                    if let Some(a) = self.apps.get(i) {
                        shell::launch(&a.path)
                    }
                }
            }
            WM_MOUSEMOVE
                if msg.hwnd == self.top || self.extra.iter().any(|e| e.hwnd == msg.hwnd) =>
            {
                if let Some(a) = self.bar_point(msg.hwnd, p.x, false) {
                    if !self
                        .hovering
                        .as_ref()
                        .is_some_and(|(h, old, _)| *h == msg.hwnd && old == &a)
                    {
                        self.hide_hint();
                        self.hovering = Some((msg.hwnd, a, Instant::now()))
                    }
                } else {
                    self.hide_hint()
                }
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN
                if msg.hwnd == self.top || self.extra.iter().any(|e| e.hwnd == msg.hwnd) =>
            {
                self.hide_hint();
                self.bar_pressed = self
                    .bar_point(msg.hwnd, p.x, msg.message == WM_RBUTTONDOWN)
                    .map(|a| (msg.hwnd, a));
            }
            WM_LBUTTONUP | WM_RBUTTONUP
                if msg.hwnd == self.top || self.extra.iter().any(|e| e.hwnd == msg.hwnd) =>
            {
                if let Some(a) = self.bar_point(msg.hwnd, p.x, msg.message == WM_RBUTTONUP) {
                    if self.bar_pressed.take() != Some((msg.hwnd, a.clone())) {
                        return true;
                    }
                    self.panel_anchor = p.x;
                    self.panel_screen = Some(
                        self.extra
                            .iter()
                            .find(|e| e.hwnd == msg.hwnd)
                            .map_or_else(|| display(self.c.monitor).id, |e| e.display.id),
                    );
                    if matches!(a,Action::Page(page) if page==self.panel.page)
                        && unsafe { IsWindowVisible(self.popup) } != 0
                    {
                        self.dismiss(true);
                        return true;
                    }
                    self.action(a)
                }
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN if panel => {
                self.panel.pressed = self.panel.hit(p.x - self.pos.x, p.y - self.pos.y);
            }
            WM_RBUTTONUP if panel => {
                if let Some(Action::Tray(i, _)) = self.panel.hit(p.x - self.pos.x, p.y - self.pos.y)
                {
                    if self.panel.pressed.take() == Some(Action::Tray(i, false)) {
                        self.action(Action::Tray(i, true))
                    }
                }
            }
            WM_LBUTTONUP if panel => {
                if let Some(a) = self.panel.hit(p.x - self.pos.x, p.y - self.pos.y) {
                    if self.panel.pressed.take() == Some(a.clone()) {
                        self.action(a)
                    }
                }
            }
            WM_MOUSEWHEEL => {
                let d = if ((msg.wParam >> 16) as i16) > 0 {
                    -1
                } else {
                    1
                };
                if let Some(a) = self.bar_point(msg.hwnd, p.x, false) {
                    if matches!(a, Action::Volume(_)) {
                        self.action(Action::Volume(-d * 2))
                    }
                } else if panel && self.panel.page == Page::Calendar {
                    self.action(Action::Month(d))
                } else if panel && self.panel.page == Page::Tray {
                    self.action(Action::Scroll(12 * d))
                } else if panel && self.panel.page == Page::Network {
                    self.action(Action::Scroll(5 * d))
                } else if !panel {
                    self.m.offset = (self.m.offset as i32 + d)
                        .clamp(0, self.apps.len().saturating_sub(self.l.count) as i32)
                        as usize;
                    self.render();
                }
            }
            WM_KEYDOWN if panel && msg.wParam == VK_ESCAPE as usize => self.dismiss(true),
            WM_KEYDOWN if panel => {
                let n = self.panel.hits.len();
                match msg.wParam as u16 {
                    VK_TAB | VK_RIGHT | VK_DOWN | VK_LEFT | VK_UP if n > 0 => {
                        let backwards = matches!(msg.wParam as u16, VK_LEFT | VK_UP)
                            || (msg.wParam as u16 == VK_TAB
                                && unsafe { GetKeyState(VK_SHIFT as i32) } < 0);
                        self.panel.keyboard = Some(match self.panel.keyboard {
                            None if backwards => n - 1,
                            None => 0,
                            Some(i) if backwards => (i + n - 1) % n,
                            Some(i) => (i + 1) % n,
                        });
                        self.panel();
                    }
                    VK_SPACE | VK_RETURN => {
                        if let Some((_, a)) =
                            self.panel.keyboard.and_then(|i| self.panel.hits.get(i))
                        {
                            self.action(a.clone())
                        }
                    }
                    _ => return false,
                }
            }
            WM_CLOSE => {
                if panel {
                    self.dismiss(true)
                } else {
                    unsafe { PostQuitMessage(0) }
                }
            }
            _ => return false,
        }
        true
    }
    fn preview(&mut self) {
        self.panel.system = system::Status::read(self.active);
        for app in &mut self.apps {
            for (i, w) in app.windows.iter_mut().enumerate() {
                w.title = format!("Ventana {}", i + 1)
            }
        }
        self.preview_group();
        self.m.hover = Some((self.l.count.saturating_sub(1) / 2) as f32);
        self.l.tick(&mut self.m, &self.c, 1.);
        self.render();
        self.canvas.save("rust.preview.png");
        self.panel();
        self.card.save("panel.preview.png");
        for page in [
            Page::Controls,
            Page::Sidebar,
            Page::System,
            Page::Calendar,
            Page::Tray,
            Page::Network,
        ] {
            self.panel.open(page);
            if page == Page::Network {
                self.panel.networks = wifi::example();
                self.panel.status = "Ejemplo · redes ficticias".into();
            }
            self.card_layout();
            self.panel();
            assert_eq!(self.panel.labels.len(), self.panel.hits.len());
            self.card.save(&format!("{page:?}.preview.png"));
            assert!(self.panel.hits.iter().all(|([x, y, w, h], _)| *x >= 0
                && *y >= 0
                && x + w <= self.card.w
                && y + h <= self.card.h));
        }
        self.place_view();
        self.view.search.open(None, &self.apps, Scope::All);
        for (i, row) in self.view.search.rows.iter_mut().enumerate() {
            row.title = format!("Ventana {}", i + 1)
        }
        self.view.render(&mut self.cache, &self.t, false);
        self.view.canvas.save("overview.preview.png");
        let requested = self
            .view
            .search
            .rows
            .iter()
            .take(6)
            .filter(|r| !r.minimized)
            .count();
        if self.c.live_previews {
            self.draw_view();
            println!(
                "DWM: {} de {requested} miniaturas registradas en destino oculto",
                self.view.live_count()
            );
        }
        self.view.close();
        assert_eq!(self.view.live_count(), 0);
        self.view.search.query = "veil-no-match-9a7b".into();
        self.view.search.rebuild(&self.apps, true);
        assert!(self.view.search.rows.is_empty());
        bar::paint(
            &self.bar,
            &self.t,
            &self.apps,
            self.active,
            &self.panel.system,
            self.c.seconds,
            &mut self.cache,
        );
        self.bar.save("bar.preview.png");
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
    appbar::notify(msg, w);
    if msg == WM_CLOSE {
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0 {
            PostQuitMessage(0)
        } else {
            PostMessageW(h, WM_APP + 1, 0, 0);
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
    match std::env::args().nth(1).as_deref() {
        Some("--guard-taskbar") => {
            if let Some(pid) = std::env::args().nth(2).and_then(|s| s.parse().ok()) {
                let _ = taskbar::run(pid);
            }
            return;
        }
        Some("--restore-taskbar") => {
            taskbar::restore();
            return;
        }
        Some("--taskbar-status") => {
            unsafe {
                SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            }
            taskbar::status();
            return;
        }
        _ => {}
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
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-overview") {
            ui.check_overview();
            return;
        }
        if preview {
            ui.panel.binding = ui.c.overview_hotkey.clone();
            ui.preview();
            return;
        }
        ui.bind();
        taskbar::restore();
        ui.manage_taskbar();
        ui.sampler = Some(monitor::Sampler::new());
        let _drag = ui.drag.register(ui.dock);
        ui.shell_msg = RegisterWindowMessageW(wide("SHELLHOOK").as_ptr());
        RegisterShellHookWindow(ui.dock);
        ui.load_links();
        ui.render();
        ui.topbar();
        visible(ui.dock, true);
        ui.refresh();
        SetTimer(ui.dock, 1, 500, None);
        SetTimer(ui.dock, 5, 65, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !ui.handle(&msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        ui.view.close();
        DeregisterShellHookWindow(ui.dock);
    }
}
