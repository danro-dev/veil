use crate::{
    mind::mark::Face,
    shell::{self, wide},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    mem::size_of,
    ptr::*,
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus::*},
    System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS},
    UI::WindowsAndMessaging::*,
};

mod ink;
pub use crate::plates::IconLook;
pub use ink::{Fill, Track};

mod letters;
pub use letters::Ink;
const PARGB: i32 = 0xe200b;
/// El mismo texto con todas las cifras iguales, para reservar siempre el mismo ancho.
pub fn steady(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect()
}
pub fn init() {
    unsafe {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        assert_eq!(GdiplusStartup(&mut token, &input, null_mut()), 0);
    }
}
fn info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    }
}
/// Deja anotado un lienzo que no salió, una vez por lugar.
fn odd(what: std::fmt::Arguments, from: &std::panic::Location) {
    thread_local! {static TOLD: RefCell<Vec<(u32, u32)>> = const { RefCell::new(vec![]) };}
    let spot = (from.line(), from.column());
    let new = TOLD.with_borrow_mut(|t| {
        !t.contains(&spot) && t.len() < 50 && {
            t.push(spot);
            true
        }
    });
    if new {
        crate::recovery::note(&what.to_string(), from)
    }
}
/// Centra lo que se ve, no el lienzo: muchos `.ico` traen márgenes desparejos.
fn centered(data: &[u8], w: usize, h: usize) -> Option<(usize, Vec<u8>)> {
    let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if data[(y * w + x) * 4 + 3] > 24 {
                l = l.min(x);
                r = r.max(x + 1);
                t = t.min(y);
                b = b.max(y + 1);
            }
        }
    }
    if r <= l || b <= t {
        return None;
    }
    // Ampliar como máximo un 20 % para no convertir un punto en un icono enorme.
    let side = (r - l).max(b - t).max(w.max(h) * 5 / 6);
    let mut out = vec![0; side * side * 4];
    let (dx, dy) = ((side - (r - l)) / 2, (side - (b - t)) / 2);
    for y in t..b {
        let from = (y * w + l) * 4;
        let to = ((y - t + dy) * side + dx) * 4;
        let len = (r - l) * 4;
        out[to..to + len].copy_from_slice(&data[from..from + len]);
    }
    Some((side, out))
}
struct Icon {
    image: *mut GpBitmap,
    _pixels: Vec<u8>,
    /// Copias ya reducidas. Reducir con calidad es lo más caro de cada cuadro.
    ready: Vec<(i32, *mut GpBitmap)>,
    last: i32,
}
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.image.cast());
            for (_, image) in &self.ready {
                GdipDisposeImage(image.cast());
            }
        }
    }
}
impl Icon {
    /// Copia al tamaño exacto. Se crea al repetirse un tamaño: los de paso no la merecen.
    fn sized(&mut self, s: i32) -> Option<*mut GpBitmap> {
        if let Some((_, image)) = self.ready.iter().find(|(size, _)| *size == s) {
            return Some(*image);
        }
        if std::mem::replace(&mut self.last, s) != s {
            return None;
        }
        unsafe {
            let (mut image, mut g) = (null_mut(), null_mut());
            if GdipCreateBitmapFromScan0(s, s, 0, PARGB, null(), &mut image) != 0 {
                return None;
            }
            if GdipGetImageGraphicsContext(image.cast(), &mut g) != 0 {
                GdipDisposeImage(image.cast());
                return None;
            }
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            GdipDrawImageRectI(g, self.image.cast(), 0, 0, s, s);
            GdipDeleteGraphics(g);
            if self.ready.len() == 3 {
                GdipDisposeImage(self.ready.remove(0).1.cast());
            }
            self.ready.push((s, image));
            Some(image)
        }
    }
    /// El de Windows o el propio, con el estilo del dock ya aplicado.
    fn load(path: &str, look: &IconLook) -> Option<Self> {
        let own = look.own.get(path).and_then(|file| {
            let file = crate::icons::folder().join(file);
            let b = Canvas::new(192, 192);
            b.clear();
            b.picture(&file.to_string_lossy(), [0, 0, 192, 192])
                .then(|| (192, 192, b.data()))
        });
        // Sin el archivo vuelve el de Windows.
        let mine = own.is_some();
        let (w, h, data) = look.wear(path, own.or_else(|| Self::windows(path)), mine)?;
        Self::new(w, h, data)
    }
    fn new(w: i32, h: i32, data: Vec<u8>) -> Option<Self> {
        let mut image = null_mut();
        let made = unsafe {
            GdipCreateBitmapFromScan0(w, h, 4 * w, PARGB, data.as_ptr(), &mut image) == 0
        };
        made.then_some(Self {
            image,
            _pixels: data,
            ready: Vec::new(),
            last: 0,
        })
    }
    fn windows(path: &str) -> Option<(i32, i32, Vec<u8>)> {
        if path.starts_with(crate::plates::SAMPLE) || path.starts_with(crate::plates::GLYPH) {
            return None;
        }
        let ([w, h], data) = read_bitmap(shell::bitmap(path)?)?;
        Some(match centered(&data, w as usize, h as usize) {
            Some((side, pixels)) => (side as i32, side as i32, pixels),
            None => (w, h, data),
        })
    }
}
/// Píxeles de un mapa de bits de Windows. Se queda con él y lo borra.
pub fn read_bitmap(h: *mut std::ffi::c_void) -> Option<([i32; 2], Vec<u8>)> {
    unsafe {
        let mut b = BITMAP::default();
        GetObjectW(
            h,
            size_of::<BITMAP>() as i32,
            (&mut b as *mut BITMAP).cast(),
        );
        let (w, hgt) = (b.bmWidth, b.bmHeight);
        if !(1..=1024).contains(&w) || !(1..=1024).contains(&hgt) {
            DeleteObject(h);
            return None;
        }
        let mut data = vec![0u8; (w * hgt * 4) as usize];
        let dc = GetDC(null_mut());
        let ok = GetDIBits(
            dc,
            h,
            0,
            hgt as u32,
            data.as_mut_ptr().cast(),
            &mut info(w, hgt),
            DIB_RGB_COLORS,
        );
        ReleaseDC(null_mut(), dc);
        DeleteObject(h);
        (ok != 0).then_some(([w, hgt], data))
    }
}
/// Deja una imagen en un solo color. Lo claro queda más lleno, o al revés con tinta oscura.
pub fn ink(data: &mut [u8], color: u32) {
    let [_, r, g, b] = color.to_be_bytes();
    let bright = |[b, g, r]: [f32; 3]| 0.299 * r + 0.587 * g + 0.114 * b;
    let light = bright([b, g, r].map(f32::from)) > 127.;
    for p in data.as_chunks_mut::<4>().0 {
        let a = f32::from(p[3]);
        if a == 0. {
            continue;
        }
        let v = bright([p[0], p[1], p[2]].map(|c| f32::from(c) / a)).min(1.);
        let v = if light { v } else { 1. - v };
        let a = a * (0.28 + 0.72 * v) / 255.;
        for (to, from) in p.iter_mut().zip([b, g, r, 255]) {
            *to = (f32::from(from) * a).round() as u8
        }
    }
}
/// Separa el estilo de la ruta en las muestras.
const STYLED: char = '\u{1}';
/// La clave de un icono con un estilo que no es el de todos.
pub fn styled(style: &str, path: &str) -> String {
    format!("{style}{STYLED}{path}")
}
const ICONS: usize = 600;
struct Held {
    icon: Option<Icon>,
    used: u64,
    /// Se está leyendo en el otro hilo.
    waiting: bool,
    /// Con qué aspecto se leyó o se pidió. Con uno viejo se sigue viendo hasta que llegue el nuevo.
    turn: u64,
}
type Pixels = Option<(i32, i32, Vec<u8>)>;
type Asked = (String, u64, IconLook);
type Done = (String, u64, Pixels);
struct Worker {
    ask: Sender<Asked>,
    done: Receiver<Done>,
}
/// Windows da los iconos a hilos preparados para eso.
fn ready_to_read() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
    }
}
fn read((path, turn, look): Asked) -> Done {
    let file = path.split_once(STYLED).map_or(path.as_str(), |v| v.1);
    let pixels = look.wear(file, Icon::windows(file), false);
    (path, turn, pixels)
}
/// Iconos ya leídos. Al llenarse se descarta el que hace más que no se usa.
#[derive(Default)]
pub struct Cache {
    icons: HashMap<String, Held>,
    look: IconLook,
    turn: u64,
    /// Lo mismo sin recortar, para las muestras que piden otro estilo.
    every: IconLook,
    every_turn: u64,
    uses: u64,
    /// Con un hilo que lee, dibujar no espera a ningún icono.
    worker: Option<Worker>,
    /// Lo que se fue pidiendo y todavía no lee nadie.
    held: Option<(Receiver<Asked>, Sender<Done>)>,
}
impl Cache {
    /// Con otro estilo u otros archivos se vuelve a leer todo. Los colores del tema solo cuentan
    /// para el estilo que los usa: con los iconos originales no cambia nada.
    pub fn dress(&mut self, mut look: IconLook) {
        if self.every != look {
            self.every_turn += 1;
            self.every = look.clone()
        }
        look.trim();
        if self.look != look {
            self.turn += 1;
            self.look = look
        }
    }
    fn turn(&self, key: &str) -> u64 {
        if key.contains(STYLED) {
            self.every_turn
        } else {
            self.turn
        }
    }
    /// Una ruta puede pedir otro estilo que el de todos: así se muestran juntos. Ver `styled`.
    fn asked(&self, key: &str) -> (IconLook, String) {
        match key.split_once(STYLED) {
            Some((style, path)) => {
                let mut look = self.every.just(path);
                look.style = style.into();
                (look, path.into())
            }
            None => (self.look.just(key), key.into()),
        }
    }
    /// Junta los pedidos sin leer ninguno, hasta `lazy`. Así el primer dibujo los pide a todos.
    pub fn hold(&mut self) {
        let (ask, asks) = channel();
        let (reply, done) = channel();
        self.worker = Some(Worker { ask, done });
        self.held = Some((asks, reply))
    }
    /// Lee desde ahora en otro hilo. Los iconos llegan con un aviso `RESULT`. Los que ya se habían
    /// juntado se leen de a cuatro: uno por vez, el dock tardaba más de un segundo en aparecer.
    pub fn lazy(&mut self, dock: isize) {
        if self.held.is_none() {
            self.hold()
        }
        let Some((asks, reply)) = self.held.take() else {
            return;
        };
        let first: Vec<_> = asks.try_iter().collect();
        let hands = first.len().min(4);
        let first = Arc::new(Mutex::new(first.into_iter()));
        for _ in 0..hands {
            let (first, reply) = (first.clone(), reply.clone());
            std::thread::spawn(move || {
                ready_to_read();
                loop {
                    let next = first.lock().ok().and_then(|mut l| l.next());
                    let Some(one) = next else { break };
                    if reply.send(read(one)).is_err() {
                        break;
                    }
                    crate::events::ready(dock)
                }
            });
        }
        std::thread::spawn(move || {
            ready_to_read();
            let (mut queue, mut told) = (vec![], Instant::now());
            loop {
                // Lo último que se pidió es lo que está a la vista: va primero.
                let mut new: Vec<_> = asks.try_iter().collect();
                if queue.is_empty() && new.is_empty() {
                    match asks.recv() {
                        std::result::Result::Ok(one) => new.push(one),
                        Err(_) => break,
                    }
                }
                queue.extend(new.into_iter().rev());
                let Some(one) = queue.pop() else {
                    continue;
                };
                if reply.send(read(one)).is_err() {
                    break;
                }
                if queue.is_empty() || told.elapsed().as_millis() > 40 {
                    told = Instant::now();
                    crate::events::ready(dock)
                }
            }
        });
    }
    /// Recibe los que terminaron. Devuelve si hay algo nuevo para dibujar.
    pub fn settle(&mut self) -> bool {
        let Some(worker) = &self.worker else {
            return false;
        };
        let mut new = false;
        for (path, turn, pixels) in worker.done.try_iter() {
            let held = self.icons.get_mut(&path);
            if let Some(held) = held.filter(|h| h.waiting && h.turn == turn) {
                held.icon = pixels.and_then(|(w, h, data)| Icon::new(w, h, data));
                held.waiting = false;
                new = true
            }
        }
        new
    }
    /// Espera a los que se están leyendo, pero no más que `most`.
    pub fn wait(&mut self, most: Duration) {
        let start = Instant::now();
        loop {
            self.settle();
            if start.elapsed() >= most || !self.icons.values().any(|h| h.waiting) {
                break;
            }
            std::thread::sleep(Duration::from_millis(4))
        }
    }
    /// El icono de esta ruta cambió: se vuelve a leer cuando haga falta.
    pub fn forget(&mut self, path: &str) {
        if let Some(held) = self.icons.get_mut(path) {
            held.turn = u64::MAX
        }
    }
    /// Lo lee ahora mismo si hace falta.
    pub fn loaded(&mut self, path: &str) -> bool {
        let worker = self.worker.take();
        if self.icons.get(path).is_some_and(|h| h.waiting) {
            self.icons.remove(path);
        }
        let ready = self.get(path).is_some();
        self.worker = worker;
        ready
    }
    fn waiting(&self, path: &str) -> bool {
        self.icons.get(path).is_some_and(|h| h.waiting)
    }
    fn get(&mut self, path: &str) -> Option<&mut Icon> {
        self.uses += 1;
        let turn = self.turn(path);
        if self.icons.get(path).is_none_or(|h| h.turn != turn) {
            if self.icons.len() >= ICONS && !self.icons.contains_key(path) {
                let oldest = self.icons.iter().min_by_key(|v| v.1.used);
                if let Some(old) = oldest.map(|v| v.0.clone()) {
                    self.icons.remove(&old);
                }
            }
            let (look, file) = self.asked(path);
            let own = self.look.own.get(&file).cloned();
            let worker = self.worker.as_ref().filter(|_| own.is_none());
            let waiting =
                worker.is_some_and(|w| w.ask.send((path.into(), turn, look.clone())).is_ok());
            let icon = if waiting {
                self.icons.remove(path).and_then(|h| h.icon)
            } else {
                let own = own.map(|name| (file.clone(), name));
                let look = IconLook {
                    own: own.into_iter().collect(),
                    ..look
                };
                Icon::load(&file, &look)
            };
            let used = self.uses;
            let held = Held {
                icon,
                used,
                waiting,
                turn,
            };
            self.icons.insert(path.into(), held);
        }
        let held = self.icons.get_mut(path)?;
        held.used = self.uses;
        held.icon.as_mut()
    }
}
#[test]
fn old_icons_leave_first() {
    let mut cache = Cache::default();
    let path = |i: usize| format!("veil:{i}");
    for i in 0..ICONS {
        cache.get(&path(i));
    }
    // El primero se sigue usando: se va el segundo.
    cache.get(&path(0));
    cache.get(&path(ICONS));
    assert_eq!(cache.icons.len(), ICONS);
    assert!(cache.icons.contains_key(&path(0)) && !cache.icons.contains_key(&path(1)));
}
#[test]
fn the_first_ones_come_together() {
    let mut cache = Cache::default();
    let own = |name: &str| {
        format!(
            r"{}\System32\{name}.exe",
            std::env::var("SystemRoot").unwrap()
        )
    };
    let paths = ["cmd", "notepad", "charmap", "mspaint", "write", "control"].map(own);
    cache.hold();
    for p in &paths {
        assert!(cache.get(p).is_none() && cache.waiting(p))
    }
    // Sin nadie que lea se espera lo que se dijo y nada más.
    let start = Instant::now();
    cache.wait(Duration::from_millis(30));
    assert!(start.elapsed() < Duration::from_secs(5) && cache.waiting(&paths[0]));
    cache.lazy(0);
    cache.wait(Duration::from_secs(20));
    assert!(paths.iter().all(|p| !cache.waiting(p)));
    assert!(cache.get(&paths[0]).is_some());
    // Y los de después siguen llegando.
    let later = own("taskmgr");
    assert!(cache.get(&later).is_none());
    cache.wait(Duration::from_secs(20));
    assert!(!cache.waiting(&later));
}
#[test]
fn icons_arrive_later() {
    let mut cache = Cache::default();
    cache.lazy(0);
    let path = std::env::var("ComSpec").unwrap();
    assert!(cache.get(&path).is_none() && cache.waiting(&path));
    let start = Instant::now();
    while !cache.settle() {
        assert!(start.elapsed().as_secs() < 20);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(cache.get(&path).is_some() && !cache.waiting(&path));
    // Otro color de tema no toca los iconos originales.
    let look = |style: &str, ink| IconLook {
        style: style.into(),
        ink,
        plate: ink,
        ..Default::default()
    };
    cache.dress(look("", 0xff10_2030));
    let first = cache.turn;
    cache.dress(look("", 0xffff_ffff));
    assert!(cache.turn == first);
    // Con un estilo teñido se ve el anterior hasta que llega el nuevo.
    for ink in [0xff10_2030, 0xffff_ffff] {
        cache.dress(look("mono", ink));
        assert!(cache.get(&path).is_some() && cache.waiting(&path));
        let start = Instant::now();
        while !cache.settle() {
            assert!(start.elapsed().as_secs() < 20);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let pixels = &cache.get(&path).unwrap()._pixels;
        let full = pixels.as_chunks::<4>().0.iter().find(|p| p[3] == 255);
        assert_eq!(u32::from_le_bytes(*full.unwrap()), ink);
    }
    // Un estilo distinto solo para una muestra: es otra clave y no toca la de siempre.
    let (turn, sample) = (cache.turn, styled("original", &path));
    assert!(cache.get(&sample).is_none() && cache.waiting(&sample));
    let start = Instant::now();
    while !cache.settle() {
        assert!(start.elapsed().as_secs() < 20);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let size = |cache: &mut Cache, key: &str| cache.get(key).unwrap()._pixels.clone();
    assert!(size(&mut cache, &sample) != size(&mut cache, &path) && cache.turn == turn);
}
/// La letra del código, si el equipo la tiene. Se crea una vez y dura lo que el programa.
fn mono() -> Option<*mut GpFontFamily> {
    thread_local! {
        static MONO: *mut GpFontFamily = unsafe {
            let mut out = null_mut();
            GdipCreateFontFamilyFromName(wide("Consolas").as_ptr(), null_mut(), &mut out);
            out
        }
    }
    MONO.with(|f| (!f.is_null()).then_some(*f))
}
/// Desde arriba de la letra hasta donde se apoya, en proporción a su tamaño.
fn rise(family: *mut GpFontFamily) -> f32 {
    let (mut up, mut em) = (0, 0);
    unsafe {
        GdipGetCellAscent(family, 0, &mut up);
        GdipGetEmHeight(family, 0, &mut em);
    }
    up as f32 / em.max(1) as f32
}
/// Un pedazo de un lienzo.
pub struct Patch {
    pub area: [i32; 4],
    data: Vec<u8>,
}
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    dc: HDC,
    old: HGDIOBJ,
    dib: HBITMAP,
    bits: *mut u8,
    image: *mut GpBitmap,
    g: *mut GpGraphics,
    family: Cell<*mut GpFontFamily>,
    /// Letra pedida la última vez, para renovarla si cambió.
    letter: Cell<u32>,
    symbols: *mut GpFontFamily,
    factor: Cell<f32>,
    /// Lo escrito desde la última vez que se borró, si hay un lector de pantalla. Un texto vacío
    /// es el lugar de un control.
    words: RefCell<Option<Vec<Word>>>,
    /// Los píxeles, cuando Windows no tuvo con qué guardarlos.
    _spare: Vec<u8>,
}
pub type Word = ([i32; 4], String);
thread_local! {
    /// Arriba y alto en píxeles de una cifra, por tamaño efectivo y grosor.
    static DIGITS: RefCell<HashMap<(i32, bool), (i32, i32)>> = RefCell::default();
    /// Letra de toda la aplicación y cuántas veces cambió.
    static FONT: RefCell<(String, u32)> = const { RefCell::new((String::new(), 1)) };
}
/// Elige la letra. Cada lienzo la toma la próxima vez que se limpia.
pub fn font(name: &str) {
    FONT.with_borrow_mut(|f| {
        if f.0 != name {
            *f = (name.into(), f.1 + 1);
            DIGITS.with_borrow_mut(HashMap::clear)
        }
    })
}
/// La letra elegida o, si no está instalada, la de Windows.
unsafe fn family() -> *mut GpFontFamily {
    let mut out = null_mut();
    let own = FONT.with_borrow(|f| f.0.clone());
    if own.is_empty()
        || GdipCreateFontFamilyFromName(wide(&own).as_ptr(), null_mut(), &mut out) != 0
    {
        GdipCreateFontFamilyFromName(wide("Segoe UI").as_ptr(), null_mut(), &mut out);
    }
    out
}
/// Un paisaje inventado, para mostrar algo encima sin leer el fondo de nadie.
pub fn sample_photo([w, h]: [i32; 2]) -> Vec<u8> {
    let b = Canvas::new(w, h);
    b.gradient([0, 0, w, h], 0, 0xff1b_2a49, 0xffd9_8a5b, 90.);
    b.rect(w * 7 / 10, h / 4, h / 5, h / 5, h / 10, 0xffff_e0a8);
    for (i, color) in [0xff3a_4468, 0xff27_3150, 0xff16_1d34]
        .into_iter()
        .enumerate()
    {
        let (top, step) = (h * (6 + i as i32) / 10, w / (3 + i as i32));
        for x in 0..5 + i as i32 {
            b.rect(
                x * step - step / 2,
                top,
                step * 3 / 2,
                h,
                step * 2 / 3,
                color,
            )
        }
    }
    b.snapshot()
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteFontFamily(self.family.get());
            if !self.symbols.is_null() {
                GdipDeleteFontFamily(self.symbols);
            }
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.image.cast());
            if !self.dib.is_null() {
                SelectObject(self.dc, self.old);
                DeleteObject(self.dib);
            }
            DeleteDC(self.dc);
        }
    }
}
impl Canvas {
    /// Un lienzo nunca se lleva a VEIL por delante: con una medida vacía queda de un píxel y, si
    /// Windows no tiene con qué hacerlo, se dibuja en memoria propia aunque no se pueda mostrar.
    #[track_caller]
    pub fn new(w: i32, h: i32) -> Self {
        let from = std::panic::Location::caller();
        // En una prueba es un error de quien lo pidió, y así se ve cuál.
        debug_assert!(w > 0 && h > 0, "lienzo de {w}×{h} pedido en {from}");
        if w <= 0 || h <= 0 {
            odd(format_args!("lienzo de {w}×{h}"), from)
        }
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut data = null_mut();
            let dib = CreateDIBSection(dc, &info(w, h), DIB_RGB_COLORS, &mut data, null_mut(), 0);
            let (mut old, mut spare) = (null_mut(), vec![]);
            let bits = if dib.is_null() || data.is_null() {
                let held = GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
                odd(
                    format_args!("sin lienzo de {w}×{h}, con {held} objetos"),
                    from,
                );
                spare = vec![0u8; w as usize * h as usize * 4];
                spare.as_mut_ptr()
            } else {
                old = SelectObject(dc, dib);
                data.cast::<u8>()
            };
            let mut image = null_mut();
            let mut g = null_mut();
            if GdipCreateBitmapFromScan0(w, h, w * 4, PARGB, bits, &mut image) != 0 {
                odd(format_args!("sin imagen de {w}×{h}"), from)
            }
            GdipGetImageGraphicsContext(image.cast(), &mut g);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            let mut symbols = null_mut();
            if GdipCreateFontFamilyFromName(
                wide("Segoe Fluent Icons").as_ptr(),
                null_mut(),
                &mut symbols,
            ) != 0
            {
                GdipCreateFontFamilyFromName(
                    wide("Segoe MDL2 Assets").as_ptr(),
                    null_mut(),
                    &mut symbols,
                );
            }
            Self {
                w,
                h,
                dc,
                old,
                dib,
                bits,
                image,
                g,
                family: Cell::new(family()),
                letter: Cell::new(FONT.with_borrow(|f| f.1)),
                symbols,
                factor: Cell::new(1.),
                words: RefCell::new(None),
                _spare: spare,
            }
        }
    }
    /// Límites de lo pintado: izquierda, arriba, derecha y abajo, en píxeles.
    fn ink(&self, threshold: u8) -> [i32; 4] {
        let data = unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize)
        };
        let mut r = [self.w, self.h, 0, 0];
        for y in 0..self.h {
            for x in 0..self.w {
                if data[((y * self.w + x) * 4 + 3) as usize] > threshold {
                    r = [r[0].min(x), r[1].min(y), r[2].max(x + 1), r[3].max(y + 1)];
                }
            }
        }
        r
    }
    /// La caja de la fuente redondea distinto en cada tamaño: medir una cifra una sola vez.
    fn digit(size: f32, bold: bool) -> (i32, i32) {
        let key = ((size * 64.).round() as i32, bold);
        if let Some(v) = DIGITS.with_borrow(|m| m.get(&key).copied()) {
            return v;
        }
        let side = (size * 3.) as i32 + 8;
        let b = Canvas::new(side, side);
        unsafe {
            b.string(
                "0",
                [0., 0., side as f32, side as f32],
                size,
                !0,
                bold,
                Some(false),
            )
        };
        let [_, top, _, bottom] = b.ink(40);
        let v = (top, (bottom - top).max(0));
        DIGITS.with_borrow_mut(|m| m.insert(key, v));
        v
    }
    pub fn clear(&self) {
        let letter = FONT.with_borrow(|f| f.1);
        unsafe {
            if self.letter.replace(letter) != letter {
                GdipDeleteFontFamily(self.family.replace(family()));
            }
            GdipGraphicsClear(self.g, 0);
        }
        self.words.replace(crate::uia::live().then(Vec::new));
    }
    /// Lo que se escribió ahí, para quien usa un lector de pantalla.
    pub fn told(&self, area: [i32; 4], text: &str) {
        if let Some(words) = &mut *self.words.borrow_mut() {
            words.push((area, text.into()))
        }
    }
    /// Acá va un control.
    pub fn stop(&self) {
        self.told([0; 4], "")
    }
    pub fn words(&self) -> Vec<Word> {
        self.words.borrow().clone().unwrap_or_default()
    }
    pub fn clip(&self, [x, y, w, h]: [i32; 4]) {
        unsafe {
            GdipSetClipRectI(self.g, x, y, w, h, CombineModeReplace);
        }
    }
    pub fn unclip(&self) {
        unsafe {
            GdipResetClip(self.g);
        }
    }
    pub fn zoom(&self) -> f32 {
        self.factor.get()
    }
    pub fn scale(&self, factor: f32) {
        unsafe {
            self.factor.set(factor);
            GdipResetWorldTransform(self.g);
            GdipScaleWorldTransform(self.g, factor, factor, 0);
        }
    }
    /// Dibuja con el origen corrido.
    pub fn moved(&self, [x, y]: [i32; 2], f: impl FnOnce()) {
        unsafe {
            GdipTranslateWorldTransform(self.g, x as f32, y as f32, MatrixOrderPrepend);
        }
        f();
        self.scale(self.factor.get())
    }
    unsafe fn fill(&self, p: *mut GpPath, col: u32) {
        let mut brush = null_mut();
        GdipCreateSolidFill(col, &mut brush);
        GdipFillPath(self.g, brush.cast(), p);
        GdipDeleteBrush(brush.cast());
    }
    /// Una forma de `brand` en un cuadrado.
    pub fn curves(&self, s: &crate::brand::Shape, [x, y, side]: [i32; 3], color: u32) {
        let k = side as f32 / 100.;
        let at = |px: f32, py: f32| (x as f32 + px * k, y as f32 + py * k);
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(0, &mut p);
            let mut from = at(s.0[0], s.0[1]);
            for c in s.1 {
                let (a, b, to) = (at(c[0], c[1]), at(c[2], c[3]), at(c[4], c[5]));
                GdipAddPathBezier(p, from.0, from.1, a.0, a.1, b.0, b.1, to.0, to.1);
                from = to
            }
            GdipClosePathFigure(p);
            self.fill(p, color);
            GdipDeletePath(p);
        }
    }
    /// Un PNG en un cuadrado, reducido una sola vez para cada tamaño.
    pub fn stamp(&self, png: &'static [u8], [x, y, side]: [i32; 3]) -> bool {
        thread_local! {static STAMPS:RefCell<HashMap<(usize,i32),Image>>=RefCell::default();}
        let real = (side as f32 * self.factor.get()).round() as i32;
        STAMPS.with_borrow_mut(|cache| {
            if cache.len() >= 8 {
                cache.clear()
            }
            let key = (png.as_ptr() as usize, real);
            if let std::collections::hash_map::Entry::Vacant(e) = cache.entry(key) {
                let image = decode(png, real).and_then(|(p, _)| Image::new(&p, real, real));
                let Some(image) = image else { return false };
                e.insert(image);
            }
            self.image(&cache[&key], [x, y, side, side], 0);
            true
        })
    }
    unsafe fn line(&self, p: *mut GpPath, width: f32, col: u32) {
        let mut pen = null_mut();
        // En unidades del lienzo: acompaña a la escala igual que el trazado.
        GdipCreatePen1(col, width, UnitWorld, &mut pen);
        GdipDrawPath(self.g, pen, p);
        GdipDeletePen(pen);
    }
    /// Grosor que ocupa píxeles enteros con la escala de este lienzo. Menos de uno queda tenue.
    fn crisp(&self, width: f32) -> f32 {
        let (f, w) = (self.factor.get(), width * self.factor.get());
        if w > 1. {
            w.round() / f
        } else {
            width
        }
    }
    /// Filo de luz que se apaga hacia abajo.
    fn shine(&self, [x, y, w, h]: [i32; 4], r: i32, width: f32) {
        if w < 4 || h < 4 {
            return;
        }
        let steps = 6;
        let tall = (h / 2).clamp(1, r.max(12) * 2);
        for i in 0..steps {
            let top = y + tall * i / steps;
            let next = y + tall * (i + 1) / steps;
            let mut state = 0;
            unsafe {
                GdipSaveGraphics(self.g, &mut state);
                GdipSetClipRectI(self.g, x, top, w, next - top, CombineModeIntersect);
            }
            let fade = 1. - i as f32 / steps as f32;
            self.stroke(
                [x, y, w, h],
                r,
                width,
                ((90. * fade) as u32) << 24 | 0xffffff,
            );
            unsafe {
                GdipRestoreGraphics(self.g, state);
            }
        }
    }
    /// Deja transparente una silueta redondeada.
    pub fn hollow(&self, [x, y, w, h]: [i32; 4], r: i32) {
        unsafe {
            GdipSetCompositingMode(self.g, CompositingModeSourceCopy);
        }
        self.rect(x, y, w, h, r, 0);
        unsafe {
            GdipSetCompositingMode(self.g, CompositingModeSourceOver);
        }
    }
    #[cfg(any(test, debug_assertions))]
    pub fn pixel(&self, x: i32, y: i32) -> u32 {
        unsafe {
            let mut c = 0;
            GdipFlush(self.g, 1);
            GdipBitmapGetPixel(self.image, x, y, &mut c);
            c
        }
    }
    /// Copia de lo dibujado, para fundirla con lo que venga después.
    pub fn snapshot(&self) -> Vec<u8> {
        unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize).to_vec()
        }
    }
    /// Copia un pedazo, en píxeles, para volver a ponerlo como estaba.
    pub fn grab(&self, [x, y, w, h]: [i32; 4]) -> Patch {
        let (l, t) = (x.clamp(0, self.w), y.clamp(0, self.h));
        let (r, d) = ((x + w).clamp(l, self.w), (y + h).clamp(t, self.h));
        let mut data = Vec::with_capacity(((r - l) * (d - t) * 4) as usize);
        let all = unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize)
        };
        for row in t..d {
            let from = ((row * self.w + l) * 4) as usize;
            data.extend_from_slice(&all[from..from + ((r - l) * 4) as usize])
        }
        Patch {
            area: [l, t, r - l, d - t],
            data,
        }
    }
    pub fn put(&self, p: &Patch) {
        let [x, y, w, h] = p.area;
        // De otro tamaño: el lienzo cambió y ese pedazo ya no es de acá.
        if w < 1 || x + w > self.w || y + h > self.h {
            return;
        }
        let all = unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        };
        for (i, row) in p.data.chunks_exact((w * 4) as usize).enumerate() {
            let to = (((y + i as i32) * self.w + x) * 4) as usize;
            all[to..to + row.len()].copy_from_slice(row)
        }
    }
    /// Mezcla con una copia anterior del mismo tamaño. Con 1 se ve solo la anterior.
    pub fn blend(&self, old: &[u8], amount: f32) {
        if old.len() != (self.w * self.h * 4) as usize {
            return;
        }
        let now = unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts_mut(self.bits, old.len())
        };
        let a = (amount.clamp(0., 1.) * 256.) as u32;
        for (new, old) in now.iter_mut().zip(old) {
            *new = ((*new as u32 * (256 - a) + *old as u32 * a) >> 8) as u8
        }
    }
    /// Llena un rectángulo con las esquinas de otro lienzo y su centro estirado. Las esquinas
    /// miden la mitad del original. Solo toca lo que cae en `clip`; lo de afuera queda vacío.
    pub fn stretch(&self, from: &Canvas, [x, y, w, h]: [i32; 4], [l, t, cw, ch]: [i32; 4]) {
        let (cols, rows) = ((from.w / 2).min(w / 2), (from.h / 2).min(h / 2));
        let (l, t) = (l.max(0), t.max(0));
        let (right, bottom) = ((l + cw).min(self.w), (t + ch).min(self.h));
        if right <= l {
            return;
        }
        let cut = |a: i32, b: i32| {
            let [a, b] = [a, b].map(|v| (v.clamp(l, right) - l) as usize);
            a..b
        };
        unsafe {
            GdipFlush(from.g, 1);
            GdipFlush(self.g, 1);
            let source =
                std::slice::from_raw_parts(from.bits.cast::<u32>(), (from.w * from.h) as usize);
            let size = (self.w * self.h) as usize;
            let out = std::slice::from_raw_parts_mut(self.bits.cast::<u32>(), size);
            for line in t..bottom {
                let out = &mut out[(line * self.w + l) as usize..][..(right - l) as usize];
                let at = line - y;
                if !(0..h).contains(&at) {
                    out.fill(0);
                    continue;
                }
                let row = match at {
                    at if at < rows => at,
                    at if at >= h - rows => from.h - (h - at),
                    _ => from.h / 2,
                };
                let source = &source[(row * from.w) as usize..][..from.w as usize];
                let mut copy = |start: i32, first: i32| {
                    let to = cut(start, start + cols);
                    if !to.is_empty() {
                        let first = (first + (l - start).max(0)) as usize;
                        let n = to.len();
                        out[to].copy_from_slice(&source[first..][..n])
                    }
                };
                copy(x, 0);
                copy(x + w - cols, from.w - cols);
                out[cut(i32::MIN, x)].fill(0);
                out[cut(x + cols, x + w - cols)].fill(source[(from.w / 2) as usize]);
                out[cut(x + w, i32::MAX)].fill(0)
            }
        }
    }
    /// Dibuja otro lienzo adentro de este.
    pub fn place(&self, other: &Canvas, [x, y, w, h]: [i32; 4]) {
        unsafe {
            GdipFlush(other.g, 1);
            GdipDrawImageRectI(self.g, other.image.cast(), x, y, w, h);
        }
    }
    /// Contorno interior de un píxel para separar la superficie de lo que tenga detrás.
    pub fn outline(&self, area: [i32; 4], r: i32, col: u32) {
        self.stroke(area, r, 1., col)
    }
    pub fn stroke(&self, [x, y, w, h]: [i32; 4], r: i32, width: f32, col: u32) {
        let width = self.crisp(width);
        let d = (r * 2).min(w).min(h) as f32 - width;
        let (l, t) = (x as f32 + width * 0.5, y as f32 + width * 0.5);
        let (rx, by) = ((x + w) as f32 - width * 0.5, (y + h) as f32 - width * 0.5);
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(0, &mut p);
            if d > 0. {
                for (left, top, angle) in [
                    (l, t, 180.),
                    (rx - d, t, 270.),
                    (rx - d, by - d, 0.),
                    (l, by - d, 90.),
                ] {
                    GdipAddPathArc(p, left, top, d, d, angle, 90.);
                }
            } else {
                GdipAddPathRectangle(p, l, t, rx - l, by - t);
            }
            GdipClosePathFigure(p);
            self.line(p, width, col);
            GdipDeletePath(p);
        }
    }
    /// Símbolo centrado por su trazo real. La caja de la fuente no coincide con el dibujo.
    pub fn glyph(&self, s: &str, area: [i32; 4], size: i32, col: u32) {
        self.trace(s, area, size, col, self.symbols)
    }
    /// Emoji en un solo color: GDI+ no dibuja los de colores.
    pub fn emoji(&self, s: &str, area: [i32; 4], size: i32, col: u32) {
        // Este signo solo pide la versión en colores y se vería como un cuadro.
        let s = s.replace('\u{fe0f}', "");
        unsafe {
            let mut family = null_mut();
            let name = wide("Segoe UI Emoji");
            if GdipCreateFontFamilyFromName(name.as_ptr(), null_mut(), &mut family) == 0 {
                self.trace(&s, area, size, col, family);
                GdipDeleteFontFamily(family);
            }
        }
    }
    fn trace(
        &self,
        s: &str,
        [x, y, w, h]: [i32; 4],
        size: i32,
        col: u32,
        family: *mut GpFontFamily,
    ) {
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(1, &mut p);
            let origin = RectF::default();
            GdipAddPathString(
                p,
                wide(s).as_ptr(),
                -1,
                family,
                0,
                size as f32,
                &origin,
                null(),
            );
            let mut ink = RectF::default();
            GdipGetPathWorldBounds(p, &mut ink, null(), null());
            let mut m = null_mut();
            GdipCreateMatrix2(
                1.,
                0.,
                0.,
                1.,
                x as f32 + (w as f32 - ink.Width) / 2. - ink.X,
                y as f32 + (h as f32 - ink.Height) / 2. - ink.Y,
                &mut m,
            );
            GdipTransformPath(p, m);
            GdipDeleteMatrix(m);
            self.fill(p, col);
            GdipDeletePath(p);
        }
    }
    pub fn measure(&self, s: &str, size: i32, bold: bool) -> i32 {
        unsafe {
            let mut font = null_mut();
            GdipCreateFont(
                self.family.get(),
                size as f32,
                bold as i32,
                UnitPixel,
                &mut font,
            );
            let area = RectF {
                Width: 4000.,
                Height: 200.,
                ..Default::default()
            };
            let mut out = RectF::default();
            GdipMeasureString(
                self.g,
                wide(s).as_ptr(),
                -1,
                font,
                &area,
                null(),
                &mut out,
                null_mut(),
                null_mut(),
            );
            GdipDeleteFont(font);
            out.Width.ceil() as i32
        }
    }
    /// Texto con cifras, centrado según la más ancha: no se corre al cambiar el número.
    pub fn figures(&self, s: &str, area: [i32; 4], size: i32, color: u32, bold: bool) {
        let [x, y, w, h] = area;
        let wide = self.measure(&steady(s), size, bold);
        let left = x + ((w - wide) / 2).max(0);
        self.text(s, [left, y, x + w - left, h], size, color, bold, false)
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, r: i32, col: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(col, &mut brush);
            let d = (r * 2).min(w).min(h);
            if d <= 0 {
                GdipFillRectangleI(self.g, brush.cast(), x, y, w, h);
            } else if d == w && d == h {
                GdipFillEllipseI(self.g, brush.cast(), x, y, w, h);
            } else {
                let mut p = null_mut();
                GdipCreatePath(0, &mut p);
                for (left, top, angle) in [
                    (x, y, 180.),
                    (x + w - d, y, 270.),
                    (x + w - d, y + h - d, 0.),
                    (x, y + h - d, 90.),
                ] {
                    GdipAddPathArcI(p, left, top, d, d, angle, 90.);
                }
                GdipClosePathFigure(p);
                GdipFillPath(self.g, brush.cast(), p);
                GdipDeletePath(p);
            }
            GdipDeleteBrush(brush.cast());
        }
    }
    pub fn text(&self, s: &str, area: [i32; 4], size: i32, color: u32, bold: bool, center: bool) {
        if s.chars()
            .next()
            .is_some_and(|ch| ('\u{e000}'..='\u{f8ff}').contains(&ch))
        {
            return self.glyph(s, area, size, color);
        }
        if !s.is_empty() {
            self.told(area, s)
        }
        #[cfg(test)]
        self.watched(s, area[2], 1, size, bold);
        let area = self.line_box(area, size, bold);
        unsafe { self.string(s, area, size as f32, color, bold, Some(center)) }
    }
    /// Letras que quedan afuera de un párrafo.
    #[cfg(test)]
    fn lost(&self, s: &str, [w, h]: [i32; 2], size: i32) -> i32 {
        let (mut font, mut fmt, mut fitted) = (null_mut(), null_mut(), 0);
        let (text, mut out) = (wide(s), RectF::default());
        let area = RectF {
            Width: w as f32,
            Height: h as f32,
            ..Default::default()
        };
        unsafe {
            GdipCreateFont(self.family.get(), size as f32, 0, UnitPixel, &mut font);
            GdipCreateStringFormat(0x2000, 0, &mut fmt);
            GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
            let (g, n) = (self.g, null_mut());
            GdipMeasureString(
                g,
                text.as_ptr(),
                -1,
                font,
                &area,
                fmt,
                &mut out,
                &mut fitted,
                n,
            );
            GdipDeleteStringFormat(fmt);
            GdipDeleteFont(font);
        }
        text.len() as i32 - 1 - fitted
    }
    /// Anota lo que se escribe y lo que no entra, para las pruebas.
    #[cfg(test)]
    fn watched(&self, s: &str, room: i32, lines: i32, size: i32, bold: bool) {
        use crate::lang_test::{CUT, SEEN};
        if s.is_empty() || !SEEN.with_borrow_mut(|v| v.insert(s.into())) && lines > 1 {
            return;
        }
        let over = if lines > 1 {
            self.lost(
                s,
                [room, (size as f32 * 1.42 * lines as f32).ceil() as i32],
                size,
            )
        } else {
            self.measure(s, size, bold) - size / 2 - room
        };
        if over > 0 {
            CUT.with_borrow_mut(|v| v.insert((s.into(), over)));
        }
    }
    /// Dónde se escribe una línea para que quede centrada en el alto de su lugar.
    fn line_box(&self, area: [i32; 4], size: i32, bold: bool) -> [f32; 4] {
        let f = self.factor.get();
        let [x, y, w, h] = area.map(|v| v as f32);
        // Centrar por la altura de las cifras y apoyar siempre en un píxel entero.
        let (top, tall) = Self::digit(size as f32 * f, bold);
        let line = ((y + h / 2.) * f - tall as f32 / 2.).round() - top as f32;
        [x, line / f, w, h * 2.]
    }
    /// Texto con algunas letras en otro color. `marks` son posiciones de letra.
    pub fn marked(
        &self,
        s: &str,
        area: [i32; 4],
        size: i32,
        [color, mark]: [u32; 2],
        marks: &[usize],
    ) {
        let units = marks.iter().filter_map(|&i| {
            let (at, ch) = s.char_indices().nth(i)?;
            let from = s[..at].encode_utf16().count() as i32;
            Some((from, ch.len_utf16() as i32))
        });
        // GDI+ mide hasta 32 tramos: las letras seguidas van juntas.
        let mut parts: Vec<CharacterRange> = vec![];
        for (from, long) in units {
            match parts.last_mut() {
                Some(p) if p.First + p.Length == from => p.Length += long,
                _ => parts.push(CharacterRange {
                    First: from,
                    Length: long,
                }),
            }
        }
        parts.truncate(32);
        if parts.is_empty() {
            return self.text(s, area, size, color, true, false);
        }
        self.told(area, s);
        let [x, y, w, h] = self.line_box(area, size, true);
        let spot = RectF {
            X: x,
            Y: y,
            Width: w,
            Height: h,
        };
        unsafe {
            let (mut font, mut fmt) = (null_mut(), null_mut());
            GdipCreateFont(self.family.get(), size as f32, 1, UnitPixel, &mut font);
            GdipCreateStringFormat(0x1000, 0, &mut fmt);
            GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
            GdipSetStringFormatMeasurableCharacterRanges(fmt, parts.len() as i32, parts.as_ptr());
            let mut found: Vec<*mut GpRegion> = parts
                .iter()
                .map(|_| {
                    let mut r = null_mut();
                    GdipCreateRegion(&mut r);
                    r
                })
                .collect();
            GdipMeasureCharacterRanges(
                self.g,
                wide(s).as_ptr(),
                -1,
                font,
                &spot,
                fmt,
                found.len() as i32,
                found.as_mut_ptr(),
            );
            // Cada letra se escribe una sola vez: dos colores encimados ensucian el borde.
            for (tone, inside) in [(color, false), (mark, true)] {
                let mut state = 0;
                GdipSaveGraphics(self.g, &mut state);
                if inside {
                    let mut all = null_mut();
                    GdipCreateRegion(&mut all);
                    GdipSetEmpty(all);
                    for &r in &found {
                        GdipCombineRegionRegion(all, r, CombineModeUnion);
                    }
                    GdipSetClipRegion(self.g, all, CombineModeIntersect);
                    GdipDeleteRegion(all);
                } else {
                    for &r in &found {
                        GdipSetClipRegion(self.g, r, CombineModeExclude);
                    }
                }
                self.string(s, [x, y, w, h], size as f32, tone, true, Some(false));
                GdipRestoreGraphics(self.g, state);
            }
            for r in found {
                GdipDeleteRegion(r);
            }
            GdipDeleteStringFormat(fmt);
            GdipDeleteFont(font);
        }
    }
    unsafe fn string(
        &self,
        s: &str,
        [x, y, w, h]: [f32; 4],
        size: f32,
        color: u32,
        bold: bool,
        center: Option<bool>,
    ) {
        let mut font = null_mut();
        let mut brush = null_mut();
        let mut fmt = null_mut();
        GdipCreateFont(self.family.get(), size, bold as i32, UnitPixel, &mut font);
        GdipCreateSolidFill(color, &mut brush);
        GdipCreateStringFormat(if center.is_some() { 0x1000 } else { 0x2000 }, 0, &mut fmt);
        GdipSetStringFormatAlign(fmt, center.unwrap_or(false) as i32);
        GdipSetStringFormatLineAlign(fmt, StringAlignmentNear);
        GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
        let rect = RectF {
            X: x,
            Y: y,
            Width: w,
            Height: h,
        };
        GdipDrawString(self.g, wide(s).as_ptr(), -1, font, &rect, fmt, brush.cast());
        GdipDeleteStringFormat(fmt);
        GdipDeleteFont(font);
        GdipDeleteBrush(brush.cast());
    }
    pub fn icon(&self, cache: &mut Cache, path: &str, name: &str, x: i32, y: i32, s: i32) {
        if let Some(icon) = cache.get(path) {
            // La copia reducida cae siempre en píxeles enteros, también con el lienzo ampliado.
            let f = self.factor.get();
            let real = (s as f32 * f).round();
            unsafe {
                if let Some(image) = icon.sized(real as i32) {
                    let [x, y] = [x, y].map(|v| (v as f32 * f).round() / f);
                    GdipSetInterpolationMode(self.g, InterpolationModeNearestNeighbor);
                    GdipDrawImageRect(self.g, image.cast(), x, y, real / f, real / f);
                    GdipSetInterpolationMode(self.g, InterpolationModeHighQualityBicubic);
                } else {
                    GdipDrawImageRectI(self.g, icon.image.cast(), x, y, s, s);
                }
            }
        } else if cache.waiting(path) {
            self.rect(x, y, s, s, s / 4, 0x24808890)
        } else {
            self.rect(x, y, s, s, s / 4, 0xff434958);
            self.text(
                &name.chars().take(1).collect::<String>(),
                [x, y, s, s],
                s / 2,
                0xffffffff,
                true,
                true,
            );
        }
    }
    pub fn present(&self, h: HWND, x: i32, y: i32, alpha: u8) {
        self.present_rows(h, x, y, 0..self.h, alpha)
    }
    /// De dónde copia Windows lo ya dibujado. Vale mientras viva el lienzo.
    pub fn dc(&self) -> HDC {
        unsafe {
            GdipFlush(self.g, 1);
        }
        self.dc
    }
    /// Copia el lienzo en una ventana común, sin transparencia.
    pub fn copy_to(&self, dc: HDC) {
        unsafe {
            GdipFlush(self.g, 1);
            BitBlt(dc, 0, 0, self.w, self.h, self.dc, 0, 0, SRCCOPY);
        }
    }
    /// Lleva a la ventana solo un rectángulo. El resto queda como estaba.
    pub fn present_part(&self, h: HWND, [x, y]: [i32; 2], part: [i32; 4], alpha: u8) {
        unsafe {
            GdipFlush(self.g, 1);
            let blend = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: 1,
            };
            let (to, from) = (POINT { x, y }, POINT { x: 0, y: 0 });
            let size = SIZE {
                cx: self.w,
                cy: self.h,
            };
            let dirty = RECT {
                left: part[0].max(0),
                top: part[1].max(0),
                right: (part[0] + part[2]).min(self.w),
                bottom: (part[1] + part[3]).min(self.h),
            };
            let info = UPDATELAYEREDWINDOWINFO {
                cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: null_mut(),
                pptDst: &to,
                psize: &size,
                hdcSrc: self.dc,
                pptSrc: &from,
                crKey: 0,
                pblend: &blend,
                dwFlags: ULW_ALPHA,
                prcDirty: &dirty,
            };
            UpdateLayeredWindowIndirect(h, &info);
        }
    }
    /// Lleva a la ventana solo algunas filas del lienzo.
    pub fn present_rows(&self, h: HWND, x: i32, y: i32, rows: std::ops::Range<i32>, alpha: u8) {
        self.push(h, [x, y], [self.w, rows.len() as i32], rows.start, alpha)
    }
    fn push(&self, h: HWND, [x, y]: [i32; 2], [cx, cy]: [i32; 2], top: i32, alpha: u8) {
        unsafe {
            GdipFlush(self.g, 1);
            let blend = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: 1,
            };
            UpdateLayeredWindow(
                h,
                null_mut(),
                &POINT { x, y },
                &SIZE { cx, cy },
                self.dc,
                &POINT { x: 0, y: top },
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
    /// Píxeles del lienzo, con el color multiplicado por la opacidad.
    fn data(&self) -> Vec<u8> {
        unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize)
        }
        .to_vec()
    }
    pub fn pixels(&self, data: &[u8], [w, h]: [i32; 2], [x, y, cx, cy]: [i32; 4]) {
        unsafe {
            let mut image = null_mut();
            if GdipCreateBitmapFromScan0(w, h, 4 * w, PARGB, data.as_ptr(), &mut image) == 0 {
                GdipDrawImageRectI(self.g, image.cast(), x, y, cx, cy);
                GdipDisposeImage(image.cast());
            }
        }
    }
    /// Recorta el lienzo a un rectángulo redondeado.
    pub fn round_off(&self, r: i32) {
        let mask = Canvas::new(self.w, self.h);
        mask.clear();
        mask.rect(0, 0, self.w, self.h, r, 0xffffffff);
        let mask = mask.data();
        let len = (self.w * self.h * 4) as usize;
        let data = unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts_mut(self.bits, len)
        };
        for (p, m) in data
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask.as_chunks::<4>().0)
        {
            if m[3] < 255 {
                for c in p {
                    *c = (u16::from(*c) * u16::from(m[3]) / 255) as u8
                }
            }
        }
    }
    /// Dibuja un archivo de imagen entero, centrado en el área. Devuelve si se pudo leer.
    pub fn picture(&self, path: &str, [x, y, w, h]: [i32; 4]) -> bool {
        // GDI+ no abre los iconos de 256 comprimidos; el explorador sí.
        if path.to_lowercase().ends_with(".ico") {
            let Some((cx, cy, data)) = Icon::windows(path) else {
                return false;
            };
            self.pixels(&data, [cx, cy], [x, y, w, h]);
            return true;
        }
        unsafe {
            let mut img = null_mut();
            if GdipLoadImageFromFile(wide(path).as_ptr(), &mut img) != 0 {
                return false;
            }
            let (mut cx, mut cy) = (0, 0);
            GdipGetImageWidth(img, &mut cx);
            GdipGetImageHeight(img, &mut cy);
            let fits = (1..=16384).contains(&cx) && (1..=16384).contains(&cy);
            if fits {
                let k = (w as f32 / cx as f32).min(h as f32 / cy as f32);
                let size = [cx, cy].map(|v| ((v as f32 * k).round() as i32).max(1));
                let (x, y) = (x + (w - size[0]) / 2, y + (h - size[1]) / 2);
                GdipDrawImageRectI(self.g, img, x, y, size[0], size[1]);
            }
            GdipDisposeImage(img);
            fits
        }
    }
    pub fn save(&self, path: &str) {
        self.export(std::path::Path::new(path)).unwrap()
    }
    pub fn export(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut data = self.data();
        for p in data.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            let a = p[3].max(1) as u16;
            for c in &mut p[..3] {
                *c = ((*c as u16 * 255 / a).min(255)) as u8
            }
        }
        let file = std::fs::File::create(path)?;
        let mut enc = png::Encoder::new(file, self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header()?.write_image_data(&data)?;
        std::io::Result::Ok(())
    }
}
pub fn wallpaper() -> String {
    let mut buf = [0; 2048];
    unsafe {
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, 2048, buf.as_mut_ptr().cast(), 0);
    }
    shell::string(&buf)
}
pub fn sample(path: &str) -> Option<u32> {
    swatches(path).first().copied()
}
type Wall = (String, Option<std::time::SystemTime>, Vec<u32>);
/// Último fondo leído. Abrir una imagen de pantalla completa lleva decenas de milisegundos.
static WALL: std::sync::Mutex<Wall> = std::sync::Mutex::new((String::new(), None, vec![]));
/// Los colores del fondo, si ya se leyeron.
pub fn known_swatches(path: &str) -> Option<Vec<u32>> {
    let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    let w = WALL.lock().ok()?;
    (w.0 == path && w.1 == Some(stamp)).then(|| w.2.clone())
}
/// Hasta cinco colores del fondo de pantalla, distintos entre sí y del más presente al menos.
pub fn swatches(path: &str) -> Vec<u32> {
    if let Some(known) = known_swatches(path) {
        return known;
    }
    let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let mut out = vec![];
    unsafe {
        let mut img = null_mut();
        if GdipLoadImageFromFile(wide(path).as_ptr(), &mut img) == 0 {
            out = palette(img);
            GdipDisposeImage(img);
        }
    }
    if let std::result::Result::Ok(mut w) = WALL.lock() {
        *w = (path.into(), stamp, out.clone())
    }
    out
}
/// Hasta cinco colores de un lienzo ya dibujado.
pub fn colors(b: &Canvas) -> Vec<u32> {
    unsafe { GdipFlush(b.g, 1) };
    palette(b.image.cast())
}
fn dominant(img: *mut GpImage) -> Option<u32> {
    palette(img).first().copied()
}
fn palette(img: *mut GpImage) -> Vec<u32> {
    unsafe {
        let (mut w, mut h) = (0, 0);
        GdipGetImageWidth(img, &mut w);
        GdipGetImageHeight(img, &mut h);
        let mut bins = [[0u32; 4]; 512];
        for i in 0..48 {
            for j in 0..32 {
                let mut color = 0;
                GdipBitmapGetPixel(
                    img.cast(),
                    (i * w / 48) as i32,
                    (j * h / 32) as i32,
                    &mut color,
                );
                let [_, r, g, b] = color.to_be_bytes().map(u32::from);
                let chroma = r.max(g).max(b) - r.min(g).min(b);
                if chroma < 28 || r.max(g).max(b) < 60 {
                    continue;
                }
                let weight = chroma;
                let bin = &mut bins[((r >> 5) * 64 + (g >> 5) * 8 + (b >> 5)) as usize];
                for (v, c) in bin.iter_mut().zip([1, r, g, b]) {
                    *v += weight * c
                }
            }
        }

        bins.sort_by_key(|x| std::cmp::Reverse(x[0]));
        let mut out: Vec<u32> = vec![];
        for [n, r, g, b] in bins.into_iter().take_while(|x| x[0] > 0) {
            let color = 0xff000000 | ((r / n) << 16) | ((g / n) << 8) | (b / n);
            if out.iter().all(|c| distance(*c, color) >= 72.) {
                out.push(color)
            }
            if out.len() == 5 {
                break;
            }
        }
        out
    }
}
fn distance(a: u32, b: u32) -> f32 {
    let part = |shift: u32| ((a >> shift & 255) as f32 - (b >> shift & 255) as f32).powi(2);
    (part(16) + part(8) + part(0)).sqrt()
}
#[test]
fn wallpaper_colors_differ() {
    init();
    let b = Canvas::new(96, 32);
    b.clear();
    for (x, w, c) in [
        (0, 40, 0xff2050c0),
        (40, 4, 0xff2258c8),
        (44, 30, 0xffc04020),
        (74, 12, 0xff30a050),
        (86, 10, 0xff808080),
    ] {
        b.rect(x, 0, w, 32, 0, c)
    }
    let found = palette(b.image.cast());
    // Los dos azules son uno solo y el gris no cuenta.
    assert_eq!(found.len(), 3, "{found:x?}");
    assert!(distance(found[0], 0xff2050c0) < 24.);
    assert!(distance(found[1], 0xffc04020) < 24.);
}
#[test]
fn symbols_and_digits_are_centered() {
    init();
    for (w, h, size) in [(29, 28, 16), (24, 22, 13), (40, 36, 18), (31, 45, 20)] {
        for g in [
            "\u{e80f}", "\u{e721}", "\u{e7f4}", "\u{e701}", "\u{e767}", "\u{e995}", "\u{e70e}",
            "\u{e713}", "\u{e83f}", "\u{e892}", "\u{e768}",
        ] {
            let b = Canvas::new(w, h);
            b.glyph(g, [0, 0, w, h], size, 0xffffffff);
            let [l, t, r, d] = b.ink(40);
            assert!(r > l && d > t, "sin trazo: {g:?}");
            // Izquierda y derecha, arriba y abajo: a lo sumo un píxel de diferencia.
            assert!((l - (w - r)).abs() <= 1, "{g:?} {size}: {l} y {}", w - r);
            assert!((t - (h - d)).abs() <= 1, "{g:?} {size}: {t} y {}", h - d);
        }
    }
}
#[test]
fn uneven_icons_are_recentered() {
    // Un cuadrado de 6 px pegado a la esquina de un lienzo de 12.
    let mut data = vec![0u8; 12 * 12 * 4];
    for y in 0..6 {
        for x in 0..6 {
            data[(y * 12 + x) * 4 + 3] = 255;
        }
    }
    let (side, out) = centered(&data, 12, 12).unwrap();
    assert_eq!(side, 10);
    let solid = |x: usize, y: usize| out[(y * side + x) * 4 + 3] == 255;
    assert!(solid(2, 2) && solid(7, 7) && !solid(1, 2) && !solid(8, 7));
    assert!(centered(&[0; 16], 2, 2).is_none());
}
#[test]
fn digits_are_centered_at_any_size() {
    init();
    for scale in [1., 1.25, 1.5] {
        for size in 10..=20 {
            for h in [22, 23, 28, 29, 36] {
                for bold in [false, true] {
                    let px = |v: i32| (v as f32 * scale).round() as i32;
                    let b = Canvas::new(px(120), px(h));
                    b.scale(scale);
                    b.text("20:38", [0, 0, 120, h], size, 0xffffffff, bold, true);
                    let [_, t, _, d] = b.ink(40);
                    let gap = t - (b.h - d);
                    assert!(gap.abs() <= 1, "{size} px ×{scale} en {h}: {gap}");
                }
            }
        }
    }
}
pub struct Image {
    image: *mut GpBitmap,
    side: i32,
    _pixels: Vec<u8>,
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.image.cast());
        }
    }
}
impl Image {
    fn borrowed(pixels: &mut [u8], side: i32) -> Option<*mut GpBitmap> {
        if !(1..=4096).contains(&side) || pixels.len() != (side * side * 4) as usize {
            return None;
        }
        let mut bitmap = null_mut();
        unsafe {
            (GdipCreateBitmapFromScan0(
                side,
                side,
                4 * side,
                PARGB,
                pixels.as_mut_ptr(),
                &mut bitmap,
            ) == 0)
                .then_some(bitmap)
        }
    }
    fn resize(src: *mut GpBitmap, side: i32) -> Option<Self> {
        unsafe {
            let (mut w, mut h) = (0, 0);
            GdipGetImageWidth(src.cast(), &mut w);
            GdipGetImageHeight(src.cast(), &mut h);
            if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) || !(1..=4096).contains(&side) {
                return None;
            }
            let mut pixels = vec![0; (4 * side * side) as usize];
            let image = Self::borrowed(&mut pixels, side)?;
            let out = Self {
                image,
                side,
                _pixels: pixels,
            };
            let (mut g, mut wrap) = (null_mut(), null_mut());
            if GdipGetImageGraphicsContext(image.cast(), &mut g) != 0 {
                return None;
            }
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            if GdipCreateImageAttributes(&mut wrap) != 0 {
                GdipDeleteGraphics(g);
                return None;
            }
            GdipSetImageAttributesWrapMode(wrap, WrapModeTileFlipXY, 0, 0);
            let cut = w.min(h) as i32;
            let status = GdipDrawImageRectRectI(
                g,
                src.cast(),
                0,
                0,
                side,
                side,
                (w as i32 - cut) / 2,
                (h as i32 - cut) / 2,
                cut,
                cut,
                UnitPixel,
                wrap,
                0,
                null_mut(),
            );
            GdipDisposeImageAttributes(wrap);
            GdipDeleteGraphics(g);
            (status == 0).then_some(out)
        }
    }
    pub fn new(pixels: &[u8], from: i32, side: i32) -> Option<Self> {
        let mut bytes = pixels.to_vec();
        let src = Self::borrowed(&mut bytes, from)?;
        let out = Self::resize(src, side);
        unsafe {
            GdipDisposeImage(src.cast());
        }
        out
    }
}
pub fn decode(bytes: &[u8], side: i32) -> Option<(Vec<u8>, Option<u32>)> {
    use windows::core::{IUnknown, Interface};
    if bytes.is_empty() || bytes.len() > 4194304 {
        return None;
    }
    unsafe {
        let stream =
            windows_sys::Win32::UI::Shell::SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32);
        if stream.is_null() {
            return None;
        }
        let _stream = IUnknown::from_raw(stream.cast());
        let mut src = null_mut();
        if GdipCreateBitmapFromStream(stream.cast(), &mut src) != 0 {
            return None;
        }
        let result = Image::resize(src, side);
        GdipDisposeImage(src.cast());
        let mut img = result?;
        let color = dominant(img.image.cast());
        let bytes = std::mem::take(&mut img._pixels);
        drop(img);
        Some((bytes, color))
    }
}
impl Canvas {
    pub fn image(&self, i: &Image, [x, y, w, h]: [i32; 4], r: i32) {
        unsafe {
            let mut brush = null_mut();
            if GdipCreateTexture(i.image.cast(), WrapModeTileFlipXY, &mut brush) != 0 {
                return;
            }
            GdipTranslateTextureTransform(brush, x as f32, y as f32, MatrixOrderPrepend);
            GdipScaleTextureTransform(
                brush,
                w as f32 / i.side as f32,
                h as f32 / i.side as f32,
                MatrixOrderPrepend,
            );
            let mut path = null_mut();
            GdipCreatePath(0, &mut path);
            let d = (2 * r).min(w).min(h);
            if d > 0 {
                for (l, t, a) in [
                    (x, y, 180.),
                    (x + w - d, y, 270.),
                    (x + w - d, y + h - d, 0.),
                    (x, y + h - d, 90.),
                ] {
                    GdipAddPathArcI(path, l, t, d, d, a, 90.);
                }
            } else {
                GdipAddPathRectangleI(path, x, y, w, h);
            }
            GdipClosePathFigure(path);
            GdipFillPath(self.g, brush.cast(), path);
            GdipDeletePath(path);
            GdipDeleteBrush(brush.cast());
        }
    }
}
#[test]
fn cover_edges() {
    init();
    assert!(decode(&[], 256).is_none() && decode(b"error", 256).is_none());
    let mut bytes = vec![];
    {
        let mut e = png::Encoder::new(&mut bytes, 32, 32);
        e.set_color(png::ColorType::Rgba);
        e.write_header()
            .unwrap()
            .write_image_data(&[255; 4096])
            .unwrap();
    }
    let (pixels, _) = decode(&bytes, 256).unwrap();
    for k in [1., 1.25, 1.5] {
        let b = Canvas::new(120, 120);
        b.clear();
        b.scale(k);
        let side = (60. * k) as i32;
        let image = Image::new(&pixels, 256, side).unwrap();
        b.image(&image, [0, 0, 60, 60], 14);
        let opacity = |x, y| unsafe {
            let mut c = 0;
            GdipBitmapGetPixel(b.image, x, y, &mut c);
            c >> 24
        };
        assert_eq!(opacity(0, 0), 0);
        assert_eq!(opacity(side / 2, side / 2), 255);
        assert_eq!(opacity(side - 1, side / 2), 255);
    }
}

thread_local! {static COVERS:RefCell<HashMap<(u64,i32),Image>>=RefCell::default();}
pub fn retain_covers(state: &crate::media::State) {
    COVERS.with_borrow_mut(|m| {
        m.retain(|(key, _), _| {
            state
                .sessions
                .iter()
                .any(|s| s.cover.as_ref().is_some_and(|c| c.key == *key))
        })
    })
}
impl Canvas {
    pub fn cover(&self, art: &crate::media::Cover, area: [i32; 4], r: i32, t: &crate::Theme) {
        let side = (area[2] as f32 * self.factor.get()).round() as i32;
        COVERS.with_borrow_mut(|cache| {
            if cache.len() >= 32 {
                cache.clear()
            }
            let image = match cache.entry((art.key, side)) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let Some(i) = Image::new(&art.pixels, 256, side) else {
                        return;
                    };
                    e.insert(i)
                }
            };
            self.image(image, area, r);
            self.outline(area, r, t.soft(0.12));
        })
    }
}
thread_local! {static SHADOWS:RefCell<HashMap<(i32,i32,u32),Image>>=RefCell::default();}
impl Canvas {
    pub fn paragraph(&self, text: &str, [x, y, w, h]: [i32; 4], lines: i32, size: i32, color: u32) {
        if lines <= 0 {
            return;
        }
        let h = h.min((size as f32 * 1.42 * lines as f32).ceil() as i32);
        if !text.is_empty() {
            self.told([x, y, w, h], text)
        }
        #[cfg(test)]
        self.watched(text, w, lines, size, false);
        unsafe {
            self.string(
                text,
                [x as f32, y as f32, w as f32, h as f32],
                size as f32,
                color,
                false,
                None,
            )
        }
    }
    pub fn gradient(&self, [x, y, w, h]: [i32; 4], r: i32, a: u32, b: u32, angle: f32) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let mut brush = null_mut();
            let bounds = windows_sys::Win32::Graphics::GdiPlus::Rect {
                X: x,
                Y: y,
                Width: w,
                Height: h,
            };
            if GdipCreateLineBrushFromRectWithAngleI(
                &bounds,
                a,
                b,
                angle,
                0,
                WrapModeTileFlipXY,
                &mut brush,
            ) != 0
            {
                return;
            }
            let mut path = null_mut();
            GdipCreatePath(0, &mut path);
            let d = (2 * r).min(w).min(h);
            if d > 0 {
                for (l, t, angle) in [
                    (x, y, 180.),
                    (x + w - d, y, 270.),
                    (x + w - d, y + h - d, 0.),
                    (x, y + h - d, 90.),
                ] {
                    GdipAddPathArcI(path, l, t, d, d, angle, 90.);
                }
            } else {
                GdipAddPathRectangleI(path, x, y, w, h);
            }
            GdipClosePathFigure(path);
            GdipFillPath(self.g, brush.cast(), path);
            GdipDeletePath(path);
            GdipDeleteBrush(brush.cast());
        }
    }
    pub fn shadow(&self, [x, y, w, h]: [i32; 4], radius: i32, blur: i32, color: u32) {
        if blur <= 0 || color >> 24 == 0 || w < 2 || h < 2 {
            return;
        }
        let r = radius.clamp(0, (w.min(h) - 1) / 2);
        let edge = r + blur;
        // Una luz grande se calcula chica y se estira: no tiene detalle que perder.
        let part = (224. / edge as f32).min(1.);
        let (inner, soft) = (r as f32 * part, blur as f32 * part);
        let half = (edge as f32 * part) as i32;
        let side = half * 2 + 1;
        SHADOWS.with_borrow_mut(|cache| {
            if cache.len() >= 24 {
                cache.clear()
            }
            let key = (r, blur, color);
            if let std::collections::hash_map::Entry::Vacant(entry) = cache.entry(key) {
                let mut pixels = Vec::with_capacity((side * side * 4) as usize);
                let [alpha, red, green, blue] = color.to_be_bytes();
                for j in -half..=half {
                    for i in -half..=half {
                        let dist = ((i * i + j * j) as f32).sqrt() - inner;
                        let a = (alpha as f32 * (1. - (dist / soft).clamp(0., 1.)).powi(2)) as u8;
                        let channel = |v: u8| (v as u16 * a as u16 / 255) as u8;
                        pixels.extend([channel(blue), channel(green), channel(red), a])
                    }
                }
                let Some(image) = Image::borrowed(&mut pixels, side) else {
                    return;
                };
                entry.insert(Image {
                    image,
                    side,
                    _pixels: pixels,
                });
            }
            let img = &cache[&key];
            let axis = |start: i32, size: i32| {
                [
                    (start - blur, edge, 0, half),
                    (start + r, size - 2 * r, half, 1),
                    (start + size - r, edge, half + 1, half),
                ]
            };
            unsafe {
                let mut attributes = null_mut();
                GdipCreateImageAttributes(&mut attributes);
                GdipSetImageAttributesWrapMode(attributes, WrapModeTileFlipXY, 0, 0);
                for (l, width, sx, sw) in axis(x, w) {
                    for (t, height, sy, sh) in axis(y, h) {
                        GdipDrawImageRectRectI(
                            self.g,
                            img.image.cast(),
                            l,
                            t,
                            width,
                            height,
                            sx,
                            sy,
                            sw,
                            sh,
                            UnitPixel,
                            attributes,
                            0,
                            null_mut(),
                        );
                    }
                }
                GdipDisposeImageAttributes(attributes);
            }
        })
    }
}
#[test]
fn extra_pixels() {
    init();
    for scale in [1., 1.25, 1.5] {
        let b = Canvas::new(180, 180);
        b.scale(scale);
        b.clear();
        let pixel = |x: f32, y: f32| unsafe {
            let mut c = 0;
            GdipFlush(b.g, 1);
            GdipBitmapGetPixel(b.image, (x * scale) as i32, (y * scale) as i32, &mut c);
            c
        };
        let area = [20, 20, 80, 80];
        b.shadow(area, 10, 10, 0x99000000);
        assert!(pixel(16., 60.) >> 24 > 0);
        assert_eq!(pixel(5., 60.), 0);
        b.clear();
        b.gradient(area, 10, 0xffff0000, 0xff0000ff, 0.);
        assert_ne!(pixel(30., 40.), pixel(90., 40.));
        assert_eq!(pixel(20., 20.), 0);
        b.clear();
        b.stroke(area, 10, 4., !0);
        assert_eq!(pixel(22., 60.) >> 24, 255);
        assert_eq!(pixel(17., 60.), 0);
        assert_eq!(pixel(60., 60.), 0);
        b.clear();
        b.clip(area);
        b.rect(0, 0, 120, 120, 0, !0);
        b.unclip();
        assert_eq!(pixel(10., 10.), 0);
        assert_eq!(pixel(30., 30.), !0);
        b.clear();
        b.paragraph("Una frase que ocupa dos líneas", area, 2, 14, !0);
        let [_, top, _, bottom] = b.ink(40);
        assert!((bottom - top) as f32 > 16. * scale);
    }
}
/// Hacia dónde se apoya un renglón.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lean {
    Left,
    Middle,
    Right,
}
thread_local! {
    /// Las variantes fina y seminegra de la letra de Windows. Viven tanto como el programa.
    static CUTS: RefCell<HashMap<bool, *mut GpFontFamily>> = RefCell::default();
}
/// La variante fina o la seminegra. Con una letra elegida por la persona no hay: se usa la suya.
fn cut(light: bool) -> Option<*mut GpFontFamily> {
    if !FONT.with_borrow(|f| f.0.is_empty()) {
        return None;
    }
    let own = CUTS.with_borrow_mut(|m| {
        *m.entry(light).or_insert_with(|| {
            let name = if light {
                "Segoe UI Light"
            } else {
                "Segoe UI Semibold"
            };
            let mut out = null_mut();
            unsafe {
                GdipCreateFontFamilyFromName(wide(name).as_ptr(), null_mut(), &mut out);
            }
            out
        })
    });
    (!own.is_null()).then_some(own)
}
/// Capas que se funden y letras de otro grosor: lo que necesita una pieza que se transforma.
impl Canvas {
    unsafe fn cast(&self, size: i32, light: bool, f: impl FnOnce(*mut GpFont)) {
        let own = cut(light);
        let family = own.unwrap_or(self.family.get());
        let bold = own.is_none() && !light;
        let mut font = null_mut();
        GdipCreateFont(family, size as f32, bold as i32, UnitPixel, &mut font);
        f(font);
        GdipDeleteFont(font);
    }
    /// Ancho de un texto fino o seminegro, sin el margen que suma GDI+.
    pub fn breadth(&self, s: &str, size: i32, light: bool) -> i32 {
        let area = RectF {
            Width: 8000.,
            Height: 400.,
            ..Default::default()
        };
        let mut out = RectF::default();
        let text = wide(s);
        unsafe {
            self.cast(size, light, |font| {
                self.exact(size, Face::Plain, |_, fmt| {
                    let (none, lines) = (null_mut(), null_mut());
                    GdipMeasureString(
                        self.g,
                        text.as_ptr(),
                        -1,
                        font,
                        &area,
                        fmt,
                        &mut out,
                        none,
                        lines,
                    );
                })
            })
        }
        out.Width.ceil() as i32
    }
    /// Un renglón fino, para cifras grandes, o seminegro, para títulos. Lo que no entra termina en
    /// puntos y nunca se sale de su lugar.
    pub fn fine(&self, s: &str, area: [i32; 4], size: i32, col: u32, light: bool, lean: Lean) {
        if s.is_empty() || area[2] <= 0 {
            return;
        }
        self.told(area, s);
        let [x, y, w, h] = self.line_box(area, size, false);
        #[cfg(test)]
        {
            use crate::lang_test::{CUT, SEEN};
            let over = self.breadth(s, size, light) - area[2];
            if SEEN.with_borrow_mut(|v| v.insert(s.into())) && over > 0 {
                CUT.with_borrow_mut(|v| v.insert((s.into(), over)));
            }
        }
        let spot = RectF {
            X: x,
            Y: y,
            Width: w + 1.,
            Height: h,
        };
        let text = wide(s);
        unsafe {
            self.cast(size, light, |font| {
                self.exact(size, Face::Plain, |_, fmt| {
                    let align = match lean {
                        Lean::Left => StringAlignmentNear,
                        Lean::Middle => StringAlignmentCenter,
                        Lean::Right => StringAlignmentFar,
                    };
                    GdipSetStringFormatAlign(fmt, align);
                    GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
                    let mut brush = null_mut();
                    GdipCreateSolidFill(col, &mut brush);
                    GdipDrawString(self.g, text.as_ptr(), -1, font, &spot, fmt, brush.cast());
                    GdipDeleteBrush(brush.cast());
                })
            })
        }
    }
    /// Alto de un texto escrito con `paragraph` en este ancho, sin límite de renglones.
    pub fn tall(&self, s: &str, w: i32, size: i32) -> i32 {
        let area = RectF {
            Width: w as f32,
            Height: 40_000.,
            ..Default::default()
        };
        let mut out = RectF::default();
        let text = wide(s);
        unsafe {
            let (mut font, mut fmt) = (null_mut(), null_mut());
            GdipCreateFont(self.family.get(), size as f32, 0, UnitPixel, &mut font);
            GdipCreateStringFormat(0, 0, &mut fmt);
            let none = null_mut;
            GdipMeasureString(
                self.g,
                text.as_ptr(),
                -1,
                font,
                &area,
                fmt,
                &mut out,
                none(),
                none(),
            );
            GdipDeleteStringFormat(fmt);
            GdipDeleteFont(font);
        }
        out.Height.ceil() as i32
    }
    /// Pone otro lienzo encima, píxel a píxel y con esta opacidad, dentro de un rectángulo de
    /// puntas redondas. Lo hace GDI: cuesta casi nada aunque sea grande.
    pub fn drape(
        &self,
        other: &Canvas,
        [x, y]: [i32; 2],
        alpha: u8,
        [l, t, w, h]: [i32; 4],
        r: i32,
    ) {
        // GDI no recorta el origen solo: hay que pedirle nada más lo que existe en los dos.
        let (left, top) = (x.max(l).max(0), y.max(t).max(0));
        let right = (x + other.w).min(l + w).min(self.w);
        let bottom = (y + other.h).min(t + h).min(self.h);
        if alpha == 0 || right <= left || bottom <= top {
            return;
        }
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: 1,
        };
        unsafe {
            GdipFlush(self.g, 1);
            GdipFlush(other.g, 1);
            let d = 2 * r.max(0);
            // La región deja afuera el borde derecho y el inferior.
            let shape = CreateRoundRectRgn(l, t, l + w + 1, t + h + 1, d, d);
            SelectClipRgn(self.dc, shape);
            AlphaBlend(
                self.dc,
                left,
                top,
                right - left,
                bottom - top,
                other.dc,
                left - x,
                top - y,
                right - left,
                bottom - top,
                blend,
            );
            SelectClipRgn(self.dc, null_mut());
            DeleteObject(shape);
            GdiFlush();
        }
    }
    /// Una copia desenfocada del mismo tamaño: se achica y se vuelve a agrandar.
    pub fn haze(&self, strength: i32) -> Canvas {
        let [w, h] = [self.w, self.h].map(|v| (v / strength.max(1)).max(1));
        let (small, out) = (Canvas::new(w, h), Canvas::new(self.w, self.h));
        unsafe {
            for (to, from) in [(&small, self), (&out, &small)] {
                GdipFlush(from.g, 1);
                GdipSetInterpolationMode(to.g, InterpolationModeHighQualityBilinear);
                GdipDrawImageRectI(to.g, from.image.cast(), 0, 0, to.w, to.h);
                GdipSetInterpolationMode(to.g, InterpolationModeHighQualityBicubic);
            }
        }
        out
    }
    /// Contorno punteado de un rectángulo redondo: acá se puede soltar algo.
    pub fn dashed(&self, [x, y, w, h]: [i32; 4], r: i32, width: f32, col: u32) {
        unsafe {
            let (mut path, mut pen) = (null_mut(), null_mut());
            GdipCreatePath(0, &mut path);
            let half = width / 2.;
            let [l, t] = [x as f32 + half, y as f32 + half];
            let [w, h] = [w as f32 - width, h as f32 - width];
            let d = (r as f32 * 2.).min(w).min(h).max(1.);
            GdipAddPathArc(path, l, t, d, d, 180., 90.);
            GdipAddPathArc(path, l + w - d, t, d, d, 270., 90.);
            GdipAddPathArc(path, l + w - d, t + h - d, d, d, 0., 90.);
            GdipAddPathArc(path, l, t + h - d, d, d, 90., 90.);
            GdipClosePathFigure(path);
            GdipCreatePen1(col, width, UnitWorld, &mut pen);
            GdipSetPenDashStyle(pen, DashStyleCustom);
            let marks = [4f32, 4.];
            GdipSetPenDashArray(pen, marks.as_ptr(), 2);
            GdipDrawPath(self.g, pen, path);
            GdipDeletePen(pen);
            GdipDeletePath(path);
        }
    }
    /// Contorno de una figura cerrada.
    pub fn contour(&self, at: &[[f32; 2]], width: f32, col: u32) {
        let at = Self::points(at);
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(col, width, UnitWorld, &mut pen);
            GdipDrawPolygon(self.g, pen, at.as_ptr(), at.len() as i32);
            GdipDeletePen(pen);
        }
    }
}
#[test]
fn layers_stay_inside() {
    init();
    let (b, top) = (Canvas::new(100, 60), Canvas::new(80, 80));
    b.clear();
    top.clear();
    top.rect(0, 0, 80, 80, 0, 0xffff_ffff);
    b.drape(&top, [10, -20], 128, [20, 5, 40, 30], 8);
    assert_eq!(b.pixel(40, 20) >> 24, 128);
    for (x, y) in [(18, 20), (62, 20), (40, 3), (40, 37), (20, 5), (59, 34)] {
        assert_eq!(b.pixel(x, y), 0, "{x} {y}");
    }
    // Lo mismo arriba de algo opaco no lo vuelve transparente.
    b.rect(0, 0, 100, 60, 0, 0xff00_0000);
    b.drape(&top, [0, 0], 255, [0, 0, 100, 60], 0);
    assert_eq!((b.pixel(79, 59), b.pixel(80, 59)), (!0, 0xff00_0000));
    // Fuera del lienzo no se dibuja ni se rompe nada.
    b.drape(&top, [500, 500], 255, [0, 0, 100, 60], 0);
    let soft = top.haze(6);
    assert_eq!((soft.w, soft.h), (80, 80));
    assert!(soft.pixel(40, 40) >> 24 > 250);
}
/// Trazos sueltos y texto medido letra por letra.
impl Canvas {
    fn points(at: &[[f32; 2]]) -> Vec<PointF> {
        at.iter().map(|[x, y]| PointF { X: *x, Y: *y }).collect()
    }
    /// Línea que pasa por estos puntos, con las puntas redondas.
    pub fn trail(&self, at: &[[f32; 2]], width: f32, col: u32) {
        if at.len() < 2 {
            return;
        }
        let at = Self::points(at);
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(col, width, UnitWorld, &mut pen);
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawLines(self.g, pen, at.as_ptr(), at.len() as i32);
            GdipDeletePen(pen);
        }
    }
    /// Relleno de una figura cerrada.
    pub fn shape(&self, at: &[[f32; 2]], col: u32) {
        let at = Self::points(at);
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(col, &mut brush);
            GdipFillPolygon(self.g, brush.cast(), at.as_ptr(), at.len() as i32, 0);
            GdipDeleteBrush(brush.cast());
        }
    }
    /// Arco dentro de un cuadrado, en grados desde las doce.
    pub fn arc(&self, [x, y, side]: [f32; 3], width: f32, [from, sweep]: [f32; 2], col: u32) {
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(col, width, UnitWorld, &mut pen);
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            let (d, half) = (side - width, width / 2.);
            GdipDrawArc(self.g, pen, x + half, y + half, d, d, from - 90., sweep);
            GdipDeletePen(pen);
        }
    }
    unsafe fn exact(
        &self,
        size: i32,
        face: Face,
        f: impl FnOnce(*mut GpFont, *mut GpStringFormat),
    ) {
        let (mut font, mut own, mut fmt) = (null_mut(), null_mut(), null_mut());
        let family = if face.mono() {
            mono().unwrap_or(self.family.get())
        } else {
            self.family.get()
        };
        let style = match face {
            Face::Bold => 1,
            Face::Italic => 2,
            _ => 0,
        };
        GdipCreateFont(family, size as f32, style, UnitPixel, &mut font);
        // Sin el margen que GDI+ suma a cada texto, y contando los espacios del final.
        GdipStringFormatGetGenericTypographic(&mut own);
        GdipCloneStringFormat(own, &mut fmt);
        GdipSetStringFormatFlags(fmt, 0x1000 | 0x800);
        f(font, fmt);
        GdipDeleteStringFormat(fmt);
        GdipDeleteFont(font);
    }
    /// Lo que avanza este texto. Sumar partes da lo mismo que medir el total.
    pub fn advance(&self, s: &str, size: i32) -> f32 {
        self.advance_in(s, size, Face::Plain)
    }
    pub fn advance_in(&self, s: &str, size: i32, face: Face) -> f32 {
        let area = RectF {
            Width: 8000.,
            Height: 200.,
            ..Default::default()
        };
        let mut out = RectF::default();
        unsafe {
            self.exact(size, face, |font, fmt| {
                let text = wide(s);
                let (none, lines) = (null_mut(), null_mut());
                GdipMeasureString(
                    self.g,
                    text.as_ptr(),
                    -1,
                    font,
                    &area,
                    fmt,
                    &mut out,
                    none,
                    lines,
                );
            })
        }
        out.Width
    }
    /// Escribe un renglón desde una posición exacta, para poner un cursor entre sus letras.
    pub fn write(&self, s: &str, at: [f32; 2], size: i32, col: u32) {
        self.write_in(s, at, size, col, Face::Plain)
    }
    pub fn write_in(&self, s: &str, [x, y]: [f32; 2], size: i32, col: u32, face: Face) {
        // Dos letras distintas en un renglón se apoyan en la misma línea.
        let y = match mono().filter(|_| face.mono()) {
            Some(own) => y + (rise(self.family.get()) - rise(own)) * size as f32,
            None => y,
        };
        // La línea donde se apoyan cae en un píxel entero: entre dos, GDI+ sube una palabra y otra no.
        let family = match mono().filter(|_| face.mono()) {
            Some(own) => own,
            None => self.family.get(),
        };
        let foot = rise(family) * size as f32;
        let y = ((y + foot) * self.zoom()).round() / self.zoom() - foot;
        let area = RectF {
            X: x,
            Y: y,
            Width: 8000.,
            Height: size as f32 * 2.,
        };
        unsafe {
            self.exact(size, face, |font, fmt| {
                let mut brush = null_mut();
                GdipCreateSolidFill(col, &mut brush);
                let text = wide(s);
                GdipDrawString(self.g, text.as_ptr(), -1, font, &area, fmt, brush.cast());
                GdipDeleteBrush(brush.cast());
            })
        }
    }
    /// Una imagen que llena su lugar sin deformarse, con las puntas redondas.
    pub fn photo(&self, data: &[u8], [w, h]: [i32; 2], [x, y, cx, cy]: [i32; 4], r: i32) {
        if w < 1 || h < 1 || data.len() != (w * h * 4) as usize {
            return;
        }
        let k = (cx as f32 / w as f32).max(cy as f32 / h as f32);
        let [left, top] = [
            x as f32 + (cx as f32 - w as f32 * k) / 2.,
            y as f32 + (cy as f32 - h as f32 * k) / 2.,
        ];
        unsafe {
            let (mut image, mut brush, mut path) = (null_mut(), null_mut(), null_mut());
            let from = data.as_ptr().cast_mut();
            if GdipCreateBitmapFromScan0(w, h, w * 4, PARGB, from, &mut image) != 0 {
                return;
            }
            if GdipCreateTexture(image.cast(), WrapModeTileFlipXY, &mut brush) == 0 {
                GdipTranslateTextureTransform(brush, left, top, MatrixOrderPrepend);
                GdipScaleTextureTransform(brush, k, k, MatrixOrderPrepend);
                GdipCreatePath(0, &mut path);
                let d = (2 * r).min(cx).min(cy);
                if d > 0 {
                    for (l, t, a) in [
                        (x, y, 180.),
                        (x + cx - d, y, 270.),
                        (x + cx - d, y + cy - d, 0.),
                        (x, y + cy - d, 90.),
                    ] {
                        GdipAddPathArcI(path, l, t, d, d, a, 90.);
                    }
                } else {
                    GdipAddPathRectangleI(path, x, y, cx, cy);
                }
                GdipClosePathFigure(path);
                GdipFillPath(self.g, brush.cast(), path);
                GdipDeletePath(path);
                GdipDeleteBrush(brush.cast());
            }
            GdipDisposeImage(image.cast());
        }
    }
    /// Sombra pegada a lo que ya se dibujó: un texto suelto se lee sobre cualquier fondo.
    pub fn halo(&self, color: u32, radius: i32) {
        let (w, h) = (self.w as usize, self.h as usize);
        let r = radius.max(1) as usize;
        let data = unsafe {
            GdipFlush(self.g, 1);
            std::slice::from_raw_parts_mut(self.bits, w * h * 4)
        };
        let mut soft: Vec<u16> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3].into())
            .collect();
        let mut line = vec![0u16; w.max(h)];
        let mut pass = |soft: &mut [u16], start: usize, step: usize, n: usize| {
            for (i, v) in line[..n].iter_mut().enumerate() {
                *v = soft[start + i * step]
            }
            let mut sum: u32 = line[..r.min(n)].iter().map(|v| u32::from(*v)).sum();
            for i in 0..n {
                sum += line[..n].get(i + r).map_or(0, |v| u32::from(*v));
                soft[start + i * step] = (sum / (2 * r as u32 + 1)) as u16;
                sum -= i.checked_sub(r).map_or(0, |j| u32::from(line[j]))
            }
        };
        for _ in 0..2 {
            for y in 0..h {
                pass(&mut soft, y * w, 1, w)
            }
            for x in 0..w {
                pass(&mut soft, x, w, h)
            }
        }
        let [strong, red, green, blue] = color.to_be_bytes().map(u32::from);
        for (p, soft) in data.as_chunks_mut::<4>().0.iter_mut().zip(soft) {
            // El desenfoque adelgaza las letras: se refuerza para que igual se note.
            let own = (u32::from(soft) * 2).min(255) * strong / 255;
            let under = own * (255 - u32::from(p[3])) / 255;
            for (c, tone) in p.iter_mut().zip([blue, green, red, 255]) {
                *c = (u32::from(*c) + tone * under / 255).min(255) as u8
            }
        }
    }
}
#[test]
fn exact_text_adds_up() {
    init();
    let b = Canvas::new(400, 60);
    for scale in [1., 1.25, 1.5] {
        b.scale(scale);
        let all = b.advance("Comprar pan y queso", 14);
        let parts: f32 = ["Comprar ", "pan ", "y ", "queso"]
            .iter()
            .map(|s| b.advance(s, 14))
            .sum();
        assert!((all - parts).abs() < 2.5, "{all} {parts}");
        assert!(b.advance("a ", 14) > b.advance("a", 14) + 1.);
    }
}
#[test]
fn halo_keeps_the_letters() {
    init();
    let b = Canvas::new(60, 60);
    b.clear();
    b.rect(25, 25, 10, 10, 0, 0xffffffff);
    b.halo(0xc0000000, 4);
    assert_eq!(b.pixel(30, 30), 0xffffffff);
    let near = b.pixel(22, 30) >> 24;
    assert!(near > 30 && b.pixel(2, 2) >> 24 == 0, "{near}");
    assert!(b.pixel(16, 30) >> 24 < near);
}

/// Los iconos son letras de Windows: las de Fluent vienen con el 11 y las de MDL2, con los dos.
/// Un código que falte en una se vería como un cuadrado vacío.
#[test]
fn every_icon_is_in_both_fonts() {
    fn walk(dir: &std::path::Path, out: &mut std::collections::BTreeMap<u16, String>) {
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let path = f.path();
            if path.is_dir() {
                walk(&path, out);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for part in text.split("\\u{").skip(1) {
                let code = part.split('}').next().unwrap_or_default();
                // Los extremos son el rango entero, no un icono.
                match u16::from_str_radix(code, 16) {
                    Result::Ok(c) if c > 0xe000 && c < 0xf8ff => {
                        out.entry(c).or_insert_with(|| path.display().to_string());
                    }
                    _ => {}
                }
            }
        }
    }
    let mut used = Default::default();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut used,
    );
    assert!(used.len() > 100);
    for name in ["Segoe Fluent Icons", "Segoe MDL2 Assets"] {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let face = wide(name);
            let font = CreateFontW(20, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, face.as_ptr());
            SelectObject(dc, font);
            let mut real = [0u16; 64];
            let n = GetTextFaceW(dc, 64, real.as_mut_ptr()) as usize;
            // En Windows 10 la primera no está.
            if real[..n] == face[..] {
                let missing: Vec<_> = used
                    .iter()
                    .filter(|(code, _)| {
                        let mut glyph = 0;
                        GetGlyphIndicesW(dc, *code, 1, &mut glyph, GGI_MARK_NONEXISTING_GLYPHS);
                        glyph == 0xffff
                    })
                    .map(|(code, file)| format!("{code:x}, de {file}"))
                    .collect();
                assert!(missing.is_empty(), "{name} no tiene {missing:#?}");
            }
            DeleteDC(dc);
            DeleteObject(font);
        }
    }
}
