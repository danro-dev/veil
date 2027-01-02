//! Escenas HTML: qué dice su ficha, qué se acepta y cómo se guardan. Sin ventanas ni navegador.
//! Lo usan los dos ejecutables: `veil` y `veil-scene`.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};
use toml::Value;

pub const FILE: &str = "escena.toml";
pub const PICTURE: &str = "vista.jpg";
pub const BYTES: u64 = 200 << 20;
const FILES: usize = 2000;
const DEPTH: usize = 8;
const KINDS: [&str; 44] = [
    "html", "htm", "js", "mjs", "css", "json", "toml", "txt", "md", "png", "jpg", "jpeg", "webp",
    "gif", "svg", "avif", "bmp", "ico", "cur", "mp4", "m4v", "webm", "ogv", "ogg", "mp3", "m4a",
    "wav", "woff", "woff2", "ttf", "otf", "glsl", "vert", "frag", "wasm", "bin", "csv", "xml",
    "map", "glb", "gltf", "obj", "mtl", "hdr",
];

/// Lo que una escena puede recibir. Nada más sale de VEIL.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grant {
    Mouse,
    Clicks,
    Theme,
    Media,
    System,
    Spectrum,
}
impl Grant {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mouse => tr!("ratón"),
            Self::Clicks => tr!("clics"),
            Self::Theme => tr!("tema"),
            Self::Media => tr!("música"),
            Self::System => tr!("sistema"),
            Self::Spectrum => tr!("ritmo"),
        }
    }
    /// Mensaje que hace falta este permiso para recibir. Lo comprueba `veil-scene`.
    #[allow(dead_code)]
    pub fn covers(self, kind: &str) -> bool {
        matches!(
            (self, kind),
            (Self::Theme, "tema") | (Self::Media, "musica") | (Self::System, "sistema")
        )
    }
}
/// Cuánto del ratón le llega a una escena. Lo elige la persona, una por una.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reach {
    /// Nada.
    #[default]
    Still,
    /// Por dónde va el puntero.
    Mouse,
    /// También los clics y la rueda, solo sobre el escritorio vacío.
    Clicks,
}
impl Reach {
    pub const ALL: [Self; 3] = [Self::Still, Self::Mouse, Self::Clicks];
    /// Como se escribe en config.toml y en los mensajes.
    pub fn name(self) -> &'static str {
        match self {
            Self::Still => "still",
            Self::Mouse => "mouse",
            Self::Clicks => "clicks",
        }
    }
    /// Lo lee `veil-scene`.
    #[allow(dead_code)]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.name() == text)
    }
}
/// Un archivo que la página pidió y no tiene. Sin sitio, es uno de su carpeta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Miss {
    pub site: String,
    pub file: String,
}
impl Miss {
    #[allow(dead_code)]
    pub fn label(&self) -> String {
        match (self.file.as_str(), self.site.as_str()) {
            (file, "") => file.into(),
            ("", site) => site.into(),
            (file, site) => say!("{file}, de {site}", "{file}, from {site}"),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub value: String,
    pub label: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opt {
    pub id: String,
    pub label: String,
    /// `range`, `color`, `choice`, `toggle`, `text`, `image` o `video`.
    pub kind: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default = "hundred")]
    pub max: f64,
    #[serde(default = "one")]
    pub step: f64,
    #[serde(default)]
    pub items: Vec<Item>,
    pub value: Value,
}
fn hundred() -> f64 {
    100.
}
fn one() -> f64 {
    1.
}
fn number(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|n| n as f64))
}
fn color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
impl Opt {
    pub fn file(&self) -> bool {
        matches!(self.kind.as_str(), "image" | "video")
    }
    /// Un toque de la rueda. El paso de la opción puede ser muy fino: al menos un 2 %.
    pub fn stride(&self) -> f64 {
        let wide = (self.max - self.min) / 50.;
        self.step.max((wide / self.step).round() * self.step)
    }
    /// El valor si sirve para esta opción, ya acotado.
    pub fn accept(&self, v: &Value) -> Option<Value> {
        Some(match self.kind.as_str() {
            "range" => {
                let v = number(v).filter(|v| v.is_finite())?;
                let steps = ((v - self.min) / self.step).round();
                Value::Float((self.min + steps * self.step).clamp(self.min, self.max))
            }
            "toggle" => Value::Boolean(v.as_bool()?),
            "color" => Value::String(v.as_str().filter(|s| color(s))?.to_lowercase()),
            "choice" => {
                let text = v.as_str()?;
                self.items.iter().find(|i| i.value == text)?;
                Value::String(text.into())
            }
            "text" => Value::String(v.as_str()?.chars().take(200).collect()),
            // Vacío es «sin elegir». La ruta la da la persona; la escena nunca la ve.
            "image" | "video" => {
                let path = v.as_str()?;
                (path.is_empty() || Path::new(path).is_absolute())
                    .then(|| Value::String(path.into()))?
            }
            _ => return None,
        })
    }
    fn valid(&self) -> bool {
        let range = self.kind != "range"
            || self.min.is_finite()
                && self.max.is_finite()
                && self.max > self.min
                && self.step > 0.
                && (self.max - self.min) / self.step <= 10_000.;
        let own = !self.file() || self.value.as_str() == Some("");
        name(&self.id)
            && short(&self.label, 40)
            && range
            && own
            && self.items.len() <= 12
            && self
                .items
                .iter()
                .all(|i| short(&i.label, 24) && short(&i.value, 40))
            && self.accept(&self.value).is_some()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    format: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
    #[serde(default = "index")]
    pub entry: String,
    #[serde(default)]
    pub permissions: Vec<Grant>,
    #[serde(default = "thirty")]
    pub fps: u32,
    #[serde(default, rename = "option")]
    pub options: Vec<Opt>,
}
fn index() -> String {
    "index.html".into()
}
fn thirty() -> u32 {
    30
}
/// Identificadores: minúsculas, números y guiones. Sirven de nombre de carpeta.
pub fn name(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn short(text: &str, most: usize) -> bool {
    let n = text.chars().count();
    n > 0 && n <= most && !text.chars().any(char::is_control)
}
/// Una página, por su extensión.
pub fn page(path: &Path) -> bool {
    let kind = path.extension().unwrap_or_default();
    kind.eq_ignore_ascii_case("html") || kind.eq_ignore_ascii_case("htm")
}
/// Una ruta de adentro: sin subir, sin unidad y sin nombres reservados de Windows.
pub fn inside(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.contains(['\\', ':', '\0', '*', '?', '"', '<', '>', '|']) {
        return None;
    }
    let path = Path::new(path);
    path.components()
        .all(|c| match c {
            Component::Normal(part) => {
                let part = part.to_string_lossy();
                let stem = part.split('.').next().unwrap_or("").trim_end();
                let device = ["con", "prn", "aux", "nul"]
                    .iter()
                    .any(|d| stem.eq_ignore_ascii_case(d))
                    || stem.len() == 4
                        && (stem[..3].eq_ignore_ascii_case("com")
                            || stem[..3].eq_ignore_ascii_case("lpt"));
                !device && !part.ends_with(['.', ' '])
            }
            _ => false,
        })
        .then(|| path.to_owned())
}
impl Scene {
    /// Nombre y opciones de una escena de fábrica en el idioma elegido.
    #[allow(dead_code)]
    pub fn translate(&mut self) {
        let own = |s: &mut String| *s = tr!(s).to_owned();
        own(&mut self.name);
        for o in &mut self.options {
            own(&mut o.label);
            o.items.iter_mut().for_each(|i| own(&mut i.label))
        }
    }
    pub fn parse(text: &str) -> Result<Self, String> {
        let s: Self = toml::from_str(text)
            .map_err(|e| say!("Ficha inválida: {}", "Invalid manifest: {}", e.message()))?;
        let mut ids: Vec<_> = s.options.iter().map(|o| &o.id).collect();
        ids.sort();
        ids.dedup();
        let problem = if s.format != 1 {
            tr!("Esta escena es de una versión más nueva de VEIL")
        } else if !name(&s.id) {
            tr!("El identificador lleva minúsculas, números y guiones")
        } else if !short(&s.name, 60) || s.author.chars().count() > 60 || s.version.len() > 20 {
            tr!("El nombre, el autor o la versión son demasiado largos")
        } else if !inside(&s.entry).is_some_and(|p| page(&p)) {
            tr!("La página de entrada tiene que ser un HTML de la carpeta")
        } else if !matches!(s.fps, 15 | 30 | 60) {
            tr!("Los cuadros por segundo pueden ser 15, 30 o 60")
        } else if s.options.len() > 24
            || ids.len() != s.options.len()
            || !s.options.iter().all(Opt::valid)
        {
            tr!("Hay una opción mal escrita")
        } else {
            return Ok(s);
        };
        Err(problem.into())
    }
    /// Lee la ficha de una carpeta y comprueba que lo indispensable esté.
    pub fn read(dir: &Path) -> Result<Self, String> {
        let file = dir.join(FILE);
        let small = fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= 64 << 10);
        if !small {
            return Err(say!("Falta {FILE}", "{FILE} is missing"));
        }
        let text = fs::read_to_string(file)
            .map_err(|_| say!("No se pudo leer {FILE}", "Couldn’t read {FILE}"))?;
        let s = Self::parse(&text)?;
        if !dir.join(&s.entry).is_file() {
            return Err(say!("Falta {}", "{} is missing", s.entry));
        }
        Ok(s)
    }
    pub fn may(&self, g: Grant) -> bool {
        self.permissions.contains(&g)
    }
}
/// Ancho y alto de un JPG, leyendo solo su cabecera.
pub fn jpeg(data: &[u8]) -> Option<[u32; 2]> {
    if data.get(..2)? != [0xff, 0xd8] {
        return None;
    }
    let mut at = 2;
    loop {
        let [0xff, kind, a, b] = *data.get(at..at + 4)? else {
            return None;
        };
        if matches!(kind, 0xc0..=0xc3) {
            let s = data.get(at + 5..at + 9)?;
            let pair = |i: usize| u32::from(s[i]) << 8 | u32::from(s[i + 1]);
            return Some([pair(2), pair(0)]);
        }
        at += 2 + (usize::from(a) << 8 | usize::from(b));
    }
}
/// Todo lo que hay en la carpeta, si se puede aceptar. Devuelve las rutas relativas. Con `loose` no es
/// una escena hecha para VEIL: lo que una página no usa se deja afuera en lugar de rechazarla.
pub fn survey(dir: &Path, loose: bool) -> Result<Vec<PathBuf>, String> {
    fn walk(
        root: &Path,
        at: &Path,
        (depth, loose): (usize, bool),
        size: &mut u64,
        out: &mut Vec<PathBuf>,
    ) -> Result<(), String> {
        use std::os::windows::fs::MetadataExt;
        if depth > DEPTH {
            return Err(tr!("Hay demasiadas carpetas anidadas").into());
        }
        let list = fs::read_dir(at).map_err(|_| tr!("No se pudo leer la carpeta").to_owned())?;
        for f in list {
            let f = f.map_err(|_| tr!("No se pudo leer la carpeta").to_owned())?;
            let (path, name) = (f.path(), f.file_name().to_string_lossy().into_owned());
            if loose && (name.starts_with('.') || name == "__MACOSX") {
                continue;
            }
            let m = fs::symlink_metadata(&path)
                .map_err(|_| say!("No se pudo leer {name}", "Couldn’t read {name}"))?;
            // 0x400: enlaces, uniones y archivos que viven en otro lado.
            if m.file_type().is_symlink() || m.file_attributes() & 0x400 != 0 {
                return Err(say!(
                    "«{name}» es un enlace a otro lugar",
                    "“{name}” is a link to somewhere else"
                ));
            }
            if m.is_dir() {
                walk(root, &path, (depth + 1, loose), size, out)?;
                continue;
            }
            let kind = path.extension().unwrap_or_default().to_string_lossy();
            if !KINDS.contains(&kind.to_lowercase().as_str()) {
                if loose {
                    continue;
                }
                return Err(say!(
                    "«{name}» no es un tipo de archivo admitido",
                    "“{name}” isn’t a supported file type"
                ));
            }
            *size += m.len();
            out.push(path.strip_prefix(root).unwrap_or(&path).to_owned());
            if *size > BYTES || out.len() > FILES {
                return Err(tr!("La escena supera los 200 MB o los 2000 archivos").into());
            }
        }
        Ok(())
    }
    let mut out = vec![];
    walk(dir, dir, (0, loose), &mut 0, &mut out)?;
    Ok(out)
}
/// Copia una carpeta elegida a `escenas/`, solo si cumple todo. No toca el original.
/// Si ya había una con ese identificador, `retire` la saca del lugar.
pub fn import(
    from: &Path,
    into: &Path,
    taken: &[&str],
    retire: fn(&Path) -> bool,
) -> Result<Scene, String> {
    let s = Scene::read(from)?;
    if taken.contains(&s.id.as_str()) {
        return Err(say!(
            "«{}» ya es una escena de VEIL",
            "“{}” is already a VEIL scene",
            s.id
        ));
    }
    let picture = fs::read(from.join(PICTURE)).unwrap_or_default();
    if jpeg(&picture) != Some([640, 360]) {
        return Err(say!(
            "Falta {PICTURE} de 640 × 360",
            "{PICTURE} is missing (640 × 360)"
        ));
    }
    let files = survey(from, false)?;
    let new = aside(into, &s.id);
    let copy = || -> std::io::Result<()> {
        carry(from, &files, &new)?;
        let place = into.join(&s.id);
        if place.exists() && !retire(&place) {
            return Err(std::io::Error::other(tr!("la que ya tenías está en uso")));
        }
        fs::rename(&new, place)
    };
    copy().map_err(|e| {
        let _ = fs::remove_dir_all(&new);
        uncopied(e)
    })?;
    Ok(s)
}
pub fn uncopied(e: std::io::Error) -> String {
    say!("No se pudo copiar: {e}", "Couldn’t copy: {e}")
}
/// Carpeta de paso, vacía. Con un punto adelante no se lista: nadie ve una escena a medio copiar.
pub fn aside(into: &Path, id: &str) -> PathBuf {
    let new = into.join(format!(".{id}-nueva"));
    let _ = fs::remove_dir_all(&new);
    new
}
pub fn carry(from: &Path, files: &[PathBuf], to: &Path) -> std::io::Result<()> {
    for f in files {
        let to = to.join(f);
        fs::create_dir_all(to.parent().unwrap_or(&to))?;
        fs::copy(from.join(f), to)?;
    }
    Ok(())
}
/// Escenas de una carpeta, por nombre. Las que no se entienden quedan afuera.
pub fn list(dir: &Path) -> Vec<(PathBuf, Scene)> {
    let mut out: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| !f.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|f| Scene::read(&f.path()).ok().map(|s| (f.path(), s)))
        .collect();
    out.sort_by_key(|v| v.1.name.to_lowercase());
    out
}
/// Texto entre comillas para un mensaje JSON.
pub fn json(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 || matches!(c, '\u{2028}' | '\u{2029}') => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &str = r##"
format = 1
id = "lluvia"
name = "Lluvia en la ventana"
permissions = ["mouse", "theme"]
fps = 30
[[option]]
id = "fuerza"
label = "Fuerza"
kind = "range"
max = 10
step = 0.5
value = 4
[[option]]
id = "color"
label = "Color"
kind = "color"
value = "#8Fd6a8"
[[option]]
id = "foto"
label = "Foto"
kind = "image"
value = ""
"##;
    #[test]
    fn sheets() {
        let s = Scene::parse(GOOD).unwrap();
        assert!(s.may(Grant::Mouse) && !s.may(Grant::Media) && s.entry == "index.html");
        let o = &s.options[0];
        assert_eq!(o.accept(&Value::Float(3.3)), Some(Value::Float(3.5)));
        assert_eq!(o.accept(&Value::Integer(900)), Some(Value::Float(10.)));
        assert_eq!(o.accept(&Value::Float(f64::NAN)), None);
        assert_eq!(o.accept(&Value::String("4".into())), None);
        assert_eq!(s.options[2].accept(&Value::String("foto.png".into())), None);
        for (from, to) in [
            ("format = 1", "format = 2"),
            ("\"lluvia\"", "\"../lluvia\""),
            ("fps = 30", "fps = 144"),
            ("fps = 30", "entry = \"../otra.html\""),
            ("fps = 30", "entry = \"C:/otra.html\""),
            ("fps = 30", "entry = \"programa.exe\""),
            ("\"mouse\"", "\"network\""),
            ("fps = 30", "startup = true"),
            ("step = 0.5", "step = 0"),
            ("\"#8Fd6a8\"", "\"rojo\""),
            ("id = \"color\"", "id = \"fuerza\""),
            // Una escena no puede traer elegido un archivo del equipo.
            ("value = \"\"", "value = 'C:\\Users\\nota.png'"),
        ] {
            assert!(GOOD.contains(from));
            assert!(Scene::parse(&GOOD.replacen(from, to, 1)).is_err(), "{to}");
        }
    }
    #[test]
    fn paths_stay_inside() {
        for good in ["index.html", "js/a.js", "img/año nuevo.png"] {
            assert!(inside(good).is_some(), "{good}");
        }
        for bad in [
            "",
            "../a",
            "a/../../b",
            "/a",
            "C:/a",
            "a\\b",
            "a:b",
            "con",
            "aux.txt",
            "a/nul.html",
            "a.",
            "COM1",
        ] {
            assert!(inside(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn messages_are_escaped() {
        assert_eq!(json("a\"b\\\n\u{2028}é"), "\"a\\\"b\\\\\\n\\u2028é\"");
    }
    fn picture(w: u16, h: u16) -> Vec<u8> {
        let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 11, 8];
        out.extend(h.to_be_bytes());
        out.extend(w.to_be_bytes());
        out.extend([3; 8]);
        out
    }
    #[test]
    fn imports() {
        let dir = std::env::temp_dir().join(format!("veil-escena-{}", std::process::id()));
        let (from, into) = (dir.join("de"), dir.join("a"));
        fs::create_dir_all(from.join("js")).unwrap();
        fs::create_dir_all(&into).unwrap();
        let put = |name: &str, data: &[u8]| fs::write(from.join(name), data).unwrap();
        let import = |from: &Path, into: &Path, taken: &[&str]| {
            super::import(from, into, taken, |old| fs::remove_dir_all(old).is_ok())
        };
        put(FILE, GOOD.as_bytes());
        assert!(import(&from, &into, &[])
            .unwrap_err()
            .contains("index.html"));
        put("index.html", b"<p>");
        put("js/a.js", b"1");
        put(PICTURE, &picture(640, 480));
        assert!(import(&from, &into, &[]).unwrap_err().contains(PICTURE));
        put(PICTURE, &picture(640, 360));
        assert!(import(&from, &into, &["lluvia"]).is_err());
        assert_eq!(import(&from, &into, &[]).unwrap().id, "lluvia");
        assert_eq!(fs::read(into.join("lluvia/js/a.js")).unwrap(), b"1");
        // Volver a traerla reemplaza a la anterior y no deja restos.
        fs::remove_file(from.join("js/a.js")).unwrap();
        import(&from, &into, &[]).unwrap();
        assert!(!into.join("lluvia/js").exists());
        assert_eq!(fs::read_dir(&into).unwrap().count(), 1);
        put("programa.exe", b"MZ");
        assert!(import(&from, &into, &[])
            .unwrap_err()
            .contains("programa.exe"));
        assert_eq!(list(&into).len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
