//! Lo que hace falta para entrar con una cuenta sin sumar una biblioteca: azar, SHA-256 y la firma
//! RSA de OpenAI, todo de Windows; y base64 con las letras que admite una dirección.
use std::{ffi::c_void, ptr::null};

#[link(name = "bcrypt", kind = "raw-dylib")]
extern "system" {
    fn BCryptGenRandom(algorithm: usize, buffer: *mut u8, size: u32, flags: u32) -> i32;
    fn BCryptHash(
        algorithm: usize,
        secret: *const u8,
        secret_size: u32,
        input: *const u8,
        input_size: u32,
        output: *mut u8,
        output_size: u32,
    ) -> i32;
    fn BCryptImportKeyPair(
        algorithm: usize,
        wrap: usize,
        kind: *const u16,
        key: *mut usize,
        input: *const u8,
        input_size: u32,
        flags: u32,
    ) -> i32;
    fn BCryptVerifySignature(
        key: usize,
        padding: *const c_void,
        hash: *const u8,
        hash_size: u32,
        signature: *const u8,
        signature_size: u32,
        flags: u32,
    ) -> i32;
    fn BCryptDestroyKey(key: usize) -> i32;
    fn BCryptCreateHash(
        algorithm: usize,
        hash: *mut usize,
        room: *mut u8,
        room_size: u32,
        secret: *const u8,
        secret_size: u32,
        flags: u32,
    ) -> i32;
    fn BCryptHashData(hash: usize, input: *const u8, size: u32, flags: u32) -> i32;
    fn BCryptFinishHash(hash: usize, output: *mut u8, size: u32, flags: u32) -> i32;
    fn BCryptDestroyHash(hash: usize) -> i32;
}
/// Los algoritmos que Windows tiene siempre abiertos.
const SHA: usize = 0x41;
const RSA: usize = 0xe1;
const SYSTEM: u32 = 2;
const PKCS1: u32 = 2;
/// «RSA1»: así empieza una clave pública.
const PUBLIC: u32 = 0x3141_5352;

/// Con qué resumen se firmó.
#[repr(C)]
struct Padding(*const u16);

/// 32 bytes al azar. Nada si Windows no los dio: sin azar no se sigue.
pub fn random() -> Option<[u8; 32]> {
    let mut data = [0; 32];
    (unsafe { BCryptGenRandom(0, data.as_mut_ptr(), 32, SYSTEM) } == 0).then_some(data)
}
/// Un secreto de un solo uso, listo para una dirección.
pub fn secret() -> Option<String> {
    random().map(|d| encode(&d))
}
pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    let size = u32::try_from(data.len()).ok()?;
    let ok = unsafe { BCryptHash(SHA, null(), 0, data.as_ptr(), size, out.as_mut_ptr(), 32) };
    (ok == 0).then_some(out)
}
/// La suma de un archivo, de a pedazos: uno de cientos de megas no entra en la memoria de VEIL.
pub fn sha256_of(file: &std::path::Path) -> Option<[u8; 32]> {
    use std::io::Read;
    struct Hash(usize);
    impl Drop for Hash {
        fn drop(&mut self) {
            unsafe {
                BCryptDestroyHash(self.0);
            }
        }
    }
    let mut file = std::fs::File::open(file).ok()?;
    let (mut hash, mut out, mut part) = (Hash(0), [0; 32], vec![0; 1 << 20]);
    unsafe {
        let room = std::ptr::null_mut();
        if BCryptCreateHash(SHA, &mut hash.0, room, 0, null(), 0, 0) != 0 {
            return None;
        }
        loop {
            let n = file.read(&mut part).ok()?;
            if n == 0 {
                break;
            }
            if BCryptHashData(hash.0, part.as_ptr(), n as u32, 0) != 0 {
                return None;
            }
        }
        (BCryptFinishHash(hash.0, out.as_mut_ptr(), 32, 0) == 0).then_some(out)
    }
}
/// Si esa firma es de quien tiene la clave privada de este módulo y exponente.
pub fn signed(data: &[u8], signature: &[u8], modulus: &[u8], exponent: &[u8]) -> bool {
    let trim = |b: &[u8]| {
        let from = b.iter().position(|b| *b != 0).unwrap_or(b.len());
        b[from..].to_vec()
    };
    let (n, e) = (trim(modulus), trim(exponent));
    // Entre 2048 y 8192 bits: una clave más corta no protege nada.
    if !(256..=1024).contains(&n.len()) || !(1..=8).contains(&e.len()) {
        return false;
    }
    if signature.len() != n.len() {
        return false;
    }
    let Some(hash) = sha256(data) else {
        return false;
    };
    let mut blob = vec![];
    for part in [
        PUBLIC,
        n.len() as u32 * 8,
        e.len() as u32,
        n.len() as u32,
        0,
        0,
    ] {
        blob.extend_from_slice(&part.to_le_bytes())
    }
    blob.extend_from_slice(&e);
    blob.extend_from_slice(&n);
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (kind, name) = (wide("RSAPUBLICBLOB"), wide("SHA256"));
    let padding = Padding(name.as_ptr());
    unsafe {
        let mut key = 0;
        let size = blob.len() as u32;
        if BCryptImportKeyPair(RSA, 0, kind.as_ptr(), &mut key, blob.as_ptr(), size, 0) != 0 {
            return false;
        }
        let ok = BCryptVerifySignature(
            key,
            (&padding as *const Padding).cast(),
            hash.as_ptr(),
            32,
            signature.as_ptr(),
            signature.len() as u32,
            PKCS1,
        ) == 0;
        BCryptDestroyKey(key);
        ok
    }
}
/// Compara sin cortar en la primera diferencia.
pub fn same(a: &str, b: &str) -> bool {
    let mut odd = a.len() ^ b.len();
    for (x, y) in a.bytes().zip(b.bytes()) {
        odd |= usize::from(x ^ y)
    }
    std::hint::black_box(odd) == 0
}
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// Base64 para direcciones, sin relleno.
pub fn encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for part in data.chunks(3) {
        let n = part
            .iter()
            .chain(&[0, 0])
            .take(3)
            .fold(0u32, |n, b| n << 8 | u32::from(*b));
        for i in 0..=part.len() {
            out.push(LETTERS[(n >> (18 - 6 * i)) as usize & 63] as char)
        }
    }
    out
}
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    if text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut held, mut bits) = (0u32, 0);
    for b in text.bytes() {
        let n = LETTERS.iter().position(|l| *l == b)? as u32;
        held = held << 6 | n;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1
        }
    }
    Some(out)
}
/// Una clave inventada para firmar como firmaría OpenAI. Solo para las pruebas.
#[cfg(any(test, debug_assertions))]
pub struct Signer {
    key: usize,
    pub modulus: Vec<u8>,
    pub exponent: Vec<u8>,
}
#[cfg(any(test, debug_assertions))]
impl Signer {
    pub fn new() -> Self {
        #[link(name = "bcrypt", kind = "raw-dylib")]
        extern "system" {
            fn BCryptGenerateKeyPair(algorithm: usize, key: *mut usize, bits: u32, f: u32) -> i32;
            fn BCryptFinalizeKeyPair(key: usize, flags: u32) -> i32;
            fn BCryptExportKey(
                key: usize,
                wrap: usize,
                kind: *const u16,
                output: *mut u8,
                size: u32,
                written: *mut u32,
                flags: u32,
            ) -> i32;
        }
        let kind: Vec<u16> = "RSAPUBLICBLOB".encode_utf16().chain([0]).collect();
        let (mut key, mut blob, mut size) = (0, vec![0u8; 1024], 0);
        unsafe {
            assert_eq!(BCryptGenerateKeyPair(RSA, &mut key, 2048, 0), 0);
            assert_eq!(BCryptFinalizeKeyPair(key, 0), 0);
            let all = blob.len() as u32;
            let done = BCryptExportKey(key, 0, kind.as_ptr(), blob.as_mut_ptr(), all, &mut size, 0);
            assert_eq!(done, 0)
        }
        let long = |at: usize| {
            let four = blob[at..at + 4].try_into().expect("cuatro bytes");
            u32::from_le_bytes(four) as usize
        };
        let (e, n) = (long(8), long(12));
        Self {
            key,
            exponent: blob[24..24 + e].to_vec(),
            modulus: blob[24 + e..24 + e + n].to_vec(),
        }
    }
    pub fn sign(&self, data: &[u8]) -> Vec<u8> {
        #[link(name = "bcrypt", kind = "raw-dylib")]
        extern "system" {
            fn BCryptSignHash(
                key: usize,
                padding: *const c_void,
                input: *const u8,
                input_size: u32,
                output: *mut u8,
                output_size: u32,
                written: *mut u32,
                flags: u32,
            ) -> i32;
        }
        let name: Vec<u16> = "SHA256".encode_utf16().chain([0]).collect();
        let padding = Padding(name.as_ptr());
        let hash = sha256(data).expect("un resumen");
        let (mut out, mut size) = (vec![0; self.modulus.len()], 0);
        let done = unsafe {
            BCryptSignHash(
                self.key,
                (&padding as *const Padding).cast(),
                hash.as_ptr(),
                32,
                out.as_mut_ptr(),
                out.len() as u32,
                &mut size,
                PKCS1,
            )
        };
        assert_eq!((done, size as usize), (0, out.len()));
        out
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn known_answers() {
        // El ejemplo de la norma de PKCE (RFC 7636, apéndice B).
        let hash = sha256(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap();
        assert_eq!(encode(&hash), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        for n in 0..40u8 {
            let data: Vec<u8> = (0..n).map(|i| i.wrapping_mul(97).wrapping_add(n)).collect();
            assert_eq!(decode(&encode(&data)), Some(data));
        }
        assert_eq!(decode("AQAB"), Some(vec![1, 0, 1]));
        assert!(decode("a").is_none() && decode("ab+d").is_none() && decode("ñ").is_none());
        assert_ne!(secret(), secret());
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab") && !same("", "a"));
    }
    #[test]
    fn a_file_adds_up_like_its_bytes() {
        let file = std::env::temp_dir().join(format!("veil-suma-{}", std::process::id()));
        // Más de una vuelta de lectura, y ninguna.
        for size in [0, 5, (1 << 20) + 3] {
            let data: Vec<u8> = (0..size).map(|i: u32| (i % 251) as u8).collect();
            std::fs::write(&file, &data).unwrap();
            assert_eq!(sha256_of(&file), sha256(&data), "{size}")
        }
        std::fs::remove_file(&file).unwrap();
        assert_eq!(sha256_of(&file), None)
    }
    #[test]
    fn only_the_owner_signs() {
        let own = Signer::new();
        let mut signature = own.sign(b"hola");
        let check = |data: &[u8], s: &[u8], by: &Signer| signed(data, s, &by.modulus, &by.exponent);
        assert!(check(b"hola", &signature, &own));
        assert!(!check(b"hole", &signature, &own));
        assert!(!check(b"hola", &signature, &Signer::new()));
        assert!(!check(b"hola", &signature[1..], &own) && !check(b"hola", b"", &own));
        signature[9] ^= 1;
        assert!(!check(b"hola", &signature, &own));
        assert!(!signed(b"hola", &signature, b"", b""));
    }
}
