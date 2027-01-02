//! Donde el navegador trae la respuesta de OpenAI o de OpenRouter: una dirección de este equipo que vive lo que tarda
//! la persona en entrar. Cualquier programa o página puede llamarla, así que solo vale el pedido que
//! trae el secreto de esta vuelta; los demás no cortan la espera.
use crate::{
    mind::client::Fault,
    net::{self, Halt},
    seal,
};
use std::{
    io::{ErrorKind, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    time::{Duration, Instant},
};

pub const PATH: &str = "/auth/callback";
const HEAD: usize = 16 << 10;
/// Conexiones a la vez: el navegador abre alguna de más.
const CROWD: usize = 8;

pub struct Door {
    listener: TcpListener,
    pub port: u16,
    /// OpenRouter no devuelve el secreto si la persona dice que no: alcanza con que lo diga.
    pub shy: bool,
}
/// Alguien que llamó y todavía no terminó de decir qué quiere.
struct Guest {
    stream: TcpStream,
    said: Vec<u8>,
    since: Instant,
}
/// Lo que trajo el navegador.
#[derive(Debug, Default, PartialEq)]
pub struct Back {
    pub code: String,
    pub client: Option<String>,
    pub issuer: Option<String>,
    /// OpenAI dijo que no, y por qué.
    pub error: Option<String>,
}
/// La página que quedó esperando en el navegador.
pub struct Page(TcpStream);
impl Page {
    pub fn close(mut self, title: &str, text: &str) {
        answer(&mut self.0, 200, title, text)
    }
}
impl Door {
    pub fn open() -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        Ok(Self {
            listener,
            port,
            shy: false,
        })
    }
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}{PATH}", self.port)
    }
    /// La misma, como la pide OpenRouter para un programa de este equipo.
    pub fn named(&self) -> String {
        format!("http://localhost:{}{PATH}", self.port)
    }
    /// Espera a que vuelva el navegador con ese secreto.
    pub fn wait(&self, state: &str, most: Duration, halt: &Halt) -> Result<(Back, Page), Fault> {
        let end = Instant::now() + most;
        let mut guests: Vec<Guest> = vec![];
        loop {
            if halt.rest(Duration::from_millis(40)) {
                return Err(Fault::Net(net::Error::Stopped));
            }
            if Instant::now() > end {
                return Err(Fault::Late);
            }
            while guests.len() < CROWD {
                let Ok((stream, from)) = self.listener.accept() else {
                    break;
                };
                if from.ip().is_loopback() && stream.set_nonblocking(true).is_ok() {
                    guests.push(Guest {
                        stream,
                        said: vec![],
                        since: Instant::now(),
                    })
                }
            }
            let mut i = 0;
            while i < guests.len() {
                match guests[i].listen() {
                    Some(true) => {
                        let mut g = guests.swap_remove(i);
                        if let Some(back) = self.read(&mut g, state) {
                            return Ok((back, Page(g.stream)));
                        }
                    }
                    Some(false) => i += 1,
                    None => {
                        guests.swap_remove(i);
                    }
                }
            }
        }
    }
    /// Nada: no era eso, y ya se le contestó.
    fn read(&self, g: &mut Guest, state: &str) -> Option<Back> {
        let text = String::from_utf8_lossy(&g.said).into_owned();
        let mut lines = text.split("\r\n");
        let mut first = lines.next().unwrap_or_default().split(' ');
        let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
        let host = lines.find_map(|l| {
            let (key, value) = l.split_once(':')?;
            key.eq_ignore_ascii_case("host").then(|| value.trim())
        });
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let own = ["127.0.0.1", "localhost"].map(|h| format!("{h}:{}", self.port));
        if method != "GET" || path != PATH || !own.iter().any(|o| host == Some(o)) {
            answer(&mut g.stream, 404, "VEIL", "");
            return None;
        }
        let get = |name: &str| {
            let mut all = query.split('&').filter_map(|p| p.split_once('='));
            let found = all.find(|p| p.0 == name).and_then(|p| plain(p.1));
            found.filter(|v| !v.is_empty() && v.len() <= 4000 && !v.contains(char::is_control))
        };
        // Lo peor que logra alguien de afuera con esto es que haya que empezar de nuevo.
        let no = self.shy && get("state").is_none() && get("code").is_none();
        if let (true, error @ Some(_)) = (no, get("error")) {
            return Some(Back {
                error,
                ..Default::default()
            });
        }
        if !get("state").is_some_and(|s| seal::same(&s, state)) {
            let text = tr!("Este enlace no es de la conexión que VEIL está esperando. Volvé a VEIL y empezá de nuevo.");
            answer(&mut g.stream, 400, tr!("No se pudo conectar"), text);
            return None;
        }
        let back = Back {
            code: get("code").unwrap_or_default(),
            client: get("client_id"),
            issuer: get("iss"),
            error: get("error"),
        };
        (back.error.is_some() || !back.code.is_empty()).then_some(back)
    }
}
impl Guest {
    /// Si ya dijo todo. Nada: se fue, o tardó o habló demasiado.
    fn listen(&mut self) -> Option<bool> {
        let mut part = [0; 4096];
        loop {
            match self.stream.read(&mut part) {
                Ok(0) => return None,
                Ok(n) => self.said.extend_from_slice(&part[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
            if self.said.len() > HEAD {
                return None;
            }
        }
        if self.said.windows(4).any(|w| w == b"\r\n\r\n") {
            return Some(true);
        }
        (self.since.elapsed() < Duration::from_secs(20)).then_some(false)
    }
}
/// Un valor de la consulta, sin los signos con que viaja.
fn plain(text: &str) -> Option<String> {
    let mut out = vec![];
    let mut left = text.bytes();
    while let Some(b) = left.next() {
        out.push(match b {
            b'+' => b' ',
            b'%' => {
                let pair = [left.next()?, left.next()?];
                let digits = std::str::from_utf8(&pair).ok()?;
                u8::from_str_radix(digits, 16).ok()?
            }
            b => b,
        })
    }
    String::from_utf8(out).ok()
}
/// Una página chica, sin nada de afuera y sin repetir nada de lo que llegó.
fn answer(s: &mut TcpStream, code: u16, title: &str, text: &str) {
    let lang = if crate::lang::spanish() { "es" } else { "en" };
    let body = format!(
        "<!doctype html><html lang=\"{lang}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title} · VEIL</title><style>:root{{color-scheme:light dark}}body{{margin:0;min-height:100vh;display:grid;place-items:center;font:16px/1.5 'Segoe UI Variable','Segoe UI',sans-serif;background:light-dark(#f4f4f6,#131316);color:light-dark(#1b1b1f,#ececf1)}}main{{max-width:26rem;padding:2rem;text-align:center}}h1{{font-size:1.5rem;font-weight:600;margin:0 0 .5rem}}p{{margin:0;opacity:.75}}</style><main><h1>{title}</h1><p>{text}</p></main></html>"
    );
    let name = match code {
        200 => "OK",
        400 => "Bad Request",
        _ => "Not Found",
    };
    let head = format!(
        "HTTP/1.1 {code} {name}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = s.set_nonblocking(false);
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = s.write_all(format!("{head}{body}").as_bytes());
    let _ = s.flush();
    let _ = s.shutdown(std::net::Shutdown::Write);
}
#[cfg(test)]
mod test {
    use super::*;
    use std::net::Shutdown;

    fn call(port: u16, text: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let _ = s.set_read_timeout(Some(Duration::from_secs(9)));
        s.write_all(text.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }
    #[test]
    fn only_this_turn_counts() {
        let door = Door::open().unwrap();
        let port = door.port;
        let get = move |target: &str, host: &str| {
            call(
                port,
                &format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n"),
            )
        };
        let browser = std::thread::spawn(move || {
            let own = format!("127.0.0.1:{port}");
            // Una conexión que no dice nada no frena a las demás.
            let idle = TcpStream::connect(("127.0.0.1", port)).unwrap();
            assert!(get("/favicon.ico", &own).starts_with("HTTP/1.1 404"));
            let good = format!("{PATH}?code=a%2Bb&state=mio&client_id=oaiapp_1&scope=x+y");
            assert!(get(&good, "malo.com").starts_with("HTTP/1.1 404"));
            let other = get(&format!("{PATH}?code=a&state=otro"), &own);
            assert!(other.starts_with("HTTP/1.1 400") && !other.contains("otro<"));
            assert!(get(&format!("{PATH}?code=a"), &own).starts_with("HTTP/1.1 400"));
            let page = get(&good, &own);
            let _ = idle.shutdown(Shutdown::Both);
            page
        });
        let halt = Halt::default();
        let (back, page) = door.wait("mio", Duration::from_secs(20), &halt).unwrap();
        page.close("Listo", "Ya está");
        assert_eq!((back.code.as_str(), back.error), ("a+b", None));
        assert_eq!(back.client.as_deref(), Some("oaiapp_1"));
        let shown = browser.join().unwrap();
        assert!(shown.starts_with("HTTP/1.1 200") && shown.contains("Ya está"));
        assert!(shown.contains("no-store") && !shown.contains("oaiapp_1"));
        // Se puede dejar de esperar, y no se espera para siempre.
        let short = Duration::from_millis(1);
        assert_eq!(door.wait("mio", short, &halt).err(), Some(Fault::Late));
        halt.raise();
        let stopped = Fault::Net(net::Error::Stopped);
        assert_eq!(door.wait("mio", short, &halt).err(), Some(stopped));
    }
    #[test]
    fn values_travel_well() {
        assert_eq!(plain("a%20b+c%C3%B1").as_deref(), Some("a b cñ"));
        assert!(plain("%").is_none() && plain("%zz").is_none() && plain("%ff").is_none());
    }
}
