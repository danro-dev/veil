//! Calendarios suscritos: una dirección que se baja cada tanto. La dirección es secreta: quien la
//! tiene ve los eventos. Vive en el Administrador de credenciales y no aparece en ningún mensaje.
use super::{
    event::Event,
    ics,
    store::{atomic, Feed},
};
use crate::net::{self, Error, Reply, Request};
use std::{
    path::Path,
    sync::{atomic::AtomicBool, Arc},
};

/// Cada cuánto se pregunta, en segundos, y hasta cuánto se estira si falla.
pub const EVERY: i64 = 15 * 60;
const LATEST: i64 = 2 * 3600;
const HOPS: usize = 5;

pub fn secret(id: &str) -> String {
    format!("agenda/{id}")
}
impl Feed {
    /// Cuándo toca de nuevo. Después de varios fallos se insiste menos.
    pub fn due(&self) -> i64 {
        self.tried + (EVERY << self.fails.min(6)).min(if self.fails > 0 { LATEST } else { EVERY })
    }
}
/// Una respuesta: lo nuevo, o que sigue igual.
enum Fresh {
    Same,
    New(Reply),
}
fn ask(url: &str, feed: &Feed, stop: &Arc<AtomicBool>) -> Result<Fresh, String> {
    let mut url = url.trim().to_owned();
    for _ in 0..HOPS {
        net::check(&url).map_err(|e| e.text())?;
        let mut r = Request::get(&url)
            .wait(30)
            .limit(ics::SIZE)
            .stop(stop)
            .with("Accept", "text/calendar, */*;q=0.5");
        if !feed.etag.is_empty() {
            r = r.with("If-None-Match", &feed.etag)
        }
        if !feed.modified.is_empty() {
            r = r.with("If-Modified-Since", &feed.modified)
        }
        let reply = r.send().map_err(|e| match e {
            Error::Big => ics::Fault::Heavy.text().to_owned(),
            e => e.text(),
        })?;
        match reply.status {
            304 => return Ok(Fresh::Same),
            // Con cabeceras puestas la red no sigue sola: acá se revisa cada salto.
            301 | 302 | 303 | 307 | 308 => {
                let to = reply.header("Location").unwrap_or_default();
                url = follow(&url, to).ok_or(tr!("La dirección no es válida"))?
            }
            200..=299 => return Ok(Fresh::New(reply)),
            401 | 403 => {
                return Err(tr!("El servidor no deja verlo. Volvé a copiar la dirección.").into())
            }
            404 | 410 => {
                return Err(tr!("Ya no hay un calendario en esa dirección.").into());
            }
            429 | 500..=599 => {
                return Err(tr!("El servidor no pudo contestar. Se prueba más tarde.").into())
            }
            code => {
                return Err(say!(
                    "El servidor contestó con el error {code}.",
                    "The server replied with error {code}."
                ))
            }
        }
    }
    Err(tr!("La dirección da demasiadas vueltas.").into())
}
/// Adónde manda una redirección. De una dirección segura no se baja a una que no lo es.
fn follow(from: &str, to: &str) -> Option<String> {
    let to = to.trim();
    if to.is_empty() || to.contains(|c: char| c.is_control()) {
        return None;
    }
    let (scheme, rest) = from.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let url = if to.contains("://") {
        to.to_owned()
    } else if let Some(rest) = to.strip_prefix("//") {
        format!("{scheme}://{rest}")
    } else if to.starts_with('/') {
        format!("{scheme}://{host}{to}")
    } else {
        let base = from.split(['?', '#']).next()?;
        let base = &base[..base.rfind('/').filter(|i| *i > scheme.len() + 2)?];
        format!("{base}/{to}")
    };
    let (old, new) = (net::check(from).ok()?, net::check(&url).ok()?);
    (new.secure || !old.secure).then_some(url)
}
/// Pregunta y guarda. Si algo falla queda lo último bueno, y se anota por qué.
pub fn update(
    dir: Option<&Path>,
    id: &str,
    url: Option<String>,
    mut feed: Feed,
    now: i64,
    stop: &Arc<AtomicBool>,
) -> (Feed, Option<Vec<Event>>) {
    feed.busy = false;
    feed.tried = now;
    let got = match url {
        Some(url) => ask(&url, &feed, stop),
        None => Err(tr!("Falta la dirección. Quitá el calendario y agregalo de nuevo.").into()),
    };
    // Se pidió parar, quizá porque se está borrando todo: no se escribe nada más.
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return (feed, None);
    }
    let path = |kind: &str| dir.map(|d| d.join(format!("suscritos\\{id}.{kind}")));
    let read = got.and_then(|fresh| match fresh {
        Fresh::Same => Ok(None),
        Fresh::New(reply) => {
            let text = ics::decode(&reply.body);
            let file = ics::read(&text, false).map_err(|f| match f {
                ics::Fault::Other => {
                    tr!("Eso no es un calendario. Copiá la dirección que termina en .ics.").into()
                }
                f => f.text().to_owned(),
            })?;
            if let Some(p) = path("ics") {
                atomic(&p, text.as_bytes())
                    .map_err(|e| say!("No se pudo guardar: {e}", "Couldn’t save it: {e}"))?
            }
            let head = |name: &str| {
                let v = reply.header(name).unwrap_or_default();
                if v.len() < 300 {
                    v.to_owned()
                } else {
                    String::new()
                }
            };
            Ok(Some((file, head("ETag"), head("Last-Modified"))))
        }
    });
    let events = match read {
        Ok(new) => {
            (feed.updated, feed.fails) = (now, 0);
            feed.fault.clear();
            new.map(|(file, etag, modified)| {
                (feed.etag, feed.modified) = (etag, modified);
                if feed.name.is_empty() {
                    feed.name = file.name
                }
                if let (true, Some(c)) = (feed.color.is_empty(), file.color) {
                    feed.color = crate::themes::text(c)
                }
                file.events
            })
        }
        Err(why) => {
            feed.fails += 1;
            feed.fault = why;
            None
        }
    };
    if let (Some(p), Ok(text)) = (path("toml"), toml::to_string(&feed)) {
        let _ = atomic(&p, text.as_bytes());
    }
    (feed, events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        agenda::{
            event::tests::{event, home},
            store::{tests::Folder, Book},
            Def,
        },
        net::mock,
    };
    fn calendar(title: &str) -> String {
        ics::write("Feriados", &[event(title, "20270101", 1440, "FREQ=YEARLY")])
    }
    fn with(status: u16, extra: &str, body: &str) -> String {
        let reply = mock::reply(status, "text/calendar", body);
        reply.replacen("\r\n", &format!("\r\n{extra}"), 1)
    }
    /// Una suscripción entera contra un servidor de mentira: lo bueno, lo igual y todo lo malo.
    #[test]
    fn a_subscription_survives_everything() {
        let f = Folder::new("agenda-suscrito");
        std::fs::create_dir_all(f.0.join("suscritos")).unwrap();
        let moved = "Location: /nueva.ics\r\n";
        let (url, asked) = mock::serve(vec![
            with(
                200,
                "ETag: \"uno\"\r\nLast-Modified: Tue, 29 Dec 2026 10:00:00 GMT\r\n",
                &calendar("Año Nuevo"),
            ),
            with(304, "", ""),
            with(404, "", "no está"),
            with(200, "", "<html>entrá con tu cuenta</html>"),
            with(200, "", &calendar("Cortado")[..150]),
            with(302, moved, ""),
            with(200, "ETag: \"dos\"\r\n", &calendar("Otro")),
            with(302, "Location: file:///C:/Windows/win.ini\r\n", ""),
            with(500, "", ""),
        ]);
        let url = Some(format!("{url}/secreta-abc123.ics"));
        let stop = Arc::new(AtomicBool::new(false));
        let mut feed = Feed::default();
        let mut now = 1_000_000;
        let mut go = |feed: &mut Feed| {
            now += 60;
            let (new, events) = update(
                Some(&f.0),
                "feriados",
                url.clone(),
                feed.clone(),
                now,
                &stop,
            );
            *feed = new;
            // La dirección no se escapa por ningún lado.
            assert!(!feed.fault.contains("abc123"), "{}", feed.fault);
            (events, asked.recv().unwrap())
        };
        let (events, first) = go(&mut feed);
        assert_eq!(events.unwrap()[0].title, "Año Nuevo");
        assert!(!first.contains("If-None-Match") && first.starts_with("GET /secreta-abc123.ics"));
        assert_eq!(
            (feed.name.as_str(), feed.etag.as_str()),
            ("Feriados", "\"uno\"")
        );
        let good = feed.updated;
        let (events, second) = go(&mut feed);
        assert!(events.is_none() && second.contains("If-None-Match: \"uno\""));
        assert!(second.contains("If-Modified-Since: Tue, 29 Dec 2026 10:00:00 GMT"));
        assert!(feed.updated > good && feed.fault.is_empty());
        let good = feed.updated;
        for bad in ["no está", "no es", "cortado"] {
            assert!(go(&mut feed).0.is_none(), "{bad}");
            assert!(!feed.fault.is_empty() && feed.updated == good, "{bad}");
        }
        assert_eq!(feed.fails, 3);
        assert_eq!(feed.due(), feed.tried + 2 * 3600);
        // Lo último bueno sigue en el disco y se vuelve a abrir.
        let def = Def {
            id: "feriados".into(),
            feed: true,
            ..Default::default()
        };
        let b = Book::open(f.0.clone(), std::slice::from_ref(&def), home());
        assert_eq!(b.list[0].events[0].title, "Año Nuevo");
        assert_eq!(b.list[0].feed, feed);
        // Una redirección se sigue; a un archivo del equipo, no.
        let (events, _) = go(&mut feed);
        let third = asked.recv().unwrap();
        assert!(third.starts_with("GET /nueva.ics") && events.unwrap()[0].title == "Otro");
        assert_eq!((feed.fails, feed.etag.as_str()), (0, "\"dos\""));
        assert!(go(&mut feed).0.is_none() && !feed.fault.is_empty());
        assert!(go(&mut feed).0.is_none());
        let kept = std::fs::read_to_string(f.0.join("suscritos/feriados.toml")).unwrap();
        assert!(
            !kept.contains("abc123") && !kept.contains("127.0.0.1"),
            "{kept}"
        );
        // Sin configuración que la nombre también aparece.
        let b = Book::open(f.0.clone(), &[], home());
        assert!(b.list[0].def.feed && b.list[0].name() == "Feriados");
        let (feed, _) = update(None, "x", None, Feed::default(), 5, &stop);
        assert!(!feed.fault.is_empty());
    }
    #[test]
    fn redirects_stay_safe() {
        let at = |from: &str, to: &str| follow(from, to);
        let a = "https://a.test/x/y.ics?k=1";
        assert_eq!(at(a, "/z").as_deref(), Some("https://a.test/z"));
        assert_eq!(at(a, "z.ics").as_deref(), Some("https://a.test/x/z.ics"));
        assert_eq!(at(a, "//b.test/z").as_deref(), Some("https://b.test/z"));
        assert_eq!(
            at(a, "https://b.test/z").as_deref(),
            Some("https://b.test/z")
        );
        for bad in [
            "",
            "http://b.test/z",
            "http://127.0.0.1/z",
            "file:///c:/x",
            "javascript:1",
        ] {
            assert!(
                at(a, bad).is_none_or(|u| u.starts_with("https://a.test/")),
                "{bad}"
            )
        }
        assert_eq!(at(a, "http://127.0.0.1/z"), None);
    }
    #[test]
    fn asks_every_so_often() {
        let mut f = Feed {
            tried: 100,
            ..Default::default()
        };
        assert_eq!(f.due(), 100 + EVERY);
        f.fails = 1;
        assert_eq!(f.due(), 100 + 2 * EVERY);
        f.fails = 40;
        assert_eq!(f.due(), 100 + LATEST);
    }
}
