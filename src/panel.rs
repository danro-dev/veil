use crate::system::{self, Command as Cmd};
use crate::{
    dock::time,
    draw::Canvas,
    shell::{Entry, WindowId},
    theme::{Config, Theme},
};
use windows_sys::Win32::System::{Power::*, SystemInformation::*};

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
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    System(crate::system::Command),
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
}
#[derive(Default)]
pub struct Panel {
    pub page: Page,
    pub hits: Vec<([i32; 4], Action)>,
    pub binding: String,
    pub status: String,
    pub month: i32,
    pub keyboard: Option<usize>,
    pub labels: Vec<String>,
    pub rows: Vec<String>,
    pub revision: u64,
    pub pressed: Option<Action>,
    pub offset: usize,
    pub system: system::Status,
}
pub fn stats() -> String {
    unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        GlobalMemoryStatusEx(&mut mem);
        let mut power = SYSTEM_POWER_STATUS::default();
        GetSystemPowerStatus(&mut power);
        let mut s = format!("RAM  {} %", mem.dwMemoryLoad);
        if power.BatteryLifePercent <= 100 {
            s += &format!("     Batería  {} %", power.BatteryLifePercent)
        }
        s
    }
}
fn segments(w: i32) -> Vec<(i32, i32, Action, Action)> {
    use Action::{Page as Open, System as Key};
    let mut items = vec![
        (76, Key(Cmd::Start), Key(Cmd::Advanced)),
        (90, Open(Page::Overview), Key(Cmd::Search)),
        (94, Open(Page::System), Key(Cmd::Tasks)),
        (52, Key(Cmd::Language), Open(Page::System)),
        (78, Key(Cmd::Quick), Open(Page::Controls)),
        (90, Action::Volume(0), Key(Cmd::Sound)),
        (
            74,
            Open(Page::Controls),
            Action::Launch("ms-settings:powersleep".into()),
        ),
        (82, Open(Page::Tray), Key(Cmd::Tray)),
        (132, Open(Page::Calendar), Key(Cmd::Notifications)),
        (34, Key(Cmd::Desktop), Open(Page::Settings)),
    ];
    if w < 840 {
        items.retain(|(_, a, _)| {
            !matches!(a, Key(Cmd::Language | Cmd::Quick) | Open(Page::Controls))
        })
    }
    let total = items.iter().map(|v| v.0).sum::<i32>();
    let scale = (w as f32 / total as f32).min(1.);
    let mut x = 0;
    let mut result = vec![];
    for (i, (size, a, r)) in items.into_iter().enumerate() {
        if i == 3 && w > total {
            result.push((x, w - total, Open(Page::Overview), Key(Cmd::Tasks)));
            x += w - total;
        }
        let width = (size as f32 * scale) as i32;
        result.push((x, width, a, r));
        x += width;
    }
    result
}
pub fn bar_hit(w: i32, x: i32, right: bool) -> Option<Action> {
    segments(w)
        .into_iter()
        .find(|(l, d, _, _)| (*l..l + d).contains(&x))
        .map(|(_, _, a, r)| if right { r } else { a })
}
pub fn bar(
    b: &Canvas,
    t: &Theme,
    apps: &[Entry],
    active: isize,
    s: &system::Status,
    seconds: bool,
) {
    let title = apps
        .iter()
        .find(|a| a.windows.iter().any(|v| v.id.hwnd == active))
        .map_or("Escritorio", |a| &a.name);
    b.clear();
    b.rect(0, 0, b.w, b.h, b.h / 2, t.bg);
    let d = system::now();
    let date = format!(
        "{:02}/{:02}   {}{}",
        d.wDay,
        d.wMonth,
        time(),
        if seconds {
            format!(":{:02}", d.wSecond)
        } else {
            String::new()
        }
    );
    for (i, (x, w, a, _)) in segments(b.w).into_iter().enumerate() {
        let text = match a {
            Action::System(Cmd::Start) => "Inicio",
            Action::Page(Page::Overview) if i == 1 => "Buscar",
            Action::Page(Page::Overview) => title,
            Action::Page(Page::System) => "Sistema",
            Action::System(Cmd::Language) => &s.language,
            Action::System(Cmd::Quick) => s.net,
            Action::Volume(_) => &s.sound,
            Action::Page(Page::Controls) => &s.power,
            Action::Page(Page::Tray) => "Bandeja",
            Action::Page(Page::Calendar) => &date,
            _ => "▯",
        };
        let accent = matches!(a, Action::System(Cmd::Start) | Action::Page(Page::Calendar));
        if accent {
            b.rect(x + 4, 4, w - 8, b.h - 8, 15, t.tile)
        }
        if w > 24 {
            b.text(
                text,
                [x + 3, 0, w - 6, b.h],
                14,
                if accent { t.accent } else { t.fg },
                accent,
                true,
            )
        }
    }
}
impl Panel {
    pub fn open(&mut self, page: Page) {
        self.page = page;
        self.month = 0;
        self.keyboard = None;
        self.pressed = None;
        self.offset = 0;
        self.status.clear();
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|([l, t, w, h], _)| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
            .map(|a| a.1.clone())
    }
    pub fn paint(&mut self, b: &Canvas, t: &Theme, c: &Config) {
        b.clear();
        self.hits.clear();
        self.labels.clear();
        b.rect(0, 0, b.w, b.h, 26, t.edge);
        b.rect(1, 1, b.w - 2, b.h - 2, 25, t.bg);
        b.text("VEIL", [22, 12, 90, 32], 18, t.accent, true, false);
        b.text(&self.binding, [96, 12, 344, 32], 13, t.muted, false, true);
        b.text(&time(), [b.w - 144, 12, 76, 32], 15, t.muted, false, true);
        let mut button = |area: [i32; 4], label: &str, action: Action, on: bool| {
            let [x, y, w, h] = area;
            b.rect(x, y, w, h, 14, if on { t.accent } else { t.tile });
            b.text(label, area, 14, if on { t.bg } else { t.fg }, on, true);
            self.hits.push((area, action));
            self.labels.push(match label {
                "×" => "Cerrar".into(),
                "+" | "−" => format!("{} {label}", if x < 305 { "Tamaño" } else { "Escala" }),
                "‹" => "Mes anterior".into(),
                "›" => "Mes siguiente".into(),
                _ => label.into(),
            });
        };
        button([b.w - 53, 12, 32, 32], "×", Action::Close, false);
        for (i, (name, page)) in [
            ("Ajustes", Page::Settings),
            ("Aplicaciones", Page::Apps),
            ("Vista general", Page::Overview),
            ("Controles", Page::Controls),
            ("Accesos", Page::Sidebar),
        ]
        .iter()
        .enumerate()
        {
            button(
                [20 + i as i32 * 113, 57, 108, 38],
                name,
                Action::Page(*page),
                *page == self.page,
            );
        }
        match self.page {
            Page::Settings => {
                b.text("Estilo del dock", [22, 107, 320, 34], 19, t.fg, true, false);
                for (i, (key, label)) in [
                    ("glass", "Cristal"),
                    ("material", "Material"),
                    ("minimal", "Minimal"),
                ]
                .iter()
                .enumerate()
                {
                    button(
                        [20 + i as i32 * 190, 143, 181, 38],
                        label,
                        Action::Set(key),
                        c.style == *key,
                    );
                }
                for (i, (key, label, on)) in [
                    ("sync", "Anclados de Windows", c.sync_taskbar),
                    ("wall", "Color del fondo", c.wallpaper),
                    ("dark", "Modo oscuro", c.dark),
                    ("motion", "Animaciones", c.motion),
                    ("clock", "Reloj", c.clock),
                    ("bar", "Barra superior", c.bar),
                    ("hide", "Ocultar al maximizar", c.auto_hide),
                    ("zoom", "Ampliar al pasar", c.zoom > 1.),
                ]
                .iter()
                .enumerate()
                {
                    let text = format!("{}   {}", if *on { "✓" } else { "○" }, label);
                    button(
                        [
                            20 + (i % 2) as i32 * 285,
                            192 + (i / 2) as i32 * 43,
                            276,
                            37,
                        ],
                        &text,
                        Action::Set(key),
                        *on,
                    );
                }
                button(
                    [20, 364, 276, 40],
                    "Sistema y escritorio",
                    Action::Page(Page::System),
                    false,
                );
                button(
                    [305, 364, 276, 40],
                    "Bandeja del sistema",
                    Action::Page(Page::Tray),
                    false,
                );
                for (i, (label, value, minus, plus)) in [
                    ("Tamaño", format!("{} px", c.size), "smaller", "larger"),
                    ("Escala", format!("{:.1}×", c.zoom), "down", "up"),
                ]
                .iter()
                .enumerate()
                {
                    let x = 20 + i as i32 * 285;
                    b.text(
                        &format!("{label}   {value}"),
                        [x, 420, 175, 40],
                        15,
                        t.fg,
                        true,
                        false,
                    );
                    button([x + 181, 420, 42, 40], "−", Action::Set(minus), false);
                    button([x + 231, 420, 42, 40], "+", Action::Set(plus), false);
                }
                button(
                    [20, 467, 160, 36],
                    &format!("Monitor  {}   ›", c.monitor.saturating_add(1)),
                    Action::Set("monitor"),
                    false,
                );
                for (i, color) in ["#b29cff", "#6da5ff", "#46c8af", "#ff8379", "#ffc257"]
                    .iter()
                    .enumerate()
                {
                    let x = 195 + i as i32 * 41;
                    if !c.wallpaper && c.seed == *color {
                        b.rect(x - 3, 465, 39, 39, 20, t.fg)
                    }
                    b.rect(
                        x,
                        468,
                        33,
                        33,
                        17,
                        0xff000000 | u32::from_str_radix(&color[1..], 16).unwrap(),
                    );
                    self.hits.push(([x, 468, 33, 33], Action::Set(color)));
                    self.labels.push(format!("Color {color}"));
                }
                b.text(&self.status, [401, 467, 178, 36], 12, t.muted, false, true);
                for (x, label, action) in [
                    (20, "Editar configuración", Action::Edit),
                    (305, "Salir de VEIL", Action::Exit),
                ] {
                    b.rect(x, 514, 275, 44, 14, t.tile);
                    b.text(label, [x, 514, 275, 44], 14, t.fg, false, true);
                    self.hits.push(([x, 514, 275, 44], action));
                    self.labels.push(label.into());
                }
            }
            Page::System => {
                for (i, (label, key)) in system::LINKS.iter().enumerate() {
                    let area = [
                        20 + (i % 3) as i32 * 190,
                        115 + (i / 3) as i32 * 55,
                        180,
                        46,
                    ];
                    if *key == Cmd::Widgets && !c.widgets {
                        button(area, "Fecha y hora", Action::Page(Page::Calendar), false)
                    } else {
                        button(area, label, Action::System(*key), false)
                    }
                }
                button(
                    [400, 445, 180, 46],
                    "Configuración",
                    Action::Launch("ms-settings:".into()),
                    false,
                );
                for (i, (label, uri)) in [
                    ("VPN", "network-vpn"),
                    ("Concentración", "quiethours"),
                    ("Seguridad", "windowsdefender"),
                ]
                .iter()
                .enumerate()
                {
                    button(
                        [20 + i as i32 * 190, 500, 180, 46],
                        label,
                        Action::Launch(format!("ms-settings:{uri}")),
                        false,
                    )
                }
            }
            Page::Tray => {
                button(
                    [20, 111, 180, 42],
                    "Bandeja · Win+B",
                    Action::System(Cmd::Tray),
                    false,
                );
                button(
                    [210, 111, 180, 42],
                    "Actualizar",
                    Action::Page(Page::Tray),
                    false,
                );
                button(
                    [400, 111, 180, 42],
                    "Personalizar",
                    Action::Launch("ms-settings:taskbar".into()),
                    false,
                );
                if self.rows.is_empty() {
                    b.text(
                        "Sin elementos disponibles. Probá Win+B o Actualizar.",
                        [20, 225, 560, 42],
                        15,
                        t.muted,
                        false,
                        true,
                    );
                }
                for (i, name) in self.rows.iter().enumerate().skip(self.offset).take(12) {
                    let j = (i - self.offset) as i32;
                    button(
                        [20 + j % 2 * 285, 168 + j / 2 * 50, 276, 43],
                        name,
                        Action::Tray(i, false),
                        false,
                    );
                }
                button([20, 480, 130, 38], "Anterior", Action::Scroll(-12), false);
                button([450, 480, 130, 38], "Siguiente", Action::Scroll(12), false);
                b.text(
                    &format!(
                        "{} / {}",
                        self.offset / 12 + 1,
                        self.rows.len().div_ceil(12).max(1)
                    ),
                    [160, 480, 280, 38],
                    15,
                    t.fg,
                    true,
                    true,
                );
                b.text(
                    "Clic derecho: menú de Windows si está disponible",
                    [20, 524, 560, 32],
                    14,
                    t.muted,
                    false,
                    true,
                );
            }
            Page::Calendar => {
                let d = system::now();
                let (year, month, days, first) =
                    system::month(d.wYear.into(), d.wMonth.into(), self.month);
                button([20, 111, 60, 42], "‹", Action::Month(-1), false);
                button([520, 111, 60, 42], "›", Action::Month(1), false);
                button(
                    [95, 111, 410, 42],
                    &format!("{} {year}   ·   Hoy", system::MONTHS[month]),
                    Action::Month(0),
                    false,
                );
                for (i, name) in ["Lu", "Ma", "Mi", "Ju", "Vi", "Sá", "Do"]
                    .iter()
                    .enumerate()
                {
                    b.text(
                        name,
                        [20 + i as i32 * 80, 160, 80, 34],
                        14,
                        t.muted,
                        true,
                        true,
                    );
                }
                for day in 1..=days {
                    let i = first + day - 1;
                    let x = 20 + i % 7 * 80;
                    let y = 197 + i / 7 * 46;
                    let today = self.month == 0 && day == d.wDay as i32;
                    if today {
                        b.rect(x + 20, y, 40, 40, 20, t.accent)
                    }
                    b.text(
                        &day.to_string(),
                        [x, y, 80, 40],
                        16,
                        if today { t.bg } else { t.fg },
                        today,
                        true,
                    );
                }
                button(
                    [20, 497, 276, 48],
                    "Calendario y notificaciones",
                    Action::System(Cmd::Notifications),
                    false,
                );
                button(
                    [305, 497, 276, 48],
                    "Fecha y hora",
                    Action::Launch("ms-settings:dateandtime".into()),
                    false,
                );
            }
            Page::Apps | Page::Overview => {
                unreachable!("La vista general tiene su propia superficie")
            }
            Page::Controls | Page::Sidebar => {
                b.text(
                    &format!(
                        "{}    ·    {}    ·    {}",
                        stats(),
                        self.system.net,
                        self.system.sound
                    ),
                    [22, 117, 550, 42],
                    16,
                    t.fg,
                    true,
                    false,
                );
                let controls = self.page == Page::Controls;
                let items = if controls {
                    [
                        ("Wi-Fi", "ms-settings:network-wifi"),
                        ("Bluetooth", "ms-settings:bluetooth"),
                        ("Pantalla", "ms-settings:display"),
                        ("Sonido", "ms-settings:sound"),
                        ("Energía", "ms-settings:powersleep"),
                        ("Notificaciones", "ms-settings:notifications"),
                    ]
                } else {
                    [
                        ("Explorador", "explorer.exe"),
                        ("Bloc de notas", "notepad.exe"),
                        ("Calculadora", "calc.exe"),
                        ("Captura", "ms-screenclip:"),
                        (
                            "Fondo de pantalla",
                            "ms-settings:personalization-background",
                        ),
                        ("Papelera", "shell:RecycleBinFolder"),
                    ]
                };
                for (i, (label, path)) in items.iter().enumerate() {
                    button(
                        [
                            20 + (i % 2) as i32 * 285,
                            176 + (i / 2) as i32 * 70,
                            276,
                            60,
                        ],
                        label,
                        Action::Launch(path.to_string()),
                        false,
                    );
                }
                b.text("Multimedia", [22, 398, 555, 36], 18, t.fg, true, false);
                for (i, (label, key)) in [
                    ("Anterior", 177),
                    ("Pausa / Play", 179),
                    ("Siguiente", 176),
                    ("Silenciar", 173),
                    ("Volumen −", 174),
                    ("Volumen +", 175),
                ]
                .iter()
                .enumerate()
                {
                    button(
                        [
                            20 + (i % 3) as i32 * 190,
                            446 + (i / 3) as i32 * 54,
                            180,
                            46,
                        ],
                        label,
                        match *key {
                            173 => Action::Volume(0),
                            174 => Action::Volume(-2),
                            175 => Action::Volume(2),
                            _ => Action::Media(*key),
                        },
                        false,
                    );
                }
            }
        }
        if let Some(([x, y, w, h], _)) = self.keyboard.and_then(|i| self.hits.get(i)) {
            b.rect(x + 6, y + h - 4, w - 12, 3, 1, t.fg);
        }
    }
}

#[test]
fn hit_regions() {
    for width in [640, 800, 1024, 1366, 1920, 3840] {
        let mut end = 0;
        for (x, w, left, right) in segments(width) {
            assert_eq!(end, x);
            assert_eq!(bar_hit(width, x, false), Some(left));
            assert_eq!(bar_hit(width, x + w - 1, true), Some(right));
            end = x + w;
        }
        assert_eq!(end, width);
    }
}
