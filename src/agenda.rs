//! El calendario de verdad: eventos propios, calendarios suscritos y recordatorios.
pub mod board;
pub mod event;
pub mod feed;
pub mod ics;
pub mod own;
mod page;
pub mod remind;
pub mod rule;
mod run;
#[cfg(any(test, debug_assertions))]
pub mod sample;
pub mod say;
pub mod store;
pub mod time;
pub mod words;
pub mod zone;

use crate::ambient;
pub use run::State;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use store::{Book, Item, Key};
use time::{clock_of, day_of, Day};
use zone::Zone;

/// El calendario que hay aunque nadie haya creado ninguno.
pub const FIRST: &str = "personal";
/// Calendarios como mucho, entre propios y suscritos.
pub const MOST: usize = 24;

/// Un calendario en config.toml. La dirección de uno suscrito es secreta y no va acá.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Def {
    pub id: String,
    pub name: String,
    /// Vacío, el que le toque.
    pub color: String,
    pub on: bool,
    pub feed: bool,
    pub alerts: bool,
}
impl Default for Def {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            color: String::new(),
            on: true,
            feed: false,
            alerts: true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Agenda {
    /// auto, monday, saturday o sunday.
    pub first: String,
    pub weeks: bool,
    pub alerts: bool,
    /// Minutos antes de fábrica; -1 es sin aviso.
    pub remind: i32,
    /// month, week o agenda.
    pub view: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub calendars: Vec<Def>,
}
impl Default for Agenda {
    fn default() -> Self {
        Self {
            first: "auto".into(),
            weeks: false,
            alerts: true,
            remind: 10,
            view: "month".into(),
            calendars: vec![],
        }
    }
}
impl Agenda {
    pub fn valid(&self) -> bool {
        let ids: std::collections::HashSet<_> = self.calendars.iter().map(|d| &d.id).collect();
        (-1..=40_320).contains(&self.remind)
            && self.calendars.len() <= MOST
            && ids.len() == self.calendars.len()
            && self.calendars.iter().all(|d| {
                store::safe(&d.id)
                    && d.name.chars().count() <= 60
                    && !d.name.contains(|c: char| c.is_control())
                    && (d.color.is_empty() || crate::themes::hex(&d.color).is_some())
            })
    }
    pub fn defs(&self) -> Vec<Def> {
        // Siempre hay uno donde escribir.
        let mut list = self.calendars.clone();
        if list.iter().all(|d| d.feed) {
            list.insert(
                0,
                Def {
                    id: FIRST.into(),
                    ..Default::default()
                },
            )
        }
        list
    }
    /// Con qué día empieza la semana: 0 es lunes.
    pub fn first_day(&self) -> i32 {
        match self.first.as_str() {
            "monday" => 0,
            "saturday" => 5,
            "sunday" => 6,
            _ => region().0,
        }
    }
    pub fn remind(&self) -> Option<i32> {
        (self.remind >= 0).then_some(self.remind)
    }
}
/// Primer día de la semana y si el día va antes que el mes, según la región de Windows.
pub fn region() -> (i32, bool) {
    static HERE: std::sync::OnceLock<(i32, bool)> = std::sync::OnceLock::new();
    if cfg!(test) {
        return (0, true);
    }
    *HERE.get_or_init(|| {
        use windows_sys::Win32::Globalization::*;
        let ask = |what: u32| {
            let mut out = [0u16; 80];
            unsafe {
                GetLocaleInfoEx(std::ptr::null(), what, out.as_mut_ptr(), out.len() as i32);
            }
            crate::shell::string(&out)
        };
        let first = ask(LOCALE_IFIRSTDAYOFWEEK).parse().unwrap_or(0);
        // «d/M/yyyy» o «M/d/yyyy»: manda lo que aparezca primero.
        let short = ask(LOCALE_SSHORTDATE);
        let day_first = short.find('d') < short.find('M') || short.starts_with('y');
        (first, day_first)
    })
}
/// Una vez concreta de un evento. Las horas son segundos desde 1970 en UTC.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Happening {
    pub id: String,
    pub title: String,
    pub place: String,
    /// Para entrar a la reunión, si trae uno.
    pub link: String,
    pub start: i64,
    pub end: i64,
    /// Dura el día entero: `start` es la medianoche local.
    pub whole: bool,
    pub color: u32,
}
impl From<&Item> for Happening {
    fn from(i: &Item) -> Self {
        Self {
            id: i.key.text(),
            title: i.title().into(),
            place: i.place.clone(),
            link: i.link.clone(),
            start: i.start,
            end: i.end,
            whole: i.whole,
            color: i.color,
        }
    }
}
impl Key {
    pub fn text(&self) -> String {
        format!("{}|{}|{}", self.cal, self.at, self.uid)
    }
    pub fn read(text: &str) -> Option<Self> {
        let mut parts = text.splitn(3, '|');
        Some(Self {
            cal: parts.next()?.into(),
            at: parts.next()?.parse().ok()?,
            uid: parts.next()?.into(),
        })
    }
}
/// El próximo evento, como lo muestra la barra.
#[derive(Clone, Debug, PartialEq)]
pub struct Coming {
    pub key: Key,
    pub text: String,
    pub color: u32,
}
/// Lo que se puede pedir desde cualquier parte.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// La página grande, en ese día o en el que estaba.
    Open(Option<Day>),
    Show(Key),
    New,
    /// Escribir un evento con palabras; lo que ya esté escrito viene puesto.
    Quick(String),
    /// Agrega lo que diga el texto, sin abrir nada.
    Add(String),
    Refresh,
    Snooze(Key),
    Join(String),
    Page(board::Do),
    /// Los calendarios, desde Personalización.
    Own(own::Own),
}
thread_local! {
    /// Un solo libro para todo lo que dibuja: la página, la barra, los widgets y el buscador.
    static BOOK: RefCell<Book> = RefCell::new(Book::default());
}
pub fn with<T>(f: impl FnOnce(&Book) -> T) -> T {
    BOOK.with_borrow(f)
}
pub fn change<T>(f: impl FnOnce(&mut Book) -> T) -> T {
    BOOK.with_borrow_mut(f)
}
/// Qué día es acá y qué hora, en segundos.
pub fn here() -> (Day, i64) {
    let wall = with(|b| match b.home {
        // Antes de leer los calendarios alcanza con el reloj de Windows.
        Zone::Floating => {
            let t = crate::system::now();
            let day = time::day(t.wYear.into(), t.wMonth.into(), t.wDay.into());
            let clock = i64::from(t.wHour) * 3600 + i64::from(t.wMinute) * 60;
            time::wall(day, clock + i64::from(t.wSecond))
        }
        _ => b.home.wall(now()),
    });
    (day_of(wall), clock_of(wall))
}
thread_local! {
    /// La hora de una prueba o de una vista previa, para que salgan siempre iguales.
    static FIXED: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}
/// Segundos desde 1970.
pub fn now() -> i64 {
    FIXED.get().unwrap_or_else(ambient::unix)
}
#[cfg(debug_assertions)]
pub fn freeze(at: i64) {
    FIXED.set(Some(at))
}
pub fn sense() -> words::Sense {
    let (today, now) = here();
    words::Sense {
        today,
        now,
        day_first: region().1,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        event::tests::{at, event, home},
        store::tests::def,
        *,
    };
    use crate::Config;
    #[test]
    fn next_ones_come_from_memory() {
        let utc = |s: &str| home().utc(at(s));
        freeze(utc("20270104T103000"));
        change(|b| {
            *b = Book::with(
                home(),
                vec![(
                    def("a"),
                    vec![
                        event("Pasado", "20270104T080000", 60, ""),
                        event("Ahora", "20270104T100000", 60, ""),
                        event("Gym", "20270104T190000", 60, "FREQ=DAILY"),
                        event("Feriado", "20270106", 1440, ""),
                    ],
                )],
            )
        });
        let mut s = State::default();
        assert!(s.next(5).is_empty());
        s.show();
        let next = s.next(4);
        let names: Vec<_> = next.iter().map(|h| h.title.as_str()).collect();
        assert_eq!(names, ["Ahora", "Gym", "Gym", "Feriado"]);
        assert_eq!(next[0].start, utc("20270104T100000"));
        assert!(!s.fill(now()) && next[3].whole);
        let key = Key::read(&next[1].id).unwrap();
        assert_eq!((key.cal.as_str(), key.uid.as_str()), ("a", "Gym"));
        assert_eq!(Key::read(&key.text()), Some(key));
        freeze(utc("20270104T110001"));
        assert_eq!(s.next(1)[0].title, "Gym");
        assert_eq!(here(), (day_of(at("20270104")), 11 * 3600 + 1));
    }
    #[test]
    fn settings_are_checked() {
        let mut a = Agenda::default();
        assert!(a.valid() && a.defs().len() == 1 && a.remind() == Some(10));
        a.remind = -1;
        assert!(a.valid() && a.remind().is_none());
        a.calendars = vec![def("trabajo"), def("casa")];
        assert!(a.valid());
        for bad in ["../x", "", "con", "Mayus", "trabajo"] {
            a.calendars[1].id = bad.into();
            assert!(!a.valid(), "{bad}")
        }
        a.calendars[1].id = "casa".into();
        a.calendars[1].color = "rojo".into();
        assert!(!a.valid());
        // Solo con suscritos hay igual uno donde escribir.
        a.calendars = vec![Def {
            feed: true,
            ..def("feriados")
        }];
        assert_eq!((a.defs().len(), a.defs()[0].id.as_str()), (2, FIRST));
        // Ida y vuelta por config.toml.
        let mut c = Config::factory();
        c.agenda = a;
        let text = toml::to_string(&c).unwrap();
        assert_eq!(crate::config::parse(&text).unwrap().agenda, c.agenda);
    }
}
