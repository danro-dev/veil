//! La última lista de modelos de cada servicio, para que elegir uno abra enseguida. No dice nada de
//! la persona: es lo que el servicio publica. Si el archivo falta o está roto, se pide de nuevo.
use super::client::Model;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FILE: &str = "modelos.json";
/// Un archivo sano no se acerca.
const MOST: u64 = 4 << 20;
/// Pasado este rato, al abrir la lista se pide otra vez, en segundos.
const OLD: u64 = 15 * 60;

#[derive(Clone, Default, Serialize, Deserialize)]
struct Kept {
    at: u64,
    models: Vec<Model>,
}
type Shelf = BTreeMap<String, Kept>;

fn now() -> u64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs())
}
fn whole() -> Shelf {
    let path = crate::paths::root().join(FILE);
    let fits = std::fs::metadata(&path).is_ok_and(|m| m.len() <= MOST);
    let text = fits.then(|| std::fs::read(&path).ok()).flatten();
    text.and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default()
}
/// La lista guardada de ese lugar, y si ya conviene pedir otra.
pub fn load(place: &str) -> (Vec<Model>, bool) {
    match whole().remove(place) {
        Some(k) => (k.models, now().abs_diff(k.at) > OLD),
        None => (vec![], true),
    }
}
pub fn save(place: &str, models: &[Model]) {
    let mut all = whole();
    let own = Kept {
        at: now(),
        models: models.to_vec(),
    };
    all.insert(place.into(), own);
    // Direcciones que se probaron una vez no se juntan para siempre.
    while all.len() > 8 {
        let old = all.iter().min_by_key(|(_, k)| k.at).map(|(p, _)| p.clone());
        all.remove(&old.unwrap_or_default());
    }
    if let Ok(text) = serde_json::to_vec(&all) {
        let _ = crate::agenda::store::atomic(&crate::paths::root().join(FILE), &text);
    }
}
pub fn forget() {
    let _ = std::fs::remove_file(crate::paths::root().join(FILE));
}
