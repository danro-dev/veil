//! Avisos de un tema de ntfy: una conexión que queda abierta y trae un renglón por cada uno.
use super::post::{self, Notice};
use crate::net::{self, Halt, Lines, Request};
use serde_json::Value;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// Está escuchando.
    Open,
    News(Notice),
    /// Se cortó, y por qué. Vuelve a probar solo.
    Lost(String),
    /// No tiene sentido insistir hasta que cambie algo.
    Shut(String),
}
pub fn topic(name: &str) -> bool {
    let fine = |b: u8| b.is_ascii_alphanumeric() || b"-_".contains(&b);
    (1..=64).contains(&name.len()) && name.bytes().all(fine)
}
pub struct Post {
    pub server: String,
    pub topic: String,
    pub key: Option<String>,
}
/// Desde dónde seguir después de un corte.
#[derive(Default)]
struct Mark {
    id: Option<String>,
    /// Última vez que se escuchó algo, en segundos desde 1970.
    at: Option<i64>,
}
fn read(line: &str, name: &str, mark: &mut Mark) -> Option<Heard> {
    let v: Value = serde_json::from_str(line).ok()?;
    let kind = v["event"].as_str()?;
    if let Some(t) = v["time"].as_i64() {
        mark.at = Some(t)
    }
    match kind {
        "open" => Some(Heard::Open),
        "message" => {
            let id = post::text(&v["id"], 40);
            if !id.is_empty() {
                mark.id = Some(id.clone())
            }
            let urgent = v["priority"].as_i64().unwrap_or(3);
            let (title, text) = (post::text(&v["title"], 120), post::text(&v["message"], 400));
            let (title, text) = if title.is_empty() {
                (text, String::new())
            } else {
                (title, text)
            };
            (!title.is_empty()).then(|| {
                Heard::News(Notice {
                    key: format!("ntfy {id}"),
                    from: name.into(),
                    glyph: post::glyph(if urgent >= 4 { "warning" } else { "bell" }),
                    title,
                    text,
                    stays: urgent >= 4,
                    link: post::link(&v["click"]),
                    ..Default::default()
                })
            })
        }
        _ => None,
    }
}
/// Escucha hasta que se le pida parar. Reintenta cada vez con más espera.
pub fn listen(p: &Post, halt: &Halt, first: Duration, each: &mut dyn FnMut(Heard) -> bool) {
    let mut mark = Mark::default();
    let mut wait = first;
    while !halt.raised() {
        let since = match (&mark.id, mark.at) {
            (Some(id), _) => format!("?since={id}"),
            (None, Some(t)) => format!("?since={}", t + 1),
            _ => String::new(),
        };
        let url = format!("{}/{}/json{since}", p.server.trim_end_matches('/'), p.topic);
        let mut r = Request::get(&url).with("Accept", "application/x-ndjson");
        if let Some(k) = &p.key {
            r = r.with("Authorization", &format!("Bearer {k}"))
        }
        let (mut lines, mut gone, start) = (Lines::default(), false, Instant::now());
        let mut opened = false;
        // El servidor manda un latido cada 45 segundos: dos sin escucharlo es un corte.
        let sent = r.halt(halt).wait(100).stream(|status, part| {
            if status != 200 {
                return false;
            }
            for line in lines.feed(part) {
                if let Some(h) = read(&line, &p.topic, &mut mark) {
                    opened |= h == Heard::Open;
                    if !each(h) {
                        gone = true;
                        return false;
                    }
                }
            }
            true
        });
        if gone || halt.raised() {
            return;
        }
        let why = match sent {
            Ok(r) => match r.status {
                200 if opened => tr!("Se cortó la conexión").to_owned(),
                200 => {
                    let text = tr!("Ahí no contesta un servidor de ntfy. Revisá la dirección");
                    each(Heard::Shut(text.into()));
                    return;
                }
                401 | 403 => {
                    each(Heard::Shut(
                        tr!("El servidor pide una clave para ese tema, o no aceptó la tuya").into(),
                    ));
                    return;
                }
                404 => {
                    each(Heard::Shut(
                        tr!("Ahí no contesta un servidor de ntfy. Revisá la dirección").into(),
                    ));
                    return;
                }
                429 => tr!("ntfy recibió demasiados pedidos").into(),
                code => say!(
                    "ntfy contestó con un error ({code})",
                    "ntfy answered with an error ({code})"
                ),
            },
            Err(
                e @ (net::Error::Address
                | net::Error::Open
                | net::Error::Secure
                | net::Error::Apart),
            ) => {
                each(Heard::Shut(e.text()));
                return;
            }
            Err(e) => e.text(),
        };
        // Una conexión que duró no cuenta como un intento fallido.
        if opened && start.elapsed() > Duration::from_secs(60) {
            wait = first
        }
        if !each(Heard::Lost(why)) || halt.rest(wait) {
            return;
        }
        wait = (wait * 2).min(Duration::from_secs(300))
    }
}
#[cfg(test)]
mod test {
    use super::*;
    use crate::net::mock;
    fn post(server: &str) -> Post {
        Post {
            server: server.into(),
            topic: "casa".into(),
            key: Some("tk_prueba".into()),
        }
    }
    #[test]
    fn follows_after_a_cut() {
        let one = concat!(
            "{\"id\":\"a0\",\"time\":100,\"event\":\"open\",\"topic\":\"casa\"}\n",
            "{\"id\":\"a1\",\"time\":101,\"event\":\"keepalive\"}\n",
            "no es json\n",
            "{\"id\":\"a2\",\"time\":102,\"event\":\"message\",\"message\":\"Timbre\",\"priority\":5,\"click\":\"https://a.com\"}\n",
            "{\"id\":\"a3\",\"time\":103,\"event\":\"message\",\"title\":\"Ropa\",\"message\":\"Lista\",\"click\":\"file:///c:/x\"}\n",
            "{\"id\":\"cort",
        );
        let two = "{\"id\":\"b0\",\"time\":200,\"event\":\"open\"}\n";
        let ok = |b: &str| mock::reply(200, "application/x-ndjson", b);
        let (url, seen) = mock::serve(vec![
            ok(one),
            ok(two),
            mock::reply(403, "application/json", "{}"),
        ]);
        let mut all = vec![];
        listen(
            &post(&url),
            &Halt::default(),
            Duration::from_millis(20),
            &mut |h| {
                all.push(h);
                true
            },
        );
        let news: Vec<_> = all
            .iter()
            .filter_map(|h| match h {
                Heard::News(n) => {
                    Some((n.title.as_str(), n.text.as_str(), n.stays, n.link.is_some()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            news,
            [("Timbre", "", true, true), ("Ropa", "Lista", false, false)]
        );
        assert_eq!(all.iter().filter(|h| **h == Heard::Open).count(), 2);
        assert!(matches!(all.last(), Some(Heard::Shut(_))));
        let asked: Vec<_> = seen.iter().take(3).collect();
        assert!(
            asked[0].starts_with("GET /casa/json HTTP") && asked[0].contains("Bearer tk_prueba")
        );
        // Sigue desde el último que llegó: ninguno se pierde ni se repite.
        assert!(asked[1].starts_with("GET /casa/json?since=a3 "));
    }
    #[test]
    fn lets_go_at_once() {
        let head = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n25\r\n{\"id\":\"a\",\"time\":1,\"event\":\"open\"} \n\n\r\n";
        let (url, _seen) = mock::drip(vec![head.into()], Duration::from_secs(30));
        let halt = Halt::default();
        let (other, start) = (halt.clone(), Instant::now());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            other.raise()
        });
        listen(&post(&url), &halt, Duration::from_secs(60), &mut |_| true);
        assert!(start.elapsed().as_secs() < 5);
        // Y mientras espera para reintentar.
        let halt = Halt::default();
        let other = halt.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            other.raise()
        });
        let start = Instant::now();
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        listen(
            &post(&format!("http://127.0.0.1:{port}")),
            &halt,
            Duration::from_secs(60),
            &mut |_| true,
        );
        assert!(start.elapsed().as_secs() < 10);
    }
    #[test]
    fn topics() {
        assert!(topic("mi-tema_1"));
        for bad in ["", "a/b", "a b", "ñ", "a?since=all"] {
            assert!(!topic(bad), "{bad}")
        }
        assert!(!topic(&"a".repeat(65)))
    }
}
