use crate::{paths, Config};
use std::{cell::RefCell, fs, io::Write, path::Path};
thread_local! {static WARNING:RefCell<String>=const{RefCell::new(String::new())};}
pub fn warning() -> String {
    WARNING.with_borrow(Clone::clone)
}
fn migrate(mut data: toml::Table) -> Result<toml::Table, String> {
    match data.get("version").map(toml::Value::as_integer) {
        None | Some(Some(1)) => {
            data.insert("version".into(), 2.into());
        }
        Some(Some(2)) => {}
        _ => return Err(tr!("Versión de configuración no admitida. Se admite 1 o 2.").into()),
    }
    // Hasta la 0.10 solo había claro y oscuro.
    if let Some(dark) = data.remove("dark") {
        let dark = dark.as_bool().ok_or(tr!("dark admite true o false"))?;
        let mode = if dark { "dark" } else { "light" };
        data.entry("mode").or_insert(mode.into());
    }
    if let Some(old) = data.remove("overview_hotkey") {
        if data.contains_key("hotkeys") {
            return Err(tr!("Usá solo la tabla hotkeys").into());
        }
        let mut keys = toml::Table::new();
        keys.insert("vista.general".into(), old);
        keys.insert("veil.atajos".into(), "Ctrl+Alt+/".into());
        data.insert("hotkeys".into(), keys.into());
    }
    // En la 1.2.0 el cristal era una tercera forma: una píldora con los colores de la barra.
    if let Some(toml::Value::Table(island)) = data.get_mut("island") {
        if island.get("style").and_then(toml::Value::as_str) == Some("glass") {
            island.insert("style".into(), "pill".into());
            island.entry("color").or_insert("bar".into());
        }
    }
    // Hasta la 1.3 los clics se encendían para todas las escenas a la vez.
    if let Some(toml::Value::Table(scenes)) = data.get_mut("scenes") {
        if scenes.remove("clicks") == Some(true.into()) {
            let own = scenes
                .entry("interactive")
                .or_insert(toml::Table::new().into());
            if let Some(own) = own.as_table_mut() {
                own.entry(crate::stage::EVERY).or_insert("clicks".into());
            }
        }
    }
    Ok(data)
}
fn line(s: &str, field: &str) -> usize {
    let field = field.rsplit('.').next().unwrap_or(field);
    s.lines()
        .position(|l| {
            l.split_once('=')
                .is_some_and(|(key, _)| key.trim() == field)
        })
        .map_or(1, |n| n + 1)
}
fn table(s: &str) -> Result<toml::Table, String> {
    s.trim_start_matches('\u{feff}')
        .parse::<toml::Table>()
        .map_err(|e| {
            let n = e.span().map_or(1, |p| {
                1 + s.as_bytes()[..p.start.min(s.len())]
                    .iter()
                    .filter(|&&c| c == b'\n')
                    .count()
            });
            say!("Línea {n}: {}", "Line {n}: {}", e.message())
        })
}
pub fn parse(s: &str) -> Result<Config, String> {
    let mut data = migrate(table(s)?)?;
    let mut warnings = vec![];
    for k in crate::knob::all() {
        let (key, (min, max, _)) = (k.key(), k.range());
        // Pasar por texto evita 2.299999952316284 en lugar de 2.3.
        let [low, high] = [min, max].map(|v| v.to_string().parse::<f64>().unwrap_or(v as f64));
        match entry(&mut data, key) {
            Some(toml::Value::Integer(v)) if !(low..=high).contains(&(*v as f64)) => {
                warnings.push(format!("{key} ({min}–{max})"));
                *v = if (*v as f64) < low {
                    low.ceil() as i64
                } else {
                    high.floor() as i64
                }
            }
            Some(toml::Value::Float(v)) if !v.is_finite() => {
                return Err(say!(
                    "Línea {}: {key} requiere un número entre {min} y {max}",
                    "Line {}: {key} needs a number between {min} and {max}",
                    line(s, key)
                ));
            }
            Some(toml::Value::Float(v)) if !(low..=high).contains(v) => {
                warnings.push(format!("{key} ({min}–{max})"));
                *v = v.clamp(low, high)
            }
            _ => {}
        }
    }
    for (key, allowed) in [
        ("language", &["en", "es"][..]),
        ("style", &["glass", "material", "minimal"]),
        ("mode", &["dark", "light", "windows", "schedule"]),
        ("accent_from", &["theme", "wallpaper", "manual"]),
        ("density", &["compact", "normal", "wide"]),
        ("dock_edge", &["bottom", "left", "right", "top"]),
        ("material", &["plain", "glass", "liquid", "frost"]),
        (
            "ornament",
            &[
                "theme", "none", "petals", "bows", "hearts", "stars", "sparkles",
            ],
        ),
        (
            "icon_style",
            &[
                "original", "mono", "plate", "glass", "gradient", "pastel", "neon", "clay",
                "outline",
            ],
        ),
        (
            "icon_shape",
            &[
                "rounded", "circle", "squircle", "flower", "heart", "hexagon",
            ],
        ),
        ("alignment", &["left", "center", "right"]),
        ("bar_shape", &["curve", "float", "flat"]),
        ("bar_media", &["auto", "always", "never"]),
        ("bar_battery", &["auto", "always"]),
        ("bar_language", &["auto", "always"]),
        ("menus.density", &["compact", "normal", "wide"]),
        ("menus.mark", &["soft", "accent", "line"]),
        ("search.web", &["google", "duckduckgo", "bing", "brave"]),
        ("launcher.flower", &["launcher", "overview", "settings"]),
        ("launcher.style", &["card", "full", "list"]),
        ("launcher.position", &["center", "dock", "corner"]),
        ("scenes.battery", &["pause", "slow", "run"]),
        ("scenes.place", &["ask", "icons", "bottom"]),
        ("osd.place", &["bottom", "top", "corner"]),
        ("osd.style", &["bar", "circle", "number"]),
        ("weather.units", &["auto", "c", "f"]),
        ("island.style", &["notch", "pill"]),
        ("island.color", &["black", "bar", "glass"]),
        ("island.size", &["small", "normal", "large"]),
        ("island.screen", &["main", "pointer"]),
        ("island.open", &["click", "hover"]),
        ("agenda.first", &["auto", "monday", "saturday", "sunday"]),
        ("agenda.view", &["month", "week", "agenda"]),
        ("mind.provider", &crate::mind::client::Who::ALL.map(|w| w.0)),
        ("mind.hear", &["auto", "en", "es", "it", "pt"]),
        ("mind.side", &["left", "right", "center"]),
        ("mind.pet", &crate::mascot::CHOICES.map(|c| c.0)),
        ("rest.lock", &["never", "after", "now"]),
        (
            "rest.background",
            &["wallpaper", "color", "folder", "scene"],
        ),
        ("rest.layout", &["center", "left", "corner"]),
        ("rest.screens", &["all", "main", "black"]),
    ] {
        if let Some(v) = entry(&mut data, key) {
            if !v.as_str().is_some_and(|v| allowed.contains(&v)) {
                return Err(say!(
                    "Línea {}: {key} admite {}",
                    "Line {}: {key} accepts {}",
                    line(s, key),
                    allowed.join(", ")
                ));
            }
        }
    }
    let config: Config = data.try_into().map_err(|e: toml::de::Error| {
        let msg = e.to_string();
        let field = msg
            .split('`')
            .nth(1)
            .or_else(|| msg.split("in key ").nth(1))
            .unwrap_or("")
            .trim();
        say!(
            "Línea {}: revisá {field}. {msg}",
            "Line {}: check {field}. {msg}",
            line(s, field)
        )
    })?;
    config.validate()?;
    WARNING.set(if warnings.is_empty() {
        String::new()
    } else {
        say!("Se ajustó {}", "{} was adjusted", warnings.join(", "))
    });
    Ok(config)
}
/// Valor de una clave, con un punto si está dentro de una tabla.
fn entry<'a>(data: &'a mut toml::Table, key: &str) -> Option<&'a mut toml::Value> {
    match key.split_once('.') {
        Some((table, key)) => data.get_mut(table)?.as_table_mut()?.get_mut(key),
        None => data.get_mut(key),
    }
}
/// Copia unas claves de una configuración a otra. Sirve para volver a los valores de fábrica.
pub fn copy_keys(from: &Config, to: &Config, keys: &[&str]) -> Option<Config> {
    let mut source = toml::Table::try_from(from).ok()?;
    let mut data = toml::Table::try_from(to).ok()?;
    for key in keys {
        let value = entry(&mut source, key).map(|v| v.clone());
        let (table, name) = match key.split_once('.') {
            Some((table, name)) => (data.get_mut(table)?.as_table_mut()?, name),
            None => (&mut data, *key),
        };
        match value {
            Some(v) => table.insert(name.into(), v),
            None => table.remove(name),
        };
    }
    data.try_into().ok()
}
/// Lo que cambió de una configuración a otra: la clave, cómo estaba y cómo quedó.
pub type Trail = Vec<(String, Option<toml::Value>, Option<toml::Value>)>;
pub fn trail(from: &Config, to: &Config) -> Trail {
    let table = |c: &Config| toml::Table::try_from(c).unwrap_or_default();
    // Una clave por renglón, también las de adentro de una tabla.
    let flat = |t: toml::Table| {
        let mut out = std::collections::BTreeMap::new();
        for (key, v) in t {
            match v {
                toml::Value::Table(own) => {
                    out.extend(own.into_iter().map(|(k, v)| (format!("{key}.{k}"), v)))
                }
                v => {
                    out.insert(key, v);
                }
            }
        }
        out
    };
    let (mut old, new) = (flat(table(from)), flat(table(to)));
    let mut out = vec![];
    for (key, v) in new {
        let before = old.remove(&key);
        if before.as_ref() != Some(&v) {
            out.push((key, before, Some(v)))
        }
    }
    out.extend(old.into_iter().map(|(key, v)| (key, Some(v), None)));
    out
}
/// Vuelve atrás esos cambios. Si alguno ya no está como quedó, no toca nada.
pub fn back(c: &Config, trail: &Trail) -> Option<Config> {
    let mut data = toml::Table::try_from(c).ok()?;
    for (key, before, after) in trail {
        if entry(&mut data, key).map(|v| &*v) != after.as_ref() {
            return None;
        }
        let (table, name) = match key.split_once('.') {
            Some((table, name)) => {
                let own = data.entry(table).or_insert(toml::Table::new().into());
                (own.as_table_mut()?, name)
            }
            None => (&mut data, key.as_str()),
        };
        match before {
            Some(v) => table.insert(name.into(), v.clone()),
            None => table.remove(name),
        };
    }
    let c: Config = data.try_into().ok()?;
    c.validate().ok()?;
    Some(c)
}
/// El texto de una clave.
pub fn read(c: &Config, key: &str) -> Option<String> {
    let mut data = toml::Table::try_from(c).ok()?;
    Some(entry(&mut data, key)?.as_str()?.to_owned())
}
/// Escribe un texto en una clave y vuelve a comprobar todo.
pub fn put(c: &Config, key: &str, value: &str) -> Option<Config> {
    let mut data = toml::Table::try_from(c).ok()?;
    *entry(&mut data, key)? = value.into();
    let c: Config = data.try_into().ok()?;
    c.validate().ok()?;
    Some(c)
}
/// Claves con un valor distinto en cada configuración.
pub struct Changes(toml::Table, toml::Table);
impl Changes {
    pub fn new(a: &Config, b: &Config) -> Self {
        let table = |c| toml::Table::try_from(c).unwrap_or_default();
        Self(table(a), table(b))
    }
    pub fn has(&mut self, key: &str) -> bool {
        entry(&mut self.0, key) != entry(&mut self.1, key)
    }
}
/// Hasta veinte estados anteriores, solo en memoria.
#[derive(Default)]
pub struct History {
    past: Vec<Config>,
    future: Vec<Config>,
}
impl History {
    pub fn push(&mut self, before: Config) {
        if self.past.last() != Some(&before) {
            self.past.push(before)
        }
        if self.past.len() > 20 {
            self.past.remove(0);
        }
        self.future.clear()
    }
    pub fn undo(&mut self, now: &Config) -> Option<Config> {
        let c = self.past.pop()?;
        self.future.push(now.clone());
        Some(c)
    }
    pub fn redo(&mut self, now: &Config) -> Option<Config> {
        let c = self.future.pop()?;
        self.past.push(now.clone());
        Some(c)
    }
    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear()
    }
    pub fn can(&self) -> (bool, bool) {
        (!self.past.is_empty(), !self.future.is_empty())
    }
}
#[test]
fn undo_returns_to_the_start() {
    let start = Config::factory();
    let mut c = start.clone();
    let mut h = History::default();
    for i in 0..20 {
        h.push(c.clone());
        c.size = 20 + i;
        c.menus.delay = i * 20;
    }
    let last = c.clone();
    while let Some(old) = h.undo(&c) {
        c = old
    }
    assert_eq!(c, start);
    while let Some(next) = h.redo(&c) {
        c = next
    }
    assert_eq!(c, last);
    for i in 0..30 {
        h.push(c.clone());
        c.size = 20 + i;
    }
    assert_eq!(h.past.len(), 20);
}
#[test]
fn partial_reset() {
    let base = Config::factory();
    let mut c = base.clone();
    (c.size, c.gap, c.menus.delay) = (60, 20, 400);
    let mut changes = Changes::new(&c, &base);
    assert!(changes.has("size") && changes.has("menus.delay") && !changes.has("margin"));
    let one = copy_keys(&base, &c, &["size", "menus.delay"]).unwrap();
    assert_eq!((one.size, one.gap, one.menus.delay), (base.size, 20, 180));
    c.gap = base.gap;
    assert_eq!(
        copy_keys(&base, &c, &["size", "menus.delay"]).unwrap(),
        base
    );
}
fn atomic(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("nuevo.toml");
    let result = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    result.map_err(|e| e.to_string())
}
pub fn backup() -> std::path::PathBuf {
    paths::root().join("copias/ultima-valida.toml")
}
fn archive(dir: &Path, source: &str) -> Result<(), String> {
    let d = crate::system::now();
    let date = format!("{:04}{:02}{:02}", d.wYear, d.wMonth, d.wDay);
    let file = dir.join(format!("config-v1-{date}.toml"));
    if !file.exists() {
        atomic(&file, source)?
    }
    let mut copies: Vec<_> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|s| s.to_str()).is_some_and(|name| {
                name.starts_with("config-v1-")
                    && name.ends_with(".toml")
                    && name.len() == 23
                    && name.as_bytes()[10..18].iter().all(u8::is_ascii_digit)
            })
        })
        .collect();
    copies.sort();
    for p in copies.iter().rev().skip(5) {
        fs::remove_file(p).map_err(|e| e.to_string())?
    }
    Ok(())
}
pub fn load_file(path: &Path, upgrade: bool) -> Result<Config, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut c = parse(&text)?;
    if upgrade
        && table(&text)?
            .get("version")
            .and_then(toml::Value::as_integer)
            .unwrap_or(1)
            == 1
    {
        let dir = path.parent().unwrap().join("copias");
        archive(&dir, &text)?;
        atomic(&dir.join("ultima-valida.toml"), &text)?;
        atomic(
            path,
            &toml::to_string_pretty(&c).map_err(|e| e.to_string())?,
        )?;
    }
    c.protect();
    Ok(c)
}
pub fn save_at(c: &Config, path: &Path) -> Result<(), String> {
    let text = toml::to_string_pretty(c).map_err(|e| e.to_string())?;
    if parse(&text)? != *c {
        return Err(tr!("Configuración fuera de rango").into());
    }
    let copies = path.parent().unwrap().join("copias");
    if let Ok(old) = fs::read_to_string(path) {
        if parse(&old).is_ok() {
            atomic(&copies.join("ultima-valida.toml"), &old)?
        } else {
            atomic(&copies.join("config-danada.toml"), &old)?
        }
    }
    atomic(path, &text)
}
#[test]
fn recovery() {
    let dir = std::env::temp_dir().join(format!("veil-backup-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("copias")).unwrap();
    let path = dir.join("config.toml");
    let old = include_str!("../config.example.toml")
        .replace("version = 2", "")
        .replace("size = 39", "size = 999");
    fs::write(&path, old).unwrap();
    let c = load_file(&path, true).unwrap();
    assert_eq!(c.size, 72);
    assert!(!warning().is_empty());
    save_at(&c, &path).unwrap();
    fs::write(&path, "size = [").unwrap();
    assert!(load_file(&path, false).is_err());
    assert_eq!(
        load_file(&dir.join("copias/ultima-valida.toml"), false).unwrap(),
        c
    );
    assert!(parse("version = 3").is_err());
    assert!(parse("size = [").unwrap_err().contains(tr!("Línea")));
    for file in fs::read_dir(dir.join("copias")).unwrap().flatten() {
        fs::remove_file(file.path()).unwrap()
    }
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir.join("copias")).unwrap();
    fs::remove_dir(dir).unwrap();
}
#[test]
fn clicks_became_one_choice_per_scene() {
    use crate::{scene::Reach, stage::EVERY};
    let old = |line: &str| {
        let all = include_str!("../config.example.toml");
        parse(&all.replace("[scenes]", &format!("[scenes]\n{line}"))).unwrap()
    };
    assert_eq!(old("clicks = false"), Config::factory());
    let c = old("clicks = true");
    assert_eq!(c.scenes.interactive.get(EVERY), Some(&Reach::Clicks));
    // Lo nuevo se guarda y se vuelve a leer igual.
    assert_eq!(parse(&toml::to_string(&c).unwrap()).unwrap(), c);
    let both = old("clicks = true\ninteractive = { ojo = \"mouse\" }\nbeyond = [\"ojo\"]");
    assert_eq!(both.scenes.interactive.len(), 2);
    assert_eq!(both.scenes.interactive["ojo"], Reach::Mouse);
}
#[test]
fn the_glass_island_became_a_color() {
    let own = |s: &str| parse(&format!("{}\n[island]\n{s}", bare())).unwrap().island;
    fn bare() -> String {
        let all = include_str!("../config.example.toml");
        let at = all.find("[island]").unwrap();
        let next = all[at..].find("\n\n").unwrap();
        format!("{}{}", &all[..at], &all[at + next..])
    }
    let old = own("style = \"glass\"");
    assert_eq!((old.style.as_str(), old.color.as_str()), ("pill", "bar"));
    let new = own("style = \"notch\"");
    assert_eq!((new.color.as_str(), new.tint), ("black", 1.));
    let mut clear = own("color = \"glass\"");
    clear.clear_up();
    assert_eq!(clear.tint, 0.7);
    let low = own("color = \"glass\"\ntint = 0.1");
    assert_eq!(low.tint, 0.55);
}
