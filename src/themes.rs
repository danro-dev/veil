//! Archivos de tema: cuatro colores y, si querés, la forma. Lo demás se deriva en `theme.rs`.
use crate::{
    paths,
    theme::{alpha, mix, ratio, Config},
};
use serde::{Deserialize, Serialize};
use std::fs;

const FACTORY: [(&str, &str); 9] = [
    ("noche", include_str!("../assets/temas/noche.toml")),
    ("kawaii", include_str!("../assets/temas/kawaii.toml")),
    ("grafito", include_str!("../assets/temas/grafito.toml")),
    ("papel", include_str!("../assets/temas/papel.toml")),
    ("bosque", include_str!("../assets/temas/bosque.toml")),
    ("brasa", include_str!("../assets/temas/brasa.toml")),
    ("oceano", include_str!("../assets/temas/oceano.toml")),
    ("lavanda", include_str!("../assets/temas/lavanda.toml")),
    ("neon", include_str!("../assets/temas/neon.toml")),
];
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<Palette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<Palette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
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
        Ok(Colors {
            dark,
            bg: read("background", &self.background)?,
            fg: read("text", &self.text)?,
            accent: read("accent", &self.accent)?,
            alert: match &self.alert {
                Some(v) => read("alert", v)?,
                None => usual,
            },
        })
    }
}
/// Peor contraste de un color sobre una capa, con una ventana blanca o negra detrás.
pub fn worst(color: u32, layer: u32) -> f32 {
    let over = |behind| mix(behind, layer, (layer >> 24) as f32 / 255.);
    ratio(color, over(0xffffff)).min(ratio(color, over(0)))
}
/// Acerca un color al del texto hasta que se lea sobre esa capa.
pub fn readable(color: u32, fg: u32, layer: u32) -> u32 {
    (0..=20)
        .map(|i| mix(color, fg, i as f32 / 20.))
        .find(|c| worst(*c, layer) >= READABLE)
        .unwrap_or(fg)
}
/// Tinte más bajo, desde este, con el que se lee todo el texto de una paleta.
fn clear_tint(c: &Colors, from: f32) -> f32 {
    let ok = |tint: f32| {
        let panel = alpha(c.bg, panel_tint(tint));
        worst(c.fg, alpha(c.bg, tint)) >= READABLE
            && worst(mix(c.bg, c.fg, 0.75), panel) >= READABLE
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
    }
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
        let now = ratio(c.fg, c.bg);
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
        let panel = alpha(c.bg, panel_tint(clear));
        if readable(c.accent, c.fg, panel) != c.accent {
            fixed.push(tr!("Ajusté el acento para que se lea"))
        }
    }
    fixed.dedup();
    Ok((file, fixed))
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
    let text = toml::to_string_pretty(file).map_err(|e| e.to_string())?;
    fs::write(folder().join(format!("{id}.toml")), text).map_err(|e| e.to_string())?;
    Ok(id)
}
pub fn forget(id: &str) -> bool {
    safe_id(id) && !factory(id) && fs::remove_file(folder().join(format!("{id}.toml"))).is_ok()
}
impl File {
    /// Paleta que corresponde. Si el tema trae una sola, esa.
    pub fn colors(&self, dark: bool) -> Option<Colors> {
        let pick = |d: bool| {
            let p = if d { &self.dark } else { &self.light };
            p.as_ref().and_then(|p| p.colors(d).ok())
        };
        pick(dark).or_else(|| pick(!dark))
    }
    /// Copia la forma y la letra a la configuración.
    pub fn dress(&self, c: &mut Config) {
        if let Some(v) = &self.shape {
            c.radius = v.radius;
            c.panel_radius = v.panel_radius;
            c.border = v.border;
            c.border_color.clone_from(&v.border_color);
            c.border_alpha = v.border_alpha;
            c.shadow = v.shadow;
            c.blur = v.glass;
            c.tint = v.tint;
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
/// Valores de referencia: los de fábrica con la forma del tema elegido.
pub fn reference(c: &Config, factory: &Config) -> Config {
    let mut base = factory.clone();
    if let Some(file) = find(&c.theme) {
        base.theme.clone_from(&c.theme);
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
    for (id, _) in FACTORY {
        let (file, fixed) = parse(FACTORY.iter().find(|f| f.0 == id).unwrap().1).unwrap();
        // De fábrica no puede hacer falta corregir nada.
        assert!(fixed.is_empty(), "{id}: {fixed:?}");
        let mut c = base.clone();
        c.theme = id.into();
        file.dress(&mut c);
        c.validate().unwrap();
        for glass in [true, false] {
            let t = crate::Theme::with(&c, "", glass);
            let tile = |behind| {
                let over = |layer: u32, b| mix(b, layer, (layer >> 24) as f32 / 255.);
                over(t.tile, over(t.panel, behind))
            };
            for (what, value) in [
                ("fondo", ratio(t.fg, t.bg)),
                ("barra", worst(t.fg, t.bar)),
                ("secundario", worst(t.muted, t.panel)),
                ("acento", worst(t.accent, t.panel)),
                ("alerta", worst(t.alert, t.panel)),
                (
                    "mosaico",
                    ratio(t.fg, tile(0xffffff)).min(ratio(t.fg, tile(0))),
                ),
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
