//! Lo que la página Calendario tiene a la vista y entre manos: qué días, qué evento y qué se escribe.
//! Acá no se dibuja ni se habla con Windows.
use super::{
    event::{uid, Event, Scope},
    ics,
    rule::{End, Freq, Rule},
    say,
    store::{Book, Item, Key},
    time::{
        add_months, clock_of, date, day, day_of, length, wall, week_start, weekday, Day, Wall, DAY,
    },
    words::{self, Heard, Sense},
    zone::Zone,
};
use crate::desk::Text;
use std::{ops::Range, rc::Rc, time::Instant};

pub type Area = [i32; 4];
/// Con cuánto se redondea lo que se arrastra.
const SNAP: i64 = 900;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum View {
    #[default]
    Month,
    Week,
    List,
}
impl View {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Month, "month"),
        (Self::Week, "week"),
        (Self::List, "agenda"),
    ];
    pub fn read(id: &str) -> Self {
        let own = Self::ALL.iter().find(|v| v.1 == id);
        own.map_or(Self::Month, |v| v.0)
    }
    pub fn id(self) -> &'static str {
        Self::ALL[self as usize].1
    }
}
/// Cada lugar donde se escribe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Quick,
    Title,
    From,
    At,
    Until,
    Till,
    Place,
    Link,
    Notes,
    /// Hasta qué día y cuántas veces se repite.
    Stop,
    Count,
}
/// Lo que muestra el costado.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Side {
    #[default]
    Day,
    Card,
    Form,
    Repeat,
    Alarms,
    Calendar,
    Ask,
}
/// Qué día del mes repite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Monthly {
    Date,
    Nth,
    Last,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop {
    Never,
    Day,
    Count,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    View(View),
    Step(i32),
    /// El mes chico del costado.
    Month(i32),
    Today,
    Pick(Day),
    Show(Key),
    New,
    Edit,
    Save,
    Cancel,
    Delete,
    Scope(Scope),
    Undo,
    Field(Slot),
    Whole,
    Side(Side),
    Freq(Option<Freq>),
    Every(i32),
    Weekday(i32),
    Monthly(Monthly),
    Stop(Stop),
    Alarm(i32),
    Cal(String),
    Color(Option<u32>),
    /// Muestra u oculta un calendario.
    Toggle(String),
    /// Agrega lo escrito, o lo pasa a la ficha.
    Accept,
    More,
    /// Copia un evento de solo lectura a un calendario propio.
    Copy,
    /// Achica la página o la agranda.
    Grow(Option<Day>),
}
/// Un evento que se está escribiendo.
#[derive(Clone, Debug)]
pub struct Draft {
    /// Nada si es nuevo.
    pub key: Option<Key>,
    pub cal: String,
    /// Lo que la ficha no muestra se conserva.
    pub base: Event,
    /// Horas de acá. En un día entero cuenta solo el día, y `to` es el último.
    pub from: Wall,
    pub to: Wall,
    pub whole: bool,
    pub rule: Option<Rule>,
    pub alarms: Vec<i32>,
    pub color: Option<u32>,
    /// Los avisos los eligió la persona: cambiar a «todo el día» no los toca.
    picked: bool,
}
/// Un cambio que espera saber a cuántas veces se aplica.
#[derive(Clone, Debug)]
pub struct Ask {
    pub key: Key,
    pub what: Change,
    pub scopes: Vec<Scope>,
    /// A dónde volver si se cancela.
    pub back: Side,
}
#[derive(Clone, Debug)]
pub enum Change {
    Save(String, Box<Event>),
    Drop,
}
#[derive(Clone, Debug)]
pub enum Drag {
    /// Una franja nueva, desde donde se apretó.
    New {
        from: Wall,
        to: Wall,
    },
    /// `grab`: qué parte del evento quedó bajo el puntero.
    Move {
        item: Box<Item>,
        grab: i64,
        from: Wall,
        moved: bool,
    },
    Stretch {
        item: Box<Item>,
        to: Wall,
        moved: bool,
    },
    Field(Slot),
}
/// Dónde quedó dibujado un texto que se escribe.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub slot: Slot,
    pub area: Area,
    /// Dónde empieza la primera letra y el primer renglón.
    pub left: f32,
    pub top: i32,
    pub lines: Vec<Range<usize>>,
}
/// De un punto del panel a un día y una hora.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grid {
    pub area: Area,
    pub first: Day,
    pub rows: i32,
    /// Alto de una hora; 0 en el mes.
    pub hour: i32,
}
impl Grid {
    pub fn has(&self, (x, y): (i32, i32)) -> bool {
        let [l, t, w, h] = self.area;
        w > 0 && (l..l + w).contains(&x) && (t..t + h).contains(&y)
    }
    /// El borde izquierdo de una columna.
    pub fn x(&self, col: i32) -> i32 {
        self.area[0] + self.area[2] * col / 7
    }
    pub fn y(&self, row: i32) -> i32 {
        self.area[1] + self.area[3] * row / self.rows.max(1)
    }
    pub fn day(&self, (x, y): (i32, i32)) -> Day {
        let [l, t, w, h] = self.area;
        let col = ((x - l) * 7 / w.max(1)).clamp(0, 6);
        let row = ((y - t) * self.rows / h.max(1)).clamp(0, self.rows - 1);
        self.first + col + if self.hour > 0 { 0 } else { row * 7 }
    }
    /// Con las horas a la vista, la de ese punto.
    pub fn wall(&self, at: (i32, i32), scroll: i32) -> Wall {
        let left = i64::from(at.1 - self.area[1] + scroll);
        let clock = left * 3600 / i64::from(self.hour.max(1));
        wall(self.day(at), clock.clamp(0, DAY))
    }
}
#[derive(Default)]
pub struct Board {
    pub view: View,
    /// El día elegido y uno cualquiera de lo que se está mirando.
    pub day: Day,
    pub page: Day,
    /// A dónde volver cuando se borra lo que se escribía arriba.
    back: Option<Day>,
    pub side: Side,
    pub key: Option<Key>,
    pub draft: Option<Draft>,
    pub quick: Text,
    texts: Vec<(Slot, Text)>,
    pub heard: Option<Heard>,
    pub focus: Option<Slot>,
    pub ask: Option<Ask>,
    /// Lo último que se hizo, y si se puede deshacer.
    pub note: Option<(String, bool)>,
    pub fault: Option<(Option<Slot>, String)>,
    /// Lo que se bajó en las horas. Nada: hay que elegir dónde empezar.
    pub scroll: Option<i32>,
    pub drag: Option<Drag>,
    pub over: Option<Key>,
    pub grid: Grid,
    /// Bloques dibujados, los de más arriba al final.
    pub blocks: Vec<(Area, Item)>,
    pub drawn: Vec<Drawn>,
    pub click: Option<(Instant, (i32, i32))>,
    /// El último calendario donde se guardó algo.
    pub target: String,
    known: Option<(u32, Day, i32, Rc<Vec<Item>>)>,
    /// En Personalización, si se preguntó por sacar un calendario.
    pub leaving: bool,
    /// Y si se preguntó por borrar todos los eventos.
    pub erasing: bool,
    /// Primera mitad de una letra que llega en dos partes.
    high: Option<u16>,
}
impl Drawn {
    pub fn has(&self, (x, y): (i32, i32)) -> bool {
        let [l, t, w, h] = self.area;
        (l..l + w).contains(&x) && (t..t + h).contains(&y)
    }
}
/// La próxima media hora de un día, o las 9 si no es hoy.
pub fn usual(on: Day, how: &Sense) -> Wall {
    let clock = match on == how.today {
        true => (how.now / 1800 + 1) * 1800,
        false => 9 * 3600,
    };
    wall(on, clock.min(23 * 3600))
}
/// Pone principio y fin de acá en la zona que tenga el evento.
pub fn place(e: &mut Event, [from, to]: [Wall; 2], whole: bool, home: &Zone) {
    if whole {
        e.start = wall(day_of(from), 0);
        e.long = i64::from((day_of(to) - day_of(from)).max(0) + 1) * DAY;
        (e.whole, e.zone) = (true, Zone::Floating);
        return;
    }
    if e.whole {
        e.zone = home.clone()
    }
    let (start, end) = (home.utc(from), home.utc(to));
    e.start = match e.zone {
        Zone::Floating => from,
        ref z => z.wall(start),
    };
    e.long = (end - start).max(0);
    e.whole = false
}
impl Draft {
    pub fn new(cal: String, base: Event, home: &Zone) -> Self {
        let (start, end) = base.when(base.start, home);
        let (from, mut to) = (home.wall(start), home.wall(end));
        if base.whole {
            // Al pasarlo a una hora concreta arranca a las 9.
            to = wall(day_of(to - 1).max(day_of(from)), 10 * 3600)
        }
        let from = match base.whole {
            true => wall(day_of(from), 9 * 3600),
            false => from,
        };
        Self {
            key: None,
            cal,
            whole: base.whole,
            rule: base.rule.clone(),
            alarms: base.alarms.clone(),
            color: base.color,
            picked: false,
            base,
            from,
            to,
        }
    }
    pub fn first(&self) -> Day {
        day_of(self.from)
    }
    pub fn last(&self) -> Day {
        day_of(self.to)
    }
    /// Cambia el principio y corre el fin con él.
    fn start(&mut self, at: Wall) {
        let (before, long) = (self.first(), self.to - self.from);
        self.from = at;
        self.to = at + long;
        if let Some(r) = &mut self.rule {
            r.follow(before, day_of(at))
        }
    }
    /// La repetición es la de antes, a lo sumo corrida con el día.
    pub fn same_rule(&self, home: &Zone) -> bool {
        let mut old = self.base.rule.clone();
        if let Some(r) = &mut old {
            let start = home.wall(self.base.when(self.base.start, home).0);
            r.follow(day_of(start), self.first())
        }
        old == self.rule
    }
}
impl Board {
    /// Una página recién abierta en un día.
    #[cfg(debug_assertions)]
    pub fn on(day: Day, target: &str) -> Self {
        Self {
            day,
            page: day,
            target: target.into(),
            ..Default::default()
        }
    }
    pub fn letter(&mut self, unit: u16) -> Option<char> {
        let units = match (unit, self.high.take()) {
            (0xd800..=0xdbff, _) => {
                self.high = Some(unit);
                return None;
            }
            (0xdc00..=0xdfff, Some(high)) => vec![high, unit],
            _ => vec![unit],
        };
        char::decode_utf16(units).next()?.ok()
    }
    pub fn text(&self, slot: Slot) -> Option<&Text> {
        if slot == Slot::Quick {
            return Some(&self.quick);
        }
        self.texts.iter().find(|t| t.0 == slot).map(|t| &t.1)
    }
    pub fn text_mut(&mut self, slot: Slot) -> Option<&mut Text> {
        if slot == Slot::Quick {
            return Some(&mut self.quick);
        }
        let own = self.texts.iter_mut().find(|t| t.0 == slot);
        own.map(|t| &mut t.1)
    }
    pub fn said(&self, slot: Slot) -> &str {
        self.text(slot).map_or("", Text::get)
    }
    fn put(&mut self, slot: Slot, text: &str) {
        let new = Text::new(text);
        match self.texts.iter_mut().find(|t| t.0 == slot) {
            Some(t) => t.1 = new,
            None => self.texts.push((slot, new)),
        }
    }
    /// Primer día de lo que se ve y cuántos son.
    pub fn span(&self, first: i32) -> (Day, i32) {
        match self.view {
            View::Month => {
                let (y, m, _) = date(self.page);
                let from = week_start(day(y, m, 1), first);
                let to = week_start(day(y, m, length(y, m)), first) + 7;
                (from, to - from)
            }
            View::Week => (week_start(self.page, first), 7),
            View::List => (self.day, 90),
        }
    }
    pub fn go(&mut self, by: i32) {
        self.page = match self.view {
            View::Month => add_months(self.page, by),
            View::Week => self.page + 7 * by,
            View::List => {
                self.day += 7 * by;
                self.day
            }
        };
        // El día elegido acompaña: si no, el costado hablaría de otra parte.
        if self.view == View::Week {
            self.day += 7 * by
        } else if self.view == View::Month {
            self.day = add_months(self.day, by)
        }
        self.keep_in_range()
    }
    fn keep_in_range(&mut self) {
        let fine = |d: Day| d.clamp(super::time::RANGE.start + 400, super::time::RANGE.end - 400);
        (self.day, self.page) = (fine(self.day), fine(self.page))
    }
    pub fn pick(&mut self, at: Day) {
        (self.day, self.page) = (at, at);
        self.keep_in_range();
        if matches!(self.side, Side::Card) {
            (self.side, self.key) = (Side::Day, None)
        }
        self.note = None
    }
    pub fn look(&mut self, view: View) {
        self.view = view;
        self.page = self.day;
        self.scroll = None
    }
    /// Lo que hay en esos días, con lo que se está escribiendo o arrastrando ya puesto.
    pub fn items(&mut self, book: &Book, from: Day, days: i32, how: &Sense) -> Rc<Vec<Item>> {
        let fresh = |k: &(u32, Day, i32, _)| (k.0, k.1, k.2) == (book.rev, from, days);
        let base = match &self.known {
            Some(k) if fresh(k) => k.3.clone(),
            _ => {
                let new = Rc::new(book.days(from, days));
                self.known = Some((book.rev, from, days, new.clone()));
                new
            }
        };
        let Some((ghost, hide)) = self.ghost(book, how) else {
            return base;
        };
        let mut out: Vec<Item> = base
            .iter()
            .filter(|i| Some(&i.key) != hide.as_ref())
            .cloned()
            .collect();
        let (a, b) = ghost.days();
        if b >= from && a < from + days {
            out.push(ghost);
            super::store::sort(&mut out)
        }
        Rc::new(out)
    }
    /// El evento que todavía no existe, y a cuál reemplaza.
    pub fn ghost(&self, book: &Book, how: &Sense) -> Option<(Item, Option<Key>)> {
        let shaped = |i: &Item, from: Wall, to: Wall| Item {
            from,
            to,
            start: book.home.utc(from),
            end: book.home.utc(to),
            ..i.clone()
        };
        let color = |cal: &str| book.calendar(cal).map_or(0, |c| c.color);
        let loose = |e: &Event, cal: &str| {
            let (start, end) = e.when(e.start, &book.home);
            Item {
                title: e.title.clone(),
                place: e.place.clone(),
                whole: e.whole,
                color: e.color.unwrap_or_else(|| color(cal)),
                start,
                end,
                from: book.home.wall(start),
                to: book.home.wall(end),
                ..Default::default()
            }
        };
        match &self.drag {
            Some(Drag::New { from, to }) if to != from => {
                let e = Item {
                    title: tr!("Evento nuevo").into(),
                    color: color(&self.target),
                    ..Default::default()
                };
                return Some((shaped(&e, *from.min(to), *from.max(to)), None));
            }
            Some(Drag::Move {
                item, from, moved, ..
            }) if *moved => {
                let to = from + (item.to - item.from);
                return Some((shaped(item, *from, to), Some(item.key.clone())));
            }
            Some(Drag::Stretch { item, to, moved }) if *moved => {
                return Some((shaped(item, item.from, *to), Some(item.key.clone())));
            }
            _ => {}
        }
        if let (Some(d), Side::Form | Side::Repeat | Side::Alarms | Side::Calendar) =
            (&self.draft, self.side)
        {
            let mut e = d.base.clone();
            place(&mut e, [d.from, d.to.max(d.from)], d.whole, &book.home);
            e.title = self.said(Slot::Title).into();
            e.color = d.color;
            return Some((loose(&e, &d.cal), d.key.clone()));
        }
        let h = self.heard.as_ref().filter(|h| h.timed())?;
        Some((loose(&h.event(how, &book.home, None), &self.target), None))
    }
    /// Empieza a escribir un evento.
    pub fn begin(&mut self, draft: Draft, how: &Sense, twelve: bool) {
        self.texts.clear();
        let e = &draft.base;
        let (title, spot, link, notes) = (
            e.title.clone(),
            e.place.clone(),
            e.link.clone(),
            e.notes.clone(),
        );
        self.put(Slot::Title, &title);
        self.put(Slot::Place, &spot);
        self.put(Slot::Link, &link);
        self.put(Slot::Notes, &notes);
        (self.day, self.page) = (draft.first(), draft.first());
        self.draft = Some(draft);
        self.show_times(how, twelve);
        (self.fault, self.note, self.ask) = (None, None, None);
        self.side = Side::Form;
        self.enter(Slot::Title)
    }
    /// Pone el cursor en un campo, con lo que dice elegido.
    pub fn enter(&mut self, slot: Slot) {
        self.focus = Some(slot);
        if let Some(t) = self.text_mut(slot) {
            if slot == Slot::Notes || slot == Slot::Quick {
                t.put(usize::MAX, false)
            } else {
                t.all()
            }
        }
    }
    /// Vuelve a escribir fechas y horas como quedaron.
    pub fn show_times(&mut self, how: &Sense, twelve: bool) {
        let Some(d) = &self.draft else { return };
        let (a, b) = (d.from, d.to);
        let stop = match d.rule.as_ref().map(|r| r.end) {
            Some(End::Day(e)) => Some(e),
            Some(End::Wall(w) | End::Utc(w)) => Some(day_of(w)),
            _ => None,
        };
        let count = match d.rule.as_ref().map(|r| r.end) {
            Some(End::Count(n)) => n.to_string(),
            _ => String::new(),
        };
        let field = |d: Day| say::field(d, how.day_first);
        self.put(Slot::From, &field(day_of(a)));
        self.put(Slot::Until, &field(day_of(b)));
        self.put(Slot::At, &say::clock(clock_of(a), twelve));
        self.put(Slot::Till, &say::clock(clock_of(b), twelve));
        self.put(Slot::Stop, &stop.map(field).unwrap_or_default());
        self.put(Slot::Count, &count)
    }
    /// Entiende lo escrito en una fecha, una hora o una cantidad. Devuelve si estaba bien.
    pub fn commit(&mut self, how: &Sense, twelve: bool) -> bool {
        let Some(slot) = self.focus else { return true };
        let text = self.said(slot).trim().to_owned();
        if let Some((Some(s), _)) = &self.fault {
            if *s == slot {
                self.fault = None
            }
        }
        let Some(d) = &mut self.draft else {
            return true;
        };
        let bad = |why: &str| Some((Some(slot), why.to_owned()));
        let no_day = tr!("No entiendo esa fecha. Probá 5/3 o «viernes».");
        let no_clock = tr!("No entiendo esa hora. Probá 15:30 o 3 pm.");
        let mut fault = None;
        match slot {
            Slot::From => match words::day_in(&text, *how) {
                Some(at) if at != day_of(d.from) => d.start(wall(at, clock_of(d.from))),
                Some(_) => {}
                None => fault = bad(no_day),
            },
            Slot::Until => match words::day_in(&text, *how) {
                Some(at) => {
                    let to = wall(at, clock_of(d.to));
                    // Antes del principio: es ese día, con lo que duraba.
                    if at < day_of(d.from) {
                        fault = bad(tr!("Termina antes de empezar."))
                    } else {
                        d.to = to
                    }
                }
                None => fault = bad(no_day),
            },
            Slot::At => match words::clock_in(&text, *how) {
                Some(at) => d.start(wall(day_of(d.from), at)),
                None => fault = bad(no_clock),
            },
            Slot::Till => match (words::clock_in(&text, *how), words::long_in(&text)) {
                (Some(at), _) => {
                    let to = wall(day_of(d.to), at);
                    // De 23 a 1 es hasta el día siguiente.
                    let next = to < d.from && day_of(d.to) == day_of(d.from);
                    d.to = if next { to + DAY } else { to }
                }
                (_, Some(long)) => d.to = d.from + long,
                _ => fault = bad(no_clock),
            },
            Slot::Stop => match words::day_in(&text, *how) {
                Some(at) if at >= day_of(d.from) => {
                    if let Some(r) = &mut d.rule {
                        r.end = End::Day(at)
                    }
                }
                Some(_) => fault = bad(tr!("Termina antes de empezar.")),
                None => fault = bad(no_day),
            },
            Slot::Count => match text.parse::<u32>() {
                Ok(n) if (1..=5000).contains(&n) => {
                    if let Some(r) = &mut d.rule {
                        r.end = End::Count(n)
                    }
                }
                _ => fault = bad(tr!("Tiene que ser un número entre 1 y 5000.")),
            },
            Slot::Link if !text.is_empty() && ics::web(&text).is_none() => {
                // «zoom.us/j/123» también vale.
                let full = format!("https://{text}");
                if text.contains('.') && !text.contains(' ') && ics::web(&full).is_some() {
                    self.put(Slot::Link, &full)
                } else {
                    fault = bad(tr!("El enlace tiene que empezar con https://."))
                }
            }
            _ => {}
        }
        if fault.is_some() {
            self.fault = fault;
            return false;
        }
        if !matches!(
            slot,
            Slot::Title | Slot::Place | Slot::Link | Slot::Notes | Slot::Quick
        ) {
            if let Some(d) = &self.draft {
                self.page = d.first();
                self.day = d.first()
            }
            self.show_times(how, twelve)
        }
        true
    }
    /// Sube o baja lo que dice un campo: un día, 15 minutos o una vez.
    pub fn nudge(&mut self, slot: Slot, by: i32, how: &Sense, twelve: bool) -> bool {
        if !self.commit(how, twelve) {
            return false;
        }
        let Some(d) = &mut self.draft else {
            return false;
        };
        let n = i64::from(by);
        match slot {
            Slot::From => d.start(d.from + n * DAY),
            Slot::Until => d.to = (d.to + n * DAY).max(d.from),
            Slot::At => d.start(d.from + n * SNAP),
            Slot::Till => d.to = (d.to + n * SNAP).max(d.from),
            Slot::Stop => match d.rule.as_mut().map(|r| &mut r.end) {
                Some(End::Day(e)) => *e = (*e + by).max(day_of(d.from)),
                _ => return false,
            },
            Slot::Count => match d.rule.as_mut().map(|r| &mut r.end) {
                Some(End::Count(c)) => *c = c.saturating_add_signed(by).clamp(1, 5000),
                _ => return false,
            },
            _ => return false,
        }
        self.page = d.first();
        self.day = d.first();
        self.show_times(how, twelve);
        if let Some(t) = self.text_mut(slot) {
            t.all()
        }
        true
    }
    pub fn whole(&mut self) {
        let Some(d) = &mut self.draft else { return };
        d.whole = !d.whole;
        if !d.picked {
            // Diez minutos antes de la medianoche no le sirve a nadie.
            d.alarms = if d.whole {
                vec![]
            } else {
                d.base.alarms.clone()
            }
        }
        if !d.whole && d.to <= d.from {
            d.to = d.from + 3600
        }
    }
    pub fn alarm(&mut self, minutes: i32) {
        let Some(d) = &mut self.draft else { return };
        d.picked = true;
        match d.alarms.iter().position(|m| *m == minutes) {
            Some(i) => {
                d.alarms.remove(i);
            }
            None => {
                d.alarms.push(minutes);
                d.alarms.sort()
            }
        }
    }
    pub fn freq(&mut self, freq: Option<Freq>) {
        let Some(d) = &mut self.draft else { return };
        let Some(freq) = freq else {
            d.rule = None;
            return;
        };
        let at = day_of(d.from);
        if d.rule.as_ref().is_some_and(|r| r.freq == freq) {
            return;
        }
        let end = d.rule.as_ref().map_or(End::Never, |r| r.end);
        d.rule = Some(Rule {
            end,
            days: match freq {
                Freq::Weekly => vec![(0, weekday(at))],
                _ => vec![],
            },
            ..Rule::new(freq)
        })
    }
    pub fn weekday(&mut self, w: i32) {
        let Some(d) = &mut self.draft else { return };
        let own = weekday(day_of(d.from));
        let Some(r) = &mut d.rule else { return };
        if r.days.is_empty() {
            r.days.push((0, own))
        }
        match r.days.iter().position(|v| v.1 == w) {
            // Alguno tiene que quedar.
            Some(i) if r.days.len() > 1 => {
                r.days.remove(i);
            }
            Some(_) => {}
            None => r.days.push((0, w)),
        }
        r.days.sort();
        // El primero de la serie tiene que ser uno de los elegidos.
        let mut at = day_of(d.from);
        while !r.days.iter().any(|v| v.1 == weekday(at)) {
            at += 1
        }
        let by = i64::from(at - day_of(d.from)) * DAY;
        d.from += by;
        d.to += by
    }
    pub fn monthly(&mut self, kind: Monthly) {
        let Some(d) = &mut self.draft else { return };
        let at = day_of(d.from);
        let Some(r) = &mut d.rule else { return };
        (r.month_days, r.positions, r.months) = Default::default();
        r.days = match kind {
            Monthly::Date => vec![],
            Monthly::Nth => vec![((date(at).2 - 1) / 7 + 1, weekday(at))],
            Monthly::Last => vec![(-1, weekday(at))],
        }
    }
    pub fn stop(&mut self, how: Stop) {
        let Some(d) = &mut self.draft else { return };
        let at = day_of(d.from);
        let Some(r) = &mut d.rule else { return };
        r.end = match (how, r.end) {
            (Stop::Never, _) => End::Never,
            (Stop::Day, e @ End::Day(_)) | (Stop::Count, e @ End::Count(_)) => e,
            (Stop::Count, _) => End::Count(10),
            (Stop::Day, _) => End::Day(match r.freq {
                Freq::Yearly => add_months(at, 60),
                Freq::Monthly => add_months(at, 12),
                _ => add_months(at, 3),
            }),
        }
    }
    /// Lo escrito cambió: se vuelve a entender y se muestra dónde caería.
    pub fn listen(&mut self, how: &Sense) {
        let text = self.quick.get();
        let empty = text.trim().is_empty();
        self.heard = (!empty).then(|| words::hear(text, *how));
        match self.heard.as_ref().and_then(|h| h.day) {
            Some(at) => {
                self.back.get_or_insert(self.day);
                (self.day, self.page) = (at, at);
                self.keep_in_range()
            }
            None => {
                if let Some(at) = self.back.take() {
                    (self.day, self.page) = (at, at)
                }
            }
        }
    }
    pub fn forget_quick(&mut self) {
        self.quick = Text::default();
        (self.heard, self.back) = (None, None);
        if self.focus == Some(Slot::Quick) {
            self.focus = None
        }
    }
    /// El evento tal como quedó en la ficha.
    pub fn build(&self, home: &Zone) -> Result<Event, (Option<Slot>, String)> {
        let Some(d) = &self.draft else {
            return Err((None, tr!("Ese evento ya no está.").into()));
        };
        if let Some(f) = self.fault.as_ref().filter(|f| f.0.is_some()) {
            return Err(f.clone());
        }
        if d.to < d.from {
            return Err((Some(Slot::Till), tr!("Termina antes de empezar.").into()));
        }
        let mut e = d.base.clone();
        // Sin tocar la hora, queda la que decía el archivo.
        let same = d.key.is_some() && (d.from, d.to, d.whole) == self.first_times(home);
        if !same {
            place(&mut e, [d.from, d.to], d.whole, home)
        }
        e.title = ics::clean(self.said(Slot::Title).trim(), 500);
        e.place = ics::clean(self.said(Slot::Place).trim(), 500);
        e.link = self.said(Slot::Link).trim().to_owned();
        e.notes = self.said(Slot::Notes).to_owned();
        // Si solo se corrió, de acomodarla se ocupa quien cambia la serie entera.
        if d.key.is_none() || !d.same_rule(home) {
            e.rule = d.rule.clone()
        }
        e.alarms = d.alarms.clone();
        e.color = d.color;
        if d.key.is_none() {
            e.uid = uid()
        }
        Ok(e)
    }
    fn first_times(&self, home: &Zone) -> (Wall, Wall, bool) {
        let d = self.draft.as_ref();
        d.map_or((0, 0, false), |d| {
            let own = Draft::new(String::new(), d.base.clone(), home);
            (own.from, own.to, own.whole)
        })
    }
    /// Hubo cambios que se perderían.
    pub fn changed(&self, home: &Zone) -> bool {
        let Some(d) = &self.draft else { return false };
        let b = &d.base;
        (d.from, d.to, d.whole) != self.first_times(home)
            || d.rule != b.rule
            || d.alarms != b.alarms
            || d.color != b.color
            || self.said(Slot::Title) != b.title
            || self.said(Slot::Place) != b.place
            || self.said(Slot::Link) != b.link
            || self.said(Slot::Notes) != b.notes
    }
    pub fn leave_form(&mut self) {
        (self.draft, self.ask, self.fault, self.focus) = (None, None, None, None);
        self.texts.clear();
        self.side = if self.key.is_some() {
            Side::Card
        } else {
            Side::Day
        }
    }
    /// Qué cambio pide lo que se arrastró, si llegó a moverse.
    pub fn drop(&self, book: &Book) -> Option<(Key, Event)> {
        let (item, from, to) = match &self.drag {
            Some(Drag::Move {
                item,
                from,
                moved: true,
                ..
            }) => (item, *from, from + (item.to - item.from)),
            Some(Drag::Stretch {
                item,
                to,
                moved: true,
            }) => (item, item.from, *to),
            _ => return None,
        };
        if (from, to) == (item.from, item.to) {
            return None;
        }
        let mut e = book.event(&item.key)?.once(item.key.at);
        let last = if item.whole { to - 1 } else { to };
        place(&mut e, [from, last], item.whole, &book.home);
        Some((item.key.clone(), e))
    }
    /// El puntero se movió con algo agarrado. Devuelve si cambió algo.
    pub fn drag_to(&mut self, at: (i32, i32)) -> bool {
        let scroll = self.scroll.unwrap_or(0);
        let g = self.grid;
        let here = g.wall(at, scroll);
        let snap = |w: Wall| (w + SNAP / 2).div_euclid(SNAP) * SNAP;
        let on = g.day(at);
        match &mut self.drag {
            Some(Drag::New { from, to }) => {
                // Se queda en su día: hacia abajo desde donde empezó, o hacia arriba.
                let own = day_of(*from);
                let new =
                    wall(own, 0) + snap(clock_of(here) + if day_of(here) > on { DAY } else { 0 });
                let changed = new != *to;
                *to = new;
                changed
            }
            Some(Drag::Move {
                item,
                grab,
                from,
                moved,
            }) => {
                let new = if g.hour > 0 && !item.band() {
                    snap(here - *grab)
                } else {
                    // Por días: la hora no cambia.
                    let days = i64::from(on) - grab.div_euclid(DAY);
                    days * DAY + clock_of(item.from)
                };
                let changed = new != *from;
                *from = new;
                *moved |= changed;
                changed
            }
            Some(Drag::Stretch { item, to, moved }) => {
                let new = snap(wall(day_of(item.from), clock_of(here))).max(item.from + SNAP);
                let changed = new != *to;
                *to = new;
                *moved |= changed;
                changed
            }
            _ => false,
        }
    }
    /// Agarra un evento por ese punto.
    pub fn grab(&mut self, item: Item, at: (i32, i32), edge: bool) {
        let here = self.grid.wall(at, self.scroll.unwrap_or(0));
        let item = Box::new(item);
        self.drag = Some(if edge {
            Drag::Stretch {
                to: item.to,
                item,
                moved: false,
            }
        } else {
            let grab = if self.grid.hour > 0 && !item.band() {
                here - item.from
            } else {
                i64::from(self.grid.day(at) - day_of(item.from)) * DAY
            };
            Drag::Move {
                grab,
                from: item.from,
                item,
                moved: false,
            }
        })
    }
}
/// Una franja en la semana: de qué columna a cuál, y en qué renglón.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub item: usize,
    pub from: i32,
    pub to: i32,
    pub row: usize,
}
/// Reparte los eventos de una semana en renglones sin que ninguno se pise.
pub fn lanes(list: &[Item], first: Day, only_bands: bool) -> Vec<Lane> {
    let mut order: Vec<usize> = (0..list.len())
        .filter(|i| {
            let (a, b) = list[*i].days();
            b >= first && a < first + 7 && (!only_bands || list[*i].band())
        })
        .collect();
    // Lo que ocupa más días va arriba, para que la franja no salte de renglón.
    order.sort_by_key(|i| {
        let (a, b) = list[*i].days();
        let wide = b.min(first + 6) - a.max(first);
        (
            !list[*i].band(),
            if list[*i].band() { -wide } else { 0 },
            *i,
        )
    });
    let mut rows: Vec<[bool; 7]> = vec![];
    let mut out = vec![];
    for i in order {
        let (a, b) = list[i].days();
        let (from, to) = ((a - first).max(0), (b - first).min(6));
        let free = |r: &[bool; 7]| (from..=to).all(|c| !r[c as usize]);
        let row = rows.iter().position(free).unwrap_or_else(|| {
            rows.push([false; 7]);
            rows.len() - 1
        });
        (from..=to).for_each(|c| rows[row][c as usize] = true);
        out.push(Lane {
            item: i,
            from,
            to,
            row,
        })
    }
    out
}
/// Un evento dentro de un día: desde qué parte del ancho y hasta cuál, de 0 a 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    pub item: usize,
    /// Segundos desde la medianoche.
    pub top: i64,
    pub end: i64,
    pub left: f32,
    pub right: f32,
}
/// Reparte los de un día en columnas: los que coinciden van al lado y cada uno se ensancha hasta donde
/// no molesta a nadie. `least` es lo que ocupa como mínimo el más corto.
pub fn slices(list: &[Item], on: Day, least: i64) -> Vec<Slice> {
    let zero = wall(on, 0);
    let mut own: Vec<(usize, i64, i64)> = list
        .iter()
        .enumerate()
        .filter(|(_, i)| !i.band())
        .map(|(n, i)| (n, (i.from - zero).max(0), (i.to - zero).min(DAY)))
        .filter(|(n, a, b)| {
            *a < DAY && (*b > 0 && b > a || list[*n].from == list[*n].to && *b >= 0)
        })
        .collect();
    own.sort_by_key(|o| (o.1, -o.2, o.0));
    let mut out = vec![];
    let mut group: Vec<(usize, i64, i64, usize)> = vec![];
    let mut until = i64::MIN;
    let mut close = |group: &mut Vec<(usize, i64, i64, usize)>| {
        let cols = group.iter().map(|g| g.3 + 1).max().unwrap_or(1);
        for g in group.iter() {
            let bumps = |c: usize| group.iter().any(|o| o.3 == c && o.1 < g.2 && g.1 < o.2);
            let next = (g.3 + 1..cols).find(|c| bumps(*c)).unwrap_or(cols);
            out.push(Slice {
                item: g.0,
                top: g.1,
                end: g.2,
                left: g.3 as f32 / cols as f32,
                right: next as f32 / cols as f32,
            })
        }
        group.clear()
    };
    for (item, a, b) in own {
        let top = a.min(DAY - least);
        let end = b.max(top + least);
        if top >= until {
            close(&mut group);
            until = i64::MIN
        }
        let taken = |c: usize| group.iter().any(|g| g.3 == c && g.2 > top);
        let col = (0..).find(|c| !taken(*c)).unwrap_or(0);
        group.push((item, top, end, col));
        until = until.max(end)
    }
    close(&mut group);
    out
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            event::tests::{at, event, home},
            store::tests::def,
        },
        *,
    };
    const NOW: Sense = Sense {
        today: 0,
        now: 10 * 3600,
        day_first: true,
    };
    fn sense() -> Sense {
        Sense {
            today: day_of(at("20270104")),
            ..NOW
        }
    }
    fn book(events: Vec<Event>) -> Book {
        Book::with(home(), vec![(def("a"), events)])
    }
    #[test]
    fn lanes_never_overlap() {
        let b = book(vec![
            event("Viaje", "20270105", 4 * 1440, ""),
            event("Feriado", "20270106", 1440, ""),
            event("Tres", "20270104", 3 * 1440, ""),
            event("Dentista", "20270106T150000", 60, ""),
            event("Antes", "20270101", 5 * 1440, ""),
        ]);
        let first = day_of(at("20270104"));
        let list = b.days(first, 7);
        let all = lanes(&list, first, false);
        assert_eq!(all.len(), 5);
        for a in &all {
            assert!((0..7).contains(&a.from) && a.from <= a.to && a.to < 7);
            for o in &all {
                let apart = a.to < o.from || o.to < a.from || a.row != o.row;
                assert!(a == o || apart, "{a:?} {o:?}")
            }
        }
        let trip = all.iter().find(|l| list[l.item].title == "Viaje").unwrap();
        assert_eq!((trip.from, trip.to, trip.row), (1, 4, 0));
        assert_eq!(lanes(&list, first, true).len(), 4);
        assert!(lanes(&list, first + 14, false).is_empty());
    }
    #[test]
    fn blocks_share_the_width() {
        let b = book(vec![
            event("A", "20270104T090000", 120, ""),
            event("B", "20270104T093000", 30, ""),
            event("C", "20270104T100000", 60, ""),
            event("D", "20270104T110000", 60, ""),
            event("Punto", "20270104T233000", 0, ""),
            event("Noche", "20270104T220000", 240, ""),
        ]);
        let first = day_of(at("20270104"));
        let list = b.days(first, 7);
        let all = slices(&list, first, 1500);
        assert_eq!(all.len(), 6);
        let of = |name: &str| *all.iter().find(|s| list[s.item].title == name).unwrap();
        assert_eq!((of("A").left, of("A").right), (0., 0.5));
        assert_eq!((of("B").left, of("C").left), (0.5, 0.5));
        assert_eq!((of("D").left, of("D").right), (0., 1.));
        assert_eq!(of("Noche").end, DAY);
        for a in &all {
            assert!(a.end > a.top && a.end <= DAY && a.left < a.right);
            for o in &all {
                let apart =
                    a.end <= o.top || o.end <= a.top || a.right <= o.left || o.right <= a.left;
                assert!(a == o || apart, "{a:?} {o:?}")
            }
        }
        // Lo que pasa la medianoche sigue al otro día.
        let next = slices(&list, first + 1, 1500);
        assert_eq!((next.len(), next[0].top, next[0].end), (1, 0, 7200));
    }
    #[test]
    fn many_blocks_still_fit() {
        let mut list = vec![];
        for n in 0..60i64 {
            let from = format!(
                "202701{:02}T{:02}{:02}00",
                4 + n % 3,
                6 + n * 7 % 17,
                n * 13 % 60
            );
            list.push(event(&n.to_string(), &from, n * 37 % 200, ""))
        }
        let b = book(list);
        let first = day_of(at("20270104"));
        let list = b.days(first, 7);
        for on in first..first + 7 {
            let all = slices(&list, on, 1500);
            for a in &all {
                for o in &all {
                    let apart = a.end <= o.top
                        || o.end <= a.top
                        || a.right <= o.left + 1e-4
                        || o.right <= a.left + 1e-4;
                    assert!(a == o || apart, "{a:?} {o:?}")
                }
            }
        }
    }
    #[test]
    fn a_form_becomes_an_event() {
        let how = sense();
        let mut b = Board::default();
        let base = Event {
            alarms: vec![10],
            zone: home(),
            start: usual(how.today, &how),
            long: 3600,
            ..Default::default()
        };
        b.begin(Draft::new("a".into(), base, &home()), &how, false);
        assert_eq!(
            (b.said(Slot::From), b.said(Slot::At)),
            ("4/1/2027", "10:30")
        );
        assert!(!b.changed(&home()));
        let write = |b: &mut Board, slot, text: &str| {
            b.enter(slot);
            b.text_mut(slot).unwrap().insert(text, Instant::now());
            b.commit(&how, false)
        };
        assert!(write(&mut b, Slot::Title, "Dentista"));
        assert!(write(&mut b, Slot::From, "viernes"));
        assert!(write(&mut b, Slot::At, "3 pm"));
        // El fin acompaña al principio.
        assert_eq!(
            (b.said(Slot::Until), b.said(Slot::Till)),
            ("8/1/2027", "16:00")
        );
        assert!(write(&mut b, Slot::Till, "16:45"));
        assert!(!write(&mut b, Slot::At, "cualquier cosa"));
        assert!(b.build(&home()).is_err());
        assert!(write(&mut b, Slot::At, "15:30"));
        assert!(!write(&mut b, Slot::Link, "javascript:alert(1)"));
        assert!(write(&mut b, Slot::Link, "zoom.us/j/1"));
        assert_eq!(b.said(Slot::Link), "https://zoom.us/j/1");
        assert!(b.changed(&home()));
        let e = b.build(&home()).unwrap();
        assert_eq!(
            (e.title.as_str(), e.start),
            ("Dentista", at("20270108T153000"))
        );
        assert_eq!((e.long, e.alarms.clone()), (105 * 60, vec![10]));
        // Pasa la medianoche.
        assert!(write(&mut b, Slot::Till, "1:00"));
        assert_eq!(b.said(Slot::Until), "9/1/2027");
        b.whole();
        let e = b.build(&home()).unwrap();
        assert!(e.whole && e.alarms.is_empty());
        assert_eq!((e.start, e.long), (at("20270108"), 2 * DAY));
        b.whole();
        assert_eq!(b.build(&home()).unwrap().alarms, [10]);
        assert!(b.nudge(Slot::From, 1, &how, false));
        assert_eq!(b.said(Slot::From), "9/1/2027");
    }
    #[test]
    fn repeats_are_chosen() {
        let how = sense();
        let mut b = Board::default();
        let base = Event {
            start: at("20270112T190000"),
            zone: home(),
            long: 3600,
            ..Default::default()
        };
        b.begin(Draft::new("a".into(), base, &home()), &how, false);
        let text = |b: &Board| {
            let d = b.draft.as_ref().unwrap();
            d.rule.as_ref().map(Rule::write).unwrap_or_default()
        };
        b.freq(Some(Freq::Weekly));
        b.weekday(3);
        assert_eq!(text(&b), "FREQ=WEEKLY;BYDAY=TU,TH");
        // El principio se corre al primero de los que quedan.
        b.weekday(1);
        assert_eq!(b.draft.as_ref().unwrap().first(), day_of(at("20270114")));
        b.weekday(3);
        assert_eq!(text(&b), "FREQ=WEEKLY;BYDAY=TH");
        b.freq(Some(Freq::Monthly));
        assert_eq!(text(&b), "FREQ=MONTHLY");
        b.monthly(Monthly::Nth);
        assert_eq!(text(&b), "FREQ=MONTHLY;BYDAY=2TH");
        b.stop(Stop::Count);
        assert_eq!(text(&b), "FREQ=MONTHLY;COUNT=10;BYDAY=2TH");
        b.stop(Stop::Day);
        assert!(text(&b).contains("UNTIL=20280114"), "{}", text(&b));
        b.freq(None);
        assert_eq!(text(&b), "");
    }
    #[test]
    fn dragging_moves_and_stretches() {
        let b = book(vec![
            event("Gym", "20270104T190000", 60, "FREQ=WEEKLY"),
            event("Viaje", "20270105", 3 * 1440, ""),
        ]);
        let first = day_of(at("20270104"));
        let mut s = Board {
            scroll: Some(0),
            grid: Grid {
                area: [0, 0, 700, 960],
                first,
                rows: 1,
                hour: 40,
            },
            ..Default::default()
        };
        let list = b.days(first, 7);
        let gym = list.iter().find(|i| i.title == "Gym").unwrap().clone();
        // De las 19:15 del lunes a las 10:15 del miércoles.
        s.grab(gym.clone(), (50, 770), false);
        assert!(s.drop(&b).is_none());
        assert!(s.drag_to((250, 410)));
        let (key, e) = s.drop(&b).unwrap();
        assert_eq!(
            (key.uid.as_str(), e.start, e.long),
            ("Gym", at("20270106T100000"), 3600)
        );
        // Mientras tanto se ve en el lugar nuevo, una sola vez.
        let seen = s.items(&b, first, 7, &sense());
        let gyms: Vec<_> = seen.iter().filter(|i| i.title == "Gym").collect();
        assert_eq!((gyms.len(), gyms[0].from), (1, at("20270106T100000")));
        s.grab(gym, (50, 799), true);
        s.drag_to((50, 860));
        assert_eq!(s.drop(&b).unwrap().1.long, 9000);
        // Nunca queda con menos de un cuarto de hora.
        s.drag_to((50, 10));
        assert_eq!(s.drop(&b).unwrap().1.long, 900);
        // Un día entero se mueve por días, agarrado por el medio.
        let trip = list.iter().find(|i| i.title == "Viaje").unwrap().clone();
        s.grab(trip, (250, 5), false);
        s.drag_to((350, 5));
        let (_, e) = s.drop(&b).unwrap();
        assert_eq!((e.start, e.long, e.whole), (at("20270106"), 3 * DAY, true));
        // Arrastrar hacia arriba también crea.
        s.drag = Some(Drag::New {
            from: at("20270104T120000"),
            to: at("20270104T120000"),
        });
        assert!(s.ghost(&b, &sense()).is_none());
        s.drag_to((50, 400));
        let (g, _) = s.ghost(&b, &sense()).unwrap();
        assert_eq!(
            (g.from, g.to),
            (at("20270104T100000"), at("20270104T120000"))
        );
    }
    #[test]
    fn pages_turn() {
        let mut b = Board {
            day: day_of(at("20270131")),
            page: day_of(at("20270131")),
            ..Default::default()
        };
        assert_eq!(b.span(0), (day_of(at("20261228")), 35));
        b.go(1);
        assert_eq!(b.day, day_of(at("20270228")));
        // Febrero de 2027 empieza un lunes: entra justo en cuatro semanas.
        assert_eq!(b.span(0), (day_of(at("20270201")), 28));
        assert_eq!(b.span(6).1, 35);
        b.look(View::Week);
        assert_eq!(b.span(0), (day_of(at("20270222")), 7));
        b.go(-1);
        assert_eq!(b.day, day_of(at("20270221")));
        for _ in 0..4000 {
            b.go(-9)
        }
        assert!(date(b.day).0 > 1899);
    }
    #[test]
    fn what_is_typed_moves_the_page() {
        let how = sense();
        let mut b = Board {
            day: how.today,
            page: how.today,
            ..Default::default()
        };
        b.quick
            .insert("Dentista el 12 de marzo 15:30", Instant::now());
        b.listen(&how);
        assert_eq!(b.day, day_of(at("20270312")));
        let book = book(vec![]);
        let (g, _) = b.ghost(&book, &how).unwrap();
        assert_eq!(
            (g.title.as_str(), g.from),
            ("Dentista", at("20270312T153000"))
        );
        b.quick = Text::default();
        b.listen(&how);
        assert_eq!(b.day, how.today);
    }
}
