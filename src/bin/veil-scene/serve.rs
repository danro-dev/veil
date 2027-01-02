//! Lo que la página puede pedir: los archivos de su carpeta y los que eligió la persona.
use crate::scene;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

/// Un sitio por escena: ninguna puede leer lo que guardó otra.
pub fn home(id: &str) -> String {
    format!("https://{id}.escena.veil/")
}
/// Prefijo de los archivos elegidos: la página ve esto, nunca la ruta del equipo.
pub const CHOSEN: &str = "_elegido/";
/// Lo más que se entrega de una vez. Un video se pide por partes.
const PART: u64 = 4 << 20;
/// Sin red, sin formularios y sin otros orígenes, aunque el filtro de pedidos fallara.
const POLICY: &str = "default-src 'self' data: blob: 'unsafe-inline' 'unsafe-eval'; \
    connect-src 'self' data: blob:; form-action 'none'; base-uri 'self'; object-src 'none'";
/// Con los clics encendidos, una página podría pedir esto sin preguntarle a nadie.
const REFUSED: &str =
    "clipboard-read=(), clipboard-write=(), fullscreen=(), picture-in-picture=(), \
    camera=(), microphone=(), geolocation=(), display-capture=()";

pub struct Answer {
    pub code: i32,
    pub reason: &'static str,
    pub headers: String,
    pub body: Vec<u8>,
}
fn refuse(code: i32, reason: &'static str) -> Answer {
    Answer {
        code,
        reason,
        headers: String::new(),
        body: vec![],
    }
}
fn kind(path: &Path) -> &'static str {
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    match ext.to_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "gltf" => "model/gltf+json",
        "glb" => "model/gltf-binary",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" | "cur" => "image/x-icon",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wasm" => "application/wasm",
        _ => "text/plain; charset=utf-8",
    }
}
pub fn decoded(text: &str) -> Option<String> {
    let mut out = vec![];
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        out.push(if b == b'%' {
            let pair = [bytes.next()?, bytes.next()?];
            u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?
        } else {
            b
        })
    }
    String::from_utf8(out).ok()
}
/// La dirección de un archivo de la escena: su nombre puede llevar espacios, acentos o un `#`.
pub fn address(id: &str, path: &str) -> String {
    let mut out = home(id);
    for b in path.replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            out.push(b as char)
        } else {
            out.push_str(&format!("%{b:02X}"))
        }
    }
    out
}
/// Principio y fin pedidos, dentro del archivo y sin pasar del tope.
fn part(range: Option<&str>, size: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some(range) = range.and_then(|r| r.trim().strip_prefix("bytes=")) else {
        return Ok((size > PART).then_some((0, PART - 1)));
    };
    let (a, b) = range
        .split(',')
        .next()
        .and_then(|r| r.split_once('-'))
        .ok_or(())?;
    let (from, to) = match (a.trim().parse::<u64>(), b.trim().parse::<u64>()) {
        (Ok(a), Ok(b)) => (a, b),
        (Ok(a), Err(_)) => (a, u64::MAX),
        (Err(_), Ok(last)) => (size.saturating_sub(last), u64::MAX),
        _ => return Err(()),
    };
    let to = to
        .min(size.saturating_sub(1))
        .min(from.saturating_add(PART - 1));
    (from <= to && from < size)
        .then_some(Some((from, to)))
        .ok_or(())
}
/// Responde un pedido. `chosen` da el archivo que la persona eligió para una opción.
pub fn answer(
    home: &str,
    dir: &Path,
    chosen: &dyn Fn(&str) -> Option<PathBuf>,
    uri: &str,
    range: Option<&str>,
) -> Answer {
    let Some(rest) = uri.strip_prefix(home) else {
        return refuse(403, "Bloqueado");
    };
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let path = match rest.strip_prefix(CHOSEN) {
        Some(id) => chosen(id),
        None => decoded(rest)
            .and_then(|p| scene::inside(&p))
            .map(|p| dir.join(p)),
    };
    let Some(path) = path else {
        return refuse(403, "Bloqueado");
    };
    let read = || -> std::io::Result<Answer> {
        let mut file = File::open(&path)?;
        let size = file.metadata()?.len();
        let Ok(part) = part(range, size) else {
            let mut no = refuse(416, "Rango inválido");
            no.headers = format!("Content-Range: bytes */{size}");
            return Ok(no);
        };
        let (from, to) = part.unwrap_or((0, size.saturating_sub(1)));
        file.seek(SeekFrom::Start(from))?;
        let mut body = vec![];
        file.take(if size == 0 { 0 } else { to - from + 1 })
            .read_to_end(&mut body)?;
        let mut headers = format!(
            "Content-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\n\
             Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
             Content-Security-Policy: {POLICY}\r\nPermissions-Policy: {REFUSED}",
            kind(&path),
            body.len()
        );
        if part.is_some() {
            headers.push_str(&format!("\r\nContent-Range: bytes {from}-{to}/{size}"))
        }
        let (code, reason) = if part.is_some() {
            (206, "Partial Content")
        } else {
            (200, "OK")
        };
        Ok(Answer {
            code,
            reason,
            headers,
            body,
        })
    };
    read().unwrap_or_else(|_| refuse(404, "No está"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_its_own_files() {
        let dir = std::env::temp_dir().join(format!("veil-sirve-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("adentro")).unwrap();
        std::fs::write(dir.join("adentro/index.html"), "<p>").unwrap();
        std::fs::write(dir.join("secreto.txt"), "no").unwrap();
        let photo = dir.join("secreto.txt");
        let chosen = |id: &str| (id == "foto").then(|| photo.clone());
        let ask = |uri: &str| answer(&home("uno"), &dir.join("adentro"), &chosen, uri, None);
        let page = ask("https://uno.escena.veil/index.html?x=1#a");
        assert_eq!((page.code, page.body.as_slice()), (200, b"<p>".as_slice()));
        assert!(page.headers.contains("default-src 'self'"));
        assert_eq!(ask("https://uno.escena.veil/_elegido/foto?3").body, b"no");
        for bad in [
            "https://example.com/",
            "https://uno.escena.veil.example.com/index.html",
            "http://uno.escena.veil/index.html",
            "file:///C:/Windows/win.ini",
            "https://dos.escena.veil/index.html",
            "https://uno.escena.veil/../secreto.txt",
            "https://uno.escena.veil/%2e%2e/secreto.txt",
            "https://uno.escena.veil/..%5csecreto.txt",
            "https://uno.escena.veil/C:/Windows/win.ini",
            "https://uno.escena.veil/_elegido/otra",
        ] {
            assert_eq!(ask(bad).code, 403, "{bad}");
        }
        assert_eq!(ask("https://uno.escena.veil/falta.js").code, 404);
        // Un nombre raro llega igual.
        std::fs::write(dir.join("adentro/año #1.html"), "1").unwrap();
        let odd = address("uno", "año #1.html");
        assert_eq!(odd, "https://uno.escena.veil/a%C3%B1o%20%231.html");
        assert_eq!(ask(&odd).body, b"1");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn parts_of_a_video() {
        assert_eq!(part(None, 100), Ok(None));
        assert_eq!(part(None, PART * 3), Ok(Some((0, PART - 1))));
        assert_eq!(part(Some("bytes=0-"), 100), Ok(Some((0, 99))));
        assert_eq!(part(Some("bytes=10-19"), 100), Ok(Some((10, 19))));
        assert_eq!(part(Some("bytes=-5"), 100), Ok(Some((95, 99))));
        assert_eq!(part(Some("bytes=100-"), 100), Err(()));
        assert_eq!(part(Some("bytes=0-"), 0), Err(()));
        assert_eq!(part(Some("bytes=x"), 100), Err(()));
        let big = part(Some("bytes=5-"), PART * 9).unwrap().unwrap();
        assert_eq!(big, (5, PART + 4));
    }
}
