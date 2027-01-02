//! Las conversaciones anteriores. De fábrica viven en la memoria y se van al cerrar VEIL. Si la
//! persona pide guardarlas, cada una va a un archivo que Windows cifra para su cuenta: copiado a
//! otro equipo, o abierto desde otra cuenta, no se lee.
use super::Turn;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::Foundation::LocalFree;

/// Cuántas se conservan: la más vieja deja lugar.
pub const MOST: usize = 100;
/// Una conversación sana no se acerca.
const BIG: u64 = 8 << 20;
const KIND: &str = "charla";

#[repr(C)]
struct Blob {
    size: u32,
    data: *mut u8,
}
#[link(name = "crypt32", kind = "raw-dylib")]
extern "system" {
    fn CryptProtectData(
        plain: *const Blob,
        about: *const u16,
        extra: *const Blob,
        reserved: usize,
        prompt: usize,
        flags: u32,
        out: *mut Blob,
    ) -> i32;
    fn CryptUnprotectData(
        sealed: *const Blob,
        about: *mut *mut u16,
        extra: *const Blob,
        reserved: usize,
        prompt: usize,
        flags: u32,
        out: *mut Blob,
    ) -> i32;
}
/// Que Windows no pregunte nada: si no puede, no puede.
const QUIET: u32 = 1;
fn through(data: &[u8], lock: bool) -> Option<Vec<u8>> {
    let own = Blob {
        size: u32::try_from(data.len()).ok()?,
        data: data.as_ptr().cast_mut(),
    };
    let mut out = Blob {
        size: 0,
        data: null_mut(),
    };
    unsafe {
        let ok = if lock {
            CryptProtectData(&own, null(), null(), 0, 0, QUIET, &mut out)
        } else {
            CryptUnprotectData(&own, null_mut(), null(), 0, 0, QUIET, &mut out)
        };
        if ok == 0 || out.data.is_null() {
            return None;
        }
        let all = std::slice::from_raw_parts(out.data, out.size as usize).to_vec();
        LocalFree(out.data.cast());
        Some(all)
    }
}
/// Una conversación entera.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chat {
    /// Cuándo empezó, en milisegundos: también es su nombre.
    pub id: u64,
    /// La última vez que se escribió, en segundos.
    pub at: u64,
    pub turns: Vec<Turn>,
}
impl Chat {
    /// Lo primero que se preguntó, en un renglón.
    pub fn title(&self) -> String {
        let first = self.turns.first().map_or("", |t| t.ask.trim());
        let line = first.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.chars().count() > 70 {
            return line
                .chars()
                .take(68)
                .collect::<String>()
                .trim_end()
                .to_owned()
                + "…";
        }
        line
    }
    fn has(&self, words: &[&str]) -> bool {
        words.is_empty() || {
            let all = self
                .turns
                .iter()
                .map(|t| format!("{}\n{}\n", t.ask, t.answer));
            let all = crate::search::fold(&all.collect::<String>());
            words.iter().all(|w| all.contains(w))
        }
    }
}
pub fn now() -> u64 {
    let t = std::time::UNIX_EPOCH.elapsed();
    t.map_or(0, |t| t.as_millis() as u64)
}
#[derive(Default)]
pub struct Past {
    /// De la más nueva a la más vieja.
    pub list: Vec<Chat>,
    /// Ya se leyeron las guardadas.
    read: bool,
}
impl Past {
    fn path(dir: &Path, id: u64) -> PathBuf {
        dir.join(format!("{id}.{KIND}"))
    }
    /// Lee las guardadas, una sola vez: recién cuando se las quiere ver.
    pub fn open(&mut self, dir: &Path) {
        if std::mem::replace(&mut self.read, true) {
            return;
        }
        for file in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = file.path();
            let own = path.extension().is_some_and(|e| e == KIND)
                && file.metadata().is_ok_and(|m| m.len() <= BIG);
            let text = own.then(|| fs::read(&path).ok()).flatten();
            let plain = text.and_then(|t| through(&t, false));
            let chat = plain.and_then(|t| serde_json::from_slice::<Chat>(&t).ok());
            // Una que no se puede leer se deja quieta: puede ser de otra cuenta de este equipo.
            if let Some(c) = chat.filter(|c| c.id > 0 && !c.turns.is_empty()) {
                if !self.list.iter().any(|o| o.id == c.id) {
                    self.list.push(c)
                }
            }
        }
        self.sort(Some(dir))
    }
    fn sort(&mut self, dir: Option<&Path>) {
        self.list.sort_by_key(|c| std::cmp::Reverse(c.at));
        for old in self.list.split_off(self.list.len().min(MOST)) {
            if let Some(dir) = dir {
                let _ = fs::remove_file(Self::path(dir, old.id));
            }
        }
    }
    /// Anota cómo quedó una. Con `dir` además la guarda; contesta si pudo.
    pub fn keep(&mut self, chat: Chat, dir: Option<&Path>) -> bool {
        if chat.turns.is_empty() {
            return true;
        }
        let done = dir.is_none_or(|d| Self::store(&chat, d));
        match self.list.iter_mut().find(|c| c.id == chat.id) {
            Some(c) => *c = chat,
            None => self.list.push(chat),
        }
        self.sort(dir);
        done
    }
    fn store(chat: &Chat, dir: &Path) -> bool {
        let plain = serde_json::to_vec(chat).ok();
        let sealed = plain.and_then(|p| through(&p, true));
        sealed.is_some_and(|s| {
            fs::create_dir_all(dir).is_ok()
                && crate::agenda::store::atomic(&Self::path(dir, chat.id), &s).is_ok()
        })
    }
    /// Empieza a guardar también las que estaban solo en la memoria.
    pub fn store_all(&self, dir: &Path) -> bool {
        self.list.iter().all(|c| Self::store(c, dir))
    }
    pub fn drop(&mut self, id: u64, dir: &Path) {
        self.list.retain(|c| c.id != id);
        let _ = fs::remove_file(Self::path(dir, id));
    }
    /// Borra todas las guardadas. Las de la memoria quedan si `here`.
    pub fn erase(&mut self, dir: &Path, here: bool) {
        for file in fs::read_dir(dir).into_iter().flatten().flatten() {
            if file.path().extension().is_some_and(|e| e == KIND) {
                let _ = fs::remove_file(file.path());
            }
        }
        let _ = fs::remove_dir(dir);
        if !here {
            self.list.clear()
        }
        self.read = true
    }
    /// Las que tienen todo lo escrito, en lo que se preguntó o en lo que se contestó.
    pub fn find(&self, query: &str) -> Vec<&Chat> {
        let query = crate::search::fold(query);
        let words: Vec<_> = query.split_whitespace().collect();
        self.list.iter().filter(|c| c.has(&words)).collect()
    }
}
#[cfg(test)]
mod test {
    use super::*;
    fn chat(id: u64, ask: &str) -> Chat {
        Chat {
            id,
            at: id,
            turns: vec![Turn {
                ask: ask.into(),
                answer: "Una respuesta con ñandúes".into(),
                ..Default::default()
            }],
        }
    }
    #[test]
    fn conversations_are_sealed_and_come_back() {
        let dir = std::env::temp_dir().join(format!("veil-charlas-{}", std::process::id()));
        let mut past = Past::default();
        past.open(&dir);
        assert!(past.keep(chat(1, "Secreto de la torta"), Some(&dir)));
        assert!(past.keep(chat(2, "Otra cosa"), Some(&dir)));
        let raw = fs::read(dir.join("1.charla")).unwrap();
        let has = |what: &str| raw.windows(what.len()).any(|w| w == what.as_bytes());
        assert!(!has("Secreto") && !has("torta"), "quedó a la vista");
        // Una rota y una ajena no molestan, y no se borran.
        fs::write(dir.join("3.charla"), b"roto").unwrap();
        fs::write(dir.join("nota.txt"), b"mia").unwrap();
        let mut again = Past::default();
        again.open(&dir);
        assert_eq!(again.list, past.list);
        assert_eq!(again.list[0].id, 2, "la última va primero");
        assert_eq!(again.find("TORTA nandu").len(), 1);
        again.drop(2, &dir);
        assert!(!dir.join("2.charla").exists() && again.list.len() == 1);
        again.erase(&dir, true);
        assert!(!dir.join("1.charla").exists() && again.list.len() == 1);
        assert!(dir.join("nota.txt").exists());
        // Sin guardar, nada toca el disco.
        let mut here = Past::default();
        assert!(here.keep(chat(9, "Solo acá"), None));
        assert!(!dir.join("9.charla").exists());
        fs::remove_file(dir.join("nota.txt")).unwrap();
        fs::remove_dir(&dir).unwrap();
    }
    #[test]
    fn only_so_many_and_with_a_title() {
        let mut past = Past::default();
        for i in 1..=MOST as u64 + 5 {
            past.keep(chat(i, "x"), None);
        }
        assert_eq!((past.list.len(), past.list[MOST - 1].id), (MOST, 6));
        // Seguir una vieja la trae arriba.
        past.keep(
            Chat {
                at: 999,
                ..chat(50, "x")
            },
            None,
        );
        assert_eq!((past.list[0].id, past.list.len()), (50, MOST));
        let long = chat(1, &format!("  Una\n  pregunta {}", "larga ".repeat(30)));
        assert!(long.title().starts_with("Una pregunta larga") && long.title().ends_with('…'));
    }
}
