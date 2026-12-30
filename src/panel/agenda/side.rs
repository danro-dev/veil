//! El costado de la página Calendario: el día elegido, un evento, su ficha y lo que se escribe.
use super::*;
use crate::{
    agenda::{
        board::{Change, Drawn, Monthly, Side, Slot, Stop},
        event::Scope,
        rule::{End, Freq},
        store::Calendar,
        time::length,
        words::Kind,
    },
    desk::{line_of, Text},
};

pub(super) const X: i32 = 718;
pub(super) const W: i32 = 266;
/// Un renglón de la ficha con su aire.
const LINE: i32 = 38;

/// Un calendario como hace falta para dibujarlo.
struct Seen {
    id: String,
    name: String,
    color: u32,
    on: bool,
    feed: bool,
    note: String,
    bad: bool,
}
impl Seen {
    fn new(c: &Calendar, k: &Look, home: &agenda::zone::Zone) -> Self {
        let (mut note, mut bad) = (String::new(), c.fault.is_some());
        if c.def.feed {
            note = if c.feed.busy {
                tr!("Actualizando…").into()
            } else if c.feed.updated > 0 {
                let on = day_of(home.wall(c.feed.updated));
                say::ago(c.feed.updated, k.now, k.today, on)
            } else {
                tr!("Sin datos").into()
            };
            bad = !c.feed.fault.is_empty()
        }
        Self {
            id: c.def.id.clone(),
            name: c.name().into(),
            color: c.color,
            on: c.def.on,
            feed: c.def.feed,
            note,
            bad,
        }
    }
}
impl Painter<'_> {
    pub(super) fn side(&mut self, c: &Config, k: &Look) {
        let quick = !self.p.board.quick.get().trim().is_empty();
        match self.p.board.side {
            Side::Day | Side::Card => {
                self.quick_field();
                if quick {
                    self.heard(c, k)
                } else if self.p.board.side == Side::Card {
                    self.event_card(k)
                } else {
                    self.day(k)
                }
            }
            Side::Form => self.form(k),
            Side::Repeat => self.repeat(k),
            Side::Alarms => self.alarms(k),
            Side::Calendar => self.which(k),
            Side::Ask => self.ask(),
        }
    }
    fn quick_field(&mut self) {
        let spans = self.p.board.heard.as_ref().map(|h| h.spans.clone());
        let hint = tr!("Escribí un evento…");
        let area = [X, TOP, W, 36];
        self.write(Slot::Quick, area, hint, tr!("Evento rápido"));
        // Lo que se entendió queda subrayado mientras se escribe.
        let b = self.b;
        let quick = &self.p.board.quick;
        if let (Some(spans), Some(d)) = (spans, self.p.board.drawn.last()) {
            let to = |at: usize| b.advance(quick.get().get(..at).unwrap_or(""), 13);
            b.clip([X + 8, TOP, W - 16, 36]);
            for (r, kind) in spans {
                let (from, end) = (d.left + to(r.start), d.left + to(r.end));
                let ink = match kind {
                    Kind::Other => self.t.muted,
                    _ => self.t.accent,
                };
                b.rect(from as i32, TOP + 29, (end - from) as i32, 2, 1, ink)
            }
            b.unclip()
        }
    }
    /// Un campo donde se escribe. Deja anotado dónde quedó cada letra, para el puntero.
    fn write(&mut self, slot: Slot, area: Area, hint: &str, name: &str) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = area;
        b.rect(x, y, w, h, t.inner, self.surface);
        let on = self.p.board.focus == Some(slot) && self.p.keyboard.is_none();
        let bad = self.p.board.fault.as_ref();
        let bad = bad.is_some_and(|f| f.0 == Some(slot));
        if on || bad || t.contrast {
            let ink = match (bad, on) {
                (true, _) => t.alert,
                (_, true) => t.accent,
                _ => t.edge,
            };
            b.stroke(area, t.inner, 1.5, ink)
        }
        self.push(area, name, act(Do::Field(slot)));
        let text = self.p.board.said(slot).to_owned();
        self.says(Role::Edit, State::Text(text), "", "");
        let empty = Text::default();
        let text = self.p.board.text(slot).unwrap_or(&empty);
        let (inner, size) = ([x + 9, y, w - 18, h], 13);
        let mut drawn = Drawn {
            slot,
            area,
            left: inner[0] as f32,
            top: y,
            lines: vec![],
        };
        if text.get().is_empty() {
            let area = match slot {
                Slot::Notes => [inner[0], y + 5, inner[2], 24],
                _ => inner,
            };
            b.text(hint, area, size, t.muted, false, false);
        }
        if slot == Slot::Notes {
            let lines = text.wrap(inner[2] as f32, |s| b.advance(s, size));
            let caret = line_of(&lines, text.caret()) as i32;
            let room = (h - 12) / 19;
            let skip = if on { (caret - room + 1).max(0) } else { 0 };
            drawn.top = y + 7 - skip * 19;
            b.clip([x, y + 6, w, h - 10]);
            for (n, r) in lines.iter().enumerate() {
                let at = drawn.top + n as i32 * 19;
                if at + 19 < y || at > y + h {
                    continue;
                }
                let part = &text.get()[r.clone()];
                let to = |i: usize| b.advance(&part[..i - r.start], size);
                let chosen = text.selection();
                if on && chosen.start < r.end && chosen.end > r.start {
                    let from = to(chosen.start.max(r.start));
                    let end = to(chosen.end.min(r.end));
                    let wide = (end - from).ceil() as i32;
                    let tone = alpha(t.accent, 0.35);
                    b.rect(inner[0] + from as i32, at, wide, 18, 2, tone)
                }
                b.write(part, [drawn.left, at as f32], size, t.fg);
                if on && caret == n as i32 {
                    let x = inner[0] + to(text.caret().min(r.end)) as i32;
                    b.rect(x, at, 2, 17, 0, t.accent)
                }
            }
            b.unclip();
            drawn.lines = lines
        } else if on {
            let to = |at: usize| b.advance(&text.get()[..at], size);
            let caret = to(text.caret());
            drawn.left -= (caret - inner[2] as f32 + 4.).max(0.);
            let top = y + (h - 17) / 2;
            b.clip(inner);
            let r = text.selection();
            if !r.is_empty() {
                let (from, end) = (to(r.start), to(r.end));
                let wide = (end - from).ceil() as i32;
                let tone = alpha(t.accent, 0.35);
                b.rect((drawn.left + from) as i32, top, wide, 18, 2, tone)
            }
            b.write(text.get(), [drawn.left, top as f32], size, t.fg);
            b.rect((drawn.left + caret) as i32, top, 2, 17, 0, t.accent);
            b.unclip()
        } else if !text.get().is_empty() {
            b.text(text.get(), inner, size, t.fg, false, false)
        }
        self.p.board.drawn.push(drawn)
    }
    /// Un renglón con su dibujo a la izquierda. Devuelve cuánto bajó.
    fn fact(&self, y: i32, glyph: &str, text: &str, lines: i32) -> i32 {
        let (b, t) = (self.b, self.t);
        b.glyph(glyph, [X + 2, y, 20, 22], 13, t.muted);
        let wide = W - 34;
        let need = if lines > 1 && b.measure(text, 13, false) > wide {
            // Las palabras no cortan justo: se calcula con un poco de más.
            (b.measure(text, 13, false) * 11 / 10 / wide + 1).min(lines)
        } else {
            1
        };
        b.paragraph(text, [X + 30, y + 2, wide, 19 * need], need, 13, t.fg);
        6 + 18 * need
    }
    /// Lo que se entendió de lo escrito, antes de agregarlo.
    fn heard(&mut self, c: &Config, k: &Look) {
        let (b, t) = (self.b, self.t);
        let Some(h) = self.p.board.heard.clone() else {
            return;
        };
        let home = agenda::with(|b| b.home.clone());
        let e = h.event(&k.how, &home, c.agenda.remind());
        let target = self.p.board.target.clone();
        let cal = agenda::with(|b| {
            let c = b.calendar(&target)?;
            Some((c.name().to_owned(), c.color))
        });
        let (name, color) = cal.unwrap_or((tr!("Personal").into(), t.accent));
        let mut y = TOP + 48;
        let title = if e.title.is_empty() {
            tr!("Sin título")
        } else {
            &e.title
        };
        let two = b.measure(title, 16, false) > W - 14;
        let tall = if two { 42 } else { 22 };
        b.rect(X, y + 1, 4, tall, 2, tone(t, color).bar);
        b.paragraph(
            title,
            [X + 14, y, W - 14, tall + 2],
            1 + i32::from(two),
            16,
            t.fg,
        );
        y += tall + 14;
        let draft = agenda::board::Draft::new(String::new(), e.clone(), &home);
        let days = span_text(draft.first(), draft.last(), k);
        y += self.fact(y, "\u{e787}", &days, 2);
        let hours = if e.whole {
            tr!("Todo el día").into()
        } else {
            let clock = |w: i64| say::clock(clock_of(w), k.twelve);
            let long = say::long(e.long);
            format!("{} – {} ({long})", clock(draft.from), clock(draft.to))
        };
        y += self.fact(y, "\u{e823}", &hours, 1);
        if let Some(r) = &e.rule {
            let text = say::rule(r, draft.first(), k.today);
            y += self.fact(y, "\u{e8ee}", &text, 2)
        }
        if !e.place.is_empty() {
            y += self.fact(y, "\u{e707}", &e.place, 2)
        }
        if !e.link.is_empty() {
            y += self.fact(y, "\u{e71b}", &e.link, 1)
        }
        if !e.alarms.is_empty() {
            let text = alarms_text(&e.alarms, e.whole, k);
            y += self.fact(y, "\u{ea8f}", &text, 2)
        }
        y += self.fact(y, "\u{e8b7}", &name, 1);
        if !h.timed() {
            let text = tr!("No dice cuándo: queda para hoy, todo el día.");
            b.paragraph(text, [X + 2, y + 4, W - 4, 40], 2, 12, t.muted);
            y += 42
        }
        y += 14;
        let (add, more) = ([X, y, 128, 38], [X + 138, y, 128, 38]);
        self.button(add, tr!("Agregar"), act(Do::Accept), true);
        self.button(more, tr!("Más opciones"), act(Do::More), false);
        if !h.timed() {
            self.examples(y + 58)
        }
    }
    fn examples(&self, y: i32) {
        let (b, t) = (self.b, self.t);
        let area = [X + 2, y, W, 22];
        b.text(tr!("Por ejemplo"), area, 12, t.muted, true, false);
        let list = [
            tr!("Dentista mañana 15:30 una hora en Pocitos"),
            tr!("Gym lunes y miércoles 7am"),
            tr!("Cumple de Ana 12 de marzo cada año"),
            tr!("Entrega el viernes, avisar un día antes"),
        ];
        let mut y = y + 26;
        for text in list {
            if y + 34 > LOW {
                break;
            }
            b.paragraph(text, [X + 2, y, W - 4, 36], 2, 12, t.muted);
            y += 38
        }
    }
    fn day(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let mut y = TOP + 46;
        if self.p.board.view != View::Month {
            y = self.little(k, y) + 8
        }
        let on = self.p.board.day;
        let list = self.p.board_items(on, 1, &k.how);
        let title = say::near(on, k.today);
        b.text(&title, [X + 2, y, W - 4, 26], 16, t.fg, true, false);
        if (on - k.today).abs() <= 1 {
            let left = b.measure(&title, 16, true) + 12;
            let area = [X + left, y + 1, W - left, 26];
            let name = say::brief(on, k.today);
            b.text(&name, area, 12, t.muted, false, false)
        }
        y += 32;
        let end = self.calendars(k);
        let end = self.done(end);
        let room = ((end - y) / 46).max(1);
        if list.is_empty() {
            let area = [X + 2, y, W, 26];
            b.text(tr!("Nada agendado"), area, 13, t.muted, false, false);
            if self.p.board.view == View::Month && end - y > 240 {
                self.examples(y + 44)
            }
            return;
        }
        let all = list.len() as i32;
        let shown = if all > room { (room - 1).max(1) } else { all };
        let mut tones = Tones::default();
        for i in list.iter().take(shown as usize) {
            self.event_row(k, &mut tones, i, on, y);
            y += 46
        }
        if all > shown && y + 36 <= end {
            let text = say!("Ver los {} eventos", "See all {} events", all);
            let go = act(Do::View(View::List));
            self.button([X, y + 4, W, 32], &text, go, false)
        }
    }
    fn event_row(&mut self, k: &Look, tones: &mut Tones, i: &Item, on: Day, y: i32) {
        let (b, t) = (self.b, self.t);
        let tone = tones.of(t, i.color);
        let ghost = i.key.uid.is_empty();
        let join = !i.link.is_empty() && !ghost;
        let wide = if join { W - 42 } else { W };
        let hours = i.hours(on, k.twelve);
        if !ghost {
            let name = format!("{}, {hours}", i.title());
            self.target([X, y, wide, 44], &name, act(Do::Show(i.key.clone())))
        }
        let ink = if i.end <= k.now { t.muted } else { t.fg };
        b.rect(X + 2, y + 6, 4, 32, 2, tone.bar);
        let area = [X + 14, y + 4, wide - 18, 20];
        b.text(i.title(), area, 13, ink, true, false);
        let under = if i.place.is_empty() {
            hours
        } else {
            format!("{hours} · {}", i.place)
        };
        let area = [X + 14, y + 23, wide - 18, 17];
        b.text(&under, area, 11, t.muted, false, false);
        if join {
            let go = Action::Agenda(agenda::Do::Join(i.link.clone()));
            let name = say!("Entrar a {}", "Join {}", i.title());
            self.icon([X + W - 36, y + 5, 34, 34], "\u{e714}", &name, go, false)
        }
    }
    /// El mes chico, para saltar de semana sin salir de la vista. Devuelve dónde termina.
    fn little(&mut self, k: &Look, y: i32) -> i32 {
        let (b, t) = (self.b, self.t);
        let page = self.p.board.page;
        let (year, m, _) = date(page);
        let area = [X + 2, y, 190, 32];
        b.text(&month_title(page), area, 14, t.fg, true, false);
        for (x, glyph, name, by) in [
            (66, "\u{e76b}", tr!("Mes anterior"), -1),
            (32, "\u{e76c}", tr!("Mes siguiente"), 1),
        ] {
            self.icon(
                [X + W - x, y, 32, 32],
                glyph,
                name,
                act(Do::Month(by)),
                false,
            )
        }
        let y = y + 34;
        let first = agenda::time::day(year, m, 1);
        let from = agenda::time::week_start(first, k.first);
        let rows = (first + length(year, m) - from + 6) / 7;
        let list = agenda::with(|b| b.days(from, rows * 7));
        let mut tones = Tones::default();
        let week = self.p.board.span(k.first).0;
        for col in 0..7 {
            let name = say::day_name(weekday(from + col));
            let short: String = name.chars().take(2).collect();
            b.text(&short, [X + col * 38, y, 38, 18], 10, t.muted, false, true)
        }
        let y = y + 18;
        for n in 0..rows * 7 {
            let on = from + n;
            let area = [X + n % 7 * 38, y + n / 7 * 32, 38, 32];
            let [x, top, ..] = area;
            if n % 7 == 0 && self.p.board.view == View::Week && on == week {
                b.rect(X, top + 1, W, 30, t.inner, t.soft(0.07))
            }
            let has: Vec<u32> = list
                .iter()
                .filter(|i| (i.days().0..=i.days().1).contains(&on))
                .map(|i| i.color)
                .collect();
            let name = day_label(on, k.today, has.len());
            self.target(area, &name, act(Do::Pick(on)));
            let chosen = on == self.p.board.day;
            self.says(Role::Item, State::Chosen(chosen), "", "");
            let (_, month, d) = date(on);
            let ink = if on == k.today {
                b.rect(x + 7, top + 2, 24, 24, 12, t.accent);
                on_accent(t)
            } else if month == m {
                t.fg
            } else {
                t.muted
            };
            if chosen {
                b.stroke([x + 6, top + 1, 26, 26], 13, 1.5, t.accent)
            }
            let bold = on == k.today || chosen;
            let area = [x, top + 2, 38, 24];
            b.text(&d.to_string(), area, 11, ink, bold, true);
            if !has.is_empty() && on != k.today {
                b.rect(x + 17, top + 25, 4, 4, 2, tones.of(t, has[0]).bar)
            }
        }
        y + rows * 32
    }
    /// Los calendarios, abajo de todo. Devuelve dónde empiezan.
    fn calendars(&mut self, k: &Look) -> i32 {
        let (b, t) = (self.b, self.t);
        let all: Vec<Seen> = agenda::with(|b| {
            let one = |c| Seen::new(c, k, &b.home);
            b.list.iter().map(one).collect()
        });
        let most = if self.p.board.view == View::Month {
            6
        } else {
            3
        };
        let shown = if all.len() > most {
            most - 1
        } else {
            all.len()
        };
        let rows = shown + usize::from(all.len() > shown);
        let top = LOW - rows as i32 * 32 - 26;
        b.rect(X, top - 6, W, 1, 0, t.soft(0.1));
        let area = [X + 2, top, W, 24];
        b.text(tr!("Calendarios"), area, 12, t.muted, true, false);
        let mut y = top + 26;
        for c in all.iter().take(shown) {
            let color = tone(t, c.color).bar;
            let help = match (c.feed, c.bad) {
                (_, true) => tr!("No se pudo actualizar"),
                (true, _) => tr!("Suscrito, solo lectura"),
                _ => "",
            };
            let go = act(Do::Toggle(c.id.clone()));
            self.target([X, y, W, 32], &c.name, go);
            self.toggles(c.on, &c.name, help);
            self.mark(X + 4, y + 8, c.on, color);
            let side = b.measure(&c.note, 11, false).min(110) + 6;
            let room = W - 32 - if c.feed { side + 6 } else { 0 };
            b.text(&c.name, [X + 28, y, room, 32], 13, t.fg, false, false);
            if c.feed {
                let ink = if c.bad { t.alert } else { t.muted };
                let area = [X + W - side, y, side, 32];
                b.text(&c.note, area, 11, ink, false, false)
            }
            y += 32
        }
        if all.len() > shown {
            let text = say!("Ver los {}", "See all {}", all.len());
            let go = Action::Settings(section::AGENDA);
            self.button([X, y, W, 32], &text, go, false)
        }
        top - 12
    }
    /// Una casilla marcada o vacía.
    fn mark(&self, x: i32, y: i32, on: bool, color: u32) {
        let area = [x, y, 16, 16];
        if on {
            self.b.rect(x, y, 16, 16, 5, color);
            let ink = if self.t.contrast {
                self.t.bg
            } else {
                best(color)
            };
            self.b.glyph("\u{e73e}", area, 10, ink)
        } else {
            self.b.stroke(area, 5, 1.5, color)
        }
    }
    /// Lo último que se hizo, con su «Deshacer». Devuelve dónde empieza.
    fn done(&mut self, end: i32) -> i32 {
        let Some((text, undo)) = self.p.board.note.clone() else {
            return end;
        };
        let (b, t) = (self.b, self.t);
        let y = end - 42;
        b.rect(X, y, W, 38, t.inner, t.tile);
        let room = if undo { W - 104 } else { W - 20 };
        b.text(&text, [X + 10, y, room, 38], 12, t.fg, false, false);
        if undo {
            let area = [X + W - 88, y + 3, 85, 32];
            self.button(area, tr!("Deshacer"), act(Do::Undo), true)
        }
        y - 6
    }
    fn back(&mut self, title: &str, to: Do) {
        let area = [X - 4, TOP, 32, 32];
        self.icon(area, "\u{e72b}", tr!("Volver"), act(to), false);
        let area = [X + 34, TOP, W - 34, 32];
        self.b.text(title, area, 15, self.t.fg, true, false)
    }
    fn event_card(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let key = self.p.board.key.clone().unwrap_or_default();
        let found = agenda::with(|b| {
            let i = b.find_item(&key)?;
            let e = b.event(&key)?.once(key.at);
            let c = b.calendar(&key.cal)?;
            Some((i, e, Seen::new(c, k, &b.home)))
        });
        let mut y = TOP + 46;
        let day = act(Do::Pick(self.p.board.day));
        let area = [X - 4, y, 32, 32];
        self.icon(area, "\u{e72b}", tr!("Volver al día"), day, false);
        let Some((i, e, c)) = found else {
            let text = tr!("Ese evento ya no está.");
            b.text(text, [X + 34, y, W - 34, 32], 13, t.muted, false, false);
            return;
        };
        if !c.feed {
            let (edit, erase) = ([X + W - 70, y, 34, 32], [X + W - 34, y, 34, 32]);
            self.icon(edit, "\u{e70f}", tr!("Editar"), act(Do::Edit), false);
            self.icon(erase, "\u{e74d}", tr!("Borrar"), act(Do::Delete), false)
        }
        y += 42;
        let long = b.measure(i.title(), 18, false) * 11 / 10;
        let lines = (long / (W - 16) + 1).min(4);
        b.rect(X, y + 1, 4, lines * 24, 2, tone(t, i.color).bar);
        let area = [X + 14, y, W - 14, lines * 26];
        b.paragraph(i.title(), area, lines, 18, t.fg);
        y += lines * 25 + 12;
        let (a, z) = i.days();
        y += self.fact(y, "\u{e787}", &span_text(a, z, k), 2);
        let clock = |w: i64| say::clock(clock_of(w), k.twelve);
        let hours = if i.whole {
            tr!("Todo el día").into()
        } else if i.from == i.to {
            clock(i.from)
        } else {
            let long = say::long(i.end - i.start);
            format!("{} – {} ({long})", clock(i.from), clock(i.to))
        };
        y += self.fact(y, "\u{e823}", &hours, 1);
        if let Some(r) = &e.rule {
            y += self.fact(y, "\u{e8ee}", &say::rule(r, a, k.today), 3)
        } else if i.repeats {
            y += self.fact(y, "\u{e8ee}", tr!("Se repite en días sueltos"), 1)
        }
        if !i.place.is_empty() {
            y += self.fact(y, "\u{e707}", &i.place, 3)
        }
        if !e.alarms.is_empty() {
            let text = alarms_text(&e.alarms, e.whole, k);
            y += self.fact(y, "\u{ea8f}", &text, 2)
        }
        y += self.fact(y, "\u{e8b7}", &c.name, 1);
        if c.feed {
            let text = tr!("Es de un calendario suscrito: acá no se puede cambiar.");
            b.paragraph(text, [X + 30, y, W - 34, 36], 2, 12, t.muted);
            y += 40
        }
        y += 8;
        if !i.link.is_empty() {
            let go = Action::Agenda(agenda::Do::Join(i.link.clone()));
            self.button([X, y, W, 38], tr!("Entrar a la reunión"), go, true);
            y += 46
        }
        if c.feed {
            let name = tr!("Copiar a mis eventos");
            self.button([X, y, W, 36], name, act(Do::Copy), false);
            y += 46
        }
        let notes = e.notes.trim();
        let end = self.done(LOW);
        if !notes.is_empty() && end - y > 40 {
            b.rect(X, y, W, 1, 0, t.soft(0.1));
            let lines = (end - y - 12) / 19;
            let area = [X + 2, y + 10, W - 4, lines * 19];
            b.paragraph(notes, area, lines, 13, t.fg)
        }
    }
    /// Renglón de la ficha que abre otra cosa.
    fn opens(&mut self, y: i32, glyph: &str, text: &str, name: &str, to: Side) {
        let (b, t) = (self.b, self.t);
        let area = [X, y, W, 34];
        b.rect(X, y, W, 34, t.inner, self.surface);
        self.glow(area, t.inner);
        b.glyph(glyph, [X + 8, y, 20, 34], 13, t.muted);
        b.text(text, [X + 34, y, W - 60, 34], 13, t.fg, false, false);
        b.glyph("\u{e76c}", [X + W - 26, y, 18, 34], 10, t.muted);
        self.push(area, &format!("{name}: {text}"), act(Do::Side(to)))
    }
    fn form(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let Some(d) = self.p.board.draft.clone() else {
            return;
        };
        let title = match d.key {
            Some(_) => tr!("Editar evento"),
            None => tr!("Evento nuevo"),
        };
        b.text(title, [X + 2, TOP, W, 28], 15, t.fg, true, false);
        let mut y = TOP + 34;
        self.write(Slot::Title, [X, y, W, 36], tr!("Título"), tr!("Título"));
        y += 42;
        let whole = tr!("Todo el día");
        self.target([X, y, W, 32], whole, act(Do::Whole));
        self.toggles(d.whole, whole, "");
        b.text(whole, [X + 8, y, 180, 32], 13, t.fg, false, false);
        settings::pill(b, t, X + W - 40, y + 6, d.whole);
        y += 36;
        let starts = [tr!("Día en que empieza"), tr!("Hora en que empieza")];
        let ends = [tr!("Día en que termina"), tr!("Hora en que termina")];
        for (label, slots, names) in [
            (tr!("Empieza"), [Slot::From, Slot::At], starts),
            (tr!("Termina"), [Slot::Until, Slot::Till], ends),
        ] {
            b.text(label, [X + 8, y, 64, 34], 13, t.muted, false, false);
            let wide = if d.whole { W - 72 } else { 108 };
            self.write(slots[0], [X + 72, y, wide, 34], "", names[0]);
            if !d.whole {
                self.write(slots[1], [X + 184, y, W - 184, 34], "", names[1])
            }
            y += LINE
        }
        let repeats = d.rule.as_ref().map(|r| say::rule(r, d.first(), k.today));
        let repeats = repeats.unwrap_or_else(|| tr!("No se repite").into());
        self.opens(y, "\u{e8ee}", &repeats, tr!("Repetición"), Side::Repeat);
        y += LINE;
        let alarms = match d.alarms.is_empty() {
            true => tr!("Sin recordatorio").into(),
            false => alarms_text(&d.alarms, d.whole, k),
        };
        let name = tr!("Recordatorios");
        self.opens(y, "\u{ea8f}", &alarms, name, Side::Alarms);
        y += LINE;
        let cal = agenda::with(|b| {
            let c = b.calendar(&d.cal)?;
            Some((c.name().to_owned(), c.color))
        });
        let (name, color) = cal.unwrap_or((tr!("Personal").into(), t.accent));
        self.opens(y, "", &name, tr!("Calendario y color"), Side::Calendar);
        let color = tone(t, d.color.unwrap_or(color)).bar;
        b.rect(X + 11, y + 10, 14, 14, 7, color);
        y += LINE;
        self.write(Slot::Place, [X, y, W, 34], tr!("Lugar"), tr!("Lugar"));
        y += LINE;
        self.write(Slot::Link, [X, y, W, 34], tr!("Enlace"), tr!("Enlace"));
        y += LINE;
        let fault = self.p.board.fault.clone();
        let end = LOW - 46 - if fault.is_some() { 40 } else { 0 };
        let area = [X, y, W, end - y];
        self.write(Slot::Notes, area, tr!("Notas"), tr!("Notas"));
        if let Some((_, why)) = fault {
            b.paragraph(&why, [X + 2, end + 5, W - 4, 36], 2, 12, t.alert)
        }
        let (keep, leave) = ([X, LOW - 38, 128, 38], [X + 138, LOW - 38, 128, 38]);
        self.button(keep, tr!("Guardar"), act(Do::Save), true);
        self.button(leave, tr!("Cancelar"), act(Do::Cancel), false)
    }
    /// Una opción de varias, con su redondel.
    fn choice(&mut self, area: Area, text: &str, on: bool, a: Action) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = area;
        self.target(area, text, a);
        self.option(true, on);
        let mid = y + h / 2;
        let ink = if on { t.accent } else { t.muted };
        b.stroke([x + 6, mid - 8, 16, 16], 8, 1.5, ink);
        if on {
            b.rect(x + 10, mid - 4, 8, 8, 4, t.accent)
        }
        b.text(text, [x + 32, y, w - 34, h], 13, t.fg, false, false)
    }
    fn repeat(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let Some(d) = self.p.board.draft.clone() else {
            return;
        };
        self.back(tr!("Repetición"), Do::Side(Side::Form));
        let mut y = TOP + 40;
        let freq = d.rule.as_ref().map(|r| r.freq);
        for (own, text) in [
            (None, tr!("No se repite")),
            (Some(Freq::Daily), tr!("Por día")),
            (Some(Freq::Weekly), tr!("Por semana")),
            (Some(Freq::Monthly), tr!("Por mes")),
            (Some(Freq::Yearly), tr!("Por año")),
        ] {
            self.choice([X, y, W, 32], text, own == freq, act(Do::Freq(own)));
            y += 32
        }
        y += 8;
        if let Some(r) = &d.rule {
            b.rect(X, y, W, 1, 0, t.soft(0.1));
            y += 8;
            let every = say::every(r);
            b.text(&every, [X + 8, y, 180, 34], 13, t.fg, false, false);
            for (x, glyph, name, by) in [
                (70, "\u{e738}", tr!("Más seguido"), -1),
                (34, "\u{e710}", tr!("Menos seguido"), 1),
            ] {
                self.icon(
                    [X + W - x, y, 34, 34],
                    glyph,
                    name,
                    act(Do::Every(by)),
                    false,
                )
            }
            y += 38;
            if r.freq == Freq::Weekly {
                let own = weekday(d.first());
                for n in 0..7 {
                    let w = (k.first + n) % 7;
                    let has = r.days.iter().any(|v| v.1 == w);
                    let on = has || r.days.is_empty() && w == own;
                    let area = [X + n * 38, y, 36, 34];
                    let fill = if on { t.tile } else { self.surface };
                    b.rect(area[0], y, 36, 34, t.inner, fill);
                    if on {
                        b.stroke(area, t.inner, 1.5, t.accent)
                    }
                    self.glow(area, t.inner);
                    let name = say::day_name(w);
                    let short: String = name.chars().take(2).collect();
                    b.text(&short, area, 12, t.fg, on, true);
                    self.push(area, name, act(Do::Weekday(w)));
                    self.toggles(on, name, "")
                }
                y += 42
            }
            if r.freq == Freq::Monthly {
                let own = match r.days.first() {
                    None => Monthly::Date,
                    Some((-1, _)) => Monthly::Last,
                    _ => Monthly::Nth,
                };
                for (kind, text) in monthly_names(d.first()) {
                    let go = act(Do::Monthly(kind));
                    self.choice([X, y, W, 32], &text, kind == own, go);
                    y += 32
                }
                y += 6
            }
            b.rect(X, y, W, 1, 0, t.soft(0.1));
            y += 6;
            let own = match r.end {
                End::Never => Stop::Never,
                End::Count(_) => Stop::Count,
                _ => Stop::Day,
            };
            for (kind, text) in [
                (Stop::Never, tr!("Sin fin")),
                (Stop::Day, tr!("Hasta el")),
                (Stop::Count, tr!("Cantidad")),
            ] {
                let area = [X, y, 128, 34];
                self.choice(area, text, own == kind, act(Do::Stop(kind)));
                if own == kind && kind == Stop::Day {
                    let area = [X + 134, y, W - 134, 34];
                    self.write(Slot::Stop, area, "", tr!("Último día"))
                }
                if own == kind && kind == Stop::Count {
                    let area = [X + 134, y, 60, 34];
                    self.write(Slot::Count, area, "", tr!("Cuántas veces"));
                    let area = [X + 202, y, 60, 34];
                    b.text(tr!("veces"), area, 13, t.muted, false, false)
                }
                y += 36
            }
            let text = say::rule(r, d.first(), k.today);
            b.paragraph(&text, [X + 2, y + 6, W - 4, 40], 2, 12, t.muted)
        }
        if let Some((_, why)) = self.p.board.fault.clone() {
            b.paragraph(&why, [X + 2, LOW - 78, W - 4, 36], 2, 12, t.alert)
        }
        self.ready()
    }
    fn ready(&mut self) {
        let area = [X, LOW - 38, W, 38];
        self.button(area, tr!("Listo"), act(Do::Side(Side::Form)), true)
    }
    fn alarms(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let Some(d) = self.p.board.draft.clone() else {
            return;
        };
        self.back(tr!("Recordatorios"), Do::Side(Side::Form));
        // En un día entero se cuenta desde su medianoche: 9 de la mañana es −540.
        let usual: &[i32] = match d.whole {
            true => &[-540, 900, 2340, 9540],
            false => &[0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10_080],
        };
        let own = d.alarms.iter().filter(|m| !usual.contains(m));
        let list: Vec<i32> = usual.iter().chain(own).copied().take(14).collect();
        let mut y = TOP + 40;
        for m in list {
            let on = d.alarms.contains(&m);
            let text = say::alarm(m, d.whole, k.twelve);
            self.target([X, y, W, 34], &text, act(Do::Alarm(m)));
            self.toggles(on, &text, "");
            let ink = if on { t.accent } else { t.muted };
            self.mark(X + 6, y + 9, on, ink);
            b.text(&text, [X + 32, y, W - 34, 34], 13, t.fg, false, false);
            y += 34
        }
        self.ready()
    }
    fn which(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let Some(d) = self.p.board.draft.clone() else {
            return;
        };
        self.back(tr!("Calendario y color"), Do::Side(Side::Form));
        let all: Vec<Seen> = agenda::with(|b| {
            let one = |c| Seen::new(c, k, &b.home);
            b.owned().map(one).collect()
        });
        let mut y = TOP + 40;
        for c in all.iter().take(11) {
            let go = act(Do::Cal(c.id.clone()));
            self.choice([X, y, W, 34], &c.name, c.id == d.cal, go);
            b.rect(X + W - 22, y + 10, 14, 14, 7, tone(t, c.color).bar);
            y += 34
        }
        y += 10;
        b.rect(X, y, W, 1, 0, t.soft(0.1));
        y += 8;
        let text = tr!("El color del calendario");
        let go = act(Do::Color(None));
        self.choice([X, y, W, 34], text, d.color.is_none(), go);
        y += 38;
        for (n, color) in agenda::store::COLORS.into_iter().enumerate() {
            let name = color_name(n);
            let n = n as i32;
            let area = [X + n % 4 * 67, y + n / 4 * 42, 64, 38];
            let on = d.color == Some(color);
            self.target(area, name, act(Do::Color(Some(color))));
            self.option(true, on);
            // Con contraste alto el color no se ve: queda su nombre.
            if t.contrast {
                b.text(name, area, 12, t.fg, on, true)
            } else {
                b.rect(area[0] + 21, area[1] + 8, 22, 22, 11, color)
            }
            if on {
                b.stroke([area[0] + 16, area[1] + 3, 32, 32], 16, 2., t.fg)
            }
        }
        self.ready()
    }
    fn ask(&mut self) {
        let (b, t) = (self.b, self.t);
        let Some(a) = self.p.board.ask.clone() else {
            return;
        };
        let erase = matches!(a.what, Change::Drop);
        self.back(tr!("Este evento se repite"), Do::Cancel);
        let text = if erase {
            tr!("¿Cuáles borro?")
        } else {
            tr!("¿Cuáles cambio?")
        };
        b.text(
            text,
            [X + 2, TOP + 44, W - 4, 26],
            13,
            t.muted,
            false,
            false,
        );
        let mut y = TOP + 78;
        for s in a.scopes {
            let label = match s {
                Scope::One => tr!("Solo este"),
                Scope::Rest => tr!("Este y los que siguen"),
                Scope::All => tr!("Todos"),
            };
            let go = act(Do::Scope(s));
            self.button([X, y, W, 40], label, go, s == Scope::One);
            y += 46
        }
        let area = [X, y + 8, W, 38];
        self.button(area, tr!("Cancelar"), act(Do::Cancel), false);
        if !erase {
            let text = tr!("Lo que ya habías cambiado aparte en una vez suelta se respeta.");
            b.paragraph(text, [X + 2, y + 60, W - 4, 40], 2, 12, t.muted)
        }
    }
}
/// Las maneras de repetir por mes que tienen sentido para ese día.
fn monthly_names(at: Day) -> Vec<(Monthly, String)> {
    let (year, m, on) = date(at);
    let name = say::day_name(weekday(at));
    let nth = (on - 1) / 7 + 1;
    let phrase = |n: i32| {
        let place = say::ordinal(n);
        if crate::lang::spanish() {
            format!("El {place} {}", lower(name))
        } else {
            format!("On the {place} {name}")
        }
    };
    let mut list = vec![(Monthly::Date, say!("El día {on}", "On day {on}"))];
    if nth < 5 {
        list.push((Monthly::Nth, phrase(nth)))
    }
    if on + 7 > length(year, m) {
        list.push((Monthly::Last, phrase(-1)))
    }
    list
}
pub(in crate::panel) fn color_name(n: usize) -> &'static str {
    match n {
        0 => tr!("Azul"),
        1 => tr!("Rojo"),
        2 => tr!("Verde"),
        3 => tr!("Naranja"),
        4 => tr!("Violeta"),
        5 => tr!("Rosa"),
        6 => tr!("Turquesa"),
        _ => tr!("Gris"),
    }
}
/// Blanco o negro, lo que se lea sobre ese color.
fn best(color: u32) -> u32 {
    if ratio(0xffff_ffff, color) >= ratio(0xff00_0000, color) {
        0xffff_ffff
    } else {
        0xff00_0000
    }
}
fn span_text(a: Day, z: Day, k: &Look) -> String {
    if a == z {
        let near = say::near(a, k.today);
        return match (a - k.today).abs() <= 1 {
            true => format!("{near} · {}", lower(&say::brief(a, k.today))),
            false => say::day(a, k.today),
        };
    }
    let (from, to) = (say::brief(a, k.today), say::brief(z, k.today));
    let days = say::long(i64::from(z - a + 1) * DAY);
    format!("{from} – {to} ({days})")
}
fn alarms_text(list: &[i32], whole: bool, k: &Look) -> String {
    let one = |m: &i32| say::alarm(*m, whole, k.twelve);
    list.iter().map(one).collect::<Vec<_>>().join(" · ")
}
