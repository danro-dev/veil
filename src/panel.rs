use crate::{
    system::{self, Command as Cmd},
    theme::mix,
    wifi, Canvas, Config, Theme, WindowId,
};
#[derive(Debug, PartialEq, Clone, Copy, Default)]
pub enum Page {
    #[default]
    Settings,
    Apps,
    Overview,
    Controls,
    Sidebar,
    System,
    Calendar,
    Tray,
    Network,
}
impl Page {
    pub fn size(self) -> (i32, i32) {
        match self {
            Self::Calendar => (356, 396),
            Self::Settings => (480, 554),
            Self::System | Self::Tray => (518, 504),
            Self::Network => (400, 454),
            _ => (412, 420),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    System(Cmd),
    Month(i32),
    Tray(usize, bool),
    Scroll(i32),
    Volume(i32),
    Page(Page),
    Set(&'static str),
    Launch(String),
    Focus(WindowId),
    Media(u8),
    Edit,
    Exit,
    Close,
    Connect(usize),
    ShowTaskbar,
}
#[derive(Default)]
pub struct Panel {
    pub page: Page,
    pub hits: Vec<([i32; 4], Action)>,
    pub labels: Vec<String>,
    pub binding: String,
    pub status: String,
    pub month: i32,
    pub keyboard: Option<usize>,
    pub rows: Vec<String>,
    pub revision: u64,
    pub pressed: Option<Action>,
    pub offset: usize,
    pub system: system::Status,
    pub networks: Vec<wifi::Network>,
}
type Area = [i32; 4];
struct Painter<'a> {
    b: &'a Canvas,
    t: &'a Theme,
    p: &'a mut Panel,
    surface: u32,
}
impl Painter<'_> {
    fn target(&mut self, r: Area, name: &str, action: Action) {
        self.p.hits.push((r, action));
        self.p.labels.push(name.into());
    }
    fn icon(&mut self, r: Area, icon: &str, name: &str, a: Action, selected: bool) {
        let [x, y, w, h] = r;
        if selected {
            self.b.rect(x, y, w, h, 13, self.t.tile)
        }
        self.b.text(
            icon,
            r,
            16,
            if selected { self.t.accent } else { self.t.fg },
            false,
            true,
        );
        self.target(r, name, a);
    }
    fn button(&mut self, r: Area, label: &str, a: Action, on: bool) {
        let [x, y, w, h] = r;
        self.b
            .rect(x, y, w, h, 12, if on { self.t.tile } else { self.surface });
        self.b.text(
            label,
            [x + 4, y, w - 8, h],
            13,
            if on { self.t.accent } else { self.t.fg },
            on,
            true,
        );
        self.target(r, label, a);
    }
    fn toggle(&mut self, x: i32, y: i32, label: &str, key: &'static str, on: bool) {
        let t = self.t;
        self.b
            .text(label, [x + 10, y, 158, 34], 13, t.fg, false, false);
        self.b.rect(
            x + 170,
            y + 8,
            32,
            18,
            9,
            if on { t.accent } else { t.edge },
        );
        self.b.rect(
            x + 173 + if on { 14 } else { 0 },
            y + 11,
            12,
            12,
            6,
            if on { t.bg } else { t.fg },
        );
        self.target(
            [x, y, 214, 34],
            &format!("{label}: {}", if on { "sí" } else { "no" }),
            Action::Set(key),
        );
    }
    fn calendar(&mut self) {
        let (b, t) = (self.b, self.t);
        let d = system::now();
        let (year, m, days, first) = system::month(d.wYear.into(), d.wMonth.into(), self.p.month);
        let day = [
            "Domingo",
            "Lunes",
            "Martes",
            "Miércoles",
            "Jueves",
            "Viernes",
            "Sábado",
        ][d.wDayOfWeek as usize];
        b.text(
            &format!(
                "{day} {} de {}",
                d.wDay,
                system::MONTHS[d.wMonth as usize - 1].to_lowercase()
            ),
            [19, 10, 270, 34],
            15,
            t.accent,
            true,
            false,
        );
        b.text(
            &format!("{}  {year}", system::MONTHS[m]),
            [19, 51, 180, 36],
            20,
            t.fg,
            true,
            false,
        );
        self.icon(
            [204, 53, 34, 32],
            "\u{e76b}",
            "Anterior",
            Action::Month(-1),
            false,
        );
        self.button([241, 53, 56, 32], "Hoy", Action::Month(0), true);
        self.icon(
            [302, 53, 34, 32],
            "\u{e76c}",
            "Siguiente",
            Action::Month(1),
            false,
        );
        for (i, name) in ["Lu", "Ma", "Mi", "Ju", "Vi", "Sá", "Do"]
            .iter()
            .enumerate()
        {
            b.text(
                name,
                [17 + i as i32 * 46, 95, 46, 26],
                12,
                t.muted,
                true,
                true,
            )
        }
        let (_, _, prev, _) = system::month(year, m as i32 + 1, -1);
        for i in 0..42 {
            let n = i - first + 1;
            let x = 17 + i % 7 * 46;
            let y = 124 + i / 7 * 36;
            let today = self.p.month == 0 && n == d.wDay as i32;
            let dim = !(1..=days).contains(&n);
            let value = if n < 1 {
                prev + n
            } else if n > days {
                n - days
            } else {
                n
            };
            if today {
                b.rect(x + 7, y + 2, 32, 32, 16, t.accent)
            }
            b.text(
                &value.to_string(),
                [x, y, 46, 36],
                14,
                if today {
                    t.bg
                } else if dim {
                    t.edge
                } else if i % 7 >= 5 {
                    t.accent
                } else {
                    t.fg
                },
                today,
                true,
            );
        }
        b.rect(20, 347, 316, 1, 0, self.surface);
        self.icon(
            [16, 352, 36, 34],
            "\u{e823}",
            "Fecha y hora",
            settings("dateandtime"),
            false,
        );
        self.icon(
            [267, 352, 34, 34],
            "\u{e708}",
            "Concentración",
            settings("quiethours"),
            false,
        );
        self.icon(
            [304, 352, 34, 34],
            "\u{e7f4}",
            "Notificaciones",
            settings("notifications"),
            false,
        );
    }
    fn settings(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        for (i, (label, key)) in [
            ("Cristal", "glass"),
            ("Material", "material"),
            ("Minimal", "minimal"),
        ]
        .iter()
        .enumerate()
        {
            self.button(
                [18 + 149 * i as i32, 94, 144, 34],
                label,
                Action::Set(key),
                c.style == *key,
            );
        }
        for (i, (label, key, on)) in [
            ("Barra superior", "bar", c.bar),
            ("Reservar espacio", "reserve", c.reserve_bar),
            ("Ocultar al maximizar", "hide", c.auto_hide),
            ("Ocultar barra Windows", "taskbar", c.replace_taskbar),
            ("Anclados de Windows", "sync", c.sync_taskbar),
            ("Agrupar ventanas", "group", c.group_windows),
            ("Animaciones", "motion", c.motion),
            ("Ampliación", "zoom", c.zoom > 1.),
            ("Reloj del dock", "clock", c.clock),
            ("Segundos", "seconds", c.seconds),
            ("Modo oscuro", "dark", c.dark),
            ("Color del fondo", "wall", c.wallpaper),
        ]
        .into_iter()
        .enumerate()
        {
            self.toggle(
                18 + i as i32 % 2 * 226,
                139 + i as i32 / 2 * 35,
                label,
                key,
                on,
            )
        }
        b.rect(20, 354, 440, 1, 0, t.edge);
        for (i, (name, val, minus, plus)) in [
            ("Tamaño", format!("{} px", c.size), "smaller", "larger"),
            ("Zoom", format!("{:.1}×", c.zoom), "down", "up"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 24 + i as i32 * 226;
            b.text(
                &format!("{name}   {val}"),
                [x, 364, 130, 36],
                14,
                t.fg,
                true,
                false,
            );
            self.icon(
                [x + 132, 366, 32, 32],
                "\u{e738}",
                &format!("Reducir {name}"),
                Action::Set(minus),
                true,
            );
            self.icon(
                [x + 170, 366, 32, 32],
                "\u{e710}",
                &format!("Aumentar {name}"),
                Action::Set(plus),
                true,
            );
        }
        for (i, color) in ["#b29cff", "#6da5ff", "#46c8af", "#ff8379", "#ffc257"]
            .into_iter()
            .enumerate()
        {
            let x = 24 + 39 * i as i32;
            if !c.wallpaper && c.seed == color {
                b.rect(x - 3, 413, 32, 32, 16, t.fg)
            }
            b.rect(
                x,
                416,
                26,
                26,
                13,
                0xff000000 | u32::from_str_radix(&color[1..], 16).unwrap(),
            );
            self.target([x - 3, 413, 32, 32], color, Action::Set(color))
        }
        self.button(
            [249, 412, 124, 34],
            &format!("Monitor {}", c.monitor + 1),
            Action::Set("monitor"),
            false,
        );
        self.icon(
            [380, 412, 36, 34],
            "\u{e7f8}",
            "Todas las pantallas",
            Action::Set("displays"),
            c.all_displays,
        );
        self.icon(
            [422, 412, 36, 34],
            "\u{e8e3}",
            "Alineación",
            Action::Set("align"),
            true,
        );
        b.text(
            if self.p.status.is_empty() {
                &self.p.binding
            } else {
                &self.p.status
            },
            [22, 454, 432, 32],
            13,
            t.muted,
            false,
            false,
        );
        self.button(
            [18, 496, 210, 38],
            "Editar configuración",
            Action::Edit,
            false,
        );
        self.button(
            [236, 496, 180, 38],
            "Restaurar barra",
            Action::ShowTaskbar,
            false,
        );
        self.icon(
            [422, 496, 38, 38],
            "\u{e7e8}",
            "Salir de VEIL",
            Action::Exit,
            true,
        );
    }
    fn network(&mut self) {
        let (b, t) = (self.b, self.t);
        b.text("\u{e701}", [17, 54, 38, 40], 20, t.accent, false, true);
        b.text(self.p.system.net, [60, 54, 250, 40], 17, t.fg, true, false);
        self.icon(
            [344, 57, 36, 34],
            "\u{e72c}",
            "Actualizar",
            Action::Page(Page::Network),
            true,
        );
        if !self.p.status.is_empty() {
            b.text(&self.p.status, [19, 97, 365, 30], 13, t.muted, false, false)
        }
        for i in self.p.offset..(self.p.offset + 5).min(self.p.networks.len()) {
            let n = &self.p.networks[i];
            let y = 128 + (i - self.p.offset) as i32 * 48;
            let label = n.ssid.clone();
            b.rect(
                17,
                y,
                366,
                43,
                13,
                if n.connected { t.tile } else { self.surface },
            );
            b.text(&label, [29, y, 191, 43], 14, t.fg, n.connected, false);
            b.text(
                &format!("{}%", n.quality),
                [218, y, 52, 43],
                12,
                t.muted,
                false,
                true,
            );
            let detail = if n.connected {
                "Conectada"
            } else if n.saved {
                "Conectar"
            } else {
                "Configurar"
            };
            b.text(detail, [270, y, 110, 43], 13, t.accent, true, true);
            self.target(
                [17, y, 366, 43],
                &format!("{label}: {detail}"),
                if n.saved && !n.connected {
                    Action::Connect(i)
                } else {
                    settings("network-wifi")
                },
            );
        }
        for (i, (name, path)) in [
            ("Wi-Fi", "network-wifi"),
            ("VPN", "network-vpn"),
            ("Ethernet", "network-ethernet"),
            ("Avión", "network-airplanemode"),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                [17 + 93 * i as i32, 400, 87, 36],
                name,
                settings(path),
                false,
            )
        }
        self.icon(
            [16, 366, 35, 31],
            "\u{e76b}",
            "Anterior",
            Action::Scroll(-5),
            false,
        );
        self.icon(
            [348, 366, 35, 31],
            "\u{e76c}",
            "Siguiente",
            Action::Scroll(5),
            false,
        );
        self.button(
            [68, 368, 264, 27],
            "Permisos de ubicación",
            settings("privacy-location"),
            false,
        );
    }
    fn content(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        match self.p.page {
            Page::Settings => self.settings(c),
            Page::Calendar => self.calendar(),
            Page::Network => self.network(),
            Page::Tray => {
                self.button(
                    [18, 94, 232, 36],
                    "Mostrar barra de Windows",
                    Action::ShowTaskbar,
                    false,
                );
                self.button(
                    [256, 94, 190, 36],
                    "Personalizar",
                    settings("taskbar"),
                    false,
                );
                self.icon(
                    [453, 94, 44, 36],
                    "\u{e72c}",
                    "Actualizar",
                    Action::Page(Page::Tray),
                    true,
                );
                if self.p.rows.is_empty() {
                    b.text(
                        "Accesos de VEIL",
                        [20, 154, 478, 38],
                        15,
                        t.muted,
                        false,
                        true,
                    );
                    for (i, (label, a)) in [
                        ("Red e Internet", Action::Page(Page::Network)),
                        ("Volumen y energía", Action::Page(Page::Controls)),
                        ("Bluetooth", settings("bluetooth")),
                        ("USB", settings("usb")),
                        ("Seguridad", settings("windowsdefender")),
                        ("Notificaciones", settings("notifications")),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        self.button(
                            [18 + i as i32 % 2 * 244, 204 + i as i32 / 2 * 52, 237, 44],
                            label,
                            a,
                            false,
                        )
                    }
                    b.text(
                        "Los iconos de terceros requieren la barra de Windows.",
                        [20, 374, 478, 44],
                        13,
                        t.muted,
                        false,
                        true,
                    );
                    return;
                }
                for i in self.p.offset..(self.p.offset + 12).min(self.p.rows.len()) {
                    let j = (i - self.p.offset) as i32;
                    self.button(
                        [18 + j % 2 * 244, 142 + j / 2 * 50, 237, 44],
                        &self.p.rows[i].clone(),
                        Action::Tray(i, false),
                        false,
                    )
                }
                self.icon(
                    [18, 449, 44, 38],
                    "\u{e76b}",
                    "Anterior",
                    Action::Scroll(-12),
                    true,
                );
                self.icon(
                    [453, 449, 44, 38],
                    "\u{e76c}",
                    "Siguiente",
                    Action::Scroll(12),
                    true,
                );
                b.text(
                    &format!(
                        "{} / {}",
                        self.p.offset / 12 + 1,
                        self.p.rows.len().div_ceil(12).max(1)
                    ),
                    [80, 449, 358, 38],
                    14,
                    t.fg,
                    true,
                    true,
                );
            }
            Page::System => {
                for (i, (label, key)) in system::LINKS.into_iter().enumerate() {
                    let r = [17 + i as i32 % 3 * 163, 94 + i as i32 / 3 * 50, 157, 43];
                    if key == Cmd::Widgets && !c.widgets {
                        self.button(r, "Calendario", Action::Page(Page::Calendar), false)
                    } else {
                        self.button(r, label, Action::System(key), false)
                    }
                }
                self.button([343, 394, 157, 43], "Configuración", settings(""), false);
                for (i, (label, path)) in [
                    ("VPN", "network-vpn"),
                    ("Concentración", "quiethours"),
                    ("Seguridad", "windowsdefender"),
                ]
                .into_iter()
                .enumerate()
                {
                    self.button(
                        [17 + 163 * i as i32, 444, 157, 43],
                        label,
                        settings(path),
                        false,
                    )
                }
            }
            Page::Controls | Page::Sidebar => {
                let controls = self.p.page == Page::Controls;
                let items = if controls {
                    [
                        ("Wi-Fi", "\u{e701}", ""),
                        ("Bluetooth", "\u{e702}", "ms-settings:bluetooth"),
                        ("Pantalla", "\u{e7f4}", "ms-settings:display"),
                        ("Sonido", "\u{e767}", "ms-settings:sound"),
                        ("Energía", "\u{e83f}", "ms-settings:powersleep"),
                        ("Avisos", "\u{e91c}", "ms-settings:notifications"),
                    ]
                } else {
                    [
                        ("Archivos", "\u{e8b7}", "explorer.exe"),
                        ("Notas", "\u{e70f}", "notepad.exe"),
                        ("Calculadora", "\u{e8ef}", "calc.exe"),
                        ("Captura", "\u{e722}", "ms-screenclip:"),
                        (
                            "Fondo",
                            "\u{e790}",
                            "ms-settings:personalization-background",
                        ),
                        ("Papelera", "\u{e74d}", "shell:RecycleBinFolder"),
                    ]
                };
                for (i, (name, icon, path)) in items.into_iter().enumerate() {
                    let x = 18 + i as i32 % 3 * 128;
                    let y = 96 + i as i32 / 3 * 83;
                    b.rect(x, y, 120, 76, 18, self.surface);
                    b.text(icon, [x, y + 8, 120, 32], 20, t.accent, false, true);
                    b.text(name, [x, y + 40, 120, 26], 13, t.fg, false, true);
                    self.target(
                        [x, y, 120, 76],
                        name,
                        if path.is_empty() {
                            Action::Page(Page::Network)
                        } else {
                            Action::Launch(path.into())
                        },
                    );
                }
                b.text(
                    &format!(
                        "{}    ·    {}    ·    {}",
                        self.p.system.net, self.p.system.sound, self.p.system.power
                    ),
                    [18, 267, 376, 40],
                    14,
                    t.fg,
                    true,
                    true,
                );
                for (i, (g, label, a)) in [
                    ("\u{e892}", "Anterior", Action::Media(177)),
                    ("\u{e768}", "Pausa o reproducir", Action::Media(179)),
                    ("\u{e893}", "Siguiente", Action::Media(176)),
                    ("\u{e74f}", "Silenciar", Action::Volume(0)),
                    ("\u{e738}", "Bajar volumen", Action::Volume(-2)),
                    ("\u{e710}", "Subir volumen", Action::Volume(2)),
                ]
                .into_iter()
                .enumerate()
                {
                    self.icon([18 + i as i32 * 64, 311, 56, 42], g, label, a, true)
                }
                self.button(
                    [18, 366, 376, 36],
                    "Sistema y escritorio",
                    Action::Page(Page::System),
                    false,
                );
            }
            _ => unreachable!(),
        }
    }
}
fn settings(path: &str) -> Action {
    Action::Launch(format!("ms-settings:{path}"))
}
impl Panel {
    pub fn open(&mut self, page: Page) {
        self.page = page;
        self.month = 0;
        self.keyboard = None;
        self.pressed = None;
        self.offset = 0;
        self.status.clear();
        self.networks.clear();
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|([l, t, w, h], _)| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
            .map(|(_, a)| a.clone())
    }
    pub fn paint(&mut self, b: &Canvas, t: &Theme, c: &Config) {
        self.hits.clear();
        self.labels.clear();
        b.clear();
        b.rect(0, 0, b.w, b.h, 22, t.edge);
        b.rect(1, 1, b.w - 2, b.h - 2, 21, t.bg);
        let page = self.page;
        let mut ui = Painter {
            b,
            t,
            p: self,
            surface: mix(t.bg, t.fg, 0.075),
        };
        ui.icon(
            [b.w - 48, 9, 32, 32],
            "\u{e711}",
            "Cerrar",
            Action::Close,
            false,
        );
        if page != Page::Calendar {
            let name = match page {
                Page::Network => "Red e Internet",
                Page::Settings => "Personalización",
                Page::Controls => "Controles",
                Page::Tray => "Bandeja",
                Page::Sidebar => "Accesos",
                _ => "Sistema",
            };
            b.text(name, [18, 9, b.w - 80, 33], 18, t.fg, true, false);
        }
        if !matches!(page, Page::Calendar | Page::Network) {
            let tabs = [
                ("\u{e713}", "Ajustes", Page::Settings),
                ("\u{e71d}", "Aplicaciones", Page::Apps),
                ("\u{e7f4}", "Vista general", Page::Overview),
                ("\u{e9e9}", "Controles", Page::Controls),
                ("\u{e8b7}", "Accesos", Page::Sidebar),
                ("\u{e770}", "Sistema", Page::System),
                ("\u{e70e}", "Bandeja", Page::Tray),
            ];
            let width = (b.w - 32) / tabs.len() as i32;
            for (i, (g, label, target)) in tabs.into_iter().enumerate() {
                ui.icon(
                    [16 + i as i32 * width, 49, width - 4, 34],
                    g,
                    label,
                    Action::Page(target),
                    target == page,
                )
            }
        }
        ui.content(c);
        if let Some(([x, y, w, h], _)) = self.keyboard.and_then(|i| self.hits.get(i)) {
            b.rect(x + 5, y + h - 3, w - 10, 2, 1, t.accent)
        }
    }
}
