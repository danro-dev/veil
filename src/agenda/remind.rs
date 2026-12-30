//! Recordatorios: qué avisar y cuándo, sin repetir al reiniciar y sin perder lo que pasó con el equipo
//! dormido. Solo decide; de mostrarlo se ocupa quien lo llama.
use super::store::{atomic, Book, Item, Key};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Hasta cuándo se mira para atrás: más viejo que esto ya no le sirve a nadie.
const PAST: i64 = 3 * 86_400;
/// Cuánto se prepara por adelantado, y cada cuánto se rehace.
const AHEAD: i64 = 6 * 3600;
const AGAIN: i64 = 3600;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Later {
    when: i64,
    cal: String,
    uid: String,
    at: i64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Todo lo anterior a este momento ya se avisó.
    until: i64,
    later: Vec<Later>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    /// Está por empezar o pasando.
    One(Item),
    /// Varios juntos: uno por uno taparían la pantalla.
    Many(Vec<Item>),
    /// Terminó mientras el equipo no estaba.
    Missed(Vec<Item>),
}
#[derive(Debug, Default)]
pub struct Watch {
    kept: Kept,
    file: Option<PathBuf>,
    queue: Vec<(i64, Item)>,
    built: i64,
}
impl Watch {
    pub fn open(file: Option<PathBuf>, now: i64) -> Self {
        let text = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        let kept = text.and_then(|t| toml::from_str::<Kept>(&t).ok());
        // La primera vez no hay nada que recuperar.
        let kept = kept.unwrap_or(Kept {
            until: now,
            later: vec![],
        });
        Self {
            kept,
            file,
            ..Default::default()
        }
    }
    fn save(&self) {
        if let (Some(f), Ok(text)) = (&self.file, toml::to_string(&self.kept)) {
            let _ = atomic(f, text.as_bytes());
        }
    }
    /// Si hay que volver a mirar los calendarios.
    pub fn old(&self, now: i64) -> bool {
        self.built == 0 || !(self.built..self.built + AGAIN).contains(&now)
    }
    pub fn build(&mut self, book: &Book, now: i64, on: bool) {
        // Si el reloj volvió para atrás, lo que falta tiene que avisar igual.
        if !on || self.kept.until > now + 60 {
            self.kept.until = now
        }
        let from = self.kept.until.max(now - PAST);
        self.queue = if on {
            book.alerts(from, now + AHEAD)
        } else {
            vec![]
        };
        self.kept.later.retain(|l| l.when > now - PAST);
        for l in &self.kept.later {
            let key = Key {
                cal: l.cal.clone(),
                uid: l.uid.clone(),
                at: l.at,
            };
            if let (Some(i), true) = (book.find_item(&key), on) {
                self.queue.push((l.when, i))
            }
        }
        self.queue.sort_by_key(|q| q.0);
        self.built = now
    }
    /// Algo cambió: lo que ya pasó no vuelve a avisar por haberse anotado tarde.
    pub fn renew(&mut self, book: &Book, now: i64, on: bool) {
        if self.queue.first().is_none_or(|q| q.0 > now) && self.kept.until < now {
            self.kept.until = now;
            self.save()
        }
        self.build(book, now, on)
    }
    pub fn due(&mut self, now: i64) -> Vec<Call> {
        let n = self.queue.partition_point(|q| q.0 <= now);
        if n == 0 {
            return vec![];
        }
        let (mut soon, mut gone): (Vec<Item>, Vec<Item>) = (vec![], vec![]);
        for (_, i) in self.queue.drain(..n) {
            let list = if i.end > now || i.start > now - 600 {
                &mut soon
            } else {
                &mut gone
            };
            // Dos avisos del mismo evento que llegan juntos son uno.
            if !list.iter().any(|o| o.key == i.key) {
                list.push(i)
            }
        }
        self.kept.until = now + 1;
        self.kept.later.retain(|l| l.when > now);
        self.save();
        let mut out = vec![];
        if !gone.is_empty() {
            out.push(Call::Missed(gone))
        }
        if soon.len() > 3 {
            out.push(Call::Many(soon))
        } else {
            out.extend(soon.into_iter().map(Call::One))
        }
        out
    }
    pub fn snooze(&mut self, item: Item, now: i64, minutes: i64) {
        let when = now + minutes * 60;
        self.kept
            .later
            .retain(|l| l.uid != item.key.uid || l.at != item.key.at);
        self.kept.later.push(Later {
            when,
            cal: item.key.cal.clone(),
            uid: item.key.uid.clone(),
            at: item.key.at,
        });
        self.save();
        self.queue.push((when, item));
        self.queue.sort_by_key(|q| q.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::{
        event::tests::{at, event, home},
        store::tests::{def, Folder},
    };
    fn utc(s: &str) -> i64 {
        home().utc(at(s))
    }
    fn book() -> Book {
        let mut list = vec![];
        for (name, start, long) in [
            ("Ayer", "20270104T100000", 60),
            ("Dentista", "20270105T153000", 60),
            ("Noche", "20270105T220000", 60),
        ] {
            let mut e = event(name, start, long, "");
            e.alarms = vec![10, 30];
            list.push(e)
        }
        Book::with(home(), vec![(def("a"), list)])
    }
    fn names(calls: &[Call]) -> Vec<String> {
        calls
            .iter()
            .map(|c| {
                let all = |l: &[Item]| {
                    l.iter()
                        .map(|i| i.title.clone())
                        .collect::<Vec<_>>()
                        .join("+")
                };
                match c {
                    Call::One(i) => i.title.clone(),
                    Call::Many(l) => format!("varios {}", all(l)),
                    Call::Missed(l) => format!("perdido {}", all(l)),
                }
            })
            .collect()
    }
    #[test]
    fn each_one_once() {
        let f = Folder::new("agenda-avisos");
        let file = Some(f.0.join("avisos.toml"));
        let b = book();
        let mut w = Watch::open(file.clone(), utc("20270105T140000"));
        w.build(&b, utc("20270105T140000"), true);
        assert!(w.due(utc("20270105T145958")).is_empty());
        assert_eq!(names(&w.due(utc("20270105T150000"))), ["Dentista"]);
        assert!(w.due(utc("20270105T150002")).is_empty());
        // Se cierra y se abre: lo avisado no se repite y el segundo aviso llega.
        let mut w = Watch::open(file.clone(), utc("20270105T150010"));
        w.build(&b, utc("20270105T150010"), true);
        assert!(w.due(utc("20270105T151958")).is_empty());
        assert_eq!(names(&w.due(utc("20270105T152000"))), ["Dentista"]);
        // Pospuesto cinco minutos, también después de reiniciar.
        let i = b.days(super::super::time::day_of(at("20270105")), 1)[0].clone();
        w.snooze(i, utc("20270105T152000"), 5);
        let mut w = Watch::open(file, utc("20270105T152100"));
        w.build(&b, utc("20270105T152100"), true);
        assert!(w.due(utc("20270105T152459")).is_empty());
        assert_eq!(names(&w.due(utc("20270105T152500"))), ["Dentista"]);
        w.build(&b, utc("20270105T152600"), true);
        assert!(w.due(utc("20270105T160000")).is_empty());
    }
    #[test]
    fn sleeping_does_not_lose_them() {
        let b = book();
        let mut w = Watch::open(None, utc("20270104T080000"));
        w.build(&b, utc("20270104T080000"), true);
        // Vuelve al otro día, con el turno del dentista por empezar.
        let now = utc("20270105T152500");
        assert!(w.old(now));
        w.build(&b, now, true);
        assert_eq!(names(&w.due(now)), ["perdido Ayer", "Dentista"]);
        w.build(&b, now + 5, true);
        assert!(w.due(now + 5).is_empty());
        // Una semana después no se desentierra nada.
        let mut w = Watch::open(None, utc("20270104T080000"));
        let now = utc("20270112T100000");
        w.build(&b, now, true);
        assert!(w.due(now).is_empty());
    }
    #[test]
    fn late_notes_and_odd_clocks() {
        let mut b = book();
        let now = utc("20270105T170000");
        let mut w = Watch::open(None, now);
        w.build(&b, now, true);
        // Algo anotado cuando ya pasó no avisa que se perdió.
        let mut e = event("Tarde", "20270105T120000", 30, "");
        e.alarms = vec![10];
        b.add("a", e).unwrap();
        w.renew(&b, now + 100, true);
        assert!(w.due(now + 100).is_empty());
        // El reloj vuelve un día: los avisos siguen saliendo.
        let back = utc("20270104T093000");
        w.build(&b, back, true);
        assert_eq!(names(&w.due(utc("20270104T095000"))), ["Ayer"]);
        // Apagados, no se juntan para después.
        w.build(&b, utc("20270105T160000"), false);
        assert!(w.due(utc("20270105T160001")).is_empty());
        w.build(&b, utc("20270105T160100"), true);
        assert!(w.due(utc("20270105T160101")).is_empty());
        // Más de tres juntos son uno solo.
        for i in 0..4 {
            let mut e = event(&format!("R{i}"), "20270105T180000", 30, "");
            e.alarms = vec![10];
            b.add("a", e).unwrap();
        }
        w.renew(&b, utc("20270105T170500"), true);
        assert_eq!(
            names(&w.due(utc("20270105T175000"))),
            ["varios R0+R1+R2+R3"]
        );
    }
}
