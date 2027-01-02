#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
mod lang;
mod adjust;
mod adopt;
mod agenda;
mod ambient;
mod appbar;
mod apps;
mod audio;
mod backdrop;
mod bar;
mod blue;
mod brand;
mod calc;
mod catalog;
mod charm;
#[cfg(debug_assertions)]
mod check;
mod clips;
mod compat;
mod config;
mod control;
mod corners;
mod desk;
mod dialogs;
mod dock;
mod dodge;
mod drag;
mod draw;
mod dress;
mod drives;
mod editor;
mod events;
mod extras;
mod files;
mod films;
mod frame;
mod glass;
mod hints;
mod hooks;
mod hotkey;
mod icons;
mod island;
mod job;
mod keeper;
mod knob;
#[cfg(test)]
#[path = "lang/test.rs"]
mod lang_test;
mod launcher;
mod leave;
mod library;
mod light;
mod logon;
mod mascot;
mod measure;
mod media;
mod menu;
mod menus;
mod mind;
mod mixer;
mod modules;
mod monitor;
mod motion;
mod net;
mod night;
mod notices;
mod osd;
mod output;
mod overview;
mod panel;
mod paths;
mod peek;
mod picker;
mod plates;
mod privacy;
mod processes;
mod profiles;
mod quick;
mod quiet;
mod rank;
mod reach;
mod reader;
mod recent;
mod recovery;
mod rest;
mod rules;
mod scene;
mod seal;
mod search;
mod setup;
mod shade;
mod shell;
mod short;
#[cfg(debug_assertions)]
mod shots;
mod signs;
mod spaces;
mod stage;
mod system;
mod taskbar;
mod theme;
mod themes;
mod tone;
mod tray;
mod uia;
mod update;
mod vault;
mod view;
mod voice;
mod wallpaper;
mod weather;
mod welcome;
mod wifi;
mod zones;
use compat::Part;
use dock::{Edge, Hit, Layout, Motion};
use dodge::{Dodge, Scene};
use draw::{Cache, Canvas};
use glass::Shape;
use knob::Knob;
use modules::Module;
use motion::Presence;
use overview::Overview;
use panel::{section, Action, Page, Panel, Pick, View};
use shell::{wide, Entry, WindowId};
use std::{
    ptr::{null, null_mut},
    time::Instant,
};
use theme::{Config, Theme};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, DISPLAY_DEVICEW,
    HDC, HMONITOR, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::{
    Foundation::*,
    Media::{timeBeginPeriod, timeEndPeriod},
    System::{Com::CoInitializeEx, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy)]
struct Display {
    id: isize,
    work: RECT,
    /// Lo que Windows dice que está libre, con el lugar de su barra aunque esté oculta.
    free: RECT,
    bounds: RECT,
    scale: f32,
}
impl Display {
    /// El medio de la pantalla, en píxeles: de ahí cuelga la isla y se reparten los widgets.
    fn middle(&self) -> i32 {
        (self.bounds.left + self.bounds.right) / 2
    }
}
/// Otra vez abierto: alcanza con mostrarse.
const HELLO: u32 = WM_APP + 16;
/// Además de asomar el dock, abre la ventana de VEIL.
const SHOW: usize = 1;
/// Mira si el puntero llama al dock escondido.
const EDGE: usize = 76;
/// Lo que se queda el dock al arrancar aunque una ventana ocupe su lugar.
const GREETING: std::time::Duration = std::time::Duration::from_secs(5);
/// Pantalla inventada de las capturas: con ella salen iguales en cualquier equipo.
#[cfg(debug_assertions)]
static STAGE: std::sync::Mutex<Option<Display>> = std::sync::Mutex::new(None);
fn displays() -> Vec<Display> {
    #[cfg(debug_assertions)]
    if let Some(d) = *STAGE.lock().unwrap() {
        return vec![d];
    }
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
                free: info.rcWork,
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
    let hidden = taskbar::hidden();
    for d in &mut list {
        d.work = taskbar::reclaim(d.work, d.bounds, &hidden)
    }
    if list.is_empty() {
        let mut work = RECT::default();
        unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        }
        list.push(Display {
            id: 0,
            work,
            free: work,
            bounds: work,
            scale: 1.,
        });
    }
    list
}
#[test]
fn neighbours_share_an_edge() {
    let at = |left, top| Display {
        id: 0,
        work: RECT::default(),
        free: RECT::default(),
        bounds: RECT {
            left,
            top,
            right: left + 1920,
            bottom: top + 1080,
        },
        scale: 1.,
    };
    // Uno a la izquierda, corrido hacia abajo, y otro que apenas toca una esquina.
    let screens = [at(0, 0), at(-1920, 400), at(1920, 1080)];
    let own = screens[0].bounds;
    assert!(shared(Edge::Left, own, &screens));
    for edge in [Edge::Right, Edge::Top, Edge::Bottom] {
        assert!(!shared(edge, own, &screens), "{edge:?}")
    }
}
/// Si del otro lado de un borde sigue otro monitor.
fn shared(edge: Edge, bounds: RECT, screens: &[Display]) -> bool {
    let own = edge.flat_rect(bounds);
    screens
        .iter()
        .map(|d| edge.flat_rect(d.bounds))
        .any(|r| r.top == own.bottom && r.left.max(own.left) < r.right.min(own.right))
}
fn display(index: usize) -> Display {
    let list = displays();
    *list.get(index).unwrap_or(&list[0])
}
/// Identificador estable de un monitor: no cambia al reconectarlo ni al reordenar pantallas.
fn monitor_key(id: isize) -> String {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        let data = (&mut info as *mut MONITORINFOEXW).cast();
        if GetMonitorInfoW(id as HMONITOR, data) == 0 {
            return String::new();
        }
        let mut device = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let name = info.szDevice.as_ptr();
        if EnumDisplayDevicesW(name, 0, &mut device, EDD_GET_DEVICE_INTERFACE_NAME) != 0
            && device.DeviceID[0] != 0
        {
            return shell::string(&device.DeviceID);
        }
    }
    shell::string(&info.szDevice)
}
fn monitor_at(p: POINT) -> isize {
    unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) as isize }
}
fn cursor() -> POINT {
    #[cfg(debug_assertions)]
    if let Some(p) = check::pointer() {
        return p;
    }
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p);
    }
    p
}
fn active() -> isize {
    #[cfg(debug_assertions)]
    if let Some(h) = check::front() {
        return h;
    }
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
            wide(&if paths::isolated() {
                format!("{title} · prueba")
            } else {
                title.to_owned()
            })
            .as_ptr(),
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
/// Ventana solo visual: los clics llegan a lo que haya debajo.
fn overlay(title: &str) -> HWND {
    let h = window(title, false, true);
    unsafe {
        let style = GetWindowLongW(h, GWL_EXSTYLE) | WS_EX_TRANSPARENT as i32;
        SetWindowLongW(h, GWL_EXSTYLE, style);
    }
    h
}
/// La franja recibe clics; la curva cuelga sobre las ventanas y no puede taparlas.
fn present_bar(canvas: &Canvas, m: &bar::Metrics, [bar, fold]: [HWND; 2], x: i32, y: i32) {
    let face = m.face();
    let (part, shape) = m.outline(canvas.w);
    glass::place(bar, [x, y, canvas.w, canvas.h], part, shape, 255);
    canvas.present_rows(bar, x, y, 0..face, 255);
    if canvas.h > face {
        canvas.present_rows(fold, x, y + face, face..canvas.h, 255)
    }
}
fn show_bar(m: &bar::Metrics, [bar, fold]: [HWND; 2], show: bool) {
    visible(bar, show);
    visible(fold, show && m.surface() > m.face());
}
/// Vuelve a poner una ventana por encima de las demás de VEIL.
fn raise(h: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    unsafe {
        SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, flags);
    }
}
/// Pide el aviso de salida del ratón.
fn track_leave(h: HWND) {
    let mut tr = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: h,
        dwHoverTime: 0,
    };
    unsafe {
        TrackMouseEvent(&mut tr);
    }
}
fn visible(h: HWND, show: bool) {
    unsafe {
        if (IsWindowVisible(h) != 0) != show {
            ShowWindow(h, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
    glass::show(h, show);
}
/// Enciende o apaga cristal y sombra según la configuración. Devuelve si hay cristal.
fn surfaces(c: &Config) -> bool {
    shade::refresh(c.shadow);
    glass::refresh(c.blur, c.saturation)
}
/// El aspecto anterior de dock, barra, panel y ventana mientras se funde con el nuevo.
struct Fade {
    start: Instant,
    old: [Vec<u8>; 4],
}
impl Fade {
    const TIME: f32 = 0.17;
    fn left(&self) -> f32 {
        (1. - self.start.elapsed().as_secs_f32() / Self::TIME).max(0.)
    }
}
fn pins(c: &Config, data: &[u8]) -> Vec<Entry> {
    let mut p = if c.sync_taskbar {
        shell::pins(data, &c.pinned)
    } else {
        c.pinned.iter().map(|p| shell::pinned(p)).collect()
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
    keeper: keeper::Keeper,
    /// Si las partes de Windows que usa VEIL siguen como las conoce.
    compat: compat::Compat,
    update: update::Update,
    welcome: welcome::Welcome,
    player: Option<media::Player>,
    /// Borrado en curso: lo que no se pudo borrar.
    wiped: Option<privacy::Wiped>,
    media: media::State,
    #[cfg(debug_assertions)]
    music_paints: u64,
    music_visible: bool,
    media_in: motion::Presence,
    last_music: Option<media::Session>,
    sampler: Option<monitor::Sampler>,
    bounds: RECT,
    menu: menu::Menu,
    hint: HWND,
    hint_canvas: Canvas,
    hovering: Option<(hints::Spot, Instant)>,
    /// Ventana, control y botón que se apretó. Un control de −1 es el fondo.
    bar_pressed: Option<(HWND, i32, u32)>,
    editor: Option<editor::Editor>,
    history: config::History,
    /// Última medida cambiada con la rueda o el teclado: una ráfaga se deshace junta.
    nudged: Option<(Knob, Instant)>,
    /// Identificador del monitor del dock y de la barra principal.
    screen: (isize, String),
    targets: bar::Targets,
    networks: Option<std::sync::mpsc::Receiver<wifi::Networks>>,
    panel_screen: Option<isize>,
    panel_anchor: i32,
    panel_scale: f32,
    /// Desde dónde llega el panel: arriba si cuelga de la barra, abajo si sale del dock.
    panel_from: [i32; 2],
    dock_in: Presence,
    panel_in: Presence,
    view_in: Presence,
    hint_in: Presence,
    hint_at: POINT,
    animating: bool,
    dock_busy: bool,
    glow: Option<(HWND, i32, f32, bool)>,
    /// Ventana y control de la barra o del dock que tiene el teclado.
    reach: Option<(isize, usize)>,
    /// La ventana en la que estaba la persona antes de entrar.
    reach_from: Option<WindowId>,
    /// Última búsqueda anunciada y cuántos resultados tenía.
    told: Option<(String, usize)>,
    /// Deslizador en uso y configuración guardada antes de moverlo.
    sliding: Option<(panel::Slider, Config)>,
    reservation: Option<appbar::Reservation>,
    /// Lugar reservado para el dock, si la persona lo pidió.
    dock_slot: Option<appbar::Reservation>,
    /// El borde del dock da a otra pantalla.
    dock_shared: bool,
    extra: Vec<appbar::Extra>,
    drag: drag::Drag,
    peek: peek::Peek,
    shell_msg: u32,
    sleep_mask: usize,
    queued: bool,
    dock: HWND,
    top: HWND,
    fold: HWND,
    /// El panel del que se habla ahora: el que sale de la barra o la ventana. Lo elige `swap_to`.
    popup: HWND,
    float: HWND,
    /// Personalización.
    window: HWND,
    framed: bool,
    away: frame::Away,
    /// Dónde quedó la ventana la última vez.
    place: Option<frame::Place>,
    /// Se la minimizó para dejar ver el escritorio, y vuelve al terminar.
    aside: bool,
    /// Medida que se le da sin abrirla, para las capturas.
    room: Option<[i32; 2]>,
    view: Overview,
    binding: hotkey::Bindings,
    origin: Option<WindowId>,
    sources: view::Sources,
    c: Config,
    t: Theme,
    wall: String,
    fade: Option<Fade>,
    /// Oscuro y tamaño de texto con los que se dibujó, para notar un cambio de Windows o de hora.
    look: (bool, f32),
    modified: Option<std::time::SystemTime>,
    data: Vec<u8>,
    pins: Vec<Entry>,
    apps: Vec<Entry>,
    cache: Cache,
    /// Los del dock, con su estilo.
    dock_icons: Cache,
    /// Medidas de las que partió la proporción del dock.
    linked: Option<[i32; 4]>,
    files: Option<dialogs::Answer>,
    /// Escena HTML del escritorio y trabajo en segundo plano de Fondos.
    stage: stage::Stage,
    work_on: backdrop::Work,
    /// Widgets del escritorio.
    desk: desk::Desk,
    /// Vista de reposo.
    rest: rest::View,
    agenda: agenda::State,
    weather: weather::State,
    island: island::State,
    mind: mind::State,
    pet: mascot::stage::Stage,
    voice: voice::State,
    hooks: hooks::State,
    control: control::Control,
    notices: Option<notices::Reader>,
    spaces: spaces::Spaces,
    rules: rules::Rules,
    /// Carpetas y Papelera del dock.
    extras: extras::Extras,
    short: short::Short,
    corner: corners::Waiting,
    dropper: Option<picker::Dropper>,
    /// Un juego o una presentación: no se dibuja nada.
    quiet: quiet::Calm,
    /// Hay algo a pantalla completa.
    full: bool,
    pill: osd::Pill,
    m: Motion,
    l: Layout,
    canvas: Canvas,
    bar: Canvas,
    card: Canvas,
    panel: Panel,
    tray: Option<tray::Session>,
    overflow: Option<std::sync::mpsc::Receiver<bool>>,
    dock_origin: POINT,
    pos: POINT,
    work: RECT,
    scale: f32,
    active: isize,
    clock: String,
    invalid: bool,
    /// Desde cuándo se presenta el dock aunque lo tapen.
    hello: Option<Instant>,
    /// Orden de Windows que espera a que se suelte una tecla.
    waiting: Option<(system::Command, Instant)>,
    dodge: Dodge,
    pressed: Option<Hit>,
    last: Instant,
    ticks: u32,
}
impl Ui {
    fn new(c: Config) -> Self {
        let Display { work, scale, .. } = display(c.monitor);
        let float = window("VEIL · Panel", true, true);
        let settings = frame::window();
        let data = compat::favorites();
        hooks::remember(&c.hooks.list);
        let pins = pins(&c, &data);
        shell::see(c.privacy.windows);
        let apps = icons::named(shell::running(&pins, c.group_windows), &c);
        let wall = draw::wallpaper();
        let t = Theme::new(&c, &wall);
        draw::font(&t.font);
        let modified = stamp(&wall);
        // `layout` lo mide de nuevo con el lugar que de verdad tiene.
        let l = Layout::new(&c, apps.len(), work.bottom - work.top - 12, scale);
        let canvas = Canvas::new(l.width, l.height);
        let bar = Canvas::new(
            work.right - work.left,
            bar::Metrics::new(&c, scale).surface(),
        );
        let mut ui = Self {
            guard: None,
            keeper: Default::default(),
            compat: compat::Compat::load(),
            welcome: Default::default(),
            player: None,
            wiped: None,
            media: media::State::default(),
            #[cfg(debug_assertions)]
            music_paints: 0,
            music_visible: false,
            media_in: Default::default(),
            last_music: None,
            sampler: None,
            bounds: work,
            menu: menu::Menu::new(),
            hint: window(tr!("VEIL · Ayuda"), false, true),
            hint_canvas: Canvas::new(1, 1),
            hovering: None,
            bar_pressed: None,
            editor: None,
            history: Default::default(),
            nudged: None,
            screen: Default::default(),
            targets: bar::Targets::default(),
            networks: None,
            panel_screen: None,
            panel_anchor: 0,
            panel_scale: 1.,
            panel_from: [0; 2],
            dock_in: Presence::default(),
            panel_in: Presence::default(),
            view_in: Presence::default(),
            hint_in: Presence::default(),
            hint_at: POINT::default(),
            animating: false,
            dock_busy: false,
            glow: None,
            reach: None,
            reach_from: None,
            told: None,
            sliding: None,
            reservation: None,
            dock_slot: None,
            dock_shared: false,
            extra: vec![],
            drag: drag::Drag::default(),
            peek: peek::Peek::new(),
            shell_msg: 0,
            sleep_mask: 0,
            queued: false,
            dock: window("VEIL", false, true),
            top: window(tr!("VEIL · Barra"), false, true),
            fold: overlay(tr!("VEIL · Curva")),
            popup: float,
            float,
            window: settings,
            framed: false,
            away: frame::Away::new(settings),
            place: None,
            aside: false,
            room: None,
            view: Overview::new(window(tr!("VEIL · Vista general"), true, true)),
            binding: hotkey::Bindings::default(),
            origin: None,
            sources: Default::default(),
            c,
            t,
            wall,
            fade: None,
            look: Default::default(),
            modified,
            data,
            pins,
            apps,
            cache: Cache::default(),
            dock_icons: Cache::default(),
            linked: None,
            files: None,
            stage: Default::default(),
            work_on: Default::default(),
            desk: Default::default(),
            rest: Default::default(),
            agenda: Default::default(),
            weather: Default::default(),
            island: Default::default(),
            mind: Default::default(),
            pet: Default::default(),
            voice: Default::default(),
            hooks: Default::default(),
            update: Default::default(),
            control: Default::default(),
            notices: None,
            spaces: Default::default(),
            rules: Default::default(),
            extras: Default::default(),
            short: Default::default(),
            corner: Default::default(),
            dropper: None,
            quiet: Default::default(),
            full: false,
            pill: osd::Pill::new(),
            m: Motion::default(),
            l,
            canvas,
            bar,
            card: Canvas::new(600, 580),
            panel: Panel::default(),
            tray: None,
            overflow: None,
            dock_origin: POINT::default(),
            pos: POINT::default(),
            work,
            scale,
            active: active(),
            clock: dock::time(),
            invalid: false,
            hello: None,
            waiting: None,
            dodge: Dodge::default(),
            pressed: None,
            last: Instant::now(),
            ticks: 0,
        };
        ui.stage.dock = ui.dock as isize;
        uia::start(ui.dock as isize);
        for h in [
            ui.dock,
            ui.top,
            ui.float,
            ui.window,
            ui.view.hwnd,
            ui.menu.hwnd,
            ui.menu.sub,
        ] {
            uia::own(h as isize)
        }
        ui.compat_view();
        ui.layout();
        ui
    }
    fn mark_slim(&mut self) {
        let line = |a: &Entry| extras::face(&a.path) == Some(extras::Face::Line);
        self.m.slim = self.apps.iter().map(line).collect();
        self.l.trim(&self.m)
    }
    fn layout(&mut self) {
        self.peek.hide();
        let monitor = display(self.c.monitor);
        self.work = monitor.work;
        let a = self.work;
        self.scale = monitor.scale;
        if self.screen.0 != monitor.id || self.screen.1.is_empty() {
            self.screen = (monitor.id, monitor_key(monitor.id))
        }
        let edge = Edge::of(&self.c);
        let mut room = a;
        if edge.tall() && self.c.bar && !self.c.reserve_bar {
            // La barra flota sobre el área útil y taparía la punta del dock.
            room.top += self.metrics(self.scale).reserve()
        }
        if let Some(slot) = &self.dock_slot {
            room = slot.reach(room)
        }
        let room = edge.flat_rect(room);
        self.dock_shared = shared(edge, monitor.bounds, &displays());
        // Lo que está en marcha se ve en la píldora, aunque el reloj del dock esté apagado.
        let shown = (self.m.under.is_some() && !self.c.clock).then(|| Config {
            clock: true,
            ..self.c.clone()
        });
        self.l = Layout::new(
            shown.as_ref().unwrap_or(&self.c),
            self.apps.len(),
            room.right - room.left - 12,
            self.scale,
        );
        self.mark_slim();
        self.panel.squeezed = self.l.squeezed().map(|size| (self.apps.len(), size));
        let l = &self.l;
        if (l.width, l.height) != (self.canvas.w, self.canvas.h) {
            self.canvas = Canvas::new(l.width, l.height)
        }
        let size = (a.right - a.left, self.metrics(self.scale).surface());
        if (self.bar.w, self.bar.h) != size {
            self.bar = Canvas::new(size.0, size.1)
        }
        let along = match self.c.alignment.as_str() {
            "left" => room.left + 6,
            "right" => room.right - l.long - 6,
            _ => (room.left + room.right - l.long) / 2,
        };
        let across = room.bottom - l.deep - (self.c.margin as f32 * self.scale) as i32 + l.sink();
        let [x, y, ..] = edge.out([along, across, l.long, l.deep], 0);
        self.dock_origin = POINT { x, y };
        self.m.offset = self.m.offset.min(self.apps.len().saturating_sub(l.count));
        self.l.tick(&mut self.m, &self.c, 1.);
    }
    fn metrics(&self, scale: f32) -> bar::Metrics {
        bar::Metrics::new(&self.c, scale)
    }
    fn card_layout(&mut self) {
        self.panel.settle(&self.c);
        if self.framed || self.panel.page.rows() {
            return self.window_layout();
        }
        let screen = self
            .panel_screen
            .and_then(|id| displays().into_iter().find(|d| d.id == id));
        let a = screen.map_or(self.work, |d| d.work);
        // Con pantalla táctil los botones de 32 pasan a 44. Personalización ya agranda sus filas.
        let touch = if self.c.touch && !self.panel.page.rows() {
            44. / 32.
        } else {
            1.
        };
        // Sigue el DPI del monitor, pero nunca supera el área útil.
        // El panel entero acompaña al tamaño del texto: así nada se corta al agrandarlo.
        let wanted = screen.map_or(self.scale, |d| d.scale) * touch;
        let wanted = wanted * self.c.panel_scale * self.c.text();
        let side = self
            .mind_edge()
            .filter(|_| self.panel.page == Page::Mind)
            .map(|right| (right, self.mind_strip(screen.as_ref(), a, wanted)));
        let room = match &side {
            Some((_, r)) => [r.right - r.left, r.bottom - r.top],
            None => [a.right - a.left - 16, a.bottom - a.top - 16],
        };
        let room = room.map(|v| v.max(1) as f32);
        self.panel
            .stretch(side.map(|_| ((room[1] / wanted) as i32).max(mind::side::SHORT)));
        let ([w, h], scale) = self.panel.measure(room, wanted);
        let px = |v: i32| (v as f32 * scale).round() as i32;
        let gap = px(8);
        if (self.card.w, self.card.h) != (w, h) {
            self.card = Canvas::new(w, h)
        }
        self.card.scale(scale);
        self.panel_scale = scale;
        let edge = self.l.edge;
        self.panel_from = if let Some((right, _)) = side {
            [if right { px(26) } else { -px(26) }, 0]
        } else if screen.is_some() {
            [0, -px(10)]
        } else {
            edge.push(px(12))
        };
        // Lo que el dock deja libre, con su aire.
        let (dock, mut free) = (self.dock_rest(), a);
        match edge {
            Edge::Bottom => free.bottom = dock.top - gap,
            Edge::Top => free.top = dock.bottom + gap,
            Edge::Left => free.left = dock.right + gap,
            Edge::Right => free.right = dock.left - gap,
        }
        let anchored = |low: i32, high: i32, size: i32| {
            (self.panel_anchor - size / 2).clamp(low + gap, (high - size - gap).max(low + gap))
        };
        self.pos = if let Some((right, r)) = side {
            POINT {
                x: if right { r.right - w } else { r.left },
                y: r.top,
            }
        } else if self.panel.page.rows() || screen.is_some() && self.panel.page == Page::Mind {
            // Quien lo eligió en el medio no lo espera debajo del icono de la barra.
            POINT {
                x: a.left + (a.right - a.left - w) / 2,
                y: a.top + (a.bottom - a.top - h) / 2,
            }
        } else if screen.is_some() {
            POINT {
                x: anchored(a.left, a.right, w),
                y: a.top
                    + gap
                    + if self.c.reserve_bar {
                        0
                    } else {
                        self.metrics(scale).reserve()
                    },
            }
        } else if matches!(self.panel.page, Page::Calendar | Page::Folder) {
            // Junto a lo que lo abrió: el reloj o la carpeta.
            let (x, y) = match edge {
                Edge::Bottom | Edge::Top => (anchored(a.left, a.right, w), free.bottom - h),
                Edge::Left | Edge::Right => (free.left, anchored(a.top, a.bottom, h)),
            };
            POINT {
                x: if edge == Edge::Right {
                    free.right - w
                } else {
                    x
                },
                y: if edge == Edge::Top { free.top } else { y }.max(a.top),
            }
        } else {
            POINT {
                x: ((a.right + a.left - w) / 2)
                    .min(free.right - w)
                    .max(free.left),
                y: ((a.bottom + a.top - h) / 2)
                    .min(free.bottom - h)
                    .max(free.top),
            }
        };
        if side.is_some() {
            self.mind_placed()
        }
    }
    fn render(&mut self) {
        if self.quiet.on() {
            return;
        }
        let _timing = measure::scope(0);
        self.dress_icons();
        self.mark_slim();
        self.m.focus = self
            .reach
            .filter(|r| r.0 == self.dock as isize)
            .and_then(|r| self.dock_stops().get(r.1).copied());
        let marked = self.invalid || self.marked();
        self.l.paint(
            &self.canvas,
            &mut self.dock_icons,
            &self.m,
            &self.apps,
            &self.c,
            &self.t,
            self.active,
            marked,
        );
        self.melt(0, &self.canvas);
        self.present_dock();
    }
    /// Funde lo recién dibujado con lo que había antes de cambiar de tema.
    fn melt(&self, which: usize, canvas: &Canvas) {
        if let Some(f) = &self.fade {
            canvas.blend(&f.old[which], f.left())
        }
    }
    fn present_dock(&self) {
        let travel = if self.dock_shared {
            // Deslizarse lo haría asomar en la pantalla de al lado.
            0
        } else {
            self.l.travel() + (self.c.margin as f32 * self.scale) as i32
        };
        let [dx, dy] = self.l.edge.push(self.dock_in.offset(travel));
        let (x, y) = (self.dock_origin.x + dx, self.dock_origin.y + dy);
        let alpha = self.dock_in.alpha();
        let (part, r) = self.l.back(&self.m, &self.c);
        let area = [x, y, self.canvas.w, self.canvas.h];
        glass::place(self.dock, area, part, Shape::Round(r), alpha);
        self.canvas.present(self.dock, x, y, alpha);
    }
    fn present_panel(&self) {
        if self.framed {
            return self.present_window();
        }
        let [dx, dy] = self.panel_from.map(|v| self.panel_in.offset(v));
        let (x, y) = (self.pos.x + dx, self.pos.y + dy);
        let alpha = self.panel_in.alpha();
        let (w, h) = (self.card.w, self.card.h);
        let r = (self.t.radius as f32 * self.panel_scale).round() as i32;
        glass::place(
            self.popup,
            [x, y, w, h],
            [0, 0, w, h],
            Shape::Round(r),
            alpha,
        );
        self.card.present(self.popup, x, y, alpha);
    }
    fn music_visible(&self) -> bool {
        media::shown(
            &self.c.bar_media,
            self.media.select(&self.c),
            std::time::Instant::now(),
            self.c.media_rest,
        )
    }
    fn topbar(&mut self) {
        if self.quiet.on() {
            return;
        }
        let _timing = measure::scope(1);
        let show_music = self.music_visible();
        if self.music_visible != show_music || !self.c.motion {
            self.media_in.set(show_music, motion::allowed(&self.c));
            if self.media_in.moving() {
                self.animate()
            }
        }
        self.music_visible = show_music;
        if show_music {
            self.last_music = self.media.select(&self.c).cloned()
        } else if self.media_in.gone() {
            self.last_music = None
        }
        let music = self.last_music.as_ref();
        if self.c.bar {
            let glow = |h: HWND| self.glow.filter(|g| g.0 == h).map(|g| (g.1, g.2, g.3));
            let reach = self.reach;
            let focus = |h: HWND| reach.filter(|r| r.0 == h as isize).map(|r| r.1);
            let zone = system::zone_time(&self.c.second_zone);
            let editor = |id: isize| self.editor.as_ref().filter(|e| e.monitor == id);
            let m = bar::Metrics::new(&self.c, self.scale);
            let holes: Vec<i32> = std::iter::once((self.screen.0, self.scale))
                .chain(self.extra.iter().map(|e| (e.display.id, e.display.scale)))
                .map(|(id, scale)| self.island_gap(id, scale))
                .collect();
            self.targets = if let Some(e) = editor(self.screen.0) {
                e.paint(&self.bar, &self.t, &m);
                bar::Targets::default()
            } else {
                bar::paint(
                    &self.bar,
                    &self.t,
                    &self.c,
                    &m,
                    bar::State {
                        apps: &self.apps,
                        active: self.active,
                        status: &self.panel.system,
                        glow: glow(self.top),
                        focus: focus(self.top),
                        media: music,
                        visible: !self.media_in.gone(),
                        media_in: self.media_in.amount(),
                        lists: &modules::lists(&self.c, &self.screen.1),
                        zone,
                        hole: holes[0],
                        event: self.agenda.coming.as_ref(),
                        mind: self.mind.side.lit,
                    },
                    &mut self.cache,
                )
            };
            self.melt(1, &self.bar);
            present_bar(
                &self.bar,
                &m,
                [self.top, self.fold],
                self.work.left,
                self.reservation
                    .as_ref()
                    .map_or(self.work.top, appbar::Reservation::top),
            );
            for (extra, hole) in self.extra.iter_mut().zip(&holes[1..]) {
                let monitor = extra.display;
                let m = bar::Metrics::new(&self.c, monitor.scale);
                if extra.canvas.h != m.surface() {
                    extra.canvas = Canvas::new(extra.canvas.w, m.surface())
                }
                let local = self
                    .apps
                    .iter()
                    .flat_map(|a| &a.windows)
                    .any(|w| w.id.hwnd == self.active && w.monitor == monitor.id);
                extra.targets = if let Some(e) = editor(monitor.id) {
                    e.paint(&extra.canvas, &self.t, &m);
                    bar::Targets::default()
                } else {
                    bar::paint(
                        &extra.canvas,
                        &self.t,
                        &self.c,
                        &m,
                        bar::State {
                            apps: &self.apps,
                            active: if local { self.active } else { 0 },
                            status: &self.panel.system,
                            glow: glow(extra.hwnd),
                            focus: focus(extra.hwnd),
                            media: music,
                            visible: !self.media_in.gone(),
                            media_in: self.media_in.amount(),
                            lists: &modules::lists(&self.c, &extra.key),
                            zone,
                            hole: *hole,
                            event: self.agenda.coming.as_ref(),
                            mind: self.mind.side.lit,
                        },
                        &mut self.cache,
                    )
                };
                present_bar(
                    &extra.canvas,
                    &m,
                    [extra.hwnd, extra.fold],
                    monitor.work.left,
                    extra
                        .slot
                        .as_ref()
                        .map_or(monitor.work.top, appbar::Reservation::top),
                );
            }
        }
        uia::touch(uia::BAR)
    }
    fn update_bars(&mut self, monitor: Display) -> bool {
        let mut change = appbar::changed();
        change.0 |= self.ticks.is_multiple_of(2);
        let reserve = self.c.bar && self.c.reserve_bar;
        let room =
            |c: &Config, scale| reserve.then(|| (Edge::Top, bar::Metrics::new(c, scale).reserve()));
        // Reservar en cada paso del deslizador redimensionaría todas las ventanas maximizadas.
        if self.sliding.is_none() {
            appbar::update(
                &mut self.reservation,
                self.top,
                monitor,
                room(&self.c, monitor.scale),
                change,
            );
            // Un dock que se oculta solo no aparta a nadie.
            let dock = self.c.dock_reserve && !self.c.auto_hide;
            let depth = || {
                let air = (self.c.margin as f32 * monitor.scale) as i32;
                let gap = (4. * monitor.scale).round() as i32;
                Layout::thickness(&self.c, monitor.scale) + air + gap
            };
            appbar::update(
                &mut self.dock_slot,
                self.dock,
                monitor,
                dock.then(|| (Edge::of(&self.c), depth())),
                change,
            );
        }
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
            let m = self.metrics(d.scale);
            let height = m.surface();
            if !self.extra.iter().any(|e| e.display.id == d.id) {
                let hwnd = window(tr!("VEIL · Pantalla"), false, true);
                uia::own(hwnd as isize);
                self.extra.push(appbar::Extra {
                    hwnd,
                    fold: overlay(tr!("VEIL · Curva")),
                    canvas: Canvas::new(width, height),
                    targets: bar::Targets::default(),
                    display: d,
                    key: monitor_key(d.id),
                    slot: None,
                });
                change.0 = true;
            }
            let someones = self.someones(active());
            let e = self
                .extra
                .iter_mut()
                .find(|e| e.display.id == d.id)
                .unwrap();
            if (e.canvas.w, e.canvas.h) != (width, height) {
                e.canvas = Canvas::new(width, height);
                change.0 = true
            }
            e.display = d;
            if self.sliding.is_none() {
                appbar::update(&mut e.slot, e.hwnd, d, room(&self.c, d.scale), change);
            }
            let mut r = RECT::default();
            let b = d.bounds;
            let full = unsafe { GetWindowRect(active() as HWND, &mut r) } != 0
                && (r.left, r.top, r.right, r.bottom) == (b.left, b.top, b.right, b.bottom)
                && someones;
            let ready = !reserve || e.slot.as_ref().is_some_and(|s| s.settled(d.work));
            show_bar(&m, [e.hwnd, e.fold], !full && ready);
        }
        change.0 || change.1
    }
    /// Mapa de controles de una barra y posición horizontal dentro de ella.
    fn bar_map(&self, h: HWND, p: POINT) -> Option<(&bar::Targets, i32)> {
        if h == self.top {
            return Some((&self.targets, p.x - self.work.left));
        }
        let e = self.extra.iter().find(|e| e.hwnd == h)?;
        Some((&e.targets, p.x - e.display.work.left))
    }
    fn bar_target(&self, h: HWND, p: POINT) -> Option<bar::Target> {
        let (targets, x) = self.bar_map(h, p)?;
        targets.find(x).cloned()
    }
    /// Esquina superior izquierda de una barra y su escala.
    fn bar_place(&self, h: HWND) -> Option<(POINT, f32)> {
        let (work, slot, scale) = if h == self.top {
            (self.work, self.reservation.as_ref(), self.scale)
        } else {
            let e = self.extra.iter().find(|e| e.hwnd == h)?;
            (e.display.work, e.slot.as_ref(), e.display.scale)
        };
        let y = slot.map_or(work.top, appbar::Reservation::top);
        Some((POINT { x: work.left, y }, scale))
    }
    fn bar_monitor(&self, h: HWND) -> isize {
        let extra = self.extra.iter().find(|e| e.hwnd == h);
        extra.map_or(self.screen.0, |e| e.display.id)
    }
    /// Punto del panel en unidades lógicas.
    fn local(&self, p: POINT) -> (i32, i32) {
        (
            ((p.x - self.pos.x) as f32 / self.panel_scale) as i32,
            ((p.y - self.pos.y) as f32 / self.panel_scale) as i32,
        )
    }
    fn is_bar(&self, h: HWND) -> bool {
        h == self.top || self.extra.iter().any(|e| e.hwnd == h)
    }
    fn glow_at(&mut self, h: HWND, p: Option<POINT>) {
        let slot = p
            .and_then(|p| self.bar_map(h, p))
            .and_then(|(targets, x)| targets.slot(x));
        let down = |x: i32| self.bar_pressed.is_some_and(|b| (b.0, b.1) == (h, x));
        let next = slot.map(|x| (h, x, down(x)));
        if self.glow.map(|g| (g.0, g.1, g.3)) != next {
            // Pulsar no reinicia el realce que ya estaba.
            let start = match self.glow {
                Some(g) if Some((g.0, g.1)) == slot.map(|x| (h, x)) => g.2,
                _ if motion::allowed(&self.c) => 0.,
                _ => 1.,
            };
            self.glow = next.map(|(h, x, down)| (h, x, start, down));
            self.topbar();
            self.animate();
        }
    }
    fn bind(&mut self) {
        self.binding.update(self.dock, &self.c.hotkeys);
        self.panel.binding = self.binding.label();
        self.panel.active_keys = self.binding.active();
    }
    /// Cierra el panel o la vista que haya. La ventana de Personalización no es asunto suyo.
    fn dismiss(&mut self, restore: bool) {
        self.on(false, |ui| ui.dismiss_float(restore))
    }
    fn dismiss_float(&mut self, restore: bool) {
        self.mind_hold();
        self.leave_page(None);
        self.menu.hide(restore);
        self.end_slide(false);
        self.untry(true);
        self.panel.moving = None;
        self.commit_text();
        self.commit_name();
        self.hide_hint();
        self.panel_in.set(false, false);
        self.view_in.set(false, false);
        self.panel_screen = None;
        self.networks = None;
        self.panel.networks.clear();
        self.tray = None;
        self.panel.rows.clear();
        let origin = self.origin.take();
        let had_focus = [self.popup as isize, self.view.hwnd as isize].contains(&active());
        visible(self.popup, false);
        self.view.close();
        self.voice_left();
        uia::touch(uia::PANEL);
        if restore && had_focus {
            if let Some(id) = origin {
                if active() != id.hwnd {
                    shell::focus(id, false);
                }
            }
        }
        self.mind_light()
    }
    fn panel(&mut self) {
        if self.in_view() {
            self.refill(false)
        } else {
            self.paint_panel()
        }
        self.echo()
    }
    /// Dibuja el de ahora, y solo ese. Cerrado soltó su lienzo: que el puntero salga o que llegue una
    /// miniatura después de cerrarlo no dibuja nada.
    fn paint_panel(&mut self) {
        if self.card.w <= 1 {
            return;
        }
        let _timing = measure::scope(2);
        self.panel.undo = self.history.can();
        if self.panel.page == Page::Settings && self.panel.section == section::ADVANCED {
            self.compat_seen()
        }
        self.panel.paint(&self.card, &self.t, &self.c);
        self.more_thumbs();
        self.more_images();
        self.melt(if self.framed { 3 } else { 2 }, &self.card);
        self.present_panel();
    }
    fn mix(&self, change: mixer::Change) {
        if let (Some(p), Some(s)) = (&self.player, self.panel.song()) {
            p.send(media::Order::Mix(s.app.clone(), change))
        }
    }
    fn sync_music(&mut self) {
        self.view.search.song = self.media.select(&self.c).cloned();
        self.panel.music = self.media.clone();
        self.panel.music.sessions.retain(|s| {
            !self
                .c
                .media_ignore
                .iter()
                .any(|app| app.eq_ignore_ascii_case(&s.app))
        });
    }
    fn open(&mut self, page: Page) {
        self.open_as(page, true)
    }
    /// `front`: se lleva el teclado.
    fn open_as(&mut self, page: Page, front: bool) {
        let _timing = measure::scope(4);
        if page.rows() {
            return self.open_window(page);
        }
        // Lo que se pide desde la ventana sale en su pantalla y a su altura.
        let from = (self.framed && active() == self.window as isize).then(|| self.window_spot());
        self.swap_to(false);
        if page == Page::Mind {
            self.mind.side.away = false
        } else {
            self.mind_hold()
        }
        self.end_slide(false);
        self.untry(true);
        self.commit_text();
        self.commit_name();
        self.hide_hint();
        let fresh = !self.opened();
        let animate = motion::allowed(&self.c);
        if self.panel_screen.is_none() && fresh && page != Page::Folder {
            let p = reader::anchor(self);
            self.panel_anchor = if self.l.edge.tall() { p.y } else { p.x };
            if let Some((screen, middle)) = from.filter(|f| f.0 != self.screen.0) {
                (self.panel_screen, self.panel_anchor) = (Some(screen), middle)
            }
        }
        self.peek.hide();
        let reads = page == Page::Tray && self.c.tray && self.compat.good(Part::Tray);
        self.tray = reads.then(|| tray::start(self.dock as isize));
        self.panel.rows.clear();
        let fg = active();
        if !self.own_window(fg) {
            self.origin = WindowId::get(fg);
            self.active = fg;
        }
        self.hover(None);
        if matches!(
            page,
            Page::Overview | Page::Apps | Page::Launcher | Page::Clips
        ) {
            return self.open_view(page, fresh);
        }
        self.leave_page(Some(page));
        self.panel.open(page);
        self.voice_left();
        if page == Page::Mind {
            self.fill_mind();
            self.pet_enter()
        }
        if matches!(page, Page::Calendar | Page::Agenda) {
            self.board_fill()
        }
        self.panel.undo = self.history.can();
        self.schedule_clock();
        self.sync_music();
        if page == Page::Media {
            self.panel.song_id = self.media.select(&self.c).map(|s| s.id.clone());
            self.mix(mixer::Change::Read)
        }
        self.enter_page(page);
        self.card_layout();
        self.networks = None;
        if page == Page::Network {
            self.scan();
        }
        if self.invalid {
            self.panel.status = tr!("Configuración inválida").into()
        }
        self.panel.paint(&self.card, &self.t, &self.c);
        self.more_thumbs();
        self.more_images();
        // Cambiar de pestaña no repite la entrada.
        if fresh || self.in_view() {
            self.panel_in.restart(animate);
            self.animate();
        }
        self.present_panel();
        visible(self.popup, true);
        if front {
            unsafe {
                SetForegroundWindow(self.popup);
                SetFocus(self.popup);
            }
        }
        self.view.close();
        self.mind_front();
        self.mind_light()
    }
    fn scan(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.networks = Some(rx);
        self.panel.status = tr!("Consultando redes…").into();
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let _ = tx.send(wifi::list());
            events::ready(dock);
        });
    }
    fn hover(&mut self, v: Option<f32>) {
        if self.m.hover != v {
            self.m.hover = v;
            self.wake_dock();
            // WM_TIMER cede ante el ratón: sin esto la ampliación se frena al recorrer el dock.
            if self.last.elapsed().as_millis() >= 8 {
                self.frame()
            }
        }
    }
    fn wake_dock(&mut self) {
        self.dock_busy = true;
        self.animate();
    }
    /// Un solo temporizador para todo. Volver a pedirlo no lo reinicia.
    fn animate(&mut self) {
        if !self.animating {
            self.animating = true;
            self.last = Instant::now();
            unsafe {
                timeBeginPeriod(1);
                SetTimer(self.dock, 2, 10, None);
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
        let moving = self.l.tick(&mut self.m, &self.c, dt) | self.m.settle(dt);
        if self.media_in.tick(dt) {
            self.topbar()
        }
        let entering = self.dock_in.tick(dt);
        // Un cuadro más al terminar: el último paso ajusta al valor exacto.
        if moving || self.dock_busy {
            self.render()
        } else if entering {
            self.present_dock()
        }
        self.dock_busy = moving;
        if entering && self.dock_in.gone() {
            visible(self.dock, false)
        }
        if self.panel_in.tick(dt) {
            self.present_panel()
        }
        if self.view_in.tick(dt) {
            self.present_view()
        }
        let rolling = self.scroll_view(dt);
        if self.hint_in.tick(dt) {
            self.present_hint()
        }
        self.osd_frame(dt);
        if let Some(g) = self.glow.as_mut().filter(|g| g.2 < 1.) {
            g.2 = (g.2 + dt / 0.09).min(1.);
            self.topbar()
        }
        let mut lighting = false;
        self.each(|ui| {
            if let Some(o) = ui.panel.over.as_mut().filter(|o| o.1 < 1.) {
                o.1 = (o.1 + dt / 0.09).min(1.);
                lighting |= o.1 < 1.;
                ui.paint_panel()
            }
        });
        if self.fade.is_some() {
            if self.fade.as_ref().is_some_and(|f| f.left() == 0.) {
                self.fade = None
            }
            self.repaint()
        }
        let resting = self.rest_frame(dt);
        let editing = self.editor.is_some() && self.settle_editor(dt);
        if editing {
            self.topbar()
        }
        let busy = moving
            || rolling
            || self.fade.is_some()
            || editing
            || resting
            || lighting
            || self.media_in.moving()
            || self.dock_in.moving()
            || self.panel_in.moving()
            || self.view_in.moving()
            || self.hint_in.moving()
            || self.pill.enter.moving()
            || self.glow.is_some_and(|g| g.2 < 1.);
        if !busy {
            self.animating = false;
            unsafe {
                KillTimer(self.dock, 2);
                timeEndPeriod(1);
            }
        }
    }
    /// Dibuja de nuevo lo que está a la vista.
    fn repaint(&mut self) {
        self.render();
        self.topbar();
        self.each(Self::paint_panel)
    }
    /// Vuelve a calcular los colores y funde del aspecto anterior al nuevo.
    fn recolor(&mut self) {
        let animate = motion::allowed(&self.c) && unsafe { IsWindowVisible(self.dock) } != 0;
        let old = animate.then(|| {
            let (now, other) = (self.card.snapshot(), self.away.card().snapshot());
            let [float, window] = if self.framed {
                [other, now]
            } else {
                [now, other]
            };
            [self.canvas.snapshot(), self.bar.snapshot(), float, window]
        });
        surfaces(&self.c);
        let own = self.painted();
        self.t = Theme::new(own.as_ref().unwrap_or(&self.c), &self.wall);
        draw::font(&self.t.font);
        self.look = (self.c.dark(), self.c.text());
        self.fade = old.map(|old| Fade {
            start: Instant::now(),
            old,
        });
        if self.fade.is_some() {
            self.animate()
        }
        self.dress_window();
        self.desk_repaint()
    }
    /// Windows o la hora pueden pedir otro modo u otro tamaño de texto.
    fn look_again(&mut self) {
        if self.look == (self.c.dark(), self.c.text()) {
            return;
        }
        self.recolor();
        self.layout();
        self.each(Self::card_layout);
        if self.in_view() {
            self.place_view();
            self.refill(false)
        }
        self.repaint();
    }
    /// Aplica una medida mientras se arrastra, sin escribir el archivo.
    fn slide(&mut self, p: POINT) {
        let Some((k, _)) = self.sliding else { return };
        let x = (p.x - self.pos.x) as f32 / self.panel_scale;
        if let Some(f) = self.panel.fraction(k, x) {
            self.slide_to(k, f)
        }
    }
    fn slide_to(&mut self, k: panel::Slider, f: f32) {
        let before = self.c.clone();
        match k {
            panel::Slider::Size(k) => {
                let mut c = before.clone();
                k.place(&mut c, f);
                self.follow(&before, &mut c);
                self.c = c
            }
            panel::Slider::Seek => {
                self.panel.destination = self.panel.song().map(|s| s.length * f as f64)
            }
            panel::Slider::App => self.mix(crate::mixer::Change::Set((100. * f).round() as u8)),
            panel::Slider::Option(i) => self.slide_option(i, f),
            panel::Slider::Tone(i) => self.tone(i, f),
            k => self.slide_control(k, f),
        }
        if self.c != before && matches!(k, panel::Slider::Size(_)) {
            self.resize();
        }
        self.panel();
    }
    /// Después de cambiar una medida sin guardarla.
    fn resize(&mut self) {
        surfaces(&self.c);
        self.t.retint(&self.c);
        draw::font(&self.t.font);
        self.look = (self.c.dark(), self.c.text());
        self.layout();
        self.render();
        self.topbar();
        // Cambiar el tamaño del panel bajo el puntero movería el propio deslizador.
        if self.sliding.is_none() {
            self.each(Self::card_layout)
        }
    }
    fn end_slide(&mut self, keep: bool) {
        let Some((slider, saved)) = self.sliding.take() else {
            return;
        };
        self.panel.held = None;
        unsafe {
            ReleaseCapture();
        }
        if let Some(v) = self.panel.destination.take().filter(|_| keep) {
            if let (Some(p), Some(s)) = (&self.player, self.panel.song()) {
                p.send(media::Order::Seek(s.id.clone(), v))
            }
        }
        if let Some(v) = self.panel.original_volume.take().filter(|_| !keep) {
            match slider {
                panel::Slider::App => self.mix(mixer::Change::Set(v)),
                k => self.slide_control(k, v as f32 / 100.),
            }
        }
        let chosen = std::mem::replace(&mut self.c, saved);
        if keep && chosen != self.c {
            self.save(chosen.clone())
        }
        // Cancelado o sin poder guardar: volver a lo que hay en el archivo.
        if self.c != chosen {
            self.tell_options(&chosen.scenes);
            self.resize();
        }
        if keep {
            self.card_layout();
            self.panel()
        }
    }
    fn nudge(&mut self, k: Knob, delta: i32) {
        let mut c = self.c.clone();
        if k == Knob::IslandTint && c.island.color == "bar" {
            // Igual a la barra no tiene opacidad propia: pedirla es querer un cristal.
            c.island.color = "glass".into();
            c.island.clear_up()
        }
        k.step(&mut c, delta);
        let before = self.c.clone();
        self.follow(&before, &mut c);
        if c != self.c {
            let burst = |(last, at): (Knob, Instant)| last == k && at.elapsed().as_millis() < 900;
            let record = !self.nudged.is_some_and(burst);
            self.keep(c, record);
            self.nudged = Some((k, Instant::now()))
        }
    }
    fn launch(&mut self, app: &Entry, elevated: bool) {
        if extras::is(&app.path) {
            return self.open_extra(&app.path);
        }
        // VEIL ya está abierto: lo que falta es su ventana.
        if shell::own(&app.path) {
            return self.open(Page::Settings);
        }
        if motion::allowed(&self.c) {
            self.m.hop = Some((app.key.clone(), 0.));
            self.wake_dock();
        }
        shell::execute(&app.path, elevated);
    }
    fn apply(&mut self, c: Config) {
        let switch = self.c.replace_taskbar != c.replace_taskbar;
        let rebind = self.c.hotkeys != c.hotkeys;
        let repin = self.c.sync_taskbar != c.sync_taskbar
            || self.c.pinned != c.pinned
            || self.c.hidden != c.hidden
            || self.c.order != c.order;
        shell::see(c.privacy.windows);
        let regroup = repin
            || self.c.group_windows != c.group_windows
            || self.c.names != c.names
            || self.c.privacy.windows != c.privacy.windows;
        let colors = |c: &Config| {
            (
                [&c.theme, &c.accent_from, &c.mode, &c.style, &c.seed].map(String::clone),
                [&c.light_from, &c.dark_from, &c.font].map(String::clone),
                (c.wallpaper, c.blur, c.ornament.clone()),
            )
        };
        let renamed = hooks::remember(&c.hooks.list);
        let recolor = colors(&self.c) != colors(&c);
        let resize = [knob::Knob::TextScale, knob::Knob::PanelScale]
            .iter()
            .any(|k| k.get(&self.c) != k.get(&c))
            || self.c.density != c.density
            || self.c.dock_edge != c.dock_edge
            || self.c.mind.side != c.mind.side
            || self.c.touch != c.touch;
        self.panel.saved = None;
        self.panel.factory = themes::reference(&c, &Config::factory());
        lang::set(&c.language);
        let before = std::mem::replace(&mut self.c, c);
        let reworded = before.language != self.c.language;
        if reworded {
            self.reword()
        }
        if recolor {
            self.recolor()
        }
        surfaces(&self.c);
        self.sync_music();
        self.sync_finder();
        self.schedule_clock();
        self.t.retint(&self.c);
        if switch {
            self.manage_taskbar();
        }
        if rebind {
            self.bind()
        }
        // Resolver accesos directos es lento: solo cuando cambian.
        if repin || reworded || renamed {
            self.pins = pins(&self.c, &self.data);
            self.sync_extras()
        }
        if regroup || reworded || renamed {
            self.sampler = Some(monitor::Sampler::new(self.dock as isize));
            self.apps = icons::named(shell::running(&self.pins, self.c.group_windows), &self.c);
            self.m.grow.clear();
        }
        self.look = (self.c.dark(), self.c.text());
        self.update_bars(display(self.c.monitor));
        self.layout();
        if resize {
            self.each(Self::card_layout)
        }
        self.render();
        self.island_start();
        self.pet_pick();
        self.topbar();
        show_bar(
            &self.metrics(self.scale),
            [self.top, self.fold],
            self.c.bar && (!self.c.reserve_bar || self.reservation.is_some()),
        );
        if self.c.osd != before.osd {
            self.control_changed()
        }
        if self.c.tiling != before.tiling {
            self.arrow_keys()
        }
        if self.c.rules != before.rules {
            self.rules_changed()
        }
        if self.c.spaces != before.spaces {
            self.fill_spaces()
        }
        if self.c.corners != before.corners {
            self.watch_corners()
        }
        if self.c.notices != before.notices {
            self.notices_changed()
        }
        if self.c.privacy != before.privacy {
            self.sync_player()
        }
        if self.c.hooks != before.hooks {
            self.hooks_changed()
        }
        if self.c.updates != before.updates {
            self.update_changed()
        }
        if self.c.mind != before.mind {
            self.mind_settings(&before.mind)
        }
        self.walls_changed(&before);
        self.desk_changed(&before);
        self.desk_moved()
    }
    /// Vuelve a leer lo que guarda textos ya escritos en el otro idioma.
    fn reword(&mut self) {
        self.fill_settings();
        self.dress_window();
        if !self.panel.back.scenes.is_empty() {
            self.find_scenes()
        }
        self.panel.status.clear();
        self.read_status()
    }
    fn set(&mut self, key: &str) {
        let mut c = self.c.clone();
        match key {
            "auto" | "always" | "never" => c.bar_media = key.into(),
            "glass" | "material" | "minimal" => {
                c.style = key.into();
                c.radius = match key {
                    "glass" => 22,
                    "minimal" => 12,
                    _ => 40,
                };
                c.opacity = if key == "glass" { 0.87 } else { 0.98 };
                c.blur |= key == "glass";
                self.replace(c);
                return;
            }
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
            _ => return,
        }
        self.save(c);
    }
    /// Estado del sistema ahora mismo, sin perder las medidas que toma el hilo aparte.
    fn read_status(&mut self) {
        let old = std::mem::take(&mut self.panel.system);
        self.panel.system = system::Status {
            cpu: old.cpu,
            memory: old.memory,
            ..system::Status::read(self.active)
        }
    }
    /// Alguna barra muestra CPU y memoria.
    fn needs_load(&self) -> bool {
        let shown = |key: &String| {
            let lists = modules::lists(&self.c, key);
            lists.iter().flatten().any(|id| id == Module::Load.id())
        };
        self.c.bar && (shown(&self.screen.1) || self.extra.iter().any(|e| shown(&e.key)))
            || self.stage_may(scene::Grant::System)
            || !self.desk.stages.is_empty()
    }
    fn action(&mut self, act: Action) {
        #[cfg(debug_assertions)]
        if check::refuses(&act) {
            return;
        }
        // Lo que se estaba probando con el puntero no es lo guardado.
        self.untry(!matches!(act, Action::Theme(_)));
        let act = match act {
            Action::Wall(w) => return self.wall(w),
            Action::Desk(what) => return self.desk_do(what),
            Action::Weather(what) => return self.weather_do(what),
            Action::Back if self.panel.page == Page::Backgrounds => {
                self.back_to_list();
                return;
            }
            act => act,
        };
        let Some(act) = self.adjust(act) else { return };
        let Some(act) = self.seek(act) else { return };
        match act {
            Action::Diagnostic => unsafe {
                let text = recovery::diagnostic(self);
                if MessageBoxW(
                    self.popup,
                    wide(&say!(
                        "{text}\n\n¿Copiar al portapapeles?",
                        "{text}\n\nCopy to the clipboard?"
                    ))
                    .as_ptr(),
                    wide(tr!("Diagnóstico de VEIL")).as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    self.panel.status = if recovery::copy(self.popup, &text) {
                        tr!("Diagnóstico copiado")
                    } else {
                        tr!("Portapapeles ocupado")
                    }
                    .into();
                    self.panel()
                }
            },
            Action::Disabled(_) => {}
            Action::Mind(what) => self.think(what),
            Action::Hook(what) => self.hook(what),
            Action::System(system::Command::Quick) => self.open(Page::Controls),
            Action::Connect(i) => {
                if let Some(n) = self.panel.networks.get(i) {
                    self.panel.status = if wifi::connect(n).is_ok() {
                        tr!("Conexión solicitada · actualizá para verificar").into()
                    } else {
                        tr!("Windows no pudo conectar").into()
                    };
                    self.panel();
                }
            }
            Action::ShowTaskbar => {
                self.restore_windows();
                self.dismiss(false)
            }
            Action::System(command) => {
                self.give_way(true);
                match system::held() {
                    None => {
                        command.invoke();
                    }
                    Some(key) => {
                        // Quien dicta mantiene una tecla: se abre al soltarla, sin frenar nada.
                        self.waiting = Some((command, Instant::now()));
                        self.tell(
                            "\u{e765}",
                            &say!("Se abre al soltar {key}", "Opens when you release {key}"),
                            None,
                        );
                        unsafe {
                            SetTimer(self.dock, system::HELD, 40, None);
                        }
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
            Action::TrayIcons => {
                if self.overflow.is_some() {
                    return;
                }
                if !self.c.tray
                    || !self.compat.good(Part::Tray)
                    || paths::isolated()
                    || paths::tame()
                {
                    return self.open(Page::Tray);
                }
                let h = self
                    .extra
                    .iter()
                    .find(|e| Some(e.display.id) == self.panel_screen)
                    .map_or(self.top, |e| e.hwnd);
                let Some((at, scale)) = self.bar_place(h) else {
                    return;
                };
                let work = self
                    .extra
                    .iter()
                    .find(|e| e.hwnd == h)
                    .map_or(self.work, |e| e.display.work);
                let metrics = self.metrics(scale);
                let gap = metrics.px(6);
                let center = if self.panel_screen.is_some() {
                    self.panel_anchor
                } else {
                    work.right - gap
                };
                let area = [
                    work.left + gap,
                    work.top.max(at.y + metrics.reserve()) + gap,
                    work.right - gap,
                    work.bottom - gap,
                    center,
                ];
                self.dismiss(false);
                self.overflow = Some(tray::show(self.dock as isize, area));
            }
            Action::Tray(index, menu) => {
                let session = self.tray.take();
                self.dismiss(false);
                if let Some(s) = session {
                    let _ = s.select.send((self.panel.revision, index, menu));
                }
            }
            Action::Scroll(delta) => {
                self.panel.keyboard = None;
                self.panel.pressed = None;
                self.panel.scroll_by(match self.panel.page {
                    Page::Network => delta * 48,
                    page if page.scrolls() => delta * 72,
                    _ => delta * 25,
                });
                self.panel();
            }
            Action::Volume(delta) => self.volume(delta),
            Action::Page(page) => self.open(page),
            Action::Error => {
                if let Some(error) = &self.panel.error {
                    unsafe {
                        MessageBoxW(
                            self.popup,
                            wide(error).as_ptr(),
                            wide(tr!("Configuración de VEIL")).as_ptr(),
                            MB_ICONERROR,
                        );
                    }
                }
            }
            Action::Recover(reset) => {
                let result = if reset {
                    Config::parse(include_str!("../config.example.toml"))
                } else {
                    config::load_file(&config::backup(), false)
                };
                match result.and_then(|mut c| {
                    c.protect();
                    c.save()?;
                    Ok(c)
                }) {
                    Ok(c) => {
                        self.invalid = false;
                        self.panel.error = None;
                        self.apply(c);
                        self.open(Page::Settings)
                    }
                    Err(e) => {
                        self.panel.error = Some(e);
                        self.action(Action::Error)
                    }
                }
            }
            Action::Toggle(toggle) => {
                let mut c = self.c.clone();
                toggle.flip(&mut c);
                self.save(c)
            }
            Action::Preference(key) => self.set(key),
            Action::Step(k, delta) => self.nudge(k, delta),
            Action::Shortcuts => {
                let already = self.window_on()
                    && self.on_page(Page::Settings)
                    && self.panel.section == section::KEYS;
                self.panel.help_keys = !already || !self.panel.help_keys;
                self.panel.section = section::KEYS;
                self.open(Page::Settings)
            }
            Action::Reach => self.reach_enter(),
            Action::Privacy(what) => self.privacy_do(what),
            Action::Read(paper) => {
                // Se vuelve a escribir cada vez: el de otra versión diría otra cosa.
                let file = paths::root().join("cache").join(paper.file());
                let done = std::fs::create_dir_all(file.parent().unwrap())
                    .and_then(|_| std::fs::write(&file, paper.text()));
                match done {
                    Ok(()) if paths::isolated() => {
                        self.panel.status = tr!("No se abre en prueba").into()
                    }
                    Ok(()) => {
                        let _ = std::process::Command::new("notepad.exe").arg(file).spawn();
                    }
                    Err(e) => {
                        self.panel.status = say!("No se pudo abrir · {e}", "Couldn’t open · {e}")
                    }
                }
                self.panel()
            }
            Action::DataFolder => {
                let file = paths::config().display().to_string();
                self.action(Action::Reveal(file))
            }
            Action::Record(id) => {
                if paths::isolated() {
                    self.panel.status = tr!("Atajos desactivados en prueba").into()
                } else {
                    self.panel.recording = Some(id);
                    self.panel.status = tr!("Esc para cancelar").into()
                }
                self.panel()
            }
            Action::ClearKey(id) => {
                if !paths::isolated() {
                    let mut c = self.c.clone();
                    if id == hotkey::ENTER {
                        // Vacía: si faltara, volvería la de fábrica.
                        c.hotkeys.insert(id.into(), String::new());
                    } else {
                        c.hotkeys.remove(id);
                    }
                    self.save(c)
                }
            }
            Action::Align(side) => {
                let mut c = self.c.clone();
                c.alignment = side.into();
                self.save(c)
            }
            Action::Margin(air) => {
                let mut c = self.c.clone();
                c.margin = air;
                self.save(c)
            }
            Action::Shape(shape) => {
                let mut c = self.c.clone();
                c.bar_shape = shape.into();
                self.save(c)
            }
            Action::Notice(what) => self.notice(what),
            Action::Island(what) => self.island(what),
            Action::Space(what) => self.space(what),
            Action::Blue(what) => self.blue(what),
            Action::Eject(id) => self.eject(&id),
            Action::Output(id) => self.choose_output(&id),
            Action::Rule(what) => self.rule(what),
            Action::Extra(what) => self.extra(what),
            Action::Short(what) => self.short(what),
            Action::Unquiet(i) => self.unquiet(i),
            Action::Windows(what) => self.compat_do(what),
            Action::Update(what) => self.update_do(what),
            Action::Agenda(what) => self.agenda_do(what),
            Action::Welcome(what) => self.welcome_do(what),
            Action::Light(delta) => self.brighten(delta),
            Action::Quick(what) => self.quick(what),
            Action::Player(o) => {
                if matches!(o, media::Order::Next(_) | media::Order::Previous(_)) {
                    self.skipping()
                }
                if let media::Order::Choose(id) = &o {
                    self.panel.song_id = id.clone();
                    self.mix(mixer::Change::Read)
                }
                if let Some(p) = &self.player {
                    p.send(o)
                }
            }
            Action::Media(k) => unsafe {
                keybd_event(k, 0, 0, 0);
                keybd_event(k, 0, KEYEVENTF_KEYUP, 0);
            },
            Action::Exit => unsafe { PostQuitMessage(0) },
            Action::Close => self.close(),
            Action::Window(what) => self.window_do(what),
            Action::Focus(id) if !id.valid() => {
                self.apps = icons::named(shell::running(&self.pins, self.c.group_windows), &self.c);
                self.layout();
                self.render();
                self.panel();
            }
            a => {
                self.give_way(false);
                match a {
                    Action::Launch(path) => shell::launch(&path),
                    Action::Focus(id) => shell::focus(id, false),
                    Action::Edit if !paths::tame() => {
                        let _ = std::process::Command::new("notepad.exe")
                            .arg(paths::config())
                            .spawn();
                    }
                    _ => {}
                }
            }
        }
    }
    /// Lo pedido con una tecla apretada, cuando se suelta. Si pasa mucho, ya no interesa.
    fn after_keys(&mut self) {
        let late = self.waiting.is_none_or(|w| w.1.elapsed().as_secs() >= 20);
        if !late && system::held().is_some() {
            return;
        }
        unsafe {
            KillTimer(self.dock, system::HELD);
        }
        if let Some((command, _)) = self.waiting.take().filter(|_| !late) {
            command.invoke();
        }
    }
    /// Menú de lo que hay bajo el puntero en el dock.
    fn dock_menu(&mut self, hit: Hit) {
        let (kind, rows, app) = match hit {
            Hit::Logo => ("flower", menus::flower(&self.c, &profiles::list()), None),
            Hit::Clock => ("clock", menus::clock(&self.c), None),
            Hit::None => ("dock_back", menus::dock_back(&self.c), None),
            Hit::App(i) => {
                let Some(app) = self.apps.get(i).cloned() else {
                    return;
                };
                if extras::is(&app.path) {
                    ("", self.extra_menu(&app), None)
                } else {
                    ("dock", self.application_menu(&app), Some(app))
                }
            }
        };
        // Sale del icono pulsado, por encima del fondo del dock aunque esté ampliado.
        let rest = self.dock_rest();
        let (edge, o) = (self.l.edge, self.dock_origin);
        let anchor = match self.l.slot(&self.m, hit) {
            Some([x, y, w, h]) => [o.x + x, o.y + y, w, h],
            None if edge.tall() => [rest.left, cursor().y, rest.right - rest.left, 0],
            None => [cursor().x, rest.top, 0, rest.bottom - rest.top],
        };
        let from = menu::Origin {
            anchor,
            side: edge.inward(),
            monitor: self.screen.0,
            over: false,
        };
        self.hover(None);
        self.open_menu(kind, rows, app, from)
    }
    fn click(&mut self, hit: Hit, right: bool) {
        self.swap_to(false);
        self.panel_screen = None;
        self.peek.hide();
        if right {
            return self.dock_menu(hit);
        }
        match hit {
            Hit::Logo => self.flower(),
            Hit::Clock if self.m.under.is_some() => self.open(Page::Timer),
            Hit::Clock => self.open(Page::Calendar),
            Hit::App(i) => {
                let Some(app) = self.apps.get(i).cloned() else {
                    return;
                };
                let held = |key: u16| unsafe { GetKeyState(key as i32) } < 0;
                let (shift, ctrl) = (held(VK_SHIFT), held(VK_CONTROL));
                if shift {
                    self.launch(&app, ctrl);
                } else if ctrl || app.windows.len() > 1 {
                    match shell::cycle(&app.windows, active()) {
                        Some(id) => shell::focus(id, false),
                        None if app.windows.is_empty() => self.launch(&app, false),
                        None => self.dock_menu(hit),
                    }
                } else if let Some(win) = app.windows.first() {
                    shell::focus(win.id, true)
                } else {
                    self.launch(&app, false)
                }
            }
            Hit::None => self.click_away(),
        }
    }
    /// Un clic en un lugar vacío del dock o de la barra. Esas ventanas no toman el foco: sin esto,
    /// lo abierto seguiría ahí.
    fn click_away(&mut self) {
        if self.floating() && !self.stays() {
            self.close()
        }
    }
    /// Un control de la barra, con el botón que se soltó. Sin control, el fondo.
    fn bar_click(&mut self, h: HWND, target: Option<bar::Target>, button: u32, p: POINT) {
        let own = |field: fn(&modules::Options) -> &String| {
            let t = target.as_ref()?;
            catalog::action(field(self.c.modules.get(t.module.id())?))
        };
        let action = match button {
            WM_LBUTTONUP => target.as_ref().map(|t| t.left.clone()),
            WM_MBUTTONUP => own(|o| &o.middle),
            _ => own(|o| &o.right),
        };
        if button == WM_RBUTTONUP && action.is_none() || action == Some(Action::Menu) {
            return self.bar_menu(h, target, p);
        }
        if let Some(a) = action {
            self.bar_run(
                h,
                a,
                target.map_or(p.x, |t| self.bar_left(h) + t.x + t.w / 2),
            )
        } else if button == WM_LBUTTONUP {
            self.click_away()
        }
    }
    fn bar_left(&self, h: HWND) -> i32 {
        self.bar_place(h).map_or(self.work.left, |b| b.0.x)
    }
    fn bar_run(&mut self, h: HWND, a: Action, center: i32) {
        let screen = Some(self.bar_monitor(h));
        self.swap_to(false);
        if let Action::Page(page) = a {
            if page.rows() {
                self.panel_screen = screen;
                return self.toggle_window(page);
            }
            // El mismo botón cierra lo que abrió, aunque adentro se haya pasado a otra página.
            let shown = self.float_on();
            let same = (self.panel_anchor, self.panel_screen) == (center, screen);
            if self.showing(page) || shown && (page == self.panel.page || same) {
                self.close();
                return;
            }
        }
        self.panel_anchor = center;
        self.panel_screen = screen;
        self.action(a)
    }
    fn bar_menu(&mut self, h: HWND, target: Option<bar::Target>, p: POINT) {
        let Some((at, scale)) = self.bar_place(h) else {
            return;
        };
        let monitor = self.bar_monitor(h);
        let (kind, rows) = match target.as_ref().map(|t| t.module) {
            Some(Module::Clock | Module::Zone) => ("clock", menus::clock(&self.c)),
            Some(Module::Sound) => ("sound", menus::sound()),
            Some(Module::Music) => ("media", menus::media(&self.c, &self.media)),
            Some(Module::Network) => ("net", menus::net()),
            Some(Module::Battery) => ("battery", menus::battery()),
            Some(Module::Load) => ("load", menus::load()),
            None => {
                let extra = self.extra.iter().find(|e| e.hwnd == h);
                let key = extra.map_or(&self.screen.1, |e| &e.key);
                ("bar_back", menus::bar_back(&self.c, key))
            }
            // El resto conserva su segunda acción.
            Some(_) => {
                let t = target.unwrap();
                return self.bar_run(h, t.right, at.x + t.x + t.w / 2);
            }
        };
        let (x, w) = target.map_or((p.x, 0), |t| (at.x + t.x, t.w));
        let from = menu::Origin {
            anchor: [x, at.y, w, self.metrics(scale).reserve()],
            side: menu::Side::Below,
            monitor,
            over: false,
        };
        self.open_menu(kind, rows, None, from)
    }
    /// `up` es 1 hacia arriba y −1 hacia abajo.
    fn bar_wheel(&mut self, target: &bar::Target, up: i32) {
        let own = self.c.modules.get(target.module.id());
        match own.and_then(|o| catalog::action(&o.wheel)) {
            Some(Action::Step(k, _)) => self.nudge(k, up),
            Some(Action::Volume(_)) => self.action(Action::Volume(2 * up)),
            Some(_) => {}
            None if target.module == Module::Sound => self.action(Action::Volume(2 * up)),
            None if target.module == Module::Music => {
                if let (Some(player), Some(s)) = (&self.player, &self.last_music) {
                    let change = mixer::Change::Step(up * 2);
                    player.send(media::Order::Mix(s.app.clone(), change))
                }
            }
            None => {}
        }
    }
    fn app_command(&mut self, app: Entry, cmd: u32) {
        match cmd {
            1 => self.launch(&app, false),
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
                    let Some(path) = search::pin(&self.view.search, &app) else {
                        self.view.note =
                            tr!("Windows no da una ruta fija para esta aplicación").into();
                        return self.panel();
                    };
                    c.hidden.retain(|s| *s != app.path && *s != path);
                    if !self.pins.iter().any(|a| a.path == path) {
                        c.pinned.push(path)
                    }
                }
                self.save(c);
            }
            4 => self.open(Page::Settings),
            5..=8 => {
                for w in app.windows {
                    if w.id.valid() {
                        shell::control(w.id, cmd as usize)
                    }
                }
            }
            9 => self.launch(&app, true),
            10 => {
                if let Some(parent) = std::path::Path::new(&app.path).parent() {
                    shell::launch(&parent.to_string_lossy())
                }
            }
            _ => {}
        }
    }
    fn second(&mut self) {
        if self.music_visible != self.music_visible() {
            self.topbar()
        }
        if self.opened() && self.panel.page == Page::Media {
            if self.panel.song().is_none() {
                if self
                    .panel
                    .missing
                    .get_or_insert_with(Instant::now)
                    .elapsed()
                    .as_secs()
                    >= 3
                {
                    self.dismiss(true)
                }
            } else {
                self.panel.missing = None;
                if self.sliding.is_none() {
                    self.mix(mixer::Change::Read);
                    self.panel()
                }
            }
        }
        let progress = self.last_music.as_ref().is_some_and(|s| {
            s.playing
                && s.length > 0.
                && std::iter::once(&self.targets)
                    .chain(self.extra.iter().map(|e| &e.targets))
                    .any(|t| {
                        t.progress.is_some_and(|(width, old)| {
                            (width as f64 * s.at(Instant::now()) / s.length) as i32 != old
                        })
                    })
        });

        if progress || self.c.seconds {
            self.topbar()
        }
        self.schedule_clock();
    }
    fn schedule_clock(&self) {
        events::second(
            self.dock,
            self.c.seconds
                || self.last_music.is_some()
                || self.opened() && self.panel.page == Page::Media,
        );
    }
    fn results(&mut self) -> bool {
        let mut dirty = false;
        if let Some(ok) = self.overflow.as_ref().and_then(|r| r.try_recv().ok()) {
            self.overflow = None;
            if !ok && !self.floating() {
                self.open(Page::Tray);
                self.announce(tr!("Windows no pudo abrir los iconos de la bandeja"));
            }
        }
        dirty |= self.guard_ended();
        if let Some(result) = self.networks.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.networks = None;
            self.panel.pressed = None;
            self.panel.keyboard = None;
            self.panel.status = match result {
                Ok(v) => {
                    let count = v.len();
                    self.panel.networks = v;
                    say!("{count} redes disponibles", "{count} networks available")
                }
                Err(5) => tr!("Windows requiere permiso de ubicación para Wi-Fi").into(),
                Err(_) => tr!("Wi-Fi no disponible").into(),
            };
            dirty = true;
        }
        if let Some((version, rows)) = self.tray.as_ref().and_then(|s| s.rows.try_recv().ok()) {
            self.panel.revision = version;
            self.panel.pressed = None;
            self.panel.rows = rows;
            self.panel.keyboard = None;
            dirty = true;
        }
        dirty |= self.sources_ready();
        dirty |= self.compat_ready();
        dirty |= self.welcome_ready();
        dirty |= self.wipe_ready();
        dirty |= self.colors_ready();
        dirty |= self.hero_ready();
        dirty |= self.file_answer();
        dirty |= self.walls_ready();
        self.desk_ready();
        self.rest_ready();
        self.control_ready();
        dirty |= self.notices_ready();
        dirty |= self.agenda_ready();
        dirty |= self.weather_ready();
        dirty |= self.mind_ready();
        self.voice_ready();
        dirty |= self.hooks_ready();
        dirty |= self.update_ready();
        self.island_ready();
        self.spaces_ready();
        self.extras_ready();
        dirty |= self.panel.icons.settle();
        dirty
    }
    fn refresh(&mut self) {
        if self.music_visible != self.music_visible() {
            self.topbar()
        }

        self.drag_tick();
        self.ticks = self.ticks.wrapping_add(1);
        let mut dirty = false;
        dirty |= self.results();
        self.taskbar_tick();
        self.sources.apps.tick(self.dock as isize);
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
            self.card_layout();
            if self.in_view() {
                self.place_view()
            }
            dirty = true;
        }
        if self.sliding.is_none() && self.panel.saved.is_none() {
            let valid = Config::load();
            self.panel.error = valid.as_ref().err().cloned();
            if valid.is_ok() && self.invalid {
                self.panel.status = config::warning()
            }
            if valid.is_err() != self.invalid {
                self.invalid = valid.is_err();
                dirty = true
            }
            if let Ok(c) = valid {
                if c != self.rules.plain(&self.c) {
                    let c = self.rules.dressed(&c);
                    // El archivo cambió por fuera: deshacer pisaría esa edición.
                    self.history.clear();
                    self.apply(c);
                    dirty = true
                }
            }
            let wall = draw::wallpaper();
            let modified = stamp(&wall);
            if self.wall != wall
                || self.t.glass != surfaces(&self.c)
                || self.modified != modified
                || self.t.contrast != Theme::contrast()
            {
                self.wall = wall;
                self.modified = modified;
                self.recolor();
                dirty = true;
            }
            if self.c.sync_taskbar {
                let data = compat::favorites();
                if data != self.data {
                    self.data = data;
                    self.pins = pins(&self.c, &self.data);
                    self.sampler = Some(monitor::Sampler::new(self.dock as isize));
                    dirty = true
                }
            }
        }
        if self.c.mode == "schedule" {
            self.look_again()
        }
        self.moment_tick();
        self.stage_tick();
        self.desk_moved();
        self.desk_refresh();
        self.rest_idle();
        self.rules_tick();
        self.agenda_tick();
        self.weather_tick();
        self.update_pulse();
        self.island_pulse();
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
            && self.floating()
            && !self.stays()
            && !self.own_window(fg)
            && fg != self.view.hwnd as isize
            && fg != 0
        {
            self.dismiss(false)
        }
        self.mind_tick();
        let now = dock::time();
        if now != self.clock {
            self.clock = now;
            dirty = true
        }
        if fg != self.active && !self.taken() {
            self.active = fg;
            if self.pinned() && !self.own_window(fg) {
                self.origin = WindowId::get(fg)
            }
            dirty = true
        }
        if let Some(worker) = &self.sampler {
            let load = self.needs_load();
            worker.sample(&self.pins, self.c.group_windows, self.active, load)
        }
        let before = self.m.attention.len();
        self.m.attention.retain(|id| id.hwnd != fg && id.valid());
        dirty |= before != self.m.attention.len();
        self.edge_tick();
        if let Some(id) = self.editor.as_ref().map(|e| e.monitor) {
            if !self.c.bar || !displays().iter().any(|d| d.id == id) {
                self.close_editor(false)
            }
        }
        if dirty {
            self.render()
        }
        if dirty {
            self.topbar();
            if self.opened() {
                self.panel()
            }
        }
        self.quiet_look()
    }
    fn fast_tick(&mut self) {
        self.each(|ui| {
            if ui.panel.fading() {
                ui.paint_panel()
            }
        });
        self.show_hint();
        self.island_blur();
        self.desk_fast();
        self.control_fast();
        self.stage_tick();
        let fg = active();
        // Mientras se recorre la barra sigue activa la ventana de la persona.
        let own = self.is_bar(fg as HWND) || fg == self.dock as isize;
        let changed = fg != self.active && !self.taken() && fg != 0 && !own;
        if changed {
            self.active = fg;
            if self.pinned() && !self.own_window(fg) {
                self.origin = WindowId::get(fg)
            }
        }
        self.mind_front();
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
            let apps = icons::named(apps, &self.c);
            if self.apps != apps && self.pressed.is_none() {
                let resize = self.apps.len() != apps.len();
                self.m.arrive(
                    &self.apps,
                    &apps,
                    motion::allowed(&self.c) && !self.dodge.hidden(),
                );
                self.apps = apps;
                self.wake_dock();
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
        self.quiet_look()
    }
    /// Sitio del dock en pantalla cuando está quieto, aunque ahora esté oculto.
    fn dock_rest(&self) -> RECT {
        let (r, o) = (self.l.rest(), self.dock_origin);
        RECT {
            left: o.x + r.left,
            top: o.y + r.top,
            right: o.x + r.right,
            bottom: o.y + r.bottom,
        }
    }
    /// Si el puntero está en el borde que lo hace volver y si se lo está usando.
    fn beckoned(&self) -> (bool, bool) {
        let px = |v: f32| (v * self.scale).round() as i32;
        // Se mira como si el dock estuviera abajo.
        let edge = self.l.edge;
        let (p, dock) = (cursor(), edge.flat_rect(self.dock_rest()));
        let [x, y, ..] = edge.flat([p.x, p.y, 1, 1], 0);
        let (work, bounds) = (edge.flat_rect(self.work), edge.flat_rect(self.bounds));
        // Con el borde de la pantalla el puntero se frena solo: bastan dos píxeles.
        let strip = if work.bottom == bounds.bottom && !self.dock_shared {
            2
        } else {
            7
        };
        let end = if self.guard.is_some() || self.dock_slot.is_some() {
            bounds.bottom
        } else {
            work.bottom
        };
        let near = px(10.);
        let over = !self.dodge.hidden()
            && (self.m.hover.is_some()
                || (dock.left - near..dock.right + near).contains(&x)
                    && (dock.top - near..end).contains(&y));
        // Un panel de la barra no necesita el dock, salvo para verlo mientras se ajusta.
        let screen = if self.framed {
            self.away.screen()
        } else {
            self.panel_screen
        };
        let panel = self.menu.opened()
            || self.floating() && !self.mind_docked() && screen.is_none()
            || self.window_shows_dock();
        let edge = (work.left..work.right).contains(&x) && (work.bottom - strip..end).contains(&y);
        let used = over
            || panel
            || self.peek.shown()
            || self.pressed.is_some()
            || self.hello.is_some_and(|t| t.elapsed() < GREETING)
            || self.reach.is_some_and(|r| r.0 == self.dock as isize);
        (edge, used)
    }
    fn scene(&self, full: bool) -> Scene {
        let (edge, used) = self.beckoned();
        let slack = (4. * self.scale).round() as i32;
        let mut windows = self.apps.iter().flat_map(|a| &a.windows);
        Scene {
            full,
            covered: self.c.auto_hide
                && windows.any(|w| {
                    shell::frame(w.id).is_some_and(|r| dodge::covers(&self.dock_rest(), &r, slack))
                }),
            edge,
            shared: self.dock_shared,
            dragging: unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } < 0,
            used,
        }
    }
    /// Una aplicación ocupa toda la pantalla del dock.
    fn filled(&self) -> bool {
        let mut b = self.bounds;
        if self.quiet.on() {
            // Un juego puede cambiar la resolución mientras no se miran las pantallas.
            let now = displays().into_iter().find(|d| d.id == self.screen.0);
            b = now.map_or(b, |d| d.bounds)
        }
        self.fills(b)
    }
    fn edge_tick(&mut self) {
        let full = self.filled();
        if std::mem::replace(&mut self.full, full) != full {
            self.island_changed();
            self.watch_edge()
        }
        let mut scene = self.scene(full);
        // Vuelve al acercar el puntero, como cuando lo tapa una ventana.
        scene.covered |= self.rules.hides_dock();
        if self.dodge.step(scene, Instant::now()) {
            let hide = self.dodge.hidden();
            // Un juego a pantalla completa no espera a ninguna animación.
            self.dock_in.set(!hide, !full && motion::allowed(&self.c));
            if !hide {
                self.render();
                visible(self.dock, true)
            } else {
                // Oculto no recibe el aviso de salida del ratón.
                self.m.hover = None;
                if self.dock_in.gone() {
                    visible(self.dock, false)
                }
            }
            self.animate();
            self.watch_edge()
        }
        unsafe {
            KillTimer(self.dock, 8);
            if let Some(wait) = self.dodge.pending() {
                SetTimer(self.dock, 8, wait, None);
            }
        }
        let room = !self.c.reserve_bar
            || self
                .reservation
                .as_ref()
                .is_some_and(|s| s.settled(self.work));
        show_bar(
            &self.metrics(self.scale),
            [self.top, self.fold],
            self.c.bar && !full && room,
        );
    }
    /// Escondido, el dock no recibe el puntero: se mira si llegó al borde. Solo eso, porque pasa todo
    /// el tiempo que haya una ventana encima; lo demás espera a la revisión de siempre.
    pub fn watch_edge(&self) {
        unsafe {
            if self.dodge.hidden() && !self.full {
                SetTimer(self.dock, EDGE, 40, None);
            } else {
                KillTimer(self.dock, EDGE);
            }
        }
    }
    fn edge_look(&mut self) {
        let (edge, used) = self.beckoned();
        if edge || used {
            self.edge_tick()
        }
    }
    pub fn edge_again(&mut self) {
        self.edge_tick()
    }
    fn native_menu(&mut self) {
        let mut items = vec![];
        let owner = if self.in_view() {
            for (label, page) in [
                (tr!("Ajustes"), Page::Settings),
                (tr!("Sistema"), Page::System),
                (tr!("Bandeja"), Page::Tray),
                (tr!("Calendario"), Page::Calendar),
            ] {
                items.push((label.to_owned(), Action::Page(page)))
            }
            items.extend(self.view_items());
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
                    MF_STRING
                        | if matches!(items[i].1, Action::Disabled(_)) {
                            MF_GRAYED
                        } else {
                            0
                        },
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
    /// Atiende un mensaje en el panel que le toca y deja elegido el que corresponde después.
    fn handle(&mut self, msg: &MSG) -> bool {
        if msg.hwnd != self.window {
            let float = [self.float, self.view.hwnd].contains(&msg.hwnd);
            self.swap_to(!float && self.resting());
            let done = self.receive(msg);
            self.swap_to(self.resting());
            return done;
        }
        let own = match frame::plain(msg) {
            Ok(own) => own,
            Err(done) => return done,
        };
        self.swap_to(true);
        let done = match own.message {
            frame::SIZED => {
                self.window_sized();
                true
            }
            frame::CLOSED => {
                self.shut_window();
                true
            }
            frame::TURNED => {
                self.window_turned();
                true
            }
            _ => self.receive(&own),
        };
        self.swap_to(self.resting());
        // Que el puntero pase también le interesa a Windows: ofrece sus mosaicos sobre «Ampliar».
        done && !frame::passing(msg.message)
    }
    fn receive(&mut self, msg: &MSG) -> bool {
        if self.rest_input(msg)
            || self.menu_input(msg)
            || self.editor_input(msg)
            || self.island_input(msg)
            || self.reach_input(msg)
            || self.desk_input(msg)
        {
            return true;
        }
        if msg.hwnd == self.popup
            && matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN)
            && self.panel.recording.is_some()
        {
            let key = msg.wParam as u16;
            if key == VK_ESCAPE {
                self.panel.recording = None;
                self.panel.status.clear()
            } else if let Some(value) = hotkey::capture(key) {
                let mut c = self.c.clone();
                c.hotkeys
                    .insert(self.panel.recording.take().unwrap().into(), value);
                match hotkey::validate(&c.hotkeys) {
                    Err(e) => self.panel.status = e,
                    Ok(()) => {
                        self.binding.update(self.dock, &c.hotkeys);
                        if self.binding.conflict {
                            self.panel.status = tr!("Atajo ocupado").into()
                        } else {
                            self.save(c)
                        }
                        self.bind();
                    }
                }
            }
            self.panel();
            return true;
        }
        if msg.message == WM_APP + 3
            && msg.hwnd == self.view.hwnd
            && unsafe { GetCapture() } != self.view.hwnd
        {
            // Otra ventana se quedó con el puntero: lo arrastrado vuelve a su lugar.
            if self.view.board.drag.take().is_some_and(|d| d.moving) {
                self.view.calm();
                self.draw_view()
            }
            return true;
        }
        if msg.message == WM_APP + 3
            && msg.hwnd == self.popup
            && unsafe { GetCapture() } != self.popup
        {
            self.drop_row(false);
            self.note_touch(desk::Touch::Lost, (0, 0));
            self.board_touch(desk::Touch::Lost, (0, 0));
            self.mind_touch(desk::Touch::Lost, (0, 0));
            self.end_slide(self.panel.held != Some(panel::Slider::Seek));
            return true;
        }
        if msg.message == events::SYSTEM {
            let old = self.sleep_mask;
            if msg.lParam != 0 {
                self.sleep_mask |= msg.wParam
            } else {
                self.sleep_mask &= !msg.wParam
            }
            if old == 0 && self.sleep_mask != 0 {
                events::pause(events::Pause::Asleep);
                self.rest_sleep();
                self.view.search.clips.forget();
                self.voice_hush();
                self.halt(tr!("Cerrada con la sesión bloqueada"))
            } else if old != 0 && self.sleep_mask == 0 {
                if self.quiet.on() {
                    events::pause(events::Pause::Quiet);
                    self.tempo_wait();
                    self.quiet_look()
                } else {
                    self.wake()
                }
            }
            return true;
        }
        if self.sleep_mask != 0
            && msg.message != WM_CLOSE
            && !(msg.message == WM_TIMER && matches!(msg.wParam, 9 | short::AWAKE | update::TICK))
        {
            return true;
        }
        if self.quiet.on() && self.hushed(msg) {
            return true;
        }
        if msg.message == island::FRAME {
            self.island_frame();
            return true;
        }
        if msg.message == island::DROPPED {
            self.island_dropped();
            self.mind_dropped();
            return true;
        }
        if msg.message == WM_TIMER && msg.hwnd == self.dock && self.island_timer(msg.wParam) {
            return true;
        }
        if msg.message == WM_TIMER && msg.hwnd == self.dock && msg.wParam == mascot::stage::TIMER {
            self.pet_frame();
            return true;
        }
        if msg.message == events::CHANGE {
            if !self.queued {
                self.queued = true;
                unsafe {
                    SetTimer(self.dock, 10, 50, None);
                }
            }
            return true;
        }
        if msg.message == events::RESULT {
            let changed = self.results();
            self.fast_tick();
            if changed && self.opened() {
                self.panel()
            }
            return true;
        }
        if msg.message == HELLO {
            self.hello = Some(Instant::now());
            self.edge_tick();
            // Abrir VEIL otra vez, con VEIL en marcha, es querer ver su ventana.
            if msg.wParam == SHOW {
                self.open(Page::Settings)
            }
            return true;
        }
        if msg.message == events::APPS {
            self.sources.apps.touched();
            return true;
        }
        if msg.message == extras::CHANGED {
            self.look_at_bin();
            return true;
        }
        if msg.message == view::CLIPBOARD {
            self.view.search.clips.changed();
            return true;
        }
        if msg.message == events::LOOK {
            self.look_again();
            return true;
        }
        if msg.message == taskbar::KEY && msg.hwnd == self.dock {
            self.taskbar_key(msg.wParam);
            return true;
        }
        if msg.message == events::SHELL {
            unsafe {
                DeregisterShellHookWindow(self.dock);
                RegisterShellHookWindow(self.dock);
            }
            self.reservation = None;
            self.dock_slot = None;
            for e in &mut self.extra {
                e.slot = None
            }
            self.data = compat::favorites();
            self.pins = pins(&self.c, &self.data);
            self.taskbar_again();
            self.compat_start();
            self.watch_apps();
            self.refresh();
            self.topbar();
            return true;
        }
        if msg.message == media::UPDATE {
            if let Some(p) = &self.player {
                let old = self.panel.size();
                self.media = p.read();
                self.sync_music();
                if self.stage_may(scene::Grant::Media) {
                    self.stage.music(self.media.select(&self.c))
                }
                self.desk_music();
                self.rest_music();
                self.song_changed();
                self.island_changed();
                draw::retain_covers(&self.media);
                if self.in_view() || self.opened() && self.panel.page == Page::Controls {
                    self.panel()
                }
                if self.opened() && self.panel.page == Page::Media {
                    if old != self.panel.size() {
                        self.card_layout()
                    }
                    self.panel()
                }
                if self.music_visible || self.music_visible() {
                    #[cfg(debug_assertions)]
                    {
                        self.music_paints += 1;
                    }
                    self.topbar();
                }
            }
            self.schedule_clock();
            return true;
        }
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
        if self.dropper.as_ref().is_some_and(|d| d.cover == msg.hwnd) {
            return self.dropper_input(msg);
        }
        if msg.message == WM_KEYDOWN && self.commands_key(msg) {
            return true;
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
        // El panel se dibuja en unidades lógicas.
        let at = self.local(p);
        if panel && self.on_page(Page::Note) {
            if let Some(done) = self.note_key(msg) {
                return done;
            }
        }
        if panel && (self.on_page(Page::Agenda) || self.on_page(Page::Calendar)) {
            if let Some(done) = self.board_key(msg) {
                return done;
            }
        }
        if panel && self.on_page(Page::Mind) {
            if let Some(done) = self.mind_key(msg) {
                return done;
            }
        }
        match msg.message {
            WM_HOTKEY if msg.wParam == view::SWITCH => self.switch_windows(),
            WM_HOTKEY if spaces::arrow(msg.wParam).is_some() => {
                if let Some(dir) = spaces::arrow(msg.wParam) {
                    self.space(spaces::Do::Nudge(dir))
                }
            }
            WM_HOTKEY => match self.binding.action(msg.wParam) {
                Some(Action::Page(page)) => self.toggle_view(page),
                Some(a) => self.action(a),
                None => {}
            },
            uia::ASKED if msg.hwnd == self.dock => self.answer_reader(),
            WM_TIMER if msg.wParam == system::HELD => self.after_keys(),
            WM_TIMER if msg.wParam == uia::TICK => self.reader_tick(),
            WM_TIMER if msg.wParam == view::HELD => self.alt_tick(),
            WM_TIMER if msg.wParam == view::LATE => self.late(),
            WM_TIMER if msg.wParam == 10 => {
                unsafe {
                    KillTimer(self.dock, 10);
                }
                self.queued = false;
                self.reach_check();
                self.fast_tick();
                if let Some(worker) = &self.sampler {
                    let load = self.needs_load();
                    worker.sample(&self.pins, self.c.group_windows, self.active, load)
                }
                if self.floating()
                    && !self.stays()
                    && !self.own_window(active())
                    && self.view.pending_focus.is_none()
                    && active() != 0
                {
                    self.dismiss(false)
                }
            }
            WM_TIMER if msg.wParam == 6 => self.second(),
            WM_TIMER if msg.wParam == 7 => {
                unsafe {
                    KillTimer(self.dock, 7);
                }
                self.show_hint()
            }
            WM_TIMER if msg.wParam == 8 => self.edge_tick(),
            WM_TIMER if msg.wParam == EDGE => self.edge_look(),
            WM_TIMER if msg.wParam == 9 => unsafe { PostQuitMessage(0) },
            WM_TIMER if msg.wParam == 2 => self.frame(),
            WM_TIMER if msg.wParam == 4 => self.drag_tick(),
            WM_TIMER if msg.wParam == 1 => self.refresh(),
            WM_TIMER if msg.wParam == 5 => self.fast_tick(),
            WM_TIMER if msg.wParam == backdrop::TICK => self.trial_tick(),
            WM_TIMER if msg.wParam == desk::TICK => self.desk_tick(),
            WM_TIMER if msg.wParam == desk::SAVE => self.desk_save(),
            WM_TIMER if msg.wParam == rest::TICK => self.rest_tick(),
            WM_TIMER if msg.wParam == osd::TICK => self.osd_tick(),
            WM_TIMER if msg.wParam == spaces::TICK => self.space_tick(),
            WM_TIMER if msg.wParam == corners::TICK => self.corner_tick(),
            WM_TIMER if msg.wParam == short::AWAKE => self.awake_tick(),
            WM_TIMER if msg.wParam == update::TICK => self.update_tick(),
            WM_TIMER if msg.wParam == short::TEMPO => self.tempo_tick(),
            WM_TIMER if msg.wParam == weather::TICK => self.sky_tick(),
            WM_TIMER if msg.wParam == weather::TYPED => self.place_typed(),
            WM_TIMER if msg.wParam == picker::TICK => self.dropper_tick(),
            WM_TIMER if msg.wParam == control::LATE => self.control_late(),
            WM_TIMER if msg.wParam == backdrop::SAID => self.end_announce(),
            WM_TIMER if msg.wParam == dress::TRY => {
                unsafe {
                    KillTimer(self.dock, dress::TRY);
                }
                self.try_on()
            }
            WM_TIMER if msg.wParam == dress::THUMBS => {
                unsafe {
                    KillTimer(self.dock, dress::THUMBS);
                }
                self.each(Self::paint_panel)
            }
            WM_TIMER if msg.wParam == frame::ECHO => self.echoed(),
            WM_MOUSEMOVE if msg.hwnd == self.dock => {
                track_leave(self.dock);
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
            WM_RBUTTONUP if msg.hwnd == self.dock => {
                let (x, y) = (p.x - self.dock_origin.x, p.y - self.dock_origin.y);
                let hit = if self.l.rim(&self.m, x, y) {
                    Hit::None
                } else {
                    self.pointer().0
                };
                self.click(hit, true)
            }
            WM_MBUTTONUP if msg.hwnd == self.dock => {
                self.peek.hide();
                if let Hit::App(i) = self.pointer().0 {
                    if let Some(a) = self.apps.get(i).cloned() {
                        self.launch(&a, false)
                    }
                }
            }
            0x02a3 if self.is_bar(msg.hwnd) => {
                self.glow_at(msg.hwnd, None);
                self.hide_hint();
            }
            WM_MOUSEMOVE if self.is_bar(msg.hwnd) => {
                track_leave(msg.hwnd);
                // Soltar fuera de la barra no llega como mensaje.
                if msg.wParam & 0x13 == 0 {
                    self.bar_pressed = None
                }
                self.glow_at(msg.hwnd, Some(p));
                self.queue_hint()
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN if self.is_bar(msg.hwnd) => {
                self.hide_hint();
                let target = self.bar_target(msg.hwnd, p);
                let slot = target.as_ref().map_or(-1, |t| t.x);
                // El mismo botón cierra el menú que abrió.
                let again = self.menu.shut == "battery"
                    && msg.message == WM_LBUTTONDOWN
                    && target.is_some_and(|t| t.left == Action::Menu);
                // El mensaje de soltar es siempre el siguiente al de apretar.
                self.bar_pressed = (!again).then_some((msg.hwnd, slot, msg.message + 1));
                self.glow_at(msg.hwnd, Some(p))
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP if self.is_bar(msg.hwnd) => {
                let pressed = self.bar_pressed.take();
                self.glow_at(msg.hwnd, Some(p));
                let target = self.bar_target(msg.hwnd, p);
                let slot = target.as_ref().map_or(-1, |t| t.x);
                if pressed == Some((msg.hwnd, slot, msg.message)) {
                    self.bar_click(msg.hwnd, target, msg.message, p)
                }
            }
            WM_MOUSEMOVE if panel && self.sliding.is_some() => {
                // Si otra ventana robó la captura, el botón ya no figura pulsado.
                if msg.wParam & 1 == 0 {
                    self.end_slide(self.panel.held != Some(panel::Slider::Seek))
                } else {
                    self.slide(p)
                }
            }
            WM_MOUSEMOVE if panel && self.panel.moving.is_some() => self.drag_row(at),
            WM_MOUSEMOVE if panel && self.note_touch(desk::Touch::Drag, at) => {}
            WM_LBUTTONUP if panel && self.note_touch(desk::Touch::Up, at) => {}
            WM_LBUTTONDOWN if panel && self.note_touch(desk::Touch::Down, at) => {}
            WM_MOUSEMOVE if panel && self.board_touch(desk::Touch::Drag, at) => {}
            WM_LBUTTONUP if panel && self.board_touch(desk::Touch::Up, at) => {}
            WM_LBUTTONDOWN if panel && self.board_touch(desk::Touch::Down, at) => {}
            WM_MOUSEMOVE if panel && self.mind_touch(desk::Touch::Drag, at) => {}
            WM_LBUTTONUP if panel && self.mind_touch(desk::Touch::Up, at) => {}
            WM_LBUTTONDOWN if panel && self.mind_touch(desk::Touch::Down, at) => {}
            WM_MOUSEMOVE if panel => {
                if self.framed {
                    frame::track(self.window, p)
                } else {
                    track_leave(self.popup)
                }
                self.hover_theme(Some(at));
                self.hover_panel(Some(at), msg.wParam & 1 != 0);
                self.queue_hint()
            }
            0x02a3 if panel => {
                self.board_left();
                self.hover_theme(None);
                self.hover_panel(None, false);
                self.hide_hint()
            }
            WM_LBUTTONUP if panel && self.panel.moving.is_some() => self.drop_row(true),
            WM_LBUTTONUP if panel && self.sliding.is_some() => self.end_slide(true),
            WM_LBUTTONDOWN if panel && self.panel.track(at.0, at.1).is_some() => {
                self.panel.held = self.panel.track(at.0, at.1);
                self.panel.original_volume = self.panel.held.and_then(|k| self.level_of(k));
                self.sliding = self.panel.held.map(|k| (k, self.c.clone()));
                unsafe {
                    SetCapture(self.popup);
                }
                self.slide(p);
            }
            WM_LBUTTONDOWN if panel && self.panel.handle(at.0, at.1).is_some() => {
                self.hide_hint();
                self.panel.keyboard = None;
                self.panel.moving = self.panel.handle(at.0, at.1).map(|i| (i, i));
                unsafe {
                    SetCapture(self.popup);
                }
                self.panel()
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN if panel => {
                self.hide_hint();
                let hit = self.panel.hit(at.0, at.1);
                // Pulsar otra cosa termina el texto que se estaba escribiendo.
                let same = match (&hit, &self.panel.editing) {
                    (Some(Action::Write(field)), Some((on, _))) => field == on,
                    _ => false,
                };
                if !same {
                    self.commit_text()
                }
                self.panel.pressed = hit;
                self.hover_panel(Some(at), true)
            }
            WM_RBUTTONUP if panel => {
                if let Some(Action::Tray(i, _)) = self.panel.hit(at.0, at.1) {
                    if self.panel.pressed.take() == Some(Action::Tray(i, false)) {
                        self.action(Action::Tray(i, true))
                    }
                }
            }
            WM_LBUTTONUP if panel => {
                self.hover_panel(Some(at), false);
                if let Some(a) = self.panel.hit(at.0, at.1) {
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
                // Ctrl cambia el tamaño; Mayús, la altura del dock o los iconos de la barra.
                let ctrl = msg.wParam & 8 != 0;
                if !panel && (ctrl || msg.wParam & 4 != 0) {
                    let k = match (self.is_bar(msg.hwnd), ctrl) {
                        (true, true) => Knob::BarHeight,
                        (true, false) => Knob::BarIcons,
                        (false, true) => Knob::Size,
                        (false, false) => Knob::Margin,
                    };
                    self.nudge(k, -d * if msg.hwnd == self.dock { 2 } else { 1 });
                } else if let Some(target) = self.bar_target(msg.hwnd, p) {
                    self.bar_wheel(&target, -d)
                } else if let Some(k) = self.panel.track(at.0, at.1).filter(|_| panel) {
                    match k {
                        panel::Slider::Size(k) => self.nudge(k, -d),
                        panel::Slider::App => self.mix(mixer::Change::Step(-d * 2)),
                        k @ (panel::Slider::Volume
                        | panel::Slider::Light(_)
                        | panel::Slider::Mix(_)) => self.turn_control(k, -d),
                        panel::Slider::Tone(i) => self.action(Action::Tone(i, -d * 2)),
                        panel::Slider::Option(i) if self.panel.page == Page::Settings => {
                            let kind = self.panel.placed(&self.c).map(|s| &s.kind);
                            let all = kind.map(|k| desk::options(k)).unwrap_or_default();
                            if let Some(o) = all.into_iter().nth(i) {
                                self.desk_do(panel::Do::Nudge(o.id, -d))
                            }
                        }
                        panel::Slider::Option(i) => {
                            let k = self.panel.back.known();
                            if let Some(o) = k.and_then(|k| k.scene.options.get(i)) {
                                let id = o.id.clone();
                                self.wall(panel::Wall::Nudge(id, -d))
                            }
                        }
                        panel::Slider::Seek => {
                            if let Some(s) = self.panel.song() {
                                self.action(Action::Player(media::Order::Seek(
                                    s.id.clone(),
                                    (s.at(Instant::now()) - 10. * d as f64).clamp(0., s.length),
                                )))
                            }
                        }
                    }
                } else if let Some(i) = self.panel.voice_at(at.1).filter(|_| panel) {
                    self.turn_control(panel::Slider::Mix(i), -d)
                } else if panel && self.panel.page == Page::Calendar {
                    self.action(Action::Month(d))
                } else if panel && self.panel.page == Page::Agenda {
                    self.board_wheel(d, at)
                } else if panel && self.panel.page == Page::Tray {
                    self.action(Action::Scroll(2 * d))
                } else if panel && self.panel.page == Page::Note {
                    self.note_wheel(d)
                } else if panel && self.panel.over_side(at) {
                    self.panel.scroll_side(d * 72);
                    self.panel()
                } else if panel && self.panel.page.scrolls() {
                    self.action(Action::Scroll(d))
                } else if msg.hwnd == self.dock {
                    self.m.offset = (self.m.offset as i32 + d)
                        .clamp(0, self.apps.len().saturating_sub(self.l.count) as i32)
                        as usize;
                    self.render();
                }
            }
            WM_KEYDOWN if panel && self.tile_key(msg.wParam as u16) => {}
            WM_KEYDOWN if panel && self.welcome_key(msg.wParam as u16) => {}
            WM_KEYDOWN | WM_SYSKEYDOWN if panel && self.settings_key(msg) => {}
            WM_CHAR if panel => {
                if let Some(ch) = char::from_u32(msg.wParam as u32) {
                    self.settings_char(ch)
                }
            }
            // Fijado, Escape devuelve el teclado y lo deja donde está.
            WM_KEYDOWN if panel && msg.wParam == VK_ESCAPE as usize && self.pinned() => {
                self.mind_unfocus()
            }
            // Una ventana no se cierra con Escape: para eso están su botón y Alt+F4.
            WM_KEYDOWN if self.framed && msg.wParam == VK_ESCAPE as usize => {}
            WM_KEYDOWN if panel && msg.wParam == VK_ESCAPE as usize => self.close(),
            WM_KEYDOWN if panel && msg.wParam == VK_SPACE as usize && self.typing() => {
                return false
            }
            WM_KEYDOWN if panel => {
                let n = self.panel.hits.len();
                match msg.wParam as u16 {
                    VK_PRIOR | VK_NEXT => {
                        self.panel.keyboard = None;
                        self.panel.scroll_by(if msg.wParam == VK_PRIOR as usize {
                            -self.panel.height
                        } else {
                            self.panel.height
                        });
                        self.panel()
                    }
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
                        self.panel.reveal();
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
                    self.close()
                } else {
                    unsafe { PostQuitMessage(0) }
                }
            }
            _ => return false,
        }
        true
    }
    /// El dock en cada borde y con contornos y radios extremos.
    fn preview_docks(&mut self) {
        let (saved, theme) = (self.c.clone(), self.t.clone());
        let hover = self.m.hover;
        for edge in ["left", "right", "top"] {
            (self.c.dock_edge, self.c.bar) = (edge.into(), false);
            self.layout();
            self.m.hover = Some((self.l.count.saturating_sub(1) / 2) as f32);
            self.l.tick(&mut self.m, &self.c, 1.);
            self.render();
            self.canvas.save(&format!("dock-{edge}.preview.png"));
        }
        self.c = saved.clone();
        self.panel.open(Page::Controls);
        for (border, radius) in [(0., 0.), (1., 1.), (4., 1.)] {
            for k in [Knob::Radius, Knob::PanelRadius, Knob::InnerRadius] {
                k.place(&mut self.c, radius)
            }
            self.c.border = border;
            self.t.retint(&self.c);
            self.layout();
            self.render();
            self.card_layout();
            self.panel();
            let name = format!("borde-{border}-{radius}");
            self.canvas.save(&format!("{name}-dock.preview.png"));
            self.card.save(&format!("{name}-panel.preview.png"));
        }
        (self.c, self.t) = (saved, theme);
        self.layout();
        self.m.hover = hover;
        self.l.tick(&mut self.m, &self.c, 1.);
        self.render();
    }
    /// Con algo apagado, preguntando antes de borrar y sin permiso para ver música ni ventanas.
    /// La ventana de Personalización angosta, ancha y del ancho de la pantalla.
    fn preview_window(&mut self, whole: bool) {
        self.panel.open(Page::Settings);
        self.fill_settings();
        self.panel.binding = tr!("Buscar · Ctrl+Alt+O").into();
        for size in [[748, 560], [820, 900], [1100, 720], [1700, 940]] {
            self.room = Some(size);
            self.panel.zoomed = size[0] > 1600;
            self.panel.dim = size[0] == 820;
            for i in 0..section::NAMES.len() + 2 {
                let last = section::NAMES.len() - 1;
                // Las que se reparten distinto según el ancho; las demás, si se piden todas.
                let varies = [section::HOME, section::LOOK, section::DESK, last + 1];
                if !whole && !varies.contains(&i) {
                    continue;
                }
                self.panel.section = i.min(last);
                (self.panel.scroll, self.panel.view) = (0, View::Rows);
                self.panel.find.clear();
                match i - i.min(last) {
                    1 => self.panel.find = "color".into(),
                    2 => self.panel.view = View::Pick(Pick::Zone),
                    _ => {}
                }
                self.card_layout();
                self.paint_panel();
                while self.panel.thumbs.pending {
                    self.paint_panel()
                }
                self.card
                    .save(&format!("ventana-{}-{i}.preview.png", size[0]));
            }
        }
        (self.room, self.panel.dim, self.panel.zoomed) = (None, false, false);
    }
    fn preview_settings(&mut self) {
        self.panel.open(Page::Settings);
        self.fill_settings();
        self.panel.binding = tr!("Buscar · Ctrl+Alt+O").into();
        // Una imagen por sección; las miniaturas de temas se dibujan de a dos.
        for i in 0..section::NAMES.len() + 10 {
            let last = section::NAMES.len() - 1;
            self.panel.section = i.min(last);
            self.panel.scroll = 0;
            self.panel.view = View::Rows;
            self.panel.find.clear();
            match i - i.min(last) {
                1 => self.panel.find = "color".into(),
                2 => self.panel.view = View::Pick(Pick::Zone),
                3 => self.panel.view = View::Clicks(Module::Sound),
                4 => {
                    // Con cambios: marcas, deshacer y el final de la lista de menús.
                    self.panel.section = section::MENUS;
                    self.panel.jump(section::MENUS, 12);
                    self.panel.factory.menus.delay = 60;
                    self.panel.notice = Some(Instant::now())
                }
                5 => {
                    self.panel.section = section::BAR;
                    self.panel.jump(section::BAR, 14)
                }
                6 => {
                    let text =
                        include_str!("../assets/temas/brasa.toml").replace("#ff9a76", "#7a3020");
                    let (file, fixed) = themes::parse(&text).unwrap();
                    self.panel.incoming = Some(panel::Incoming { file, fixed });
                    self.panel.view = View::Incoming
                }
                7 => {
                    self.panel.section = section::DOCK;
                    self.panel.view = View::App(0)
                }
                8 => self.panel.view = View::About,
                9 => {
                    self.panel.view = View::Pick(Pick::Zone);
                    self.panel.find = "esp".into()
                }
                10 => {
                    // La barra de Windows que no se pudo ocultar.
                    self.panel.section = section::ADVANCED;
                    self.panel.compat.stuck = Some(taskbar::Why::Stubborn);
                    self.c.replace_taskbar = true;
                    self.panel.update = update::View {
                        text: say!(
                            "La {} está lista: se instala cuando no uses el equipo",
                            "{} is ready: it installs when you’re not using the computer",
                            "1.4.0"
                        ),
                        button: Some((tr!("Instalar ahora"), update::Do::Install)),
                    }
                }
                _ => {}
            }
            self.card_layout();
            self.panel();
            while self.panel.thumbs.pending {
                self.panel()
            }
            assert_eq!(self.panel.labels.len(), self.panel.hits.len());
            self.card.save(&format!("panel-{i}.preview.png"));
            if i == section::DESK {
                let saved = (self.c.clone(), self.t.clone());
                let (file, _) = themes::parse(include_str!("../assets/temas/kawaii.toml")).unwrap();
                self.c.theme = "kawaii".into();
                file.dress(&mut self.c);
                for mode in ["light", "dark"] {
                    self.c.mode = mode.into();
                    self.t = Theme::with(&self.c, "", true);
                    self.panel();
                    self.card.save(&format!("kawaii-{mode}.preview.png"));
                }
                (self.c, self.t) = saved;
            }
            // Las secciones largas, también por la mitad y al final.
            if i == section::LOOK || i == section::DOCK {
                for part in 1..=2 {
                    self.panel.scroll_by(self.panel.height);
                    self.panel();
                    self.card.save(&format!("panel-{i}-{part}.preview.png"));
                }
            }
        }
    }
    fn preview_privacy(&mut self) {
        let saved = self.c.clone();
        self.panel.section = section::PRIVACY;
        self.panel.open(Page::Settings);
        self.card_layout();
        self.panel();
        self.card.save("Privacidad-0.preview.png");
        self.c.read_nothing();
        self.panel.wipe = privacy::Wipe::Ask;
        self.panel();
        self.card.save("Privacidad-1.preview.png");
        self.panel.wipe = Default::default();
        self.panel.section = section::ADVANCED;
        self.panel.view = View::About;
        self.panel();
        self.card.save("Acerca.preview.png");
        self.panel.view = View::Rows;
        self.panel.open(Page::Media);
        self.card_layout();
        self.panel();
        self.card.save("Privacidad-musica.preview.png");
        self.panel.section = section::HOME;
        self.c = saved
    }
    /// Con los colores del tema «Acuático» de Windows y el teclado en el dock y en la barra.
    fn preview_contrast(&mut self) {
        let theme = self.t.clone();
        self.t = Theme::plain();
        self.t.retint(&self.c);
        let t = &mut self.t;
        (t.bg, t.bar, t.panel, t.tile) = (0xff202020, 0xff202020, 0xff202020, 0xff515151);
        (t.fg, t.muted, t.edge, t.rim) = (!0, !0, !0, !0);
        (t.accent, t.alert) = (0xff75e9fc, 0xff75e9fc);
        self.reach = Some((self.dock as isize, 2));
        self.render();
        self.canvas.save("contraste-dock.preview.png");
        self.reach = Some((self.top as isize, 2));
        self.topbar();
        self.bar.save("contraste-bar.preview.png");
        self.reach = None;
        for (name, page, at) in [
            ("inicio", Page::Settings, section::HOME),
            ("medidas", Page::Settings, section::DOCK),
            ("avanzado", Page::Settings, section::ADVANCED),
            ("privacidad", Page::Settings, section::PRIVACY),
            ("controles", Page::Controls, 0),
            ("espacios", Page::Spaces, 0),
        ] {
            self.panel.section = at;
            self.panel.open(page);
            self.panel.keyboard = Some(5);
            self.card_layout();
            self.panel();
            self.card.save(&format!("contraste-{name}.preview.png"))
        }
        self.panel.section = section::HOME;
        self.show_page(Page::Launcher);
        self.shoot("contraste-lanzador");
        self.preview_editor("-contraste");
        self.t = theme;
        self.layout();
        self.render();
        self.topbar()
    }
    fn preview(&mut self) {
        // Una parte sola, para mirar mientras se la trabaja.
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-widgets") {
            if !std::env::args().any(|a| a == "--tipos") {
                self.preview_weather();
                self.preview_shelf()
            }
            return self.preview_objects();
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-controles") {
            self.read_status();
            return self.preview_control();
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-temas") {
            return self.preview_themes();
        }
        #[cfg(debug_assertions)]
        if let Some(part) = std::env::args().skip_while(|a| a != "--solo").nth(1) {
            if part == "agenda" {
                return self.preview_agenda();
            }
            if part == "centro" {
                return self.preview_middle();
            }
            if part == "mascotas" {
                return self.preview_mascots();
            }
            if part == "asistente" {
                return self.preview_hands();
            }
            if part == "voz" {
                return self.preview_voice();
            }
            if part == "costado" {
                return self.preview_side();
            }
            if part == "internet" {
                return self.preview_web();
            }
            if part == "chatgpt" {
                return self.preview_plan();
            }
            if part == "modelos" {
                return self.preview_models();
            }
            if part == "fondos" {
                return self.preview_walls();
            }
            if part == "isla-clara" {
                self.preview_island_page();
                return self.preview_clear();
            }
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-conexiones") {
            return self.preview_links();
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-videos") {
            return self.preview_films();
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-isla") {
            return self.preview_island();
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--capturas") {
            return self.take_shots();
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-ventana") {
            return self.preview_window(true);
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-ajustes") {
            menu::preview(&self.c, &self.t, "");
            return self.preview_settings();
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--solo-final") {
            self.preview_contrast();
            self.preview_privacy();
            return self.preview_welcome();
        }
        self.preview_contrast();
        self.preview_privacy();
        menu::preview(&self.c, &self.t, "");
        menu::preview(&self.c, &Theme::plain(), "-contraste");
        self.read_status();
        for app in &mut self.apps {
            for (i, w) in app.windows.iter_mut().enumerate() {
                w.title = say!("Ventana {}", "Window {}", i + 1)
            }
        }
        self.preview_group();
        let sample = Canvas::new(360, 160);
        sample.clear();
        sample.shadow([20, 20, 320, 120], 18, 14, self.t.soft(0.35));
        sample.gradient([20, 20, 320, 120], 18, self.t.bg, self.t.tile, 35.);
        sample.stroke([20, 20, 320, 120], 18, 2., self.t.accent);
        sample.paragraph(tr!("VEIL permite ajustar el tamaño del dock y la posición de la barra desde Personalización."),[42,40,276,88],4,15,self.t.fg);
        sample.save("lienzo.preview.png");
        self.music_visible = true;
        self.media_in.set(true, false);
        let mut demo = media::sample();
        let pixels = (0..65536)
            .flat_map(|i| {
                theme::mix(
                    self.t.accent,
                    self.t.bg,
                    ((i % 256 + i / 256) as f32) / 512.,
                )
                .to_le_bytes()
            })
            .collect();
        demo.cover = Some(std::sync::Arc::new(media::Cover {
            pixels,
            color: Some(self.t.accent),
            key: 1,
        }));
        self.panel.song_id = Some(demo.id.clone());
        self.media.volume = Some((
            demo.app.clone(),
            mixer::Level {
                value: 64,
                muted: false,
            },
        ));
        self.media.sessions.push(demo);
        self.sync_music();
        self.dock_in.set(true, false);
        self.panel_in.set(true, false);
        self.m.hover = Some((self.l.count.saturating_sub(1) / 2) as f32);
        self.l.tick(&mut self.m, &self.c, 1.);
        self.render();
        self.canvas.save("rust.preview.png");
        self.preview_docks();
        self.preview_settings();
        self.preview_window(false);
        self.preview_editor("");
        self.preview_control();
        self.preview_welcome();
        for page in [
            Page::Controls,
            Page::Mixer,
            Page::Sidebar,
            Page::System,
            Page::Calendar,
            Page::Media,
            Page::Tray,
            Page::Processes,
            Page::Network,
        ] {
            self.panel.open(page);
            if page == Page::Processes {
                self.panel.processes = processes::example();
            }
            if page == Page::Network {
                self.panel.networks = wifi::example();
                self.panel.status = tr!("Ejemplo · redes ficticias").into();
            }
            self.card_layout();
            self.panel();
            assert_eq!(self.panel.labels.len(), self.panel.hits.len());
            self.card.save(&format!("{page:?}.preview.png"));
            let (width, height) = self.panel.size();
            assert!(self
                .panel
                .hits
                .iter()
                .all(|([x, y, w, h], _)| *x >= 0 && *y >= 0 && x + w <= width && y + h <= height));
        }
        #[cfg(debug_assertions)]
        self.preview_agenda();
        #[cfg(debug_assertions)]
        self.preview_links();
        #[cfg(debug_assertions)]
        self.preview_island();
        #[cfg(debug_assertions)]
        self.preview_clear();
        self.preview_walls();
        self.preview_desk();
        self.preview_rest();
        self.preview_views();
        let chosen = self.c.bar_shape.clone();
        for shape in ["curve", "float", "flat"] {
            self.c.bar_shape = shape.into();
            self.layout();
            self.targets = bar::Targets::default();
            self.topbar();
            self.bar.save(&format!("bar-{shape}.preview.png"));
        }
        self.c.bar_shape = chosen;
        self.layout();
        self.measure_frames();
        let count = self
            .apps
            .iter()
            .filter(|a| self.cache.loaded(&a.path))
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
impl Ui {
    /// Fondos con imágenes inventadas: cada pestaña, una imagen y una escena.
    fn preview_walls(&mut self) {
        self.panel.open(Page::Backgrounds);
        self.fill_screens();
        self.sample_walls();
        let own = self.c.clone();
        for (i, name) in [
            "imagenes",
            "imagen",
            "escenas",
            "escena",
            "escena-2",
            "presentacion",
        ]
        .into_iter()
        .enumerate()
        {
            let back = &mut self.panel.back;
            back.tab = [0, 0, 1, 1, 1, 2][i];
            back.tried = (i == 1).then(|| r"C:\Imágenes\Paisaje 3.jpg".into());
            back.scene = [None, None, None, Some(2), Some(3), None][i];
            self.c.scenes.active = "aurora".into();
            self.panel.back.why = tr!("En marcha · tardó 0,5 s").into();
            if i == 5 {
                self.c.wallpapers.slides = r"C:\Imágenes\Viajes".into();
                self.c.wallpapers.schedule = true;
                self.c.wallpapers.times = ["07:30", "20:00"]
                    .map(|at| library::Moment {
                        at: at.into(),
                        file: format!(r"C:\Imágenes\Desde las {}.jpg", at.replace(':', " ")),
                    })
                    .into()
            }
            self.panel.scroll = 0;
            self.tint_again();
            self.card_layout();
            self.panel();
            self.card.save(&format!("fondos-{name}.preview.png"));
            if i == 2 || i == 4 {
                self.panel.scroll_by(4000);
                self.panel();
                self.card.save(&format!("fondos-{name}-fin.preview.png"))
            }
        }
        // Una página agregada, a la que le faltan archivos.
        let text = "format = 1\nid = \"ojo\"\nname = \"Ojo que sigue al ratón\"\npermissions = [\"mouse\"]";
        let miss = |site: &str, file: &str| scene::Miss {
            site: site.into(),
            file: file.into(),
        };
        let back = &mut self.panel.back;
        back.scenes.push(stage::Known {
            scene: scene::Scene::parse(text).unwrap(),
            dir: back.scenes[1].dir.clone(),
        });
        back.missing = [(
            "ojo".to_owned(),
            vec![
                miss("cdn.jsdelivr.net", "three.min.js"),
                miss("fonts.googleapis.com", "css2"),
                miss("", "texturas/estrellas.png"),
            ],
        )]
        .into();
        for (name, reach, whole) in [
            ("html", scene::Reach::Mouse, true),
            ("html-clics", scene::Reach::Clicks, true),
            ("html-lista", scene::Reach::Clicks, false),
        ] {
            let back = &mut self.panel.back;
            back.tab = 1;
            back.scene = whole.then_some(back.scenes.len() - 1);
            self.c.scenes.active = "ojo".into();
            self.c.scenes.interactive = [("ojo".to_owned(), reach)].into();
            self.panel.scroll = 0;
            self.panel();
            self.card.save(&format!("fondos-{name}.preview.png"));
            self.panel.scroll_by(4000);
            self.panel();
            self.card.save(&format!("fondos-{name}-fin.preview.png"))
        }
        self.panel.back.scenes.pop();
        self.panel.back.missing.clear();
        self.c = own.clone();
        self.preview_films();
        self.panel.back.rest();
        self.c = own;
        self.tint_again()
    }
    /// Videos en cada estado: ofrecidos, en marcha, con ajustes, con fallas y sin ninguno.
    fn preview_films(&mut self) {
        let file = |name: &str| format!(r"C:\Videos\Fondos\{name}.mp4");
        for name in ["ofrecidos", "en-marcha", "ajustes", "fallas", "vacio"] {
            let back = &mut self.panel.back;
            (back.tab, back.scene, back.tried) = (panel::FILMS, None, None);
            back.why.clear();
            self.c.wallpapers.slides = r"C:\Videos\Fondos".into();
            self.c.scenes.active.clear();
            if name != "ofrecidos" {
                self.c.scenes.active = stage::VIDEO.into();
                self.c.scenes.playlist = r"C:\Videos\Fondos".into();
                back.clip = Some(stage::Clip {
                    file: file("Olas lentas"),
                    place: 3,
                    of: 5,
                })
            }
            back.tune = name == "ajustes";
            if name == "fallas" {
                (back.clip, back.stuck) = (None, true);
                back.why = tr!("Ningún video se pudo ver: queda tu fondo de siempre").into();
                back.skips = [("Nubes", "codec"), ("Ciudad de noche", "roto")]
                    .map(|(name, why)| (file(name), why.to_string()))
                    .into();
            }
            if name == "vacio" {
                self.c.scenes = Default::default();
                self.c.wallpapers.slides.clear();
                (back.stuck, back.films) = (false, Some(library::Library::sample(vec![])))
            }
            self.panel.scroll = 0;
            self.card_layout();
            self.panel();
            self.card.save(&format!("fondos-videos-{name}.preview.png"));
            if name == "en-marcha" {
                self.panel.scroll_by(4000);
                self.panel();
                self.card.save("fondos-videos-fin.preview.png")
            }
        }
    }
    /// Coste de un cuadro. A 60 por segundo hay 16,6 ms para todo.
    fn measure_frames(&mut self) {
        let mut time = |name: &str, f: &mut dyn FnMut(&mut Self)| {
            let start = Instant::now();
            for _ in 0..60 {
                f(self)
            }
            println!(
                "{name}: {:.2} ms por cuadro",
                start.elapsed().as_secs_f32() * 1000. / 60.
            );
        };
        time("Dock dibujado", &mut |ui| ui.render());
        let mut at = 0.;
        time("Dock con el ratón en marcha", &mut |ui| {
            at = (at + 0.37) % ui.l.count.max(1) as f32;
            ui.m.hover = Some(at);
            ui.l.tick(&mut ui.m, &ui.c, 0.016);
            ui.render()
        });
        time("Dock desplazado", &mut |ui| ui.present_dock());
        time(tr!("Barra"), &mut |ui| ui.topbar());
        time(tr!("Panel"), &mut |ui| ui.panel());
        time("Cambio de medida", &mut |ui| ui.layout());
        time("Ventanas sobre el dock", &mut |ui| {
            ui.scene(false);
        });
        self.measure_shadow()
    }
    /// Lo que suma la sombra a un cuadro con el ratón en marcha, que es cuando cambia de forma.
    /// Se alterna dentro del mismo proceso: entre dos arranques la diferencia es puro ruido.
    fn measure_shadow(&mut self) {
        let mut cost = vec![];
        for _ in 0..12 {
            let [with, without] = [self.c.shadow, 0.].map(|strength| {
                shade::refresh(strength);
                self.render();
                let start = Instant::now();
                for i in 0..40 {
                    self.m.hover = Some((i as f32 * 0.37) % self.l.count.max(1) as f32);
                    self.l.tick(&mut self.m, &self.c, 0.016);
                    self.render()
                }
                start.elapsed().as_secs_f32() * 1000. / 40.
            });
            cost.push(with - without)
        }
        cost.sort_by(f32::total_cmp);
        println!("Sombra del dock: {:.2} ms de más por cuadro", cost[6]);
        shade::refresh(self.c.shadow)
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    appbar::notify(msg, w);
    events::notify(h, msg, w, l);
    if frame::meanwhile(h, msg, w, l) {
        return 0;
    }
    if msg == WM_SETCURSOR && picker::covers(h) {
        SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
        return 1;
    }
    if msg == uia::MESSAGE {
        if let Some(r) = uia::answer(h as isize, w, l) {
            return r;
        }
    }
    if msg == WM_DESTROY {
        uia::gone_window(h as isize)
    }
    if msg == WM_SYSCOMMAND && w & 0xfff0 == SC_KEYMENU as usize {
        return 0;
    }
    if msg == WM_CAPTURECHANGED {
        PostMessageW(h, WM_APP + 3, 0, 0);
    }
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
    if std::env::args().nth(1).as_deref() == Some("--desinstalar") {
        unsafe {
            CoInitializeEx(null(), 2);
        }
        return leave::run();
    }
    if let Err(e) = paths::setup() {
        eprintln!(
            "{}",
            say!(
                "No se pudo preparar la carpeta de datos: {e}",
                "Couldn’t prepare the data folder: {e}"
            )
        );
        std::process::exit(1)
    }
    match std::env::args().nth(1).as_deref() {
        Some("--guard-taskbar") if !taskbar::barred() => {
            if let Some(pid) = std::env::args().nth(2).and_then(|s| s.parse().ok()) {
                unsafe {
                    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                }
                std::process::exit(taskbar::run(pid) as i32)
            }
            return;
        }
        Some("--escuchar") => return voice::helper::run(),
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
        #[cfg(debug_assertions)]
        Some("--probar-chatgpt") => return mind::plan::trial(),
        _ => {}
    }
    let preview = std::env::args().any(|s| s == "--preview");
    let saver = {
        let args: Vec<_> = std::env::args().collect();
        rest::call(&args[0], &args[1..])
    };
    if saver == Some(rest::Call::Settings) {
        return rest::explain();
    }
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if !preview && saver.is_none() {
            let restart = std::env::args_os().any(|s| s == "--tras-fallo");
            if paths::isolated() {
                setup::only_tests()
            }
            let mut patient = restart;
            let mut start = Instant::now();
            loop {
                let name = if paths::isolated() {
                    // Una por carpeta: las pruebas pueden ir a la vez.
                    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
                    let own =
                        BuildHasherDefault::<DefaultHasher>::default().hash_one(paths::root());
                    format!(r"Local\Veil.Native.Dock.Aislado.{own:x}")
                } else {
                    r"Local\Veil.Native.Dock".into()
                };
                let lock = CreateMutexW(null(), 0, wide(&name).as_ptr());
                if lock.is_null() {
                    return;
                }
                if GetLastError() != ERROR_ALREADY_EXISTS {
                    break;
                }
                CloseHandle(lock);
                if !patient {
                    if !setup::other_open() {
                        // La tarea de inicio no: quien la abre es Windows.
                        let asked = !std::env::args().any(|a| a == logon::ARG);
                        setup::call_open(HELLO, if asked { SHOW } else { 0 });
                        return;
                    }
                    // Otra versión abierta: sale ella y sigue esta. Si no, abrir la nueva no haría nada.
                    if let Err(e) = setup::close_open(std::time::Duration::from_secs(20)) {
                        let title = wide("VEIL");
                        MessageBoxW(
                            null_mut(),
                            wide(&e).as_ptr(),
                            title.as_ptr(),
                            MB_ICONWARNING,
                        );
                        return;
                    }
                    (patient, start) = (true, Instant::now())
                }
                if !patient || start.elapsed().as_secs() >= 3 {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            if !recovery::install(restart) {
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
        // Sin ajustes de antes: es la primera vez.
        let mut newcomer = false;
        if !preview && saver.is_none() {
            use std::io::Write;
            if let Ok(mut file) = std::fs::File::create_new(paths::config()) {
                // El instalador pasa el idioma en que se lo leyó.
                let mut args = std::env::args().skip_while(|a| a != "--idioma").skip(1);
                let mut first = include_str!("../config.example.toml").to_owned();
                if args.next().as_deref() == Some("es") {
                    first = first.replacen("language = \"en\"", "language = \"es\"", 1)
                }
                newcomer = file.write_all(first.as_bytes()).is_ok();
            }
        }
        let own = !preview && saver.is_none();
        // Antes de leerla: un error de la configuración ya sale en el idioma elegido.
        lang::set(lang::wanted(
            &std::fs::read_to_string(paths::config()).unwrap_or_default(),
        ));
        let loaded = if !own && !paths::config().exists() {
            Config::parse(include_str!("../config.example.toml"))
        } else {
            config::load_file(&paths::config(), own)
        };
        let error = loaded.as_ref().err().cloned();
        let loaded = loaded
            .or_else(|_| config::load_file(&config::backup(), false))
            .or_else(|_| Config::parse(include_str!("../config.example.toml")));
        let mut config = match loaded {
            Ok(c) => c,
            Err(_) if saver.is_some() => return,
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
        config.protect();
        // Las comprobaciones buscan los controles por su nombre original.
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a.starts_with("--check-")) {
            config.language = "es".into()
        }
        #[cfg(debug_assertions)]
        if let Some(i) = std::env::args().position(|a| a == "--idioma") {
            config.language = std::env::args().nth(i + 1).unwrap_or_default()
        }
        // Guardar compara con el archivo: una copia de prueba lo lleva escrito desde el principio.
        #[cfg(debug_assertions)]
        if own && paths::isolated() {
            let _ = config.save();
        }
        lang::set(&config.language);
        if error.is_some() {
            config.replace_taskbar = false;
        }
        if let Some(rest::Call::Sample(parent)) = saver {
            return rest::sample(&config, parent);
        }
        surfaces(&config);
        let mut ui = Ui::new(config);
        if saver == Some(rest::Call::Show) {
            return ui.run_saver();
        }
        ui.invalid = error.is_some();
        ui.panel.error = error;
        ui.panel.status = config::warning();
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-overview") {
            ui.check_overview();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-controls") {
            ui.check_controls();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-walls") {
            ui.check_walls();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-desk") {
            ui.check_desk();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-control") {
            ui.check_control();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-isla") {
            ui.check_isla();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-pet") {
            ui.check_pet();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-links") {
            ui.check_links();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-costado") {
            ui.check_side();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-voz") {
            ui.check_voice();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-agenda") {
            ui.check_agenda();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-final") {
            ui.check_final();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-mono") {
            ui.check_mono();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-ventana") {
            ui.check_window();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-version") {
            ui.check_version();
            return;
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--check-aguante") {
            ui.check_long();
            return;
        }
        if preview {
            ui.panel.binding = say!(
                "Buscar · {}",
                "Search · {}",
                ui.c.hotkeys.get("vista.general").map_or("", String::as_str)
            );
            ui.preview();
            return;
        }
        let _events = events::Hooks::new(ui.dock);
        ambient::watch(ui.dock);
        // El primer dibujo pide los iconos, que se leen mientras arranca lo demás.
        ui.dock_icons.hold();
        ui.look_again();
        ui.dock_icons.lazy(ui.dock as isize);
        ui.bind();
        taskbar::restore();
        ui.manage_taskbar();
        ui.compat_start();
        ui.start_control();
        ui.sampler = Some(monitor::Sampler::new(ui.dock as isize));
        ui.sync_player();
        let _drag = ui.drag.register(ui.dock);
        ui.shell_msg = RegisterWindowMessageW(wide("SHELLHOOK").as_ptr());
        RegisterShellHookWindow(ui.dock);
        ui.start_sources();
        ui.hooks_changed();
        ui.sync_extras();
        ui.watch_corners();
        ui.island_start();
        ui.pet_pick();
        ui.dock_in.set(true, motion::allowed(&ui.c));
        ui.hello = Some(Instant::now());
        // El dock aparece completo. Recién encendido el equipo un icono puede tardar segundos: con eso
        // se abre igual y el que falta llega después.
        ui.dock_icons.wait(std::time::Duration::from_millis(400));
        ui.render();
        ui.topbar();
        visible(ui.dock, true);
        logon::shown();
        ui.animate();
        ui.refresh();
        SetTimer(ui.dock, 1, 2000, None);
        ui.schedule_clock();
        ui.update_start();
        SetTimer(ui.dock, 5, 500, None);
        if let Some(ms) = measure::start() {
            SetTimer(ui.dock, 9, ms, None);
            ui.desk_look(true);
        }
        let restarted = std::env::args_os().any(|s| s == "--tras-fallo");
        if !ui.invalid && !restarted && !recovery::safe() && !paths::isolated() {
            logon::later();
            ui.greet(newcomer)
        }
        let mut msg = MSG::default();
        frame::lend(&mut ui);
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let _wake = measure::wake(&msg);
            if frame::handle(&msg) != Some(true) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        frame::lend(null_mut());
        #[cfg(debug_assertions)]
        if paths::isolated() {
            println!("Repintados por avisos de música: {}", ui.music_paints);
            for (id, used) in &ui.stage.used {
                println!("Escena {id}: {} · {}", ui.stage.why, stage::describe(used))
            }
        }
        ui.hooks_stop();
        ui.voice_end();
        ui.end_rules();
        ui.close_note();
        ui.desk.rest();
        ui.rest.stage.close("");
        ui.stage.stop_looking();
        ui.stage.close("");
        ui.view.close();
        shade::refresh(0.);
        glass::refresh(false, 1.);
        measure::finish();
        DeregisterShellHookWindow(ui.dock);
    }
}
