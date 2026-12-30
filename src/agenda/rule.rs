//! Repeticiones: la RRULE entera de la RFC 5545. Trabaja con horas de reloj; de la zona se ocupa quien
//! la llama.
use super::{
    ics,
    time::{
        clock_of, date, day, day_of, leap, length, wall, week, week_start, weekday, weeks_in, Day,
        Wall, RANGE,
    },
};

pub const NAMES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
/// Vueltas como mucho: una regla que nunca se cumple no puede colgar nada.
const TURNS: u32 = 60_000;
/// Y veces como mucho, aunque ninguna caiga en lo pedido: «cada segundo, mil millones de veces»
/// también viene en un archivo ajeno.
const GIVEN: u32 = 200_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub enum Freq {
    Secondly,
    Minutely,
    Hourly,
    #[default]
    Daily,
    Weekly,
    Monthly,
    Yearly,
}
const FREQS: [(Freq, &str); 7] = [
    (Freq::Secondly, "SECONDLY"),
    (Freq::Minutely, "MINUTELY"),
    (Freq::Hourly, "HOURLY"),
    (Freq::Daily, "DAILY"),
    (Freq::Weekly, "WEEKLY"),
    (Freq::Monthly, "MONTHLY"),
    (Freq::Yearly, "YEARLY"),
];
/// Hasta cuándo, contando el último.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum End {
    #[default]
    Never,
    Count(u32),
    Day(Day),
    Wall(Wall),
    Utc(i64),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub freq: Freq,
    /// Cada cuántos.
    pub every: i32,
    pub end: End,
    pub seconds: Vec<i32>,
    pub minutes: Vec<i32>,
    pub hours: Vec<i32>,
    /// Cuál del mes o del año, con 0 si son todos, y qué día: 0 es lunes.
    pub days: Vec<(i32, i32)>,
    pub month_days: Vec<i32>,
    pub year_days: Vec<i32>,
    pub weeks: Vec<i32>,
    pub months: Vec<i32>,
    pub positions: Vec<i32>,
    /// Con qué día empieza la semana.
    pub first: i32,
}
impl Default for Rule {
    fn default() -> Self {
        Self::new(Freq::Daily)
    }
}
impl Rule {
    pub fn new(freq: Freq) -> Self {
        Self {
            freq,
            every: 1,
            end: End::Never,
            seconds: vec![],
            minutes: vec![],
            hours: vec![],
            days: vec![],
            month_days: vec![],
            year_days: vec![],
            weeks: vec![],
            months: vec![],
            positions: vec![],
            first: 0,
        }
    }
    pub fn read(text: &str) -> Option<Self> {
        let list = |v: &str, range: std::ops::RangeInclusive<i32>, zero: bool| {
            let mut out: Vec<i32> = v
                .split(',')
                .take(400)
                .filter_map(|n| n.trim().parse().ok())
                .filter(|n| range.contains(n) && (zero || *n != 0))
                .collect();
            out.sort();
            out.dedup();
            (!out.is_empty()).then_some(out)
        };
        let mut r = Self::default();
        let mut known = false;
        for part in text.trim().split(';').take(40) {
            let Some((key, v)) = part.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match key.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    r.freq = FREQS.iter().find(|f| f.1.eq_ignore_ascii_case(v))?.0;
                    known = true
                }
                "INTERVAL" => r.every = v.parse().unwrap_or(1).clamp(1, 10_000),
                "COUNT" => r.end = End::Count(v.parse().ok()?),
                "UNTIL" => {
                    let t = ics::moment(v)?;
                    r.end = match (t.whole, t.utc) {
                        (true, _) => End::Day(day_of(t.at)),
                        (_, true) => End::Utc(t.at),
                        _ => End::Wall(t.at),
                    }
                }
                "BYSECOND" => r.seconds = list(v, 0..=59, true)?,
                "BYMINUTE" => r.minutes = list(v, 0..=59, true)?,
                "BYHOUR" => r.hours = list(v, 0..=23, true)?,
                "BYMONTHDAY" => r.month_days = list(v, -31..=31, false)?,
                "BYYEARDAY" => r.year_days = list(v, -366..=366, false)?,
                "BYWEEKNO" => r.weeks = list(v, -53..=53, false)?,
                "BYMONTH" => r.months = list(v, 1..=12, false)?,
                "BYSETPOS" => r.positions = list(v, -366..=366, false)?,
                "BYDAY" => {
                    for d in v.split(',').take(400) {
                        r.days.extend(day_name(d))
                    }
                    if r.days.is_empty() {
                        return None;
                    }
                }
                "WKST" => r.first = day_name(v).map_or(0, |d| d.1),
                // Otros calendarios, como el hebreo, no se saben contar.
                "RSCALE" if !v.eq_ignore_ascii_case("GREGORIAN") => return None,
                _ => {}
            }
        }
        known.then_some(r)
    }
    pub fn write(&self) -> String {
        let name = FREQS.iter().find(|f| f.0 == self.freq).map_or("", |f| f.1);
        let mut out = format!("FREQ={name}");
        if self.every != 1 {
            out += &format!(";INTERVAL={}", self.every)
        }
        match self.end {
            End::Never => {}
            End::Count(n) => out += &format!(";COUNT={n}"),
            End::Day(d) => out += &format!(";UNTIL={}", ics::day_stamp(d)),
            End::Wall(w) => out += &format!(";UNTIL={}", ics::stamp(w)),
            End::Utc(t) => out += &format!(";UNTIL={}Z", ics::stamp(t)),
        }
        for (key, list) in [
            ("BYSECOND", &self.seconds),
            ("BYMINUTE", &self.minutes),
            ("BYHOUR", &self.hours),
            ("BYMONTHDAY", &self.month_days),
            ("BYYEARDAY", &self.year_days),
            ("BYWEEKNO", &self.weeks),
            ("BYMONTH", &self.months),
            ("BYSETPOS", &self.positions),
        ] {
            if !list.is_empty() {
                let list: Vec<_> = list.iter().map(i32::to_string).collect();
                out += &format!(";{key}={}", list.join(","))
            }
        }
        if !self.days.is_empty() {
            let list: Vec<_> = self
                .days
                .iter()
                .map(|(n, w)| match n {
                    0 => NAMES[*w as usize].to_owned(),
                    n => format!("{n}{}", NAMES[*w as usize]),
                })
                .collect();
            out += &format!(";BYDAY={}", list.join(","))
        }
        if self.first != 0 {
            out += &format!(";WKST={}", NAMES[self.first as usize])
        }
        out
    }
    /// Con lo que no dice y se toma del comienzo.
    fn filled(&self, start: Wall) -> Self {
        let mut r = self.clone();
        let at = day_of(start);
        let (_, m, d) = date(at);
        let bare = r.days.is_empty()
            && r.month_days.is_empty()
            && r.year_days.is_empty()
            && r.weeks.is_empty();
        match r.freq {
            Freq::Yearly if bare => {
                if r.months.is_empty() {
                    r.months = vec![m]
                }
                r.month_days = vec![d]
            }
            Freq::Yearly if r.days.is_empty() && !r.weeks.is_empty() => {
                r.days = vec![(0, weekday(at))]
            }
            Freq::Monthly if bare => r.month_days = vec![d],
            Freq::Weekly if r.days.is_empty() => r.days = vec![(0, weekday(at))],
            _ => {}
        }
        r
    }
    /// El primer día desde uno dado que cumple la regla, sin contar cada cuánto.
    pub fn next_day(&self, from: Day) -> Day {
        (from..from + 366 * 9)
            .find(|d| self.fits(*d))
            .unwrap_or(from)
    }
    fn fits(&self, at: Day) -> bool {
        let (y, m, d) = date(at);
        if !self.months.is_empty() && !self.months.contains(&m) {
            return false;
        }
        let long = length(y, m);
        let month_day = |n: &i32| *n == d || *n == d - long - 1;
        if !self.month_days.is_empty() && !self.month_days.iter().any(month_day) {
            return false;
        }
        let (of, total) = (at - day(y, 1, 1) + 1, 365 + i32::from(leap(y)));
        let year_day = |n: &i32| *n == of || *n == of - total - 1;
        if !self.year_days.is_empty() && !self.year_days.iter().any(year_day) {
            return false;
        }
        if !self.weeks.is_empty() && self.freq == Freq::Yearly {
            let (y, w) = week(at, self.first);
            let last = weeks_in(y, self.first);
            if !self.weeks.iter().any(|n| *n == w || *n == w - last - 1) {
                return false;
            }
        }
        // «El segundo martes» es del mes, o del año si la regla es anual y no dice meses.
        let of_month =
            self.freq == Freq::Monthly || self.freq == Freq::Yearly && !self.months.is_empty();
        let own = weekday(at);
        let named = |&(n, w): &(i32, i32)| {
            w == own
                && match n {
                    0 => true,
                    _ if of_month => n == (d + 6) / 7 || -n == (long - d) / 7 + 1,
                    _ if self.freq == Freq::Yearly => {
                        n == (of + 6) / 7 || -n == (total - of) / 7 + 1
                    }
                    _ => true,
                }
        };
        self.days.is_empty() || self.days.iter().any(named)
    }
    /// Horas del día que corresponden, en segundos.
    fn clocks(&self, start: Wall) -> Vec<i64> {
        let own = clock_of(start);
        let or = |list: &[i32], usual: i64| -> Vec<i64> {
            if list.is_empty() {
                vec![usual]
            } else {
                list.iter().map(|v| i64::from(*v)).collect()
            }
        };
        let mut out = vec![];
        for h in or(&self.hours, own / 3600) {
            for m in or(&self.minutes, own / 60 % 60) {
                for s in or(&self.seconds, own % 60) {
                    if out.len() < 1500 {
                        out.push(h * 3600 + m * 60 + s)
                    }
                }
            }
        }
        out.sort();
        out
    }
    /// Los que quedan de un período según su lugar en él.
    fn placed(&self, set: Vec<Wall>) -> Vec<Wall> {
        if self.positions.is_empty() {
            return set;
        }
        let long = set.len() as i32;
        let mut out: Vec<Wall> = self
            .positions
            .iter()
            .map(|p| if *p > 0 { p - 1 } else { long + p })
            .filter_map(|i| set.get(usize::try_from(i).ok()?).copied())
            .collect();
        out.sort();
        out.dedup();
        out
    }
    /// Entrega cada vez entre dos horas, en orden, hasta que `each` diga que no. El comienzo es
    /// siempre la primera, aunque no cumpla la regla.
    pub fn walk(
        &self,
        start: Wall,
        from: Wall,
        to: Wall,
        utc: &dyn Fn(Wall) -> i64,
        each: &mut dyn FnMut(Wall) -> bool,
    ) {
        let mut left = match self.end {
            End::Count(n) => n.min(GIVEN),
            _ => GIVEN,
        };
        let mut give = |w: Wall| {
            let over = match self.end {
                End::Day(d) => day_of(w) > d,
                End::Wall(t) => w > t,
                End::Utc(t) => utc(w) > t,
                _ => false,
            };
            if over || left == 0 || w > to {
                return false;
            }
            left -= 1;
            w < from || each(w)
        };
        if !give(start) {
            return;
        }
        let r = self.filled(start);
        let clocks = r.clocks(start);
        // Con una cantidad hay que contar desde el principio; si no, se salta cerca de lo pedido.
        let near = if matches!(self.end, End::Count(_)) {
            start
        } else {
            from.clamp(start, wall(RANGE.end, 0).max(start))
        };
        let stop = to.min(wall(RANGE.end, 0));
        let mut k = (r.period(start, near) - 1).max(0);
        for _ in 0..TURNS {
            let Some((begin, set)) = r.set(start, k, &clocks) else {
                return;
            };
            if begin > stop {
                return;
            }
            if let Some(next) = set {
                for w in r.placed(next).into_iter().filter(|w| *w > start) {
                    if !give(w) {
                        return;
                    }
                }
                k += 1
            } else {
                // Ese día entero no va: se sigue con el siguiente.
                k = (k + 1).max(r.period(start, wall(day_of(begin) + 1, 0)))
            }
        }
    }
    /// En qué período, contando desde el del comienzo, cae una hora.
    fn period(&self, start: Wall, at: Wall) -> i64 {
        let (a, b) = (day_of(start), day_of(at));
        let ((y, m, _), (y2, m2, _)) = (date(a), date(b));
        let gone = match self.freq {
            Freq::Yearly => i64::from(y2 - y),
            Freq::Monthly => i64::from((y2 - y) * 12 + m2 - m),
            Freq::Weekly => i64::from(week_start(b, self.first) - week_start(a, self.first)) / 7,
            Freq::Daily => i64::from(b - a),
            Freq::Hourly => at.div_euclid(3600) - start.div_euclid(3600),
            Freq::Minutely => at.div_euclid(60) - start.div_euclid(60),
            Freq::Secondly => at - start,
        };
        gone.div_euclid(i64::from(self.every))
    }
    /// Comienzo de un período y lo que cae en él. Nada adentro: ese día no cumple.
    #[allow(clippy::type_complexity)]
    fn set(&self, start: Wall, k: i64, clocks: &[i64]) -> Option<(Wall, Option<Vec<Wall>>)> {
        let by = k * i64::from(self.every);
        let at = day_of(start);
        let (y, m, _) = date(at);
        let (from, long) = match self.freq {
            Freq::Yearly => {
                let y = i32::try_from(i64::from(y) + by).ok()?;
                (day(y, 1, 1), 365 + i32::from(leap(y)))
            }
            Freq::Monthly => {
                let one = day(y, i32::try_from(i64::from(m) + by).ok()?, 1);
                let (y, m, _) = date(one);
                (one, length(y, m))
            }
            Freq::Weekly => {
                let one = i64::from(week_start(at, self.first)) + by * 7;
                (i32::try_from(one).ok()?, 7)
            }
            Freq::Daily => (i32::try_from(i64::from(at) + by).ok()?, 1),
            _ => return Some(self.moment(start, by)),
        };
        let mut out = vec![];
        for d in (from..from + long).filter(|d| self.fits(*d)) {
            out.extend(clocks.iter().map(|c| wall(d, *c)))
        }
        Some((wall(from, 0), Some(out)))
    }
    /// Lo mismo cuando se repite varias veces por día.
    fn moment(&self, start: Wall, by: i64) -> (Wall, Option<Vec<Wall>>) {
        let step = match self.freq {
            Freq::Hourly => 3600,
            Freq::Minutely => 60,
            _ => 1,
        };
        let begin = start.div_euclid(step) * step + by * step;
        if !self.fits(day_of(begin)) {
            return (begin, None);
        }
        let (clock, own) = (clock_of(begin), clock_of(start));
        let fine = |list: &[i32], v: i64| list.is_empty() || list.contains(&(v as i32));
        let hour = fine(&self.hours, clock / 3600);
        let minute = self.freq == Freq::Hourly || fine(&self.minutes, clock / 60 % 60);
        let second = self.freq != Freq::Secondly || fine(&self.seconds, clock % 60);
        if !hour || !minute || !second {
            return (begin, Some(vec![]));
        }
        let or = |list: &[i32], usual: i64| -> Vec<i64> {
            if list.is_empty() {
                vec![usual]
            } else {
                list.iter().map(|v| i64::from(*v)).collect()
            }
        };
        let minutes = match self.freq {
            Freq::Hourly => or(&self.minutes, own / 60 % 60),
            _ => vec![0],
        };
        let seconds = match self.freq {
            Freq::Secondly => vec![0],
            _ => or(&self.seconds, own % 60),
        };
        let mut out: Vec<Wall> = vec![];
        for m in minutes {
            out.extend(seconds.iter().map(|s| begin + m * 60 + s))
        }
        (begin, Some(out))
    }
    /// Sigue a un evento que se mudó de día: el de los lunes pasa a los martes.
    pub fn follow(&mut self, from: Day, to: Day) {
        if from == to {
            return;
        }
        let ((_, m, d), (y2, m2, d2)) = (date(from), date(to));
        let (w, w2) = (weekday(from), weekday(to));
        let long = length(y2, m2);
        for (n, day) in &mut self.days {
            if *day != w {
                continue;
            }
            *day = w2;
            *n = match *n {
                0 => 0,
                -1 if d2 + 7 > long => -1,
                _ => (d2 + 6) / 7,
            }
        }
        self.days.sort();
        self.days.dedup();
        let swap = |list: &mut Vec<i32>, old: i32, new: i32| {
            if let Some(v) = list.iter_mut().find(|v| **v == old) {
                *v = new
            }
            list.sort();
            list.dedup()
        };
        swap(&mut self.month_days, d, d2);
        swap(&mut self.months, m, m2)
    }
}
/// «MO», «2TU» o «-1FR».
fn day_name(text: &str) -> Option<(i32, i32)> {
    let text = text.trim();
    let cut = text.len().checked_sub(2)?;
    let (n, name) = (text.get(..cut)?, text.get(cut..)?);
    let w = NAMES.iter().position(|d| d.eq_ignore_ascii_case(name))?;
    let n = match n {
        "" => 0,
        n => n.parse().ok().filter(|n| (-53..=53).contains(n))?,
    };
    Some((n, w as i32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::zone::Zone;
    /// Todas las veces de una regla de Nueva York, como «1997-09-02 09:00».
    fn all(start: &str, rule: &str, most: usize) -> Vec<String> {
        let ny = Zone::named("America/New_York").unwrap();
        let start = ics::moment(start).unwrap().at;
        let rule = Rule::read(rule).unwrap();
        assert_eq!(Rule::read(&rule.write()).unwrap(), rule);
        let mut out = vec![];
        rule.walk(start, i64::MIN, i64::MAX, &|w| ny.utc(w), &mut |w| {
            let (y, m, d) = date(day_of(w));
            let c = clock_of(w) / 60;
            out.push(format!("{y}-{m:02}-{d:02} {:02}:{:02}", c / 60, c % 60));
            out.len() < most
        });
        out
    }
    /// Los días esperados, escritos «1997 9:2,3 10:1».
    fn days(start: &str, rule: &str, want: &str) {
        let (mut y, mut list) = (String::new(), vec![]);
        for part in want.split_whitespace() {
            match part.split_once(':') {
                None => y = part.into(),
                Some((m, ds)) => {
                    for d in ds.split(',') {
                        let (m, d): (i32, i32) = (m.parse().unwrap(), d.parse().unwrap());
                        list.push(format!("{y}-{m:02}-{d:02}"))
                    }
                }
            }
        }
        let got = all(start, rule, list.len());
        let got: Vec<_> = got.iter().map(|s| s[..10].to_owned()).collect();
        assert_eq!(got, list, "{rule}")
    }
    #[test]
    fn a_hostile_count_ends() {
        let every = |most: i32| {
            (0..most)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let rule = format!(
            "FREQ=DAILY;COUNT=4000000000;BYHOUR={};BYMINUTE={}",
            every(24),
            every(60)
        );
        let rule = Rule::read(&rule).unwrap();
        let (start, mut seen) = (wall(day(1900, 1, 1), 0), 0);
        let late = wall(day(2026, 1, 1), 0);
        rule.walk(start, late, i64::MAX, &|w| w, &mut |_| {
            seen += 1;
            true
        });
        assert_eq!(seen, 0)
    }
    /// Los ejemplos de la norma, sección 3.8.5.3.
    #[test]
    fn the_examples_of_the_standard() {
        let t = "19970902T090000";
        days(t, "FREQ=DAILY;COUNT=10", "1997 9:2,3,4,5,6,7,8,9,10,11");
        let until = all(t, "FREQ=DAILY;UNTIL=19971224T000000Z", 999);
        assert_eq!(
            (until.len(), until[112].as_str()),
            (113, "1997-12-23 09:00")
        );
        days(
            t,
            "FREQ=DAILY;INTERVAL=2",
            "1997 9:2,4,6,8,10,12,14,16,18,20,22,24,26,28,30 10:2,4",
        );
        days(
            t,
            "FREQ=DAILY;INTERVAL=10;COUNT=5",
            "1997 9:2,12,22 10:2,12",
        );
        for rule in [
            "FREQ=YEARLY;UNTIL=20000131T140000Z;BYMONTH=1;BYDAY=SU,MO,TU,WE,TH,FR,SA",
            "FREQ=DAILY;UNTIL=20000131T140000Z;BYMONTH=1",
        ] {
            let all = all("19980101T090000", rule, 999);
            assert_eq!((all.len(), all[92].as_str()), (93, "2000-01-31 09:00"))
        }
        days(
            t,
            "FREQ=WEEKLY;COUNT=10",
            "1997 9:2,9,16,23,30 10:7,14,21,28 11:4",
        );
        let until = all(t, "FREQ=WEEKLY;UNTIL=19971224T000000Z", 999);
        assert_eq!((until.len(), until[16].as_str()), (17, "1997-12-23 09:00"));
        days(
            t,
            "FREQ=WEEKLY;INTERVAL=2;WKST=SU",
            "1997 9:2,16,30 10:14,28 11:11,25 12:9,23 1998 1:6,20 2:3,17",
        );
        for end in ["UNTIL=19971007T000000Z", "COUNT=10"] {
            let rule = format!("FREQ=WEEKLY;{end};WKST=SU;BYDAY=TU,TH");
            days(t, &rule, "1997 9:2,4,9,11,16,18,23,25,30 10:2");
            assert_eq!(all(t, &rule, 99).len(), 10)
        }
        let rule = "FREQ=WEEKLY;INTERVAL=2;UNTIL=19971224T000000Z;WKST=SU;BYDAY=MO,WE,FR";
        let want =
            "1997 9:1,3,5,15,17,19,29 10:1,3,13,15,17,27,29,31 11:10,12,14,24,26,28 12:8,10,12,22";
        days("19970901T090000", rule, want);
        assert_eq!(all("19970901T090000", rule, 99).len(), 25);
        days(
            t,
            "FREQ=WEEKLY;INTERVAL=2;COUNT=8;WKST=SU;BYDAY=TU,TH",
            "1997 9:2,4,16,18,30 10:2,14,16",
        );
    }
    #[test]
    fn months_of_the_standard() {
        let first = "1997 9:5 10:3 11:7 12:5 1998 1:2 2:6 3:6 4:3 5:1 6:5";
        days("19970905T090000", "FREQ=MONTHLY;COUNT=10;BYDAY=1FR", first);
        let until = "FREQ=MONTHLY;UNTIL=19971224T000000Z;BYDAY=1FR";
        assert_eq!(all("19970905T090000", until, 99).len(), 4);
        days(
            "19970907T090000",
            "FREQ=MONTHLY;INTERVAL=2;COUNT=10;BYDAY=1SU,-1SU",
            "1997 9:7,28 11:2,30 1998 1:4,25 3:1,29 5:3,31",
        );
        days(
            "19970922T090000",
            "FREQ=MONTHLY;COUNT=6;BYDAY=-2MO",
            "1997 9:22 10:20 11:17 12:22 1998 1:19 2:16",
        );
        days(
            "19970928T090000",
            "FREQ=MONTHLY;BYMONTHDAY=-3",
            "1997 9:28 10:29 11:28 12:29 1998 1:29 2:26",
        );
        days(
            "19970902T090000",
            "FREQ=MONTHLY;COUNT=10;BYMONTHDAY=2,15",
            "1997 9:2,15 10:2,15 11:2,15 12:2,15 1998 1:2,15",
        );
        days(
            "19970930T090000",
            "FREQ=MONTHLY;COUNT=10;BYMONTHDAY=1,-1",
            "1997 9:30 10:1,31 11:1,30 12:1,31 1998 1:1,31 2:1",
        );
        days(
            "19970910T090000",
            "FREQ=MONTHLY;INTERVAL=18;COUNT=10;BYMONTHDAY=10,11,12,13,14,15",
            "1997 9:10,11,12,13,14,15 1999 3:10,11,12,13",
        );
        days(
            "19970902T090000",
            "FREQ=MONTHLY;INTERVAL=2;BYDAY=TU",
            "1997 9:2,9,16,23,30 11:4,11,18,25 1998 1:6,13,20,27 3:3,10,17,24,31",
        );
        // Viernes 13. El comienzo no cumple y es la primera igual.
        days(
            "19970902T090000",
            "FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13",
            "1997 9:2 1998 2:13 3:13 11:13 1999 8:13 2000 10:13",
        );
        days(
            "19970913T090000",
            "FREQ=MONTHLY;BYDAY=SA;BYMONTHDAY=7,8,9,10,11,12,13",
            "1997 9:13 10:11 11:8 12:13 1998 1:10 2:7 3:7 4:11 5:9 6:13",
        );
        days(
            "19970904T090000",
            "FREQ=MONTHLY;COUNT=3;BYDAY=TU,WE,TH;BYSETPOS=3",
            "1997 9:4 10:7 11:6",
        );
        days(
            "19970929T090000",
            "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-2",
            "1997 9:29 10:30 11:27 12:30 1998 1:29 2:26 3:30",
        );
        // El 30 de febrero no existe: se saltea, no se corre.
        days(
            "20070115T090000",
            "FREQ=MONTHLY;BYMONTHDAY=15,30;COUNT=5",
            "2007 1:15,30 2:15 3:15,30",
        );
    }
    #[test]
    fn years_of_the_standard() {
        days(
            "19970610T090000",
            "FREQ=YEARLY;COUNT=10;BYMONTH=6,7",
            "1997 6:10 7:10 1998 6:10 7:10 1999 6:10 7:10 2000 6:10 7:10 2001 6:10 7:10",
        );
        days(
            "19970310T090000",
            "FREQ=YEARLY;INTERVAL=2;COUNT=10;BYMONTH=1,2,3",
            "1997 3:10 1999 1:10 2:10 3:10 2001 1:10 2:10 3:10 2003 1:10 2:10 3:10",
        );
        days(
            "19970101T090000",
            "FREQ=YEARLY;INTERVAL=3;COUNT=10;BYYEARDAY=1,100,200",
            "1997 1:1 4:10 7:19 2000 1:1 4:9 7:18 2003 1:1 4:10 7:19 2006 1:1",
        );
        days(
            "19970519T090000",
            "FREQ=YEARLY;BYDAY=20MO",
            "1997 5:19 1998 5:18 1999 5:17",
        );
        days(
            "19970512T090000",
            "FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO",
            "1997 5:12 1998 5:11 1999 5:17",
        );
        days(
            "19970313T090000",
            "FREQ=YEARLY;BYMONTH=3;BYDAY=TH",
            "1997 3:13,20,27 1998 3:5,12,19,26 1999 3:4,11,18,25",
        );
        days(
            "19961105T090000",
            "FREQ=YEARLY;INTERVAL=4;BYMONTH=11;BYDAY=TU;BYMONTHDAY=2,3,4,5,6,7,8",
            "1996 11:5 2000 11:7 2004 11:2",
        );
        // El 29 de febrero, solo los bisiestos. 2100 no lo es.
        days(
            "20240229T090000",
            "FREQ=YEARLY",
            "2024 2:29 2028 2:29 2032 2:29",
        );
        let far = all("20880229T090000", "FREQ=YEARLY", 6);
        assert_eq!(far[3], "2104-02-29 09:00");
    }
    #[test]
    fn within_a_day() {
        let clock = |rule: &str, most| -> Vec<String> {
            let all = all("19970902T090000", rule, most);
            all.iter().map(|s| s[5..].to_owned()).collect()
        };
        let three = clock("FREQ=HOURLY;INTERVAL=3;UNTIL=19970902T210000Z", 99);
        assert_eq!(three, ["09-02 09:00", "09-02 12:00", "09-02 15:00"]);
        let six = clock("FREQ=MINUTELY;INTERVAL=15;COUNT=6", 99);
        assert_eq!((six.len(), six[5].as_str()), (6, "09-02 10:15"));
        let four = clock("FREQ=MINUTELY;INTERVAL=90;COUNT=4", 99);
        assert_eq!((four.len(), four[3].as_str()), (4, "09-02 13:30"));
        let one = clock(
            "FREQ=DAILY;BYHOUR=9,10,11,12,13,14,15,16;BYMINUTE=0,20,40",
            60,
        );
        let two = clock(
            "FREQ=MINUTELY;INTERVAL=20;BYHOUR=9,10,11,12,13,14,15,16",
            60,
        );
        assert_eq!(one, two);
        assert_eq!(
            (one[23].as_str(), one[24].as_str()),
            ("09-02 16:40", "09-03 09:00")
        );
        // Un solo mes del año, cada minuto: se saltan los días que no van.
        let far = clock("FREQ=MINUTELY;BYMONTH=1", 3);
        assert_eq!(far, ["09-02 09:00", "01-01 00:00", "01-01 00:01"]);
    }
    #[test]
    fn the_week_can_start_another_day() {
        let t = "19970805T090000";
        let rule = "FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=";
        days(t, &format!("{rule}MO"), "1997 8:5,10,19,24");
        days(t, &format!("{rule}SU"), "1997 8:5,17,19,31");
    }
    /// Pedir un tramo lejano da lo mismo que contar desde el principio.
    #[test]
    fn far_ranges_match() {
        let start = ics::moment("20010131T233000").unwrap().at;
        for rule in [
            "FREQ=DAILY;INTERVAL=3",
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,SU;WKST=SU",
            "FREQ=MONTHLY;BYMONTHDAY=31",
            "FREQ=MONTHLY;INTERVAL=5;BYDAY=-1FR",
            "FREQ=YEARLY;BYWEEKNO=1,53;BYDAY=MO,SU",
            "FREQ=YEARLY;INTERVAL=3;BYMONTH=2;BYDAY=2TU",
            "FREQ=HOURLY;INTERVAL=7;BYDAY=WE",
        ] {
            let r = Rule::read(rule).unwrap();
            let get = |from: Wall, to: Wall| {
                let mut out = vec![];
                r.walk(start, from, to, &|w| w, &mut |w| {
                    out.push(w);
                    true
                });
                out
            };
            let (from, to) = (wall(day(2011, 11, 20), 0), wall(day(2016, 1, 10), 0));
            let whole = get(i64::MIN, to);
            let whole: Vec<_> = whole.into_iter().filter(|w| *w >= from).collect();
            assert!(!whole.is_empty(), "{rule}");
            assert_eq!(get(from, to), whole, "{rule}")
        }
    }
    #[test]
    fn broken_rules_do_no_harm() {
        for bad in [
            "",
            "FREQ=NUNCA",
            "BYDAY=MO",
            "FREQ=DAILY;BYDAY=XX",
            "FREQ=DAILY;COUNT=x",
        ] {
            assert!(Rule::read(bad).is_none(), "{bad}")
        }
        assert!(Rule::read("RSCALE=HEBREW;FREQ=YEARLY").is_none());
        // Nunca se cumplen o piden una enormidad: terminan igual y rápido.
        let now = std::time::Instant::now();
        for rule in [
            "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
            "FREQ=SECONDLY;BYMONTH=2;BYMONTHDAY=30",
            "FREQ=SECONDLY;INTERVAL=9999;BYHOUR=3;BYMINUTE=3;BYSECOND=59",
            "FREQ=DAILY;COUNT=4000000000",
            "FREQ=MINUTELY;BYSETPOS=300",
        ] {
            all("20270101T000000", rule, 100_000);
        }
        assert!(now.elapsed().as_secs() < 20, "{:?}", now.elapsed());
        assert_eq!(Rule::read("FREQ=DAILY;INTERVAL=0").unwrap().every, 1);
        assert_eq!(all("20270101T000000", "FREQ=DAILY;COUNT=0", 9).len(), 0);
    }
    #[test]
    fn follows_its_event() {
        let go = |rule: &str, from: &str, to: &str| {
            let mut r = Rule::read(rule).unwrap();
            let at = |s| day_of(ics::moment(s).unwrap().at);
            r.follow(at(from), at(to));
            r.write()
        };
        let monday = "FREQ=WEEKLY;BYDAY=MO,WE";
        assert_eq!(
            go(monday, "20270104", "20270105"),
            "FREQ=WEEKLY;BYDAY=TU,WE"
        );
        assert_eq!(go(monday, "20270104", "20270106"), "FREQ=WEEKLY;BYDAY=WE");
        assert_eq!(
            go("FREQ=MONTHLY;BYDAY=2TU", "20270112", "20270121"),
            "FREQ=MONTHLY;BYDAY=3TH"
        );
        assert_eq!(
            go("FREQ=MONTHLY;BYDAY=-1FR", "20270129", "20270131"),
            "FREQ=MONTHLY;BYDAY=-1SU"
        );
        assert_eq!(
            go("FREQ=YEARLY;BYMONTHDAY=5;BYMONTH=3", "20270305", "20270402"),
            "FREQ=YEARLY;BYMONTHDAY=2;BYMONTH=4"
        );
        let plain = "FREQ=WEEKLY;INTERVAL=2";
        assert_eq!(go(plain, "20270104", "20270105"), plain);
    }
}
