//! Perfiles: el aspecto y el comportamiento enteros, sin nada de la persona ni de su equipo.
use crate::{catalog::Toggle, knob, paths, themes, Config};
use serde::{Deserialize, Serialize};
use std::fs;

pub const FACTORY: [(&str, &str); 4] = [
    ("impulso", include_str!("../assets/perfiles/impulso.toml")),
    ("cristal", include_str!("../assets/perfiles/cristal.toml")),
    (
        "concentracion",
        include_str!("../assets/perfiles/concentracion.toml"),
    ),
    ("tactil", include_str!("../assets/perfiles/tactil.toml")),
];
/// Lo que un perfil no toca: anclados, pantallas, atajos, datos propios y la barra de Windows.
const OWN: [&str; 44] = [
    "agenda",
    "island",
    "weather",
    "language",
    "tray",
    "corners",
    "quiet",
    "quick",
    "osd",
    "notices",
    "tiling",
    "spaces",
    "rules",
    "version",
    "profile",
    "pinned",
    "hidden",
    "order",
    "monitor",
    "screens",
    "hotkeys",
    "icons",
    "names",
    "replace_taskbar",
    "sync_taskbar",
    "second_zone",
    "bar_text",
    "media_ignore",
    "recent_files",
    "updates",
    "link_sizes",
    "theme_shape",
    "theme_icons",
    "signs",
    "font",
    "search",
    "wallpapers",
    "scenes",
    "desk",
    "show_desk",
    "rest",
    "privacy",
    "mind",
    "hooks",
];
fn own(key: &str) -> bool {
    OWN.contains(&key)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub format: u32,
    pub name: String,
    pub values: toml::Table,
}
fn folder() -> std::path::PathBuf {
    paths::root().join("perfiles")
}
fn parse(text: &str) -> Option<File> {
    let file: File = toml::from_str(text).ok()?;
    let named = !file.name.trim().is_empty() && file.name.chars().count() <= 40;
    (file.format == 1 && named).then_some(file)
}
pub fn find(id: &str) -> Option<File> {
    if let Some((_, text)) = FACTORY.iter().find(|f| f.0 == id) {
        let mut file = parse(text)?;
        file.name = tr!(&file.name).to_owned();
        return Some(file);
    }
    if id.is_empty() || !themes::safe_id(id) {
        return None;
    }
    let path = folder().join(format!("{id}.toml"));
    if fs::metadata(&path).ok()?.len() as usize > themes::LIMIT {
        return None;
    }
    parse(&fs::read_to_string(path).ok()?)
}
/// Identificador, nombre y si es tuyo.
pub fn list() -> Vec<(String, String, bool)> {
    let mut out: Vec<_> = FACTORY
        .iter()
        .filter_map(|(id, _)| Some((id.to_string(), find(id)?.name, false)))
        .collect();
    let mut own: Vec<_> = fs::read_dir(folder())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.path().file_stem()?.to_str()?.to_owned();
            let repeated = FACTORY.iter().any(|f| f.0 == id);
            let file = find(&id).filter(|_| !repeated)?;
            Some((id, file.name, true))
        })
        .take(40)
        .collect();
    own.sort_by_key(|v| v.1.to_lowercase());
    out.extend(own);
    out
}
fn values(c: &Config) -> toml::Table {
    let mut all = toml::Table::try_from(c).unwrap_or_default();
    all.retain(|key, _| !own(key));
    // Las filas propias de los menús apuntan a programas de esta persona.
    if let Some(menus) = all.get_mut("menus").and_then(toml::Value::as_table_mut) {
        menus.remove("custom");
    }
    if let Some(launcher) = all.get_mut("launcher").and_then(toml::Value::as_table_mut) {
        launcher.remove("groups");
    }
    all
}
/// Aplica un perfil. Los de fábrica parten de los valores de fábrica; los tuyos llevan todo.
pub fn apply(c: &Config, id: &str) -> Option<Config> {
    let file = find(id)?;
    let mut wanted = values(&Config::factory());
    for (key, value) in file.values {
        if !own(&key) {
            wanted.insert(key, value);
        }
    }
    let mut all = toml::Table::try_from(c).ok()?;
    let (custom, groups) = (c.menus.custom.clone(), c.launcher.groups.clone());
    all.retain(|key, _| own(key));
    all.extend(wanted);
    // Pasa por la misma lectura que el archivo: valores fuera de rango no entran.
    let mut out = crate::config::parse(&toml::to_string(&all).ok()?).ok()?;
    out.menus.custom = custom;
    out.launcher.groups = groups;
    out.profile = id.into();
    Some(out)
}
/// Guarda el aspecto actual con un nombre. Con el nombre de uno tuyo, lo reemplaza.
pub fn store(c: &Config, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(tr!("Poné un nombre de hasta 40 letras").into());
    }
    let id = themes::slug(name);
    if FACTORY.iter().any(|f| f.0 == id) {
        return Err(tr!("Ese nombre es de un perfil de fábrica").into());
    }
    let file = File {
        format: 1,
        name: name.into(),
        values: values(c),
    };
    let text = toml::to_string_pretty(&file).map_err(|e| e.to_string())?;
    fs::write(folder().join(format!("{id}.toml")), text).map_err(|e| e.to_string())?;
    Ok(id)
}
pub fn forget(id: &str) -> bool {
    themes::safe_id(id)
        && !FACTORY.iter().any(|f| f.0 == id)
        && fs::remove_file(folder().join(format!("{id}.toml"))).is_ok()
}
/// Qué cambió, en palabras: «Tema, Sombra, Forma de la barra y 9 más».
pub fn changes(a: &Config, b: &Config) -> String {
    let mut diff = crate::config::Changes::new(a, b);
    let named = [
        ("theme", tr!("Tema")),
        ("dock_edge", tr!("Posición del dock")),
        ("bar_shape", tr!("Forma de la barra")),
        ("bar_left", tr!("Módulos")),
        ("density", tr!("Densidad")),
        ("bar_media", tr!("Música en la barra")),
    ];
    let mut out: Vec<&str> = named
        .into_iter()
        .filter(|(key, _)| diff.has(key))
        .map(|v| v.1)
        .collect();
    let toggles = Toggle::ALL.iter().map(|t| (t.key(), t.label()));
    let knobs = knob::all().map(|k| (k.key(), k.label()));
    out.extend(toggles.chain(knobs).filter(|v| diff.has(v.0)).map(|v| v.1));
    let more = out.len().saturating_sub(3);
    match (out.len(), more) {
        (0, _) => tr!("Ya estaba así").into(),
        (_, 0) => out.join(", "),
        _ => say!("{} y {more} más", "{} and {more} more", out[..3].join(", ")),
    }
}
#[test]
fn profiles_keep_what_is_yours() {
    let mut c = Config::factory();
    c.pinned = vec![r"C:\App\uno.exe".into()];
    c.second_zone = "UTC".into();
    c.monitor = 2;
    c.hotkeys.insert("veil.ajustes".into(), "Ctrl+Alt+J".into());
    c.menus.custom = vec![crate::menus::Custom {
        menu: "flower".into(),
        title: "Uno".into(),
        action: r"C:\App\uno.exe".into(),
    }];
    c.launcher.groups = vec![crate::launcher::Group {
        name: tr!("Trabajo").into(),
        apps: vec![r"C:\App\uno.exe".into()],
    }];
    c.search.web = "brave".into();
    c.wallpapers.folders = vec![r"C:\Fotos".into()];
    c.scenes.active = "aurora".into();
    let known = toml::Table::try_from(&c).unwrap();
    for (id, text) in FACTORY {
        let file = parse(text).unwrap();
        for key in file.values.keys() {
            assert!(known.contains_key(key) && !own(key), "{key}");
        }
        let after = apply(&c, id).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(after.profile, id);
        assert_eq!(
            (&after.pinned, &after.second_zone, after.monitor),
            (&c.pinned, &c.second_zone, 2)
        );
        assert_eq!(
            (&after.hotkeys, &after.menus.custom),
            (&c.hotkeys, &c.menus.custom)
        );
        assert_eq!(
            (&after.launcher.groups, &after.search),
            (&c.launcher.groups, &c.search)
        );
        assert_eq!(
            (&after.wallpapers, &after.scenes),
            (&c.wallpapers, &c.scenes)
        );
        assert_ne!(changes(&c, &after), tr!("Ya estaba así"));
        // Volver a aplicarlo no cambia nada, venga de donde venga.
        let other = apply(&apply(&c, "tactil").unwrap(), id).unwrap();
        assert_eq!(other, after);
    }
    let saved = toml::to_string(&File {
        format: 1,
        name: "Mío".into(),
        values: values(&c),
    })
    .unwrap();
    assert!(!["uno.exe", "Ctrl+Alt", tr!("Fotos")]
        .iter()
        .any(|v| saved.contains(v)));
    assert!(parse(&saved).is_some());
}
