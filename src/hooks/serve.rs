//! El buzón: un servidor HTTP mínimo para que otros programas de este equipo le avisen a VEIL.
//! Escucha solo en 127.0.0.1 y pide una ficha en cada pedido. Todo lo que llega se trata como
//! hostil: una página web abierta en el navegador también puede intentar llamarlo.
use super::post::{self, Going, Notice};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::{Duration, Instant},
};

const HEAD: usize = 8 << 10;
const BODY: usize = 64 << 10;
/// Conexiones a la vez.
const CROWD: usize = 8;
/// Avisos por minuto, y pedidos de cualquier clase.
const PER_MINUTE: usize = 60;
const KNOCKS: usize = 600;
/// Lo que puede tardar un pedido entero: uno que llega de a una letra no ocupa el lugar.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq)]
pub enum Post {
    News(Notice),
    Live(Going),
}
/// Una ficha nueva, al azar de Windows. Nada si no lo dio.
pub fn token() -> Option<String> {
    let data = crate::seal::random()?;
    let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
    Some(format!("veil_{hex}"))
}
/// Compara sin cortar en la primera diferencia: el tiempo no dice cuántas letras acertó.
fn same(a: &[u8], b: &[u8]) -> bool {
    let mut odd = a.len() ^ b.len();
    for (i, x) in a.iter().enumerate() {
        odd |= (x ^ b.get(i % b.len().max(1)).unwrap_or(&0)) as usize
    }
    std::hint::black_box(odd) == 0
}
/// Lo que no se acepta: código y explicación, en inglés como todo lo que lee un programa.
type No = (u16, &'static str);

struct Head {
    method: String,
    path: String,
    lines: Vec<(String, String)>,
}
impl Head {
    fn parse(data: &[u8]) -> Result<Self, No> {
        const BAD: No = (400, "malformed request");
        let text = std::str::from_utf8(data).map_err(|_| BAD)?;
        let mut lines = text.split("\r\n");
        let mut first = lines.next().ok_or(BAD)?.split(' ');
        let mut word = || first.next().filter(|w| !w.is_empty()).ok_or(BAD);
        let (method, path, version) = (word()?, word()?, word()?);
        if first.next().is_some() || !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
            return Err(BAD);
        }
        let mut out = Self {
            method: method.into(),
            path: path.split('?').next().unwrap_or_default().into(),
            lines: vec![],
        };
        for l in lines.filter(|l| !l.is_empty()) {
            // Un renglón que sigue al anterior o un espacio antes de los dos puntos se usan para
            // que dos programas entiendan cosas distintas.
            let (key, value) = l.split_once(':').ok_or(BAD)?;
            let fine = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
            if key.is_empty() || !key.chars().all(fine) || value.contains(char::is_control) {
                return Err(BAD);
            }
            out.lines
                .push((key.to_ascii_lowercase(), value.trim().into()))
        }
        Ok(out)
    }
    /// El valor de una cabecera. Repetida no se sabe cuál vale.
    fn get(&self, name: &str) -> Result<Option<&str>, No> {
        let mut all = self.lines.iter().filter(|l| l.0 == name);
        let first = all.next().map(|l| l.1.as_str());
        if all.next().is_some() {
            return Err((400, "repeated header"));
        }
        Ok(first)
    }
}
/// Si el pedido puede entrar. El nombre del equipo se revisa porque una página puede hacer que el
/// suyo apunte a 127.0.0.1; el origen, porque el navegador siempre dice quién llama.
fn admit(h: &Head, port: u16, token: &str) -> Result<(), No> {
    let host = h.get("host")?.unwrap_or_default().to_ascii_lowercase();
    let name = host.strip_suffix(&format!(":{port}")).unwrap_or(&host);
    // El tercero es como llega un contenedor de Docker de este mismo equipo.
    if !matches!(name, "127.0.0.1" | "localhost" | "host.docker.internal") {
        return Err((421, "this address is only for programs on this computer"));
    }
    if h.get("origin")?.is_some() || h.lines.iter().any(|l| l.0 == "sec-fetch-site") {
        return Err((403, "web pages are not allowed"));
    }
    let sent = h.get("authorization")?.unwrap_or_default();
    let sent = match sent.split_once(' ') {
        Some((kind, value)) if kind.eq_ignore_ascii_case("bearer") => value.trim(),
        _ => "",
    };
    if token.is_empty() || !same(sent.as_bytes(), token.as_bytes()) {
        return Err((401, "missing or wrong token"));
    }
    Ok(())
}
/// Qué hacer con un pedido ya admitido. Nada: solo se contesta que anda.
fn sort(h: &Head, body: &[u8]) -> Result<Option<Post>, No> {
    let known = ["/v1/ping", "/v1/news", "/v1/live", "/v1/claude"];
    if !known.contains(&h.path.as_str()) {
        return Err((404, "unknown address: use /v1/news, /v1/live or /v1/ping"));
    }
    if h.path == "/v1/ping" {
        return if h.method == "GET" {
            Ok(None)
        } else {
            Err((405, "use GET"))
        };
    }
    if h.method != "POST" {
        return Err((405, "use POST"));
    }
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| (400, "the body is not valid JSON"))?;
    let bad = |why| (422, why);
    if h.path == "/v1/live" {
        return post::live(&v).map(Post::Live).map(Some).map_err(bad);
    }
    // Un gancho de Claude Code manda lo suyo tal cual, sin que se pueda elegir la forma.
    if h.path == "/v1/claude" || v["hook_event_name"].is_string() {
        return post::claude(&v).map(|n| n.map(Post::News)).map_err(bad);
    }
    post::news(&v).map(Post::News).map(Some).map_err(bad)
}
/// Cuántas veces pasó algo en el último minuto.
#[derive(Default)]
struct Pace(Mutex<Vec<Instant>>);
impl Pace {
    fn allow(&self, most: usize, now: Instant) -> bool {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|t| now.duration_since(*t).as_secs() < 60);
        let ok = all.len() < most;
        if ok {
            all.push(now)
        }
        ok
    }
}
fn name(code: u16) -> &'static str {
    match code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Content Too Large",
        421 => "Misdirected Request",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        _ => "Service Unavailable",
    }
}
fn answer(s: &mut TcpStream, code: u16, body: &str) {
    let extra = match code {
        401 => "WWW-Authenticate: Bearer\r\n",
        429 => "Retry-After: 60\r\n",
        _ => "",
    };
    let text = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\n{extra}Connection: close\r\n\r\n{body}",
        name(code),
        body.len()
    );
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = s.write_all(text.as_bytes());
    let _ = s.flush();
}
fn refuse(s: &mut TcpStream, (code, why): No) {
    answer(
        s,
        code,
        &serde_json::json!({"ok": false, "error": why}).to_string(),
    );
    drain(s, 200)
}
/// Cerrar con algo sin leer corta la conexión antes de que el otro vea la respuesta.
fn drain(s: &mut TcpStream, ms: u64) {
    let _ = s.shutdown(std::net::Shutdown::Write);
    let _ = s.set_read_timeout(Some(Duration::from_millis(ms)));
    let (mut rest, until) = ([0; 4096], Instant::now() + Duration::from_millis(ms * 3));
    while Instant::now() < until && s.read(&mut rest).is_ok_and(|n| n > 0) {}
}
struct Door {
    port: u16,
    token: String,
    crowd: AtomicUsize,
    posts: Pace,
    knocks: Pace,
    stop: AtomicBool,
}
impl Door {
    /// Lee un pedido entero antes de que se acabe la paciencia.
    fn read(&self, s: &mut TcpStream) -> Result<Option<Post>, No> {
        let end = Instant::now() + PATIENCE;
        let mut data = vec![];
        let more = |s: &mut TcpStream, data: &mut Vec<u8>| -> Result<(), No> {
            const LATE: No = (408, "too slow");
            let left = end.saturating_duration_since(Instant::now());
            if left < Duration::from_millis(5) {
                return Err(LATE);
            }
            let mut part = [0; 4096];
            let _ = s.set_read_timeout(Some(left));
            match s.read(&mut part) {
                Ok(0) => Err((400, "the request ended early")),
                Ok(n) => {
                    data.extend_from_slice(&part[..n]);
                    Ok(())
                }
                Err(_) => Err(LATE),
            }
        };
        let cut = loop {
            if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                break at;
            }
            if data.len() > HEAD {
                return Err((431, "headers are too long"));
            }
            more(s, &mut data)?
        };
        if cut > HEAD {
            return Err((431, "headers are too long"));
        }
        let head = Head::parse(&data[..cut])?;
        let mut body = data.split_off(cut + 4);
        admit(&head, self.port, &self.token)?;
        // Se cuenta recién acá: una página web que insiste sin la ficha no le gasta el lugar a nadie.
        if !self.knocks.allow(KNOCKS, Instant::now()) {
            return Err((429, "too many requests"));
        }
        if head.get("transfer-encoding")?.is_some() {
            return Err((411, "send Content-Length instead of chunks"));
        }
        let size = match head.get("content-length")? {
            None if head.method == "POST" => return Err((411, "Content-Length is missing")),
            None => 0,
            Some(n) if !n.bytes().all(|b| b.is_ascii_digit()) => {
                return Err((400, "malformed Content-Length"))
            }
            Some(n) => n.parse::<usize>().unwrap_or(usize::MAX),
        };
        if size > BODY {
            return Err((413, "the body is over 64 KB"));
        }
        if body.len() < size && head.get("expect")?.is_some() {
            // PowerShell pregunta antes de mandar el cuerpo.
            let _ = s.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
        while body.len() < size {
            more(s, &mut body)?
        }
        body.truncate(size);
        let post = sort(&head, &body)?;
        if post.is_some() && !self.posts.allow(PER_MINUTE, Instant::now()) {
            return Err((429, "too many messages, wait a minute"));
        }
        Ok(post)
    }
}
pub struct Server {
    door: Arc<Door>,
    pub port: u16,
}
impl Server {
    /// Empieza a escuchar. `each` recibe cada aviso ya revisado, en otro hilo.
    pub fn start(
        port: u16,
        token: String,
        each: impl Fn(Post) + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))?;
        let port = listener.local_addr()?.port();
        let door = Arc::new(Door {
            port,
            token,
            crowd: AtomicUsize::new(0),
            posts: Pace::default(),
            knocks: Pace::default(),
            stop: AtomicBool::new(false),
        });
        let (own, each) = (door.clone(), Arc::new(each));
        std::thread::spawn(move || {
            for s in listener.incoming() {
                if own.stop.load(Ordering::Acquire) {
                    return;
                }
                let Ok(mut s) = s else {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                };
                // Escucha solo en este equipo, pero no cuesta nada comprobarlo.
                if !s.peer_addr().is_ok_and(|a| a.ip().is_loopback()) {
                    continue;
                }
                let full = own.crowd.load(Ordering::Acquire) >= CROWD;
                if full {
                    answer(&mut s, 503, r#"{"ok":false,"error":"busy"}"#);
                    // Poco: es el mismo hilo que recibe a los demás.
                    drain(&mut s, 30);
                    continue;
                }
                own.crowd.fetch_add(1, Ordering::AcqRel);
                let (door, each) = (own.clone(), each.clone());
                let work = move || {
                    match door.read(&mut s) {
                        Ok(post) => {
                            answer(&mut s, 200, r#"{"ok":true}"#);
                            if let Some(p) = post.filter(|_| !door.stop.load(Ordering::Acquire)) {
                                each(p)
                            }
                        }
                        Err(no) => refuse(&mut s, no),
                    }
                    door.crowd.fetch_sub(1, Ordering::AcqRel);
                };
                let made = std::thread::Builder::new()
                    .name("buzon".into())
                    .stack_size(256 << 10)
                    .spawn(work);
                if made.is_err() {
                    own.crowd.fetch_sub(1, Ordering::AcqRel);
                }
            }
        });
        Ok(Self { door, port })
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.door.stop.store(true, Ordering::Release);
        // El hilo espera una conexión: se le da una para que vea que terminó.
        let at = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let _ = TcpStream::connect_timeout(&at, Duration::from_millis(300));
    }
}
#[cfg(test)]
mod test {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};

    const TOKEN: &str = "veil_prueba";
    /// Espera a que pase, no un rato fijo: un equipo cargado tarda más.
    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed().as_secs() < 4, "{what}");
            std::thread::sleep(Duration::from_millis(20))
        }
    }
    fn open() -> (Server, Receiver<Post>) {
        let (tx, rx) = channel();
        let s = Server::start(0, TOKEN.into(), move |p| {
            let _ = tx.send(p);
        });
        (s.unwrap(), rx)
    }
    /// Manda estos bytes tal cual y devuelve lo que contestó.
    fn raw(s: &Server, data: &[u8]) -> String {
        let mut c = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(9))).unwrap();
        let _ = c.write_all(data);
        let mut out = vec![];
        let _ = c.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    }
    fn code(answer: &str) -> u16 {
        let n = answer.split(' ').nth(1).and_then(|n| n.parse().ok());
        n.unwrap_or(0)
    }
    /// Un pedido con lo de siempre, salvo lo que se cambie.
    fn ask(s: &Server, first: &str, more: &str, body: &str) -> u16 {
        let text = format!(
            "{first} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {TOKEN}\r\nContent-Length: {}\r\n{more}\r\n{body}",
            s.port,
            body.len()
        );
        code(&raw(s, text.as_bytes()))
    }
    #[test]
    fn only_with_the_token_and_from_here() {
        let (s, got) = open();
        let news = r#"{"title":"Hola"}"#;
        assert_eq!(ask(&s, "GET /v1/ping", "", ""), 200);
        assert_eq!(ask(&s, "POST /v1/news", "", news), 200);
        let Post::News(n) = got.recv_timeout(Duration::from_secs(2)).unwrap() else {
            panic!()
        };
        assert_eq!(n.title, "Hola");
        let with = |lines: &str| {
            let n = news.len();
            code(&raw(
                &s,
                format!("POST /v1/news HTTP/1.1\r\n{lines}Content-Length: {n}\r\n\r\n{news}")
                    .as_bytes(),
            ))
        };
        let (host, auth) = (
            format!("Host: localhost:{}\r\n", s.port),
            format!("Authorization: Bearer {TOKEN}\r\n"),
        );
        assert_eq!(with(&format!("{host}{auth}")), 200);
        assert_eq!(
            with(&format!("Host: host.docker.internal:{}\r\n{auth}", s.port)),
            200
        );
        // Sin ficha, con otra, con una parte o de otra clase.
        for bad in [
            "",
            "Authorization: Bearer veil_pruebA\r\n",
            "Authorization: Bearer veil_prueb\r\n",
            "Authorization: Bearer \r\n",
            "Authorization: Basic veil_prueba\r\n",
        ] {
            assert_eq!(with(&format!("{host}{bad}")), 401, "{bad}")
        }
        // Un nombre ajeno que apunta acá, y una página web, aunque tengan la ficha.
        for bad in [
            "Host: malo.example\r\n",
            "Host: 127.0.0.1.malo.example\r\n",
            "Host: localhost:1\r\n",
            "",
        ] {
            assert_eq!(with(&format!("{bad}{auth}")), 421, "{bad}")
        }
        for bad in [
            "Origin: https://malo.example\r\n",
            "Origin: null\r\n",
            "Origin: http://localhost:3000\r\n",
            "Sec-Fetch-Site: cross-site\r\n",
        ] {
            assert_eq!(with(&format!("{host}{auth}{bad}")), 403, "{bad}")
        }
        // Dos veces lo mismo no se sabe cuál vale.
        assert_eq!(with(&format!("{host}{host}{auth}")), 400);
        assert_eq!(with(&format!("{host}{auth}{auth}")), 400);
        let one = got.try_iter().count();
        assert_eq!(one, 2);
    }
    #[test]
    fn malformed_large_and_slow() {
        let (s, got) = open();
        let ok = |first: &str, body: &str| ask(&s, first, "", body);
        assert_eq!(ok("POST /v1/news", "{no"), 400);
        assert_eq!(ok("POST /v1/news", "[]"), 422);
        assert_eq!(ok("POST /v1/live", r#"{"title":"x"}"#), 422);
        assert_eq!(ok("GET /v1/news", ""), 405);
        assert_eq!(ok("OPTIONS /v1/news", ""), 405);
        assert_eq!(ok("POST /v1/ping", "{}"), 405);
        assert_eq!(ok("POST /v1/run", r#"{"command":"calc"}"#), 404);
        assert_eq!(ok("GET /../../windows", ""), 404);
        let head = format!(
            "Host: 127.0.0.1:{}\r\nAuthorization: Bearer {TOKEN}\r\n",
            s.port
        );
        let post = |more: &str| {
            code(&raw(
                &s,
                format!("POST /v1/news HTTP/1.1\r\n{head}{more}\r\n").as_bytes(),
            ))
        };
        assert_eq!(post("Content-Length: 70000\r\n"), 413);
        assert_eq!(post("Content-Length: 99999999999999999999999\r\n"), 413);
        assert_eq!(post("Content-Length: -5\r\n"), 400);
        assert_eq!(
            post("Transfer-Encoding: chunked\r\nContent-Length: 4\r\n"),
            411
        );
        assert_eq!(post(""), 411);
        assert_eq!(post("Raro : x\r\nContent-Length: 0\r\n"), 400);
        assert_eq!(post(&format!("X: {}\r\n", "a".repeat(9000))), 431);
        for bad in [
            &b"\x16\x03\x01\x02\r\n\r\n"[..],
            b"GET\r\n\r\n",
            b"GET / HTTP/9\r\n\r\n",
            b"\r\n\r\n",
        ] {
            assert_eq!(code(&raw(&s, bad)), 400)
        }
        // Letra por letra y sin terminar nunca: se corta a los cinco segundos.
        let start = Instant::now();
        let mut slow = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
        slow.set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let mut out = vec![];
        let mut part = [0; 512];
        while start.elapsed().as_secs() < 9 {
            let _ = slow.write_all(b"G");
            match slow.read(&mut part) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&part[..n]),
                Err(_) => {}
            }
        }
        let took = start.elapsed().as_secs_f32();
        assert_eq!(code(&String::from_utf8_lossy(&out)), 408);
        assert!((4.5..8.).contains(&took), "{took}");
        // Y mientras tanto atiende a los demás.
        assert_eq!(ok("GET /v1/ping", ""), 200);
        assert_eq!(got.try_iter().count(), 0);
    }
    #[test]
    fn not_too_many() {
        let (s, got) = open();
        let mut codes = vec![];
        for _ in 0..PER_MINUTE + 3 {
            codes.push(ask(&s, "POST /v1/news", "", r#"{"title":"x"}"#))
        }
        assert_eq!(codes.iter().filter(|c| **c == 200).count(), PER_MINUTE);
        assert_eq!(codes[PER_MINUTE..], [429, 429, 429]);
        assert_eq!(got.try_iter().count(), PER_MINUTE);
        // Conexiones que no dicen nada: ocupan lugar un rato, no para siempre.
        let quiet: Vec<_> = (0..CROWD)
            .map(|_| TcpStream::connect(("127.0.0.1", s.port)).unwrap())
            .collect();
        until("no se llenó", || ask(&s, "GET /v1/ping", "", "") == 503);
        drop(quiet);
        until("no hizo lugar", || ask(&s, "GET /v1/ping", "", "") == 200);
        let pace = Pace::default();
        let now = Instant::now();
        assert!(pace.allow(1, now) && !pace.allow(1, now));
        assert!(pace.allow(1, now + Duration::from_secs(61)));
    }
    #[test]
    fn stops_and_frees_the_port() {
        let (s, _got) = open();
        let port = s.port;
        assert!(Server::start(port, TOKEN.into(), |_| {}).is_err());
        drop(s);
        let mut again = None;
        until("no soltó el puerto", || {
            again = Server::start(port, TOKEN.into(), |_| {}).ok();
            again.is_some()
        });
        let again = again.unwrap();
        assert_eq!(ask(&again, "GET /v1/ping", "", ""), 200);
    }
    #[test]
    fn tokens() {
        let (a, b) = (token().unwrap(), token().unwrap());
        assert!(a != b && a.len() == 69 && a.starts_with("veil_"));
        assert!(same(b"abc", b"abc") && !same(b"abc", b"abd") && !same(b"abc", b"abcabc"));
        assert!(!same(b"", b"abc") && !same(b"abc", b""));
        // La respuesta dice qué está mal, pero nunca la ficha.
        let (s, _got) = open();
        let out = raw(
            &s,
            format!(
                "GET /v1/ping HTTP/1.1\r\nHost: localhost:{}\r\n\r\n",
                s.port
            )
            .as_bytes(),
        );
        assert!(out.contains("wrong token") && !out.contains(TOKEN));
    }
}
