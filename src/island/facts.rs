//! Lo que hay para mostrar, junto en una copia. Dibujar no consulta nada más: así una vista previa
//! con datos inventados sale igual que la de verdad.
use super::{
    joint::{self, Link},
    Island, Live,
};
use crate::{
    agenda::Happening,
    ambient,
    audio::Sound,
    bar,
    desk::{long_date, Dial},
    media::{Cover, Session},
    mind::Turn,
    notices::{belongs, Notice},
    system,
    weather::Report,
    Action, Config, Ui,
};
use std::{sync::Arc, time::Instant};
use windows_sys::Win32::Foundation::SYSTEMTIME;

/// Segundos que faltan para que un evento se muestre en reposo.
const SOON: i64 = 60 * 60;

/// Un renglón de la bandeja, de VEIL o de Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub title: String,
    pub text: String,
    pub at: i64,
    pub glyph: &'static str,
    pub color: Option<u32>,
    pub icon: Option<String>,
    /// Tocarlo entero, y sacarlo.
    pub open: Option<Action>,
    pub drop: Action,
}
/// Un origen con lo suyo, el más nuevo primero.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub from: String,
    pub items: Vec<Item>,
}
#[derive(Clone, Default)]
pub struct Facts {
    /// Segundos desde 1970.
    pub now: i64,
    pub clock: String,
    pub day: String,
    pub local: Option<SYSTEMTIME>,
    pub clock12: bool,
    pub song: Option<Session>,
    pub dial: Option<Dial>,
    pub next: Vec<Happening>,
    pub sky: Option<Report>,
    pub fahrenheit: bool,
    pub chat: Vec<Turn>,
    pub busy: bool,
    /// Lo que se está diciendo en voz alta.
    pub voice: crate::voice::Show,
    /// El asistente está prendido.
    pub mind: bool,
    /// Se pregunta con el plan de ChatGPT.
    pub plan: bool,
    pub links: Option<Vec<Link>>,
    pub live: Vec<(&'static str, Live)>,
    pub tray: Vec<Group>,
    /// VEIL lee los avisos de Windows.
    pub reading: bool,
    /// Archivos del estante y si alguno ya no está.
    pub shelf: Vec<(String, bool)>,
    pub sound: Option<Sound>,
    /// Despierto, y lo que falta si termina solo.
    pub awake: Option<String>,
    pub silent: bool,
    /// Un programa usa el micrófono o la cámara.
    pub ears: bool,
    pub eyes: bool,
}
/// Con qué se dibuja algo vivo.
#[derive(Clone)]
pub enum Mark {
    Cover(Arc<Cover>),
    Glyph(&'static str),
    /// Un aro con lo que queda.
    Ring(f32),
    /// Tres puntos: está pensando.
    Dots,
    /// La mascota del asistente, moviéndose.
    Pet,
    /// Micrófono y cámara.
    Lamps(bool, bool),
}
/// Algo vivo, listo para el reposo y para asomarse.
#[derive(Clone)]
pub struct Alive {
    pub key: &'static str,
    pub mark: Mark,
    pub color: Option<u32>,
    pub title: String,
    pub detail: String,
    /// Las barras que se mueven con la música.
    pub beats: bool,
    pub act: Option<Action>,
}
/// Hora local de un momento, con el cambio de horario que valía ese día.
pub fn local(at: i64) -> SYSTEMTIME {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTimeEx},
    };
    let ticks = (at.max(0) as u64 + 11_644_473_600) * 10_000_000;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut utc, mut out) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&file, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &utc, &mut out) == 0
        {
            return utc;
        }
    }
    out
}
/// «en 12 min», «en 2 h», «ahora». Los minutos se redondean hacia arriba.
pub fn until(left: i64) -> String {
    let m = (left.max(0) + 59) / 60;
    match m {
        0 => crate::lang::pick("ahora", "now").into(),
        1..60 => say!("en {m} min", "in {m} min"),
        60..1440 => say!("en {} h", "in {} h", (m + 30) / 60),
        _ => say!("en {} d", "in {} d", (m + 720) / 1440),
    }
}
/// Lo mismo sin palabras, para el poco lugar del reposo.
fn brief(left: i64) -> String {
    match (left.max(0) + 59) / 60 {
        0 => crate::lang::pick("ahora", "now").into(),
        m => format!("{m} min"),
    }
}
fn row(n: &Notice, icon: Option<String>) -> Item {
    use crate::notices::Do;
    Item {
        title: if n.title.is_empty() {
            n.name.clone()
        } else {
            n.title.clone()
        },
        text: n.text.clone(),
        at: n.at,
        glyph: "\u{ea8f}",
        color: None,
        icon,
        open: Some(Action::Notice(Do::Open(n.app.clone()))),
        drop: Action::Notice(Do::Drop(n.id)),
    }
}
impl Facts {
    pub fn read(ui: &Ui) -> Self {
        let (c, s) = (&ui.c, &ui.island);
        let (now, at) = (ambient::unix(), system::now());
        let clock = Instant::now();
        // Como la barra: una canción en pausa hace rato ya no es lo que está pasando.
        let song = ui.media.select(c).filter(|_| c.privacy.music);
        let awake = ui.short.awake.map(|end| {
            let left = end.map(|e| e.saturating_duration_since(clock).as_secs());
            left.map_or_else(String::new, |s| brief(s as i64))
        });
        let mut out = Self {
            now,
            clock: bar::hour(c, at.wHour, at.wMinute, None),
            day: long_date(&at),
            local: Some(at),
            clock12: c.clock12,
            song: song.cloned(),
            dial: ui.short.count.as_ref().map(|c| c.face(clock)),
            next: ui.agenda.next(12),
            sky: ui.weather.report.clone(),
            fahrenheit: fahrenheit(c),
            chat: ui.mind.chat.clone(),
            busy: ui.mind.busy,
            voice: ui.voice.show.clone(),
            mind: c.mind.on,
            plan: c.mind.who() == crate::mind::client::Who::Plan,
            links: joint::links(ui),
            live: s.live.clone(),
            tray: vec![],
            reading: c.notices.on,
            shelf: s.shelf.files().to_vec(),
            sound: ui.panel.quick.sound,
            awake,
            silent: ui.silent(),
            ears: s.privacy.now().0,
            eyes: s.privacy.now().1,
        };
        out.tray = out.gather(ui);
        out
    }
    fn gather(&self, ui: &Ui) -> Vec<Group> {
        let own = ui.island.kept.iter().map(|k| {
            let n = &k.news;
            let item = Item {
                title: n.title.clone(),
                text: n.text.clone(),
                at: k.at,
                glyph: n.glyph,
                color: n.color,
                icon: None,
                open: n.acts.first().map(|a| a.1.clone()),
                drop: Action::Island(super::Do::Drop(k.id)),
            };
            (n.from.clone(), item)
        });
        let hide = ui.c.notices.hide;
        let windows = ui.panel.notices.list.iter().map(|n| {
            let app = ui.apps.iter().find(|a| belongs(n, a));
            let mut item = row(n, app.map(|a| a.path.clone()));
            if hide {
                item.text = tr!("Texto oculto").into()
            }
            (n.name.clone(), item)
        });
        group(own.chain(windows).collect(), ui.island.find.get())
    }
    /// Lo que está vivo, en el orden que eligió la persona.
    pub fn alive(&self, c: &Island) -> Vec<Alive> {
        c.rest.iter().flat_map(|key| self.of(key)).collect()
    }
    fn of(&self, key: &str) -> Vec<Alive> {
        let one = |key, mark, title: &str, detail: String| Alive {
            key,
            mark,
            color: None,
            title: title.into(),
            detail,
            beats: false,
            act: None,
        };
        match key {
            "music" => {
                let Some(s) = self.song.as_ref().filter(|s| s.playing) else {
                    return vec![];
                };
                let mark = match &s.cover {
                    Some(c) => Mark::Cover(c.clone()),
                    None => Mark::Glyph("\u{e8d6}"),
                };
                vec![Alive {
                    color: s.cover.as_ref().and_then(|c| c.color),
                    beats: true,
                    ..one("music", mark, &s.title, s.artist.clone())
                }]
            }
            "timer" => {
                let dial = self.dial.iter();
                let dial = dial.map(|d| Alive {
                    color: Some(ORANGE),
                    ..one("timer", Mark::Ring(d.part), &d.name, d.text.clone())
                });
                dial.collect()
            }
            "agenda" => {
                let near = |h: &&Happening| {
                    !h.whole && h.start - self.now <= SOON && self.now < h.start + 5 * 60
                };
                let next = self.next.iter().find(near).map(|h| Alive {
                    color: Some(0xff00_0000 | h.color),
                    ..one(
                        "agenda",
                        Mark::Glyph("\u{e787}"),
                        &h.title,
                        brief(h.start - self.now),
                    )
                });
                next.into_iter().collect()
            }
            "mind" if self.busy => {
                let mark = match crate::mascot::stage::who() {
                    Some(_) => Mark::Pet,
                    None => Mark::Dots,
                };
                vec![one("mind", mark, tr!("Respondiendo…"), String::new())]
            }
            "hooks" => {
                let links = self.links.iter().flatten().filter(|l| l.busy);
                let links =
                    links.map(|l| one("hooks", Mark::Glyph(l.glyph), &l.name, String::new()));
                // El próximo evento ya tiene su lugar en la isla: acá saldría dos veces.
                let own = self.live.iter().filter(|(key, _)| *key != "agenda");
                let own = own.map(|(key, l)| Alive {
                    color: l.color,
                    act: l.act.clone(),
                    ..one(
                        key,
                        l.part.map_or(Mark::Glyph(l.glyph), Mark::Ring),
                        &l.title,
                        l.detail.clone(),
                    )
                });
                own.chain(links).collect()
            }
            "awake" => {
                let own = self.awake.iter().map(|left| {
                    one(
                        "awake",
                        Mark::Glyph("\u{ec32}"),
                        tr!("Despierto"),
                        left.clone(),
                    )
                });
                own.collect()
            }
            "devices" if self.ears || self.eyes => {
                let title = match (self.ears, self.eyes) {
                    (true, true) => tr!("Micrófono y cámara en uso"),
                    (true, false) => tr!("Micrófono en uso"),
                    _ => tr!("Cámara en uso"),
                };
                vec![one(
                    "devices",
                    Mark::Lamps(self.ears, self.eyes),
                    title,
                    String::new(),
                )]
            }
            _ => vec![],
        }
    }
    pub fn hour(&self, at: i64) -> String {
        let t = local(at);
        bar::hour_as(self.clock12, t.wHour, t.wMinute, None)
    }
    pub fn degrees(&self, celsius: f32) -> String {
        let v = if self.fahrenheit {
            celsius * 1.8 + 32.
        } else {
            celsius
        };
        format!("{}°", v.round() as i32)
    }
}
/// El color de una cuenta en marcha.
pub const ORANGE: u32 = 0xffff_9f45;
/// Grados Fahrenheit: a pedido o, en automático, donde se usan.
fn fahrenheit(c: &Config) -> bool {
    use windows_sys::Win32::Globalization::GetUserDefaultGeoName;
    match c.weather.units.as_str() {
        "f" => true,
        "auto" => {
            let mut name = [0u16; 8];
            unsafe {
                GetUserDefaultGeoName(name.as_mut_ptr(), name.len() as i32);
            }
            let place = crate::shell::string(&name);
            matches!(place.as_str(), "US" | "BS" | "BZ" | "KY" | "PW" | "LR")
        }
        _ => false,
    }
}
/// Junta por origen, con el origen más nuevo arriba. `find` deja lo que tenga todas sus palabras.
fn group(all: Vec<(String, Item)>, find: &str) -> Vec<Group> {
    let words: Vec<String> = find.split_whitespace().map(str::to_lowercase).collect();
    let mut all: Vec<_> = all
        .into_iter()
        .filter(|(from, i)| {
            let text = format!("{from} {} {}", i.title, i.text).to_lowercase();
            words.iter().all(|w| text.contains(w.as_str()))
        })
        .collect();
    all.sort_by_key(|v| std::cmp::Reverse(v.1.at));
    let mut out: Vec<Group> = vec![];
    for (from, item) in all {
        match out.iter_mut().find(|g| g.from == from) {
            Some(g) => g.items.push(item),
            None => out.push(Group {
                from,
                items: vec![item],
            }),
        }
    }
    out
}
#[cfg(test)]
mod test {
    use super::*;
    fn item(title: &str, at: i64) -> Item {
        Item {
            title: title.into(),
            text: String::new(),
            at,
            glyph: "",
            color: None,
            icon: None,
            open: None,
            drop: Action::Close,
        }
    }
    #[test]
    fn the_tray_is_by_origin() {
        let all = vec![
            ("Correo".to_owned(), item("viejo", 1)),
            ("n8n".into(), item("listo", 5)),
            ("Correo".into(), item("Nuevo", 9)),
        ];
        let out = group(all.clone(), "");
        let names: Vec<_> = out
            .iter()
            .map(|g| (g.from.as_str(), g.items.len()))
            .collect();
        assert_eq!(names, [("Correo", 2), ("n8n", 1)]);
        assert_eq!(out[0].items[0].title, "Nuevo");
        assert_eq!(group(all.clone(), "correo nue").len(), 1);
        assert!(group(all, "zzz").is_empty());
    }
    #[test]
    fn only_what_is_alive() {
        let mut f = Facts {
            now: 1_000_000,
            ..Default::default()
        };
        let mut c = Island::default();
        assert!(f.alive(&c).is_empty());
        let one = |start: i64| Happening {
            title: "Dentista".into(),
            start,
            end: start + 3600,
            ..Default::default()
        };
        f.next = vec![one(f.now + SOON + 60)];
        assert!(f.alive(&c).is_empty(), "falta más de una hora");
        f.next = vec![one(f.now + 720)];
        f.awake = Some("45 min".into());
        f.busy = true;
        let keys = |f: &Facts, c: &Island| f.alive(c).iter().map(|a| a.key).collect::<Vec<_>>();
        assert_eq!(keys(&f, &c), ["agenda", "mind", "awake"]);
        assert_eq!(f.alive(&c)[0].detail, "12 min");
        c.rest = vec!["awake".into(), "agenda".into()];
        assert_eq!(keys(&f, &c), ["awake", "agenda"]);
        // Empezó hace diez minutos: ya no es lo próximo.
        f.next = vec![one(f.now - 600)];
        assert_eq!(keys(&f, &c), ["awake"]);
    }
    #[test]
    fn times_in_words() {
        assert_eq!(until(-5), "ahora");
        assert_eq!(
            (until(1), until(720)),
            ("en 1 min".into(), "en 12 min".into())
        );
        assert_eq!(
            (until(5400), until(200_000)),
            ("en 2 h".into(), "en 2 d".into())
        );
        let t = local(1_735_689_600);
        // Medianoche UTC del 1/1/2025: según la zona es el 31 o el 1.
        assert!((t.wYear, t.wDay) == (2024, 31) || (t.wYear, t.wDay) == (2025, 1));
    }
}
