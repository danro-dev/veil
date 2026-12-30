//! Iconos y nombres propios. El archivo elegido se copia a `iconos/`: no se guarda de dónde vino.
use crate::{
    draw::{Canvas, IconLook},
    paths, shell, themes, Config, Entry, Ui,
};
use std::path::{Path, PathBuf};

/// Lado de la copia, en píxeles.
const SIDE: i32 = 256;
/// Un icono no pesa esto ni de lejos: evita abrir por error una foto enorme.
const LIMIT: u64 = 32 * 1024 * 1024;

pub fn folder() -> PathBuf {
    paths::root().join("iconos")
}
/// Copia una imagen, centrada en un cuadrado, y devuelve el nombre del archivo nuevo.
pub fn take(from: &Path, key: &str, folder: &Path) -> Result<String, String> {
    let size = std::fs::metadata(from).map_err(|_| tr!("No se pudo leer el archivo"))?;
    if size.len() > LIMIT {
        return Err(tr!("La imagen es demasiado grande").into());
    }
    let b = Canvas::new(SIDE, SIDE);
    b.clear();
    if !b.picture(&from.to_string_lossy(), [0, 0, SIDE, SIDE]) {
        return Err(tr!("Windows no reconoce esa imagen").into());
    }
    let base = themes::slug(&shell::stem(key));
    let name = (1..1000)
        .map(|n| format!("{base}-{n}.png"))
        .find(|name| !folder.join(name).exists())
        .ok_or(tr!("Ya hay demasiados iconos"))?;
    b.export(&folder.join(&name)).map_err(|e| {
        say!(
            "No se pudo guardar el icono: {e}",
            "Couldn’t save the icon: {e}"
        )
    })?;
    Ok(name)
}
/// Pone los nombres propios.
pub fn named(mut apps: Vec<Entry>, c: &Config) -> Vec<Entry> {
    for a in &mut apps {
        if let Some(name) = c.names.get(&a.key) {
            a.name.clone_from(name)
        }
    }
    apps
}
impl Ui {
    /// Los iconos propios y su estilo, en todas partes: dock, lanzador, vista general y búsqueda.
    pub fn dress_icons(&mut self) {
        let all = || self.apps.iter().chain(&self.pins);
        let by_path = |list: &std::collections::BTreeMap<String, String>| {
            let mut out = std::collections::BTreeMap::new();
            if !list.is_empty() {
                out.extend(all().filter_map(|a| Some((a.path.clone(), list.get(&a.key)?.clone()))))
            }
            out
        };
        let look = IconLook {
            own: by_path(&self.c.icons),
            marks: by_path(&self.c.signs),
            ..IconLook::of(&self.c, &self.t)
        };
        self.cache.dress(look.clone());
        self.panel.icons.dress(look.clone());
        self.dock_icons.dress(look)
    }
}
#[test]
fn own_icons_are_copied() {
    crate::draw::init();
    let dir = std::env::temp_dir().join(format!("veil-iconos-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let from = dir.join("origen.png");
    // Una imagen apaisada queda entera y centrada.
    let b = Canvas::new(120, 40);
    b.clear();
    b.rect(0, 0, 120, 40, 0, 0xff30c060);
    b.export(&from).unwrap();
    let key = r"C:\Programas\Editor Grande.exe";
    let first = take(&from, key, &dir).unwrap();
    let second = take(&from, key, &dir).unwrap();
    assert_eq!(
        (first.as_str(), second.as_str()),
        ("editor-grande-1.png", "editor-grande-2.png")
    );
    let copy = Canvas::new(SIDE, SIDE);
    copy.clear();
    assert!(copy.picture(&dir.join(&first).to_string_lossy(), [0, 0, SIDE, SIDE]));
    assert_eq!((copy.pixel(128, 128), copy.pixel(128, 20)), (0xff30c060, 0));
    std::fs::write(&from, tr!("no es una imagen")).unwrap();
    assert!(take(&from, key, &dir).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
