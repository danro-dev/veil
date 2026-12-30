//! Archivos de tema: cuatro colores y, si querés, la forma. Lo demás se deriva en `theme.rs`.
use crate::{
    charm::{self, Charm},
    paths, plates,
    theme::{alpha, mix, ratio, Config, MATERIALS},
    tone,
};
use serde::{Deserialize, Serialize};
use std::{fs, sync::Mutex};

/// Los de fábrica: identificador y archivo, en el orden de la galería.
const FACTORY: [(&str, &str); 26] = [
    ("noche", include_str!("../assets/temas/noche.toml")),
    ("horizonte", include_str!("../assets/temas/horizonte.toml")),
    ("liquido", include_str!("../assets/temas/liquido.toml")),
    ("polar", include_str!("../assets/temas/polar.toml")),
    ("atardecer", include_str!("../assets/temas/atardecer.toml")),
    (
        "medianoche",
        include_str!("../assets/temas/medianoche.toml"),
    ),
    ("rosa", include_str!("../assets/temas/rosa.toml")),
    ("coquette", include_str!("../assets/temas/coquette.toml")),
    ("fucsia", include_str!("../assets/temas/fucsia.toml")),
    ("lila", include_str!("../assets/temas/lila.toml")),
    ("mariposa", include_str!("../assets/temas/mariposa.toml")),
    ("algodon", include_str!("../assets/temas/algodon.toml")),
    ("kawaii", include_str!("../assets/temas/kawaii.toml")),
    ("durazno", include_str!("../assets/temas/durazno.toml")),
    ("cereza", include_str!("../assets/temas/cereza.toml")),
    ("matcha", include_str!("../assets/temas/matcha.toml")),
    ("menta", include_str!("../assets/temas/menta.toml")),
    ("ambar", include_str!("../assets/temas/ambar.toml")),
    ("oceano", include_str!("../assets/temas/oceano.toml")),
    ("lavanda", include_str!("../assets/temas/lavanda.toml")),
    ("papel", include_str!("../assets/temas/papel.toml")),
    ("bosque", include_str!("../assets/temas/bosque.toml")),
    ("brasa", include_str!("../assets/temas/brasa.toml")),
    ("grafito", include_str!("../assets/temas/grafito.toml")),
    ("neon", include_str!("../assets/temas/neon.toml")),
    ("onix", include_str!("../assets/temas/onix.toml")),
];
/// Los que van en «Cristal» y en «Suaves». Los demás se reparten por la paleta que traen.
const GLASS: [&str; 9] = [
    "horizonte",
    "liquido",
    "polar",
    "atardecer",
    "medianoche",
    "menta",
    "ambar",
    "oceano",
    "mariposa",
];
const SOFT: [&str; 12] = [
    "rosa", "coquette", "fucsia", "lila", "mariposa", "algodon", "kawaii", "durazno", "cereza",
    "matcha", "lavanda", "papel",
];
/// Estantes de la galería.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shelf {
    #[default]
    All,
    Glass,
    Soft,
    Dark,
    Light,
    Own,
}
impl Shelf {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::All, "Todos"),
        (Self::Glass, "Cristal"),
        (Self::Soft, "Suaves"),
        (Self::Dark, "Oscuros"),
        (Self::Light, "Claros"),
        (Self::Own, "Tuyos"),
    ];
    pub fn holds(self, id: &str, file: &File) -> bool {
        match self {
            Self::All => true,
            Self::Glass => GLASS.contains(&id),
            Self::Soft => SOFT.contains(&id),
            Self::Dark => file.dark.is_some(),
            Self::Light => file.light.is_some(),
            Self::Own => !factory(id),
        }
    }
    /// En «Claros» y «Oscuros» se muestra y se elige esa versión.
    pub fn mode(self) -> Option<&'static str> {
        match self {
            Self::Dark => Some("dark"),
            Self::Light => Some("light"),
            _ => None,
        }
    }
}
/// Un tema es texto corto: algo más grande no es un tema.
pub const LIMIT: usize = 64 * 1024;
/// Contraste mínimo de cualquier texto.
pub const READABLE: f32 = 4.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub author: String,
    /// Adorno de títulos y puntas del dock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ornament: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<Palette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<Palette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icons: Option<Icons>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Text>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub background: String,
    pub text: String,
    pub accent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<String>,
    /// Los dos colores entre los que va el fondo de los paneles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<[String; 2]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub radius: i32,
    pub panel_radius: i32,
    pub border: f32,
    pub border_color: String,
    pub border_alpha: f32,
    pub shadow: f32,
    pub glass: bool,
    pub tint: f32,
    // Lo que sigue llegó después: un tema viejo no lo trae y deja lo que haya.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shine: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saturation: Option<f32>,
}
/// Cómo se visten los iconos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icons {
    pub style: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signs: Option<bool>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub scale: Option<f32>,
}
/// Colores ya leídos de una paleta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub dark: bool,
    pub bg: u32,
    pub fg: u32,
    pub accent: u32,
    pub alert: u32,
    pub second: u32,
    pub sky: Option<[u32; 2]>,
    pub charm: Charm,
}
pub fn hex(s: &str) -> Option<u32> {
    let digits = s.strip_prefix('#').filter(|d| d.len() == 6)?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(0xff000000 | u32::from_str_radix(digits, 16).ok()?)
}
pub fn text(color: u32) -> String {
    format!("#{:06x}", color & 0xffffff)
}
impl Palette {
    pub fn colors(&self, dark: bool) -> Result<Colors, String> {
        let read = |name: &str, v: &str| {
            hex(v).ok_or_else(|| {
                say!(
                    "{name} tiene que ser un color #rrggbb, no «{v}»",
                    "{name} has to be a #rrggbb color, not “{v}”"
                )
            })
        };
        let usual = if dark { 0xffff9a98 } else { 0xff992228 };
        let accent = read("accent", &self.accent)?;
        Ok(Colors {
            dark,
            bg: read("background", &self.background)?,
            fg: read("text", &self.text)?,
            accent,
            alert: match &self.alert {
                Some(v) => read("alert", v)?,
                None => usual,
            },
            second: match &self.second {
                Some(v) => read("second", v)?,
                None => tone::turn(accent, 55.),
            },
            sky: match &self.gradient {
                Some([a, b]) => Some([read("gradient", a)?, read("gradient", b)?]),
                None => None,
            },
            charm: Charm::None,
        })
    }
}
/// Peor contraste de un color sobre una capa, con una ventana blanca o negra detrás.
pub fn worst(color: u32, layer: u32) -> f32 {
    let over = |behind| mix(behind, layer, (layer >> 24) as f32 / 255.);
    ratio(color, over(0xffffff)).min(ratio(color, over(0)))
}
/// Acerca un color al del texto hasta que se lea sobre todas esas capas.
pub fn readable(color: u32, fg: u32, layers: &[u32]) -> u32 {
    (0..=20)
        .map(|i| mix(color, fg, i as f32 / 20.))
        .find(|c| layers.iter().all(|l| worst(*c, *l) >= READABLE))
        .unwrap_or(fg)
}
impl Colors {
    /// El fondo y las dos puntas de su degradado.
    fn grounds(&self) -> Vec<u32> {
        let mut out = vec![self.bg];
        out.extend(self.sky.into_iter().flatten());
        out
    }
}
/// Tinte más bajo, desde este, con el que se lee todo el texto de una paleta.
pub fn clear_tint(c: &Colors, from: f32) -> f32 {
    enough(c.bg, c.fg, &c.grounds(), from)
}
/// Lo mismo para un fondo, su texto y todos los colores que toma el fondo.
pub fn enough(bg: u32, fg: u32, grounds: &[u32], from: f32) -> f32 {
    let ok = |tint: f32| {
        grounds.iter().all(|ground| {
            worst(fg, alpha(*ground, tint)) >= READABLE
                && worst(mix(bg, fg, 0.75), alpha(*ground, panel_tint(tint))) >= READABLE
        })
    };
    (0..=45)
        .map(|i| ((from * 100.).round() + i as f32) / 100.)
        .take_while(|t| *t <= 0.95)
        .find(|t| ok(*t))
        .unwrap_or(0.95)
}
/// Los paneles tienen texto pequeño y secundario: llevan más tinte que la barra.
pub fn panel_tint(tint: f32) -> f32 {
    tint + (1. - tint) * 0.5
}
/// Línea donde aparece una clave, para nombrarla en el aviso.
fn line(s: &str, field: &str) -> usize {
    let at = |l: &str| {
        let l = l.trim_start_matches(['[', ' ']);
        l.strip_prefix(field)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    };
    s.lines().position(at).map_or(1, |n| n + 1)
}
/// Lee un tema. Rechaza todo lo que no sea un color, una medida o una letra.
/// El segundo valor cuenta lo que hubo que corregir para que se lea.
pub fn parse(s: &str) -> Result<(File, Vec<&'static str>), String> {
    if s.len() > LIMIT {
        return Err(tr!("Un tema ocupa menos de 64 KB").into());
    }
    let mut file: File = toml::from_str(s.trim_start_matches('\u{feff}')).map_err(|e| {
        let msg = e.message().to_owned();
        let field = msg.split('`').nth(1).unwrap_or("");
        let n = match e.span() {
            Some(p) if p.start > 0 => 1 + s[..p.start.min(s.len())].matches('\n').count(),
            _ => line(s, field),
        };
        if msg.contains("unknown field") {
            say!(
                "Línea {n}: un tema no puede llevar «{field}»",
                "Line {n}: a theme can’t have “{field}”"
            )
        } else {
            say!("Línea {n}: {msg}", "Line {n}: {msg}")
        }
    })?;
    if file.format != 1 {
        return Err(say!(
            "Línea {}: formato no admitido",
            "Line {}: unsupported format",
            line(s, "format")
        ));
    }
    let name = file.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
        return Err(say!(
            "Línea {}: el nombre lleva de 1 a 40 letras",
            "Line {}: the name takes 1 to 40 letters",
            line(s, "name")
        ));
    }
    file.name = name;
    if file.dark.is_none() && file.light.is_none() {
        return Err(tr!("Falta una paleta [dark] o [light]").into());
    }
    let mut fixed = vec![];
    if let Some(v) = &mut file.shape {
        for (key, now, min, max) in [
            ("tint", v.tint, 0.5, 0.95),
            ("shine", v.shine.unwrap_or(0.), 0., 1.),
            ("saturation", v.saturation.unwrap_or(1.), 1., 2.),
            ("shadow", v.shadow, 0., 1.),
            ("border", v.border, 0., 4.),
            ("border_alpha", v.border_alpha, 0., 1.),
            ("radius", v.radius as f32, 0., 80.),
            ("panel_radius", v.panel_radius as f32, 0., 32.),
        ] {
            if !(min..=max).contains(&now) {
                let n = line(s, key);
                return Err(say!(
                    "Línea {n}: {key} va de {min} a {max}",
                    "Line {n}: {key} goes from {min} to {max}"
                ));
            }
        }
        if !matches!(v.border_color.as_str(), "edge" | "accent") && hex(&v.border_color).is_none() {
            return Err(say!(
                "Línea {}: border_color admite edge, accent o #rrggbb",
                "Line {}: border_color takes edge, accent or #rrggbb",
                line(s, "border_color")
            ));
        }
        listed(s, "material", v.material.as_deref(), &MATERIALS)?
    }
    if let Some(v) = &file.icons {
        listed(s, "style", Some(&v.style), &plates::STYLES)?;
        listed(s, "shape", v.shape.as_deref(), &plates::SHAPES)?;
        let color = v.color.as_deref().unwrap_or("icon");
        if !matches!(color, "icon" | "accent" | "theme") && hex(color).is_none() {
            return Err(say!(
                "Línea {}: color admite icon, accent, theme o #rrggbb",
                "Line {}: color takes icon, accent, theme or #rrggbb",
                line(s, "color")
            ));
        }
        if !(0.5..=0.9).contains(&v.scale.unwrap_or(0.7)) {
            return Err(say!(
                "Línea {}: scale de los iconos va de 0,5 a 0,9",
                "Line {}: the icons’ scale goes from 0.5 to 0.9",
                line(s, "scale")
            ));
        }
    }
    listed(s, "ornament", file.ornament.as_deref(), &charm::NAMES)?;
    if let Some(v) = file.text.as_ref().and_then(|t| t.scale) {
        if !(0.85..=1.5).contains(&v) {
            let n = line(s, "scale");
            return Err(say!(
                "Línea {n}: scale va de 0,85 a 1,5",
                "Line {n}: scale goes from 0.85 to 1.5"
            ));
        }
    }
    if let Some(name) = file.text.as_ref().and_then(|t| t.family.as_ref()) {
        if name.chars().count() > 60 || name.chars().any(char::is_control) {
            let n = line(s, "family");
            return Err(say!(
                "Línea {n}: revisá el nombre de la letra",
                "Line {n}: check the font name"
            ));
        }
    }
    for dark in [true, false] {
        let palette = if dark { &file.dark } else { &file.light };
        let Some(palette) = palette else { continue };
        let c = palette.colors(dark).map_err(|e| {
            say!(
                "Línea {}: {e}",
                "Line {}: {e}",
                line(s, e.split(' ').next().unwrap_or(""))
            )
        })?;
        let now = c.grounds().into_iter().map(|bg| ratio(c.fg, bg));
        let now = now.fold(f32::INFINITY, f32::min);
        if now < READABLE {
            return Err(say!(
                "Línea {}: el texto no se lee sobre el fondo ({now:.1} a 1; hace falta 4,5)",
                "Line {}: the text isn’t readable on the background ({now:.1} to 1; it needs 4.5)",
                line(s, "text")
            ));
        }
        let tint = file.shape.as_ref().map_or(0.62, |v| v.tint);
        let clear = clear_tint(&c, tint);
        if let Some(shape) = file.shape.as_mut().filter(|_| clear > tint) {
            shape.tint = clear;
            fixed.push(tr!("Subí el tinte para que se lea sobre cualquier ventana"))
        }
        let panels: Vec<u32> = c
            .grounds()
            .into_iter()
            .map(|bg| alpha(bg, panel_tint(clear)))
            .collect();
        if readable(c.accent, c.fg, &panels) != c.accent {
            fixed.push(tr!("Ajusté el acento para que se lea"))
        }
    }
    fixed.dedup();
    Ok((file, fixed))
}
/// Un valor que solo admite los de una lista.
fn listed(
    s: &str,
    key: &str,
    value: Option<&str>,
    allowed: &[(&'static str, &'static str)],
) -> Result<(), String> {
    match value {
        Some(v) if !allowed.iter().any(|a| a.0 == v) => {
            let n = line(s, key);
            let list: Vec<&str> = allowed.iter().map(|a| a.0).collect();
            let list = list.join(", ");
            Err(say!(
                "Línea {n}: {key} admite {list}",
                "Line {n}: {key} accepts {list}"
            ))
        }
        _ => Ok(()),
    }
}
/// El tema que se está retocando. Se ve en todas partes antes de guardarse.
static DRAFT: Mutex<Option<(String, File)>> = Mutex::new(None);
pub fn draft(id: &str, file: Option<File>) {
    if let Ok(mut d) = DRAFT.lock() {
        *d = file.map(|f| (id.into(), f))
    }
}
/// Si el tema tiene cambios sin guardar.
pub fn drafted(id: &str) -> bool {
    DRAFT
        .lock()
        .is_ok_and(|d| d.as_ref().is_some_and(|d| d.0 == id))
}
/// Los colores de un tema que se pueden retocar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Role {
    #[default]
    Ground,
    Text,
    Accent,
    Second,
    Alert,
}
impl Role {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Ground, "Fondo"),
        (Self::Text, "Texto"),
        (Self::Accent, "Acento"),
        (Self::Second, "Segundo color"),
        (Self::Alert, "Alerta"),
    ];
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|r| r.0 == self)
            .map_or("", |r| tr!(r.1))
    }
}
impl File {
    /// Un color de una de sus dos versiones.
    pub fn role(&self, dark: bool, role: Role) -> Option<u32> {
        let palette = if dark { &self.dark } else { &self.light };
        let c = palette.as_ref()?.colors(dark).ok()?;
        Some(match role {
            Role::Ground => c.bg,
            Role::Text => c.fg,
            Role::Accent => c.accent,
            Role::Second => c.second,
            Role::Alert => c.alert,
        })
    }
    /// Cambia un color. El degradado acompaña al fondo y el texto se corre hasta que se lee: un
    /// tema que no se lee no se podría volver a abrir. Devuelve si hubo que correrlo.
    pub fn paint(&mut self, dark: bool, role: Role, color: u32) -> bool {
        let slot = if dark {
            &mut self.dark
        } else {
            &mut self.light
        };
        let Some((now, p)) = slot.as_mut().and_then(|p| Some((p.colors(dark).ok()?, p))) else {
            return false;
        };
        let mut next = Colors { ..now };
        match role {
            Role::Ground => {
                next.bg = color | 0xff00_0000;
                let (old, new) = (tone::split(now.bg), tone::split(color));
                next.sky = now.sky.map(|sky| {
                    sky.map(|end| {
                        let [l, c, h] = tone::split(end);
                        // Un fondo gris no tiene hacia dónde girar: queda el tono del borde.
                        let turn = if old[1].min(new[1]) < 0.01 {
                            0.
                        } else {
                            new[2] - old[2]
                        };
                        let force = (c + new[1] - old[1]).max(0.);
                        tone::join([(l + new[0] - old[0]).clamp(0., 1.), force, h + turn])
                    })
                })
            }
            Role::Text => next.fg = color | 0xff00_0000,
            Role::Accent => p.accent = text(color),
            Role::Second => p.second = Some(text(color)),
            Role::Alert => p.alert = Some(text(color)),
        }
        let mut moved = false;
        if matches!(role, Role::Ground | Role::Text) {
            moved = next.mend();
            p.background = text(next.bg);
            p.text = text(next.fg);
            p.gradient = next.sky.map(|s| s.map(text))
        }
        moved
    }
}
impl Colors {
    /// Lleva el texto hacia el blanco o el negro hasta que se lea en todo el degradado.
    fn mend(&mut self) -> bool {
        let clear = |c: &Self, fg: u32| c.grounds().iter().all(|bg| ratio(fg, *bg) >= READABLE);
        if clear(self, self.fg) {
            return false;
        }
        let pole = if ratio(0xffff_ffff, self.bg) >= ratio(0xff00_0000, self.bg) {
            0xffff_ffff
        } else {
            0xff00_0000
        };
        let (from, bg, sky) = (self.fg, self.bg, self.sky);
        for near in 0..=4 {
            // Con las puntas muy separadas no hay texto que sirva: se acercan al fondo.
            self.sky = sky.map(|s| s.map(|end| mix(end, bg, near as f32 / 4.)));
            let found = (0..=20).map(|i| mix(from, pole, i as f32 / 20.));
            if let Some(fg) = found.into_iter().find(|fg| clear(self, *fg)) {
                self.fg = fg;
                break;
            }
        }
        true
    }
}
/// Números al azar que siempre salen igual para la misma semilla.
struct Dice(u64);
impl Dice {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }
    fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.next(list.len())]
    }
}
/// «Sorprendeme»: otro tema, con un acento y unos iconos que le quedan bien.
pub fn surprise(c: &Config, seed: u64) -> Config {
    let mut dice = Dice(seed);
    let others: Vec<&str> = FACTORY
        .iter()
        .map(|f| f.0)
        .filter(|id| *id != c.theme)
        .collect();
    let id = dice.pick(&others);
    let mut out = c.clone();
    let Some(file) = find(id) else { return out };
    out.theme = id.into();
    out.accent_from = "theme".into();
    file.dress(&mut out);
    let Some(colors) = file.colors(out.dark()) else {
        return out;
    };
    // De cada tres, una vez el acento sale del segundo color y otra se corre apenas de tono.
    let accent = match dice.next(3) {
        0 => Some(colors.second),
        1 => Some(tone::turn(
            colors.accent,
            dice.pick(&[-28., -18., 18., 28.]),
        )),
        _ => None,
    };
    if let Some(accent) = accent.filter(|a| !tone::gray(*a)) {
        out.seed = text(accent);
        out.accent_from = "manual".into()
    }
    let styles: &[&str] = match (colors.dark, SOFT.contains(&id), GLASS.contains(&id)) {
        (false, true, _) => &["pastel", "clay", "gradient", "glass"],
        (true, true, _) => &["gradient", "clay", "glass", "neon"],
        (false, _, true) => &["glass", "gradient", "pastel"],
        (true, _, true) => &["glass", "gradient", "neon"],
        (false, ..) => &["gradient", "pastel", "outline", "plate"],
        _ => &["gradient", "neon", "outline", "plate"],
    };
    out.icon_style = dice.pick(styles).into();
    // Las formas con gracia van con los temas que la tienen.
    let shapes: &[&str] = if SOFT.contains(&id) {
        &["squircle", "circle", "flower", "squircle", "heart"]
    } else {
        &["squircle", "rounded", "circle", "squircle", "hexagon"]
    };
    out.icon_shape = dice.pick(shapes).into();
    out.icon_color = dice.pick(&["icon", "theme", "accent", "icon"]).into();
    out.icon_scale = 0.74;
    out.icon_signs = true;
    out
}
fn folder() -> std::path::PathBuf {
    paths::root().join("temas")
}
/// Nombre de archivo a partir del nombre del tema.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in crate::search::fold(name).replace('ñ', "n").chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c)
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-')
        }
    }
    let out = out
        .trim_end_matches('-')
        .chars()
        .take(40)
        .collect::<String>();
    if out.is_empty() {
        "tema".into()
    } else {
        out
    }
}
pub fn safe_id(id: &str) -> bool {
    id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub fn find(id: &str) -> Option<File> {
    if let Some((_, s)) = FACTORY.iter().find(|f| f.0 == id) {
        return parse(s).ok().map(|v| v.0);
    }
    if id.is_empty() || !safe_id(id) {
        return None;
    }
    if let Some(draft) = DRAFT.lock().ok()?.as_ref().filter(|d| d.0 == id) {
        return Some(draft.1.clone());
    }
    let path = folder().join(format!("{id}.toml"));
    if fs::metadata(&path).ok()?.len() as usize > LIMIT {
        return None;
    }
    parse(&fs::read_to_string(path).ok()?).ok().map(|v| v.0)
}
/// Los de fábrica y después los tuyos, por nombre.
pub fn list() -> Vec<(String, File)> {
    let mut out: Vec<_> = FACTORY
        .iter()
        .filter_map(|(id, _)| {
            let mut file = find(id)?;
            file.name = tr!(&file.name).to_owned();
            Some(((*id).to_owned(), file))
        })
        .collect();
    let mut own: Vec<_> = fs::read_dir(folder())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let id = path.file_stem()?.to_str()?.to_owned();
            let ours = path.extension().is_some_and(|x| x == "toml");
            let repeated = FACTORY.iter().any(|f| f.0 == id);
            Some((id.clone(), find(&id).filter(|_| ours && !repeated)?))
        })
        .take(60)
        .collect();
    own.sort_by_key(|v| v.1.name.to_lowercase());
    out.extend(own);
    out
}
/// Cómo se llama en el idioma de la interfaz; los tuyos, como los escribiste.
pub fn title(id: &str) -> String {
    match find(id) {
        Some(file) if factory(id) => tr!(&file.name).into(),
        Some(file) => file.name,
        None => String::new(),
    }
}
pub fn factory(id: &str) -> bool {
    FACTORY.iter().any(|f| f.0 == id)
}
/// Guarda un tema tuyo sin pisar otro con el mismo nombre.
pub fn store(file: &File) -> Result<String, String> {
    let base = slug(&file.name);
    let id = (1..100)
        .map(|n| match n {
            1 => base.clone(),
            n => format!("{base}-{n}"),
        })
        .find(|id| !factory(id) && !folder().join(format!("{id}.toml")).exists())
        .ok_or(tr!("Ya hay demasiados temas con ese nombre"))?;
    rewrite(&id, file)?;
    Ok(id)
}
/// Vuelve a escribir un tema tuyo.
pub fn rewrite(id: &str, file: &File) -> Result<(), String> {
    if !safe_id(id) || factory(id) {
        return Err(tr!("No se pudo guardar").into());
    }
    let text = toml::to_string_pretty(file).map_err(|e| e.to_string())?;
    fs::write(folder().join(format!("{id}.toml")), text).map_err(|e| e.to_string())
}
pub fn forget(id: &str) -> bool {
    safe_id(id) && !factory(id) && fs::remove_file(folder().join(format!("{id}.toml"))).is_ok()
}
impl File {
    /// Paleta que corresponde. Si el tema trae una sola, esa.
    pub fn colors(&self, dark: bool) -> Option<Colors> {
        let pick = |d: bool| {
            let p = if d { &self.dark } else { &self.light };
            let charm = self.ornament.as_deref().and_then(charm::of);
            p.as_ref().and_then(|p| {
                Some(Colors {
                    charm: charm.unwrap_or_default(),
                    ..p.colors(d).ok()?
                })
            })
        };
        pick(dark).or_else(|| pick(!dark))
    }
    /// Copia la forma, la letra y los iconos a la configuración.
    pub fn dress(&self, c: &mut Config) {
        self.dress_icons(c);
        if let Some(v) = &self.shape {
            c.radius = v.radius;
            c.panel_radius = v.panel_radius;
            c.border = v.border;
            c.border_color.clone_from(&v.border_color);
            c.border_alpha = v.border_alpha;
            c.shadow = v.shadow;
            c.blur = v.glass;
            c.tint = v.tint;
            if let Some(name) = &v.material {
                c.material.clone_from(name)
            }
            c.shine = v.shine.unwrap_or(c.shine);
            c.saturation = v.saturation.unwrap_or(c.saturation)
        }
        if let Some(v) = &self.text {
            if let Some(name) = &v.family {
                c.font.clone_from(name)
            }
            if let Some(scale) = v.scale {
                c.text_scale = scale
            }
        }
    }
}
impl File {
    /// Solo los iconos. Un tema que no los trae deja los que haya.
    pub fn dress_icons(&self, c: &mut Config) {
        let Some(v) = self.icons.as_ref().filter(|_| c.theme_icons) else {
            return;
        };
        c.icon_style.clone_from(&v.style);
        if let Some(shape) = &v.shape {
            c.icon_shape.clone_from(shape)
        }
        if let Some(color) = &v.color {
            c.icon_color.clone_from(color)
        }
        c.icon_scale = v.scale.unwrap_or(c.icon_scale);
        c.icon_signs = v.signs.unwrap_or(c.icon_signs)
    }
}
/// Valores de referencia: los de fábrica con la forma del tema elegido.
pub fn reference(c: &Config, factory: &Config) -> Config {
    let mut base = factory.clone();
    if let Some(file) = find(&c.theme) {
        base.theme.clone_from(&c.theme);
        base.theme_icons = c.theme_icons;
        file.dress(&mut base)
    }
    base
}
/// El aspecto actual como tema, sin nada que identifique a la persona ni a su equipo.
pub fn export(c: &Config, name: &str, wall: &str) -> File {
    let palette = |dark: bool| {
        let mut one = c.clone();
        one.mode = if dark { "dark" } else { "light" }.into();
        let t = crate::Theme::solid(&one, wall);
        Palette {
            background: text(t.bg),
            text: text(t.fg),
            accent: text(t.accent),
            alert: Some(text(t.alert)),
            second: Some(text(t.second)),
            gradient: t.sky.map(|s| s.map(text)),
        }
    };
    let own = find(&c.theme);
    let has = |dark: bool| {
        own.as_ref()
            .is_none_or(|f| if dark { &f.dark } else { &f.light }.is_some())
    };
    File {
        format: 1,
        name: name.into(),
        author: String::new(),
        ornament: {
            let t = crate::Theme::solid(c, wall);
            (t.charm != Charm::None).then(|| t.charm.id().into())
        },
        dark: has(true).then(|| palette(true)),
        light: has(false).then(|| palette(false)),
        shape: Some(Shape {
            radius: c.radius,
            panel_radius: c.panel_radius,
            border: c.border,
            border_color: c.border_color.clone(),
            border_alpha: c.border_alpha,
            shadow: c.shadow,
            glass: c.blur,
            tint: c.tint,
            material: Some(c.material.clone()),
            shine: Some(c.shine),
            saturation: Some(c.saturation),
        }),
        icons: Some(Icons {
            style: c.icon_style.clone(),
            shape: Some(c.icon_shape.clone()),
            color: Some(c.icon_color.clone()),
            scale: Some(c.icon_scale),
            signs: Some(c.icon_signs),
        }),
        text: Some(Text {
            family: Some(c.font.clone()),
            scale: Some(c.text_scale),
        }),
    }
}

#[test]
fn factory_themes_are_readable() {
    let base = Config::factory();
    for id in GLASS.iter().chain(&SOFT) {
        assert!(factory(id), "{id}")
    }
    let both = FACTORY
        .iter()
        .flat_map(|f| ["dark", "light"].map(|m| (f, m)));
    for ((id, text), mode) in both {
        let (file, fixed) = parse(text).unwrap();
        // De fábrica no puede hacer falta corregir nada.
        assert!(fixed.is_empty(), "{id}: {fixed:?}");
        let id = *id;
        let mut c = base.clone();
        c.mode = mode.into();
        c.theme = id.into();
        file.dress(&mut c);
        c.validate().unwrap();
        for glass in [true, false] {
            let t = crate::Theme::with(&c, "", glass);
            // Lo peor de un color: en cualquier punta del degradado, con la luz del material
            // encima y con una ventana blanca o negra detrás.
            let over = |layer: u32, b| mix(b, layer, (layer >> 24) as f32 / 255.);
            let hard = |color: u32, fill: u32, last: u32| {
                let mut low = f32::INFINITY;
                for layer in t.layers(fill) {
                    for light in [0., t.sheen()] {
                        for behind in [0xffffff, 0] {
                            let seen = mix(over(layer, behind), 0xffffff, light);
                            low = low.min(ratio(color, over(last, seen)))
                        }
                    }
                }
                low
            };
            for (what, value) in [
                ("fondo", ratio(t.fg, t.bg)),
                ("barra", hard(t.fg, t.bar, 0)),
                ("secundario", hard(t.muted, t.panel, 0)),
                ("acento", hard(t.accent, t.panel, 0)),
                ("alerta", hard(t.alert, t.panel, 0)),
                ("mosaico", hard(t.fg, t.panel, t.tile)),
            ] {
                assert!(value >= READABLE, "{id} {glass} {what}: {value:.2}");
            }
        }
    }
}
#[test]
fn themes_are_checked() {
    let good = FACTORY[0].1;
    for (text, expected) in [
        (format!("pinned = []\n{good}"), "Línea 1"),
        (good.replace("#a5c5f5", "azul"), "accent"),
        (good.replace("#f4f5fb", "#14161f"), "no se lee"),
        (good.replace("format = 1", "format = 2"), "formato"),
        (good.replace("tint = 0.62", "tint = 7.0"), "tint"),
        (format!("{good}\n[hotkeys]\nx = \"y\""), "hotkeys"),
        ("a".repeat(1 << 20), "64 KB"),
        ("format = 1\nname = \"x\"".into(), "paleta"),
    ] {
        let e = parse(&text).unwrap_err();
        assert!(e.contains(expected), "{e}");
    }
    // Un acento apagado se corrige y se avisa; el tema no se rechaza.
    let (_, fixed) = parse(&good.replace("#a5c5f5", "#303848")).unwrap();
    assert_eq!(fixed, [tr!("Ajusté el acento para que se lea")]);
    let (file, fixed) = parse(&good.replace("tint = 0.62", "tint = 0.5")).unwrap();
    assert!(file.shape.unwrap().tint > 0.5 && fixed.len() == 1);
    assert_eq!(slug("Mi Tema · Año 2"), "mi-tema-ano-2");
    assert!(safe_id("mi-tema-2") && !safe_id("..\\x") && !safe_id("A"));
}
#[test]
fn exported_themes_come_back() {
    let mut c = Config::factory();
    c.wallpaper = false;
    c.border_color = "accent".into();
    c.pinned = vec![r"C:\Privado\secreto.exe".into()];
    let file = export(&c, "Mío", r"C:\Users\alguien\fondo.jpg");
    let text = toml::to_string_pretty(&file).unwrap();
    assert!(!text.contains("secreto") && !text.contains("alguien"));
    let (back, _) = parse(&text).unwrap();
    let mut other = Config::factory();
    back.dress(&mut other);
    assert_eq!(
        (other.radius, other.border_color),
        (c.radius, "accent".into())
    );
    assert!(back.dark.is_some() && back.light.is_some());
}
/// Un tema de una versión anterior se lee igual y no toca lo que entonces no existía.
#[test]
fn older_themes_still_work() {
    let old = "format = 1\nname = \"Viejo\"\n[dark]\nbackground = \"#14161f\"\n\
        text = \"#f4f5fb\"\naccent = \"#a5c5f5\"\n[shape]\nradius = 10\npanel_radius = 12\n\
        border = 1.0\nborder_color = \"edge\"\nborder_alpha = 0.2\nshadow = 0.3\n\
        glass = true\ntint = 0.7\n";
    let (file, fixed) = parse(old).unwrap();
    assert!(fixed.is_empty() && file.icons.is_none() && file.ornament.is_none());
    let mut c = Config::factory();
    (c.material, c.icon_style) = ("liquid".into(), "clay".into());
    file.dress(&mut c);
    assert_eq!(
        (c.radius, c.material.as_str(), c.icon_style.as_str()),
        (10, "liquid", "clay")
    );
    let colors = file.colors(true).unwrap();
    assert!(colors.sky.is_none() && colors.second != colors.accent);
    for (from, to, expected) in [
        ("tint = 0.7", "tint = 0.7\nmaterial = \"goma\"", "material"),
        ("tint = 0.7", "tint = 0.7\nshine = 4.0", "shine"),
        (
            "[shape]",
            "gradient = [\"#101010\", \"rojo\"]\n[shape]",
            "gradient",
        ),
        (
            "[shape]",
            "gradient = [\"#101010\", \"#ffffff\"]\n[shape]",
            "no se lee",
        ),
        (
            "tint = 0.7",
            "tint = 0.7\n[icons]\nstyle = \"humo\"",
            "style",
        ),
        ("format = 1", "format = 1\nornament = \"gatos\"", "ornament"),
    ] {
        let e = parse(&old.replace(from, to)).unwrap_err();
        assert!(e.contains(expected), "{e}")
    }
}
/// Todo lo que se elige a mano viaja en el archivo.
#[test]
fn exported_themes_carry_everything() {
    let mut c = Config::factory();
    c.theme = "coquette".into();
    find("coquette").unwrap().dress(&mut c);
    (c.icon_shape, c.shine) = ("heart".into(), 0.35);
    let text = toml::to_string_pretty(&export(&c, "Mío", "")).unwrap();
    let (back, _) = parse(&text).unwrap();
    assert_eq!(back.ornament.as_deref(), Some("bows"));
    let mut other = Config::factory();
    back.dress(&mut other);
    let look = |c: &Config| {
        let icons = (
            c.icon_style.clone(),
            c.icon_shape.clone(),
            c.icon_color.clone(),
        );
        (
            icons,
            c.icon_signs,
            c.material.clone(),
            c.shine,
            c.saturation,
        )
    };
    assert_eq!(look(&other), look(&c));
    let sky = |f: &File, dark| f.colors(dark).unwrap().sky;
    assert_eq!(sky(&back, false), sky(&find("coquette").unwrap(), false));
    // Con «Los iconos cambian con el tema» apagado, los iconos no se tocan.
    let mut still = Config::factory();
    still.theme_icons = false;
    back.dress(&mut still);
    assert_eq!(still.icon_style, Config::factory().icon_style);
}
#[test]
fn surprises_can_always_be_used() {
    let mut c = Config::factory();
    let mut seen = std::collections::HashSet::new();
    for seed in 0..300 {
        let mode = if seed % 2 == 0 { "dark" } else { "light" };
        c.mode = mode.into();
        let next = surprise(&c, seed);
        next.validate().unwrap();
        assert!(next.theme != c.theme && next.mode == mode);
        assert_eq!(next, surprise(&c, seed));
        let t = crate::Theme::with(&next, "", true);
        assert!(!(next.icon_style == "neon" && !t.dark()), "{}", next.theme);
        let low = t.layers(t.panel).into_iter().map(|l| worst(t.accent, l));
        assert!(low.fold(9., f32::min) >= READABLE, "{seed}");
        seen.insert((next.theme.clone(), next.icon_style.clone()));
        c = next
    }
    assert!(seen.len() > 50, "{}", seen.len());
}
#[test]
fn edited_themes_stay_readable() {
    for (id, text) in FACTORY {
        let (file, _) = parse(text).unwrap();
        for dark in [true, false] {
            if file.role(dark, Role::Ground).is_none() {
                assert!(!file.clone().paint(dark, Role::Ground, !0));
                continue;
            }
            for color in [
                0xff00_0000,
                0xff80_8080,
                0xffff_ffff,
                0xffd0_2080,
                0xffe0_f040,
            ] {
                for (role, _) in Role::ALL {
                    let mut one = file.clone();
                    let moved = one.paint(dark, role, color);
                    let back = toml::to_string_pretty(&one).unwrap();
                    assert!(parse(&back).is_ok(), "{id} {dark} {role:?} {color:x}");
                    let got = one.role(dark, role).unwrap();
                    assert!(got == color || role == Role::Text && moved, "{id} {role:?}");
                }
            }
        }
    }
}
