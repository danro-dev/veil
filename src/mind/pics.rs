//! Las imágenes que acompañan a una pregunta: pegadas, elegidas o arrastradas. Se achican antes de
//! mandarlas, que es lo que los servicios hacen igual, y viven solo en la memoria.
use crate::library;
use std::{
    path::Path,
    ptr::null_mut,
    sync::{
        mpsc::{channel, Receiver},
        Arc,
    },
};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::*,
    System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    },
};

/// Lado más largo de lo que se manda: más grande no se ve mejor y cuesta más.
const MOST: u32 = 1568;
/// Y de la que se dibuja en la conversación.
const SMALL: u32 = 420;
/// Cuántas van en una pregunta.
pub const COUNT: usize = 4;
/// Un mapa de bits de Windows.
const BITMAP_KIND: u32 = 2;

/// Una imagen lista para mandar y su miniatura.
#[derive(Clone, Debug, PartialEq)]
pub struct Pic {
    pub name: String,
    pub jpeg: Arc<Vec<u8>>,
    pub size: [i32; 2],
    pub small: Arc<Vec<u8>>,
}
type Raw = ([i32; 2], Vec<u8>);
/// Promedia cuadritos: alcanza para achicar varias veces sin que se vea dentado.
fn shrink([w, h]: [i32; 2], data: &[u8], most: u32) -> Raw {
    let k = (most as f32 / w.max(h).max(1) as f32).min(1.);
    let to = |v: i32| ((v as f32 * k).round() as i32).max(1);
    let (nw, nh) = (to(w), to(h));
    if (nw, nh) == (w, h) {
        return ([w, h], data.to_vec());
    }
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    let span = |i: i32, n: i32, of: i32| {
        let from = (i64::from(i) * i64::from(of) / i64::from(n)) as usize;
        let end = (i64::from(i + 1) * i64::from(of) / i64::from(n)) as usize;
        from..end.max(from + 1)
    };
    for y in 0..nh {
        for x in 0..nw {
            let (mut sum, mut n) = ([0u32; 4], 0);
            for sy in span(y, nh, h) {
                for sx in span(x, nw, w) {
                    let at = (sy * w as usize + sx) * 4;
                    for (s, v) in sum.iter_mut().zip(&data[at..at + 4]) {
                        *s += u32::from(*v)
                    }
                    n += 1
                }
            }
            out.extend(sum.map(|s| (s / n) as u8))
        }
    }
    ([nw, nh], out)
}
impl Pic {
    fn new(name: String, (size, mut data): Raw) -> Option<Self> {
        // Lo transparente se manda sobre blanco: el JPEG no tiene fondo propio.
        for p in data.as_chunks_mut::<4>().0 {
            let back = 255 - p[3];
            for c in &mut p[..3] {
                *c = c.saturating_add(back)
            }
            p[3] = 255
        }
        let (size, data) = shrink(size, &data, MOST);
        let jpeg = library::jpeg(size, &data)?;
        let (size, small) = shrink(size, &data, SMALL);
        Some(Self {
            name,
            jpeg: Arc::new(jpeg),
            size,
            small: Arc::new(small),
        })
    }
    /// En base64 con las letras de siempre, que es como viaja.
    pub fn coded(&self) -> String {
        let all = crate::seal::encode(&self.jpeg);
        let mut all: String = all
            .chars()
            .map(|c| match c {
                '-' => '+',
                '_' => '/',
                c => c,
            })
            .collect();
        while !all.len().is_multiple_of(4) {
            all.push('=')
        }
        all
    }
    #[cfg(any(test, debug_assertions))]
    pub fn sample(name: &str, [w, h]: [i32; 2]) -> Self {
        let data = crate::draw::sample_photo([w, h]);
        Self {
            name: name.into(),
            jpeg: Arc::new(vec![0xff, 0xd8, 0xff]),
            size: [w, h],
            small: Arc::new(data),
        }
    }
}
/// Si ese archivo es una imagen que se sabe leer.
pub fn is(path: &Path) -> bool {
    let end = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    library::KINDS.iter().any(|k| k.eq_ignore_ascii_case(end)) || end.eq_ignore_ascii_case("gif")
}
pub type Taking = Receiver<Option<Pic>>;
fn aside(dock: isize, work: impl FnOnce() -> Option<Pic> + Send + 'static) -> Taking {
    let (tx, back) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
        crate::events::ready(dock)
    });
    back
}
/// Lee una imagen en otro hilo: una foto grande tarda.
pub fn file(path: &Path, dock: isize) -> Taking {
    let path = path.to_owned();
    aside(dock, move || {
        let name = path.file_name()?.to_string_lossy().into_owned();
        Pic::new(name, library::open(&path, MOST)?)
    })
}
/// Hay una imagen copiada.
pub fn copied() -> bool {
    unsafe { IsClipboardFormatAvailable(BITMAP_KIND) != 0 }
}
/// La imagen copiada. Los píxeles se leen acá, con el portapapeles abierto, y el resto aparte.
pub fn paste(owner: HWND, dock: isize) -> Option<Taking> {
    let raw = unsafe {
        if OpenClipboard(owner) == 0 {
            return None;
        }
        let raw = pixels(GetClipboardData(BITMAP_KIND));
        CloseClipboard();
        raw
    }?;
    Some(aside(dock, move || {
        Pic::new(tr!("Imagen copiada").into(), raw)
    }))
}
/// El mapa de bits es del portapapeles: se lee y no se borra.
unsafe fn pixels(h: HBITMAP) -> Option<Raw> {
    let mut b = BITMAP::default();
    GetObjectW(
        h,
        size_of::<BITMAP>() as i32,
        (&mut b as *mut BITMAP).cast(),
    );
    let (w, tall) = (b.bmWidth, b.bmHeight);
    if !(1..=16_000).contains(&w) || !(1..=16_000).contains(&tall) {
        return None;
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -tall;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut data = vec![0u8; w as usize * tall as usize * 4];
    let dc = GetDC(null_mut());
    let ok = GetDIBits(
        dc,
        h,
        0,
        tall as u32,
        data.as_mut_ptr().cast(),
        &mut info,
        DIB_RGB_COLORS,
    );
    ReleaseDC(null_mut(), dc);
    // Lo que copian las capturas no trae transparencia: viene en cero.
    data.as_chunks_mut::<4>()
        .0
        .iter_mut()
        .for_each(|p| p[3] = 255);
    (ok != 0).then_some(([w, tall], data))
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn pictures_are_made_small() {
        let data: Vec<u8> = (0..3000 * 1000)
            .flat_map(|i| [(i % 3000 / 12) as u8, 90, 0, 255])
            .collect();
        let pic = Pic::new("a.png".into(), ([3000, 1000], data)).unwrap();
        assert_eq!(pic.size, [420, 140]);
        assert_eq!(pic.small.len(), 420 * 140 * 4);
        // De izquierda a derecha se pone azul: el promedio lo conserva.
        assert!(pic.small[0] < 5 && pic.small[419 * 4] > 240 && pic.small[1] == 90);
        assert!(pic.jpeg.starts_with(&[0xff, 0xd8]) && pic.jpeg.len() < 400_000);
        let text = pic.coded();
        assert!(text.len().is_multiple_of(4) && !text.contains(['-', '_']));
        // Lo transparente queda blanco, no negro.
        let clear = Pic::new("b.png".into(), ([2, 2], vec![0; 16])).unwrap();
        assert_eq!(clear.small.as_slice(), [255; 16]);
        assert!(is(Path::new("x.PNG")) && is(Path::new("x.webp")) && !is(Path::new("x.txt")));
    }
}
