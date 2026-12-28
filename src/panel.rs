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
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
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
pub fn bar(b: &Canvas, t: &Theme, apps: &[Entry], active: isize) {
    let title = apps
        .iter()
        .find(|a| a.windows.iter().any(|v| v.id.hwnd == active))
        .map_or("Escritorio", |a| &a.name);
    b.clear();
    b.rect(0, 0, b.w, b.h, b.h / 2, t.bg);
    b.text(
        "VEIL    /    Buscar",
        [10, 0, 132, b.h],
        14,
        t.accent,
        true,
        true,
    );
    b.text(
        title,
        [160, 0, (b.w / 2 - 240).max(20), b.h],
        14,
        t.fg,
        false,
        false,
    );
    b.text(&time(), [b.w / 2 - 50, 0, 100, b.h], 16, t.fg, true, true);
    b.text(&stats(), [b.w - 366, 0, 222, b.h], 13, t.muted, false, true);
    b.rect(b.w - 140, 4, 136, b.h - 8, b.h / 2, t.tile);
    b.text(
        "Controles",
        [b.w - 140, 0, 136, b.h],
        14,
        t.accent,
        true,
        true,
    );
}
impl Panel {
    pub fn open(&mut self, page: Page) {
        self.page = page;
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
                        [20 + i as i32 * 190, 148, 181, 44],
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
                            209 + (i / 2) as i32 * 49,
                            276,
                            42,
                        ],
                        &text,
                        Action::Set(key),
                        *on,
                    );
                }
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
                }
                b.text(&self.status, [401, 467, 178, 36], 12, t.muted, false, true);
                for (x, label, action) in [
                    (20, "Editar configuración", Action::Edit),
                    (305, "Salir de VEIL", Action::Exit),
                ] {
                    b.rect(x, 514, 275, 44, 14, t.tile);
                    b.text(label, [x, 514, 275, 44], 14, t.fg, false, true);
                    self.hits.push(([x, 514, 275, 44], action));
                }
            }
            Page::Apps | Page::Overview => {
                unreachable!("La vista general tiene su propia superficie")
            }
            Page::Controls | Page::Sidebar => {
                b.text(&stats(), [22, 117, 550, 42], 19, t.fg, true, false);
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
                        Action::Media(*key),
                        false,
                    );
                }
            }
        }
    }
}
