//! Fechas, horas y repeticiones dichas como las diría alguien, en los dos idiomas.
use super::{
    rule::{End, Freq, Rule},
    time::{date, day_of, weekday, Day, DAY},
};
use crate::{lang::spanish, system::MONTHS};

pub const DAYS: [&str; 7] = [
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
    "Domingo",
];
fn short(name: &str) -> String {
    let s: String = name.chars().take(3).collect();
    if spanish() {
        s.to_lowercase()
    } else {
        s
    }
}
pub fn day_name(w: i32) -> &'static str {
    tr!(DAYS[w.rem_euclid(7) as usize])
}
pub fn month_name(m: i32) -> &'static str {
    tr!(MONTHS[(m - 1).rem_euclid(12) as usize])
}
/// «15:30» o «3:30 PM».
pub fn clock(seconds: i64, twelve: bool) -> String {
    let (h, m) = (seconds.div_euclid(3600).rem_euclid(24), seconds / 60 % 60);
    if !twelve {
        return format!("{h:02}:{m:02}");
    }
    let half = if h >= 12 { "PM" } else { "AM" };
    let h = (h + 11) % 12 + 1;
    if m == 0 {
        format!("{h} {half}")
    } else {
        format!("{h}:{m:02} {half}")
    }
}
/// «Martes 29 de diciembre», «Tuesday, December 29». El año, solo si no es el de hoy.
pub fn day(at: Day, today: Day) -> String {
    let (y, m, d) = date(at);
    let (name, month) = (day_name(weekday(at)), month_name(m));
    let other = date(today).0 != y;
    match (spanish(), other) {
        (true, false) => format!("{name} {d} de {}", month.to_lowercase()),
        (true, true) => format!("{name} {d} de {} de {y}", month.to_lowercase()),
        (false, false) => format!("{name}, {month} {d}"),
        (false, true) => format!("{name}, {month} {d}, {y}"),
    }
}
/// «mar 29 dic», «Tue, Dec 29».
pub fn brief(at: Day, today: Day) -> String {
    let (y, m, d) = date(at);
    let (name, month) = (short(day_name(weekday(at))), short(month_name(m)));
    let year = if date(today).0 == y {
        String::new()
    } else {
        format!(" {y}")
    };
    if spanish() {
        format!("{name} {d} {month}{year}")
    } else {
        format!("{name}, {month} {d}{year}")
    }
}
/// «Hoy», «Mañana», o el día corto.
pub fn near(at: Day, today: Day) -> String {
    match at - today {
        0 => tr!("Hoy").into(),
        1 => tr!("Mañana").into(),
        -1 => tr!("Ayer").into(),
        _ => {
            let s = brief(at, today);
            let mut c = s.chars();
            c.next().map_or(String::new(), |f| {
                f.to_uppercase().chain(c).collect::<String>()
            })
        }
    }
}
/// Una fecha para escribir en un campo: se vuelve a leer igual.
pub fn field(at: Day, day_first: bool) -> String {
    let (y, m, d) = date(at);
    if day_first {
        format!("{d}/{m}/{y}")
    } else {
        format!("{m}/{d}/{y}")
    }
}
/// «45 min», «1 h 30 min», «2 días».
pub fn long(seconds: i64) -> String {
    let m = (seconds + 59) / 60;
    let (d, h) = (m / 1440, m / 60 % 24);
    let days = |n: i64| match n {
        1 => tr!("1 día").to_owned(),
        n => say!("{n} días", "{n} days"),
    };
    match (d, h, m % 60) {
        (0, 0, m) => format!("{m} min"),
        (0, h, 0) => format!("{h} h"),
        (0, h, m) => format!("{h} h {m} min"),
        (d, 0, _) => days(d),
        (d, h, _) => format!("{} {h} h", days(d)),
    }
}
/// «En 25 min», «Ahora».
pub fn away(seconds: i64) -> String {
    if seconds < 60 {
        tr!("Ahora").into()
    } else {
        // Se cuenta para abajo: a los 25 minutos y pico faltan 25.
        let left = long(seconds / 60 * 60);
        say!("En {left}", "In {left}")
    }
}
/// «Hace 5 min».
pub fn ago(at: i64, now: i64, today: Day, home_day: Day) -> String {
    let past = now - at;
    if past < 90 {
        return tr!("Recién").into();
    }
    if past < DAY {
        let past = long(if past < 3600 {
            past
        } else {
            past / 3600 * 3600
        });
        return say!("Hace {past}", "{past} ago");
    }
    near(home_day, today)
}
/// Un recordatorio. En un día entero se cuenta desde la medianoche.
pub fn alarm(minutes: i32, whole: bool, twelve: bool) -> String {
    if whole {
        let days = (i64::from(minutes) * 60).div_euclid(DAY)
            + i64::from((i64::from(minutes) * 60).rem_euclid(DAY) > 0);
        let at = clock(days * DAY - i64::from(minutes) * 60, twelve);
        return match days {
            i64::MIN..=0 => say!("El mismo día, {at}", "On the day, {at}"),
            1 => say!("El día antes, {at}", "The day before, {at}"),
            n => say!("{n} días antes, {at}", "{n} days before, {at}"),
        };
    }
    match minutes {
        0 => tr!("Al empezar").into(),
        m if m < 0 => {
            let m = long(i64::from(-m) * 60);
            say!("{m} después", "{m} after")
        }
        m => {
            let m = long(i64::from(m) * 60);
            say!("{m} antes", "{m} before")
        }
    }
}
pub fn ordinal(n: i32) -> &'static str {
    match n {
        1 => tr!("primer"),
        2 => tr!("segundo"),
        3 => tr!("tercer"),
        4 => tr!("cuarto"),
        5 => tr!("quinto"),
        _ => tr!("último"),
    }
}
/// Lo que se entendió de una frase, en un renglón: «Mañana 15:30 · 1 h · Cada semana: lun».
pub fn heard(h: &super::words::Heard, how: &super::words::Sense, twelve: bool) -> String {
    let e = h.event(how, &super::zone::Zone::Floating, None);
    let day = super::time::day_of(e.start);
    let mut out = near(day, how.today);
    if e.whole {
        let days = e.long / DAY;
        if days > 1 {
            out += &format!(" · {}", long(e.long))
        }
    } else {
        let at = clock(super::time::clock_of(e.start), twelve);
        out += &format!(" {at} · {}", long(e.long))
    }
    if let Some(r) = &e.rule {
        out += &format!(" · {}", rule(r, day, how.today))
    }
    if !h.place.is_empty() {
        out += &format!(" · {}", h.place)
    }
    out
}
/// «Cada 2 semanas».
pub fn every(r: &Rule) -> String {
    match (r.freq, r.every) {
        (Freq::Daily, 1) => tr!("Todos los días").to_owned(),
        (Freq::Daily, n) => say!("Cada {n} días", "Every {n} days"),
        (Freq::Weekly, 1) => tr!("Cada semana").to_owned(),
        (Freq::Weekly, n) => say!("Cada {n} semanas", "Every {n} weeks"),
        (Freq::Monthly, 1) => tr!("Cada mes").to_owned(),
        (Freq::Monthly, n) => say!("Cada {n} meses", "Every {n} months"),
        (Freq::Yearly, 1) => tr!("Cada año").to_owned(),
        (Freq::Yearly, n) => say!("Cada {n} años", "Every {n} years"),
        _ => tr!("Varias veces por día").to_owned(),
    }
}
/// «Cada semana: lun y mié», «Cada mes, el segundo martes».
pub fn rule(r: &Rule, start: Day, today: Day) -> String {
    let n = r.every;
    let (_, m, d) = date(start);
    let plain = r.positions.is_empty()
        && r.year_days.is_empty()
        && r.weeks.is_empty()
        && r.hours.is_empty()
        && r.minutes.is_empty()
        && r.seconds.is_empty();
    let every = every(r);
    let names = |list: &[(i32, i32)]| {
        let mut names: Vec<String> = list.iter().map(|d| short(day_name(d.1))).collect();
        let last = names.pop().unwrap_or_default();
        if names.is_empty() {
            last
        } else {
            let all = names.join(", ");
            say!("{all} y {last}", "{all} and {last}")
        }
    };
    let work = [(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)];
    let mut out = match r.freq {
        Freq::Weekly if plain && n == 1 && r.days == work => tr!("De lunes a viernes").to_owned(),
        Freq::Weekly if plain && !r.days.is_empty() => format!("{every}: {}", names(&r.days)),
        Freq::Weekly if plain => {
            format!("{every}: {}", short(day_name(weekday(start))))
        }
        Freq::Monthly if plain && r.months.is_empty() => {
            match (r.days.as_slice(), r.month_days.as_slice()) {
                ([], []) => say!("{every}, el día {d}", "{every} on day {d}"),
                ([], [-1]) => say!("{every}, el último día", "{every} on the last day"),
                ([], [d]) if *d > 0 => say!("{every}, el día {d}", "{every} on day {d}"),
                ([(n, w)], []) if (-1..=5).contains(n) && *n != 0 => {
                    let (n, w) = (ordinal(*n), day_name(*w));
                    if spanish() {
                        format!("{every}, el {n} {}", w.to_lowercase())
                    } else {
                        format!("{every} on the {n} {w}")
                    }
                }
                _ => say!(
                    "{every}, con sus propias reglas",
                    "{every}, on its own rules"
                ),
            }
        }
        Freq::Yearly if plain && r.days.is_empty() && r.months.len() < 2 => {
            let month = month_name(m);
            if spanish() {
                format!("{every}, el {d} de {}", month.to_lowercase())
            } else {
                format!("{every} on {month} {d}")
            }
        }
        Freq::Daily if plain => every,
        _ => say!(
            "{every}, con sus propias reglas",
            "{every}, on its own rules"
        ),
    };
    let until = match r.end {
        End::Never => return out,
        End::Count(1) => return tr!("Una sola vez").into(),
        End::Count(n) => {
            out += &say!(", {n} veces", ", {n} times");
            return out;
        }
        End::Day(d) => d,
        End::Wall(w) | End::Utc(w) => day_of(w),
    };
    let until = brief(until, today);
    out += &say!(", hasta el {until}", ", until {until}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::time::day as make;
    #[test]
    fn said_in_both_languages() {
        let today = make(2026, 12, 30);
        let at = make(2027, 3, 9);
        let rule = |t: &str| super::rule(&Rule::read(t).unwrap(), at, today);
        crate::lang::set("es");
        assert_eq!(day(today - 1, today), "Martes 29 de diciembre");
        assert_eq!(day(at, today), "Martes 9 de marzo de 2027");
        assert_eq!(
            (near(today, today), near(today + 1, today)),
            ("Hoy".into(), "Mañana".into())
        );
        assert_eq!(near(at, today), "Mar 9 mar 2027");
        assert_eq!(rule("FREQ=WEEKLY"), "Cada semana: mar");
        assert_eq!(
            rule("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE,FR"),
            "Cada 2 semanas: lun, mié y vie"
        );
        assert_eq!(
            rule("FREQ=MONTHLY;BYDAY=2TU;COUNT=6"),
            "Cada mes, el segundo martes, 6 veces"
        );
        assert_eq!(rule("FREQ=MONTHLY"), "Cada mes, el día 9");
        assert_eq!(
            rule("FREQ=YEARLY;UNTIL=20300309"),
            "Cada año, el 9 de marzo, hasta el sáb 9 mar 2030"
        );
        assert_eq!(
            (alarm(0, false, false), alarm(90, false, false)),
            ("Al empezar".into(), "1 h 30 min antes".into())
        );
        assert_eq!(alarm(-540, true, false), "El mismo día, 09:00");
        assert_eq!(alarm(900, true, false), "El día antes, 09:00");
        assert_eq!(alarm(2340, true, false), "2 días antes, 09:00");
        assert_eq!((away(1540), away(20)), ("En 25 min".into(), "Ahora".into()));
        assert_eq!(ago(0, 7300, today, today), "Hace 2 h");
        assert_eq!(
            (clock(55_800, false), clock(55_800, true)),
            ("15:30".into(), "3:30 PM".into())
        );
        assert_eq!(
            (clock(0, true), clock(43_200, true)),
            ("12 AM".into(), "12 PM".into())
        );
        crate::lang::set("en");
        assert_eq!(day(today - 1, today), "Tuesday, December 29");
        assert_eq!(
            rule("FREQ=MONTHLY;BYDAY=-1TU"),
            "Every month on the last Tuesday"
        );
        assert_eq!(rule("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR"), "Monday to Friday");
        assert_eq!(
            rule("FREQ=DAILY;UNTIL=20270401"),
            "Every day, until Thu, Apr 1 2027"
        );
        assert_eq!(
            (long(2 * DAY), long(DAY)),
            ("2 days".into(), "1 day".into())
        );
    }
}
