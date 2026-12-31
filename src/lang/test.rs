//! Pruebas de los dos idiomas: que esté todo, que no se corte y que se elija bien.
use crate::lang::{decimal, english, set, tr, wanted, TABLES};
use std::{collections::BTreeSet, path::Path};

thread_local! {
    /// Lo que se dibujó y no entraba entero, con lo que le faltaba.
    pub static CUT: std::cell::RefCell<BTreeSet<(String, i32)>> = const { std::cell::RefCell::new(BTreeSet::new()) };
    /// Todo lo que se dibujó.
    pub static SEEN: std::cell::RefCell<BTreeSet<String>> = const { std::cell::RefCell::new(BTreeSet::new()) };
}
/// Un texto fijo de la interfaz, ya en inglés.
pub fn fixed(text: &str) -> bool {
    TABLES.iter().any(|t| t.iter().any(|r| r.1 == text))
}
/// Quedó en español algo que tiene traducción, o que se nota que es español.
pub fn stray(text: &str) -> bool {
    !fixed(text) && english(text).is_some() || text.contains(['¿', '¡', '«'])
}
fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        let path = f.path();
        let name = path.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            sources(&path, out)
        } else if name.ends_with(".rs") && !name.contains("/lang") {
            // Git puede bajar el código con otro fin de línea.
            let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
            out.push((name, text))
        }
    }
}
/// Los textos entre comillas que siguen a una llamada, sin interpretar los escapes.
fn quoted(from: &str) -> Option<(&str, &str)> {
    let from = from.trim_start().strip_prefix('"')?;
    let mut skip = false;
    let end = from.char_indices().find(|&(_, c)| {
        let end = c == '"' && !skip;
        skip = c == '\\' && !skip;
        end
    })?;
    Some((&from[..end.0], &from[end.0 + 1..]))
}
fn plain(text: &str) -> String {
    let joined: Vec<_> = text.split("\\\n").collect();
    let mut out = joined[0].to_owned();
    joined[1..].iter().for_each(|p| out += p.trim_start());
    while let Some(i) = out.find("\\u{") {
        let end = i + out[i..].find('}').unwrap();
        let sign = u32::from_str_radix(&out[i + 3..end], 16).unwrap();
        out.replace_range(i..=end, &char::from_u32(sign).unwrap().to_string())
    }
    out.replace("\\n", "\n").replace("\\\"", "\"")
}
#[test]
fn the_table_is_in_order() {
    for pair in TABLES.iter().flat_map(|t| t.windows(2)) {
        assert!(
            pair[0].0 < pair[1].0,
            "{:?} va antes de {:?}",
            pair[1].0,
            pair[0].0
        )
    }
    let mut once = BTreeSet::new();
    for (es, en) in TABLES.iter().copied().flatten() {
        assert!(once.insert(es), "{es:?} está en dos tablas");
        assert!(
            !en.trim().is_empty() && !en.contains(['¿', '¡', '«', '»', 'ñ']),
            "{es}"
        );
        // Traducir dos veces da lo mismo: algunas tablas pasan por acá más de una vez.
        assert!(english(en).is_none_or(|again| again == *en), "{es} → {en}");
    }
}
#[test]
fn nothing_is_left_untranslated() {
    let mut all = vec![];
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
    let (mut found, mut bad) = (0, vec![]);
    for (file, text) in &all {
        for rest in text.replace("include_str!(", "").split("tr!(").skip(1) {
            let Some((es, _)) = quoted(rest) else {
                continue;
            };
            found += 1;
            if english(&plain(es)).is_none() {
                bad.push(format!("{file}: {es}"))
            }
        }
        for rest in text.split("say!(").skip(1) {
            let Some((es, rest)) = quoted(rest) else {
                continue;
            };
            let (en, _) = quoted(rest.trim_start().trim_start_matches(',')).unwrap();
            found += 1;
            let holes = |s: &str| s.matches('{').count();
            if holes(es) != holes(en) || es == en && es.len() > 6 {
                bad.push(format!("{file}: {es} → {en}"))
            }
        }
    }
    assert!(found > 1900, "{found}");
    assert!(bad.is_empty(), "{bad:#?}");
}
/// Lo que está en tablas o en archivos y se traduce al mostrarlo.
#[test]
fn tables_have_both_languages() {
    crate::paths::fix(std::env::temp_dir().join("veil-sin-datos"));
    let mut bad = BTreeSet::new();
    let mut see = |text: &str| {
        // Una palabra igual en los dos idiomas no va en la tabla.
        const SAME: &[&str] = &[
            "",
            "VPN",
            "USB",
            "Mouse",
            "Windows Update",
            "Dock",
            "Logo",
            "Widget",
            "Wi-Fi",
            "Bluetooth",
            "Aurora",
            "Video",
            "blur",
            "osd",
            "radios",
            "radio",
            "usb",
            "mouse",
            "web",
            "Widgets",
            "Coquette",
            "Matcha",
            "Pastel",
            "Chat",
            "Terminal",
            "Material",
            "material",
            "widgets",
            "Original",
        ];
        if english(text).is_none() && !fixed(text) && !SAME.contains(&text) {
            bad.insert(text.to_owned());
        }
    };
    for (title, _, words) in crate::catalog::PAGES {
        see(title);
        see(words)
    }
    for item in crate::catalog::all() {
        see(item.title);
        see(item.words)
    }
    crate::catalog::LINKS.iter().for_each(|l| see(l.0));
    crate::menus::KINDS.iter().for_each(|k| see(k.1));
    crate::corners::NAMES.iter().for_each(|n| see(n));
    crate::system::MONTHS.iter().for_each(|n| see(n));
    crate::desk::KINDS.iter().for_each(|k| {
        see(k.name);
        see(k.about)
    });
    crate::extras::NEW.iter().for_each(|k| see(k.0));
    crate::theme::MATERIALS.iter().for_each(|k| see(k.1));
    crate::plates::STYLES.iter().for_each(|k| see(k.1));
    crate::plates::SHAPES.iter().for_each(|k| see(k.1));
    crate::charm::NAMES.iter().for_each(|k| see(k.1));
    crate::signs::SIGNS.iter().for_each(|k| see(k.1));
    crate::themes::Shelf::ALL.iter().for_each(|k| see(k.1));
    crate::themes::Role::ALL.iter().for_each(|k| see(k.1));
    crate::panel::tab::NAMES.iter().for_each(|k| see(k));
    crate::rest::BLOCKS.iter().for_each(|k| see(k.0));
    crate::rules::WHEN.iter().for_each(|k| {
        see(k.1);
        see(k.2)
    });
    crate::rules::THEN.iter().for_each(|k| see(k.1));
    crate::search::SCOPES.iter().for_each(|k| see(k.1));
    crate::search::PREFIXES.iter().for_each(|k| {
        see(k.1);
        see(k.2)
    });
    crate::spaces::LAYOUTS.iter().for_each(|k| see(k.0));
    crate::wallpaper::FITS.iter().for_each(|k| see(k));
    crate::welcome::NEWS.iter().for_each(|k| {
        see(k.1);
        see(k.2)
    });
    crate::welcome::STYLES.iter().for_each(|k| see(k.1));
    crate::privacy::SOURCES.iter().for_each(|k| {
        see(k.1);
        see(k.2)
    });
    crate::panel::section::NAMES.iter().for_each(|k| see(k.0));
    crate::modules::all().for_each(|m| see(m.name()));
    crate::mind::style::names().for_each(&mut see);
    crate::quick::Tile::ALL.iter().for_each(|m| see(m.name()));
    crate::knob::all().for_each(|k| see(k.label()));
    crate::catalog::Toggle::ALL
        .iter()
        .for_each(|k| see(k.label()));
    crate::profiles::list()
        .iter()
        .filter(|p| !p.2)
        .for_each(|p| see(&p.1));
    for (id, file) in crate::themes::list() {
        if crate::themes::factory(&id) {
            see(&file.name)
        }
    }
    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/escenas");
    for id in crate::stage::reserved() {
        let s = crate::scene::Scene::read(&scenes.join(id)).unwrap();
        see(&s.name);
        for o in &s.options {
            see(&o.label);
            o.items.iter().for_each(|i| see(&i.label))
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
#[test]
fn the_file_decides() {
    assert_eq!(wanted("version = 2\nlanguage = \"es\" # español\n"), "es");
    assert_eq!(wanted("version = 2\n"), "en");
    assert_eq!(wanted("[tabla]\nlanguage = \"es\"\n"), "en");
    assert_eq!(wanted("esto no es toml\nlanguage='es'"), "es");
    assert_eq!(crate::Config::factory().language, "en");
    set("en");
    assert_eq!(
        (tr("Guardar"), say!("{} s", "{} sec", 2).as_str()),
        ("Save", "2 sec")
    );
    assert_eq!(decimal("1.5".into()), "1.5");
    set("es");
    assert_eq!(
        (tr("Guardar"), tr("Sin traducción")),
        ("Guardar", "Sin traducción")
    );
    assert_eq!(decimal("1.5".into()), "1,5");
}
