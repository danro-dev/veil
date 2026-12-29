use crate::draw;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub size: i32,
    pub gap: i32,
    pub margin: i32,
    pub radius: i32,
    pub opacity: f32,
    pub motion: bool,
    pub clock: bool,
    pub dark: bool,
    pub wallpaper: bool,
    pub seed: String,
    pub style: String,
    pub zoom: f32,
    pub spread: f32,
    pub sync_taskbar: bool,
    #[serde(default)]
    pub replace_taskbar: bool,
    pub auto_hide: bool,
    pub bar: bool,
    #[serde(default)]
    pub reserve_bar: bool,
    #[serde(default)]
    pub all_displays: bool,
    #[serde(default)]
    pub seconds: bool,
    #[serde(default = "default_previews")]
    pub widgets: bool,
    #[serde(default = "center")]
    pub alignment: String,
    #[serde(default = "default_previews")]
    pub group_windows: bool,
    #[serde(default)]
    pub touch: bool,
    pub pinned: Vec<String>,
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub monitor: usize,
    #[serde(default = "crate::hotkey::default_binding")]
    pub overview_hotkey: String,
    #[serde(default = "default_previews")]
    pub live_previews: bool,
}
fn center() -> String {
    "center".into()
}
fn default_previews() -> bool {
    true
}
impl Config {
    pub fn parse(s: &str) -> Result<Self, String> {
        let c: Self =
            toml::from_str(s.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        crate::hotkey::parse(&c.overview_hotkey)?;
        if c.replace_taskbar {
            return Err("El reemplazo está deshabilitado. Usá replace_taskbar = false.".into());
        }
        if !(22..=72).contains(&c.size)
            || !(0..=32).contains(&c.gap)
            || !(0..=180).contains(&c.margin)
            || !(0..=80).contains(&c.radius)
            || !(0.55..=1.).contains(&c.opacity)
            || !(1.0..=2.3).contains(&c.zoom)
            || !(1.0..=5.).contains(&c.spread)
            || !matches!(c.style.as_str(), "glass" | "material" | "minimal")
            || !matches!(c.alignment.as_str(), "left" | "center" | "right")
            || c.seed.len() != 7
            || !c.seed.starts_with('#')
            || !c.seed[1..].bytes().all(|b| b.is_ascii_hexdigit())
            || c.pinned.iter().any(|p| {
                !Path::new(p).is_absolute()
                    || !matches!(
                        Path::new(p)
                            .extension()
                            .map(|v| v.to_string_lossy().to_lowercase())
                            .as_deref(),
                        Some("exe" | "lnk")
                    )
            })
        {
            return Err("Revisá los valores de config.toml".into());
        }
        Ok(c)
    }
    pub fn load() -> Result<Self, String> {
        Self::parse(&std::fs::read_to_string("config.toml").map_err(|e| e.to_string())?)
    }
    pub fn save(&self) -> Result<(), String> {
        std::fs::write(
            "veil.local.toml",
            toml::to_string_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::rename("veil.local.toml", "config.toml").map_err(|e| e.to_string())
    }
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let mut result = 0xff000000;
    for shift in [0, 8, 16] {
        let x = ((a >> shift) & 255) as f32;
        let y = ((b >> shift) & 255) as f32;
        result |= ((x + (y - x) * t).round() as u32) << shift;
    }
    result
}
pub fn alpha(c: u32, t: f32) -> u32 {
    (c & 0xffffff) | (((255. * t) as u32) << 24)
}
pub struct Theme {
    pub contrast: bool,
    pub bg: u32,
    pub fg: u32,
    pub accent: u32,
    pub tile: u32,
    pub edge: u32,
    pub muted: u32,
}
impl Theme {
    pub fn contrast() -> bool {
        use windows_sys::Win32::UI::{Accessibility::*, WindowsAndMessaging::*};
        let mut h = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                h.cbSize,
                (&mut h as *mut HIGHCONTRASTW).cast(),
                0,
            ) != 0
                && h.dwFlags & HCF_HIGHCONTRASTON != 0
        }
    }
    pub fn new(c: &Config, wall: &str) -> Self {
        if Self::contrast() {
            use windows_sys::Win32::Graphics::Gdi::*;
            let color = |index| {
                let [r, g, b, _] = unsafe { GetSysColor(index) }.to_le_bytes();
                u32::from_be_bytes([255, r, g, b])
            };
            return Self {
                contrast: true,
                bg: color(COLOR_WINDOW),
                fg: color(COLOR_WINDOWTEXT),
                accent: color(COLOR_HOTLIGHT),
                tile: color(COLOR_BTNFACE),
                edge: color(COLOR_WINDOWTEXT),
                muted: color(COLOR_WINDOWTEXT),
            };
        }
        let seed = if c.wallpaper {
            draw::sample(wall)
        } else {
            None
        }
        .unwrap_or_else(|| u32::from_str_radix(&c.seed[1..], 16).unwrap());
        let [_, r, g, b] = seed.to_be_bytes();
        let high = r.max(g).max(b);
        let low = r.min(g).min(b);
        let seed = if c.wallpaper && high - low >= 20 {
            let tone = |v: u8| (u32::from(v - low) * 156 / u32::from(high - low) + 70) as u8;
            u32::from_be_bytes([255, tone(r), tone(g), tone(b)])
        } else {
            seed
        };
        let (base, fg, accent) = if c.dark {
            (0x14151b, 0xfff9f9ff, mix(seed, 0xffffff, 0.5))
        } else {
            (0xfafaff, 0xff13141b, mix(seed, 0x090b13, 0.58))
        };
        let bg = mix(base, seed, if c.style == "material" { 0.13 } else { 0.045 });
        Self {
            contrast: false,
            bg,
            fg,
            accent,
            tile: mix(bg, accent, 0.16),
            edge: mix(bg, fg, 0.26),
            muted: mix(bg, fg, 0.75),
        }
    }
}
pub fn wave(distance: f32, spread: f32) -> f32 {
    let x = (distance.abs() / spread).min(1.);
    0.5 + 0.5 * (x * std::f32::consts::PI).cos()
}
#[test]
fn preferences() {
    let s = include_str!("../config.example.toml");
    let c = Config::parse(s).unwrap();
    assert!(
        Config::parse(&s.replace("replace_taskbar = false", "replace_taskbar = true")).is_err()
    );
    assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).unwrap(), c);
    let mut bad = c.clone();
    bad.zoom = f32::NAN;
    assert!(Config::parse(&toml::to_string(&bad).unwrap()).is_err());
    assert_eq!(mix(0xff0000, 0x0000ff, 0.5), 0xff800080);
    assert!(wave(0., 2.5) > wave(1., 2.5) && wave(1., 2.5) > wave(2., 2.5));
    assert_eq!(wave(3., 2.5), 0.);
}
