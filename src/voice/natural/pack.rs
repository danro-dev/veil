//! Las voces naturales que se bajan una vez, solo si la persona lo pide: ONNX Runtime, de Microsoft,
//! y Supertonic 3, de Supertone. Vienen de dos versiones fijas. Lo que se baja va al disco a medida
//! que llega, así un corte no obliga a empezar de nuevo; recién con la suma comprobada toma su nombre.
use crate::{
    net::{Error, Halt, Request},
    seal,
};
use flate2::{read::DeflateDecoder, Crc};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

const HUB: &str = "https://huggingface.co/Supertone/supertonic-3/resolve/3cadd1ee6394adea1bd021217a0e650ede09a323";
const KIT: &str = "https://github.com/microsoft/onnxruntime/releases/download/v1.32.0";
/// La licencia, con los usos que no permite en su anexo A.
pub const TERMS: &str = "https://huggingface.co/Supertone/supertonic-3/blob/main/LICENSE";
/// Lo que ONNX Runtime necesita de Windows y no siempre está.
pub const NEEDS: &str =
    "https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist#latest-supported-redistributable-version";
pub const RUNTIME: &str = "onnxruntime.dll";
pub const LETTERS: &str = "unicode_indexer.json";
pub const SHAPE: &str = "tts.json";
/// Ritmo, significado, sonido y voz, en el orden en que se usan.
pub const NETS: [&str; 4] = [
    "duration_predictor.onnx",
    "text_encoder.onnx",
    "vector_estimator.onnx",
    "vocoder.onnx",
];
const ZIP: &str = "onnxruntime-win-x64-1.32.0.zip";
const PACE: &str = "medida.toml";

struct Part {
    /// La carpeta donde está y su nombre, que es el mismo acá.
    from: &'static str,
    name: &'static str,
    size: u64,
    sum: &'static str,
}
const fn part(from: &'static str, name: &'static str, size: u64, sum: &'static str) -> Part {
    Part {
        from,
        name,
        size,
        sum,
    }
}
/// El tamaño y la suma que publica Microsoft.
const RUN: Part = part(
    "",
    ZIP,
    96_945_131,
    "aaa1d04fcf86bd31e84b90bc0cbde80e632bd0720dcc5d8ba05c4fe45c09d127",
);
const PARTS: [Part; 16] = [
    part(
        "onnx/",
        SHAPE,
        8_253,
        "42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09",
    ),
    part(
        "onnx/",
        LETTERS,
        277_676,
        "9bf7346e43883a81f8645c81224f786d43c5b57f3641f6e7671a7d6c493cb24f",
    ),
    part(
        "onnx/",
        NETS[0],
        3_700_147,
        "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db",
    ),
    part(
        "onnx/",
        NETS[1],
        36_416_150,
        "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff",
    ),
    part(
        "onnx/",
        NETS[2],
        256_534_781,
        "883ac868ea0275ef0e991524dc64f16b3c0376efd7c320af6b53f5b780d7c61c",
    ),
    part(
        "onnx/",
        NETS[3],
        101_424_195,
        "085de76dd8e8d5836d6ca66826601f615939218f90e519f70ee8a36ed2a4c4ba",
    ),
    part(
        "voice_styles/",
        "F1.json",
        292_046,
        "bbdec6ee00231c2c742ad05483df5334cab3b52fda3ba38e6a07059c4563dbc2",
    ),
    part(
        "voice_styles/",
        "F2.json",
        292_423,
        "7c722c6a72707b1a77f035d67f0d1351ba187738e06f7683e8c72b1df3477fc6",
    ),
    part(
        "voice_styles/",
        "F3.json",
        290_794,
        "12f6ef2573baa2defa1128069cb59f203e3ab67c92af77b42df8a0e3a2f7c6ab",
    ),
    part(
        "voice_styles/",
        "F4.json",
        291_808,
        "c2fa764c1225a76dfc3e2c73e8aa4f70d9ee48793860eb34c295fff01c2e032b",
    ),
    part(
        "voice_styles/",
        "F5.json",
        291_479,
        "45966e73316415626cf41a7d1c6f3b4c70dbc1ba2bee5c1978ef0ce33244fc8d",
    ),
    part(
        "voice_styles/",
        "M1.json",
        291_748,
        "e35604687f5d23694b8e91593a93eec0e4eca6c0b02bb8ed69139ab2ea6b0a5b",
    ),
    part(
        "voice_styles/",
        "M2.json",
        292_055,
        "b76cbf62bac707c710cf0ae5aba5e31eea1a6339a9734bfae33ab98499534a50",
    ),
    part(
        "voice_styles/",
        "M3.json",
        290_198,
        "ea1ac35ccb91b0d7ecad533a2fbd0eec10c91513d8951e3b25fbba99954e159b",
    ),
    part(
        "voice_styles/",
        "M4.json",
        291_522,
        "ca8eefad4fcd989c9379032ff3e50738adc547eeb5e221b82593a6d7b3bac303",
    ),
    part(
        "voice_styles/",
        "M5.json",
        291_469,
        "dd22b92740314321f8ae11c5e87f8dd60d060f15dd3a632b5adf77f471f77af2",
    ),
];
const fn total() -> u64 {
    let (mut sum, mut i) = (0, 0);
    while i < PARTS.len() {
        sum += PARTS[i].size;
        i += 1
    }
    sum
}
/// Lo que se baja, y lo que ocupa después: la biblioteca abierta pesa unos 16 MB.
pub const BYTES: u64 = total() + RUN.size;
pub const ROOM: u64 = total() + 16_000_000;
/// Memoria del proceso que habla mientras lo hace, medida con el modelo en un equipo de 2020.
pub const MEMORY: u64 = 500;

pub fn folder() -> PathBuf {
    crate::paths::root().join("voz").join("natural")
}
/// La biblioteca tarda en abrirse si no es la que se comprobó; con estar entera alcanza.
fn runs(folder: &Path) -> bool {
    fs::metadata(folder.join(RUNTIME)).is_ok_and(|m| m.len() > 0)
}
fn whole(folder: &Path, p: &Part) -> bool {
    fs::metadata(folder.join(p.name)).is_ok_and(|m| m.len() == p.size)
}
fn all_there(folder: &Path) -> bool {
    runs(folder) && PARTS.iter().all(|p| whole(folder, p))
}
pub fn ready() -> bool {
    all_there(&folder())
}
fn half(folder: &Path, p: &Part) -> PathBuf {
    folder.join(format!("{}.parte", p.name))
}
/// Lo que ya se bajó de una vez anterior.
pub fn kept() -> u64 {
    let folder = folder();
    let size = |f: PathBuf| fs::metadata(f).map_or(0, |m| m.len());
    let run = if runs(&folder) {
        RUN.size
    } else {
        size(half(&folder, &RUN)).min(RUN.size)
    };
    let of = |p: &Part| {
        if whole(&folder, p) {
            p.size
        } else {
            size(half(&folder, p)).min(p.size)
        }
    };
    run + PARTS.iter().map(of).sum::<u64>()
}
/// Falta en Windows lo que pide la biblioteca: viene con muchos programas, no con todos los equipos.
pub fn lacks() -> bool {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let root = Path::new(&root).join("System32");
    let all = [
        "msvcp140.dll",
        "msvcp140_1.dll",
        "vcruntime140.dll",
        "vcruntime140_1.dll",
    ];
    !all.iter().all(|n| root.join(n).is_file())
}
/// Saca todo del equipo, también lo que quedó a medias.
pub fn forget() -> bool {
    forget_in(&folder())
}
fn forget_in(folder: &Path) -> bool {
    let names = PARTS.iter().chain([&RUN]).map(|p| folder.join(p.name));
    let halves = PARTS.iter().chain([&RUN]).map(|p| half(folder, p));
    let rest = [RUNTIME, "onnxruntime.parte", PACE].map(|n| folder.join(n));
    let mut gone = true;
    for f in names.chain(halves).chain(rest) {
        gone &= fs::remove_file(&f).is_ok() || !f.exists()
    }
    // La carpeta se va solo si quedó vacía, y la de arriba, si tampoco está el reconocedor.
    let _ = fs::remove_dir(folder);
    if let Some(up) = folder.parent() {
        let _ = fs::remove_dir(up);
    }
    gone
}
/// Qué tan rápido es este equipo con estas voces.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pace {
    /// Segundos que demora un segundo de voz.
    pub ratio: f32,
    /// Lo que demora en abrirse, en segundos, y los megas que usó.
    pub load: f32,
    pub memory: u64,
}
impl Pace {
    /// Se escucha de corrido: se prepara antes de lo que tarda en decirse.
    pub fn good(self) -> bool {
        self.ratio < 1.
    }
    pub fn read() -> Option<Self> {
        let text = fs::read_to_string(folder().join(PACE)).ok()?;
        let own: Self = toml::from_str(&text).ok()?;
        (own.ratio.is_finite() && own.ratio > 0.).then_some(own)
    }
    pub fn save(self) {
        if let Ok(text) = toml::to_string(&self) {
            let _ = fs::write(folder().join(PACE), text);
        }
    }
}
/// De dónde se baja cada mitad. Solo lo cambian las pruebas.
#[derive(Clone)]
pub struct Source {
    hub: String,
    kit: String,
}
impl Default for Source {
    fn default() -> Self {
        Self {
            hub: HUB.into(),
            kit: KIT.into(),
        }
    }
}
#[cfg(debug_assertions)]
impl Source {
    /// Un servidor de mentira.
    pub fn at(url: &str) -> Self {
        Self {
            hub: url.into(),
            kit: url.into(),
        }
    }
}
fn disk<E>(_: E) -> String {
    tr!("No se pudieron guardar las voces. Revisá que haya lugar en el disco").into()
}
fn cut() -> String {
    tr!("Se cortó la descarga. Lo que ya bajó queda: podés seguir desde ahí").into()
}
/// Baja un archivo hasta su mitad de camino, siguiendo desde donde había quedado, y lo comprueba.
fn bring(
    url: &str,
    p: &Part,
    to: &Path,
    exact: bool,
    halt: &Halt,
    got: &AtomicU64,
) -> Result<(), String> {
    let base = got.load(Ordering::Relaxed);
    let most = if exact { p.size } else { p.size + p.size / 20 };
    let had = fs::metadata(to).map_or(0, |m| m.len());
    // De uno chico, o de uno que ya se pasó, no vale la pena seguir.
    let from = if had > 1 << 20 && had < p.size {
        had
    } else {
        0
    };
    let site = if url.contains("github.com") {
        "GitHub"
    } else {
        "Hugging Face"
    };
    let whole = exact && had == p.size;
    if !whole {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(from == 0)
            .open(to)
            .map_err(disk)?;
        file.seek(SeekFrom::Start(from)).map_err(disk)?;
        got.store(base + from, Ordering::Relaxed);
        let (mut at, mut full, mut first) = (from, false, true);
        let ask = Request::get(url).from(from).limit(most as usize + 1);
        let reply = ask.wait(30).halt(halt).stream(|status, piece| {
            // Un servidor que no sigue desde la mitad manda todo de nuevo.
            if std::mem::take(&mut first) && status == 200 && from > 0 {
                if file.set_len(0).and_then(|_| file.rewind()).is_err() {
                    full = true;
                    return false;
                }
                at = 0
            }
            if status != 200 && status != 206 {
                return false;
            }
            full = file.write_all(piece).is_err();
            at += piece.len() as u64;
            got.store(base + at.min(p.size), Ordering::Relaxed);
            !full
        });
        if full {
            return Err(disk(()));
        }
        match reply {
            // Con 416 ya estaba entero: lo dice la suma.
            Ok(r) if matches!(r.status, 200 | 206 | 416) => at = at.max(from),
            Err(Error::Stopped) => return Err(tr!("Cancelado").into()),
            Ok(r) => {
                let code = r.status;
                return Err(say!(
                    "{site} contestó {code}. Probá más tarde",
                    "{site} answered {code}. Try again later"
                ));
            }
            // Con algo ya bajado, se dice que no se perdió.
            Err(e) if e != Error::Big && at > 1 << 20 => {
                return Err(format!("{}. {}", e.text(), cut()))
            }
            Err(e) => return Err(e.text()),
        }
        file.flush().map_err(disk)?;
        if exact && at < p.size {
            return Err(cut());
        }
    }
    let sum = seal::sha256_of(to).map(|s| crate::voice::pack::hex(&s));
    if sum.as_deref() != Some(p.sum) {
        // No sirve ni para seguir: la próxima empieza de cero.
        let _ = fs::remove_file(to);
        let text = tr!("Lo que llegó no es el archivo esperado y no se guardó. Probá de nuevo");
        return Err(text.into());
    }
    got.store(base + p.size, Ordering::Relaxed);
    Ok(())
}
/// Saca un archivo de un `.zip`, comprobando que salga entero. Alcanza para los de hasta 4 GB.
fn unzip(from: &Path, name: &str, to: &Path) -> io::Result<()> {
    let odd = || io::Error::from(io::ErrorKind::InvalidData);
    let mut f = File::open(from)?;
    let size = f.metadata()?.len();
    // Al final está el índice, y después de él a lo sumo un comentario.
    let tail = size.min(66_000);
    f.seek(SeekFrom::End(-(tail as i64)))?;
    let mut end = vec![];
    f.read_to_end(&mut end)?;
    let at = end
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or_else(odd)?;
    let four = |d: &[u8], i: usize| {
        let own = d.get(i..i + 4).ok_or_else(odd)?;
        Ok::<u32, io::Error>(u32::from_le_bytes(own.try_into().map_err(|_| odd())?))
    };
    let two = |d: &[u8], i: usize| {
        let own = d.get(i..i + 2).ok_or_else(odd)?;
        Ok::<usize, io::Error>(u16::from_le_bytes(own.try_into().map_err(|_| odd())?).into())
    };
    let (long, start) = (four(&end, at + 12)?, four(&end, at + 16)?);
    if u64::from(start) + u64::from(long) > size {
        return Err(odd());
    }
    f.seek(SeekFrom::Start(start.into()))?;
    let mut list = vec![0; long as usize];
    f.read_exact(&mut list)?;
    let mut at = 0;
    while list.get(at..at + 4) == Some(b"PK\x01\x02") {
        let (names, extra, note) = (
            two(&list, at + 28)?,
            two(&list, at + 30)?,
            two(&list, at + 32)?,
        );
        let own = list.get(at + 46..at + 46 + names).ok_or_else(odd)?;
        // Con la carpeta de la versión adelante.
        if own.rsplit(|b| matches!(b, b'/' | b'\\')).next() == Some(name.as_bytes()) {
            let (way, sum) = (two(&list, at + 10)?, four(&list, at + 16)?);
            let (small, big) = (four(&list, at + 20)?, four(&list, at + 24)?);
            f.seek(SeekFrom::Start(four(&list, at + 42)?.into()))?;
            let mut head = [0; 30];
            f.read_exact(&mut head)?;
            if head[..4] != *b"PK\x03\x04" {
                return Err(odd());
            }
            let skip = two(&head, 26)? + two(&head, 28)?;
            f.seek(SeekFrom::Current(skip as i64))?;
            let data = f.take(small.into());
            let mut data: Box<dyn Read> = match way {
                0 => Box::new(data),
                8 => Box::new(DeflateDecoder::new(data)),
                _ => return Err(odd()),
            };
            let (mut out, mut crc) = (File::create(to)?, Crc::new());
            let mut piece = vec![0; 64 << 10];
            loop {
                let n = data.read(&mut piece)?;
                if n == 0 {
                    break;
                }
                crc.update(&piece[..n]);
                // Nunca más de lo que dice el índice.
                if crc.amount() > big {
                    return Err(odd());
                }
                out.write_all(&piece[..n])?
            }
            out.flush()?;
            return if crc.sum() == sum && crc.amount() == big {
                Ok(())
            } else {
                Err(odd())
            };
        }
        at += 46 + names + extra + note
    }
    Err(io::ErrorKind::NotFound.into())
}
/// Lugar libre en el disco de esa carpeta.
fn free(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let name: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let (mut own, none) = (0u64, std::ptr::null_mut());
    let ok = unsafe { GetDiskFreeSpaceExW(name.as_ptr(), &mut own, none, none) };
    (ok != 0).then_some(own)
}
/// Baja lo que falte y va contando los bytes en `got`.
pub fn get(from: &Source, halt: &Halt, got: &AtomicU64) -> Result<(), String> {
    let folder = folder();
    fs::create_dir_all(&folder).map_err(disk)?;
    // La copia comprimida de la biblioteca se va antes de bajar el modelo.
    let need = (BYTES - kept().min(BYTES)) + 50_000_000;
    if free(&folder).is_some_and(|n| n < need) {
        let mb = need / 1_000_000;
        return Err(say!(
            "No hay lugar en el disco: hacen falta {mb} MB libres",
            "Not enough disk space: {mb} MB free are needed"
        ));
    }
    bring_all(from, &folder, &RUN, &PARTS, (halt, got))
}
fn bring_all(
    from: &Source,
    folder: &Path,
    run: &Part,
    parts: &[Part],
    (halt, got): (&Halt, &AtomicU64),
) -> Result<(), String> {
    let (own, zip) = (folder.join(RUNTIME), half(folder, run));
    if runs(folder) {
        got.fetch_add(run.size, Ordering::Relaxed);
    } else {
        let url = format!("{}/{}", from.kit, run.name);
        bring(&url, run, &zip, false, halt, got)?;
        let part = folder.join("onnxruntime.parte");
        let out = unzip(&zip, RUNTIME, &part).and_then(|_| fs::rename(&part, &own));
        out.map_err(|e| {
            let _ = fs::remove_file(&part);
            disk(e)
        })?
    }
    let _ = fs::remove_file(&zip);
    for p in parts {
        if whole(folder, p) {
            got.fetch_add(p.size, Ordering::Relaxed);
            continue;
        }
        let part = half(folder, p);
        let url = format!("{}/{}{}", from.hub, p.from, p.name);
        bring(&url, p, &part, true, halt, got)?;
        fs::rename(&part, folder.join(p.name)).map_err(disk)?
    }
    Ok(())
}
#[cfg(test)]
mod test {
    use super::*;
    use crate::net::mock;
    use std::{collections::HashMap, time::Duration};

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("veil-natural-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// Un `.zip` de verdad, con un archivo suelto y otro comprimido en una carpeta.
    fn zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let (mut out, mut list) = (vec![], vec![]);
        for (name, data, small) in files {
            let mut crc = Crc::new();
            crc.update(data);
            let body = if *small {
                let mut w = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::fast());
                w.write_all(data).unwrap();
                w.finish().unwrap()
            } else {
                data.to_vec()
            };
            let at = out.len() as u32;
            let mut facts = vec![20, 0, 0, 0, if *small { 8 } else { 0 }, 0, 0, 0, 0, 0];
            for n in [crc.sum(), body.len() as u32, data.len() as u32] {
                facts.extend_from_slice(&n.to_le_bytes())
            }
            facts.extend_from_slice(&(name.len() as u16).to_le_bytes());
            facts.extend_from_slice(&[0, 0]);
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&facts);
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&body);
            list.extend_from_slice(b"PK\x01\x02\x14\x00");
            list.extend_from_slice(&facts);
            list.extend_from_slice(&[0; 10]);
            list.extend_from_slice(&at.to_le_bytes());
            list.extend_from_slice(name.as_bytes())
        }
        let (at, n) = (out.len() as u32, files.len() as u16);
        out.extend_from_slice(&list);
        out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        out.extend_from_slice(&[n.to_le_bytes(), n.to_le_bytes()].concat());
        out.extend_from_slice(&(list.len() as u32).to_le_bytes());
        out.extend_from_slice(&at.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out
    }
    fn own(from: &'static str, name: &'static str, data: &[u8]) -> Part {
        let sum = crate::voice::pack::hex(&seal::sha256(data).unwrap());
        part(
            from,
            name,
            data.len() as u64,
            Box::leak(sum.into_boxed_str()),
        )
    }
    /// Datos que no se repiten, para que un pedazo fuera de lugar se note.
    fn blob(size: usize, seed: u32) -> Vec<u8> {
        let mut n = seed;
        let mut next = || {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (n >> 24) as u8
        };
        (0..size).map(|_| next()).collect()
    }
    #[test]
    fn one_file_comes_out_of_a_zip() {
        let dir = temp("zip");
        let (file, out) = (dir.join("a.zip"), dir.join("a.dll"));
        let big = blob(300_000, 3);
        let data = zip(&[
            ("x/otro.txt", b"no", false),
            ("x/lib/onnxruntime.dll", &big, true),
        ]);
        fs::write(&file, &data).unwrap();
        unzip(&file, RUNTIME, &out).unwrap();
        assert!(fs::read(&out).unwrap() == big);
        unzip(&file, "otro.txt", &out).unwrap();
        assert_eq!(fs::read(&out).unwrap(), b"no");
        assert!(unzip(&file, "falta.dll", &out).is_err());
        // Uno cortado o con un byte cambiado no da nada.
        let mut odd = data.clone();
        odd[200] ^= 1;
        fs::write(&file, &odd).unwrap();
        assert!(unzip(&file, RUNTIME, &out).is_err());
        for cut in [0, 10, data.len() / 2, data.len() - 30] {
            fs::write(&file, &data[..cut]).unwrap();
            assert!(unzip(&file, RUNTIME, &out).is_err(), "{cut}")
        }
        fs::remove_dir_all(dir).unwrap();
    }
    /// El servidor de mentira: esos archivos, y de qué manera contesta cada pedido.
    #[derive(Clone, Copy, PartialEq)]
    enum Way {
        Fine,
        /// Corta después de esos bytes.
        Cut(usize),
        /// Cambia un byte.
        Odd,
        /// No sabe seguir desde la mitad.
        Whole,
        Busy,
    }
    fn host(
        files: HashMap<String, Vec<u8>>,
        mut ways: Vec<Way>,
    ) -> (Source, std::sync::mpsc::Receiver<String>) {
        ways.reverse();
        let (url, seen) = mock::host(move |ask| {
            let way = ways.pop().unwrap_or(Way::Fine);
            let path = ask.split(' ').nth(1).unwrap_or_default();
            let Some(data) = files.get(path).filter(|_| way != Way::Busy) else {
                return mock::reply(if way == Way::Busy { 503 } else { 404 }, "text/plain", "no")
                    .into_bytes();
            };
            let from = ask.lines().find_map(|l| l.strip_prefix("Range: bytes="));
            let from = from.and_then(|r| r.trim().trim_end_matches('-').parse().ok());
            let from: usize = from.filter(|_| way != Way::Whole).unwrap_or(0);
            let status = if from > 0 {
                "206 Partial Content"
            } else {
                "200 OK"
            };
            let mut body = data[from..].to_vec();
            let long = body.len();
            match way {
                Way::Cut(n) => body.truncate(n),
                Way::Odd => body[0] ^= 1,
                _ => {}
            }
            let mut out =
                format!("HTTP/1.1 {status}\r\nContent-Length: {long}\r\nConnection: close\r\n\r\n")
                    .into_bytes();
            out.extend_from_slice(&body);
            out
        });
        let from = Source {
            hub: url.clone(),
            kit: format!("{url}/kit"),
        };
        (from, seen)
    }
    struct Case {
        dir: PathBuf,
        run: Part,
        parts: [Part; 2],
        files: HashMap<String, Vec<u8>>,
        big: Vec<u8>,
    }
    fn case(name: &str) -> Case {
        let (lib, big) = (blob(200_000, 1), blob(3 << 20, 2));
        let pack = zip(&[("v/lib/onnxruntime.dll", &lib, true)]);
        let small = b"{\"chico\": 1}".to_vec();
        let run = own("", ZIP, &pack);
        let parts = [own("onnx/", SHAPE, &small), own("onnx/", NETS[2], &big)];
        let files = HashMap::from([
            (format!("/kit/{ZIP}"), pack),
            (format!("/onnx/{SHAPE}"), small),
            (format!("/onnx/{}", NETS[2]), big.clone()),
        ]);
        Case {
            dir: temp(name),
            run,
            parts,
            files,
            big,
        }
    }
    impl Case {
        fn go(&self, from: &Source) -> (Result<(), String>, u64) {
            let (halt, got) = (Halt::default(), AtomicU64::new(0));
            let end = bring_all(from, &self.dir, &self.run, &self.parts, (&halt, &got));
            (end, got.into_inner())
        }
        fn total(&self) -> u64 {
            self.run.size + self.parts.iter().map(|p| p.size).sum::<u64>()
        }
        fn done(&self) -> bool {
            runs(&self.dir) && self.parts.iter().all(|p| whole(&self.dir, p))
        }
        fn names(&self) -> Vec<String> {
            let all = fs::read_dir(&self.dir).unwrap().flatten();
            let mut all: Vec<_> = all
                .map(|f| f.file_name().to_string_lossy().into_owned())
                .collect();
            all.sort();
            all
        }
    }
    #[test]
    fn the_whole_thing_comes_down_and_goes_away() {
        crate::lang::set("es");
        let c = case("todo");
        let (from, seen) = host(c.files.clone(), vec![]);
        let (end, got) = c.go(&from);
        assert_eq!((end, got), (Ok(()), c.total()));
        assert!(c.done());
        // Ni la copia comprimida ni nada a medias.
        assert_eq!(c.names(), [RUNTIME, SHAPE, NETS[2]]);
        assert_eq!(seen.try_iter().count(), 3);
        // Otra vez no pide nada.
        assert_eq!(c.go(&from), (Ok(()), c.total()));
        assert!(seen.try_recv().is_err());
        assert!(forget_in(&c.dir) && !c.dir.exists())
    }
    #[test]
    fn a_broken_file_is_not_kept() {
        crate::lang::set("es");
        for (n, turn) in [0, 2].into_iter().enumerate() {
            let c = case(&format!("roto-{n}"));
            let mut ways = vec![Way::Fine; turn];
            ways.push(Way::Odd);
            let (from, _seen) = host(c.files.clone(), ways);
            let why = c.go(&from).0.unwrap_err();
            assert!(why.contains("no es el archivo esperado"), "{why}");
            assert!(!c.done() && !c.names().iter().any(|n| n.ends_with(".parte")));
            // La vez que sigue baja solo lo que falta, desde cero.
            assert_eq!(c.go(&from).0, Ok(()));
            assert!(c.done() && forget_in(&c.dir))
        }
    }
    #[test]
    fn a_cut_download_goes_on_from_there() {
        crate::lang::set("es");
        let c = case("corte");
        let way = [Way::Fine, Way::Fine, Way::Cut(2 << 20), Way::Busy];
        let (from, seen) = host(c.files.clone(), way.to_vec());
        let why = c.go(&from).0.unwrap_err();
        assert!(why.contains("seguir desde ahí"), "{why}");
        let half = half(&c.dir, &c.parts[1]);
        let had = fs::metadata(&half).unwrap().len();
        assert!(had > 1 << 20 && had <= 2 << 20, "{had}");
        // El servidor no contesta: lo bajado sigue ahí.
        let why = c.go(&from).0.unwrap_err();
        assert!(why.contains("503"), "{why}");
        assert_eq!(fs::metadata(&half).unwrap().len(), had);
        while seen.try_recv().is_ok() {}
        assert_eq!(c.go(&from), (Ok(()), c.total()));
        let asked = seen.try_recv().unwrap();
        assert!(asked.contains(&format!("Range: bytes={had}-")), "{asked}");
        assert!(fs::read(c.dir.join(NETS[2])).unwrap() == c.big);
        assert!(forget_in(&c.dir));
        // Uno que no sabe seguir manda todo de nuevo, y también queda bien.
        let c = case("entero");
        let way = [Way::Fine, Way::Fine, Way::Cut(2 << 20), Way::Whole];
        let (from, _seen) = host(c.files.clone(), way.to_vec());
        assert!(c.go(&from).0.is_err());
        assert_eq!(c.go(&from), (Ok(()), c.total()));
        assert!(fs::read(c.dir.join(NETS[2])).unwrap() == c.big);
        assert!(forget_in(&c.dir))
    }
    #[test]
    fn canceling_stops_at_once() {
        crate::lang::set("es");
        let c = case("cancelar");
        // Un servidor que entrega de a poco y nunca termina.
        let head = b"HTTP/1.1 200 OK\r\nContent-Length: 90000000\r\n\r\n".to_vec();
        let parts = std::iter::once(head).chain((0..200).map(|_| vec![7; 1000]));
        let (url, _seen) = mock::drip(parts.collect(), Duration::from_millis(50));
        let from = Source {
            hub: url.clone(),
            kit: url,
        };
        let (halt, got) = (Halt::default(), AtomicU64::new(0));
        let start = std::time::Instant::now();
        let end = std::thread::scope(|s| {
            let work = s.spawn(|| bring_all(&from, &c.dir, &RUN, &c.parts, (&halt, &got)));
            while got.load(Ordering::Relaxed) == 0 {
                assert!(start.elapsed() < Duration::from_secs(10), "no empezó");
                std::thread::sleep(Duration::from_millis(5))
            }
            halt.raise();
            work.join().unwrap()
        });
        assert_eq!(end, Err("Cancelado".into()));
        assert!(
            start.elapsed() < Duration::from_secs(8),
            "{:?}",
            start.elapsed()
        );
        assert!(!c.done() && forget_in(&c.dir) && !c.dir.exists())
    }
    #[test]
    fn what_comes_is_written_down() {
        assert!(PARTS
            .iter()
            .chain([&RUN])
            .all(|p| p.sum.len() == 64 && p.size > 0));
        for v in super::super::STYLES {
            assert!(PARTS.iter().any(|p| p.name == format!("{v}.json")), "{v}")
        }
        assert!((480..520).contains(&(BYTES / 1_000_000)));
        let c = Source::default();
        assert!(c
            .hub
            .starts_with("https://huggingface.co/Supertone/supertonic-3/resolve/"));
        assert!(c.kit.contains("/v1.32.0") && ZIP.contains("1.32.0"));
        let pace = Pace {
            ratio: 0.4,
            load: 1.,
            memory: 480,
        };
        let text = toml::to_string(&pace).unwrap();
        assert_eq!(toml::from_str::<Pace>(&text).unwrap(), pace);
        assert!(pace.good() && !Pace { ratio: 1.3, ..pace }.good())
    }
}
