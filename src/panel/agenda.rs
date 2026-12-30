//! La página Calendario grande: mes, semana o lista a la izquierda; el día, la ficha y lo que se
//! escribe a la derecha. El mes y la semana se tocan con el puntero desde `agenda/page.rs`.
pub(super) mod side;
use super::*;
use crate::{
    agenda::{
        self,
        board::{lanes, slices, Board, Do, Grid, View},
        say,
        store::Item,
        time::{clock_of, date, day_of, week, weekday, Day, DAY},
        words::Sense,
    },
    system::MONTHS,
    theme::{mix, ratio},
    themes::worst,
};
use std::rc::Rc;

pub(super) const SIZE: (i32, i32) = (1000, 680);
const TOP: i32 = 56;
const LOW: i32 = 664;
const LEFT: i32 = 16;
const MAIN: i32 = 686;
/// Alto de una hora y ancho de la columna que las nombra.
const HOUR: i32 = 44;
const CLOCK: i32 = 48;
/// Alto de un renglón de eventos en el mes.
const CHIP: i32 = 19;

pub(super) fn act(d: Do) -> Action {
    Action::Agenda(agenda::Do::Page(d))
}
/// Los colores de un evento sobre este tema.
#[derive(Clone, Copy)]
pub(super) struct Tone {
    pub bar: u32,
    pub fill: u32,
    /// La letra secundaria, legible sobre `fill`.
    pub dim: u32,
}
/// Guarda los que ya calculó: un mes entero repite los mismos pocos.
#[derive(Default)]
pub(super) struct Tones(Vec<(u32, Tone)>);
impl Tones {
    pub fn of(&mut self, t: &Theme, color: u32) -> Tone {
        if let Some((_, tone)) = self.0.iter().find(|v| v.0 == color) {
            return *tone;
        }
        let new = tone(t, color);
        self.0.push((color, new));
        new
    }
}
pub(super) fn tone(t: &Theme, color: u32) -> Tone {
    if t.contrast {
        // Con contraste alto solo valen los colores del sistema.
        return Tone {
            bar: t.accent,
            fill: t.tile,
            dim: t.fg,
        };
    }
    let color = color | 0xff00_0000;
    // Una marca no es texto: le alcanza con 3 a 1.
    let bar = (0..=20)
        .map(|i| mix(color, t.fg, i as f32 / 20.))
        .find(|c| worst(*c, t.panel) >= 3.)
        .unwrap_or(t.fg);
    let reads = |ink: u32, k: f32| {
        [0, 0xff_ffff].iter().all(|behind| {
            let under = mix(*behind, t.panel, (t.panel >> 24) as f32 / 255.);
            ratio(ink, mix(under, color, k)) >= 4.5
        })
    };
    let k = [0.26, 0.2, 0.14, 0.08]
        .into_iter()
        .find(|k| reads(t.fg, *k));
    let k = k.unwrap_or(0.04);
    let dim = (0..=10)
        .map(|i| mix(t.muted, t.fg, i as f32 / 10.))
        .find(|c| reads(*c, k))
        .unwrap_or(t.fg);
    let fill = if t.glass {
        alpha(color, k)
    } else {
        mix(t.bg, color, k)
    };
    Tone { bar, fill, dim }
}
/// El mes con su año, como título.
fn month_title(at: Day) -> String {
    let (y, m, _) = date(at);
    format!("{} {y}", tr!(MONTHS[m as usize - 1]))
}
/// «28 dic 2026 – 3 ene 2027», sin repetir lo que es igual.
fn week_title(from: Day) -> String {
    let (a, b) = (date(from), date(from + 6));
    let month = |m: i32| {
        let s: String = say::month_name(m).chars().take(3).collect();
        if crate::lang::spanish() {
            s.to_lowercase()
        } else {
            s
        }
    };
    let (m, n) = (month(a.1), month(b.1));
    if crate::lang::spanish() {
        let left = match (a.0 == b.0, a.1 == b.1) {
            (true, true) => a.2.to_string(),
            (true, _) => format!("{} {m}", a.2),
            _ => format!("{} {m} {}", a.2, a.0),
        };
        format!("{left} – {} {n} {}", b.2, b.0)
    } else {
        let left = match a.0 == b.0 {
            true => format!("{m} {}", a.2),
            false => format!("{m} {}, {}", a.2, a.0),
        };
        let right = match a.1 == b.1 {
            true => b.2.to_string(),
            false => format!("{n} {}", b.2),
        };
        format!("{left} – {right}, {}", b.0)
    }
}
/// «Lun», «Mon».
pub(super) fn three(w: i32) -> String {
    say::day_name(w).chars().take(3).collect()
}
/// Cómo se nombra un día para quien no ve la pantalla.
pub(super) fn day_label(on: Day, today: Day, n: usize) -> String {
    let day = say::day(on, today);
    match n {
        0 => day,
        1 => say!("{day}, 1 evento", "{day}, 1 event"),
        n => say!("{day}, {n} eventos", "{day}, {n} events"),
    }
}
pub(super) fn count_on(list: &[Item], on: Day) -> usize {
    let has = |i: &&Item| (i.days().0..=i.days().1).contains(&on);
    list.iter().filter(has).count()
}
/// Todo lo que las partes de la página necesitan saber del momento.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub how: Sense,
    pub today: Day,
    /// Ahora, en UTC.
    pub now: i64,
    pub first: i32,
    pub twelve: bool,
    pub weeks: bool,
}
impl Look {
    pub fn new(c: &Config) -> Self {
        let how = agenda::sense();
        Self {
            how,
            today: how.today,
            now: agenda::now(),
            first: c.agenda.first_day(),
            twelve: c.clock12,
            weeks: c.agenda.weeks,
        }
    }
}
impl Panel {
    pub fn board_items(&mut self, from: Day, days: i32, how: &Sense) -> Rc<Vec<Item>> {
        agenda::with(|b| self.board.items(b, from, days, how))
    }
}
impl Painter<'_> {
    pub(super) fn agenda(&mut self, c: &Config) {
        let k = Look::new(c);
        let board = &mut self.p.board;
        if board.day == 0 {
            (board.day, board.page) = (k.today, k.today)
        }
        board.blocks.clear();
        board.drawn.clear();
        board.grid = Grid::default();
        self.head(&k);
        match self.p.board.view {
            View::Month => self.month(&k),
            View::Week => self.week_view(&k),
            View::List => self.ahead(&k),
        }
        self.side(c, &k)
    }
    fn head(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let Board {
            view, page, day, ..
        } = self.p.board;
        let title = match view {
            View::Month => month_title(page),
            View::Week => week_title(self.p.board.span(k.first).0),
            View::List => {
                let from = say::near(day, k.today);
                // «Hoy» y «mañana» van en minúscula; el nombre de un día en inglés, no.
                let near = (day - k.today).abs() <= 1;
                let from = if near {
                    from.to_lowercase()
                } else {
                    lower(&from)
                };
                say!("Desde {}", "From {}", from)
            }
        };
        b.text(&title, [20, 9, 338, 33], 20, t.fg, true, false);
        let (before, after) = (tr!("Anterior"), tr!("Siguiente"));
        self.icon(
            [366, 9, 32, 32],
            "\u{e76b}",
            before,
            act(Do::Step(-1)),
            false,
        );
        self.button([400, 9, 54, 32], tr!("Hoy"), act(Do::Today), false);
        self.icon([456, 9, 32, 32], "\u{e76c}", after, act(Do::Step(1)), false);
        let names = [tr!("Mes"), tr!("Semana"), tr!("Agenda")];
        b.rect(492, 9, 210, 32, t.inner, self.surface);
        for (i, (v, _)) in View::ALL.into_iter().enumerate() {
            let area = [492 + i as i32 * 70, 9, 70, 32];
            let on = v == view;
            if on {
                b.rect(area[0], 9, 70, 32, t.inner, t.tile);
                if t.contrast {
                    b.stroke(area, t.inner, t.border, t.accent)
                }
            }
            self.glow(area, t.inner);
            b.text(names[i], [area[0] + 2, 9, 66, 32], 13, t.fg, on, true);
            self.push(area, names[i], act(Do::View(v)));
            self.tab(on)
        }
        let mut x = 914;
        let mut put = |ui: &mut Self, glyph: &str, name: &str, a: Action| {
            ui.icon([x, 9, 34, 32], glyph, name, a, false);
            x -= 36
        };
        put(self, "\u{e73f}", tr!("Achicar"), act(Do::Grow(None)));
        put(
            self,
            "\u{e713}",
            tr!("Ajustes del calendario"),
            Action::Settings(section::AGENDA),
        );
        let feeds = agenda::with(|b| b.list.iter().any(|c| c.def.feed));
        if feeds {
            let a = Action::Agenda(agenda::Do::Refresh);
            put(self, "\u{e72c}", tr!("Actualizar los calendarios"), a)
        }
        let wide = x - side::X + 26;
        let new = tr!("Evento nuevo");
        self.button([side::X, 9, wide.min(130), 32], new, act(Do::New), true)
    }
    fn month(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let (from, days) = self.p.board.span(k.first);
        let list = self.p.board_items(from, days, &k.how);
        let gutter = if k.weeks { 28 } else { 0 };
        let grid = Grid {
            area: [LEFT + gutter, TOP + 22, MAIN - gutter, LOW - TOP - 22],
            first: from,
            rows: days / 7,
            hour: 0,
        };
        self.p.board.grid = grid;
        let month = date(self.p.board.page).1;
        for col in 0..7 {
            let w = weekday(from + col);
            let area = [grid.x(col) + 9, TOP, 80, 20];
            b.text(&three(w), area, 11, t.muted, true, false)
        }
        let mut tones = Tones::default();
        for row in 0..grid.rows {
            let (y, h) = (grid.y(row), grid.y(row + 1) - grid.y(row));
            b.rect(LEFT, y, MAIN, 1, 0, t.soft(0.1));
            let first = from + row * 7;
            if k.weeks {
                let n = week(first, k.first).1.to_string();
                b.text(&n, [LEFT, y + 5, 24, 22], 11, t.muted, false, true)
            }
            for col in 0..7 {
                let on = first + col;
                let (x, w) = (grid.x(col), grid.x(col + 1) - grid.x(col));
                let cell = [x + 1, y + 2, w - 2, h - 3];
                let chosen = on == self.p.board.day;
                if chosen {
                    b.rect(cell[0], cell[1], cell[2], cell[3], t.inner, t.soft(0.07));
                    b.stroke(cell, t.inner, 1.5, t.accent)
                }
                let name = day_label(on, k.today, count_on(&list, on));
                self.target(cell, &name, act(Do::Pick(on)));
                self.says(Role::Item, State::Chosen(chosen), "", "");
                let (_, m, d) = date(on);
                let number = if d == 1 {
                    let name: String = say::month_name(m).chars().take(3).collect();
                    format!("{d} {}", lower(&name))
                } else {
                    d.to_string()
                };
                if on == k.today {
                    let wide = b.measure(&number, 12, true).max(12) + 12;
                    b.rect(x + 5, y + 5, wide, 22, 11, t.accent);
                    let ink = if t.contrast { t.bg } else { on_accent(t) };
                    b.text(&number, [x + 5, y + 5, wide, 22], 12, ink, true, true)
                } else {
                    let col = if m == month { t.fg } else { t.muted };
                    let area = [x + 9, y + 5, 60, 22];
                    b.text(&number, area, 12, col, m == month, false)
                }
            }
            let room = ((h - 32) / CHIP).max(1) as usize;
            let all = lanes(&list, first, false);
            // Si en un día no entran todos, su último renglón dice cuántos faltan.
            let mut most = [room; 7];
            for col in 0..7 {
                let last = all.iter().filter(|l| (l.from..=l.to).contains(&col));
                if last.map(|l| l.row + 1).max().unwrap_or(0) > room {
                    most[col as usize] = room - 1
                }
            }
            let mut more = [0; 7];
            for l in &all {
                let own = l.from as usize..=l.to as usize;
                if own.clone().any(|c| l.row >= most[c]) {
                    own.for_each(|c| more[c] += 1);
                    continue;
                }
                let i = &list[l.item];
                let (a, z) = i.days();
                let (x, end) = (grid.x(l.from), grid.x(l.to + 1));
                let area = [x + 4, y + 28 + l.row as i32 * CHIP, end - x - 8, CHIP - 2];
                let ends = [a >= first, z < first + 7];
                self.chip(k, &mut tones, i, area, ends);
                self.p.board.blocks.push((area, i.clone()))
            }
            for (col, n) in more.into_iter().enumerate().filter(|m| m.1 > 0) {
                let x = grid.x(col as i32);
                let y = y + 28 + most[col] as i32 * CHIP;
                let text = say!("{n} más", "{n} more");
                b.text(
                    &format!("+{text}"),
                    [x + 9, y, 80, CHIP - 2],
                    11,
                    t.muted,
                    true,
                    false,
                )
            }
        }
    }
    /// Un evento en un renglón. `ends`: si empieza y termina en esta semana.
    fn chip(&mut self, k: &Look, tones: &mut Tones, i: &Item, [x, y, w, h]: Area, ends: [bool; 2]) {
        let (b, t) = (self.b, self.t);
        let tone = tones.of(t, i.color);
        let ghost = i.key.uid.is_empty();
        let chosen = !ghost && self.p.board.key.as_ref() == Some(&i.key);
        let past = i.end <= k.now;
        let ink = match past && !chosen {
            true if i.band() => tone.dim,
            true => t.muted,
            false => t.fg,
        };
        if i.band() || ghost || chosen {
            // Lo que sigue en otra semana llega hasta el borde.
            let left = if ends[0] { x } else { x - 4 };
            let right = if ends[1] { x + w } else { x + w + 4 };
            b.rect(left, y, right - left, h, 5, tone.fill);
            if ends[0] {
                b.rect(left, y, 3, h, 1, tone.bar)
            }
            if ghost || chosen || t.contrast {
                b.stroke([left, y, right - left, h], 5, 1.5, tone.bar)
            }
        } else {
            b.rect(x + 3, y + h / 2 - 3, 6, 6, 3, tone.bar)
        }
        let text = [x + 12, y, w - 14, h];
        let title = i.title();
        let mut room = text[2];
        if !i.band() {
            let clock = say::clock(clock_of(i.from), k.twelve);
            let wide = b.measure(&clock, 10, false);
            if b.measure(title, 11, false) + wide + 4 <= room {
                room -= wide;
                let area = [text[0] + room, y, wide + 4, h];
                b.text(&clock, area, 10, t.muted, false, false)
            }
        }
        b.text(title, [text[0], y, room, h], 11, ink, false, false);
        if self.p.board.over.as_ref() == Some(&i.key) {
            b.rect(x, y, w, h, 5, alpha(t.fg, 0.1))
        }
    }
    fn week_view(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let (from, _) = self.p.board.span(k.first);
        let list = self.p.board_items(from, 7, &k.how);
        let x0 = LEFT + CLOCK;
        let mut grid = Grid {
            area: [x0, TOP, MAIN - CLOCK, 0],
            first: from,
            rows: 1,
            hour: HOUR,
        };
        if k.weeks {
            let n = week(from, k.first).1;
            let text = say!("S{n}", "W{n}");
            b.text(
                &text,
                [LEFT, TOP + 6, CLOCK - 8, 32],
                11,
                t.muted,
                true,
                true,
            )
        }
        for col in 0..7 {
            let on = from + col;
            let (x, w) = (grid.x(col), grid.x(col + 1) - grid.x(col));
            let area = [x + 1, TOP, w - 2, 42];
            let chosen = on == self.p.board.day;
            if chosen {
                b.rect(area[0], TOP, area[2], 42, t.inner, t.soft(0.07));
                b.stroke(area, t.inner, 1.5, t.accent)
            }
            let name = day_label(on, k.today, count_on(&list, on));
            self.target(area, &name, act(Do::Pick(on)));
            self.says(Role::Item, State::Chosen(chosen), "", "");
            let number = date(on).2.to_string();
            let mid = x + w / 2;
            b.text(
                &three(weekday(on)),
                [x, TOP + 5, w / 2, 32],
                12,
                t.muted,
                false,
                true,
            );
            if on == k.today {
                b.rect(mid + 1, TOP + 7, 28, 28, 14, t.accent)
            }
            let ink = match on == k.today {
                true if t.contrast => t.bg,
                true => on_accent(t),
                false => t.fg,
            };
            b.text(&number, [mid + 1, TOP + 7, 28, 28], 14, ink, true, true)
        }
        let mut tones = Tones::default();
        // Lo de todo el día, arriba de las horas: hasta tres renglones.
        let bands = lanes(&list, from, true);
        let rows = bands.iter().map(|l| l.row + 1).max().unwrap_or(0);
        let shown = rows.min(3);
        let y = TOP + 47;
        for l in &bands {
            if l.row >= shown || rows > 3 && l.row == 2 {
                continue;
            }
            let i = &list[l.item];
            let (a, z) = i.days();
            let (x, end) = (grid.x(l.from), grid.x(l.to + 1));
            let area = [x + 4, y + l.row as i32 * 20, end - x - 8, 18];
            self.chip(k, &mut tones, i, area, [a >= from, z < from + 7]);
            self.p.board.blocks.push((area, i.clone()))
        }
        if rows > 3 {
            for col in 0..7 {
                let own = bands.iter().filter(|l| (l.from..=l.to).contains(&col));
                let n = own.filter(|l| l.row >= 2).count();
                if n > 0 {
                    let text = say!("{n} más", "{n} more");
                    let area = [grid.x(col) + 9, y + 40, 80, 18];
                    b.text(&format!("+{text}"), area, 11, t.muted, true, false)
                }
            }
        }
        let top = y + shown as i32 * 20 + if shown > 0 { 4 } else { 0 };
        let tall = LOW - top;
        (grid.area[1], grid.area[3]) = (top, tall);
        self.p.board.grid = grid;
        let most = 24 * HOUR - tall;
        let scroll = match self.p.board.scroll {
            Some(s) => s.clamp(0, most),
            None => start_at(&list, from, k).clamp(0, most),
        };
        self.p.board.scroll = Some(scroll);
        b.rect(LEFT, top - 1, MAIN, 1, 0, t.soft(0.14));
        b.clip([LEFT, top, MAIN, tall]);
        let col = self.p.board.day - from;
        if (0..7).contains(&col) {
            let (x, end) = (grid.x(col), grid.x(col + 1));
            b.rect(x + 1, top, end - x - 1, tall, 0, t.soft(0.035))
        }
        for h in 0..=24 {
            let y = top + h * HOUR - scroll;
            if y < top - HOUR || y > LOW + 10 {
                continue;
            }
            b.rect(x0 - 4, y, MAIN - CLOCK + 4, 1, 0, t.soft(0.09));
            if h > 0 && h < 24 {
                let text = say::clock(i64::from(h) * 3600, k.twelve);
                let area = [LEFT, y - 9, CLOCK - 8, 18];
                b.text(&text, area, 11, t.muted, false, true)
            }
        }
        for col in 1..7 {
            b.rect(grid.x(col), top, 1, tall, 0, t.soft(0.06))
        }
        for col in 0..7 {
            // El más corto igual tiene que poder leerse y agarrarse.
            let least = i64::from(20 * 3600 / HOUR);
            for s in slices(&list, from + col, least) {
                let (x, w) = (grid.x(col) + 2, (grid.x(col + 1) - grid.x(col) - 4) as f32);
                let px = |v: i64| (v * i64::from(HOUR) / 3600) as i32;
                let left = x + (w * s.left).round() as i32;
                let right = x + (w * s.right).round() as i32;
                let (y, end) = (top + px(s.top) - scroll, top + px(s.end) - scroll);
                if end < top || y > LOW {
                    continue;
                }
                let area = [left, y + 1, right - left - 1, end - y - 1];
                self.block(k, &mut tones, &list[s.item], area);
                self.p.board.blocks.push((area, list[s.item].clone()))
            }
        }
        let col = k.today - from;
        if (0..7).contains(&col) {
            let y = top + (k.how.now * i64::from(HOUR) / 3600) as i32 - scroll;
            b.rect(
                grid.x(col),
                y - 1,
                grid.x(col + 1) - grid.x(col),
                2,
                0,
                t.alert,
            );
            b.rect(grid.x(col) - 4, y - 4, 8, 8, 4, t.alert)
        }
        b.unclip();
        let thumb = tall * tall / (24 * HOUR);
        let at = top + (tall - thumb) * scroll / most.max(1);
        b.rect(LEFT + MAIN + 2, at, 3, thumb, 1, t.soft(0.25))
    }
    fn block(&mut self, k: &Look, tones: &mut Tones, i: &Item, area: Area) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = area;
        let tone = tones.of(t, i.color);
        let ghost = i.key.uid.is_empty();
        let chosen = !ghost && self.p.board.key.as_ref() == Some(&i.key);
        let ink = if i.end <= k.now && !chosen {
            tone.dim
        } else {
            t.fg
        };
        // Dos bloques vecinos no se mezclan aunque el panel sea translúcido.
        b.rect(x, y, w, h, 6, tone.fill);
        b.rect(x, y, 3, h, 1, tone.bar);
        if ghost || chosen || t.contrast {
            b.stroke(area, 6, if chosen { 2. } else { 1.5 }, tone.bar)
        }
        if self.p.board.over.as_ref() == Some(&i.key) {
            b.rect(x, y, w, h, 6, alpha(t.fg, 0.08))
        }
        let clock = say::clock(clock_of(i.from), k.twelve);
        let wide = w - 10;
        if wide < 14 {
            return;
        }
        if h < 34 {
            let side = b.measure(&clock, 10, false);
            let own = b.measure(i.title(), 11, false);
            let room = if own + side + 4 <= wide {
                b.text(
                    &clock,
                    [x + w - side - 2, y, side + 4, h],
                    10,
                    tone.dim,
                    false,
                    false,
                );
                wide - side
            } else {
                wide
            };
            b.text(
                i.title(),
                [x + 7, y, room, h.min(20)],
                11,
                ink,
                false,
                false,
            );
            return;
        }
        let lines = ((h - 20) / 16).clamp(1, 4);
        let title = i.title();
        // Una palabra que no entra se corta con puntos: partida por la mitad no se lee.
        let whole = title.split(' ').all(|w| b.measure(w, 12, false) <= wide);
        let need = b.measure(title, 12, false) / wide.max(1) + 1;
        let used = if whole { need.min(lines) } else { 1 };
        b.paragraph(title, [x + 7, y + 3, wide, 17 * used], used, 12, ink);
        let mut y = y + 4 + 16 * used;
        let hours = i.hours(day_of(i.from), k.twelve);
        let hours = if b.measure(&hours, 10, false) <= wide {
            hours
        } else {
            clock
        };
        for text in [hours.as_str(), &i.place] {
            if y + 14 > area[1] + h || text.is_empty() {
                break;
            }
            b.text(text, [x + 7, y, wide, 14], 10, tone.dim, false, false);
            y += 14
        }
    }
    /// Los próximos días que tienen algo, uno abajo del otro.
    fn ahead(&mut self, k: &Look) {
        let (b, t) = (self.b, self.t);
        let (from, days) = self.p.board.span(k.first);
        let list = self.p.board_items(from, days, &k.how);
        let mut rows: Vec<(Day, Vec<&Item>)> = vec![];
        for on in from..from + days {
            let own: Vec<&Item> = list
                .iter()
                .filter(|i| i.days().0 == on || on == from && i.days().0 < on)
                .collect();
            if !own.is_empty() {
                rows.push((on, own))
            }
        }
        let (head, line) = (40, 44);
        let total: i32 = rows
            .iter()
            .map(|r| head + line * r.1.len() as i32 + 8)
            .sum();
        let tall = LOW - TOP;
        if rows.is_empty() {
            b.glyph("\u{e787}", [LEFT, 240, MAIN, 60], 40, t.muted);
            let text = tr!("Nada agendado en los próximos tres meses");
            b.text(text, [LEFT, 306, MAIN, 28], 15, t.fg, true, true);
            let hint = tr!("Escribí un evento a la derecha, como «Dentista mañana 15:30».");
            b.text(hint, [LEFT, 334, MAIN, 24], 13, t.muted, false, true);
            return;
        }
        self.p.top = TOP;
        self.p.height = tall;
        self.p.total = total;
        self.p.scroll = self.p.scroll.clamp(0, (total - tall).max(0));
        self.p.list.start = self.p.hits.len();
        b.clip([LEFT, TOP, MAIN, tall]);
        let mut tones = Tones::default();
        let mut y = TOP - self.p.scroll;
        for (on, own) in rows {
            let seen = |y: i32, h: i32| y + h > TOP && y < LOW;
            if seen(y, head) {
                let number = date(on).2.to_string();
                let ink = if on == k.today { t.accent } else { t.fg };
                b.text(&number, [LEFT + 4, y + 4, 40, 32], 22, ink, true, false);
                let near = say::near(on, k.today);
                let full = say::day(on, k.today);
                let text = match (on - k.today).abs() <= 1 {
                    true => format!("{near} · {full}"),
                    false => full,
                };
                b.text(&text, [LEFT + 48, y + 6, 400, 30], 13, ink, true, false);
                b.rect(LEFT + 4, y + head - 3, MAIN - 16, 1, 0, t.soft(0.1))
            }
            y += head;
            for i in own {
                if seen(y, line) {
                    self.ahead_row(k, &mut tones, i, on, y)
                }
                let area = [LEFT, y + 1, MAIN - 8, line - 2];
                let day = say::day(on, k.today);
                let name = format!("{}, {day}, {}", i.title(), i.hours(on, k.twelve));
                self.target(area, &name, act(Do::Show(i.key.clone())));
                y += line
            }
            y += 8
        }
        self.p.list.end = self.p.hits.len();
        b.unclip();
        if total > tall {
            let thumb = (tall * tall / total).max(20);
            let at = TOP + (tall - thumb) * self.p.scroll / (total - tall);
            b.rect(LEFT + MAIN + 2, at, 3, thumb, 1, t.soft(0.25))
        }
    }
    fn ahead_row(&mut self, k: &Look, tones: &mut Tones, i: &Item, on: Day, y: i32) {
        let (b, t) = (self.b, self.t);
        let tone = tones.of(t, i.color);
        let area = [LEFT, y + 1, MAIN - 8, 42];
        if self.p.board.key.as_ref() == Some(&i.key) {
            b.rect(area[0], area[1], area[2], area[3], t.inner, t.tile)
        }
        let past = i.end <= k.now;
        let ink = if past { t.muted } else { t.fg };
        b.text(
            &i.hours(on, k.twelve),
            [LEFT + 48, y, 130, 44],
            12,
            t.muted,
            false,
            false,
        );
        b.rect(LEFT + 184, y + 9, 4, 26, 2, tone.bar);
        let more = if i.place.is_empty() {
            String::new()
        } else {
            i.place.clone()
        };
        let wide = if more.is_empty() { 470 } else { 300 };
        b.text(i.title(), [LEFT + 198, y, wide, 44], 14, ink, true, false);
        b.text(&more, [LEFT + 504, y, 160, 44], 12, t.muted, false, false)
    }
}
/// Dónde empieza a verse la semana: lo primero que haya, o la mañana.
fn start_at(list: &[Item], from: Day, k: &Look) -> i32 {
    let timed = list.iter().filter(|i| !i.band());
    let first = timed
        .filter(|i| day_of(i.from) >= from)
        .map(|i| clock_of(i.from))
        .min()
        .unwrap_or(8 * 3600);
    let now = (from..from + 7).contains(&k.today).then_some(k.how.now);
    let at = first.min(8 * 3600).min(now.unwrap_or(DAY).max(6 * 3600));
    ((at - 1800).max(0) * i64::from(HOUR) / 3600) as i32
}
/// El texto que va sobre el acento: el del fondo o el otro, el que se lea.
pub(super) fn on_accent(t: &Theme) -> u32 {
    let (bg, fg) = (t.bg | 0xff00_0000, t.fg);
    if ratio(bg, t.accent) >= ratio(fg, t.accent) {
        bg
    } else {
        fg
    }
}
/// En medio de una frase, en español, los días y los meses van en minúscula.
pub(super) fn lower(s: &str) -> String {
    if crate::lang::spanish() {
        s.to_lowercase()
    } else {
        s.to_owned()
    }
}

#[test]
fn events_are_readable_in_every_color() {
    let mut c = Config::parse(include_str!("../../config.example.toml")).unwrap();
    c.wallpaper = false;
    for (mode, glass) in [
        ("dark", false),
        ("dark", true),
        ("light", false),
        ("light", true),
    ] {
        c.mode = mode.into();
        let t = Theme::with(&c, "", glass);
        for color in agenda::store::COLORS.into_iter().chain([0, 0xffffff]) {
            let tone = tone(&t, color);
            for behind in [0, 0xffffff] {
                let over = |layer: u32, under| mix(under, layer, (layer >> 24) as f32 / 255.);
                let panel = over(t.panel, behind);
                let under = over(tone.fill, panel);
                let marks = [
                    ratio(t.fg, under),
                    ratio(tone.dim, under),
                    ratio(tone.bar, panel),
                ];
                assert!(
                    marks[0] >= 4.4 && marks[1] >= 4.4 && marks[2] >= 2.9,
                    "{mode} {glass} {color:06x} {behind:06x}: {marks:?}"
                );
            }
        }
    }
}
