//! Idioma de la interfaz: inglés de fábrica, español si se elige.
//! El original es el español. `tr!` busca un texto fijo en la tabla y `say!` lleva las dos versiones
//! de uno con datos, así el compilador revisa que usen los mismos.
#[path = "lang/en.rs"]
pub mod en;
use std::sync::atomic::{AtomicBool, Ordering};

/// Una tabla por área, cada una en orden. Un texto va en una sola.
pub const TABLES: [&[(&str, &str)]; 9] = [
    en::EN,
    en::agenda::EN,
    en::weather::EN,
    en::island::EN,
    en::links::EN,
    en::themes::EN,
    en::widgets::EN,
    en::scenes::EN,
    en::menus::EN,
];

static SPANISH: AtomicBool = AtomicBool::new(cfg!(test));
#[cfg(test)]
thread_local! {
    /// Cada prueba elige el suyo: corren a la vez y no pueden pisarse.
    static OWN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Elige el idioma por su nombre en config.toml: `en` o `es`.
pub fn set(name: &str) {
    #[cfg(test)]
    OWN.set(Some(name == "es"));
    #[cfg(not(test))]
    SPANISH.store(name == "es", Ordering::Relaxed);
}
pub fn spanish() -> bool {
    #[cfg(test)]
    if let Some(own) = OWN.get() {
        return own;
    }
    SPANISH.load(Ordering::Relaxed)
}
/// El que pide un config.toml, aunque el resto del archivo tenga un error.
pub fn wanted(config: &str) -> &'static str {
    let line = |l: &str| {
        let (key, value) = l.split_once('=')?;
        let value = value.split('#').next()?.trim().trim_matches(['"', '\'']);
        (key.trim() == "language").then(|| value == "es")
    };
    // Las tablas van después de las claves sueltas.
    let mut top = config.lines().take_while(|l| !l.trim().starts_with('['));
    if top.find_map(line) == Some(true) {
        "es"
    } else {
        "en"
    }
}
/// Para una palabra que en español sirve en dos lugares y en inglés no.
#[allow(dead_code)]
pub fn pick(es: &'static str, en: &'static str) -> &'static str {
    if spanish() {
        es
    } else {
        en
    }
}
/// Un texto fijo en el idioma elegido. Sin traducción queda como está.
pub fn tr(text: &str) -> &str {
    if spanish() {
        text
    } else {
        english(text).unwrap_or(text)
    }
}
pub fn english(text: &str) -> Option<&'static str> {
    TABLES.iter().find_map(|t| {
        let i = t.binary_search_by_key(&text, |r| r.0).ok()?;
        Some(t[i].1)
    })
}
/// Un número con coma en español y con punto en inglés.
#[allow(dead_code)]
pub fn decimal(text: String) -> String {
    if spanish() {
        text.replace('.', ",")
    } else {
        text
    }
}
/// En español el signo va separado.
#[allow(dead_code)]
pub fn percent(value: impl std::fmt::Display) -> String {
    format!("{value}{}%", if spanish() { " " } else { "" })
}
#[macro_export]
macro_rules! tr {
    ($text:expr) => {
        $crate::lang::tr($text)
    };
}
#[macro_export]
macro_rules! say {
    ($es:literal, $en:literal $($rest:tt)*) => {
        if $crate::lang::spanish() {
            format!($es $($rest)*)
        } else {
            format!($en $($rest)*)
        }
    };
}
