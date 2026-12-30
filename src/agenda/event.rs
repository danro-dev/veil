//! Un evento, cada una de sus veces, y cómo se lo cambia o se lo borra sin romper lo demás.
use super::{
    rule::{End, Rule},
    time::{clock_of, day_of, wall, Wall, DAY},
    zone::Zone,
};

/// Veces de un mismo evento en un pedido.
const TIMES: usize = 5000;
/// Lo más que dura uno.
pub const LONGEST: i64 = 3660 * DAY;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Event {
    pub uid: String,
    pub title: String,
    pub place: String,
    pub link: String,
    pub notes: String,
    /// Todo el día: `start` es una medianoche y `long` son días enteros.
    pub whole: bool,
    pub start: Wall,
    pub zone: Zone,
    /// Segundos exactos.
    pub long: i64,
    pub rule: Option<Rule>,
    /// Veces sueltas que se suman, y las que se saltean.
    pub more: Vec<Wall>,
    pub skips: Vec<Wall>,
    /// Veces que se cambiaron aparte, por la hora que tenían.
    pub changes: Vec<(Wall, Event)>,
    /// Minutos antes; en negativo, después: 9 de la mañana de un día entero es −540.
    pub alarms: Vec<i32>,
    /// Uno propio, en vez del de su calendario.
    pub color: Option<u32>,
    /// Última modificación, en UTC, y cuántas van.
    pub stamp: i64,
    pub turn: u32,
    /// Lo que trajo un archivo y VEIL no usa. Se vuelve a escribir igual.
    pub extra: Vec<String>,
}
/// Qué parte de una serie se toca.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scope {
    #[default]
    One,
    Rest,
    All,
}
/// Una de las veces: la hora con la que se la nombra, principio y fin en UTC.
#[derive(Clone, Copy, Debug)]
pub struct Time<'a> {
    pub at: Wall,
    pub start: i64,
    pub end: i64,
    pub event: &'a Event,
}
/// Un nombre que no dice nada de quién lo creó.
pub fn uid() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || {
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    };
    format!("{:016x}{:016x}@veil", part(), part())
}
impl Event {
    pub fn repeats(&self) -> bool {
        self.rule.is_some() || !self.more.is_empty()
    }
    fn zone<'a>(&'a self, home: &'a Zone) -> &'a Zone {
        match self.zone {
            _ if self.whole => home,
            Zone::Floating => home,
            _ => &self.zone,
        }
    }
    /// Principio y fin en UTC de una vez que empieza a esa hora.
    pub fn when(&self, at: Wall, home: &Zone) -> (i64, i64) {
        let zone = self.zone(home);
        let start = zone.utc(at);
        if self.whole {
            // Un día con cambio de hora no dura 24.
            (start, zone.utc(at + self.long.max(DAY)))
        } else {
            (start, start + self.long)
        }
    }
    /// Entre qué momentos puede haber algo suyo. Sin repetición es exacto.
    pub fn reach(&self, home: &Zone) -> (i64, i64) {
        let (mut from, mut to) = self.when(self.start, home);
        if let Some(r) = &self.rule {
            let end = match r.end {
                End::Day(d) => Some(wall(d + 1, 0)),
                End::Wall(w) => Some(w),
                End::Utc(t) => Some(self.zone(home).wall(t)),
                _ => None,
            };
            to = end.map_or(i64::MAX, |w| self.when(w, home).1.max(to))
        }
        for (start, end) in self
            .more
            .iter()
            .map(|w| self.when(*w, home))
            .chain(self.changes.iter().map(|c| c.1.when(c.1.start, home)))
        {
            from = from.min(start);
            to = to.max(end)
        }
        (from, to)
    }
    /// Entrega las veces que tocan ese tramo de UTC, sin orden, hasta que `give` diga que no.
    pub fn times<'a>(
        &'a self,
        home: &Zone,
        from: i64,
        to: i64,
        give: &mut dyn FnMut(Time<'a>) -> bool,
    ) {
        let touches = |start: i64, end: i64| start < to && (end > from || start >= from);
        let mut go = true;
        for (at, c) in &self.changes {
            let (start, end) = c.when(c.start, home);
            if go && touches(start, end) {
                go = give(Time {
                    at: *at,
                    start,
                    end,
                    event: c,
                })
            }
        }
        let mut each = |at: Wall| {
            if self.skips.contains(&at) || self.changes.iter().any(|c| c.0 == at) {
                return true;
            }
            let (start, end) = self.when(at, home);
            !touches(start, end)
                || give(Time {
                    at,
                    start,
                    end,
                    event: self,
                })
        };
        if !go {
            return;
        }
        let Some(rule) = &self.rule else {
            if each(self.start) {
                let more = self.more.iter().filter(|w| **w != self.start);
                more.copied().take_while(|w| each(*w)).for_each(drop)
            }
            return;
        };
        let zone = self.zone(home);
        // Un día de más de cada lado: lo exacto se decide en UTC.
        let low = from.max(i64::MIN / 4) - self.long.max(DAY) - 2 * DAY;
        let high = to.min(i64::MAX / 4) + 2 * DAY;
        let (mut left, mut own) = (TIMES, vec![]);
        rule.walk(self.start, low, high, &|w| zone.utc(w), &mut |w| {
            left -= 1;
            if self.more.contains(&w) {
                own.push(w)
            }
            go = each(w);
            go && left > 0
        });
        if go {
            let more = self.more.iter().filter(|w| !own.contains(w));
            more.copied().take_while(|w| each(*w)).for_each(drop)
        }
    }
    fn first(&self, home: &Zone) -> Option<Wall> {
        let mut first = None;
        self.times(home, i64::MIN, i64::MAX, &mut |t| {
            first = Some(t.at);
            false
        });
        first
    }
    /// Esa vez como un evento suelto, con la regla puesta para poder verla y cambiarla.
    pub fn once(&self, at: Wall) -> Event {
        let mut one = match self.changes.iter().find(|c| c.0 == at) {
            Some(c) => c.1.clone(),
            None => Event {
                start: at,
                ..self.clone()
            },
        };
        one.uid = self.uid.clone();
        one.rule = self.rule.clone();
        one.more = vec![];
        one.skips = vec![];
        one.changes = vec![];
        one
    }
    /// Cuántas veces hay antes de una hora, contando las que se saltean: así cuenta la norma.
    fn before(&self, at: Wall, home: &Zone) -> u32 {
        let mut n = 0;
        if let Some(r) = &self.rule {
            let zone = self.zone(home);
            r.walk(self.start, i64::MIN, at - 1, &|w| zone.utc(w), &mut |_| {
                n += 1;
                true
            })
        }
        n
    }
    /// Termina la serie justo antes de esa vez.
    fn cut(&mut self, at: Wall, home: &Zone) {
        let n = self.before(at, home);
        let whole = self.whole;
        if let Some(r) = &mut self.rule {
            r.end = match r.end {
                End::Count(_) => End::Count(n),
                _ if whole => End::Day(day_of(at) - 1),
                _ => End::Wall(at - 1),
            }
        }
        self.more.retain(|w| *w < at);
        self.skips.retain(|w| *w < at);
        self.changes.retain(|c| c.0 < at)
    }
    /// Pone los datos nuevos corriendo lo que estaba atado a la fecha de cada vez.
    fn moved(&self, at: Wall, new: Event) -> Event {
        let old = self.once(at);
        let days = day_of(new.start) - day_of(old.start);
        let by = new.start - old.start;
        let timed = !self.whole && !new.whole;
        let clock = clock_of(new.start);
        let go = |w: Wall| match timed {
            true => w + by,
            false => wall(day_of(w) + days, clock),
        };
        let mut out = Event {
            uid: self.uid.clone(),
            start: go(self.start),
            more: self.more.iter().map(|w| go(*w)).collect(),
            skips: self.skips.iter().map(|w| go(*w)).collect(),
            stamp: new.stamp,
            turn: self.turn + 1,
            extra: self.extra.clone(),
            ..new.clone()
        };
        if new.rule == self.rule {
            if let Some(r) = &mut out.rule {
                r.follow(day_of(old.start), day_of(new.start));
                r.end = match r.end {
                    End::Day(d) => End::Day(d + days),
                    End::Wall(w) | End::Utc(w) if out.whole => End::Day(day_of(w) + days),
                    End::Wall(w) => End::Wall(w + by),
                    End::Utc(w) => End::Utc(w + by),
                    e => e,
                }
            }
        }
        // Lo que una vez tenía distinto sigue distinto; lo que era igual al resto, cambia con él.
        for (key, c) in &self.changes {
            let mut c = c.clone();
            let take = |mine: &mut String, was: &String, now: &String| {
                if mine == was {
                    mine.clone_from(now)
                }
            };
            take(&mut c.title, &self.title, &new.title);
            take(&mut c.place, &self.place, &new.place);
            take(&mut c.link, &self.link, &new.link);
            take(&mut c.notes, &self.notes, &new.notes);
            if c.alarms == self.alarms {
                c.alarms.clone_from(&new.alarms)
            }
            if c.color == self.color {
                c.color = new.color
            }
            if c.start == *key && c.long == self.long && c.whole == self.whole {
                c.start = go(*key);
                c.long = new.long;
                c.whole = new.whole;
                c.zone = new.zone.clone()
            }
            out.changes.push((go(*key), c))
        }
        out
    }
}
/// Cambia un evento de una lista. Devuelve el nombre del que quedó con los datos nuevos.
pub fn change(
    list: &mut Vec<Event>,
    uid: &str,
    at: Wall,
    scope: Scope,
    mut new: Event,
    home: &Zone,
) -> Option<String> {
    let i = list.iter().position(|e| e.uid == uid)?;
    let old = &mut list[i];
    let first = at <= old.start;
    let scope = match scope {
        _ if !old.repeats() => Scope::All,
        Scope::Rest if first && old.more.iter().all(|w| *w >= at) => Scope::All,
        s => s,
    };
    match scope {
        Scope::One => {
            new.uid = old.uid.clone();
            new.rule = None;
            new.turn = old.turn + 1;
            new.extra = vec![];
            old.changes.retain(|c| c.0 != at);
            old.changes.push((at, new));
            old.changes.sort_by_key(|c| c.0)
        }
        Scope::All => *old = old.moved(at, new),
        Scope::Rest => {
            let same = new.rule == old.rule;
            let gone = old.before(at, home);
            let mut rest = Event {
                start: at,
                ..old.clone()
            };
            rest.more.retain(|w| *w > at);
            rest.skips.retain(|w| *w > at);
            rest.changes.retain(|c| c.0 > at);
            rest.changes
                .extend(old.changes.iter().filter(|c| c.0 == at).cloned());
            let mut rest = rest.moved(at, new);
            rest.changes.retain(|c| c.0 != rest.start);
            if let (true, Some(r)) = (same, &mut rest.rule) {
                if let End::Count(n) = &mut r.end {
                    *n = n.saturating_sub(gone).max(1)
                }
            }
            rest.uid = self::uid();
            rest.turn = 0;
            let name = rest.uid.clone();
            old.cut(at, home);
            old.turn += 1;
            if old.first(home).is_none() {
                list.remove(i);
            }
            list.push(rest);
            return Some(name);
        }
    }
    Some(uid.into())
}
pub fn remove(list: &mut Vec<Event>, uid: &str, at: Wall, scope: Scope, home: &Zone) -> bool {
    let Some(i) = list.iter().position(|e| e.uid == uid) else {
        return false;
    };
    let old = &mut list[i];
    old.turn += 1;
    match scope {
        _ if !old.repeats() => {
            // Puede ser una vez cambiada que quedó sin serie.
            old.changes.clear();
            old.skips.push(old.start)
        }
        Scope::All => {
            list.remove(i);
            return true;
        }
        Scope::One => {
            old.changes.retain(|c| c.0 != at);
            old.more.retain(|w| *w != at);
            if !old.skips.contains(&at) {
                old.skips.push(at)
            }
        }
        Scope::Rest => old.cut(at, home),
    }
    if old.first(home).is_none() {
        list.remove(i);
    }
    true
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::agenda::{ics, time::date};
    pub fn at(text: &str) -> Wall {
        ics::moment(text).unwrap().at
    }
    pub fn home() -> Zone {
        Zone::named("America/Montevideo").unwrap()
    }
    pub fn event(title: &str, start: &str, minutes: i64, rule: &str) -> Event {
        let when = ics::moment(start).unwrap();
        Event {
            uid: title.into(),
            title: title.into(),
            whole: when.whole,
            start: when.at,
            zone: if when.whole { Zone::Floating } else { home() },
            long: minutes * 60,
            rule: Rule::read(rule),
            ..Default::default()
        }
    }
    /// «0104 Gym 07:00» de cada vez en 2027, en orden.
    pub fn seen(list: &[Event]) -> Vec<String> {
        let mut out = vec![];
        let (from, to) = (at("20270101"), at("20280101"));
        for e in list {
            e.times(&home(), from, to, &mut |t| {
                out.push((t.start, t.event.title.clone(), t.event.whole));
                true
            })
        }
        out.sort();
        out.iter()
            .map(|(start, title, whole)| {
                let w = home().wall(*start);
                let ((_, m, d), c) = (date(day_of(w)), clock_of(w) / 60);
                match whole {
                    true => format!("{m:02}{d:02} {title}"),
                    false => format!("{m:02}{d:02} {title} {:02}:{:02}", c / 60, c % 60),
                }
            })
            .collect()
    }
    const WEEKLY: &str = "FREQ=WEEKLY;COUNT=4";
    fn gym() -> Vec<Event> {
        vec![event("Gym", "20270104T070000", 60, WEEKLY)]
    }
    #[test]
    fn one_changes_alone() {
        let mut list = gym();
        let third = at("20270118T070000");
        let mut new = list[0].once(third);
        new.title = "Pileta".into();
        new.start += 3600 + DAY;
        change(&mut list, "Gym", third, Scope::One, new, &home());
        let want = [
            "0104 Gym 07:00",
            "0111 Gym 07:00",
            "0119 Pileta 08:00",
            "0125 Gym 07:00",
        ];
        assert_eq!(seen(&list), want);
        // La misma vez, otra vez, y borrada después.
        let mut new = list[0].once(third);
        assert_eq!(new.title, "Pileta");
        new.title = "Yoga".into();
        change(&mut list, "Gym", third, Scope::One, new, &home());
        assert_eq!(seen(&list)[2], "0119 Yoga 08:00");
        assert!(remove(&mut list, "Gym", third, Scope::One, &home()));
        assert_eq!(seen(&list), [want[0], want[1], want[3]]);
        // Sin ninguna vez a la vista, el evento se va.
        for d in ["20270104T070000", "20270111T070000", "20270125T070000"] {
            assert_eq!(list.len(), 1);
            remove(&mut list, "Gym", at(d), Scope::One, &home());
        }
        assert!(list.is_empty());
        assert!(!remove(&mut list, "Gym", third, Scope::All, &home()));
    }
    #[test]
    fn the_rest_changes_together() {
        let mut list = gym();
        let (first, third) = (list[0].start, at("20270118T070000"));
        // Antes, una vez de cada mitad cambiada y otra salteada.
        for (d, name) in [("20270111T070000", "A"), ("20270125T070000", "B")] {
            let mut new = list[0].once(at(d));
            new.title = name.into();
            change(&mut list, "Gym", at(d), Scope::One, new, &home());
        }
        let mut new = list[0].once(third);
        new.start += DAY + 1800;
        new.title = "Pesas".into();
        let name = change(&mut list, "Gym", third, Scope::Rest, new, &home()).unwrap();
        assert_ne!(name, "Gym");
        let want = [
            "0104 Gym 07:00",
            "0111 A 07:00",
            "0119 Pesas 07:30",
            "0126 B 07:30",
        ];
        assert_eq!(seen(&list), want);
        assert_eq!(list[1].rule.as_ref().unwrap().end, End::Count(2));
        // Desde la primera es lo mismo que todas.
        let mut new = list[0].once(first);
        new.title = "Pileta".into();
        change(&mut list, "Gym", first, Scope::Rest, new, &home());
        assert_eq!(
            (list.len(), seen(&list)[0].as_str()),
            (2, "0104 Pileta 07:00")
        );
        remove(
            &mut list,
            &name,
            at("20270126T073000"),
            Scope::Rest,
            &home(),
        );
        assert_eq!(seen(&list).len(), 3);
        // Sin cantidad se corta con una fecha.
        let mut list = vec![event("Pan", "20270101", 1440, "FREQ=DAILY")];
        remove(&mut list, "Pan", at("20270104"), Scope::Rest, &home());
        assert_eq!(seen(&list), ["0101 Pan", "0102 Pan", "0103 Pan"]);
    }
    #[test]
    fn all_move_together() {
        let mut list = vec![event(
            "Gym",
            "20270104T070000",
            60,
            "FREQ=WEEKLY;COUNT=5;BYDAY=MO,WE",
        )];
        remove(&mut list, "Gym", at("20270111T070000"), Scope::One, &home());
        let sixth = at("20270106T070000");
        let mut new = list[0].once(sixth);
        new.title = "Pileta".into();
        change(&mut list, "Gym", sixth, Scope::One, new, &home());
        assert_eq!(
            seen(&list),
            [
                "0104 Gym 07:00",
                "0106 Pileta 07:00",
                "0113 Gym 07:00",
                "0118 Gym 07:00"
            ]
        );
        // El de los lunes pasa a los martes, a las 8 y media: lo borrado sigue borrado.
        let monday = at("20270118T070000");
        let mut new = list[0].once(monday);
        new.start += DAY + 5400;
        new.place = "Club".into();
        change(&mut list, "Gym", monday, Scope::All, new, &home());
        assert_eq!(list[0].changes[0].1.place, "Club");
        let all = seen(&list);
        assert_eq!(all[0], "0105 Gym 08:30");
        assert!(!all.contains(&"0112 Gym 08:30".into()), "{all:?}");
        assert!(all.iter().all(|t| t.ends_with("08:30")), "{all:?}");
        // De una hora a todo el día.
        let mut list = gym();
        let second = at("20270111T070000");
        remove(&mut list, "Gym", second, Scope::One, &home());
        let mut new = list[0].once(at("20270118T070000"));
        (new.whole, new.start, new.long) = (true, at("20270118"), DAY);
        change(
            &mut list,
            "Gym",
            at("20270118T070000"),
            Scope::All,
            new,
            &home(),
        );
        assert_eq!(seen(&list), ["0104 Gym", "0118 Gym", "0125 Gym"]);
    }
    #[test]
    fn a_single_one_is_replaced() {
        let mut list = vec![event("Dentista", "20270310T153000", 60, "")];
        let mut new = list[0].once(list[0].start);
        new.start += 7 * DAY;
        new.rule = Rule::read("FREQ=MONTHLY;COUNT=2");
        let start = list[0].start;
        change(&mut list, "Dentista", start, Scope::One, new, &home());
        assert_eq!(seen(&list), ["0317 Dentista 15:30", "0417 Dentista 15:30"]);
        assert_eq!(list[0].turn, 1);
        let mut list = vec![event("Dentista", "20270310T153000", 60, "")];
        assert!(remove(&mut list, "Dentista", 0, Scope::One, &home()) && list.is_empty());
    }
    #[test]
    fn keeps_its_hour_across_a_change() {
        // En Nueva York la hora cambia el 14 de marzo: la reunión sigue a las 9 de allá.
        let ny = Zone::named("America/New_York").unwrap();
        let mut e = event("Llamada", "20270311T090000", 30, "FREQ=DAILY;COUNT=5");
        e.zone = ny.clone();
        let all = seen(&[e.clone()]);
        assert_eq!(all[2], "0313 Llamada 11:00");
        assert_eq!(all[3], "0314 Llamada 10:00");
        // Un día entero de cambio de hora dura 23 horas.
        let day = event("Feria", "20270314", 1440, "");
        let (a, b) = day.when(day.start, &ny);
        assert_eq!(b - a, 23 * 3600);
        // Una noche de trabajo que empieza la víspera sigue tocando el día siguiente.
        let night = event("Guardia", "20270310T220000", 600, "FREQ=WEEKLY");
        let day = home().utc(at("20270318"));
        let mut n = 0;
        night.times(&home(), day, day + DAY, &mut |t| {
            assert_eq!(t.at, at("20270317T220000"));
            n += 1;
            true
        });
        assert_eq!(n, 1);
    }
    #[test]
    fn loose_dates_join_the_series() {
        let mut e = event("Curso", "20270104T190000", 60, "FREQ=WEEKLY;COUNT=2");
        e.more = vec![at("20270111T190000"), at("20270220T100000")];
        let want = ["0104 Curso 19:00", "0111 Curso 19:00", "0220 Curso 10:00"];
        assert_eq!(seen(&[e.clone()]), want);
        e.rule = None;
        assert_eq!(seen(&[e.clone()]), want);
        assert_eq!(e.reach(&home()).1, home().utc(at("20270220T110000")));
        let mut list = vec![e];
        remove(
            &mut list,
            "Curso",
            at("20270111T190000"),
            Scope::One,
            &home(),
        );
        assert_eq!(seen(&list), [want[0], want[2]]);
    }
    #[test]
    fn names_are_different() {
        let all: std::collections::HashSet<_> = (0..1000).map(|_| uid()).collect();
        assert_eq!(all.len(), 1000)
    }
}
