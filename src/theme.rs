use crate::{draw, glass, knob, menus, modules, themes};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    pub size: i32,
    pub gap: i32,
    pub margin: i32,
    pub radius: i32,
    pub opacity: f32,
    #[serde(default = "yes")]
    pub blur: bool,
    #[serde(default = "tint")]
    pub tint: f32,
    pub motion: bool,
    pub clock: bool,
    /// Idioma de la interfaz: `en` o `es`.
    #[serde(default = "english")]
    pub language: String,
    #[serde(default)]
    pub theme: String,
    #[serde(default = "yes")]
    pub theme_shape: bool,
    /// Los iconos se visten con el tema al elegirlo.
    #[serde(default = "yes")]
    pub theme_icons: bool,
    /// De qué está hecha una superficie: `plain`, `glass`, `liquid` o `frost`.
    #[serde(default = "crystal")]
    pub material: String,
    /// Cuánta luz lleva el material.
    #[serde(default = "shine")]
    pub shine: f32,
    /// Cuánto se avivan los colores que se ven detrás del cristal.
    #[serde(default = "saturation")]
    pub saturation: f32,
    /// Adorno de los títulos y del dock: `theme` usa el que trae el tema.
    #[serde(default = "from_theme")]
    pub ornament: String,
    #[serde(default = "from_theme")]
    pub accent_from: String,
    #[serde(default = "dark")]
    pub mode: String,
    #[serde(default = "morning")]
    pub light_from: String,
    #[serde(default = "evening")]
    pub dark_from: String,
    pub wallpaper: bool,
    pub seed: String,
    pub style: String,
    #[serde(default = "font")]
    pub font: String,
    #[serde(default = "one")]
    pub border: f32,
    #[serde(default = "border_alpha")]
    pub border_alpha: f32,
    #[serde(default = "edge")]
    pub border_color: String,
    #[serde(default)]
    pub border_glow: bool,
    #[serde(default = "shadow")]
    pub shadow: f32,
    #[serde(default = "panel_radius")]
    pub panel_radius: i32,
    #[serde(default = "inner_radius")]
    pub inner_radius: i32,
    #[serde(default = "one")]
    pub text_scale: f32,
    #[serde(default = "one")]
    pub panel_scale: f32,
    #[serde(default = "one")]
    pub view_scale: f32,
    #[serde(default = "normal")]
    pub density: String,
    #[serde(default = "yes")]
    pub link_sizes: bool,
    #[serde(default = "dot_size")]
    pub dot_size: i32,
    #[serde(default = "dock_pad")]
    pub dock_pad: i32,
    #[serde(default = "bottom")]
    pub dock_edge: String,
    #[serde(default)]
    pub dock_reserve: bool,
    #[serde(default = "original")]
    pub icon_style: String,
    #[serde(default = "rounded")]
    pub icon_shape: String,
    /// De dónde sale el color de la placa: `icon`, `accent`, `theme` o uno propio.
    #[serde(default = "accent")]
    pub icon_color: String,
    /// Parte de la placa que ocupa el icono.
    #[serde(default = "icon_scale")]
    pub icon_scale: f32,
    /// Las aplicaciones conocidas llevan un signo dibujado por VEIL.
    #[serde(default)]
    pub icon_signs: bool,
    #[serde(default = "bar_gap")]
    pub bar_gap: i32,
    #[serde(default)]
    pub profile: String,
    pub zoom: f32,
    pub spread: f32,
    pub sync_taskbar: bool,
    /// Los iconos de la bandeja se leen de Explorer.
    #[serde(default = "yes")]
    pub tray: bool,
    #[serde(default)]
    pub replace_taskbar: bool,
    pub auto_hide: bool,
    pub bar: bool,
    #[serde(default = "automatic")]
    pub bar_media: String,
    #[serde(default = "automatic")]
    pub bar_language: String,
    #[serde(default = "automatic")]
    pub bar_battery: String,
    #[serde(default = "yes")]
    pub media_accent: bool,
    #[serde(default = "media_title")]
    pub media_title: i32,
    #[serde(default = "rest")]
    pub media_rest: u8,
    #[serde(default)]
    pub media_ignore: Vec<String>,
    #[serde(default = "yes")]
    pub reserve_bar: bool,
    #[serde(default = "bar_height")]
    pub bar_height: i32,
    #[serde(default = "bar_icons")]
    pub bar_icons: i32,
    #[serde(default = "bar_curve")]
    pub bar_curve: i32,
    #[serde(default = "bar_shape")]
    pub bar_shape: String,
    #[serde(default)]
    pub all_displays: bool,
    #[serde(default)]
    pub seconds: bool,
    #[serde(default)]
    pub clock12: bool,
    #[serde(default = "yes")]
    pub recent_files: bool,
    /// Buscar, bajar e instalar sola la versión nueva.
    #[serde(default = "yes")]
    pub updates: bool,
    #[serde(default = "yes")]
    pub show_date: bool,
    #[serde(default = "yes")]
    pub widgets: bool,
    #[serde(default = "yes")]
    pub show_desk: bool,
    #[serde(default = "center")]
    pub alignment: String,
    #[serde(default = "yes")]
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
    #[serde(default = "yes")]
    pub live_previews: bool,
    #[serde(default = "modules::left")]
    pub bar_left: Vec<String>,
    #[serde(default = "modules::center")]
    pub bar_center: Vec<String>,
    #[serde(default = "modules::right")]
    pub bar_right: Vec<String>,
    #[serde(default)]
    pub bar_text: String,
    #[serde(default)]
    pub second_zone: String,
    #[serde(default = "crate::hotkey::defaults")]
    pub hotkeys: crate::hotkey::Map,
    #[serde(default, skip_serializing_if = "modules::Table::is_empty")]
    pub modules: modules::Table,
    /// Archivo de `iconos/` por aplicación.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub icons: BTreeMap<String, String>,
    /// Nombre propio por aplicación.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
    /// Signo y color propios por aplicación, u `original` para que no se vista.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub signs: BTreeMap<String, String>,
    #[serde(default)]
    pub menus: menus::Menus,
    #[serde(default)]
    pub search: crate::search::Finder,
    #[serde(default)]
    pub launcher: crate::launcher::Launcher,
    #[serde(default)]
    pub wallpapers: crate::library::Wallpapers,
    #[serde(default)]
    pub scenes: crate::stage::Scenes,
    #[serde(default)]
    pub rest: crate::rest::Rest,
    /// Mosaicos del centro de controles.
    #[serde(default)]
    pub quick: crate::quick::Quick,
    #[serde(default)]
    pub osd: crate::osd::Osd,
    #[serde(default)]
    pub notices: crate::notices::Notices,
    #[serde(default)]
    pub island: crate::island::Island,
    #[serde(default)]
    pub agenda: crate::agenda::Agenda,
    #[serde(default)]
    pub weather: crate::weather::Weather,
    #[serde(default)]
    pub mind: crate::mind::Mind,
    #[serde(default)]
    pub hooks: crate::hooks::Hooks,
    #[serde(default)]
    pub tiling: crate::spaces::Tiling,
    #[serde(default)]
    pub spaces: Vec<crate::spaces::Space>,
    #[serde(default = "crate::rules::examples")]
    pub rules: Vec<crate::rules::Rule>,
    #[serde(default)]
    pub corners: crate::corners::Corners,
    #[serde(default)]
    pub quiet: crate::quiet::Quiet,
    #[serde(default)]
    pub privacy: crate::privacy::Privacy,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<modules::Screen>,
    /// Widgets del escritorio.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub desk: Vec<crate::desk::Spot>,
}
fn from_theme() -> String {
    "theme".into()
}
fn dark() -> String {
    "dark".into()
}
fn morning() -> String {
    "07:00".into()
}
fn evening() -> String {
    "19:00".into()
}
fn font() -> String {
    "Segoe UI".into()
}
fn edge() -> String {
    "edge".into()
}
fn normal() -> String {
    "normal".into()
}
fn bottom() -> String {
    "bottom".into()
}
fn original() -> String {
    "original".into()
}
fn crystal() -> String {
    "glass".into()
}
fn rounded() -> String {
    "rounded".into()
}
fn accent() -> String {
    "accent".into()
}
fn shine() -> f32 {
    0.6
}
fn saturation() -> f32 {
    1.4
}
fn icon_scale() -> f32 {
    0.74
}
fn border_alpha() -> f32 {
    0.2
}
fn shadow() -> f32 {
    0.35
}
fn panel_radius() -> i32 {
    20
}
fn inner_radius() -> i32 {
    12
}
fn dot_size() -> i32 {
    4
}
fn dock_pad() -> i32 {
    3
}
fn bar_gap() -> i32 {
    8
}
fn one() -> f32 {
    1.
}
fn media_title() -> i32 {
    180
}
fn automatic() -> String {
    "auto".into()
}
fn rest() -> u8 {
    5
}
fn english() -> String {
    "en".into()
}
fn tint() -> f32 {
    0.62
}
fn bar_height() -> i32 {
    22
}
fn bar_icons() -> i32 {
    13
}
fn bar_curve() -> i32 {
    14
}
fn bar_shape() -> String {
    "curve".into()
}
fn center() -> String {
    "center".into()
}
fn yes() -> bool {
    true
}
impl Config {
    pub fn parse(s: &str) -> Result<Self, String> {
        crate::config::parse(s)
    }
    pub fn validate(&self) -> Result<(), String> {
        let c = self;
        crate::hotkey::validate(&c.hotkeys)?;
        if let Some(k) = knob::all().find(|k| !k.valid(c)) {
            let (min, max, _) = k.range();
            return Err(say!(
                "Revisá config.toml: {} va de {min} a {max}",
                "Check config.toml: {} goes from {min} to {max}",
                k.label().to_lowercase()
            ));
        }
        if !matches!(c.language.as_str(), "en" | "es")
            || !matches!(c.bar_media.as_str(), "auto" | "always" | "never")
            || !matches!(c.bar_language.as_str(), "auto" | "always")
            || !matches!(c.bar_battery.as_str(), "auto" | "always")
            || !matches!(c.mode.as_str(), "dark" | "light" | "windows" | "schedule")
            || !matches!(c.accent_from.as_str(), "theme" | "wallpaper" | "manual")
            || !matches!(c.density.as_str(), "compact" | "normal" | "wide")
            || !matches!(c.dock_edge.as_str(), "bottom" | "left" | "right" | "top")
            || !crate::plates::STYLES.iter().any(|s| s.0 == c.icon_style)
            || !crate::plates::SHAPES.iter().any(|s| s.0 == c.icon_shape)
            || !matches!(c.icon_color.as_str(), "icon" | "accent" | "theme")
                && themes::hex(&c.icon_color).is_none()
            || !crate::plates::valid_marks(&c.signs)
            || Material::of(&c.material).is_none()
            || c.ornament != "theme" && crate::charm::of(&c.ornament).is_none()
            || !matches!(c.border_color.as_str(), "edge" | "accent")
                && themes::hex(&c.border_color).is_none()
            || crate::ambient::minutes(&c.light_from).is_none()
            || crate::ambient::minutes(&c.dark_from).is_none()
            || !themes::safe_id(&c.theme)
            || c.font.chars().count() > 60
            || c.profile.chars().count() > 40
            || c.names.values().any(|n| n.chars().count() > 60)
            || c.icons.values().any(|n| n.contains(['/', '\\', ':']))
            || !matches!(c.bar_shape.as_str(), "curve" | "float" | "flat")
            || !matches!(c.style.as_str(), "glass" | "material" | "minimal")
            || !matches!(c.alignment.as_str(), "left" | "center" | "right")
            || !matches!(c.menus.density.as_str(), "compact" | "normal" | "wide")
            || !matches!(c.menus.mark.as_str(), "soft" | "accent" | "line")
            || c.modules
                .values()
                .any(|m| !matches!(m.look.as_str(), "" | "icon" | "text" | "both"))
            || c.bar_text.chars().count() > 60
            || themes::hex(&c.seed).is_none()
            || !c.search.valid()
            || !c.launcher.valid()
            || !c.wallpapers.valid()
            || !c.scenes.valid()
            || !c.rest.valid()
            || !crate::osd::valid(&c.osd)
            || !crate::spaces::valid(&c.spaces)
            || !crate::rules::valid(&c.rules)
            || !crate::desk::valid(&c.desk)
            || !c.corners.valid()
            || !c.quiet.valid()
            || !c.island.valid()
            || !c.agenda.valid()
            || !c.weather.valid()
            || !c.mind.valid()
            || !c.hooks.valid()
            || !c
                .pinned
                .iter()
                .all(|p| crate::apps::pinnable(p) || crate::extras::parse(p).is_some())
        {
            return Err(tr!("Revisá los valores de config.toml").into());
        }
        Ok(())
    }
    pub fn factory() -> Self {
        static BASE: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
        BASE.get_or_init(|| {
            Self::parse(include_str!("../config.example.toml")).expect("plantilla válida")
        })
        .clone()
    }
    /// Vuelve a las medidas de la plantilla sin tocar anclados, colores ni preferencias.
    pub fn reset_sizes(&mut self) {
        let base = themes::reference(self, &Self::factory());
        for k in knob::sizes() {
            k.set(self, k.get(&base))
        }
        self.bar_shape = base.bar_shape;
    }
    pub fn protect(&mut self) {
        crate::hotkey::renew(&mut self.hotkeys);
        if crate::recovery::safe() {
            self.style = "minimal".into();
            self.wallpaper = false;
            self.blur = false;
            self.mode = "dark".into();
            self.theme.clear();
            self.seed = "#b29cff".into();
            self.replace_taskbar = false;
            self.widgets = false;
            self.hotkeys.clear()
        }

        if crate::paths::isolated() {
            self.replace_taskbar &= !crate::taskbar::barred();
            self.reserve_bar = false;
            self.dock_reserve = false;
            self.hotkeys.clear()
        }
    }
    /// Si ahora corresponde el modo oscuro.
    pub fn dark(&self) -> bool {
        use crate::ambient;
        match self.mode.as_str() {
            "light" => false,
            "windows" => !ambient::light_apps(),
            "schedule" => ambient::night(ambient::now(), &self.light_from, &self.dark_from),
            _ => true,
        }
    }
    /// Tamaño del texto, incluido el que se eligió en la accesibilidad de Windows.
    pub fn text(&self) -> f32 {
        self.text_scale * crate::ambient::text_factor()
    }
    /// Alto de una fila de un panel, en unidades.
    pub fn unit(&self) -> i32 {
        match self.density.as_str() {
            _ if self.touch => 46,
            "compact" => 32,
            "wide" => 44,
            _ => 36,
        }
    }
    pub fn load() -> Result<Self, String> {
        crate::config::load_file(&crate::paths::config(), false)
    }
    pub fn save(&self) -> Result<(), String> {
        if crate::recovery::safe() {
            return Err(tr!("Reiniciá para guardar fuera del modo seguro").into());
        }
        crate::config::save_at(self, &crate::paths::config())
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
/// De qué está hecha una superficie.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Material {
    /// Un color, sin luces.
    #[default]
    Plain,
    Glass,
    /// Más transparente y con el filo encendido en dos puntas, como una gota.
    Liquid,
    /// Vidrio esmerilado, con grano.
    Frost,
}
pub const MATERIALS: [(&str, &str); 4] = [
    ("plain", "Plano"),
    ("glass", "Cristal"),
    ("liquid", "Cristal líquido"),
    ("frost", "Escarcha"),
];
impl Material {
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "plain" => Self::Plain,
            "glass" => Self::Glass,
            "liquid" => Self::Liquid,
            "frost" => Self::Frost,
            _ => return None,
        })
    }
    /// Tinte, brillo y viveza con los que cada uno se luce. Después se retocan.
    pub fn usual(self) -> (f32, f32, f32) {
        match self {
            Self::Plain => (0.7, 0., 1.),
            Self::Glass => (0.62, 0.6, 1.4),
            Self::Liquid => (0.5, 0.8, 1.8),
            Self::Frost => (0.76, 0.5, 1.2),
        }
    }
}
#[derive(Clone)]
pub struct Theme {
    pub contrast: bool,
    /// Hay desenfoque detrás: los fondos y las capas suaves son translúcidos.
    pub glass: bool,
    pub bg: u32,
    /// Fondo de la barra y de los paneles.
    pub bar: u32,
    pub panel: u32,
    pub fg: u32,
    pub accent: u32,
    pub tile: u32,
    pub edge: u32,
    pub muted: u32,
    pub alert: u32,
    /// Grosor del borde en unidades lógicas, su color y si lleva brillo por dentro.
    pub border: f32,
    pub rim: u32,
    pub glow: bool,
    pub material: Material,
    /// Luz del material, de 0 a 1.
    pub shine: f32,
    /// Segundo color, para iconos, adornos y degradados.
    pub second: u32,
    /// Degradado de las superficies, si el tema lo trae.
    pub sky: Option<[u32; 2]>,
    /// Adorno de títulos y puntas del dock.
    pub charm: crate::charm::Charm,
    /// Radios de paneles, de lo que llevan adentro y de los menús.
    pub radius: i32,
    pub inner: i32,
    pub menu: i32,
    pub font: String,
    /// El acento se acercó al texto para que se lea.
    pub tuned: bool,
    /// Acento y alerta como los pide el tema. Sin tema no se corrigen.
    raw: Option<(u32, u32)>,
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
        Self::with(c, wall, glass::active())
    }
    /// Capa suave de texto sobre el fondo: separadores, botones y bordes.
    pub fn soft(&self, t: f32) -> u32 {
        if self.glass {
            alpha(self.fg, t)
        } else {
            mix(self.bg, self.fg, t)
        }
    }
    pub fn dark(&self) -> bool {
        ratio(self.bg, 0) < ratio(self.bg, 0xff_ffff)
    }
    /// Lo que aclara la luz de arriba de una superficie, de 0 a 1. Nada sin material.
    pub fn sheen(&self) -> f32 {
        let most = match (self.material, self.dark()) {
            _ if self.contrast => 0.,
            (Material::Plain, _) => 0.,
            (Material::Glass, true) => 0.07,
            (Material::Liquid, true) => 0.1,
            (Material::Frost, true) => 0.06,
            (Material::Glass, false) => 0.34,
            (Material::Liquid, false) => 0.42,
            (Material::Frost, false) => 0.28,
        };
        most * self.shine / shine()
    }
    /// Fuerza del filo de luz. La de fábrica es 1.
    pub fn rim_light(&self) -> f32 {
        if self.contrast || self.material == Material::Plain {
            0.
        } else {
            self.shine / shine()
        }
    }
    /// Los colores que una superficie toma en sus puntas, con la misma transparencia.
    pub fn layers(&self, fill: u32) -> Vec<u32> {
        let tint = fill & 0xff00_0000;
        let mut out = vec![fill];
        out.extend(self.sky.into_iter().flatten().map(|c| c & 0xff_ffff | tint));
        out
    }
    /// Un control que ahora no se puede usar.
    pub fn faint(&self) -> u32 {
        if self.contrast {
            // El borde tiene acá el color del texto: parecería disponible.
            self.soft(0.45)
        } else {
            self.edge
        }
    }
    /// Colores del sistema, los que Windows cambia con el contraste alto.
    pub fn plain() -> Self {
        use windows_sys::Win32::Graphics::Gdi::*;
        let color = |index| {
            let [r, g, b, _] = unsafe { GetSysColor(index) }.to_le_bytes();
            u32::from_be_bytes([255, r, g, b])
        };
        Self {
            contrast: true,
            glass: false,
            bg: color(COLOR_WINDOW),
            bar: color(COLOR_WINDOW),
            panel: color(COLOR_WINDOW),
            fg: color(COLOR_WINDOWTEXT),
            accent: color(COLOR_HOTLIGHT),
            // El botón de Windows tiene acá el color del fondo: lo elegido no se distinguiría.
            tile: mix(color(COLOR_WINDOW), color(COLOR_WINDOWTEXT), 0.22),
            edge: color(COLOR_WINDOWTEXT),
            muted: color(COLOR_WINDOWTEXT),
            alert: color(COLOR_HOTLIGHT),
            // Con contraste alto el borde siempre se ve, diga lo que diga la configuración.
            border: 2.,
            rim: color(COLOR_WINDOWTEXT),
            glow: false,
            material: Material::Plain,
            shine: 0.,
            second: color(COLOR_WINDOWTEXT),
            sky: None,
            charm: Default::default(),
            radius: panel_radius(),
            inner: inner_radius(),
            menu: 14,
            font: font(),
            tuned: false,
            raw: None,
        }
    }
    pub fn with(c: &Config, wall: &str, glass: bool) -> Self {
        if Self::contrast() {
            let mut t = Self::plain();
            t.retint(c);
            return t;
        }
        Self::build(c, wall, glass)
    }
    /// Sin cristal ni contraste alto: los colores de un tema para guardar o comparar.
    pub fn solid(c: &Config, wall: &str) -> Self {
        Self::build(c, wall, false)
    }
    /// Con la paleta de un tema que todavía no se guardó.
    pub fn of(palette: themes::Colors, c: &Config, glass: bool) -> Self {
        if Self::contrast() {
            return Self::with(c, "", glass);
        }
        Self::paint(Some(palette), c, "", glass)
    }
    fn build(c: &Config, wall: &str, glass: bool) -> Self {
        let palette = themes::find(&c.theme).and_then(|f| f.colors(c.dark()));
        Self::paint(palette, c, wall, glass)
    }
    fn paint(palette: Option<themes::Colors>, c: &Config, wall: &str, glass: bool) -> Self {
        let dark = c.dark();
        let dark = palette.map_or(dark, |p| p.dark);
        let from_wall = match palette {
            Some(_) => c.accent_from == "wallpaper",
            None => c.wallpaper,
        };
        let seed = if from_wall { draw::sample(wall) } else { None }
            .unwrap_or_else(|| themes::hex(&c.seed).unwrap_or(0xffb29cff));
        let [_, r, g, b] = seed.to_be_bytes();
        let high = r.max(g).max(b);
        let low = r.min(g).min(b);
        let seed = if from_wall && high - low >= 20 {
            let tone = |v: u8| (u32::from(v - low) * 156 / u32::from(high - low) + 70) as u8;
            u32::from_be_bytes([255, tone(r), tone(g), tone(b)])
        } else {
            seed
        };
        let (base, fg, accent) = if dark {
            (0x14151b, 0xfff9f9ff, mix(seed, 0xffffff, 0.5))
        } else {
            (0xfafaff, 0xff13141b, mix(seed, 0x090b13, 0.58))
        };
        let bg = mix(base, seed, if c.style == "material" { 0.13 } else { 0.045 });
        let alert = if dark { 0xffff9a98 } else { 0xff992228 };
        let (bg, fg, accent, alert) = match palette {
            Some(p) if c.accent_from == "theme" => (p.bg, p.fg, p.accent, p.alert),
            Some(p) => (p.bg, p.fg, accent, p.alert),
            None => (bg, fg, accent, alert),
        };
        let mut t = Self {
            contrast: false,
            glass,
            bg,
            bar: bg,
            panel: bg,
            fg,
            accent,
            tile: 0,
            edge: mix(bg, fg, 0.26),
            muted: mix(bg, fg, 0.75),
            alert,
            border: c.border,
            rim: 0,
            glow: c.border_glow,
            material: Material::Plain,
            shine: 0.,
            second: palette
                .filter(|_| c.accent_from == "theme")
                .map_or_else(|| crate::tone::turn(accent, 55.), |p| p.second),
            sky: palette.and_then(|p| p.sky),
            charm: palette.map_or(Default::default(), |p| p.charm),
            radius: c.panel_radius,
            inner: c.inner_radius,
            menu: 14,
            font: c.font.clone(),
            tuned: false,
            raw: palette.map(|_| (accent, alert)),
        };
        t.retint(c);
        t
    }
    /// Aplica tinte, bordes y radios sin volver a leer el fondo de pantalla.
    pub fn retint(&mut self, c: &Config) {
        self.radius = c.panel_radius;
        // Un control no puede quedar más redondo que el panel que lo contiene.
        self.inner = c.inner_radius.min(self.radius.max(4));
        self.menu = match c.menus.radius {
            r if r < 0 => self.radius * 7 / 10,
            r => r,
        };
        self.font.clone_from(&c.font);
        if self.contrast {
            return;
        }
        self.material = Material::of(&c.material).unwrap_or_default();
        self.shine = c.shine;
        if c.ornament != "theme" {
            self.charm = crate::charm::of(&c.ornament).unwrap_or_default()
        }
        self.soak(c.tint);
        self.border = c.border;
        self.glow = c.border_glow;
        let line = match c.border_color.as_str() {
            "edge" => self.fg,
            "accent" => self.accent,
            own => themes::hex(own).unwrap_or(self.fg),
        };
        self.rim = alpha(line, c.border_alpha);
    }
    /// Lleva el cristal a este tinte, o al que haga falta para leer, y ajusta los colores que se
    /// apoyan en él.
    pub fn soak(&mut self, tint: f32) {
        if self.glass {
            // La luz del material aclara lo oscuro: se compensa con más tinte y el texto se lee
            // igual que sin ella.
            let light = if self.dark() { self.sheen() } else { 0. };
            let thick = |tint: f32| (tint / (1. - light)).min(1.);
            // Con un tinte más bajo del que hace falta para leer, manda el que hace falta.
            let grounds: Vec<u32> = self.layers(self.bg);
            let tint = themes::enough(self.bg, self.fg, &grounds, tint);
            self.bar = alpha(self.bg, thick(tint));
            self.panel = alpha(self.bg, thick(themes::panel_tint(tint)));
        }
        if let Some((accent, alert)) = self.raw {
            let layers = self.layers(self.panel);
            self.accent = themes::readable(accent, self.fg, &layers);
            self.alert = themes::readable(alert, self.fg, &layers);
            self.tuned = self.accent != accent
        }
        self.tile = if self.glass {
            alpha(self.accent, 0.2)
        } else {
            mix(self.bg, self.accent, 0.16)
        };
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
    assert!(!c.replace_taskbar && c.reserve_bar);
    assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).unwrap(), c);
    let mut bad = c.clone();
    bad.zoom = f32::NAN;
    assert!(Config::parse(&toml::to_string(&bad).unwrap()).is_err());
    assert_eq!(mix(0xff0000, 0x0000ff, 0.5), 0xff800080);
    assert!(wave(0., 2.5) > wave(1., 2.5) && wave(1., 2.5) > wave(2., 2.5));
    assert_eq!(wave(3., 2.5), 0.);
}
/// El texto se lee aunque detrás haya una ventana blanca o negra.
#[test]
fn glass_keeps_text_readable() {
    // Lo que se ve al poner una capa translúcida sobre un fondo.
    let over = |layer: u32, behind| mix(behind, layer, (layer >> 24) as f32 / 255.);
    let mut c = Config::parse(include_str!("../config.example.toml")).unwrap();
    c.wallpaper = false;
    for dark in [true, false] {
        for (tint, minimum) in [(tint(), 4.5), (0.5, 3.)] {
            c.mode = if dark { "dark" } else { "light" }.into();
            c.tint = tint;
            let t = Theme::with(&c, "", true);
            for behind in [0xffffff, 0x000000] {
                let bar = ratio(t.fg, over(t.bar, behind));
                let small = ratio(t.muted, over(t.panel, behind));
                assert!(bar >= minimum, "barra {dark} {tint}: {bar:.1}");
                assert!(small >= minimum, "panel {dark} {tint}: {small:.1}");
            }
        }
    }
    let solid = Theme::with(&c, "", false);
    assert_eq!((solid.bar, solid.panel), (solid.bg, solid.bg));
}

pub fn ratio(a: u32, b: u32) -> f32 {
    let light = |c: u32| {
        [(16, 0.2126), (8, 0.7152), (0, 0.0722)]
            .into_iter()
            .map(|(shift, weight)| {
                let v = ((c >> shift) & 255) as f32 / 255.;
                weight
                    * if v <= 0.04045 {
                        v / 12.92
                    } else {
                        ((v + 0.055) / 1.055).powf(2.4)
                    }
            })
            .sum::<f32>()
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
