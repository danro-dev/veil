//! Las claves de los servicios. Se guardan en el Administrador de credenciales de Windows, cifradas
//! con la cuenta de quien usa el equipo; nunca en config.toml, en un perfil, en una copia ni en un
//! registro. VEIL solo muestra si hay una guardada.
mod sweep;
use std::ptr::null_mut;
use windows_sys::Win32::Security::Credentials::*;

/// Cada clave que puede guardar VEIL. Borrar todo recorre esta lista.
/// `automatizacion` y `agenda` llevan después de la barra de cuál es; `chatgpt`, qué parte.
pub const NAMES: [&str; 11] = [
    "claude",
    "chatgpt",
    "openrouter",
    "nvidia",
    "openai",
    "compatible",
    "n8n",
    "ntfy",
    "buzon",
    "automatizacion",
    "agenda",
];
/// Windows no acepta más.
const LONGEST: usize = 2560;

fn target(name: &str) -> Vec<u16> {
    debug_assert!(
        NAMES.contains(&name.split('/').next().unwrap_or("")),
        "{name}"
    );
    // Una prueba tiene las suyas: no puede leer ni borrar las de verdad.
    let own = if cfg!(test) {
        format!("VEIL-prueba-{}/{name}", std::process::id())
    } else if crate::paths::isolated() {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
        let id = BuildHasherDefault::<DefaultHasher>::default().hash_one(crate::paths::root());
        format!("VEIL-prueba-{id:x}/{name}")
    } else {
        format!("VEIL/{name}")
    };
    own.encode_utf16().chain([0]).collect()
}
/// Guarda una clave. Vacía, la borra.
pub fn set(name: &str, secret: &str) -> bool {
    let secret = secret.trim();
    if secret.is_empty() {
        forget(name);
        return true;
    }
    if secret.len() > LONGEST || secret.contains(|c: char| c.is_control()) {
        return false;
    }
    let mut to = target(name);
    let mut user: Vec<u16> = "VEIL".encode_utf16().chain([0]).collect();
    let mut blob = secret.as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: to.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: user.as_mut_ptr(),
        ..Default::default()
    };
    let ok = unsafe { CredWriteW(&c, 0) } != 0;
    blob.fill(0);
    ok
}
pub fn get(name: &str) -> Option<String> {
    let mut c = null_mut();
    unsafe {
        if CredReadW(target(name).as_ptr(), CRED_TYPE_GENERIC, 0, &mut c) == 0 {
            return None;
        }
        let blob = if (*c).CredentialBlob.is_null() {
            &[]
        } else {
            std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize)
        };
        let secret = String::from_utf8(blob.to_vec()).ok();
        CredFree(c.cast());
        secret.filter(|s| !s.is_empty())
    }
}
#[cfg(debug_assertions)]
pub fn has(name: &str) -> bool {
    get(name).is_some()
}
pub fn forget(name: &str) {
    unsafe {
        CredDeleteW(target(name).as_ptr(), CRED_TYPE_GENERIC, 0);
    }
}
/// Todas las de VEIL, también las que llevan algo después de la barra. Lo usan borrar todo y desinstalar.
pub fn forget_all() {
    let prefix: String = String::from_utf16_lossy(&target(NAMES[0]));
    let prefix = prefix.trim_end_matches('\0').trim_end_matches(NAMES[0]);
    sweep::all(prefix)
}
/// Para mostrar que hay una sin mostrarla: los últimos cuatro caracteres.
pub fn hint(name: &str) -> Option<String> {
    let s = get(name)?;
    let n = s.chars().count();
    Some(if n >= 12 {
        format!("•••• {}", s.chars().skip(n - 4).collect::<String>())
    } else {
        "••••".into()
    })
}
/// Las pruebas comparten el almacén y una borra todo: de a una.
#[cfg(test)]
pub static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[test]
fn keeps_and_forgets() {
    let _one = ALONE.lock();
    assert!(!has("claude"));
    assert!(set("claude", "  clave-de-prueba-1234 "));
    assert_eq!(get("claude").as_deref(), Some("clave-de-prueba-1234"));
    assert_eq!(hint("claude").as_deref(), Some("•••• 1234"));
    assert!(set("n8n", "corta"));
    assert_eq!(hint("n8n").as_deref(), Some("••••"));
    assert!(!set("ntfy", &"x".repeat(3000)) && !set("ntfy", "a\nb"));
    assert!(set("n8n", ""));
    assert!(!has("n8n"));
    assert!(set("ntfy/avisos", "otra"));
    forget_all();
    assert!(!has("claude") && !has("ntfy/avisos"));
}
