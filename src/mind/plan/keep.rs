//! La sesión de ChatGPT en el almacén de Windows. No entra en una sola credencial: va en partes, y
//! lo nuevo se escribe entero antes de que valga. Si VEIL se cierra en el medio queda lo anterior.
use crate::{seal, vault};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Mirar lo guardado y cambiarlo tiene que ser una sola cosa: renovar, desconectar, borrar todo y
/// entrar corren en hilos distintos. Es corto: con esto tomado no se habla con nadie.
static HOLD: Mutex<()> = Mutex::new(());
pub fn hold() -> MutexGuard<'static, ()> {
    HOLD.lock().unwrap_or_else(PoisonError::into_inner)
}
const NAME: &str = "chatgpt";
/// Letras de cada parte: Windows acepta 2560 bytes.
const PART: usize = 2500;
const MOST: usize = 12;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    /// Esta copia de VEIL, para OpenAI. Se inventa una vez y no dice nada del equipo.
    pub host: String,
    /// El número que OpenAI le dio a esta copia la primera vez.
    pub client: String,
    pub subject: String,
    pub email: String,
    pub access: String,
    pub refresh: String,
    /// Cuándo vence `access`, en segundos.
    pub until: u64,
    /// Ya vio el aviso de que usa su plan.
    pub told: bool,
}
/// Nunca muestra lo que guarda, tampoco en una prueba que falla.
impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Account(conectada: {})", self.live())
    }
}
impl Account {
    pub fn live(&self) -> bool {
        !self.refresh.is_empty()
    }
    /// Lo que queda al desconectar: con qué número volver a entrar.
    pub fn bare(&self) -> Self {
        Self {
            host: self.host.clone(),
            client: self.client.clone(),
            told: self.told,
            ..Default::default()
        }
    }
    /// Si justo la están cambiando, las partes que valían se van en el medio: se mira de nuevo.
    pub fn load() -> Option<Self> {
        (0..3).find_map(|_| Self::read())
    }
    fn read() -> Option<Self> {
        let (turn, count, sum) = header()?;
        let mut all = String::new();
        for i in 0..count {
            all += &vault::get(&part(turn, i))?
        }
        if seal::encode(&seal::sha256(all.as_bytes())?) != sum {
            return None;
        }
        serde_json::from_slice(&seal::decode(&all)?).ok()
    }
    /// Siempre con `hold` tomado, y después de mirar que lo que había siga ahí.
    pub fn save(&self) -> bool {
        let Ok(plain) = serde_json::to_vec(self) else {
            return false;
        };
        let all = seal::encode(&plain);
        let parts: Vec<_> = all.as_bytes().chunks(PART).collect();
        let Some(sum) = seal::sha256(all.as_bytes()).filter(|_| parts.len() <= MOST) else {
            return false;
        };
        let old = header();
        let turn = if old.as_ref().is_some_and(|h| h.0 == 'a') {
            'b'
        } else {
            'a'
        };
        let put = |(i, p): (usize, &&[u8])| {
            std::str::from_utf8(p).is_ok_and(|p| vault::set(&part(turn, i), p))
        };
        let head = format!("{turn}.{}.{}", parts.len(), seal::encode(&sum));
        let ok = parts.iter().enumerate().all(put) && vault::set(NAME, &head);
        // Sobra lo que no quedó en uso: lo anterior, o lo nuevo si no se pudo terminar.
        let spare = match (ok, old) {
            (true, Some(h)) => Some((h.0, h.1)),
            (true, None) => None,
            (false, _) => Some((turn, parts.len())),
        };
        if let Some((turn, count)) = spare {
            clear(turn, count)
        }
        ok
    }
}
fn part(turn: char, i: usize) -> String {
    format!("{NAME}/{turn}{i}")
}
fn clear(turn: char, count: usize) {
    for i in 0..count {
        vault::forget(&part(turn, i))
    }
}
/// Qué juego de partes vale, cuántas son y su resumen.
fn header() -> Option<(char, usize, String)> {
    let text = vault::get(NAME)?;
    let mut words = text.split('.');
    let turn = words.next()?.chars().next()?;
    let count = words.next()?.parse().ok().filter(|n| *n <= MOST)?;
    Some((turn, count, words.next()?.into()))
}
