//! Las imágenes de la persona: encontrarlas, verlas en chico, sacarles los colores y preparar copias.
//! Todo lo lento va en hilos aparte; nunca se modifica un original.
use crate::{ambient, draw, events, films, Canvas};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        Foundation::{GENERIC_READ, PROPERTYKEY},
        Graphics::Imaging::*,
        System::Com::{StructuredStorage::PROPVARIANT, *},
        UI::Shell::{IShellItem2, SHCreateItemFromParsingName, SHCreateMemStream},
    },
};

pub const SHOT: [i32; 2] = [320, 180];
pub const KINDS: [&str; 10] = [
    "jpg", "jpeg", "jfif", "png", "bmp", "webp", "heic", "heif", "avif", "tiff",
];
/// Las que Windows acepta de fondo sin convertir.
const PLAIN: [&str; 5] = ["jpg", "jpeg", "jfif", "png", "bmp"];
/// Miniaturas en memoria y en disco.
const KEPT: usize = 90;
const STORED: usize = 600;
pub const MOMENTS: usize = 4;

/// Una hora del día y su imagen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moment {
    pub at: String,
    pub file: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Wallpapers {
    pub folders: Vec<String>,
    pub files: Vec<String>,
    /// Desenfoque y oscurecido, en porcentaje. Se aplican sobre una copia.
    pub blur: i32,
    pub dim: i32,
    /// VEIL toma los colores de la imagen que se elige.
    pub colors: bool,
    /// Carpeta de la presentación, que mantiene Windows.
    pub slides: String,
    pub minutes: i32,
    pub shuffle: bool,
    pub schedule: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub times: Vec<Moment>,
}
impl Default for Wallpapers {
    fn default() -> Self {
        Self {
            folders: vec![],
            files: vec![],
            blur: 0,
            dim: 0,
            colors: true,
            slides: String::new(),
            minutes: 30,
            shuffle: false,
            schedule: false,
            times: vec![],
        }
    }
}
impl Wallpapers {
    pub fn valid(&self) -> bool {
        self.times.len() <= MOMENTS
            && self.times.iter().all(|m| ambient::minutes(&m.at).is_some())
            && self.folders.len() <= 40
            && self.files.len() <= 500
    }
    /// Imagen que corresponde a esa hora. Antes de la primera sigue la última de ayer.
    pub fn due(&self, now: u32) -> Option<&Moment> {
        let at = |m: &&Moment| ambient::minutes(&m.at).unwrap_or(0);
        let past = self.times.iter().filter(|m| at(m) <= now).max_by_key(at);
        past.or_else(|| self.times.iter().max_by_key(at))
    }
}
pub fn image(path: &Path) -> bool {
    let kind = path.extension().unwrap_or_default().to_string_lossy();
    KINDS.contains(&kind.to_lowercase().as_str())
}
fn windows_folder() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    Path::new(&root).join(r"Web\Wallpaper")
}
fn walk(dir: &Path, depth: usize, out: &mut Vec<String>) {
    films::collect(dir, depth, out, image)
}
pub fn shuffle(list: &mut [String], mut seed: u64) {
    for i in (1..list.len()).rev() {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        list.swap(i, (seed >> 33) as usize % (i + 1))
    }
}
/// Lo que se puede contar de un video sin abrirlo: lo que Windows ya leyó de su cabecera.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub seconds: u32,
    pub size: [u32; 2],
    pub rate: u32,
    pub codec: &'static str,
}
impl About {
    fn read(path: &Path) -> Option<Self> {
        let key = |family: u128, pid| PROPERTYKEY {
            fmtid: windows::core::GUID::from_u128(family),
            pid,
        };
        const MEDIA: u128 = 0x64440490_4c8b_11d1_8b70_080036b11a03;
        const VIDEO: u128 = 0x64440491_4c8b_11d1_8b70_080036b11a03;
        unsafe {
            let path = HSTRING::from(path.as_os_str());
            let item: IShellItem2 = SHCreateItemFromParsingName(&path, None).ok()?;
            let number = |pid| item.GetUInt32(&key(VIDEO, pid)).unwrap_or(0);
            let time = item.GetUInt64(&key(MEDIA, 3)).unwrap_or(0);
            let about = Self {
                seconds: (time as f64 / 1e7).round() as u32,
                size: [number(3), number(4)],
                // Viene en milésimas: 59 940 son 60.
                rate: (number(6) as f64 / 1000.).round() as u32,
                codec: codec(number(44)),
            };
            (about != Self::default()).then_some(about)
        }
    }
    /// «4K · HEVC · 60 cuadros»
    pub fn quality(&self) -> String {
        let mut parts = vec![];
        let [w, h] = self.size;
        if w > 0 && h > 0 {
            let (wide, tall) = (w.max(h), w.min(h));
            parts.push(match (wide, tall) {
                (7000.., _) => "8K".into(),
                (3800.., _) => "4K".into(),
                (_, 1400..) => "1440p".into(),
                (_, 1000..) => "1080p".into(),
                (_, 700..) => "720p".into(),
                _ => format!("{w} × {h}"),
            })
        }
        if !self.codec.is_empty() {
            parts.push(self.codec.into())
        }
        if self.rate > 0 {
            parts.push(say!("{} cuadros", "{} fps", self.rate))
        }
        parts.join(" · ")
    }
    /// «0:32», «1:02:03», o nada si no se sabe.
    pub fn length(&self) -> String {
        let s = self.seconds;
        match (s / 3600, s / 60 % 60, s % 60) {
            (0, 0, 0) => String::new(),
            (0, m, s) => format!("{m}:{s:02}"),
            (h, m, s) => format!("{h}:{m:02}:{s:02}"),
        }
    }
}
/// Nombre corriente de un formato a partir de sus cuatro letras.
fn codec(four: u32) -> &'static str {
    match four
        .to_le_bytes()
        .map(|b| b.to_ascii_lowercase())
        .as_slice()
    {
        b"h264" | b"avc1" | b"x264" => "H.264",
        b"hevc" | b"hvc1" | b"hev1" | b"h265" => "HEVC",
        b"av01" => "AV1",
        b"vp90" | b"vp09" => "VP9",
        b"vp80" => "VP8",
        b"mp4v" | b"m4s2" | b"xvid" | b"divx" => "MPEG-4",
        _ => "",
    }
}
/// Lo agregado a mano, las carpetas elegidas y las que trae Windows.
fn find(c: &Wallpapers, now: &[String]) -> Vec<String> {
    let mut out: Vec<String> = now
        .iter()
        .chain(&c.files)
        .filter(|p| image(Path::new(p)) && Path::new(p).is_file())
        .cloned()
        .collect();
    for f in &c.folders {
        walk(Path::new(f), 3, &mut out)
    }
    walk(&windows_folder(), 2, &mut out);
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.to_lowercase()));
    out
}
/// Las imágenes de una carpeta y de las que tiene adentro.
pub fn album(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    walk(dir, 3, &mut out);
    out
}
/// Una imagen entera, no más grande que `most` por lado. Inicia COM: es para un hilo propio.
pub fn open(path: &Path, most: u32) -> Option<([i32; 2], Vec<u8>)> {
    unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let p = Picture::read(path, most).ok();
        if ready {
            CoUninitialize()
        }
        p.map(|p| ([p.w as i32, p.h as i32], p.data))
    }
}
/// Esos píxeles como un JPEG. Para un hilo propio, como `open`.
pub fn jpeg([w, h]: [i32; 2], data: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let p = Picture {
            w: w as usize,
            h: h as usize,
            data: data.to_vec(),
        };
        let out = p.coded().ok();
        if ready {
            CoUninitialize()
        }
        out
    }
}
/// Una imagen entera con los mismos retoques que lleva un fondo. Para un hilo propio.
pub fn softened(path: &Path, most: u32, blur: i32, dim: i32) -> Option<([i32; 2], Vec<u8>)> {
    let ([w, h], data) = open(path, most)?;
    let (cols, rows) = (w as usize, h as usize);
    let mut p = Picture {
        w: cols,
        h: rows,
        data,
    };
    p.blur(blur);
    p.dim(dim);
    Some(([w, h], p.data))
}
/// Nombre de una copia: cambia si el archivo cambia de lugar, tamaño o fecha.
fn mark(path: &Path, extra: &str) -> Option<String> {
    let m = fs::metadata(path).ok()?;
    let date = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    let text = format!(
        "{}|{}|{}|{extra}",
        path.to_string_lossy().to_lowercase(),
        m.len(),
        date.as_nanos()
    );
    let hash = text.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    Some(format!("{hash:016x}"))
}
pub fn folder() -> PathBuf {
    crate::paths::root().join("cache/fondos")
}

/// Una miniatura de 320 × 180 y hasta cinco colores.
pub struct Shot {
    pub pixels: Vec<u8>,
    pub colors: Vec<u32>,
    /// Solo de los videos.
    pub about: Option<About>,
}
impl Shot {
    /// Rellena el recuadro sin deformar la imagen.
    fn new(data: &[u8], [w, h]: [i32; 2]) -> Self {
        let [cx, cy] = SHOT;
        let b = Canvas::new(cx, cy);
        b.clear();
        let k = (cx as f32 / w as f32).max(cy as f32 / h as f32);
        // Un píxel de más de cada lado: el borde interpolado quedaría transparente.
        let size = [w, h].map(|v| (v as f32 * k).ceil() as i32 + 2);
        let at = [(cx - size[0]) / 2, (cy - size[1]) / 2, size[0], size[1]];
        b.pixels(data, [w, h], at);
        Self::read(&b)
    }
    /// Un degradado inventado, para dibujar sin leer nada.
    pub fn sample(a: u32, b: u32, angle: f32) -> Self {
        let c = Canvas::new(SHOT[0], SHOT[1]);
        c.clear();
        c.gradient([0, 0, SHOT[0], SHOT[1]], 0, a, b, angle);
        Self::read(&c)
    }
    fn read(b: &Canvas) -> Self {
        Self {
            pixels: b.snapshot(),
            colors: draw::colors(b),
            about: None,
        }
    }
    /// Un video con sus datos. Si Windows no sabe sacarle un cuadro, los datos igual sirven.
    fn film(path: &Path, cache: &Path) -> Option<Self> {
        let about = About::read(path);
        let blank = || Self {
            pixels: vec![],
            colors: vec![],
            about: None,
        };
        let shot = Self::load(path, cache).or_else(|| about.is_some().then(blank))?;
        Some(Self { about, ..shot })
    }
    fn load(path: &Path, cache: &Path) -> Option<Self> {
        let file = cache.join(format!("{}.png", mark(path, "")?));
        if file.is_file() {
            let b = Canvas::new(SHOT[0], SHOT[1]);
            b.clear();
            if b.picture(&file.to_string_lossy(), [0, 0, SHOT[0], SHOT[1]]) {
                return Some(Self::read(&b));
            }
        }
        let (size, data) = crate::shell::thumbnail(&path.to_string_lossy(), 480).or_else(|| {
            let p = Picture::read(path, 640).ok()?;
            Some(([p.w as i32, p.h as i32], p.data))
        })?;
        let shot = Self::new(&data, size);
        let b = Canvas::new(SHOT[0], SHOT[1]);
        b.clear();
        b.pixels(&shot.pixels, SHOT, [0, 0, SHOT[0], SHOT[1]]);
        let _ = b.export(&file);
        Some(shot)
    }
}
type Found = (String, Option<Shot>);
/// Los archivos encontrados y las carpetas que no están.
type Listed = (Vec<String>, Vec<String>);
#[derive(Default)]
struct Queue {
    left: Vec<String>,
    busy: usize,
}
/// La biblioteca abierta. Al cerrar la página se suelta y con ella la memoria.
pub struct Library {
    dock: isize,
    pub files: Vec<String>,
    pub shots: HashMap<String, Option<Arc<Shot>>>,
    /// Carpetas que no se encontraron: un disco sin conectar, o borradas.
    pub gone: Vec<String>,
    /// De videos, no de imágenes.
    films: bool,
    list: Option<Receiver<Listed>>,
    queue: Arc<Mutex<Queue>>,
    send: Sender<Found>,
    done: Receiver<Found>,
}
impl Library {
    /// `now` es lo que ya está de fondo: va primero.
    pub fn open(c: &Wallpapers, now: Vec<String>, dock: isize) -> Self {
        let c = c.clone();
        Self::start(dock, false, move || (find(&c, &now), vec![]))
    }
    /// Los videos de estas carpetas.
    pub fn films(folders: Vec<String>, dock: isize) -> Self {
        Self::start(dock, true, move || {
            let gone = folders.iter().filter(|f| !Path::new(f).exists());
            (films::videos(&folders), gone.cloned().collect())
        })
    }
    fn start(dock: isize, films: bool, look: impl FnOnce() -> Listed + Send + 'static) -> Self {
        let (tx, list) = channel();
        std::thread::spawn(move || {
            let _ = fs::create_dir_all(folder());
            let _ = tx.send(look());
            events::ready(dock);
            prune(&folder(), STORED)
        });
        let (send, done) = channel();
        Self {
            dock,
            files: vec![],
            shots: HashMap::new(),
            gone: vec![],
            films,
            list: Some(list),
            queue: Default::default(),
            send,
            done,
        }
    }
    pub fn looking(&self) -> bool {
        self.list.is_some()
    }
    /// Pide solo lo que está a la vista. Lo que se dejó atrás al desplazar ya no se carga.
    pub fn want(&mut self, visible: Vec<String>) {
        let missing: Vec<_> = visible
            .iter()
            .filter(|p| !self.shots.contains_key(*p))
            .cloned()
            .rev()
            .collect();
        if self.shots.len() > KEPT {
            self.shots.retain(|k, _| visible.contains(k))
        }
        let Ok(mut q) = self.queue.lock() else { return };
        q.left = missing;
        while q.busy < q.left.len().min(2) {
            q.busy += 1;
            let (queue, send, dock) = (self.queue.clone(), self.send.clone(), self.dock);
            let load = if self.films { Shot::film } else { Shot::load };
            std::thread::spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                let cache = folder();
                loop {
                    let next = queue.lock().ok().and_then(|mut q| {
                        let next = q.left.pop();
                        if next.is_none() {
                            q.busy -= 1
                        }
                        next
                    });
                    let Some(path) = next else { break };
                    let shot = load(Path::new(&path), &cache);
                    if send.send((path, shot)).is_err() {
                        break;
                    }
                    events::ready(dock)
                }
                unsafe { CoUninitialize() }
            });
        }
    }
    /// Lo que llegó de los hilos. Devuelve si hay algo nuevo.
    pub fn settle(&mut self) -> bool {
        let mut changed = false;
        if let Some((files, gone)) = self.list.as_ref().and_then(|l| l.try_recv().ok()) {
            (self.files, self.gone) = (files, gone);
            self.list = None;
            changed = true
        }
        for (path, shot) in self.done.try_iter() {
            self.shots.insert(path, shot.map(Arc::new));
            changed = true
        }
        changed
    }
    /// El color que representa a una imagen, si ya se miró.
    pub fn color(&self, path: &str) -> Option<u32> {
        self.shots.get(path)?.as_ref()?.colors.first().copied()
    }
    /// Biblioteca inventada, para dibujar la página sin leer ninguna carpeta.
    pub fn sample(shots: Vec<(String, Shot)>) -> Self {
        let (send, done) = channel();
        Self {
            dock: 0,
            files: shots.iter().map(|s| s.0.clone()).collect(),
            shots: shots
                .into_iter()
                .map(|(k, s)| (k, Some(Arc::new(s))))
                .collect(),
            gone: vec![],
            films: false,
            list: None,
            queue: Default::default(),
            send,
            done,
        }
    }
}
/// Borra lo más viejo de una carpeta de copias.
fn prune(dir: &Path, most: usize) {
    let mut list: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| {
            f.path()
                .extension()
                .is_some_and(|e| e == "png" || e == "jpg")
        })
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    list.sort();
    let extra = list.len().saturating_sub(most);
    for (_, path) in &list[..extra] {
        let _ = fs::remove_file(path);
    }
}

/// Una imagen abierta con los decodificadores de Windows: BGRA, 4 bytes por píxel.
struct Picture {
    w: usize,
    h: usize,
    data: Vec<u8>,
}
impl Picture {
    fn factory() -> windows::core::Result<IWICImagingFactory> {
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
    }
    /// La lee derecha, según la orientación de la cámara, y no más grande que `most` por lado.
    fn read(path: &Path, most: u32) -> windows::core::Result<Self> {
        unsafe {
            let wic = Self::factory()?;
            let frame = wic
                .CreateDecoderFromFilename(
                    &HSTRING::from(path.as_os_str()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )?
                .GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            let turn = frame.GetMetadataQueryReader().ok().and_then(|q| {
                let mut v = PROPVARIANT::default();
                let name = HSTRING::from("/app1/ifd/{ushort=274}");
                q.GetMetadataByName(&name, &mut v).ok()?;
                u16::try_from(&v).ok()
            });
            let mut source: IWICBitmapSource = frame.cast()?;
            let k = (f64::from(most) / f64::from(w.max(h).max(1))).min(1.);
            let size = |v: u32| ((f64::from(v) * k).round() as u32).max(1);
            (w, h) = (size(w), size(h));
            if k < 1. {
                let small = wic.CreateBitmapScaler()?;
                small.Initialize(&source, w, h, WICBitmapInterpolationModeFant)?;
                source = small.cast()?
            }
            let plain = wic.CreateFormatConverter()?;
            plain.Initialize(
                &source,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.,
                WICBitmapPaletteTypeCustom,
            )?;
            source = plain.cast()?;
            let turn = match turn {
                Some(3) => WICBitmapTransformRotate180,
                Some(6) => WICBitmapTransformRotate90,
                Some(8) => WICBitmapTransformRotate270,
                _ => WICBitmapTransformRotate0,
            };
            if turn != WICBitmapTransformRotate0 {
                let turned = wic.CreateBitmapFlipRotator()?;
                turned.Initialize(&source, turn)?;
                turned.GetSize(&mut w, &mut h)?;
                source = turned.cast()?
            }
            let mut data = vec![0; w as usize * h as usize * 4];
            source.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
            Ok(Self {
                w: w as usize,
                h: h as usize,
                data,
            })
        }
    }
    fn write(&self, path: &Path) -> windows::core::Result<()> {
        let flat: Vec<u8> = self
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        unsafe {
            let wic = Self::factory()?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(path.as_os_str()), 0x4000_0000)?;
            let encoder = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let Some(frame) = frame else {
                return Err(windows::core::Error::empty());
            };
            frame.Initialize(None)?;
            frame.SetSize(self.w as u32, self.h as u32)?;
            let mut kind = GUID_WICPixelFormat24bppBGR;
            frame.SetPixelFormat(&mut kind)?;
            frame.WritePixels(self.h as u32, self.w as u32 * 3, &flat)?;
            frame.Commit()?;
            encoder.Commit()
        }
    }
    /// Como JPEG, en la memoria.
    fn coded(&self) -> windows::core::Result<Vec<u8>> {
        unsafe {
            let wic = Self::factory()?;
            let stream = SHCreateMemStream(None).ok_or_else(windows::core::Error::empty)?;
            let flat: Vec<u8> = (self.data.as_chunks::<4>().0.iter())
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            let encoder = wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(windows::core::Error::empty)?;
            frame.Initialize(None)?;
            frame.SetSize(self.w as u32, self.h as u32)?;
            let mut kind = GUID_WICPixelFormat24bppBGR;
            frame.SetPixelFormat(&mut kind)?;
            frame.WritePixels(self.h as u32, self.w as u32 * 3, &flat)?;
            frame.Commit()?;
            encoder.Commit()?;
            let mut size = 0;
            stream.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
            stream.Seek(0, STREAM_SEEK_SET, None)?;
            let mut out = vec![0; size as usize];
            let mut read = 0;
            stream
                .Read(out.as_mut_ptr().cast(), out.len() as u32, Some(&mut read))
                .ok()?;
            out.truncate(read as usize);
            Ok(out)
        }
    }
    /// Tres pasadas de promedio: se ve como un desenfoque gaussiano.
    fn blur(&mut self, amount: i32) {
        let radius = self.w.max(self.h) * amount as usize / 100 / 32;
        if radius == 0 {
            return;
        }
        let mut line = vec![0; self.w.max(self.h) * 4];
        for _ in 0..3 {
            for y in 0..self.h {
                self.pass(y * self.w, 1, self.w, radius, &mut line)
            }
            for x in 0..self.w {
                self.pass(x, self.w, self.h, radius, &mut line)
            }
        }
    }
    /// Promedia una fila o una columna. Los bordes se repiten hacia afuera.
    fn pass(&mut self, start: usize, step: usize, n: usize, r: usize, line: &mut [u8]) {
        let at = |i: usize| (start + i * step) * 4;
        for i in 0..n {
            line[i * 4..i * 4 + 4].copy_from_slice(&self.data[at(i)..at(i) + 4])
        }
        let wide = 2 * r + 1;
        for c in 0..4 {
            let get = |i: isize| u32::from(line[i.clamp(0, n as isize - 1) as usize * 4 + c]);
            let mut sum: u32 = (0..wide).map(|i| get(i as isize - r as isize)).sum();
            for i in 0..n {
                self.data[at(i) + c] = (sum / wide as u32) as u8;
                sum = sum + get((i + r + 1) as isize) - get(i as isize - r as isize)
            }
        }
    }
    fn dim(&mut self, amount: i32) {
        let k = 100 - amount.clamp(0, 95) as u32;
        for p in self.data.as_chunks_mut::<4>().0 {
            for c in &mut p[..3] {
                *c = (u32::from(*c) * k / 100) as u8
            }
        }
    }
}
/// Los mismos retoques sobre una miniatura, para verlos antes de aplicar.
pub fn soften(s: &Shot, blur: i32, dim: i32) -> Vec<u8> {
    let mut p = Picture {
        w: SHOT[0] as usize,
        h: SHOT[1] as usize,
        data: s.pixels.clone(),
    };
    p.blur(blur);
    p.dim(dim);
    p.data
}
/// El archivo que hay que darle a Windows: el original, o una copia si lleva retoques.
/// Pide COM iniciado en el hilo.
pub fn ready(path: &Path, blur: i32, dim: i32, cache: &Path) -> Result<PathBuf, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let kind = path.extension().unwrap_or_default().to_string_lossy();
    let plain = PLAIN.contains(&kind.to_lowercase().as_str());
    let key = mark(path, &format!("{blur}|{dim}"))
        .ok_or(say!("Ya no está «{name}»", "“{name}” is no longer there"))?;
    if blur == 0 && dim == 0 && plain {
        return Ok(path.to_owned());
    }
    let dir = cache.join("listos");
    let out = dir.join(format!("{key}.jpg"));
    if out.is_file() {
        return Ok(out);
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut p = Picture::read(path, 3840).map_err(|_| {
        say!(
            "Windows no pudo abrir «{name}»",
            "Windows couldn’t open “{name}”"
        )
    })?;
    p.blur(blur);
    p.dim(dim);
    let new = dir.join(format!("{key}.nuevo"));
    p.write(&new)
        .map_err(|e| e.message())
        .and_then(|()| fs::rename(&new, &out).map_err(|e| e.to_string()))
        .map_err(|e| {
            say!(
                "No se pudo guardar la copia: {e}",
                "Couldn’t save the copy: {e}"
            )
        })?;
    prune(&dir, 24);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moments_cross_midnight() {
        let at = |at: &str| Moment {
            at: at.into(),
            file: at.into(),
        };
        let mut w = Wallpapers {
            times: vec![at("20:00"), at("07:30"), at("13:00")],
            ..Default::default()
        };
        let due =
            |w: &Wallpapers, t: &str| w.due(ambient::minutes(t).unwrap()).map(|m| m.file.clone());
        for (now, file) in [
            ("00:00", "20:00"),
            ("07:29", "20:00"),
            ("07:30", "07:30"),
            ("12:59", "07:30"),
            ("19:59", "13:00"),
            ("23:59", "20:00"),
        ] {
            assert_eq!(due(&w, now).as_deref(), Some(file), "{now}");
        }
        assert!(w.valid());
        w.times.extend([at("21:00"), at("22:00")]);
        assert!(!w.valid());
        w.times = vec![at("25:00")];
        assert!(!w.valid() && due(&Wallpapers::default(), "10:00").is_none());
    }
    #[test]
    fn about_a_video() {
        let a = |size, rate, codec, seconds| About {
            seconds,
            size,
            rate,
            codec,
        };
        let big = a([4096, 2304], 60, "HEVC", 32);
        assert_eq!(
            (big.quality().as_str(), big.length().as_str()),
            ("4K · HEVC · 60 cuadros", "0:32")
        );
        // Uno vertical se cuenta por su lado corto.
        assert_eq!(
            a([1080, 1920], 30, "", 3723).quality(),
            "1080p · 30 cuadros"
        );
        assert_eq!(a([1080, 1920], 30, "", 3723).length(), "1:02:03");
        assert_eq!(a([500, 300], 0, "", 0).quality(), "500 × 300");
        assert_eq!(About::default().quality() + &About::default().length(), "");
        assert_eq!(codec(u32::from_le_bytes(*b"HEVC")), "HEVC");
        assert_eq!(codec(u32::from_le_bytes(*b"avc1")), "H.264");
        assert_eq!(codec(0), "");
    }
    /// Una imagen de prueba, mitad roja y mitad azul.
    fn sample(path: &Path, [w, h]: [i32; 2]) {
        let b = Canvas::new(w, h);
        b.rect(0, 0, w, h, 0, 0xffd03020);
        b.rect(w / 2, 0, w - w / 2, h, 0, 0xff2040c0);
        b.export(path).unwrap()
    }
    #[test]
    fn shots_and_copies() {
        draw::init();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let dir = std::env::temp_dir().join(format!("veil-fondos-{}", std::process::id()));
        fs::create_dir_all(dir.join("fotos/viaje")).unwrap();
        let photo = dir.join("fotos").join("viaje").join("uno.png");
        sample(&photo, [800, 600]);
        fs::write(dir.join("fotos/nota.txt"), "x").unwrap();
        fs::write(dir.join("fotos/a.mp4"), "x").unwrap();
        // Un video roto no trae ni imagen ni datos, y no se cae nada.
        assert!(Shot::film(&dir.join("fotos/a.mp4"), &dir).is_none());
        let mut list = vec![];
        walk(&dir.join("fotos"), 3, &mut list);
        assert_eq!(list, [photo.to_string_lossy()]);

        let cache = dir.join("cache");
        fs::create_dir(&cache).unwrap();
        let first = Shot::load(&photo, &cache).unwrap();
        assert_eq!(first.pixels.len(), 320 * 180 * 4);
        assert!((2..=5).contains(&first.colors.len()), "{:x?}", first.colors);
        let at = |s: &Shot, x: usize| s.pixels[(90 * 320 + x) * 4 + 2];
        assert!(at(&first, 10) > 180 && at(&first, 310) < 60);
        // La segunda vez sale de la copia, aunque el original ya no se pueda abrir.
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
        let again = Shot::load(&photo, &cache).unwrap();
        assert!(at(&again, 10).abs_diff(at(&first, 10)) < 3);
        let old = mark(&photo, "");
        sample(&photo, [640, 600]);
        assert_ne!(mark(&photo, ""), old);
        assert!(Shot::load(&dir.join("no.png"), &cache).is_none());

        // Sin retoques se usa el original; con ellos, una copia.
        let bytes = fs::read(&photo).unwrap();
        assert_eq!(ready(&photo, 0, 0, &cache).unwrap(), photo);
        let soft = ready(&photo, 60, 50, &cache).unwrap();
        assert!(soft.starts_with(&cache) && fs::read(&photo).unwrap() == bytes);
        let p = Picture::read(&soft, 4000).unwrap();
        assert_eq!((p.w, p.h), (640, 600));
        let red = |x: usize| p.data[(300 * p.w + x) * 4 + 2];
        // La mitad de brillo y una transición suave en el medio.
        assert!((90..120).contains(&red(20)), "{}", red(20));
        assert!(red(20) > red(310) && red(310) > red(330) && red(330) > red(620));
        assert!(ready(&dir.join("no.png"), 0, 0, &cache).is_err());
        fs::write(dir.join("rota.webp"), "nada").unwrap();
        assert!(ready(&dir.join("rota.webp"), 0, 0, &cache).is_err());

        for i in 0..5 {
            fs::write(cache.join(format!("{i}.jpg")), "").unwrap()
        }
        prune(&cache, 2);
        let files = fs::read_dir(&cache).unwrap().flatten();
        assert_eq!(files.filter(|f| f.path().is_file()).count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }
}
