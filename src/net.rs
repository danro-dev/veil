//! Lo poco que VEIL pide por internet: el clima, los calendarios suscritos, la IA y las automatizaciones.
//! Nada de la persona sale solo: cada una está apagada hasta que se la prende o se le da una dirección.
//! Lo único encendido de fábrica es preguntar si salió otra versión de VEIL, y no manda nada.
//! Usa WinHTTP, que ya viene con Windows: valida certificados y respeta el proxy del equipo.
//! Todo bloquea: se llama desde un hilo propio, que al terminar avisa con `events::ready`.
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex, PoisonError,
    },
    time::Duration,
};
use windows_sys::Win32::{Foundation::GetLastError, Networking::WinHttp::*};

/// Lo que se lee de una respuesta si no se dice otra cosa.
const LIMIT: usize = 8 << 20;
/// Comprimida con gzip o deflate.
const PACKED: u32 = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// La dirección no se entiende.
    Address,
    /// `http` hacia un equipo que no es este ni de la red propia.
    Open,
    /// Una prueba quiso salir del equipo.
    Apart,
    Offline,
    Slow,
    /// El certificado no vale.
    Secure,
    Big,
    /// Se pidió parar.
    Stopped,
    Other(u32),
}
impl Error {
    pub fn text(&self) -> String {
        match self {
            Self::Address => tr!("La dirección no es válida").into(),
            Self::Open => tr!("Esa dirección no es segura: tiene que empezar con https").into(),
            Self::Apart => tr!("No disponible en la prueba").into(),
            Self::Offline => tr!("No hay conexión con ese servidor").into(),
            Self::Slow => tr!("El servidor tardó demasiado").into(),
            Self::Secure => tr!("El certificado del servidor no es válido").into(),
            Self::Big => tr!("La respuesta es demasiado grande").into(),
            Self::Stopped => tr!("Cancelado").into(),
            Self::Other(code) => say!(
                "Falló la conexión ({code})",
                "The connection failed ({code})"
            ),
        }
    }
    fn last() -> Self {
        match unsafe { GetLastError() } {
            ERROR_WINHTTP_TIMEOUT => Self::Slow,
            ERROR_WINHTTP_NAME_NOT_RESOLVED
            | ERROR_WINHTTP_CANNOT_CONNECT
            | ERROR_WINHTTP_CONNECTION_ERROR => Self::Offline,
            ERROR_WINHTTP_SECURE_FAILURE => Self::Secure,
            code => Self::Other(code),
        }
    }
}
/// Una dirección separada en partes. Solo `http` y `https`, sin usuario ni clave adentro.
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    /// Con la consulta; empieza siempre con `/`.
    pub path: String,
}
impl Address {
    pub fn parse(url: &str) -> Option<Self> {
        let url = url.trim();
        if url.len() > 4000 || url.contains(|c: char| c.is_control() || c == ' ' || c == '\\') {
            return None;
        }
        let (scheme, rest) = url.split_once("://")?;
        let secure = match scheme.to_ascii_lowercase().as_str() {
            "https" | "webcal" | "webcals" => true,
            "http" => false,
            _ => return None,
        };
        let rest = rest.split('#').next()?;
        let cut = rest.find(['/', '?']).unwrap_or(rest.len());
        let (host, path) = rest.split_at(cut);
        if host.is_empty() || host.contains('@') {
            return None;
        }
        let (name, port) = match host.strip_prefix('[') {
            Some(v6) => {
                let (name, after) = v6.split_once(']')?;
                (format!("[{name}]"), after.strip_prefix(':'))
            }
            None => match host.split_once(':') {
                Some((name, port)) => (name.to_owned(), Some(port)),
                None => (host.to_owned(), None),
            },
        };
        let port = match port {
            Some(p) => p.parse().ok().filter(|p| *p > 0)?,
            None if secure => 443,
            None => 80,
        };
        let fine = |c: char| c.is_alphanumeric() || "-._[]:".contains(c);
        if name.is_empty() || !name.chars().all(fine) {
            return None;
        }
        let path = if path.starts_with('/') {
            path.to_owned()
        } else {
            format!("/{path}")
        };
        Some(Self {
            secure,
            host: name.to_ascii_lowercase(),
            port,
            path,
        })
    }
    /// Este mismo equipo.
    pub fn here(&self) -> bool {
        let h = self.host.trim_matches(['[', ']']);
        h == "localhost"
            || h.ends_with(".localhost")
            || h.parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    }
    /// Este equipo o uno de la red de la casa.
    pub fn near(&self) -> bool {
        let h = self.host.trim_matches(['[', ']']);
        self.here()
            || match h.parse::<std::net::IpAddr>() {
                Ok(std::net::IpAddr::V4(ip)) => ip.is_private() || ip.is_link_local(),
                Ok(std::net::IpAddr::V6(ip)) => {
                    let first = ip.segments()[0];
                    first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
                }
                // «134744072» y «0x08080808» también son direcciones, y de afuera.
                Err(_) => {
                    let number = h.starts_with("0x") || h.bytes().all(|b| b.is_ascii_digit());
                    !h.contains('.') && !number
                        || [".local", ".lan", ".home.arpa"]
                            .iter()
                            .any(|e| h.ends_with(e))
                }
            }
    }
    /// Si VEIL acepta hablar con esa dirección.
    pub fn allowed(&self) -> Result<(), Error> {
        if !self.secure && !self.near() {
            return Err(Error::Open);
        }
        let testing = cfg!(test) || crate::paths::isolated();
        if testing && !self.here() && std::env::var_os("VEIL_RED").is_none() {
            return Err(Error::Apart);
        }
        Ok(())
    }
}
/// Revisa una dirección escrita a mano, para decir el error antes de guardarla.
pub fn check(url: &str) -> Result<Address, Error> {
    let a = Address::parse(url).ok_or(Error::Address)?;
    if !a.secure && !a.near() {
        return Err(Error::Open);
    }
    Ok(a)
}
/// Un texto para ponerlo dentro de una dirección.
pub fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char)
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}
#[derive(Clone)]
pub struct Request {
    method: &'static str,
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    /// Desde qué byte, para seguir una descarga cortada.
    from: u64,
    wait: Duration,
    limit: usize,
    stop: Option<Arc<AtomicBool>>,
    halt: Halt,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    headers: String,
}
impl Reply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.lines().find_map(|l| {
            let (key, value) = l.split_once(':')?;
            key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }
}
impl Request {
    fn new(method: &'static str, url: &str) -> Self {
        Self {
            method,
            url: url.to_owned(),
            headers: vec![],
            body: vec![],
            from: 0,
            wait: Duration::from_secs(20),
            limit: LIMIT,
            stop: None,
            halt: Halt::default(),
        }
    }
    pub fn get(url: &str) -> Self {
        Self::new("GET", url)
    }
    pub fn post(url: &str, body: impl Into<Vec<u8>>) -> Self {
        let mut r = Self::new("POST", url);
        r.body = body.into();
        r
    }
    pub fn json(url: &str, body: &serde_json::Value) -> Self {
        Self::post(url, body.to_string()).with("Content-Type", "application/json")
    }
    /// Una cabecera. Con alguna puesta no se siguen redirecciones: puede llevar una clave.
    pub fn with(mut self, name: &str, value: &str) -> Self {
        let clean = |s: &str| s.replace(|c: char| c.is_control(), "");
        self.headers.push((clean(name), clean(value)));
        self
    }
    /// Cuánto se espera cada paso, no el total.
    pub fn wait(mut self, seconds: u64) -> Self {
        self.wait = Duration::from_secs(seconds);
        self
    }
    /// Pide desde ese byte. No es una cabecera de `with`: una descarga sí sigue redirecciones.
    pub fn from(mut self, byte: u64) -> Self {
        self.from = byte;
        self
    }
    pub fn limit(mut self, bytes: usize) -> Self {
        self.limit = bytes;
        self
    }
    /// Corta la lectura cuando otro hilo lo prende.
    pub fn stop(mut self, flag: &Arc<AtomicBool>) -> Self {
        self.stop = Some(flag.clone());
        self
    }
    /// Como `stop`, pero no espera a que llegue algo: suelta la conexión en el momento.
    pub fn halt(mut self, halt: &Halt) -> Self {
        self.halt = halt.clone();
        self
    }
    pub fn send(self) -> Result<Reply, Error> {
        let mut body = vec![];
        let mut reply = self.stream(|_, part| {
            body.extend_from_slice(part);
            true
        })?;
        reply.body = body;
        Ok(reply)
    }
    /// Entrega la respuesta a medida que llega, con su código. Devolver `false` corta sin error.
    pub fn stream(self, mut each: impl FnMut(u16, &[u8]) -> bool) -> Result<Reply, Error> {
        let to = Address::parse(&self.url).ok_or(Error::Address)?;
        to.allowed()?;
        if crate::paths::tame() {
            return Err(Error::Apart);
        }
        let stopped = || {
            let own = self.stop.as_ref();
            self.halt.raised() || own.is_some_and(|s| s.load(Ordering::Relaxed))
        };
        // Soltar la conexión desde otro hilo también es parar.
        let failed = || {
            let why = Error::last();
            if self.halt.raised() {
                Error::Stopped
            } else {
                why
            }
        };
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let agent = wide(concat!("VEIL/", env!("CARGO_PKG_VERSION")));
        unsafe {
            let session = Handle::new(WinHttpOpen(
                agent.as_ptr(),
                // Este equipo y la red propia no pasan por un proxy, ni se espera a buscarlo.
                if to.near() {
                    WINHTTP_ACCESS_TYPE_NO_PROXY
                } else {
                    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
                },
                null(),
                null(),
                0,
            ))?;
            let ms = self.wait.as_millis().min(600_000) as i32;
            let first = ms.min(15_000);
            WinHttpSetTimeouts(session.0, first, first, ms, ms);
            let host = to.host.trim_matches(['[', ']']);
            let link = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), to.port, 0))?;
            let request = Handle::new(WinHttpOpenRequest(
                link.0,
                wide(self.method).as_ptr(),
                wide(&to.path).as_ptr(),
                null(),
                null(),
                null(),
                if to.secure { WINHTTP_FLAG_SECURE } else { 0 },
            ))?;
            let request = self.halt.lend(request)?;
            let set = |option: u32, value: u32| {
                WinHttpSetOption(request.0, option, (&value as *const u32).cast(), 4);
            };
            // Comprimida, la mitad de una respuesta empezaría en otro lado.
            if self.from == 0 {
                set(WINHTTP_OPTION_DECOMPRESSION, PACKED)
            }
            // Ni galletas ni la sesión de Windows: el servidor solo ve lo que se le manda.
            set(
                WINHTTP_OPTION_DISABLE_FEATURE,
                WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
            );
            if !self.headers.is_empty() {
                set(
                    WINHTTP_OPTION_REDIRECT_POLICY,
                    WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
                )
            }
            let from = (self.from > 0).then(|| ("Range".into(), format!("bytes={}-", self.from)));
            for (name, value) in self.headers.iter().chain(&from) {
                WinHttpAddRequestHeaders(
                    request.0,
                    wide(&format!("{name}: {value}")).as_ptr(),
                    u32::MAX,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                );
            }
            let size = self.body.len() as u32;
            let data = if size == 0 {
                null()
            } else {
                self.body.as_ptr().cast()
            };
            if stopped() {
                return Err(Error::Stopped);
            }
            if WinHttpSendRequest(request.0, null(), 0, data, size, size, 0) == 0
                || WinHttpReceiveResponse(request.0, null_mut()) == 0
            {
                return Err(failed());
            }
            let (mut status, mut four) = (0u32, 4u32);
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status as *mut u32).cast(),
                &mut four,
                null_mut(),
            );
            let mut reply = Reply {
                status: status as u16,
                headers: headers(request.0),
                ..Default::default()
            };
            let mut buffer = vec![0u8; 16 << 10];
            let mut total = 0;
            loop {
                if stopped() {
                    return Err(Error::Stopped);
                }
                // Leer de una vez espera a llenar el buffer: una respuesta que llega de a poco no
                // se vería hasta el final. Se pide solo lo que ya está.
                let (mut there, mut read) = (0, 0);
                if WinHttpQueryDataAvailable(request.0, &mut there) == 0 {
                    return Err(failed());
                }
                if there > 0
                    && WinHttpReadData(
                        request.0,
                        buffer.as_mut_ptr().cast(),
                        there.min(buffer.len() as u32),
                        &mut read,
                    ) == 0
                {
                    return Err(failed());
                }
                if read == 0 {
                    break;
                }
                total += read as usize;
                if total > self.limit {
                    return Err(Error::Big);
                }
                if !each(reply.status, &buffer[..read as usize]) {
                    break;
                }
            }
            reply.body = vec![];
            Ok(reply)
        }
    }
}
unsafe fn headers(request: *mut c_void) -> String {
    let mut size = 0;
    let ask = |to: *mut c_void, size: &mut u32| unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_RAW_HEADERS_CRLF,
            null(),
            to,
            size,
            null_mut(),
        )
    };
    ask(null_mut(), &mut size);
    let mut text = vec![0u16; size as usize / 2 + 1];
    if size == 0 || ask(text.as_mut_ptr().cast(), &mut size) == 0 {
        return String::new();
    }
    String::from_utf16_lossy(&text[..size as usize / 2])
}
struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Result<Self, Error> {
        if h.is_null() {
            Err(Error::last())
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
/// Corta un pedido desde otro hilo, aunque esté esperando a un servidor que no contesta.
#[derive(Clone, Default)]
pub struct Halt(Arc<(Mutex<Held>, Condvar)>);
#[derive(Default)]
struct Held {
    raised: bool,
    /// El pedido en curso. Lo cierra quien lo saca de acá: nunca dos veces.
    request: usize,
}
impl Halt {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0 .0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn raise(&self) {
        let request = {
            let mut own = self.held();
            own.raised = true;
            std::mem::take(&mut own.request)
        };
        self.0 .1.notify_all();
        if request != 0 {
            unsafe {
                WinHttpCloseHandle(request as *mut c_void);
            }
        }
    }
    /// Espera entre un pedido y otro. Devuelve si hay que parar.
    pub fn rest(&self, time: Duration) -> bool {
        let wait = self
            .0
             .1
            .wait_timeout_while(self.held(), time, |own| !own.raised);
        let (own, _) = wait.unwrap_or_else(PoisonError::into_inner);
        own.raised
    }
    pub fn raised(&self) -> bool {
        self.held().raised
    }
    fn lend(&self, request: Handle) -> Result<Lent, Error> {
        let mut own = self.held();
        if own.raised {
            return Err(Error::Stopped);
        }
        let raw = request.0;
        std::mem::forget(request);
        own.request = raw as usize;
        Ok(Lent(raw, self.clone()))
    }
}
struct Lent(*mut c_void, Halt);
impl Drop for Lent {
    fn drop(&mut self) {
        let ours = {
            let mut own = self.1.held();
            let ours = own.request == self.0 as usize;
            if ours {
                own.request = 0
            }
            ours
        };
        if ours {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}
/// Junta trozos en renglones enteros. Un corte puede caer en medio de una letra: se separa por bytes.
#[derive(Default)]
pub struct Lines(Vec<u8>);
impl Lines {
    pub fn feed(&mut self, part: &[u8]) -> Vec<String> {
        self.0.extend_from_slice(part);
        let mut out = vec![];
        while let Some(end) = self.0.iter().position(|b| *b == b'\n') {
            let line: Vec<_> = self.0.drain(..=end).collect();
            out.push(String::from_utf8_lossy(&line).trim_end().to_owned())
        }
        // Un renglón sin fin no puede crecer para siempre.
        if self.0.len() > 1 << 20 {
            self.0.clear()
        }
        out
    }
}
#[cfg(any(test, debug_assertions))]
pub mod mock {
    //! Un servidor en este equipo que contesta lo que se le dice, para probar sin salir a internet.
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::mpsc::{channel, Receiver},
    };
    /// Contesta en orden cada respuesta entera (`HTTP/1.1 200 OK…`) y devuelve lo que le pidieron.
    pub fn serve(replies: Vec<String>) -> (String, Receiver<String>) {
        serve_when(move |_| replies)
    }
    /// Lo mismo con respuestas que se arman en el hilo del servidor, sabiendo su dirección.
    pub fn serve_when(
        make: impl FnOnce(&str) -> Vec<String> + Send + 'static,
    ) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = channel();
        let base = url.clone();
        std::thread::spawn(move || {
            for reply in make(&base) {
                let Ok((mut s, _)) = listener.accept() else {
                    return;
                };
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let (mut all, mut part) = (vec![], [0; 4096]);
                loop {
                    let text = String::from_utf8_lossy(&all).into_owned();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let size = head
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .and_then(|n| n.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if body.len() >= size {
                            break;
                        }
                    }
                    match s.read(&mut part) {
                        Ok(n) if n > 0 => all.extend_from_slice(&part[..n]),
                        _ => break,
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&all).into_owned());
                let _ = s.write_all(reply.as_bytes());
            }
        });
        (url, rx)
    }
    /// Contesta un pedido de a trozos, con una pausa entre uno y otro, y corta. Devuelve lo pedido.
    pub fn drip(parts: Vec<Vec<u8>>, gap: std::time::Duration) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut part = [0; 16 << 10];
            let n = s.read(&mut part).unwrap_or(0);
            let _ = tx.send(String::from_utf8_lossy(&part[..n]).into_owned());
            for p in parts {
                if s.write_all(&p).and_then(|_| s.flush()).is_err() {
                    return;
                }
                std::thread::sleep(gap)
            }
        });
        (url, rx)
    }
    /// Contesta cada pedido con los bytes que arme `answer` al leerlo, mientras dure la prueba.
    pub fn host(
        mut answer: impl FnMut(&str) -> Vec<u8> + Send + 'static,
    ) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { return };
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let (mut all, mut part) = (vec![], [0; 4096]);
                while !all.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut part) {
                        Ok(n) if n > 0 => all.extend_from_slice(&part[..n]),
                        _ => break,
                    }
                }
                let ask = String::from_utf8_lossy(&all).into_owned();
                let _ = s.write_all(&answer(&ask));
                if tx.send(ask).is_err() {
                    return;
                }
            }
        });
        (url, rx)
    }
    /// Una respuesta con cuerpo.
    pub fn reply(status: u16, kind: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status} OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }
}
#[test]
fn addresses() {
    let a = Address::parse("https://Ejemplo.com/a?b=1#c").unwrap();
    assert_eq!(
        (a.secure, a.host.as_str(), a.port, a.path.as_str()),
        (true, "ejemplo.com", 443, "/a?b=1")
    );
    assert_eq!(Address::parse("webcal://x.com?y").unwrap().path, "/?y");
    for near in [
        "http://localhost:11434",
        "http://127.0.0.1",
        "http://[::1]:5678/x",
        "http://192.168.1.20:5678",
        "http://nas.local",
        "http://servidor:80",
        "http://10.0.0.3",
    ] {
        assert!(check(near).is_ok(), "{near}")
    }
    for open in [
        "http://ejemplo.com",
        "http://8.8.8.8",
        "http://172.32.0.1",
        "http://134744072",
        "http://0x08080808",
    ] {
        assert_eq!(check(open), Err(Error::Open), "{open}")
    }
    for bad in [
        "",
        "ejemplo.com",
        "ftp://x.com",
        "file:///c:/x",
        "https://",
        "https://ana:clave@x.com",
        "https://x.com:0",
        "https://x.com:99999",
        "https://x.com/a b",
        "https://x.com/\r\nHost: y",
        "javascript:alert(1)",
    ] {
        assert_eq!(check(bad), Err(Error::Address), "{bad}")
    }
    // Las pruebas no salen del equipo.
    assert_eq!(
        Request::get("https://ejemplo.com").send(),
        Err(Error::Apart)
    );
    assert_eq!(encode("Córdoba, AR"), "C%C3%B3rdoba%2C%20AR");
}
#[test]
fn asks_and_reads() {
    let (url, asked) = mock::serve(vec![
        mock::reply(200, "application/json", "{\"a\":1}"),
        mock::reply(404, "text/plain", "no está"),
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
        mock::reply(200, "text/plain", &"x".repeat(5000)),
    ]);
    let r = Request::json(&format!("{url}/v1?x=1"), &serde_json::json!({"q": "ñ"}))
        .with("X-Key", "abc\r\nEvil: 1")
        .send()
        .unwrap();
    assert!(r.ok());
    assert_eq!(r.json().unwrap()["a"], 1);
    assert_eq!(r.header("content-type"), Some("application/json"));
    let seen = asked.recv().unwrap();
    assert!(seen.starts_with("POST /v1?x=1 HTTP/1.1"), "{seen}");
    assert!(
        seen.contains("X-Key: abcEvil: 1") && seen.ends_with("{\"q\":\"ñ\"}"),
        "{seen}"
    );
    let r = Request::get(&url).send().unwrap();
    assert_eq!((r.status, r.text().as_str()), (404, "no está"));
    // Con una clave puesta no se va a otro servidor.
    assert_eq!(
        Request::get(&url).with("X-Key", "a").send().unwrap().status,
        302
    );
    assert_eq!(Request::get(&url).limit(100).send(), Err(Error::Big));
    assert_eq!(
        Request::get("http://127.0.0.1:1")
            .wait(3)
            .send()
            .map(|r| r.status),
        Err(Error::Offline)
    );
}
#[test]
fn splits_lines() {
    let mut l = Lines::default();
    let text = "data: ñandú\r\n\r\ndata: b".as_bytes();
    assert!(l.feed(&text[..7]).is_empty());
    assert_eq!(l.feed(&text[7..]), ["data: ñandú", ""]);
    assert_eq!(l.feed(b"\n"), ["data: b"]);
}
#[test]
fn arrives_little_by_little_and_lets_go() {
    use std::time::Instant;
    let head =
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
    let chunk = |t: &str| format!("{:x}\r\n{t}\r\n", t.len()).into_bytes();
    let gap = Duration::from_millis(250);
    let parts = vec![
        head.to_vec(),
        chunk("uno\n"),
        chunk("dos\n"),
        chunk("tres\n"),
        b"0\r\n\r\n".to_vec(),
    ];
    let (url, _) = mock::drip(parts, gap);
    let (start, mut seen) = (Instant::now(), vec![]);
    let r = Request::get(&url).stream(|_, part| {
        seen.push((String::from_utf8_lossy(part).into_owned(), start.elapsed()));
        true
    });
    assert!(r.unwrap().ok());
    assert_eq!(
        seen.iter().map(|s| s.0.as_str()).collect::<String>(),
        "uno\ndos\ntres\n"
    );
    // Cada trozo se vio cuando llegó, no todos juntos al final.
    assert!(seen.len() == 3 && seen[2].1 - seen[0].1 > gap, "{seen:?}");

    // Un servidor que no dice nada más: parar no espera a que venza el tiempo.
    let (url, _) = mock::drip(vec![head.to_vec(), chunk("uno\n")], Duration::from_secs(20));
    let halt = Halt::default();
    let other = halt.clone();
    let start = Instant::now();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        other.raise()
    });
    let r = Request::get(&url).wait(15).halt(&halt).stream(|_, _| true);
    assert_eq!(r, Err(Error::Stopped));
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    // Una vez levantado no empieza ningún otro.
    assert_eq!(Request::get(&url).halt(&halt).send(), Err(Error::Stopped));
}
