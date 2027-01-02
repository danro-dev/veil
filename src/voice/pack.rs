//! El reconocedor que se baja una vez, solo si la persona lo pide: TinyASR para inglés, español,
//! italiano y portugués, y el que distingue una voz del silencio. Viene de Hugging Face, de una
//! versión fija; si no es exactamente ese archivo, no se guarda.
use crate::{
    net::{Error, Halt, Request},
    seal,
};
use std::{
    fs,
    io::Read,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const AT: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models";
struct Part {
    name: &'static str,
    /// Cuánto pesa al bajar y ya abierto.
    small: u64,
    size: u64,
    sum: &'static str,
}
const PARTS: [Part; 2] = [
    Part {
        name: "en-es-it-pt.tzf",
        small: 32_201_841,
        size: 36_923_569,
        sum: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
    },
    Part {
        name: "silero_vad.onnx",
        small: 1_936_861,
        size: 2_204_103,
        sum: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    },
];
/// Lo que se baja, y lo que ocupa después.
pub const BYTES: u64 = PARTS[0].small + PARTS[1].small;
pub const ROOM: u64 = PARTS[0].size + PARTS[1].size;
/// Los idiomas que entiende.
pub const LANGS: [&str; 4] = ["en", "es", "it", "pt"];

pub fn folder() -> PathBuf {
    crate::paths::root().join("voz")
}
/// El que entiende y el que distingue la voz.
pub fn files() -> [PathBuf; 2] {
    PARTS.each_ref().map(|p| folder().join(p.name))
}
pub fn ready() -> bool {
    let whole = |(p, f): (&Part, PathBuf)| fs::metadata(f).is_ok_and(|m| m.len() == p.size);
    PARTS.iter().zip(files()).all(whole)
}
/// Lo saca del equipo. La carpeta también, si no quedó nada de otro.
pub fn forget() -> bool {
    let gone = files().into_iter().all(|f| {
        let _ = fs::remove_file(f.with_extension("parte"));
        fs::remove_file(&f).is_ok() || !f.exists()
    });
    let _ = fs::remove_dir(folder());
    gone
}
pub fn hex(sum: &[u8]) -> String {
    sum.iter().map(|b| format!("{b:02x}")).collect()
}
/// Lo que se bajó, ya abierto. Nada si no es ese archivo.
fn unpack(data: &[u8], p: &Part) -> Option<Vec<u8>> {
    if data.len() as u64 != p.small || hex(&seal::sha256(data)?) != p.sum {
        return None;
    }
    let mut out = Vec::with_capacity(p.size as usize);
    // Ni con el archivo correcto se abre más de lo que se espera.
    let most = flate2::read::GzDecoder::new(data).take(p.size + 1);
    let mut most = most;
    most.read_to_end(&mut out).ok()?;
    (out.len() as u64 == p.size).then_some(out)
}
/// Baja lo que falte y va contando los bytes en `got`.
pub fn get(halt: &Halt, got: &AtomicU64) -> Result<(), String> {
    let disk = |_| tr!("No se pudo guardar el reconocedor. Revisá que haya lugar en el disco");
    fs::create_dir_all(folder()).map_err(disk)?;
    for (p, file) in PARTS.iter().zip(files()) {
        let start = got.load(Ordering::Relaxed);
        if fs::metadata(&file).is_ok_and(|m| m.len() == p.size) {
            got.store(start + p.small, Ordering::Relaxed);
            continue;
        }
        let mut data = Vec::with_capacity(p.small as usize);
        let ask = Request::get(&format!("{AT}/{}.gz", p.name));
        let ask = ask.limit(p.small as usize + 1).wait(30).halt(halt);
        let reply = ask.stream(|status, part| {
            if status == 200 {
                data.extend_from_slice(part);
                got.store(start + data.len() as u64, Ordering::Relaxed)
            }
            status == 200
        });
        match reply {
            Ok(r) if r.ok() => {}
            Err(Error::Stopped) => return Err(tr!("Cancelado").into()),
            Ok(r) => {
                let code = r.status;
                return Err(say!(
                    "Hugging Face contestó {code}. Probá más tarde",
                    "Hugging Face answered {code}. Try again later"
                ));
            }
            Err(e) => return Err(e.text()),
        }
        let whole = unpack(&data, p).ok_or(tr!(
            "Lo que llegó no es el reconocedor esperado y no se guardó. Probá de nuevo"
        ))?;
        let part = file.with_extension("parte");
        let saved = fs::write(&part, whole).and_then(|_| fs::rename(&part, &file));
        saved.map_err(|e| {
            let _ = fs::remove_file(&part);
            disk(e)
        })?
    }
    Ok(())
}
#[test]
fn only_the_expected_file_is_opened() {
    use std::io::Write;
    let packed = |data: &[u8]| {
        let mut w = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        w.write_all(data).unwrap();
        w.finish().unwrap()
    };
    let small = packed(b"un modelo");
    let sum = hex(&seal::sha256(&small).unwrap());
    let part = |size: u64, small: usize| Part {
        name: "x",
        small: small as u64,
        size,
        sum: Box::leak(sum.clone().into_boxed_str()),
    };
    let own = part(9, small.len());
    assert_eq!(unpack(&small, &own).as_deref(), Some(&b"un modelo"[..]));
    // Un byte cambiado, otro largo o más de lo esperado al abrirlo: nada.
    let mut other = small.clone();
    *other.last_mut().unwrap() ^= 1;
    assert_eq!(unpack(&other, &own), None);
    assert_eq!(unpack(&small[1..], &own), None);
    assert_eq!(unpack(&small, &part(8, small.len())), None);
    assert!(PARTS.iter().all(|p| p.sum.len() == 64 && p.small < p.size));
}
