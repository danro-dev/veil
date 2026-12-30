//! Un evento escrito como se dice: «Dentista mañana 15:30 una hora en Pocitos». Entiende español e
//! inglés a la vez y anota qué parte del texto entendió, para poder mostrarlo mientras se escribe.
//! Nada sale del equipo: son reglas, no un servicio.
use super::{
    event::{uid, Event},
    ics,
    rule::{End, Freq, Rule},
    time::{add_months, date, day, length, real, wall, week_start, weekday, Day, DAY},
    zone::Zone,
};
use std::ops::Range;

/// Letras que se leen como mucho: es un renglón, no un documento.
const MOST: usize = 400;

/// Desde dónde se lee: qué día es, qué hora, y cómo se escriben las fechas en el lugar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sense {
    pub today: Day,
    /// Segundos desde la medianoche.
    pub now: i64,
    /// 5/3 es 5 de marzo.
    pub day_first: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Date,
    Time,
    Repeat,
    Remind,
    Place,
    Other,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    pub title: String,
    pub place: String,
    pub link: String,
    /// «#trabajo».
    pub calendar: String,
    pub day: Option<Day>,
    /// Último día, si son varios.
    pub last: Option<Day>,
    pub clock: Option<i64>,
    /// Segundos.
    pub long: Option<i64>,
    pub rule: Option<Rule>,
    /// Minutos antes. Vacío si no se dijo nada; `mute` si se pidió que no avise.
    pub alarms: Vec<i32>,
    pub mute: bool,
    whole: bool,
    /// Lo entendido, en bytes del texto.
    pub spans: Vec<(Range<usize>, Kind)>,
}
impl Heard {
    /// Se dijo cuándo.
    pub fn timed(&self) -> bool {
        self.day.is_some() || self.clock.is_some() || self.rule.is_some()
    }
    /// El evento que resulta. Sin día es hoy; sin hora, todo el día.
    pub fn event(&self, how: &Sense, home: &Zone, remind: Option<i32>) -> Event {
        let whole = self.clock.is_none();
        let at = self.day.unwrap_or(how.today);
        let days = self.last.map_or(1, |l| i64::from(l - at) + 1).max(1);
        let long = match (whole, self.long) {
            (true, long) => long.map_or(days, |l| (l / DAY).max(1)) * DAY,
            // Varios días con hora: del primero al último.
            (false, long) => long.unwrap_or(3600) + (days - 1) * DAY,
        };
        Event {
            uid: uid(),
            title: self.title.clone(),
            place: self.place.clone(),
            link: self.link.clone(),
            whole,
            start: wall(at, self.clock.unwrap_or(0)),
            zone: if whole { Zone::Floating } else { home.clone() },
            long,
            rule: self.rule.clone(),
            alarms: match (&self.alarms, self.mute) {
                (_, true) => vec![],
                (list, _) if !list.is_empty() => list.clone(),
                _ if whole => vec![],
                _ => remind.into_iter().collect(),
            },
            ..Default::default()
        }
    }
}
/// Un número, una palabra o un signo.
#[derive(Debug)]
struct Word {
    from: usize,
    to: usize,
    low: String,
    kind: Option<Kind>,
}
/// Un día dicho, que a veces depende de la hora para saber cuál es.
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    Day(Day),
    /// El próximo; con `true`, el de la semana que viene.
    Week(i32, bool),
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hour {
    at: i64,
    /// Puede ser de mañana o de tarde.
    vague: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Morning,
    Noon,
    Afternoon,
    Night,
}
const DAYS: [(&str, i32); 29] = [
    ("lunes", 0),
    ("martes", 1),
    ("miercoles", 2),
    ("jueves", 3),
    ("viernes", 4),
    ("sabado", 5),
    ("domingo", 6),
    ("monday", 0),
    ("tuesday", 1),
    ("wednesday", 2),
    ("thursday", 3),
    ("friday", 4),
    ("saturday", 5),
    ("sunday", 6),
    ("lun", 0),
    ("mie", 2),
    ("jue", 3),
    ("vie", 4),
    ("sab", 5),
    ("mon", 0),
    ("tue", 1),
    ("tues", 1),
    ("wed", 2),
    ("weds", 2),
    ("thu", 3),
    ("thur", 3),
    ("thurs", 3),
    ("fri", 4),
    ("sat", 5),
];
const PLURALS: [(&str, i32); 9] = [
    ("sabados", 5),
    ("domingos", 6),
    ("mondays", 0),
    ("tuesdays", 1),
    ("wednesdays", 2),
    ("thursdays", 3),
    ("fridays", 4),
    ("saturdays", 5),
    ("sundays", 6),
];
const MONTHS: [(&str, i32); 41] = [
    ("enero", 1),
    ("febrero", 2),
    ("marzo", 3),
    ("abril", 4),
    ("mayo", 5),
    ("junio", 6),
    ("julio", 7),
    ("agosto", 8),
    ("setiembre", 9),
    ("septiembre", 9),
    ("octubre", 10),
    ("noviembre", 11),
    ("diciembre", 12),
    ("january", 1),
    ("february", 2),
    ("march", 3),
    ("april", 4),
    ("may", 5),
    ("june", 6),
    ("july", 7),
    ("august", 8),
    ("september", 9),
    ("october", 10),
    ("november", 11),
    ("december", 12),
    ("ene", 1),
    ("jan", 1),
    ("feb", 2),
    ("mar", 3),
    ("abr", 4),
    ("apr", 4),
    ("jun", 6),
    ("jul", 7),
    ("ago", 8),
    ("aug", 8),
    ("sep", 9),
    ("set", 9),
    ("sept", 9),
    ("oct", 10),
    ("nov", 11),
    ("dic", 12),
];
const NUMBERS: [(&str, i32); 44] = [
    ("un", 1),
    ("una", 1),
    ("uno", 1),
    ("dos", 2),
    ("tres", 3),
    ("cuatro", 4),
    ("cinco", 5),
    ("seis", 6),
    ("siete", 7),
    ("ocho", 8),
    ("nueve", 9),
    ("diez", 10),
    ("once", 11),
    ("doce", 12),
    ("quince", 15),
    ("veinte", 20),
    ("veinticinco", 25),
    ("treinta", 30),
    ("cuarenta", 40),
    ("cuarentaicinco", 45),
    ("cincuenta", 50),
    ("sesenta", 60),
    ("noventa", 90),
    ("a", 1),
    ("an", 1),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("fifteen", 15),
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("sixty", 60),
    ("ninety", 90),
];
/// Primero, segundo… y último.
const ORDINALS: [(&str, i32); 22] = [
    ("primer", 1),
    ("primero", 1),
    ("primera", 1),
    ("segundo", 2),
    ("segunda", 2),
    ("tercer", 3),
    ("tercero", 3),
    ("tercera", 3),
    ("cuarto", 4),
    ("cuarta", 4),
    ("quinto", 5),
    ("ultimo", -1),
    ("ultima", -1),
    ("first", 1),
    ("second", 2),
    ("third", 3),
    ("fourth", 4),
    ("fifth", 5),
    ("last", -1),
    ("penultimo", -2),
    ("penultima", -2),
    ("1er", 1),
];
fn find(list: &[(&str, i32)], word: &str) -> Option<i32> {
    list.iter().find(|w| w.0 == word).map(|w| w.1)
}
/// Minúsculas y sin tildes, letra por letra.
fn plain(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'á' | 'à' | 'ä' | 'â' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        '’' => '\'',
        '–' | '—' => '-',
        c => c,
    }
}
fn split(text: &str) -> Vec<Word> {
    let all: Vec<(usize, char)> = text.char_indices().map(|(i, c)| (i, plain(c))).collect();
    let at = |i: usize| all.get(i).map_or('\0', |c| c.1);
    let end = |i: usize| all.get(i).map_or(text.len(), |c| c.0);
    let (mut out, mut i) = (vec![], 0);
    while i < all.len() {
        let (from, c) = (i, at(i));
        let next = at(i + 1);
        let alone = |i: usize| i == 0 || !at(i - 1).is_alphabetic();
        if text[end(i)..].starts_with("http") {
            while i < all.len() && !at(i).is_whitespace() {
                i += 1
            }
        } else if c.is_ascii_digit() {
            // «15:30», «5/3/27», «3-5»: los signos entre números son parte de ellos.
            while at(i).is_ascii_digit()
                || ":/.-,".contains(at(i)) && at(i + 1).is_ascii_digit() && at(i) != '\0'
            {
                i += 1
            }
        } else if "ap".contains(c) && alone(i) && next == '.' && at(i + 2) == 'm' {
            i += if at(i + 3) == '.' { 4 } else { 3 };
            out.push(Word {
                from: end(from),
                to: end(i),
                low: format!("{c}m"),
                kind: None,
            });
            continue;
        } else if c.is_alphabetic() || c == '#' && next.is_alphanumeric() {
            i += 1;
            let tag = c == '#';
            while at(i).is_alphabetic()
                || tag && (at(i).is_alphanumeric() || "-_".contains(at(i)) && at(i) != '\0')
                || at(i) == '\'' && at(i + 1).is_alphabetic()
            {
                i += 1
            }
        } else if "-@&°º".contains(c) {
            i += 1
        } else {
            i += 1;
            continue;
        }
        out.push(Word {
            from: end(from),
            to: end(i),
            low: all[from..i].iter().map(|c| c.1).collect(),
            kind: None,
        })
    }
    out
}
struct Reader<'a> {
    text: &'a str,
    words: Vec<Word>,
    how: Sense,
    out: Heard,
    day: Option<When>,
    last: Option<When>,
    hour: Option<Hour>,
    until: Option<Hour>,
    part: Option<Part>,
    /// Días de la semana nombrados juntos, y si forman un tramo.
    list: Vec<i32>,
    run: bool,
    end: Option<When>,
    times: Option<u32>,
}
/// Lee un renglón. Siempre devuelve algo: lo que no entiende queda en el título.
pub fn hear(text: &str, how: Sense) -> Heard {
    let cut = text.char_indices().nth(MOST).map_or(text.len(), |c| c.0);
    let text = &text[..cut];
    let mut r = Reader {
        text,
        words: split(text),
        how,
        out: Heard::default(),
        day: None,
        last: None,
        hour: None,
        until: None,
        part: None,
        list: vec![],
        run: false,
        end: None,
        times: None,
    };
    r.scan();
    r.finish()
}
/// Una fecha suelta, para un campo de una ficha.
pub fn day_in(text: &str, how: Sense) -> Option<Day> {
    let h = hear(text, how);
    let alone = h.title.is_empty() && h.clock.is_none() && h.rule.is_none();
    if let (true, Some(d)) = (alone, h.day) {
        return Some(d);
    }
    // Un número solo es un día de este mes.
    let n: i32 = text.trim().parse().ok()?;
    let (y, m, _) = date(how.today);
    real(y, m, n)
}
/// Una hora suelta: «15:30», «3pm», «1530» o «9».
pub fn clock_in(text: &str, how: Sense) -> Option<i64> {
    let text = text.trim();
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if digits && matches!(text.len(), 3 | 4) {
        let n: i64 = text.parse().ok()?;
        return (n / 100 < 24 && n % 100 < 60).then_some(n / 100 * 3600 + n % 100 * 60);
    }
    if digits {
        return text.parse().ok().filter(|h| *h < 24).map(|h: i64| h * 3600);
    }
    // En una ficha «6:30» es la hora escrita, no una que haya que adivinar.
    if let Some((h, m)) = text.split_once([':', '.']) {
        if let (Ok(h), Ok(m)) = (h.parse::<i64>(), m.parse::<i64>()) {
            return (h < 24 && m < 60).then_some(h * 3600 + m * 60);
        }
    }
    let h = hear(&format!("a las {text}"), how);
    let alone = h.title.is_empty() && h.day.is_none_or(|d| d <= how.today + 1);
    h.clock.filter(|c| alone && *c < DAY)
}
/// Cuánto dura: «una hora», «90 min».
pub fn long_in(text: &str) -> Option<i64> {
    let how = Sense {
        today: 0,
        now: 0,
        day_first: true,
    };
    let mut r = Reader {
        text,
        words: split(text),
        how,
        out: Heard::default(),
        day: None,
        last: None,
        hour: Some(Hour {
            at: 0,
            vague: false,
        }),
        until: None,
        part: None,
        list: vec![],
        run: false,
        end: None,
        times: None,
    };
    r.words.truncate(20);
    let (n, long) = r.long(0)?;
    (n == r.words.len()).then_some(long)
}
impl Reader<'_> {
    fn w(&self, i: usize) -> &str {
        match self.words.get(i) {
            Some(w) if w.kind.is_none() => &w.low,
            _ => "",
        }
    }
    /// Cuántas palabras ocupa una de estas frases, si está ahí.
    fn is(&self, i: usize, phrases: &[&str]) -> Option<usize> {
        phrases.iter().find_map(|p| {
            let mut n = 0;
            p.split(' ')
                .all(|w| {
                    n += 1;
                    self.w(i + n - 1) == w
                })
                .then_some(n)
        })
    }
    fn skip(&self, i: usize, phrases: &[&str]) -> usize {
        self.is(i, phrases).unwrap_or(0)
    }
    fn digits(&self, i: usize) -> Option<i32> {
        let w = self.w(i);
        let fine = !w.is_empty() && w.len() < 6 && w.bytes().all(|b| b.is_ascii_digit());
        fine.then(|| w.parse().ok())?
    }
    fn number(&self, i: usize) -> Option<i32> {
        self.digits(i).or_else(|| find(&NUMBERS, self.w(i)))
    }
    /// Un día de la semana. Los cortos que también son otra cosa piden compañía.
    fn weekday(&self, i: usize) -> Option<i32> {
        let w = self.w(i);
        find(&DAYS, w).or_else(|| {
            let d = find(&[("mar", 1), ("dom", 6), ("sun", 6)], w)?;
            let near = |i: usize| {
                let w = self.w(i);
                find(&DAYS, w).is_some() || matches!(w, "y" | "and" | "-" | "a" | "el" | "on")
            };
            let clock = self.clock(i + 1, false).is_some();
            (clock || near(i + 1) || i > 0 && near(i - 1)).then_some(d)
        })
    }
    fn month(&self, i: usize) -> Option<i32> {
        find(&MONTHS, self.w(i))
    }
    fn mark(&mut self, i: usize, n: usize, kind: Kind) {
        for w in self.words.iter_mut().skip(i).take(n) {
            w.kind = Some(kind)
        }
        // Lo que une con lo anterior deja de ser parte del título.
        const JOIN: [&str; 30] = [
            "el", "la", "las", "los", "a", "al", "de", "del", "en", "por", "para", "desde", "este",
            "esta", "on", "at", "the", "for", "from", "of", "this", "by", "y", "and", "-", "&",
            "hasta", "until", "durante", "during",
        ];
        for k in (0..i).rev() {
            if !JOIN.contains(&self.w(k)) || kind == Kind::Place {
                break;
            }
            self.words[k].kind = Some(kind)
        }
    }
    fn scan(&mut self) {
        let mut i = 0;
        while i < self.words.len() {
            if self.w(i).is_empty() {
                i += 1;
                continue;
            }
            let n = self.step(i);
            i += n.max(1)
        }
    }
    /// Prueba cada cosa que puede empezar acá. Devuelve cuántas palabras se llevó.
    fn step(&mut self, i: usize) -> usize {
        type Try = fn(&mut Reader, usize) -> Option<(usize, Kind)>;
        const ALL: [Try; 9] = [
            |r, i| r.apart(i),
            |r, i| r.remind(i),
            |r, i| r.repeat(i),
            |r, i| r.finish_at(i),
            |r, i| r.soon(i),
            |r, i| r.days(i),
            |r, i| r.dated(i),
            |r, i| r.hours(i),
            |r, i| r.lasts(i),
        ];
        for find in ALL {
            if let Some((n, kind)) = find(self, i) {
                self.mark(i, n, kind);
                return n;
            }
        }
        0
    }
    /// Enlaces, calendario y «todo el día».
    fn apart(&mut self, i: usize) -> Option<(usize, Kind)> {
        let w = &self.words[i];
        if let Some(link) = ics::web(&self.text[w.from..w.to]) {
            if self.out.link.is_empty() {
                self.out.link = link.trim_end_matches([',', '.', ')']).into();
                return Some((1, Kind::Other));
            }
        }
        if let Some(name) = self.w(i).strip_prefix('#') {
            self.out.calendar = name.into();
            return Some((1, Kind::Other));
        }
        let whole = ["todo el dia", "all day", "all - day", "dia entero"];
        let n = self.is(i, &whole)?;
        self.out.whole = true;
        Some((n, Kind::Time))
    }
    fn remind(&mut self, i: usize) -> Option<(usize, Kind)> {
        let none = [
            "sin aviso",
            "sin avisos",
            "sin recordatorio",
            "sin recordatorios",
            "no reminder",
            "no reminders",
            "no alert",
            "no alerts",
        ];
        if let Some(n) = self.is(i, &none) {
            self.out.mute = true;
            return Some((n, Kind::Remind));
        }
        let ask = [
            "avisame",
            "avisarme",
            "avisar",
            "recordame",
            "recordarme",
            "recuerdame",
            "aviso",
            "alerta",
            "recordatorio",
            "remind me",
            "remind",
            "alert me",
            "alert",
            "reminder",
            "notify me",
        ];
        let lead = self.skip(i, &ask);
        let from = i + lead + self.skip(i + lead, &["con", "at", "with"]);
        let before = ["antes", "before", "earlier", "ahead", "de anticipacion"];
        if let Some((n, long)) = self.long(from) {
            let after = self.is(from + n, &before);
            if lead > 0 || after.is_some() {
                let minutes = (long / 60).min(60 * 1440) as i32;
                if self.out.alarms.len() < 5 && !self.out.alarms.contains(&minutes) {
                    self.out.alarms.push(minutes)
                }
                return Some((from - i + n + after.unwrap_or(0), Kind::Remind));
            }
        }
        // «Recordame llamar a Ana»: avisa en el momento.
        let plea = ["recordame", "recuerdame", "remind me to", "remind me"];
        let n = self.is(i, &plea).filter(|_| i == 0)?;
        self.out.alarms.push(0);
        Some((n, Kind::Remind))
    }
    fn weekly(&mut self, list: &[i32], every: i32) {
        let mut r = Rule::new(Freq::Weekly);
        r.every = every;
        let mut list = list.to_vec();
        list.sort();
        list.dedup();
        r.days = list.into_iter().map(|d| (0, d)).collect();
        self.out.rule = Some(r)
    }
    /// «lunes, miércoles y viernes», «mon-fri». Dice si es un tramo.
    fn names(&self, i: usize) -> Option<(usize, Vec<i32>, bool)> {
        let any = |i: usize| self.weekday(i).or_else(|| find(&PLURALS, self.w(i)));
        let first = any(i)?;
        let (mut list, mut n) = (vec![first], 1);
        let to = self.skip(i + 1, &["a", "al", "to", "-", "through", "thru", "hasta"]);
        if to > 0 {
            if let Some(last) = any(i + 1 + to) {
                let days = (last - first).rem_euclid(7);
                let list = (0..=days).map(|d| (first + d) % 7).collect();
                return Some((2 + to, list, true));
            }
        }
        while list.len() < 7 {
            let and = self.skip(i + n, &["y", "e", "and", "&"]);
            let and = and + self.skip(i + n + and, &["el", "los", "on"]);
            let Some(d) = any(i + n + and) else {
                break;
            };
            list.push(d);
            n += and + 1
        }
        Some((n, list, false))
    }
    fn repeat(&mut self, i: usize) -> Option<(usize, Kind)> {
        if self.out.rule.is_some() {
            return None;
        }
        let done = |n: usize| Some((n, Kind::Repeat));
        let plain = |freq: Freq, every: i32| {
            let mut r = Rule::new(freq);
            r.every = every;
            r
        };
        // «El segundo martes de cada mes», «el 5 de cada mes».
        let i0 = i;
        let i = i + self.skip(i, &["el", "the", "on the", "cada", "every", "todos los"]);
        let month = [
            "de cada mes",
            "del mes",
            "de todos los meses",
            "of every month",
            "of each month",
            "of the month",
            "every month",
            "cada mes",
            "todos los meses",
        ];
        if let (Some(n), Some(d)) = (find(&ORDINALS, self.w(i)), self.weekday(i + 1)) {
            let long = self.is(i + 2, &month);
            if long.is_some() || i > i0 && matches!(self.w(i0), "cada" | "every" | "todos") {
                let mut r = plain(Freq::Monthly, 1);
                r.days = vec![(n, d)];
                self.out.rule = Some(r);
                return done(i - i0 + 2 + long.unwrap_or(0));
            }
        }
        if let Some(d) = self.digits(i).filter(|d| (1..=31).contains(d)) {
            let mark = self.skip(i + 1, &["st", "nd", "rd", "th", "°", "º", "ro"]);
            if let Some(n) = self.is(i + 1 + mark, &month) {
                let mut r = plain(Freq::Monthly, 1);
                r.month_days = vec![d];
                self.out.rule = Some(r);
                return done(i - i0 + 1 + mark + n);
            }
        }
        if let Some(n) = self.is(i, &["ultimo dia", "last day"]) {
            if let Some(m) = self.is(i + n, &month) {
                let mut r = plain(Freq::Monthly, 1);
                r.month_days = vec![-1];
                self.out.rule = Some(r);
                return done(i - i0 + n + m);
            }
        }
        let i = i0;
        let work = [
            "dias de semana",
            "dias habiles",
            "dias laborables",
            "entre semana",
            "weekdays",
            "weekday",
            "de lunes a viernes",
        ];
        let free = ["fines de semana", "fin de semana", "weekends", "weekend"];
        let each = ["cada", "todos los", "todas las", "every", "each"];
        let lead = self.is(i, &each);
        let all = lead.or_else(|| self.is(i, &["los", "on"])).unwrap_or(0);
        let own = |n: usize| n + all;
        if let Some(n) = self.is(i + all, &work) {
            self.weekly(&[0, 1, 2, 3, 4], 1);
            return done(own(n));
        }
        if let Some(n) = self.is(i + all, &free) {
            let many = matches!(self.w(i + all), "fines" | "weekends");
            if many || lead.is_some() {
                self.weekly(&[5, 6], 1);
                return done(own(n));
            }
        }
        // «Los lunes», «mondays», «lunes y miércoles», «every monday».
        if let Some((n, list, run)) = self.names(i + all) {
            let many = find(&PLURALS, self.w(i + all)).is_some();
            let the = self.w(i) == "los";
            if lead.is_some() || many || the || list.len() > 1 && !run {
                self.weekly(&list, 1);
                return done(own(n));
            }
        }
        let units = [
            ("dia", Freq::Daily, 1),
            ("dias", Freq::Daily, 1),
            ("day", Freq::Daily, 1),
            ("days", Freq::Daily, 1),
            ("semana", Freq::Weekly, 1),
            ("semanas", Freq::Weekly, 1),
            ("week", Freq::Weekly, 1),
            ("weeks", Freq::Weekly, 1),
            ("mes", Freq::Monthly, 1),
            ("meses", Freq::Monthly, 1),
            ("month", Freq::Monthly, 1),
            ("months", Freq::Monthly, 1),
            ("ano", Freq::Yearly, 1),
            ("año", Freq::Yearly, 1),
            ("años", Freq::Yearly, 1),
            ("year", Freq::Yearly, 1),
            ("years", Freq::Yearly, 1),
        ];
        if let Some(lead) = lead {
            let at = i + lead;
            let other = self.is(at, &["other", "second", "otro", "segundo", "segunda"]);
            let (skip, every) = match (other, self.number(at)) {
                (Some(n), _) => (n, 2),
                (_, Some(n)) if n > 0 && n < 1000 => (1, n),
                _ => (0, 1),
            };
            if let Some((_, freq, _)) = units.iter().find(|u| u.0 == self.w(at + skip)) {
                // «Cada quince días» son dos semanas para todo el mundo.
                let (freq, every) = match (*freq, every) {
                    (Freq::Daily, 15) => (Freq::Weekly, 2),
                    v => v,
                };
                let mut n = lead + skip + 1;
                let mut r = plain(freq, every);
                // «Cada 2 semanas los martes», «every month on the 5th».
                let on = self.skip(i + n, &["los", "el dia", "el", "on the", "on"]);
                match freq {
                    Freq::Weekly => {
                        if let Some((k, list, _)) = self.names(i + n + on) {
                            self.weekly(&list, every);
                            return done(n + on + k);
                        }
                    }
                    Freq::Monthly if on > 0 => {
                        let d = self.digits(i + n + on).filter(|d| (1..=31).contains(d));
                        if let Some(d) = d {
                            r.month_days = vec![d];
                            n += on + 1;
                            n += self.skip(i + n, &["st", "nd", "rd", "th"])
                        }
                    }
                    _ => {}
                }
                self.out.rule = Some(r);
                return done(n);
            }
            // «Every other tuesday», «cada dos martes».
            if skip > 0 {
                if let Some((n, list, _)) = self.names(at + skip) {
                    self.weekly(&list, every);
                    return done(lead + skip + n);
                }
            }
            // «Cada 12 de marzo»: el día lo pone la fecha.
            if self.date(at).is_some_and(|d| matches!(d.1, When::Day(_))) {
                self.out.rule = Some(plain(Freq::Yearly, 1));
                return done(lead);
            }
        }
        let words: [(&[&str], Freq, i32); 7] = [
            (&["diariamente", "a diario", "diario"], Freq::Daily, 1),
            (&["dia por medio", "dia de por medio"], Freq::Daily, 2),
            (
                &["semana por medio", "semana de por medio"],
                Freq::Weekly,
                2,
            ),
            (
                &["quincenal", "quincenalmente", "biweekly", "fortnightly"],
                Freq::Weekly,
                2,
            ),
            (&["semanalmente", "semanal"], Freq::Weekly, 1),
            (&["mensualmente", "mensual"], Freq::Monthly, 1),
            (
                &["anualmente", "anual", "yearly", "annually"],
                Freq::Yearly,
                1,
            ),
        ];
        if let Some((n, r)) = words
            .iter()
            .find_map(|(list, freq, every)| Some((self.is(i, list)?, plain(*freq, *every))))
        {
            self.out.rule = Some(r);
            return done(n);
        }
        // «Daily standup» empieza con su nombre; al final es cada cuánto.
        let ends = [
            ("daily", Freq::Daily),
            ("weekly", Freq::Weekly),
            ("monthly", Freq::Monthly),
        ];
        let freq = ends.iter().find(|w| w.0 == self.w(i))?.1;
        if i == 0 {
            return None;
        }
        self.out.rule = Some(plain(freq, 1));
        done(1)
    }
    /// «Hasta el 30 de junio», «10 veces».
    fn finish_at(&mut self, i: usize) -> Option<(usize, Kind)> {
        if let Some(n) = self.number(i).filter(|n| *n > 0) {
            if self.is(i + 1, &["veces", "times"]).is_some() {
                self.times = Some(n as u32);
                return Some((2, Kind::Repeat));
            }
        }
        let n = self.is(
            i,
            &["hasta fines de", "hasta fin de", "hasta", "until", "till"],
        )?;
        let n = n + self.skip(i + n, &["el", "the"]);
        if let Some((k, when)) = self.date(i + n) {
            self.end = Some(when);
            return Some((n + k, Kind::Date));
        }
        // «Hasta junio» incluye junio.
        let m = self.month(i + n)?;
        let (y, now, _) = date(self.how.today);
        let y = if m < now { y + 1 } else { y };
        self.end = Some(When::Day(day(y, m, length(y, m))));
        Some((n + 1, Kind::Date))
    }
    /// «En 3 días», «in 20 minutes», «dentro de una hora».
    fn soon(&mut self, i: usize) -> Option<(usize, Kind)> {
        let lead = self.is(i, &["dentro de", "en", "in"])?;
        if let Some((n, long)) = self.long(i + lead) {
            // «En una hora» es un momento; «en 3 días», un día.
            if long % DAY == 0 && long > 0 {
                self.day = Some(When::Day(self.how.today + (long / DAY) as Day))
            } else {
                let at = self.how.now + long;
                let at = (at + 30) / 60 * 60;
                self.day = Some(When::Day(self.how.today + (at / DAY) as Day));
                self.hour = Some(Hour {
                    at: at % DAY,
                    vague: false,
                })
            }
            return Some((lead + n, Kind::Date));
        }
        let n = self.number(i + lead)?;
        let unit = self.w(i + lead + 1);
        let months = match unit {
            "mes" | "meses" | "month" | "months" => n,
            "año" | "años" | "ano" | "anos" | "year" | "years" => n.min(100) * 12,
            _ => return None,
        };
        self.day = Some(When::Day(add_months(self.how.today, months)));
        Some((lead + 2, Kind::Date))
    }
    /// «Lunes a viernes»: según haya hora o no, se repite o dura.
    fn days(&mut self, i: usize) -> Option<(usize, Kind)> {
        if self.day.is_some() || !self.list.is_empty() {
            return None;
        }
        let lead = self.skip(i, &["de", "from", "del"]);
        let (n, list, run) = self.names(i + lead)?;
        if !run {
            return None;
        }
        self.list = list;
        self.run = true;
        Some((lead + n, Kind::Date))
    }
    /// Un año detrás de una fecha.
    fn year(&self, i: usize) -> Option<(usize, i32)> {
        let lead = self.skip(i, &["de", "del", "of"]);
        let y = self.digits(i + lead)?;
        (self.w(i + lead).len() == 4 && (1900..2200).contains(&y)).then_some((lead + 1, y))
    }
    /// Sin año es la próxima vez que caiga.
    fn coming(&self, m: i32, d: i32) -> Option<Day> {
        let y = date(self.how.today).0;
        (y..y + 9)
            .filter_map(|y| real(y, m, d))
            .find(|at| *at >= self.how.today)
    }
    fn numbers(&self, w: &str) -> Option<Day> {
        if w == "24/7" {
            return None;
        }
        let sep = w.chars().find(|c| !c.is_ascii_digit())?;
        let part: Vec<i32> = w.split(sep).filter_map(|p| p.parse().ok()).collect();
        let count = w.split(sep).count();
        if part.len() != count || !"/-.".contains(sep) {
            return None;
        }
        let full = |y: i32| if y < 100 { 2000 + y } else { y };
        match (part[..].len(), sep) {
            (3, '-' | '/') if part[0] > 31 => real(part[0], part[1], part[2]),
            (3, _) => {
                let (a, b, y) = (part[0], part[1], full(part[2]));
                let (d, m) = if self.how.day_first { (a, b) } else { (b, a) };
                real(y, m, d).or_else(|| real(y, d, m))
            }
            (2, '/') => {
                let (a, b) = (part[0], part[1]);
                let (d, m) = if self.how.day_first { (a, b) } else { (b, a) };
                let fits = |m: i32, d: i32| (1..=12).contains(&m) && (1..=31).contains(&d);
                if fits(m, d) {
                    self.coming(m, d)
                } else if fits(d, m) {
                    self.coming(d, m)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    /// Una fecha dicha de cualquier forma.
    fn date(&self, i: usize) -> Option<(usize, When)> {
        let today = self.how.today;
        let at = |n: usize, d: Day| Some((n, When::Day(d)));
        let simple: [(&[&str], Day); 4] = [
            (
                &[
                    "pasado mañana",
                    "day after tomorrow",
                    "the day after tomorrow",
                ],
                2,
            ),
            (&["mañana", "tomorrow", "tmrw", "tomorow"], 1),
            (&["hoy", "today"], 0),
            (&["ayer", "yesterday"], -1),
        ];
        for (words, by) in simple {
            if let Some(n) = self.is(i, words) {
                return at(n, today + by);
            }
        }
        if self.w(i).len() > 3 {
            if let Some(d) = self.numbers(self.w(i)) {
                return at(1, d);
            }
        } else if let Some(d) = self.numbers(self.w(i)) {
            // «1/2 kilo» es una fracción; «el 1/2» y «5/3» son fechas.
            if self.w(i) != "1/2" || i > 0 && matches!(self.w(i - 1), "el" | "on") {
                return at(1, d);
            }
        }
        // «12 de marzo de 2027», «1° de mayo», «march 12th, 2027».
        let marks = ["st", "nd", "rd", "th", "°", "º", "ro", "er"];
        let named = |m: i32, d: i32, k: usize| {
            let (n, when) = match self.year(i + k) {
                Some((n, y)) => (n, real(y, m, d)?),
                None => (0, self.coming(m, d)?),
            };
            Some((k + n, When::Day(when)))
        };
        let first = self.is(i, &["primero", "first"]).map(|_| 1);
        if let Some(d) = self.digits(i).or(first) {
            let k = 1 + self.skip(i + 1, &marks);
            let k = k + self.skip(i + k, &["de", "of", "-"]);
            if let Some(m) = self.month(i + k) {
                return named(m, d, k + 1);
            }
        }
        if let (Some(m), Some(d)) = (self.month(i), self.digits(i + 1)) {
            if d <= 31 {
                let k = 2 + self.skip(i + 2, &marks);
                return named(m, d, k);
            }
        }
        // «Este viernes», «próximo lunes», «viernes que viene», «next friday».
        let next = self.is(i, &["proximo", "proxima", "next"]).unwrap_or(0);
        let this = self.is(i, &["este", "this", "coming"]).unwrap_or(0);
        if let Some(d) = self.weekday(i + next + this) {
            let n = next + this + 1;
            let after = [
                "de la semana que viene",
                "de la proxima semana",
                "next week",
            ];
            if let Some(k) = self.is(i + n, &after) {
                return Some((n + k, When::Week(d, true)));
            }
            let k = self.skip(i + n, &["que viene", "proximo"]);
            return Some((n + k, When::Week(d, self.w(i) == "next")));
        }
        let ahead: [(&[&str], When); 5] = [
            (
                &[
                    "la semana que viene",
                    "semana que viene",
                    "la proxima semana",
                    "proxima semana",
                ],
                When::Week(0, true),
            ),
            (&["next week"], When::Week(0, true)),
            (
                &[
                    "el mes que viene",
                    "mes que viene",
                    "el proximo mes",
                    "proximo mes",
                    "next month",
                ],
                When::Day(add_months(today, 1)),
            ),
            (
                &[
                    "el año que viene",
                    "año que viene",
                    "el proximo año",
                    "next year",
                ],
                When::Day(add_months(today, 12)),
            ),
            (&["next weekend"], When::Week(5, true)),
        ];
        for (words, when) in ahead {
            if let Some(n) = self.is(i, words) {
                return Some((n, when));
            }
        }
        // «El 5», «the 5th», «día 5»: solo si lo que sigue no es una cosa que se cuenta.
        let lead = self.is(i, &["el dia", "dia", "el", "on the", "the"])?;
        let d = self.digits(i + lead).filter(|d| (1..=31).contains(d))?;
        let mark = self.skip(i + lead + 1, &marks);
        // «El 12 de marzo» se lee entero, desde el número.
        let after = i + lead + 1 + mark;
        if self
            .month(after + self.skip(after, &["de", "of", "-"]))
            .is_some()
        {
            return None;
        }
        let english = matches!(self.w(i), "on" | "the");
        if english && mark == 0 || !self.free(i + lead + 1 + mark) {
            return None;
        }
        let (y, m, _) = date(today);
        let fits = |by: i32| {
            let (y, m, _) = date(add_months(day(y, m, 1), by));
            real(y, m, d).filter(|at| *at >= today)
        };
        at(lead + 1 + mark, (0..12).find_map(fits)?)
    }
    /// Después de esto no viene un sustantivo: el número era un día o una hora.
    fn free(&self, i: usize) -> bool {
        const FINE: [&str; 30] = [
            "", "a", "al", "at", "@", "en", "in", "on", "con", "with", "de", "from", "to", "por",
            "para", "for", "y", "and", "-", "hasta", "until", "cada", "every", "todo", "all",
            "tomorrow", "mañana", "hoy", "today", "sin",
        ];
        let w = self.w(i);
        FINE.contains(&w)
            || w.starts_with('#')
            || w.starts_with(|c: char| c.is_ascii_digit())
            || self.weekday(i).is_some()
            || self.month(i).is_some()
            || self.number(i).is_some()
    }
    fn dated(&mut self, i: usize) -> Option<(usize, Kind)> {
        let ends = [
            "al", "a", "to", "hasta", "until", "-", "through", "thru", "till",
        ];
        // «Del 12 al 15 de marzo», «march 12-15».
        let lead = self.skip(i, &["del", "de", "from", "entre el"]);
        let numbers = |w: &str| -> Option<(i32, i32)> {
            let (a, b) = w.split_once('-')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        };
        let pair = match self.digits(i + lead) {
            Some(a) => {
                let k = 1 + self.skip(i + lead + 1, &ends);
                let k = k + self.skip(i + lead + k, &["el"]);
                let b = self.digits(i + lead + k).filter(|_| k > 1);
                b.map(|b| (k + 1, a, b))
            }
            None => numbers(self.w(i + lead)).map(|(a, b)| (1, a, b)),
        };
        if let (Some((k, a, b)), None) = (pair, self.day) {
            let k = lead + k;
            let of = self.skip(i + k, &["de", "of"]);
            if let Some(m) = self.month(i + k + of).filter(|_| a < b) {
                let (n, y) = self
                    .year(i + k + of + 1)
                    .map_or((0, None), |y| (y.0, Some(y.1)));
                let first = match y {
                    Some(y) => real(y, m, a)?,
                    None => self.coming(m, a)?,
                };
                self.day = Some(When::Day(first));
                self.last = Some(When::Day(real(date(first).0, m, b)?));
                return Some((k + of + 1 + n, Kind::Date));
            }
        }
        if let (Some(m), Some((a, b))) = (self.month(i), numbers(self.w(i + 1))) {
            if a < b && self.day.is_none() {
                let first = self.coming(m, a)?;
                self.day = Some(When::Day(first));
                self.last = Some(When::Day(real(date(first).0, m, b)?));
                return Some((2, Kind::Date));
            }
        }
        if let Some(n) = self.part(i) {
            return Some((n, Kind::Time));
        }
        let weekend = [
            "este fin de semana",
            "el fin de semana",
            "this weekend",
            "the weekend",
        ];
        if let (Some(n), None) = (self.is(i, &weekend), self.day) {
            let sat = week_start(self.how.today, 0) + 5;
            self.day = Some(When::Day(sat.max(self.how.today)));
            self.last = Some(When::Day(sat + 1));
            return Some((n, Kind::Date));
        }
        let (n, when) = match self.date(i) {
            Some(d) => d,
            None => {
                // «En marzo»: el primero.
                let n = self.is(i, &["en", "in"])?;
                let m = self.month(i + n)?;
                let year = self.year(i + n + 1);
                let (y, now, _) = date(self.how.today);
                let y = year.map_or(if m < now { y + 1 } else { y }, |y| y.1);
                let at = day(y, m, 1).max(self.how.today);
                (n + 1 + year.map_or(0, |y| y.0), When::Day(at))
            }
        };
        if self.day.is_some() {
            // Dos fechas sueltas: la segunda no se adivina.
            return None;
        }
        self.day = Some(when);
        let to = self.skip(i + n, &ends);
        let the = self.skip(i + n + to, &["el", "the"]);
        if to > 0 {
            if let Some((k, last)) = self.date(i + n + to + the) {
                if self.clock(i + n + to + the, false).is_none() {
                    self.last = Some(last);
                    return Some((n + to + the + k, Kind::Date));
                }
            }
        }
        Some((n, Kind::Date))
    }
    /// «A la tarde», «esta noche»: de qué parte del día se habla.
    fn part(&mut self, i: usize) -> Option<usize> {
        let of = |w: &str| match w {
            "mañana" | "morning" | "madrugada" => Some(Part::Morning),
            "mediodia" | "noon" => Some(Part::Noon),
            "tarde" | "tardecita" | "afternoon" => Some(Part::Afternoon),
            "noche" | "evening" | "night" | "tardenoche" => Some(Part::Night),
            _ => None,
        };
        let now = self.is(i, &["esta", "this"]);
        if let (Some(n), Some(p)) = (now, of(self.w(i + 1))) {
            self.part = Some(p);
            self.day.get_or_insert(When::Day(self.how.today));
            return Some(n + 1);
        }
        if self.is(i, &["tonight"]).is_some() {
            self.part = Some(Part::Night);
            self.day.get_or_insert(When::Day(self.how.today));
            return Some(1);
        }
        let lead = ["a la", "por la", "de la", "en la", "in the", "at", "al"];
        let n = self.is(i, &lead);
        let bare = i > 0 && self.words[i - 1].kind == Some(Kind::Date);
        let n = n.or(bare.then_some(0))?;
        let p = of(self.w(i + n))?;
        // «Mañana» sola es el día, no la parte.
        if n == 0 && self.w(i) == "mañana" || self.w(i) == "at" && p != Part::Night {
            return None;
        }
        self.part = Some(p);
        Some(n + 1)
    }
    /// Una hora. Un número solo cuenta si antes se dijo «a las».
    fn clock(&self, i: usize, loose: bool) -> Option<(usize, Hour)> {
        let sure = |at: i64| Hour { at, vague: false };
        if self.is(i, &["mediodia", "noon", "midday"]).is_some() {
            return Some((1, sure(12 * 3600)));
        }
        if self.is(i, &["medianoche", "midnight"]).is_some() {
            return Some((1, sure(DAY)));
        }
        let spoken: [(&[&str], i64); 3] = [
            (&["half past"], 30),
            (&["quarter past", "a quarter past"], 15),
            (&["quarter to", "a quarter to"], -15),
        ];
        for (words, minutes) in spoken {
            if let Some(n) = self.is(i, words) {
                let h = self.number(i + n).filter(|h| (1..=12).contains(h))?;
                let at = i64::from(h) * 3600 + minutes * 60;
                return self.half(i, n + 1, at, true);
            }
        }
        let w = self.w(i);
        let ends = ["h", "hs", "hrs", "horas", "o'clock", "en punto"];
        let half = |i: usize| matches!(self.w(i), "am" | "pm");
        if let Some((h, m)) = w.split_once([':', '.']) {
            let dot = !w.contains(':');
            let tail = self.is(i + 1, &["h", "hs", "hrs"]);
            if dot && !loose && tail.is_none() && !half(i + 1) || m.len() != 2 || h.len() > 2 {
                return None;
            }
            let (hour, minute) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
            if hour > 24 || minute > 59 || hour == 24 && minute > 0 {
                return None;
            }
            // «07:30» ya dice que es de mañana.
            let vague = !h.starts_with('0') && hour < 12;
            let at = hour * 3600 + minute * 60;
            return self.half(i, 1 + tail.unwrap_or(0), at, vague);
        }
        let written = find(&NUMBERS, w).filter(|_| loose && !matches!(w, "un" | "a" | "an"));
        let h = i64::from(self.digits(i).filter(|_| w.len() < 3).or(written)?);
        if h > 24 {
            return None;
        }
        let at = h * 3600;
        let vague = h < 12 && h > 0;
        if half(i + 1) {
            return self.half(i, 1, at, vague);
        }
        // «15h30» y «15 hs».
        let tail = self.is(i + 1, &ends);
        if let (Some(1), Some(m)) = (tail, self.digits(i + 2)) {
            let own = self.w(i + 1) == "h" && self.w(i + 2).len() == 2;
            let joined = self.words[i + 1].to == self.words[i + 2].from;
            if own && joined && m < 60 && (loose || h >= 7) {
                return self.half(i, 3, at + i64::from(m) * 60, vague);
            }
        }
        if let Some(n) = tail {
            // «3 h» dura tres horas; «15 h» es la hora.
            let long = matches!(self.w(i + 1), "h" | "hs" | "hrs" | "horas") && h < 7;
            if !long || loose {
                return self.half(i, 1 + n, at, vague);
            }
            return None;
        }
        if !loose {
            return None;
        }
        // «A las 7 y media», «menos cuarto».
        let (n, minutes) = match self.w(i + 1) {
            "y" | "menos" => {
                let less = self.w(i + 1) == "menos";
                let m = match self.w(i + 2) {
                    "media" if !less => 30,
                    "cuarto" => 15,
                    _ => {
                        let m = self.number(i + 2).filter(|m| *m > 4 && *m < 60);
                        m.filter(|_| self.free(i + 3) || self.w(i + 3) == "de")
                            .unwrap_or(0)
                    }
                };
                (if m > 0 { 3 } else { 1 }, if less { -m } else { m })
            }
            _ => (1, 0),
        };
        self.half(i, n, at + i64::from(minutes) * 60, vague)
    }
    /// Lo que aclara de qué mitad del día es.
    fn half(&self, i: usize, n: usize, at: i64, vague: bool) -> Option<(usize, Hour)> {
        let done = |k: usize, pm: Option<bool>| {
            let noon = (12 * 3600..13 * 3600).contains(&at);
            let at = match pm {
                Some(true) if at < 12 * 3600 => at + 12 * 3600,
                Some(false) if noon => at - 12 * 3600,
                _ => at,
            };
            let vague = vague && pm.is_none();
            Some((n + k, Hour { at, vague }))
        };
        let early = [
            "am",
            "de la mañana",
            "de la madrugada",
            "in the morning",
            "por la mañana",
            "a la mañana",
        ];
        let late = [
            "pm",
            "de la tarde",
            "de la noche",
            "in the afternoon",
            "in the evening",
            "at night",
            "por la tarde",
            "por la noche",
            "a la tarde",
            "a la noche",
        ];
        if let Some(k) = self.is(i + n, &early) {
            return done(k, Some(false));
        }
        if let Some(k) = self.is(i + n, &late) {
            return done(k, Some(true));
        }
        done(0, None)
    }
    fn hours(&mut self, i: usize) -> Option<(usize, Kind)> {
        if self.hour.is_some() {
            return None;
        }
        // «De 15 a 16:30», «3-5pm», «between 3 and 5».
        let lead = self.skip(i, &["de", "desde", "from", "entre", "between"]);
        let the = self.skip(i + lead, &["a las", "a la", "las", "la", "at"]);
        let from = i + lead + the;
        let w = self.w(from);
        if let Some((a, b)) = w.split_once('-') {
            let one = |t: &str| -> Option<Hour> {
                let (h, m) = t.split_once(':').unwrap_or((t, "0"));
                let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
                (h < 25 && m < 60).then_some(Hour {
                    at: h * 3600 + m * 60,
                    vague: h < 12 && h > 0 && !t.starts_with('0'),
                })
            };
            if let (Some(a), Some(b)) = (one(a), one(b)) {
                let (n, last) = self.half(from, 1, b.at, b.vague)?;
                let tail = self.skip(from + n, &["h", "hs", "hrs"]);
                if lead + the > 0 || w.contains(':') || tail > 0 || n > 1 {
                    self.pair(a, last, n > 1);
                    return Some((lead + the + n + tail, Kind::Time));
                }
            }
        }
        let first = self.clock(from, lead + the > 0);
        // «3 a 5pm»: el primero se entiende por el segundo.
        let bare = first.or_else(|| self.clock(from, true).filter(|c| c.0 == 1));
        if let Some((n, a)) = bare {
            let to = ["a", "to", "hasta", "till", "until", "-", "y", "and", "al"];
            let to = self.skip(from + n, &to);
            let mid = to + self.skip(from + n + to, &["las", "la", "el"]);
            if to > 0 {
                let said = lead > 0 || first.is_some();
                let and = matches!(self.w(from + n), "y" | "and");
                if let Some((k, b)) = self.clock(from + n + mid, true) {
                    let end = from + n + mid + k;
                    let clear = self.w(from + n + mid).contains(':') || k > 1;
                    let fine = clear || said && self.free(end);
                    if fine && (!and || matches!(self.w(i), "entre" | "between")) {
                        self.pair(a, b, !b.vague && b.at >= 12 * 3600);
                        return Some((end - i, Kind::Time));
                    }
                }
            }
        }
        let the = self.skip(
            i,
            &["a las", "a la", "a eso de las", "at", "@", "las", "tipo"],
        );
        let (n, hour) = self.clock(i + the, the > 0)?;
        if the > 0 && n == 1 && self.digits(i + the).is_some() && !self.free(i + the + n) {
            // «A las 3 empresas» no es una hora; «at 5 Main St», tampoco.
            return None;
        }
        self.hour = Some(hour);
        Some((the + n, Kind::Time))
    }
    fn pair(&mut self, mut a: Hour, b: Hour, late: bool) {
        // «3 a 5pm» son las 15; «11 a 1pm», las 11.
        if late && a.vague && a.at + 12 * 3600 < b.at {
            a.at += 12 * 3600;
            a.vague = false
        } else if late {
            a.vague = false
        }
        self.hour = Some(a);
        self.until = Some(b)
    }
    /// «Una hora», «1h30», «hora y media», «90 min», «2 horas y media».
    fn long(&self, i: usize) -> Option<(usize, i64)> {
        let fixed: [(&[&str], i64); 5] = [
            (
                &[
                    "una hora y media",
                    "hora y media",
                    "an hour and a half",
                    "hour and a half",
                ],
                5400,
            ),
            (
                &["media hora", "half an hour", "half hour", "half a hour"],
                1800,
            ),
            (&["tres cuartos de hora"], 2700),
            (
                &["un cuarto de hora", "cuarto de hora", "a quarter hour"],
                900,
            ),
            (&["one and a half hours"], 5400),
        ];
        for (words, long) in fixed {
            if let Some(n) = self.is(i, words) {
                return Some((n, long));
            }
        }
        let w = self.w(i);
        let hour = |i: usize| {
            self.is(
                i,
                &["horas", "hora", "h", "hs", "hrs", "hr", "hours", "hour"],
            )
        };
        let minute = |i: usize| {
            self.is(
                i,
                &["minutos", "minuto", "min", "mins", "minutes", "minute", "m"],
            )
        };
        if let Some((a, b)) = w.split_once([',', '.']) {
            let (a, b) = (a.parse::<i64>().ok()?, b.parse::<i64>().ok()?);
            return (a < 100 && b < 10 && hour(i + 1).is_some()).then_some((2, a * 3600 + b * 360));
        }
        let n = i64::from(self.number(i)?);
        if n > 2000 {
            return None;
        }
        if let Some(k) = hour(i + 1) {
            let total = n.min(1000) * 3600;
            let at = i + 1 + k;
            if let Some(k2) = self.is(at, &["y media", "and a half"]) {
                return Some((1 + k + k2, total + 1800));
            }
            let and = self.skip(at, &["y", "and"]);
            if let Some(m) = self.digits(at + and).filter(|m| *m < 60) {
                let joined = self.words[at - 1].to == self.words[at + and].from;
                match minute(at + and + 1) {
                    Some(k3) => return Some((1 + k + and + 1 + k3, total + i64::from(m) * 60)),
                    None if joined => return Some((2 + k, total + i64::from(m) * 60)),
                    None => {}
                }
            }
            return Some((1 + k, total));
        }
        if minute(i + 1).is_some() {
            return Some((2, n * 60));
        }
        match self.w(i + 1) {
            "dia" | "dias" | "day" | "days" => Some((2, n * DAY)),
            "semana" | "semanas" | "week" | "weeks" => Some((2, n * 7 * DAY)),
            _ => None,
        }
    }
    fn lasts(&mut self, i: usize) -> Option<(usize, Kind)> {
        if self.out.long.is_some() || self.until.is_some() {
            return None;
        }
        let lead = self.skip(i, &["por", "durante", "for", "dura", "de", "of"]);
        let (n, long) = self.long(i + lead)?;
        // «Un día» suelto no es una duración.
        if long >= DAY && (lead == 0 || matches!(self.w(i), "de" | "of")) {
            return None;
        }
        self.out.long = Some(long);
        Some((lead + n, Kind::Time))
    }
    /// Se busca al final: dónde es lo que sigue a «en», «at» o «@».
    fn place(&mut self) {
        let stop = ["con", "with", "para", "sobre", "about", "y", "and", "por"];
        for i in 0..self.words.len() {
            let w = self.w(i);
            if !matches!(w, "en" | "at" | "in" | "@") {
                continue;
            }
            let before = if i > 0 { self.w(i - 1) } else { "" };
            let verb = [
                "check", "sign", "log", "drop", "fill", "look", "checking", "pensar",
            ];
            if verb.contains(&before) {
                continue;
            }
            let run = (i + 1..self.words.len()).take_while(|k| {
                let w = self.w(*k);
                !w.is_empty() && !stop.contains(&w) && !matches!(w, "en" | "@")
            });
            let n = run.count();
            if n == 0 {
                continue;
            }
            let (from, to) = (self.words[i + 1].from, self.words[i + n].to);
            self.out.place = self.text[from..to].trim().into();
            self.mark(i, n + 1, Kind::Place);
            return;
        }
    }
    fn settle(&self, when: When, passed: bool) -> Day {
        let today = self.how.today;
        match when {
            When::Day(d) => d,
            When::Week(d, true) => week_start(today, 0) + 7 + d,
            When::Week(d, false) => {
                let by = (d - weekday(today)).rem_euclid(7);
                today + if by == 0 && passed { 7 } else { by }
            }
        }
    }
    fn finish(mut self) -> Heard {
        // «Cumple de Ana 12 de marzo»: todos los años.
        let yearly = [
            "cumple",
            "cumpleaños",
            "birthday",
            "bday",
            "aniversario",
            "anniversary",
        ];
        let party = self.words.iter().any(|w| yearly.contains(&w.low.as_str()));
        let dated = matches!(self.day, Some(When::Day(_)));
        if party && dated && self.hour.is_none() && self.out.rule.is_none() {
            self.out.rule = Some(Rule::new(Freq::Yearly))
        }
        if self.run {
            let list = std::mem::take(&mut self.list);
            if self.hour.is_some() || self.part.is_some() || self.out.rule.is_some() {
                self.weekly(&list, 1)
            } else {
                let first = self.settle(When::Week(list[0], false), true);
                self.day = Some(When::Day(first));
                self.last = Some(When::Day(first + list.len() as Day - 1))
            }
        }
        if self.day.is_some() || self.hour.is_some() || self.out.rule.is_some() {
            self.place()
        }
        self.pick_hour();
        self.pick_day();
        self.title();
        let mut spans: Vec<(Range<usize>, Kind)> = vec![];
        for w in &self.words {
            let Some(kind) = w.kind else { continue };
            match spans.last_mut() {
                Some((r, k)) if *k == kind && self.text[r.end..w.from].trim().is_empty() => {
                    r.end = w.to
                }
                _ => spans.push((w.from..w.to, kind)),
            }
        }
        self.out.spans = spans;
        self.out
    }
    fn pick_hour(&mut self) {
        let early = [
            "desayuno",
            "breakfast",
            "gym",
            "gimnasio",
            "correr",
            "run",
            "running",
        ];
        let late = [
            "cena", "dinner", "cine", "party", "fiesta", "after", "drinks", "asado",
        ];
        let says = |list: &[&str]| self.words.iter().any(|w| list.contains(&w.low.as_str()));
        let (early, late) = (says(&early), says(&late));
        let noon = 12 * 3600;
        let known = |h: Hour| -> i64 {
            if !h.vague {
                return h.at;
            }
            let pm = match self.part {
                Some(Part::Morning) => false,
                Some(Part::Noon) => h.at < 5 * 3600,
                Some(_) => true,
                None if h.at < 7 * 3600 => !(early && h.at >= 5 * 3600),
                None => late && h.at >= 7 * 3600,
            };
            h.at + if pm { noon } else { 0 }
        };
        let first = self.hour.map(known);
        let first = first.map(|at| {
            // «Hoy a las 9», dicho a las 14, son las 21.
            let today = self.day == Some(When::Day(self.how.today));
            let vague = self.hour.is_some_and(|h| h.vague);
            let turn = today && vague && at < self.how.now && at + noon > self.how.now;
            at + if turn && at < noon { noon } else { 0 }
        });
        let first = first.or(match self.part {
            _ if self.out.whole => None,
            Some(Part::Morning) => Some(9 * 3600),
            Some(Part::Noon) => Some(noon),
            Some(Part::Afternoon) => Some(15 * 3600),
            Some(Part::Night) => Some(20 * 3600),
            None => None,
        });
        let Some(at) = first.filter(|_| !self.out.whole) else {
            return;
        };
        self.out.clock = Some(at);
        if let Some(b) = self.until {
            // El final es la primera hora que se lea así después del principio.
            let mut end = b.at;
            if b.vague && end <= at && end + noon > at {
                end += noon
            }
            if end <= at {
                end += DAY
            }
            self.out.long = Some(end - at)
        }
        // «A medianoche» es la del día siguiente.
        if at >= DAY {
            self.out.clock = Some(at - DAY);
            let d = self.day.unwrap_or(When::Day(self.how.today));
            self.day = Some(When::Day(self.settle(d, false) + 1))
        }
    }
    fn pick_day(&mut self) {
        let (today, now) = (self.how.today, self.how.now);
        let passed = self.out.clock.is_none_or(|c| c <= now);
        let base = self.day.map(|d| self.settle(d, passed));
        let from = base.unwrap_or(today + i32::from(self.out.clock.is_some() && passed));
        if let Some(last) = self.last {
            let last = match last {
                // El viernes de un tramo es el que sigue al principio.
                When::Week(d, _) => from + (d - weekday(from)).rem_euclid(7),
                When::Day(d) => d,
            };
            self.out.last = Some(last).filter(|l| *l > from && l - from < 3000)
        }
        let end = self.end.map(|e| match e {
            When::Week(d, false) => from + (d - weekday(from) - 1).rem_euclid(7) + 1,
            e => self.settle(e, true),
        });
        if let Some(r) = &mut self.out.rule {
            let from = if base.is_none() && r.freq == Freq::Yearly {
                today
            } else {
                from
            };
            let first = r.next_day(from);
            self.out.day = Some(first);
            r.end = match (self.times, end) {
                (Some(n), _) => End::Count(n.min(5000)),
                (_, Some(d)) if d >= first => End::Day(d),
                _ => End::Never,
            };
            // «Cada lunes por 10 semanas»: eso no dura el evento, dura la serie.
            if let Some(long) = self.out.long.filter(|l| *l >= DAY) {
                if r.end == End::Never {
                    r.end = End::Day(first + (long / DAY) as Day - 1);
                    self.out.long = None
                }
            }
            // Un solo día de la semana ya lo dice el comienzo.
            if r.freq == Freq::Weekly && r.days.len() == 1 {
                r.days.clear()
            }
            return;
        }
        self.out.day = match base {
            Some(d) => Some(d),
            None if self.out.clock.is_some() => Some(from),
            None if self.out.whole => Some(today),
            None => end.map(|_| today),
        };
        if let (Some(d), Some(e), None) = (self.out.day, end, self.out.last) {
            self.out.last = Some(e).filter(|e| *e > d && e - d < 3000)
        }
    }
    fn title(&mut self) {
        let mut rest = String::new();
        let mut from = 0;
        for w in self.words.iter().filter(|w| w.kind.is_some()) {
            rest.push_str(&self.text[from..w.from]);
            rest.push(' ');
            from = w.to
        }
        rest.push_str(&self.text[from..]);
        let signs = |w: &&str| !w.chars().all(|c| ",;.:-–—()&".contains(c));
        let words: Vec<&str> = rest.split_whitespace().filter(signs).collect();
        let title = words.join(" ");
        let title = title.trim_matches([',', ';', '-', ' ', ':']).to_owned();
        let title = if title.is_empty() && !self.out.place.is_empty() {
            std::mem::take(&mut self.out.place)
        } else {
            title
        };
        // Empieza con mayúscula, salvo que la primera palabra ya tenga alguna.
        let first = title.split(' ').next().unwrap_or("");
        let mut letters = title.chars();
        self.out.title = match letters.next() {
            Some(c) if !first.chars().any(char::is_uppercase) => {
                c.to_uppercase().chain(letters).collect()
            }
            _ => title,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::time::clock_of;
    /// Miércoles 30 de diciembre de 2026, 14:00.
    fn how() -> Sense {
        Sense {
            today: day(2026, 12, 30),
            now: 14 * 3600,
            day_first: true,
        }
    }
    /// «Título | fecha hora | minutos | repetición | lugar».
    fn told(text: &str, how: Sense) -> String {
        let h = hear(text, how);
        let e = h.event(&how, &Zone::Utc, None);
        let (y, m, d) = date(super::super::time::day_of(e.start));
        let when = match (h.timed(), e.whole) {
            (false, _) => "?".into(),
            (_, true) => format!("{y}-{m:02}-{d:02}"),
            _ => {
                let c = clock_of(e.start) / 60;
                format!("{y}-{m:02}-{d:02} {:02}:{:02}", c / 60, c % 60)
            }
        };
        let long = match e.whole {
            true => format!("{}d", e.long / DAY),
            false => format!("{}", e.long / 60),
        };
        let rule = e.rule.map_or("-".into(), |r| r.write());
        format!("{} | {when} | {long} | {rule} | {}", e.title, e.place)
            .trim_end()
            .into()
    }
    fn all(list: &[(&str, &str)]) {
        let wrong: Vec<String> = list
            .iter()
            .filter_map(|(text, want)| {
                let got = told(text, how());
                (got != *want).then(|| format!("«{text}»\n   dio {got}\n quería {want}"))
            })
            .collect();
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"))
    }
    #[test]
    fn spanish_phrases() {
        all(&[
            (
                "Dentista mañana 15:30 una hora en Pocitos",
                "Dentista | 2026-12-31 15:30 | 60 | - | Pocitos",
            ),
            (
                "Gym lunes y miércoles 7am",
                "Gym | 2027-01-04 07:00 | 60 | FREQ=WEEKLY;BYDAY=MO,WE |",
            ),
            (
                "Dentista el 12 de marzo 15:30",
                "Dentista | 2027-03-12 15:30 | 60 | - |",
            ),
            (
                "Obra el 5 de enero de 2028 a las 20",
                "Obra | 2028-01-05 20:00 | 60 | - |",
            ),
            (
                "cumple de Ana 12 de marzo cada año",
                "Cumple de Ana | 2027-03-12 | 1d | FREQ=YEARLY |",
            ),
            (
                "cumple de Ana 12 de marzo",
                "Cumple de Ana | 2027-03-12 | 1d | FREQ=YEARLY |",
            ),
            ("entrega el 5/3", "Entrega | 2027-03-05 | 1d | - |"),
            (
                "Reunión con Leo hoy a las 5 y media",
                "Reunión con Leo | 2026-12-30 17:30 | 60 | - |",
            ),
            (
                "cena con Sofi el viernes a las 9",
                "Cena con Sofi | 2027-01-01 21:00 | 60 | - |",
            ),
            (
                "Almuerzo mañana a la 1",
                "Almuerzo | 2026-12-31 13:00 | 60 | - |",
            ),
            (
                "Clase de 18 a 19:30 los martes",
                "Clase | 2027-01-05 18:00 | 90 | FREQ=WEEKLY |",
            ),
            (
                "Vacaciones del 12 al 25 de enero",
                "Vacaciones | 2027-01-12 | 14d | - |",
            ),
            (
                "Expensas el 10 de cada mes",
                "Expensas | 2027-01-10 | 1d | FREQ=MONTHLY;BYMONTHDAY=10 |",
            ),
            (
                "Asamblea el segundo martes de cada mes 19hs",
                "Asamblea | 2027-01-12 19:00 | 60 | FREQ=MONTHLY;BYDAY=2TU |",
            ),
            (
                "cierre último viernes de cada mes",
                "Cierre | 2027-01-29 | 1d | FREQ=MONTHLY;BYDAY=-1FR |",
            ),
            (
                "Pasear al perro todos los días 8:00",
                "Pasear al perro | 2026-12-31 08:00 | 60 | FREQ=DAILY |",
            ),
            (
                "riego cada 3 días a las 20",
                "Riego | 2026-12-30 20:00 | 60 | FREQ=DAILY;INTERVAL=3 |",
            ),
            (
                "Terapia cada 2 semanas los jueves 16 hs",
                "Terapia | 2026-12-31 16:00 | 60 | FREQ=WEEKLY;INTERVAL=2 |",
            ),
            (
                "Estudiar de lunes a viernes de 9 a 11",
                "Estudiar | 2026-12-31 09:00 | 120 | FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR |",
            ),
            (
                "Congreso lunes a miércoles en Salto",
                "Congreso | 2027-01-04 | 3d | - | Salto",
            ),
            (
                "Llamar al banco en 2 horas",
                "Llamar al banco | 2026-12-30 16:00 | 60 | - |",
            ),
            (
                "Pagar la luz en 3 días",
                "Pagar la luz | 2027-01-02 | 1d | - |",
            ),
            (
                "Vuelo pasado mañana 6:45 en Carrasco",
                "Vuelo | 2027-01-01 18:45 | 60 | - | Carrasco",
            ),
            (
                "Vuelo pasado mañana 06:45 3h",
                "Vuelo | 2027-01-01 06:45 | 180 | - |",
            ),
            (
                "Médico el próximo lunes a las 10 de la mañana",
                "Médico | 2027-01-04 10:00 | 60 | - |",
            ),
            ("Cine esta noche", "Cine | 2026-12-30 20:00 | 60 | - |"),
            (
                "Feria mañana a la mañana",
                "Feria | 2026-12-31 09:00 | 60 | - |",
            ),
            (
                "Yoga martes y jueves 18:30 hasta el 30 de junio",
                "Yoga | 2026-12-31 18:30 | 60 | FREQ=WEEKLY;UNTIL=20270630;BYDAY=TU,TH |",
            ),
            (
                "Curso los sábados a las 10 por 8 semanas",
                "Curso | 2027-01-02 10:00 | 60 | FREQ=WEEKLY;UNTIL=20270226 |",
            ),
            (
                "Kinesiología lunes 15h 10 veces",
                "Kinesiología | 2027-01-04 15:00 | 60 | - |",
            ),
            (
                "Kinesiología los lunes 15h 10 veces",
                "Kinesiología | 2027-01-04 15:00 | 60 | FREQ=WEEKLY;COUNT=10 |",
            ),
            (
                "Mudanza 1° de mayo todo el día",
                "Mudanza | 2027-05-01 | 1d | - |",
            ),
            (
                "Taller el 15 a las 18:00 dos horas y media",
                "Taller | 2027-01-15 18:00 | 150 | - |",
            ),
            ("comprar pan", "Comprar pan | ? | 1d | - |"),
            (
                "El Greco en el museo el domingo 11:00",
                "El Greco | 2027-01-03 11:00 | 60 | - | el museo",
            ),
            (
                "Alquiler cada mes el día 5",
                "Alquiler | 2027-01-05 | 1d | FREQ=MONTHLY;BYMONTHDAY=5 |",
            ),
            (
                "Fútbol domingos 21",
                "Fútbol 21 | 2027-01-03 | 1d | FREQ=WEEKLY |",
            ),
            (
                "Fin de año 31/12/2026 a medianoche",
                "Fin de año | 2027-01-01 00:00 | 60 | - |",
            ),
            (
                "Examen 2027-02-17 9:15",
                "Examen | 2027-02-17 09:15 | 60 | - |",
            ),
            ("Playa el fin de semana", "Playa | 2027-01-02 | 2d | - |"),
        ])
    }
    #[test]
    fn english_phrases() {
        all(&[
            (
                "Party on the 12th of March 8pm",
                "Party | 2027-03-12 20:00 | 60 | - |",
            ),
            (
                "Lunch with Sam Friday 1pm",
                "Lunch with Sam | 2027-01-01 13:00 | 60 | - |",
            ),
            (
                "Dentist tomorrow at 3:30pm for 45 minutes at Main Clinic",
                "Dentist | 2026-12-31 15:30 | 45 | - | Main Clinic",
            ),
            (
                "Gym mondays and wednesdays 7am",
                "Gym | 2027-01-04 07:00 | 60 | FREQ=WEEKLY;BYDAY=MO,WE |",
            ),
            (
                "Ana's birthday March 12",
                "Ana's birthday | 2027-03-12 | 1d | FREQ=YEARLY |",
            ),
            (
                "Team sync every weekday at 9:15am 15 min",
                "Team sync | 2026-12-31 09:15 | 15 | FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR |",
            ),
            (
                "Book club last thursday of every month 7pm",
                "Book club | 2026-12-31 19:00 | 60 | FREQ=MONTHLY;BYDAY=-1TH |",
            ),
            (
                "Rent the 1st of every month",
                "Rent | 2027-01-01 | 1d | FREQ=MONTHLY;BYMONTHDAY=1 |",
            ),
            (
                "Trip to Rome March 12-15",
                "Trip to Rome | 2027-03-12 | 4d | - |",
            ),
            (
                "Workshop from 3 to 5pm tomorrow",
                "Workshop | 2026-12-31 15:00 | 120 | - |",
            ),
            (
                "Interview 11-1pm on monday",
                "Interview | 2027-01-04 11:00 | 120 | - |",
            ),
            ("Call mom tonight", "Call mom | 2026-12-30 20:00 | 60 | - |"),
            ("Pay taxes in 2 weeks", "Pay taxes | 2027-01-13 | 1d | - |"),
            (
                "Stand up in 20 minutes",
                "Stand up | 2026-12-30 14:20 | 60 | - |",
            ),
            (
                "Dinner at Mario's next friday at 8",
                "Dinner | 2027-01-08 20:00 | 60 | - | Mario's",
            ),
            (
                "1:1 with Kim every other tuesday 2pm half an hour",
                "1:1 with Kim | 2027-01-05 14:00 | 30 | FREQ=WEEKLY;INTERVAL=2 |",
            ),
            (
                "Water plants every 3 days",
                "Water plants | 2026-12-30 | 1d | FREQ=DAILY;INTERVAL=3 |",
            ),
            (
                "Movie saturday half past 8 in the evening",
                "Movie | 2027-01-02 20:30 | 60 | - |",
            ),
            (
                "Conference March 3rd, 2027 all day",
                "Conference | 2027-03-03 | 1d | - |",
            ),
            (
                "Yoga every tuesday until june 30 at 6pm",
                "Yoga | 2027-01-05 18:00 | 60 | FREQ=WEEKLY;UNTIL=20270630 |",
            ),
            ("Review friday noon", "Review | 2027-01-01 12:00 | 60 | - |"),
            (
                "Sign in demo monday 10 a.m.",
                "Sign in demo | 2027-01-04 10:00 | 60 | - |",
            ),
            (
                "Daily standup 9:30am",
                "Daily standup | 2026-12-31 09:30 | 60 | - |",
            ),
            ("Buy milk", "Buy milk | ? | 1d | - |"),
        ])
    }
    #[test]
    fn dates_follow_the_region() {
        let mut us = how();
        us.day_first = false;
        assert_eq!(told("due 5/3", us), "Due | 2027-05-03 | 1d | - |");
        assert_eq!(told("due 5/3", how()), "Due | 2027-03-05 | 1d | - |");
        // Si de esa forma no existe, es de la otra.
        assert_eq!(told("due 25/3", us), "Due | 2027-03-25 | 1d | - |");
        assert_eq!(told("due 12/30/2026", how()), "Due | 2026-12-30 | 1d | - |");
        assert_eq!(
            told("nació 29/2/28", how()),
            "Nació | 2028-02-29 | 1d | - |"
        );
    }
    #[test]
    fn the_same_weekday_waits_for_its_hour() {
        // Es miércoles a las 14.
        assert_eq!(
            told("Pan miércoles 16:00", how()),
            "Pan | 2026-12-30 16:00 | 60 | - |"
        );
        assert_eq!(
            told("Pan miércoles 13:00", how()),
            "Pan | 2027-01-06 13:00 | 60 | - |"
        );
        assert_eq!(told("Pan miércoles", how()), "Pan | 2027-01-06 | 1d | - |");
        // Sin día es la próxima vez que sea esa hora.
        assert_eq!(
            told("Pan 13:00", how()),
            "Pan | 2026-12-31 13:00 | 60 | - |"
        );
        assert_eq!(
            told("Pan 18:00", how()),
            "Pan | 2026-12-30 18:00 | 60 | - |"
        );
        assert_eq!(
            told("Llamar hoy a las 9", how()),
            "Llamar | 2026-12-30 21:00 | 60 | - |"
        );
    }
    #[test]
    fn reminders_links_and_calendars() {
        let h = hear(
            "Reunión mañana 10am avisame 10 min antes #trabajo https://meet.test/abc",
            how(),
        );
        assert_eq!(
            (h.title.as_str(), h.calendar.as_str()),
            ("Reunión", "trabajo")
        );
        assert_eq!(
            (h.alarms.as_slice(), h.link.as_str()),
            (&[10][..], "https://meet.test/abc")
        );
        let h = hear("Flight friday 6pm remind me 2 hours before", how());
        assert_eq!(
            (h.title.as_str(), h.alarms.as_slice()),
            ("Flight", &[120][..])
        );
        let h = hear("Vuelo viernes 18:00 1 día antes y 2 horas antes", how());
        assert_eq!(h.alarms, [1440, 120]);
        let h = hear("recordame llamar a Ana mañana 9:00", how());
        assert_eq!(
            (h.title.as_str(), h.alarms.as_slice()),
            ("Llamar a Ana", &[0][..])
        );
        let h = hear("Siesta hoy 15:00 sin aviso", how());
        let e = h.event(&how(), &Zone::Utc, Some(10));
        assert!(h.mute && e.alarms.is_empty());
        let e = hear("Siesta hoy 15:00", how()).event(&how(), &Zone::Utc, Some(10));
        assert_eq!(e.alarms, [10]);
    }
    #[test]
    fn what_was_understood_is_marked() {
        let text = "Dentista mañana 15:30 una hora en Pocitos";
        let h = hear(text, how());
        let said: Vec<_> = h
            .spans
            .iter()
            .map(|(r, k)| (&text[r.clone()], *k))
            .collect();
        assert_eq!(
            said,
            [
                ("mañana", Kind::Date),
                ("15:30 una hora", Kind::Time),
                ("en Pocitos", Kind::Place)
            ]
        );
    }
    #[test]
    fn fields_of_a_form() {
        let c = |t: &str| clock_in(t, how()).map(|c| (c / 3600, c / 60 % 60));
        for (text, want) in [
            ("15:30", Some((15, 30))),
            ("6:30", Some((6, 30))),
            ("1530", Some((15, 30))),
            ("930", Some((9, 30))),
            ("9", Some((9, 0))),
            ("3pm", Some((15, 0))),
            ("3:15 pm", Some((15, 15))),
            ("15.30", Some((15, 30))),
            ("25:00", None),
            ("hola", None),
            ("", None),
        ] {
            assert_eq!(c(text), want, "{text}")
        }
        let d = |t: &str| day_in(t, how()).map(date);
        assert_eq!(d("5/3/2027"), Some((2027, 3, 5)));
        assert_eq!(d("mañana"), Some((2026, 12, 31)));
        assert_eq!(d("vie"), Some((2027, 1, 1)));
        assert_eq!(d("12 mar"), Some((2027, 3, 12)));
        assert_eq!(d("7"), Some((2026, 12, 7)));
        assert_eq!((d("99"), d("nada"), d("")), (None, None, None));
        assert_eq!(
            (long_in("1h30"), long_in("90 min")),
            (Some(5400), Some(5400))
        );
        assert_eq!((long_in("1,5 h"), long_in("un rato")), (Some(5400), None));
    }
    /// Cualquier cosa escrita, o a medio escribir, da algo y no se cae.
    #[test]
    fn anything_can_be_typed() {
        for text in [
            "Dentista mañana 15:30 una hora en Pocitos",
            "Yoga every other tuesday from 3-5pm until june 30 at Bob’s #x 10 times",
            "del 12 al 15 de marzo de 2027 — «ñandú» 🎂 @ casa",
        ] {
            for (i, _) in text.char_indices() {
                hear(&text[..i], how());
                hear(&text[i..], how());
            }
        }
        let bits = [
            "el",
            "a las",
            "de",
            "3",
            "5",
            "-",
            "y",
            "mañana",
            "every",
            "next",
            "2nd",
            "martes",
            "hasta",
            "to",
            "/",
            "99/99",
            "0:0",
            "24:00",
            "#",
            "@",
            "en",
            "12",
            "mar",
            "a.m.",
            "h",
            "30",
            "1h",
            "31",
            "febrero",
            "2027",
            "veces",
            "antes",
            "cada",
            "último",
            "of every month",
            "🎂",
            "999999999999",
        ];
        let mut seed = 99u64;
        for _ in 0..20_000 {
            let mut text = String::new();
            for _ in 0..9 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                text += bits[(seed >> 33) as usize % bits.len()];
                if seed >> 40 & 3 > 0 {
                    text.push(' ')
                }
            }
            let h = hear(&text, how());
            let e = h.event(&how(), &Zone::Utc, None);
            assert!(e.long >= 0 && e.long < 4000 * DAY, "{text}");
            for (r, _) in &h.spans {
                assert!(text.get(r.clone()).is_some(), "{text}")
            }
        }
        hear(&"mañana ".repeat(10_000), how());
    }
}
