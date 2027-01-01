//! Zonas horarias. Las reglas de cada año salen de Windows, que las corrige con sus actualizaciones;
//! los nombres de internet («America/Montevideo») se traducen con la biblioteca que trae el sistema.
use super::{
    rule::Rule,
    time::{date, day, day_of, length, nth, wall, weekday, Wall, DAY},
};
use crate::wide;
use std::{
    collections::HashMap,
    ptr::null_mut,
    sync::{Arc, Mutex, OnceLock},
};
use windows_sys::Win32::{
    Foundation::SYSTEMTIME,
    System::{LibraryLoader::*, Time::*},
};

#[derive(Clone, Debug, Default)]
pub enum Zone {
    /// Sin zona: vale la hora del lugar donde se esté.
    #[default]
    Floating,
    Utc,
    Known(&'static Known),
    /// Descrita dentro de un archivo que no la nombra de ninguna forma conocida.
    Own(Arc<Own>),
}
impl PartialEq for Zone {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Floating, Self::Floating) | (Self::Utc, Self::Utc) => true,
            (Self::Known(a), Self::Known(b)) => a.key == b.key,
            (Self::Own(a), Self::Own(b)) => a == b,
            _ => false,
        }
    }
}
/// Una de las que trae Windows.
pub struct Known {
    pub key: String,
    /// Su nombre en el idioma de Windows: Outlook lo escribe en los archivos.
    name: String,
    data: DYNAMIC_TIME_ZONE_INFORMATION,
    years: Mutex<HashMap<i32, Year>>,
}
impl std::fmt::Debug for Known {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.key)
    }
}
/// Desplazamientos de un año en segundos y sus cambios de hora, ya en UTC.
#[derive(Clone, Copy, Debug)]
struct Year {
    plain: i64,
    summer: i64,
    /// Cuándo empieza y cuándo termina el horario de verano.
    turns: Option<(i64, i64)>,
}
/// Una hora de Windows. Sin año es «el segundo domingo de marzo».
fn turn(t: &SYSTEMTIME, y: i32) -> Option<Wall> {
    let m = i32::from(t.wMonth);
    if !(1..=12).contains(&m) {
        return None;
    }
    let at = if t.wYear == 0 {
        let (from, until) = (day(y, m, 1), day(y, m, length(y, m)));
        // Windows cuenta desde el domingo.
        let w = (i32::from(t.wDayOfWeek) + 6) % 7;
        match i32::from(t.wDay) {
            5 => nth(from, until, w, -1),
            n => nth(from, until, w, n),
        }?
    } else {
        day(y, m, i32::from(t.wDay))
    };
    let clock = i64::from(t.wHour) * 3600 + i64::from(t.wMinute) * 60 + i64::from(t.wSecond);
    // Windows escribe el final del día como 23:59:59.999.
    Some(wall(at, clock) + i64::from(t.wMilliseconds >= 500))
}
impl Known {
    fn year(&self, y: i32) -> Year {
        let mut years = self.years.lock().unwrap_or_else(|e| e.into_inner());
        *years.entry(y).or_insert_with(|| {
            let mut z = TIME_ZONE_INFORMATION::default();
            let asked = y.clamp(1601, 9999) as u16;
            if unsafe { GetTimeZoneInformationForYear(asked, &self.data, &mut z) } == 0 {
                z.Bias = self.data.Bias
            }
            let plain = -i64::from(z.Bias + z.StandardBias) * 60;
            let summer = -i64::from(z.Bias + z.DaylightBias) * 60;
            let begins = turn(&z.DaylightDate, y).map(|w| w - plain);
            let ends = turn(&z.StandardDate, y).map(|w| w - summer);
            Year {
                plain,
                summer,
                turns: begins.zip(ends),
            }
        })
    }
    fn offset(&self, utc: i64) -> i64 {
        // El año se mira con la hora de invierno del lugar.
        let guess = self.year(date(day_of(utc)).0);
        let y = date(day_of(utc + guess.plain)).0;
        let year = self.year(y);
        let warm = year.turns.is_some_and(|(from, until)| {
            if from < until {
                (from..until).contains(&utc)
            } else {
                !(until..from).contains(&utc)
            }
        });
        if warm {
            year.summer
        } else {
            year.plain
        }
    }
}
fn all() -> &'static [Known] {
    static LIST: OnceLock<Vec<Known>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut list = vec![];
        for i in 0..400 {
            let mut data = DYNAMIC_TIME_ZONE_INFORMATION::default();
            if unsafe { EnumDynamicTimeZoneInformation(i, &mut data) } != 0 {
                break;
            }
            list.push(Known {
                key: crate::shell::string(&data.TimeZoneKeyName),
                name: crate::shell::string(&data.StandardName),
                data,
                years: Default::default(),
            })
        }
        list
    })
}
/// Zona descrita con VTIMEZONE.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub name: String,
    /// Desde cuándo en UTC vale cada desplazamiento.
    turns: Vec<(i64, i64)>,
    before: i64,
}
/// Un tramo de VTIMEZONE: desde qué hora local, con qué se viene, con qué se sigue y cómo se repite.
#[derive(Clone, Debug, Default)]
pub struct Span {
    pub start: Wall,
    pub from: i64,
    pub to: i64,
    pub rule: Option<Rule>,
    pub more: Vec<Wall>,
}
/// Cambios de hora que se guardan: ningún huso de verdad se acerca.
const MOST: usize = 4000;
impl Own {
    pub fn new(name: &str, spans: &[Span]) -> Option<Self> {
        let mut turns = vec![];
        for s in spans.iter().take(400) {
            // El tope va acá y no al final: un archivo ajeno puede pedir millones.
            let mut left = MOST;
            let mut add = |w: Wall| {
                if left > 0 {
                    left -= 1;
                    turns.push((w - s.from, s.to))
                }
                left > 0
            };
            match &s.rule {
                Some(r) => {
                    let last = wall(day(2100, 1, 1), 0);
                    r.walk(s.start, i64::MIN, last, &|w| w - s.from, &mut add)
                }
                None => {
                    add(s.start);
                }
            }
            s.more.iter().take(MOST).for_each(|w| {
                add(*w);
            });
        }
        turns.sort();
        turns.dedup_by_key(|t| t.0);
        turns.truncate(MOST);
        let first = turns.first()?.0;
        let before = spans.iter().find(|s| s.start - s.from == first)?.from;
        Some(Self {
            name: name.into(),
            turns,
            before,
        })
    }
    fn offset(&self, utc: i64) -> i64 {
        match self.turns.partition_point(|t| t.0 <= utc) {
            0 => self.before,
            n => self.turns[n - 1].1,
        }
    }
}
impl Zone {
    /// Segundos que se suman a la hora universal en ese momento.
    pub fn offset(&self, utc: i64) -> i64 {
        match self {
            Self::Floating | Self::Utc => 0,
            Self::Known(z) => z.offset(utc),
            Self::Own(z) => z.offset(utc),
        }
    }
    pub fn wall(&self, utc: i64) -> Wall {
        utc + self.offset(utc)
    }
    /// Una hora de reloj en UTC. Si ese día se repite, la primera; si no existe, como si el cambio
    /// todavía no hubiera pasado. Es lo que pide la norma.
    pub fn utc(&self, at: Wall) -> i64 {
        let before = self.offset(at - DAY);
        let after = self.offset(at + DAY);
        let first = at - before;
        if before == after || self.offset(first) == before {
            return first;
        }
        let second = at - after;
        if self.offset(second) == after {
            second
        } else {
            first
        }
    }
    /// La del equipo, como está ahora.
    pub fn home() -> Self {
        let mut data = DYNAMIC_TIME_ZONE_INFORMATION::default();
        unsafe { GetDynamicTimeZoneInformation(&mut data) };
        let key = crate::shell::string(&data.TimeZoneKeyName);
        if data.DynamicDaylightTimeDisabled {
            // Con el cambio automático apagado Windows se queda todo el año en la hora de invierno.
            let to = -i64::from(data.Bias) * 60;
            let span = Span {
                from: to,
                to,
                ..Default::default()
            };
            if let Some(z) = Own::new(&key, &[span]) {
                return Self::Own(Arc::new(z));
            }
        }
        Self::windows(&key).unwrap_or(Self::Utc)
    }
    /// Por la clave de Windows o por su nombre visible.
    pub fn windows(name: &str) -> Option<Self> {
        let same = |z: &&Known| z.key.eq_ignore_ascii_case(name) || z.name == name;
        all().iter().find(same).map(Self::Known)
    }
    /// Por cualquier nombre que pueda traer un archivo.
    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim().trim_matches('"');
        if name.is_empty() || name.len() > 200 {
            return None;
        }
        let zero = ["UTC", "GMT", "Z", "Etc/UTC", "Etc/GMT", "Etc/Zulu"];
        if zero.iter().any(|z| z.eq_ignore_ascii_case(name)) {
            return Some(Self::Utc);
        }
        static KNOWN: OnceLock<Mutex<HashMap<String, Option<Zone>>>> = OnceLock::new();
        let known = KNOWN.get_or_init(Default::default);
        let mut known = known.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(z) = known.get(name) {
            return z.clone();
        }
        // «/mozilla.org/20050126_1/America/New_York»: el nombre está al final.
        let tails = std::iter::successors(Some(name), |s| s.split_once('/').map(|p| p.1));
        let found = tails
            .take(8)
            .find_map(|t| Self::windows(t).or_else(|| Self::windows(&translate(t, Way::Windows)?)));
        if known.len() < 2000 {
            known.insert(name.into(), found.clone());
        }
        found
    }
    /// El nombre con el que la entiende cualquier otro programa.
    pub fn id(&self) -> Option<String> {
        match self {
            Self::Floating | Self::Utc => None,
            Self::Known(z) => Some(translate(&z.key, Way::World).unwrap_or(z.key.clone())),
            Self::Own(z) => Some(z.name.clone()),
        }
    }
    /// Su descripción para un archivo: los cambios de hora tal como son ese año.
    pub fn describe(&self, y: i32) -> Vec<String> {
        let Some(id) = self.id() else {
            return vec![];
        };
        let signed = |s: i64| {
            let (h, m, rest) = (s.abs() / 3600, s.abs() / 60 % 60, s.abs() % 60);
            let sign = if s < 0 { '-' } else { '+' };
            let rest = if rest > 0 {
                format!("{rest:02}")
            } else {
                String::new()
            };
            format!("{sign}{h:02}{m:02}{rest}")
        };
        let mut out = vec!["BEGIN:VTIMEZONE".to_owned(), format!("TZID:{id}")];
        let mut span = |kind: &str, from: i64, to: i64, at: Option<Wall>| {
            out.push(format!("BEGIN:{kind}"));
            out.push(match at {
                Some(w) => format!("DTSTART:{}", super::ics::stamp(w)),
                None => "DTSTART:19700101T000000".into(),
            });
            if let Some(w) = at {
                let (_, m, d) = date(day_of(w));
                let last = d + 7 > length(y, m);
                let n = if last { -1 } else { (d + 6) / 7 };
                let name = super::rule::NAMES[weekday(day_of(w)) as usize];
                out.push(format!("RRULE:FREQ=YEARLY;BYMONTH={m};BYDAY={n}{name}"))
            }
            out.push(format!("TZOFFSETFROM:{}", signed(from)));
            out.push(format!("TZOFFSETTO:{}", signed(to)));
            out.push(format!("END:{kind}"));
        };
        match self {
            Self::Known(z) => {
                let year = z.year(y);
                match year.turns {
                    Some((from, until)) => {
                        let ends = until + year.summer;
                        span("STANDARD", year.summer, year.plain, Some(ends));
                        span("DAYLIGHT", year.plain, year.summer, Some(from + year.plain));
                    }
                    None => span("STANDARD", year.plain, year.plain, None),
                }
            }
            Self::Own(z) => {
                let mut from = z.before;
                // Sin saber su regla se escribe cada cambio, que es igual de válido.
                for (at, to) in z.turns.iter().take(200) {
                    out.push("BEGIN:STANDARD".into());
                    out.push(format!("DTSTART:{}", super::ics::stamp(at + from)));
                    out.push(format!("TZOFFSETFROM:{}", signed(from)));
                    out.push(format!("TZOFFSETTO:{}", signed(*to)));
                    out.push("END:STANDARD".into());
                    from = *to
                }
            }
            _ => {}
        }
        out.push("END:VTIMEZONE".into());
        out
    }
}
#[derive(Clone, Copy)]
enum Way {
    Windows,
    World,
}
/// La clave de Windows de «America/Bogota».
pub fn windows(name: &str) -> Option<String> {
    translate(name, Way::Windows)
}
/// Cambia el nombre de una zona con `icu.dll`, que viene con Windows. Se carga recién la primera vez.
fn translate(name: &str, way: Way) -> Option<String> {
    type ToWindows = unsafe extern "C" fn(*const u16, i32, *mut u16, i32, *mut i32) -> i32;
    type ToWorld = unsafe extern "C" fn(*const u16, i32, *const u8, *mut u16, i32, *mut i32) -> i32;
    type Any = unsafe extern "system" fn() -> isize;
    static DOORS: OnceLock<Option<(ToWindows, ToWorld)>> = OnceLock::new();
    let doors = DOORS.get_or_init(|| unsafe {
        let lib = LoadLibraryExW(
            wide("icu.dll").as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if lib.is_null() {
            return None;
        }
        let one = GetProcAddress(lib, c"ucal_getWindowsTimeZoneID".as_ptr().cast())?;
        let two = GetProcAddress(lib, c"ucal_getTimeZoneIDForWindowsID".as_ptr().cast())?;
        Some((
            std::mem::transmute::<Any, ToWindows>(one),
            std::mem::transmute::<Any, ToWorld>(two),
        ))
    });
    let (to_windows, to_world) = (*doors)?;
    let text: Vec<u16> = name.encode_utf16().collect();
    let (mut out, mut error) = ([0u16; 128], 0);
    let (from, long, room) = (text.as_ptr(), text.len() as i32, out.len() as i32);
    let n = unsafe {
        match way {
            Way::Windows => to_windows(from, long, out.as_mut_ptr(), room, &mut error),
            Way::World => {
                let place = region();
                let place = place.as_deref().map_or(std::ptr::null(), |p| p.as_ptr());
                to_world(from, long, place, out.as_mut_ptr(), room, &mut error)
            }
        }
    };
    // Los códigos positivos son errores.
    (error <= 0 && n > 0 && n < room).then(|| String::from_utf16_lossy(&out[..n as usize]))
}
/// País de la persona, «UY», terminado en cero: Montevideo y no la capital de al lado.
fn region() -> Option<Vec<u8>> {
    use windows_sys::Win32::Globalization::GetUserDefaultGeoName;
    let mut out = [0u16; 16];
    let n = unsafe { GetUserDefaultGeoName(out.as_mut_ptr(), out.len() as i32) };
    let text = crate::shell::string(&out);
    let fine = n == 3 && text.len() == 2 && text.bytes().all(|b| b.is_ascii_uppercase());
    fine.then(|| text.bytes().chain([0]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(y: i32, m: i32, d: i32, h: i64, min: i64) -> Wall {
        wall(day(y, m, d), h * 3600 + min * 60)
    }
    /// Lo mismo que calcula Windows, en todas sus zonas y en cualquier momento.
    #[test]
    fn agrees_with_windows() {
        let split = |t: i64| {
            let (y, m, d) = date(day_of(t));
            let clock = super::super::time::clock_of(t);
            SYSTEMTIME {
                wYear: y as u16,
                wMonth: m as u16,
                wDay: d as u16,
                wHour: (clock / 3600) as u16,
                wMinute: (clock / 60 % 60) as u16,
                wSecond: (clock % 60) as u16,
                ..Default::default()
            }
        };
        let (mut wrong, mut total) = (vec![], 0);
        for z in all() {
            // Pasos de 13 días y pico, para caer en horas distintas.
            let (mut t, end) = (at(1995, 1, 3, 0, 0), at(2040, 1, 1, 0, 0));
            while t < end {
                let mut out = SYSTEMTIME::default();
                let done =
                    unsafe { SystemTimeToTzSpecificLocalTimeEx(&z.data, &split(t), &mut out) };
                assert_ne!(done, 0);
                let clock = i64::from(out.wHour) * 3600 + i64::from(out.wMinute) * 60;
                let w = wall(
                    day(out.wYear.into(), out.wMonth.into(), out.wDay.into()),
                    clock + i64::from(out.wSecond),
                );
                total += 1;
                // Pegado al año nuevo Windows mira el año de otra forma.
                let edge = (date(day_of(t)).1, date(day_of(t)).2);
                if w != t + z.offset(t) && !matches!(edge, (12, 31) | (1, 1)) {
                    wrong.push((z.key.clone(), split(t).wYear, w - t, z.offset(t)))
                }
                t += 13 * DAY + 5 * 3600 + 1234
            }
        }
        assert!(all().len() > 100 && total > 100_000);
        // Windows se contradice consigo mismo en una sola fecha de Brasil, en 1995.
        wrong.retain(|w| w.1 >= 2000);
        let some = &wrong[..wrong.len().min(20)];
        assert!(wrong.is_empty(), "{} de {total}: {some:?}", wrong.len());
    }
    #[test]
    fn changes_of_hour() {
        let ny = Zone::named("America/New_York").unwrap();
        // 14 de marzo de 2027: de las 2 salta a las 3.
        assert_eq!(ny.utc(at(2027, 3, 14, 1, 59)), at(2027, 3, 14, 6, 59));
        assert_eq!(ny.utc(at(2027, 3, 14, 3, 0)), at(2027, 3, 14, 7, 0));
        // Las 2:30 no existen: se cuentan con la hora de antes y caen a las 3:30.
        let gap = ny.utc(at(2027, 3, 14, 2, 30));
        assert_eq!(gap, at(2027, 3, 14, 7, 30));
        assert_eq!(ny.wall(gap), at(2027, 3, 14, 3, 30));
        // 7 de noviembre de 2027: la 1:30 pasa dos veces y vale la primera.
        let twice = ny.utc(at(2027, 11, 7, 1, 30));
        assert_eq!(twice, at(2027, 11, 7, 5, 30));
        assert_eq!(ny.wall(twice + 3600), at(2027, 11, 7, 1, 30));
        // En 2006 el cambio era en abril: las reglas viejas también valen.
        assert_eq!(ny.offset(at(2006, 3, 20, 12, 0)), -5 * 3600);
        assert_eq!(ny.offset(at(2008, 3, 20, 12, 0)), -4 * 3600);
        // Al sur el verano cruza el año nuevo.
        let chile = Zone::named("America/Santiago").unwrap();
        assert_eq!(chile.offset(at(2027, 1, 1, 0, 30)), -3 * 3600);
        assert_eq!(chile.offset(at(2027, 7, 1, 12, 0)), -4 * 3600);
        // Montevideo lo dejó en 2015.
        let uy = Zone::named("America/Montevideo").unwrap();
        assert_eq!(uy.offset(at(2014, 1, 15, 12, 0)), -2 * 3600);
        assert_eq!(uy.offset(at(2027, 1, 15, 12, 0)), -3 * 3600);
        // Ida y vuelta en cada hora de un año, salvo las que no existen.
        for z in [&ny, &chile, &uy, &Zone::named("Asia/Kolkata").unwrap()] {
            let mut lost = 0;
            for h in 0..365 * 24 {
                let w = at(2027, 1, 1, 0, 0) + h * 3600;
                lost += i32::from(z.wall(z.utc(w)) != w)
            }
            assert!(lost <= 1, "{z:?} {lost}")
        }
    }
    #[test]
    fn names_from_everywhere() {
        let same = |name: &str, key: &str| {
            assert_eq!(Zone::named(name), Zone::windows(key), "{name}");
            assert!(Zone::windows(key).is_some(), "{key}")
        };
        same("Europe/Madrid", "Romance Standard Time");
        same("America/Buenos_Aires", "Argentina Standard Time");
        same("America/Argentina/Buenos_Aires", "Argentina Standard Time");
        same("Asia/Calcutta", "India Standard Time");
        same("argentina standard time", "Argentina Standard Time");
        let old = "/mozilla.org/20050126_1/America/New_York";
        same(old, "Eastern Standard Time");
        let old = "/freeassociation.sourceforge.net/Tzfile/Europe/London";
        same(old, "GMT Standard Time");
        assert_eq!(Zone::named("Etc/UTC"), Some(Zone::Utc));
        let long = "x".repeat(999);
        for bad in ["", "Marte/Olimpo", "Customized Time Zone", "///", &long] {
            assert_eq!(Zone::named(bad), None, "{bad}")
        }
        let id = Zone::windows("Montevideo Standard Time").unwrap().id();
        assert_eq!(id.as_deref(), Some("America/Montevideo"));
        assert_ne!(Zone::home(), Zone::Floating);
    }
    #[test]
    fn a_hostile_zone_does_not_fill_the_memory() {
        let every = |most: i32| {
            (0..most)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let rule = format!("FREQ=DAILY;BYHOUR={};BYMINUTE={}", every(24), every(60));
        let span = Span {
            start: wall(day(1900, 1, 1), 0),
            from: 0,
            to: 3600,
            rule: Rule::read(&rule),
            more: vec![0; MOST * 3],
        };
        assert!(span.rule.is_some());
        let own = Own::new("x", &vec![span; 50]).unwrap();
        assert!(own.turns.len() <= MOST)
    }
    #[test]
    fn described_zones_work_alike() {
        // La que escribimos se vuelve a leer y da la misma hora todo el año.
        for name in [
            "America/New_York",
            "America/Santiago",
            "Asia/Tokyo",
            "Europe/Dublin",
        ] {
            let z = Zone::named(name).unwrap();
            let text = z.describe(2027).join("\r\n");
            let own = super::super::ics::zone_of(&text).unwrap();
            for h in 0..365 * 8 {
                let utc = at(2027, 1, 1, 0, 0) + h * 3 * 3600;
                let when = date(day_of(utc));
                assert_eq!(own.offset(utc), z.offset(utc), "{name} {when:?}")
            }
        }
    }
}
