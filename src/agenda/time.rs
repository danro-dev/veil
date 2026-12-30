//! El calendario civil: días contados desde 1970 y horas de reloj sin zona. Nada de Windows.

/// Días desde el 1 de enero de 1970.
pub type Day = i32;
/// Una hora de reloj, en segundos desde 1970 como si no hubiera zonas.
pub type Wall = i64;
pub const DAY: i64 = 86_400;
/// Entre qué días se acepta una fecha: 1900 y 2200.
pub const RANGE: std::ops::Range<Day> = -25_567..84_006;

pub fn leap(y: i32) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
/// Días de un mes, de 1 a 12.
pub fn length(y: i32, m: i32) -> i32 {
    match m {
        2 => 28 + i32::from(leap(y)),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
/// El día de una fecha. Un mes o un día de más pasan al siguiente.
pub fn day(y: i32, m: i32, d: i32) -> Day {
    let y = y + (m - 1).div_euclid(12);
    let m = (m - 1).rem_euclid(12) + 1;
    // El año empieza en marzo: el día de más queda al final.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let era = y.div_euclid(400);
    let of = y.rem_euclid(400);
    era * 146_097 + of * 365 + of / 4 - of / 100 + (m * 153 + 2) / 5 + d - 1 - 719_468
}
/// Solo si esa fecha existe.
pub fn real(y: i32, m: i32, d: i32) -> Option<Day> {
    let fine = (1..=12).contains(&m) && d >= 1 && d <= length(y, m) && (1900..2200).contains(&y);
    fine.then(|| day(y, m, d))
}
/// Año, mes y día.
pub fn date(at: Day) -> (i32, i32, i32) {
    let at = at + 719_468;
    let era = at.div_euclid(146_097);
    let of = at.rem_euclid(146_097);
    let year = (of - of / 1460 + of / 36_524 - of / 146_096) / 365;
    let left = of - (365 * year + year / 4 - year / 100);
    let m = (5 * left + 2) / 153;
    let d = left - (153 * m + 2) / 5 + 1;
    let (y, m) = if m < 10 { (0, m + 3) } else { (1, m - 9) };
    (era * 400 + year + y, m, d)
}
/// Día de la semana: 0 es lunes.
pub fn weekday(at: Day) -> i32 {
    (at + 3).rem_euclid(7)
}
pub fn day_of(at: Wall) -> Day {
    at.div_euclid(DAY) as Day
}
/// Segundos desde la medianoche.
pub fn clock_of(at: Wall) -> i64 {
    at.rem_euclid(DAY)
}
pub fn wall(at: Day, clock: i64) -> Wall {
    i64::from(at) * DAY + clock
}
/// El primer día de esa semana, si empieza en `first`.
pub fn week_start(at: Day, first: i32) -> Day {
    at - (weekday(at) - first).rem_euclid(7)
}
/// Año y número de semana. La primera del año es la que tiene al menos cuatro días en él.
pub fn week(at: Day, first: i32) -> (i32, i32) {
    let start = week_start(at, first);
    // El cuarto día de la semana decide de qué año es.
    let y = date(start + 3).0;
    let one = week_start(day(y, 1, 4), first);
    (y, (start - one) / 7 + 1)
}
pub fn weeks_in(y: i32, first: i32) -> i32 {
    week(day(y, 12, 28), first).1
}
/// El `n`.º día de semana `w` entre dos días; con `n` negativo se cuenta desde el final.
pub fn nth(from: Day, until: Day, w: i32, n: i32) -> Option<Day> {
    let at = if n > 0 {
        from + (w - weekday(from)).rem_euclid(7) + 7 * (n - 1)
    } else {
        until - (weekday(until) - w).rem_euclid(7) + 7 * (n + 1)
    };
    (n != 0 && (from..=until).contains(&at)).then_some(at)
}
/// El mismo día unos meses después; el 31 baja al último si hace falta.
pub fn add_months(at: Day, by: i32) -> Day {
    let (y, m, d) = date(at);
    let (y, m) = (
        y + (m - 1 + by).div_euclid(12),
        (m - 1 + by).rem_euclid(12) + 1,
    );
    day(y, m, d.min(length(y, m)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days_go_and_come_back() {
        assert_eq!(day(1970, 1, 1), 0);
        assert_eq!(day(2000, 3, 1), 11_017);
        assert_eq!((day(1900, 1, 1), day(2200, 1, 1)), (RANGE.start, RANGE.end));
        let mut before = date(RANGE.start - 1);
        for at in RANGE {
            let (y, m, d) = date(at);
            assert_eq!(day(y, m, d), at);
            assert_eq!(real(y, m, d), Some(at));
            let next = if before.2 < length(before.0, before.1) {
                (before.0, before.1, before.2 + 1)
            } else if before.1 < 12 {
                (before.0, before.1 + 1, 1)
            } else {
                (before.0 + 1, 1, 1)
            };
            assert_eq!((y, m, d), next);
            before = next
        }
    }
    #[test]
    fn leap_years() {
        assert!(leap(2000) && leap(2028) && !leap(1900) && !leap(2100) && !leap(2027));
        assert!(real(2027, 2, 29).is_none() && real(2028, 2, 29).is_some());
        assert!(real(2100, 2, 29).is_none() && real(2027, 13, 1).is_none());
        assert_eq!(add_months(day(2028, 1, 31), 1), day(2028, 2, 29));
        assert_eq!(add_months(day(2028, 2, 29), 12), day(2029, 2, 28));
        assert_eq!(add_months(day(2027, 1, 15), -13), day(2025, 12, 15));
    }
    #[test]
    fn weeks_have_a_number() {
        // 1 de enero de 2027: viernes, todavía semana 53 de 2026.
        assert_eq!(weekday(day(2027, 1, 1)), 4);
        assert_eq!(week(day(2027, 1, 1), 0), (2026, 53));
        assert_eq!(week(day(2027, 1, 4), 0), (2027, 1));
        assert_eq!(week(day(2024, 12, 30), 0), (2025, 1));
        assert_eq!((weeks_in(2026, 0), weeks_in(2027, 0)), (53, 52));
        assert_eq!(week_start(day(2026, 12, 30), 6), day(2026, 12, 27));
        // Coincide con el mes de `system`, que usa otra cuenta.
        for m in 0..600 {
            let (y, month, days, first) = crate::system::month(2000, 1, m);
            let one = day(y, month as i32 + 1, 1);
            assert_eq!((weekday(one), length(y, month as i32 + 1)), (first, days))
        }
    }
    #[test]
    fn nth_weekday() {
        let (from, until) = (day(2027, 3, 1), day(2027, 3, 31));
        // Segundo martes, último viernes, y un quinto lunes que sí y uno que no.
        assert_eq!(nth(from, until, 1, 2), Some(day(2027, 3, 9)));
        assert_eq!(nth(from, until, 4, -1), Some(day(2027, 3, 26)));
        assert_eq!(nth(from, until, 0, 5), Some(day(2027, 3, 29)));
        assert_eq!(nth(from, until, 4, 5), None);
        assert_eq!(nth(from, until, 4, 0), None);
    }
}
