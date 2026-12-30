//! Archivos .ics (RFC 5545): los propios, los importados y los que bajan de una dirección. Lo de
//! afuera puede estar roto o venir con mala intención: todo tiene tope y nada se ejecuta.
use super::{
    event::{Event, LONGEST},
    rule::{End, Rule},
    time::{clock_of, date, day_of, real, wall, Day, Wall, DAY},
    zone::{Own, Span, Zone},
};
use std::{collections::HashMap, sync::Arc};

/// Bytes de un archivo.
pub const SIZE: usize = 12 << 20;
const EVENTS: usize = 20_000;
/// Fechas sueltas o cambiadas de un evento.
const DATES: usize = 4000;
const LINE: usize = 64 << 10;
const TITLE: usize = 500;
const NOTES: usize = 20_000;

/// Fecha u hora escrita en un archivo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub at: Wall,
    pub whole: bool,
    pub utc: bool,
}
pub fn moment(text: &str) -> Option<Moment> {
    let text: String = text.trim().chars().filter(|c| !"-:".contains(*c)).collect();
    let (body, utc) = match text.strip_suffix(['Z', 'z']) {
        Some(t) => (t, true),
        None => (text.as_str(), false),
    };
    let (d, t) = match body.split_once(['T', 't']) {
        Some((d, t)) => (d, Some(t)),
        None => (body, None),
    };
    let n = |s: &str, a: usize, b: usize| -> Option<i32> {
        let s = s.get(a..b)?;
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse().ok())?
    };
    if d.len() != 8 || t.is_some_and(|t| t.len() != 6 && t.len() != 4) {
        return None;
    }
    let at = real(n(d, 0, 4)?, n(d, 4, 6)?, n(d, 6, 8)?)?;
    let Some(t) = t else {
        return Some(Moment {
            at: wall(at, 0),
            whole: true,
            utc: false,
        });
    };
    let (h, m) = (n(t, 0, 2)?, n(t, 2, 4)?);
    let s = if t.len() == 6 { n(t, 4, 6)? } else { 0 };
    if h > 23 || m > 59 || s > 60 {
        return None;
    }
    Some(Moment {
        at: wall(at, i64::from(h * 3600 + m * 60 + s.min(59))),
        whole: false,
        utc,
    })
}
pub fn day_stamp(at: Day) -> String {
    let (y, m, d) = date(at);
    format!("{y:04}{m:02}{d:02}")
}
pub fn stamp(at: Wall) -> String {
    let c = clock_of(at);
    let day = day_stamp(day_of(at));
    format!("{day}T{:02}{:02}{:02}", c / 3600, c / 60 % 60, c % 60)
}
/// «-P1DT2H», en segundos.
fn duration(text: &str) -> Option<i64> {
    let text = text.trim();
    let (back, text) = match text.strip_prefix('-') {
        Some(t) => (true, t),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let text = text.strip_prefix(['P', 'p'])?;
    let (mut total, mut n, mut some, mut time) = (0i64, None::<i64>, false, false);
    for c in text.chars().take(60) {
        match c.to_ascii_uppercase() {
            'T' => time = true,
            c if c.is_ascii_digit() => {
                let d = i64::from(c as u8 - b'0');
                n = Some((n.unwrap_or(0) * 10 + d).min(100_000_000))
            }
            c => {
                let unit = match (c, time) {
                    ('W', _) => 7 * DAY,
                    ('D', _) => DAY,
                    ('H', true) => 3600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => return None,
                };
                total += n.take()? * unit;
                some = true
            }
        }
    }
    let total = total.min(LONGEST);
    some.then_some(if back { -total } else { total })
}
/// Un renglón ya entero.
#[derive(Clone, Debug)]
struct Line {
    name: String,
    /// Lo que hay después del nombre: parámetros y valor.
    rest: String,
}
impl Line {
    fn read(text: &str) -> Option<Self> {
        let end = text.find([':', ';'])?;
        // Algunos programas agrupan: «item1.SUMMARY».
        let name = text[..end].rsplit('.').next()?.trim();
        let fine = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
        (!name.is_empty() && name.len() < 80 && name.bytes().all(fine)).then(|| Self {
            name: name.to_ascii_uppercase(),
            rest: text[end..].into(),
        })
    }
    /// Dónde termina la lista de parámetros. Los dos puntos entre comillas no cuentan.
    fn colon(&self) -> Option<usize> {
        let mut quoted = false;
        self.rest.char_indices().find_map(|(i, c)| {
            quoted ^= c == '"';
            (c == ':' && !quoted).then_some(i)
        })
    }
    fn value(&self) -> &str {
        self.colon().map_or("", |i| &self.rest[i + 1..])
    }
    fn param(&self, name: &str) -> Option<String> {
        let list = &self.rest[..self.colon()?];
        let mut quoted = false;
        list.split(|c| {
            quoted ^= c == '"';
            c == ';' && !quoted
        })
        .find_map(|p| {
            let (k, v) = p.split_once('=')?;
            let same = k.trim().eq_ignore_ascii_case(name);
            same.then(|| v.trim().trim_matches('"').to_owned())
        })
    }
    fn text(&self, most: usize) -> String {
        clean(&unescape(self.value()), most)
    }
}
/// Sin controles ni signos que dan vuelta el texto, y con largo acotado.
pub fn clean(text: &str, most: usize) -> String {
    let odd = |c: &char| {
        let turns = matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
        !turns && (!c.is_control() || matches!(c, '\n' | '\t'))
    };
    let mut out: String = text.chars().filter(odd).take(most).collect();
    out.truncate(out.trim_end().len());
    out.trim_start().into()
}
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = text.chars();
    while let Some(c) = from.next() {
        match c {
            '\\' => match from.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(c) => out.push(c),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | ';' | ',' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}
/// Los bytes de un archivo en texto. Los viejos vienen en el alfabeto de Windows.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], big: bool| {
        let pair = |b: &[u8; 2]| match big {
            true => u16::from_be_bytes([b[0], b[1]]),
            false => u16::from_le_bytes([b[0], b[1]]),
        };
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(pair).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into(),
        [0xff, 0xfe, rest @ ..] => utf16(rest, false),
        [0xfe, 0xff, rest @ ..] => utf16(rest, true),
        _ => match std::str::from_utf8(bytes) {
            Ok(t) => t.into(),
            Err(_) => bytes.iter().map(|b| *b as char).collect(),
        },
    }
}
/// Junta los renglones partidos. Uno desmedido se corta, no se guarda entero.
fn lines(text: &str) -> impl Iterator<Item = String> + '_ {
    let mut raw = text.split(['\n', '\r']).peekable();
    std::iter::from_fn(move || {
        let mut line = raw.find(|l| !l.is_empty())?.to_owned();
        while let Some(next) = raw.peek() {
            match next.strip_prefix([' ', '\t']) {
                Some(rest) if line.len() + rest.len() < LINE => line.push_str(rest),
                Some(_) => {}
                None if next.is_empty() => {}
                None => break,
            }
            raw.next();
        }
        Some(line)
    })
}
#[derive(Debug, Default)]
pub struct File {
    pub name: String,
    pub color: Option<u32>,
    pub events: Vec<Event>,
    /// Los que no se entendieron.
    pub missed: usize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// No es un calendario.
    Other,
    /// Está cortado.
    Half,
    Heavy,
}
impl Fault {
    pub fn text(self) -> &'static str {
        match self {
            Self::Other => tr!("Eso no es un calendario."),
            Self::Half => tr!("El calendario llegó incompleto."),
            Self::Heavy => tr!("El calendario es demasiado grande."),
        }
    }
}
#[derive(Default)]
struct Block {
    lines: Vec<Line>,
    alarms: Vec<Vec<Line>>,
}
impl Block {
    fn get(&self, name: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.name == name)
    }
    fn text(&self, name: &str, most: usize) -> String {
        self.get(name).map(|l| l.text(most)).unwrap_or_default()
    }
}
#[derive(Default)]
struct Zones {
    own: HashMap<String, Zone>,
    known: HashMap<String, Zone>,
}
impl Zones {
    fn find(&mut self, name: &str) -> Zone {
        if let Some(z) = self.known.get(name) {
            return z.clone();
        }
        let found = Zone::named(name)
            .or_else(|| self.own.get(name).cloned())
            .unwrap_or(Zone::Floating);
        self.known.insert(name.into(), found.clone());
        found
    }
    /// Un momento y la zona en la que está dicho.
    fn moment(&mut self, line: &Line, value: &str) -> Option<(Moment, Zone)> {
        let m = moment(value)?;
        let zone = match line.param("TZID") {
            _ if m.whole => Zone::Floating,
            _ if m.utc => Zone::Utc,
            Some(name) => self.find(&name),
            None => Zone::Floating,
        };
        Some((m, zone))
    }
    /// Una lista de momentos, en la hora del evento.
    fn walls(&mut self, block: &Block, name: &str, e: &Event) -> Vec<Wall> {
        let mut out = vec![];
        for l in block.lines.iter().filter(|l| l.name == name) {
            for v in l.value().split(',').take(DATES) {
                // De un período vale el comienzo.
                let v = v.split('/').next().unwrap_or(v);
                if let Some((m, zone)) = self.moment(l, v) {
                    out.push(within(e, m, &zone))
                }
                if out.len() >= DATES {
                    break;
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }
}
/// Un momento dicho en otra zona, en la hora del evento.
fn within(e: &Event, m: Moment, zone: &Zone) -> Wall {
    match (e.whole, m.whole) {
        (true, _) => wall(day_of(m.at), 0),
        // Solo la fecha: es la vez de ese día.
        (false, true) => m.at + clock_of(e.start),
        _ if *zone == e.zone || *zone == Zone::Floating || e.zone == Zone::Floating => m.at,
        _ => e.zone.wall(zone.utc(m.at)),
    }
}
/// Lo que se guarda tal cual vino porque VEIL no lo usa.
fn spare(l: &Line) -> bool {
    const OWN: [&str; 22] = [
        "UID",
        "SUMMARY",
        "LOCATION",
        "DESCRIPTION",
        "URL",
        "DTSTART",
        "DTEND",
        "DURATION",
        "RRULE",
        "RDATE",
        "EXDATE",
        "EXRULE",
        "RECURRENCE-ID",
        "STATUS",
        "SEQUENCE",
        "DTSTAMP",
        "LAST-MODIFIED",
        "X-ALT-DESC",
        "X-VEIL-COLOR",
        "ATTACH",
        "BEGIN",
        "END",
    ];
    !OWN.contains(&l.name.as_str()) && l.rest.len() < 2000
}
/// «#RRGGBB», con transparencia al final o sin ella.
fn hue(text: &str) -> Option<u32> {
    crate::themes::hex(text.trim().get(..7)?)
}
/// Solo direcciones de internet: un archivo ajeno no puede hacer que se abra un programa.
pub fn web(text: &str) -> Option<&str> {
    let text = text.trim();
    let low = text.get(..8).unwrap_or(text).to_ascii_lowercase();
    let start = low.starts_with("https://") || low.starts_with("http://");
    let odd = |c: char| c.is_whitespace() || c.is_control() || "\"<>`".contains(c);
    (start && text.len() < 2000 && !text.contains(odd)).then_some(text)
}
fn event(b: &Block, zones: &mut Zones, keep: bool) -> Option<(Event, Option<Wall>, bool)> {
    let line = b.get("DTSTART")?;
    let (m, zone) = zones.moment(line, line.value())?;
    let mut e = Event {
        uid: b.text("UID", 1000),
        title: b.text("SUMMARY", TITLE).replace(['\n', '\t'], " "),
        place: b.text("LOCATION", TITLE).replace(['\n', '\t'], " "),
        notes: b.text("DESCRIPTION", NOTES),
        whole: m.whole,
        start: m.at,
        zone,
        ..Default::default()
    };
    let link = ["URL", "CONFERENCE", "X-GOOGLE-CONFERENCE"]
        .into_iter()
        .chain(["X-MICROSOFT-SKYPETEAMSMEETINGURL"])
        .find_map(|n| web(b.get(n)?.value()).map(str::to_owned));
    e.link = link.unwrap_or_default();
    e.color = b.get("X-VEIL-COLOR").and_then(|l| hue(l.value()));
    let ends = b.get("DTEND").and_then(|l| zones.moment(l, l.value()));
    let long = match (ends, b.get("DURATION")) {
        (Some((end, _)), _) if e.whole => end.at - e.start,
        (Some((end, zone)), _) if !end.whole => zone.utc(end.at) - e.zone.utc(e.start),
        (_, Some(d)) => duration(d.value()).unwrap_or(0),
        _ => 0,
    };
    e.long = if e.whole {
        long.div_euclid(DAY).clamp(1, LONGEST / DAY) * DAY
    } else {
        long.clamp(0, LONGEST)
    };
    if let Some(l) = b.get("RRULE") {
        // Una regla que no se entiende deja al menos la primera vez.
        e.rule = Rule::read(l.value())
    }
    e.more = zones.walls(b, "RDATE", &e);
    e.more.retain(|w| *w != e.start);
    e.skips = zones.walls(b, "EXDATE", &e);
    for a in b.alarms.iter().take(20) {
        let Some(t) = a.iter().find(|l| l.name == "TRIGGER") else {
            continue;
        };
        let before = match duration(t.value()) {
            Some(s) if t.param("RELATED").is_some_and(|r| r == "END") => -(s + e.long),
            Some(s) => -s,
            None => match moment(t.value()) {
                Some(m) if m.utc && !e.whole => e.zone.utc(e.start) - m.at,
                _ => continue,
            },
        };
        let minutes = before.div_euclid(60);
        if (-1440..=60 * 1440).contains(&minutes) && !e.alarms.contains(&(minutes as i32)) {
            e.alarms.push(minutes as i32)
        }
    }
    e.alarms.sort();
    let when = b.get("LAST-MODIFIED").or(b.get("DTSTAMP"));
    e.stamp = when.and_then(|l| moment(l.value())).map_or(0, |m| m.at);
    e.turn = b
        .get("SEQUENCE")
        .and_then(|l| l.value().trim().parse().ok())
        .unwrap_or(0);
    if keep {
        let spare = b.lines.iter().filter(|l| spare(l)).take(100);
        e.extra = spare.map(|l| l.name.clone() + &l.rest).collect()
    }
    let which = b.get("RECURRENCE-ID").and_then(|l| {
        let (m, zone) = zones.moment(l, l.value())?;
        Some((m, zone))
    });
    // La hora que tenía se dice en la zona de la serie; se termina de acomodar al juntarlas.
    let which = which.map(|(m, zone)| match (m.whole, e.whole) {
        (false, false) if zone != e.zone && zone != Zone::Floating => e.zone.wall(zone.utc(m.at)),
        _ => m.at,
    });
    let off = b
        .get("STATUS")
        .is_some_and(|l| l.value().trim() == "CANCELLED");
    Some((e, which, off))
}
fn offset(text: &str) -> Option<i64> {
    let text = text.trim();
    let (back, digits) = match text.split_at_checked(1)? {
        ("-", d) => (true, d),
        ("+", d) => (false, d),
        _ => (false, text),
    };
    if !matches!(digits.len(), 4 | 6) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = |a: usize| digits.get(a..a + 2).and_then(|s| s.parse::<i64>().ok());
    let total = n(0)? * 3600 + n(2)? * 60 + n(4).unwrap_or(0);
    (total <= 15 * 3600).then_some(if back { -total } else { total })
}
fn span(lines: &[Line]) -> Option<Span> {
    let get = |name: &str| lines.iter().find(|l| l.name == name).map(Line::value);
    let more = lines.iter().filter(|l| l.name == "RDATE");
    let more = more.flat_map(|l| l.value().split(','));
    // Outlook empieza sus zonas en 1601, antes de lo que se guarda: alcanza con una fecha vieja.
    let text = get("DTSTART")?;
    let old = || moment(&format!("19700101{}", text.get(8..)?));
    let start = moment(text).or_else(old)?.at;
    Some(Span {
        start,
        from: offset(get("TZOFFSETFROM")?)?,
        to: offset(get("TZOFFSETTO")?)?,
        rule: get("RRULE").and_then(Rule::read),
        more: more.filter_map(|v| Some(moment(v)?.at)).take(400).collect(),
    })
}
/// Con `keep` se guarda también lo que VEIL no usa, para devolverlo al escribir.
pub fn read(text: &str, keep: bool) -> Result<File, Fault> {
    if text.len() > SIZE {
        return Err(Fault::Heavy);
    }
    let mut out = File::default();
    let mut zones = Zones::default();
    let (mut blocks, mut stack): (Vec<Block>, Vec<String>) = (vec![], vec![]);
    let (mut now, mut alarm) = (Block::default(), vec![]);
    let (mut tz, mut spans, mut part) = (String::new(), vec![], vec![]);
    let (mut opened, mut closed) = (false, false);
    for text in lines(text) {
        let Some(line) = Line::read(&text) else {
            continue;
        };
        match line.name.as_str() {
            "BEGIN" => {
                let name = line.value().trim().to_ascii_uppercase();
                match name.as_str() {
                    "VCALENDAR" => (opened, closed) = (true, false),
                    "VEVENT" => now = Block::default(),
                    "VALARM" => alarm = vec![],
                    "VTIMEZONE" => (tz, spans) = (String::new(), vec![]),
                    "STANDARD" | "DAYLIGHT" => part = vec![],
                    _ => {}
                }
                if stack.len() > 20 {
                    return Err(Fault::Other);
                }
                stack.push(name);
                continue;
            }
            "END" => {
                let name = line.value().trim().to_ascii_uppercase();
                // Si falta un cierre en el medio, se cierra con el de afuera.
                let Some(i) = stack.iter().rposition(|s| *s == name) else {
                    continue;
                };
                stack.truncate(i);
                match name.as_str() {
                    "VCALENDAR" => closed = true,
                    "VEVENT" if blocks.len() < EVENTS => blocks.push(std::mem::take(&mut now)),
                    "VEVENT" => out.missed += 1,
                    "VALARM" if now.alarms.len() < 50 => {
                        now.alarms.push(std::mem::take(&mut alarm))
                    }
                    "STANDARD" | "DAYLIGHT" if spans.len() < 400 => spans.extend(span(&part)),
                    "VTIMEZONE" if zones.own.len() < 400 => {
                        if let Some(z) = Own::new(&tz, &spans) {
                            zones.own.insert(tz.clone(), Zone::Own(Arc::new(z)));
                        }
                    }
                    _ => {}
                }
                continue;
            }
            _ => {}
        }
        match stack.last().map_or("", String::as_str) {
            "VEVENT" if now.lines.len() < 500 || line.name == "EXDATE" => {
                if now.lines.len() < DATES {
                    now.lines.push(line)
                }
            }
            "VALARM" if alarm.len() < 50 => alarm.push(line),
            "STANDARD" | "DAYLIGHT" if part.len() < 400 => part.push(line),
            "VTIMEZONE" if line.name == "TZID" => tz = line.value().trim().into(),
            "VCALENDAR" => match line.name.as_str() {
                "X-WR-CALNAME" | "NAME" if out.name.is_empty() => {
                    out.name = line.text(60).replace(['\n', '\t'], " ")
                }
                "X-APPLE-CALENDAR-COLOR" | "COLOR" if out.color.is_none() => {
                    out.color = hue(line.value())
                }
                _ => {}
            },
            _ => {}
        }
    }
    if !opened {
        return Err(Fault::Other);
    }
    if !closed {
        return Err(Fault::Half);
    }
    let missed = &mut out.missed;
    out.events = join(blocks, &mut zones, keep, missed);
    Ok(out)
}
/// Junta cada serie con las veces que se cambiaron aparte.
fn join(blocks: Vec<Block>, zones: &mut Zones, keep: bool, missed: &mut usize) -> Vec<Event> {
    let mut list: Vec<Event> = vec![];
    let mut place: HashMap<String, usize> = HashMap::new();
    let (mut apart, mut gone) = (vec![], vec![]);
    for b in &blocks {
        let Some((mut e, which, off)) = event(b, zones, keep) else {
            *missed += 1;
            continue;
        };
        if e.uid.is_empty() {
            // Sin nombre no se lo puede seguir: se le pone uno que salga siempre igual.
            e.uid = format!("{}-{}@sin-nombre", stamp(e.start), short(&e.title))
        }
        match which {
            Some(at) => apart.push((at, e, off)),
            None if off => gone.push(e.uid),
            None => match place.get(&e.uid) {
                Some(&i) if (e.turn, e.stamp) >= (list[i].turn, list[i].stamp) => list[i] = e,
                Some(_) => {}
                None => {
                    place.insert(e.uid.clone(), list.len());
                    list.push(e)
                }
            },
        }
    }
    let mut alone = 0;
    for (at, mut e, off) in apart {
        let Some(main) = place.get(&e.uid).map(|i| &mut list[*i]) else {
            // Una vez sin su serie, como mandan las invitaciones a un solo día.
            if !off && !gone.contains(&e.uid) {
                alone += 1;
                e.uid = format!("{}#{alone}", e.uid);
                list.push(e)
            }
            continue;
        };
        let at = match (main.whole, e.whole) {
            (true, _) => wall(day_of(at), 0),
            (false, true) => wall(day_of(at), clock_of(main.start)),
            _ if e.zone == main.zone || e.zone == Zone::Floating => at,
            _ => main.zone.wall(e.zone.utc(at)),
        };
        if off {
            main.skips.push(at)
        } else if main.changes.len() < DATES {
            e.rule = None;
            main.changes.retain(|c| c.0 != at);
            main.changes.push((at, e))
        }
    }
    for e in &mut list {
        e.changes.sort_by_key(|c| c.0);
        e.skips.sort();
        e.skips.dedup()
    }
    list
}
fn short(text: &str) -> String {
    let sum = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{sum:016x}")
}
/// Lee una sola zona descrita en un texto.
#[cfg(test)]
pub fn zone_of(text: &str) -> Option<Zone> {
    let whole = format!("BEGIN:VCALENDAR\r\n{text}\r\nEND:VCALENDAR");
    let (mut spans, mut part) = (vec![], vec![]);
    let mut name = String::new();
    for l in lines(&whole).filter_map(|l| Line::read(&l)) {
        match (l.name.as_str(), l.value()) {
            ("BEGIN", _) => part = vec![],
            ("END", "STANDARD" | "DAYLIGHT") => spans.extend(span(&part)),
            ("TZID", v) => name = v.into(),
            _ => part.push(l),
        }
    }
    Own::new(&name, &spans).map(|z| Zone::Own(Arc::new(z)))
}
/// Un renglón de 75 bytes como mucho; lo que sigue va abajo, con un espacio.
fn fold(out: &mut String, line: &str) {
    let mut room = 75;
    for c in line.chars() {
        if c.len_utf8() > room {
            out.push_str("\r\n ");
            room = 74
        }
        out.push(c);
        room -= c.len_utf8()
    }
    out.push_str("\r\n")
}
fn told(name: &str, at: Wall, whole: bool, zone: &Zone) -> String {
    match zone {
        _ if whole => format!("{name};VALUE=DATE:{}", day_stamp(day_of(at))),
        Zone::Utc => format!("{name}:{}Z", stamp(at)),
        zone => match zone.id() {
            Some(id) if id.contains([':', ';', ',']) => {
                format!("{name};TZID=\"{}\":{}", id.replace('"', ""), stamp(at))
            }
            Some(id) => format!("{name};TZID={id}:{}", stamp(at)),
            None => format!("{name}:{}", stamp(at)),
        },
    }
}
fn put(out: &mut String, e: &Event, of: Option<(&Event, Wall)>) {
    let mut line = |t: String| fold(out, &t);
    line("BEGIN:VEVENT".into());
    line(format!("UID:{}", escape(&e.uid)));
    let when = stamp(e.stamp);
    line(format!("DTSTAMP:{when}Z"));
    line(format!("LAST-MODIFIED:{when}Z"));
    if e.turn > 0 {
        line(format!("SEQUENCE:{}", e.turn))
    }
    if let Some((main, at)) = of {
        line(told("RECURRENCE-ID", at, main.whole, &main.zone))
    }
    line(told("DTSTART", e.start, e.whole, &e.zone));
    if e.whole {
        line(told("DTEND", e.start + e.long, true, &e.zone))
    } else if e.long > 0 {
        let end = e.zone.wall(e.zone.utc(e.start) + e.long);
        // A la hora que se repite al cambiar el reloj, solo la duración dice cuál de las dos es.
        if e.zone.utc(end) - e.zone.utc(e.start) == e.long {
            line(told("DTEND", end, false, &e.zone))
        } else {
            line(format!("DURATION:PT{}S", e.long))
        }
    }
    if let Some(r) = &e.rule {
        // La norma pide el final en el mismo idioma que el comienzo.
        let mut r = r.clone();
        r.end = match r.end {
            End::Day(d) if !e.whole => match e.zone {
                Zone::Floating => End::Wall(wall(d, DAY - 1)),
                _ => End::Utc(e.zone.utc(wall(d, DAY - 1))),
            },
            End::Wall(w) if e.whole => End::Day(day_of(w)),
            End::Wall(w) if e.zone != Zone::Floating => End::Utc(e.zone.utc(w)),
            e => e,
        };
        line(format!("RRULE:{}", r.write()))
    }
    e.more
        .iter()
        .for_each(|w| line(told("RDATE", *w, e.whole, &e.zone)));
    e.skips
        .iter()
        .for_each(|w| line(told("EXDATE", *w, e.whole, &e.zone)));
    for (name, text) in [
        ("SUMMARY", &e.title),
        ("LOCATION", &e.place),
        ("DESCRIPTION", &e.notes),
    ] {
        if !text.is_empty() {
            line(format!("{name}:{}", escape(text)))
        }
    }
    if let Some(link) = web(&e.link) {
        line(format!("URL:{link}"))
    }
    if let Some(c) = e.color {
        line(format!("X-VEIL-COLOR:{}", crate::themes::text(c)))
    }
    e.extra.iter().for_each(|x| line(x.clone()));
    for a in &e.alarms {
        line("BEGIN:VALARM".into());
        line("ACTION:DISPLAY".into());
        let title = if e.title.is_empty() { "-" } else { &e.title };
        line(format!("DESCRIPTION:{}", escape(title)));
        let sign = if *a > 0 { "-" } else { "" };
        line(format!("TRIGGER:{sign}PT{}M", a.abs()));
        line("END:VALARM".into())
    }
    line("END:VEVENT".into())
}
/// Un archivo entero, que cualquier otro calendario puede leer.
pub fn write(name: &str, events: &[Event]) -> String {
    let mut out = String::new();
    let head = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//VEIL//Agenda//ES",
        "CALSCALE:GREGORIAN",
    ];
    head.iter().for_each(|l| fold(&mut out, l));
    if !name.is_empty() {
        fold(&mut out, &format!("X-WR-CALNAME:{}", escape(name)))
    }
    let mut zones: Vec<(&Zone, i32)> = vec![];
    for e in events.iter().flat_map(|e| {
        let changed = e.changes.iter().map(|c| &c.1);
        std::iter::once(e).chain(changed)
    }) {
        let (y, plain) = (date(day_of(e.start)).0, e.whole);
        match zones.iter_mut().find(|z| *z.0 == e.zone) {
            Some(z) => z.1 = z.1.max(y),
            None if !plain => zones.push((&e.zone, y)),
            None => {}
        }
    }
    for (z, y) in zones {
        z.describe(y).iter().for_each(|l| fold(&mut out, l))
    }
    for e in events {
        put(&mut out, e, None);
        for (at, c) in &e.changes {
            put(&mut out, c, Some((e, *at)))
        }
    }
    fold(&mut out, "END:VCALENDAR");
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::agenda::event::tests::{at, event as made, home, seen};
    pub fn file(body: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{body}\r\nEND:VCALENDAR\r\n")
    }
    fn one(body: &str) -> Event {
        let text = file(&format!("BEGIN:VEVENT\r\n{body}\r\nEND:VEVENT"));
        let mut f = read(&text, true).unwrap();
        assert_eq!((f.events.len(), f.missed), (1, 0), "{body}");
        f.events.remove(0)
    }
    #[test]
    fn moments_and_durations() {
        assert_eq!(moment("20270229"), None);
        assert_eq!(moment("20280229T256000"), None);
        assert_eq!(moment("2027-03-05T10:30:00Z"), moment("20270305T103000Z"));
        for bad in [
            "",
            "T",
            "2027",
            "20270305T",
            "20270305T1",
            "ñandúes!",
            "20270305T10300é",
        ] {
            assert_eq!(moment(bad), None, "{bad}")
        }
        for (text, want) in [
            ("PT15M", Some(900)),
            ("-P1DT2H", Some(-93_600)),
            ("P2W", Some(14 * DAY)),
            ("+PT1H30M5S", Some(5405)),
            ("P", None),
            ("PT5", None),
            ("P5M", None),
            ("P99999999999999999999D", Some(LONGEST)),
        ] {
            assert_eq!(duration(text), want, "{text}")
        }
    }
    #[test]
    fn reads_what_others_write() {
        // Como escribe Google: hora universal, texto escapado y renglones partidos.
        let e = one("DTSTART:20270310T183000Z\r\nDTEND:20270310T193000Z\r\nUID:abc@google.com\r\n\
            SUMMARY:Reunión\\, con \r\n Ana\\; y Leo\r\nDESCRIPTION:Uno\\nDos \\\\ tres\r\n\
            LOCATION:Sala 2\r\nX-GOOGLE-CONFERENCE:https://meet.google.com/abc\r\nSTATUS:CONFIRMED\r\n\
            BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-P0DT0H10M0S\r\nEND:VALARM");
        assert_eq!(e.title, "Reunión, con Ana; y Leo");
        assert_eq!(e.notes, "Uno\nDos \\ tres");
        assert_eq!(
            (e.link.as_str(), e.long),
            ("https://meet.google.com/abc", 3600)
        );
        assert_eq!(e.alarms, [10]);
        assert_eq!(seen(&[e]), ["0310 Reunión, con Ana; y Leo 15:30"]);
        // Como escribe Outlook: zona con el nombre de Windows y comillas.
        let e = one("DTSTART;TZID=\"Eastern Standard Time\":20270310T090000\r\n\
            DTEND;TZID=\"Eastern Standard Time\":20270310T100000\r\nSUMMARY;LANGUAGE=es-uy:Daily\r\n\
            RRULE:FREQ=WEEKLY;BYDAY=WE;COUNT=2");
        assert_eq!(seen(&[e]), ["0310 Daily 11:00", "0317 Daily 10:00"]);
        // Un día entero sin final dura uno; con final, no cuenta el último.
        let e = one("DTSTART;VALUE=DATE:20270310\r\nSUMMARY:Feriado");
        assert_eq!((e.whole, e.long), (true, DAY));
        let e = one("DTSTART;VALUE=DATE:20270310\r\nDTEND;VALUE=DATE:20270313\r\nSUMMARY:Viaje");
        assert_eq!(e.long, 3 * DAY);
        let e = one("DTSTART;VALUE=DATE:20270310\r\nDURATION:P2D\r\nSUMMARY:Viaje");
        assert_eq!(e.long, 2 * DAY);
        // Recordatorio desde el final y a una hora fija.
        let e = one("DTSTART:20270310T100000Z\r\nDURATION:PT1H\r\n\
            BEGIN:VALARM\r\nTRIGGER;RELATED=END:-PT70M\r\nEND:VALARM\r\n\
            BEGIN:VALARM\r\nTRIGGER;VALUE=DATE-TIME:20270310T093000Z\r\nEND:VALARM");
        assert_eq!(e.alarms, [10, 30]);
        // Renglones cortados solo con \n y en el alfabeto viejo.
        let old = file("BEGIN:VEVENT\nDTSTART:20270310T100000\nSUMMARY:Caf\u{e9}\nEND:VEVENT");
        let bytes: Vec<u8> = old.chars().map(|c| c as u8).collect();
        assert_eq!(
            read(&decode(&bytes), false).unwrap().events[0].title,
            "Café"
        );
        assert_eq!(decode(b"\xef\xbb\xbfhola"), "hola");
        assert_eq!(decode(b"\xff\xfeh\0i\0"), "hi");
    }
    #[test]
    fn series_with_exceptions() {
        let text = file("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Gym\r\nDTSTART;TZID=America/Montevideo:20270104T070000\r\n\
            DTEND;TZID=America/Montevideo:20270104T080000\r\nRRULE:FREQ=WEEKLY;COUNT=5\r\n\
            EXDATE:20270111T100000Z\r\nRDATE;TZID=America/Montevideo:20270305T190000\r\nEND:VEVENT\r\n\
            BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Pileta\r\nRECURRENCE-ID:20270118T100000Z\r\n\
            DTSTART:20270119T110000Z\r\nDTEND:20270119T120000Z\r\nEND:VEVENT\r\n\
            BEGIN:VEVENT\r\nUID:a\r\nSTATUS:CANCELLED\r\nRECURRENCE-ID;TZID=America/Montevideo:20270125T070000\r\n\
            DTSTART;TZID=America/Montevideo:20270125T070000\r\nEND:VEVENT\r\n\
            BEGIN:VEVENT\r\nUID:sola\r\nSUMMARY:Suelta\r\nRECURRENCE-ID:20270401T100000Z\r\n\
            DTSTART:20270401T150000Z\r\nEND:VEVENT\r\n\
            BEGIN:VEVENT\r\nUID:b\r\nSUMMARY:Cancelado\r\nSTATUS:CANCELLED\r\nDTSTART:20270402T100000Z\r\nEND:VEVENT");
        let f = read(&text, false).unwrap();
        let want = [
            "0104 Gym 07:00",
            "0119 Pileta 08:00",
            "0201 Gym 07:00",
            "0305 Gym 19:00",
            "0401 Suelta 12:00",
        ];
        assert_eq!(seen(&f.events), want);
        assert_eq!(
            seen(&read(&write("", &f.events), false).unwrap().events),
            want
        );
        // Días enteros con la excepción dicha como fecha, y con hora aunque no corresponda.
        let text = file("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Pan\r\nDTSTART;VALUE=DATE:20270104\r\n\
            RRULE:FREQ=DAILY;UNTIL=20270108\r\nEXDATE;VALUE=DATE:20270105\r\nEXDATE:20270106T000000\r\nEND:VEVENT");
        let f = read(&text, false).unwrap();
        assert_eq!(seen(&f.events), ["0104 Pan", "0107 Pan", "0108 Pan"]);
    }
    #[test]
    fn own_zones_of_a_file() {
        let zone = "BEGIN:VTIMEZONE\r\nTZID:Customized Time Zone\r\n\
            BEGIN:STANDARD\r\nDTSTART:16010101T020000\r\nTZOFFSETFROM:+0300\r\nTZOFFSETTO:+0200\r\n\
            RRULE:FREQ=YEARLY;BYDAY=-1SU;BYMONTH=10\r\nEND:STANDARD\r\n\
            BEGIN:DAYLIGHT\r\nDTSTART:20000326T020000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0300\r\n\
            RRULE:FREQ=YEARLY;BYDAY=-1SU;BYMONTH=3\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE";
        let event = "BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:X\r\n\
            DTSTART;TZID=Customized Time Zone:20270327T120000\r\nRRULE:FREQ=DAILY;COUNT=2\r\nEND:VEVENT";
        // La descripción puede venir después del evento que la usa.
        for text in [format!("{zone}\r\n{event}"), format!("{event}\r\n{zone}")] {
            let f = read(&file(&text), true).unwrap();
            assert_eq!(seen(&f.events), ["0327 X 07:00", "0328 X 06:00"]);
            let again = read(&write("Mío", &f.events), true).unwrap();
            assert_eq!(seen(&again.events), seen(&f.events));
            assert_eq!(again.name, "Mío")
        }
    }
    /// Lo que se escribe se lee igual, con todo lo que puede tener un evento.
    #[test]
    fn there_and_back() {
        let ny = Zone::named("America/New_York").unwrap();
        let mut full = made("Título, con; \\ todo", "20270310T090000", 90, "");
        full.rule = Rule::read("FREQ=MONTHLY;INTERVAL=2;BYDAY=2WE;COUNT=6;WKST=SU");
        full.notes = "Uno\nDos: «tres»; ¿cuatro?, 🎂 ".trim().into();
        full.place = "Av. 18 de Julio 1234, apto. 5".into();
        full.link = "https://ejemplo.test/sala?x=1;y=2,3".into();
        full.alarms = vec![-540, 0, 10, 1440];
        full.color = Some(0xff12a5b0);
        full.skips = vec![at("20270512T090000")];
        full.more = vec![at("20270320T110000")];
        full.extra = vec![
            "X-OTRO;P=\"a:b\":valor, tal cual".into(),
            "CLASS:PRIVATE".into(),
        ];
        (full.stamp, full.turn) = (at("20261230T031500"), 7);
        let mut other = full.once(at("20270714T090000"));
        (other.rule, other.zone, other.title) = (None, ny.clone(), "Cambiado".into());
        other.extra = vec![];
        full.changes = vec![(at("20270714T090000"), other)];
        let mut far = made("En otra hora", "20271107T013000", 60, "");
        far.zone = ny;
        let mut float = made("Flotante", "20270101T000000", 0, "FREQ=YEARLY");
        float.zone = Zone::Floating;
        let mut utc = made("Universal", "20270601T120000", 45, "");
        utc.zone = Zone::Utc;
        let days = made("Días", "20271230", 3 * 1440, "FREQ=YEARLY;UNTIL=20301230");
        let long = made(&"ñandú 🎂 ".repeat(40), "20270202T080000", 5, "");
        let mut list = vec![full, far, float, utc, days, long];
        list[5].title = list[5].title.trim().into();
        list[5].uid = "x".repeat(200);
        let text = write("Casa, y más", &list);
        for l in text.split("\r\n") {
            assert!(l.len() <= 75 && !l.contains(['\n', '\r']), "{l}")
        }
        let back = read(&text, true).unwrap();
        assert_eq!((back.name.as_str(), back.missed), ("Casa, y más", 0));
        for (a, b) in list.iter().zip(&back.events) {
            assert_eq!(a, b)
        }
        assert_eq!(write("Casa, y más", &back.events), text);
    }
    /// El final con fecha se escribe como pide la norma y se sigue cumpliendo.
    #[test]
    fn the_end_is_said_in_its_own_terms() {
        let mut e = made("Gym", "20270104T220000", 60, "FREQ=DAILY");
        e.rule.as_mut().unwrap().end = End::Day(day_of(at("20270107")));
        let text = write("", &[e.clone()]);
        assert!(text.contains("UNTIL=20270108T025959Z"), "{text}");
        let back = read(&text, false).unwrap().events;
        assert_eq!((seen(&back).len(), seen(&back)), (4, seen(&[e])));
    }
    #[test]
    fn hostile_files_do_no_harm() {
        assert_eq!(read("", true).unwrap_err(), Fault::Other);
        assert_eq!(read("<html>no</html>", true).unwrap_err(), Fault::Other);
        assert_eq!(
            read("BEGIN:VCALENDAR\r\nBEGIN:VEVENT", true).unwrap_err(),
            Fault::Half
        );
        assert_eq!(read(&" ".repeat(SIZE + 1), true).unwrap_err(), Fault::Heavy);
        assert!(read(&"BEGIN:VCALENDAR\r\n".repeat(5000), true).is_err());
        // Un evento roto no se lleva a los demás.
        let mixed = file("BEGIN:VEVENT\r\nSUMMARY:Sin fecha\r\nEND:VEVENT\r\n\
            BEGIN:VEVENT\r\nDTSTART:99999999T999999\r\nEND:VEVENT\r\n\
            BEGIN:VEVENT\r\nDTSTART:20270310T100000Z\r\nDTEND:20200101T000000Z\r\nRRULE:FREQ=RARA\r\nEND:VEVENT");
        let f = read(&mixed, true).unwrap();
        assert_eq!((f.events.len(), f.missed), (1, 2));
        assert_eq!((f.events[0].long, f.events[0].title.as_str()), (0, ""));
        // Enlaces que no son de internet no entran, ni signos que dan vuelta el texto.
        let e = one(
            "DTSTART:20270310T100000Z\r\nURL:file:///C:/Windows/System32/calc.exe\r\n\
            SUMMARY:a\u{202e}b\u{7}c",
        );
        assert_eq!((e.link.as_str(), e.title.as_str()), ("", "abc"));
        for bad in [
            "javascript:alert(1)",
            "C:\\x.exe",
            "https://a b",
            "ftp://x",
            "\\\\x\\y",
        ] {
            assert_eq!(web(bad), None)
        }
        // Una enormidad de eventos, de fechas y un renglón sin fin.
        let now = std::time::Instant::now();
        let many =
            "BEGIN:VEVENT\r\nDTSTART:20270310T100000Z\r\nRRULE:FREQ=SECONDLY\r\nEND:VEVENT\r\n";
        let f = read(&file(&many.repeat(25_000)), false).unwrap();
        assert!(f.events.len() <= EVENTS && f.missed >= 5000);
        let dates = "20270310T100000Z,".repeat(200_000);
        let e = one(&format!("DTSTART:20270310T100000Z\r\nEXDATE:{dates}"));
        assert!(e.skips.len() <= DATES);
        let long = " x".repeat(10) + "\r\n";
        let e = one(&format!(
            "DTSTART:20270310T100000Z\r\nSUMMARY:{}",
            long.repeat(100_000)
        ));
        assert!(e.title.chars().count() <= TITLE);
        // Cortado en cualquier parte no rompe nada.
        let whole = write(
            "x",
            &[made("Ñandú", "20270310T090000", 90, "FREQ=DAILY;COUNT=3")],
        );
        for i in (0..whole.len()).filter(|i| whole.is_char_boundary(*i)) {
            let _ = read(&whole[..i], true);
            let _ = read(&whole[i..], true);
        }
        assert!(now.elapsed().as_secs() < 20, "{:?}", now.elapsed());
    }
    /// Basura armada con pedazos de verdad: nunca se cae.
    #[test]
    fn noise_is_survived() {
        let bits = [
            "BEGIN:VEVENT",
            "END:VEVENT",
            "BEGIN:VALARM",
            "END:VALARM",
            "BEGIN:VTIMEZONE",
            "END:VTIMEZONE",
            "BEGIN:STANDARD",
            "END:STANDARD",
            "TZID:X",
            "DTSTART;TZID=X:20270310T100000",
            "DTSTART:20270310T100000Z",
            "DTSTART;VALUE=DATE:22001231",
            "DTEND:19000101",
            "DURATION:-P9999W",
            "RRULE:FREQ=YEARLY;BYDAY=53SU;BYWEEKNO=-53",
            "RRULE:FREQ=MONTHLY;BYSETPOS=-366;INTERVAL=9999",
            "EXDATE;TZID=X:20270310T100000,,;:",
            "RDATE;VALUE=PERIOD:20270310T100000Z/PT1H",
            "RECURRENCE-ID:20270310T100000Z",
            "UID:a",
            "TZOFFSETFROM:-9999",
            "TZOFFSETTO:+1400",
            "TZOFFSETFROM:+0100",
            "TRIGGER:PT",
            "TRIGGER:-P1W",
            "SUMMARY",
            ";;;:::",
            "\"\"\";:",
            " doblado",
            "SEQUENCE:99999999999",
            "STATUS:CANCELLED",
            "é:ñ",
            "BEGIN:VCALENDAR",
            "END:VCALENDAR",
        ];
        let mut seed = 12_345u64;
        for _ in 0..3000 {
            let mut text = String::from("BEGIN:VCALENDAR\r\n");
            for _ in 0..40 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                text += bits[(seed >> 33) as usize % bits.len()];
                text += "\r\n"
            }
            text += "END:VCALENDAR";
            if let Ok(f) = read(&text, true) {
                let first = seen(&f.events);
                let back = read(&write("", &f.events), true).unwrap();
                assert_eq!(seen(&back.events), first, "{text}")
            }
        }
    }
    #[test]
    fn home_is_fixed_in_tests() {
        assert_eq!(home().id().as_deref(), Some("America/Montevideo"))
    }
}
