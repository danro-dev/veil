//! Lo que la página pidió y no tiene: un archivo de internet, que no llega nunca, o uno que falta en su
//! carpeta. Se junta y se cuenta de una vez, para que VEIL diga cuál es en lugar de un fondo roto.
use crate::{
    scene::Miss,
    serve::{decoded, CHOSEN},
};
use serde_json::json;
use std::cell::RefCell;
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::SetTimer};

/// Temporizador que avisa. Se vuelve a empezar con cada uno que falta: suelen venir juntos.
pub const TELL: usize = 3;
/// Una página puede pedir miles: con estos ya se entiende.
const MOST: usize = 12;

#[derive(Default)]
pub struct Lost(RefCell<Vec<Miss>>);
impl Lost {
    pub fn add(&self, home: &str, uri: &str, owner: HWND) {
        let Some(miss) = parse(home, uri) else { return };
        let mut list = self.0.borrow_mut();
        if list.len() < MOST && !list.contains(&miss) {
            list.push(miss);
            self.soon(owner, 500)
        }
    }
    pub fn soon(&self, owner: HWND, ms: u32) {
        unsafe {
            SetTimer(Some(owner), TELL, ms, None);
        }
    }
    /// Va la lista entera, también vacía: así VEIL sabe cuándo se arregló.
    pub fn tell(&self) {
        let list: Vec<_> = self
            .0
            .borrow()
            .iter()
            .map(|m| json!([m.site, m.file]))
            .collect();
        crate::say(json!({"kind": "faltan", "lista": list}))
    }
    pub fn clear(&self) {
        self.0.borrow_mut().clear()
    }
}
/// Solo el sitio y el nombre del archivo: el resto de la dirección podría llevar datos.
fn parse(home: &str, uri: &str) -> Option<Miss> {
    let path = |text: &str| {
        let text = text.split(['?', '#']).next().unwrap_or("");
        decoded(text).unwrap_or(text.to_owned())
    };
    let last = |text: &str| path(text).rsplit('/').next().unwrap_or("").to_owned();
    let miss = |site: &str, file: String| {
        let clean = |t: &str| t.chars().filter(|c| !c.is_control()).take(80).collect();
        Miss {
            site: clean(site),
            file: clean(&file),
        }
    };
    if let Some(own) = uri.strip_prefix(home) {
        let file = path(own);
        // El navegador los busca solo, sin que la página los nombre. Y lo elegido se ve en su opción.
        let idle = file.is_empty() || file == "favicon.ico" || file.ends_with(".map");
        return (!idle && !file.starts_with(CHOSEN)).then(|| miss("", file));
    }
    let (kind, rest) = uri.split_once("://")?;
    match kind.to_ascii_lowercase().as_str() {
        "file" => Some(miss("", last(rest))),
        "http" | "https" | "ws" | "wss" => {
            let (site, file) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
            let site = site.rsplit('@').next().unwrap_or("").to_ascii_lowercase();
            (!site.is_empty()).then(|| miss(&site, last(file)))
        }
        _ => None,
    }
}
#[test]
fn only_the_place_and_the_name() {
    let home = "https://ojo.escena.veil/";
    let read = |uri: &str| parse(home, uri).map(|m| (m.site, m.file));
    let some = |site: &str, file: &str| Some((site.to_owned(), file.to_owned()));
    for (uri, site, file) in [
        (
            "https://cdn.jsdelivr.net/npm/three@0.150/build/three.min.js",
            "cdn.jsdelivr.net",
            "three.min.js",
        ),
        (
            "https://fonts.googleapis.com/css2?family=Inter&clave=1",
            "fonts.googleapis.com",
            "css2",
        ),
        (
            "https://Uno:dos@Ejemplo.com:81/a/b%20c.png#x",
            "ejemplo.com:81",
            "b c.png",
        ),
        ("wss://ejemplo.com", "ejemplo.com", ""),
        ("https://ejemplo.com/?yo=1", "ejemplo.com", ""),
        (
            "file:///C:/Users/alguien/foto%20m%C3%ADa.png",
            "",
            "foto mía.png",
        ),
        ("https://ojo.escena.veil/js/a%20b.js?v=2", "", "js/a b.js"),
    ] {
        assert_eq!(read(uri), some(site, file), "{uri}");
    }
    for idle in [
        "https://ojo.escena.veil/",
        "https://ojo.escena.veil/favicon.ico",
        "https://ojo.escena.veil/js/a.js.map",
        "https://ojo.escena.veil/_elegido/foto?1",
        "data:image/png;base64,AAAA",
        "inline",
        "https://",
        "",
    ] {
        assert_eq!(read(idle), None, "{idle}");
    }
    let long = format!("https://a.b/{}", "x".repeat(500));
    assert_eq!(read(&long).unwrap().1.len(), 80);
}
