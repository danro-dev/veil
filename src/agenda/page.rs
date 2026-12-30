//! La página Calendario con las manos encima: el teclado, el puntero y lo que hace cada botón.
use super::{
    board::{usual, Ask, Change, Do, Draft, Drag, Side, Slot, View},
    event::{uid, Event, Scope},
    here, sense,
    store::Key,
    time::{add_months, date, day_of, wall, Day, Wall},
};
use crate::{
    clips,
    desk::{line_of, Go, Key as Stroke, Reply, Touch},
    panel::{Action, Page},
    recovery, Ui,
};
use std::time::Instant;
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

/// Lo que baja la semana con cada vuelta de la rueda.
const STEP: i32 = 44;
/// Cuánto hay que mover para que deje de ser un clic.
const SLACK: i32 = 4;

fn act(d: Do) -> Action {
    Action::Agenda(super::Do::Page(d))
}
fn down(k: u16) -> bool {
    (unsafe { GetKeyState(k.into()) }) < 0
}
impl Ui {
    /// Antes de mostrar la página: lo último de cada calendario, y hoy. Lo que se estaba escribiendo
    /// sigue ahí aunque se haya cerrado.
    pub fn board_fill(&mut self) {
        self.agenda_look();
        let today = here().0;
        let target = self.agenda_target("");
        let known = super::with(|b| b.owned().any(|c| c.def.id == self.panel.board.target));
        let b = &mut self.panel.board;
        b.view = View::read(&self.c.agenda.view);
        if !known {
            b.target = target
        }
        (b.scroll, b.drag, b.over, b.note, b.click) = Default::default();
        if b.draft.is_some() {
            return;
        }
        (b.day, b.page) = (today, today);
        (b.side, b.key, b.ask, b.fault, b.focus) = Default::default();
        b.forget_quick()
    }
    fn board_show(&mut self) {
        if !self.on_page(Page::Agenda) {
            self.open(Page::Agenda)
        }
    }
    pub fn board_open(&mut self, day: Option<Day>) {
        self.board_show();
        if let Some(day) = day {
            self.panel.board.pick(day);
        }
        self.panel()
    }
    pub fn board_event(&mut self, key: &Key) {
        self.agenda_wait();
        let found = super::with(|b| b.find_item(key));
        self.board_show();
        let b = &mut self.panel.board;
        if b.draft.is_some() {
            // Primero hay que terminar lo que se está escribiendo.
            return self.panel();
        }
        match found {
            Some(i) => {
                let day = i.days().0;
                let (from, days) = b.span(self.c.agenda.first_day());
                if !(from..from + days).contains(&day) {
                    b.page = day
                }
                b.day = day;
                (b.key, b.side, b.note, b.focus) = (Some(key.clone()), Side::Card, None, None)
            }
            None => b.note = Some((tr!("Ese evento ya no está.").into(), false)),
        }
        self.panel()
    }
    pub fn board_new(&mut self) {
        self.agenda_wait();
        self.board_show();
        self.board_do(Do::New)
    }
    pub fn board_quick(&mut self, text: &str) {
        self.agenda_wait();
        self.board_show();
        let b = &mut self.panel.board;
        if b.draft.is_none() {
            b.side = Side::Day;
            b.quick = crate::desk::Text::new(text);
            b.enter(Slot::Quick);
            b.listen(&sense())
        }
        self.panel()
    }
    /// Empieza un evento en ese tramo, sin nada escrito.
    fn board_begin(&mut self, from: Wall, to: Wall) {
        let home = super::with(|b| b.home.clone());
        let mut base = Event {
            uid: uid(),
            zone: home.clone(),
            alarms: self.c.agenda.remind().into_iter().collect(),
            ..Default::default()
        };
        super::board::place(&mut base, [from, to], false, &home);
        let cal = self.panel.board.target.clone();
        let twelve = self.c.clock12;
        self.panel.board.key = None;
        let draft = Draft::new(cal, base, &home);
        self.panel.board.begin(draft, &sense(), twelve)
    }
    /// Lo que quedó hecho y cómo se cuenta.
    fn board_done(&mut self, done: Result<Key, String>, text: &str) {
        self.agenda_changed();
        let b = &mut self.panel.board;
        match done {
            Ok(key) => {
                let item = super::with(|book| book.find_item(&key));
                b.leave_form();
                b.target.clone_from(&key.cal);
                if let Some(i) = item {
                    (b.day, b.page) = (i.days().0, i.days().0);
                    (b.key, b.side) = (Some(key), Side::Card)
                }
                b.note = Some((text.into(), true))
            }
            Err(why) if b.draft.is_some() => {
                b.side = Side::Form;
                b.fault = Some((None, why))
            }
            Err(why) => b.note = Some((why, false)),
        }
    }
    fn board_save(&mut self) {
        let (how, twelve) = (sense(), self.c.clock12);
        let home = super::with(|b| b.home.clone());
        let b = &mut self.panel.board;
        if !b.commit(&how, twelve) {
            return;
        }
        let event = match b.build(&home) {
            Ok(e) => e,
            Err(fault) => {
                b.fault = Some(fault);
                return;
            }
        };
        let Some(d) = &b.draft else { return };
        let cal = d.cal.clone();
        let Some(key) = d.key.clone() else {
            let done = super::change(|b| b.add(&cal, event));
            return self.board_done(done, tr!("Evento agregado"));
        };
        if !b.changed(&home) && cal == key.cal {
            return b.leave_form();
        }
        let same = d.same_rule(&home);
        self.board_change(key, cal, event, same)
    }
    /// Guarda un cambio, preguntando antes a cuáles si se repite.
    fn board_change(&mut self, key: Key, cal: String, event: Event, same: bool) {
        let repeats = super::with(|b| b.event(&key).is_some_and(Event::repeats));
        if repeats {
            let b = &mut self.panel.board;
            // Una sola vez no puede tener su propia repetición.
            let scopes = match same {
                true => vec![Scope::One, Scope::Rest, Scope::All],
                false => vec![Scope::Rest, Scope::All],
            };
            b.ask = Some(Ask {
                key,
                what: Change::Save(cal, Box::new(event)),
                scopes,
                back: b.side,
            });
            (b.side, b.focus) = (Side::Ask, None);
            return;
        }
        let done = super::change(|b| b.edit(&key, &cal, Scope::All, event));
        self.board_done(done, tr!("Cambios guardados"))
    }
    fn board_erase(&mut self, key: &Key, scope: Scope) {
        let done = super::change(|b| b.remove(key, scope));
        self.agenda_changed();
        let b = &mut self.panel.board;
        b.note = Some(match done {
            Ok(()) => {
                (b.side, b.key, b.ask) = (Side::Day, None, None);
                (tr!("Evento borrado").into(), true)
            }
            Err(why) => (why, false),
        })
    }
    pub fn board_do(&mut self, what: Do) {
        let (how, twelve) = (sense(), self.c.clock12);
        let typing = matches!(
            what,
            Do::Field(_) | Do::Save | Do::Cancel | Do::Accept | Do::More
        );
        // Pulsar otra cosa termina el campo que se estaba escribiendo.
        if !typing && self.panel.board.focus.is_some() {
            if !self.panel.board.commit(&how, twelve) {
                return self.panel();
            }
            if self.panel.board.draft.is_some() {
                self.panel.board.focus = None
            }
        }
        let b = &mut self.panel.board;
        match what {
            Do::View(v) => {
                b.look(v);
                self.panel.scroll = 0;
                let mut c = self.c.clone();
                c.agenda.view = v.id().into();
                self.keep(c, false);
            }
            Do::Step(by) => b.go(by),
            Do::Month(by) => b.page = add_months(b.page, by),
            Do::Today => {
                b.pick(how.today);
                b.scroll = None;
                self.panel.scroll = 0
            }
            Do::Pick(day) => b.pick(day),
            Do::Show(key) => return self.board_event(&key),
            Do::New => {
                if b.draft.is_none() {
                    let from = usual(b.day, &how);
                    // Desde el calendario chico, la ficha se abre en el grande.
                    self.board_show();
                    self.panel.board.forget_quick();
                    self.board_begin(from, from + 3600)
                }
            }
            Do::Edit => self.board_edit(),
            Do::Save => self.board_save(),
            Do::Cancel => match b.ask.take() {
                Some(a) => b.side = a.back,
                None => {
                    let home = super::with(|b| b.home.clone());
                    let lost = b.changed(&home);
                    b.leave_form();
                    b.note = lost.then(|| (tr!("No se guardó nada").into(), false))
                }
            },
            Do::Delete => {
                if let Some(key) = b.key.clone() {
                    let found = super::with(|b| b.find_item(&key));
                    match found {
                        Some(i) if i.fixed => {}
                        Some(i) if i.repeats => {
                            b.ask = Some(Ask {
                                key,
                                what: Change::Drop,
                                scopes: vec![Scope::One, Scope::Rest, Scope::All],
                                back: Side::Card,
                            });
                            b.side = Side::Ask
                        }
                        _ => self.board_erase(&key, Scope::All),
                    }
                }
            }
            Do::Scope(scope) => {
                let Some(ask) = b.ask.take() else { return };
                match ask.what {
                    Change::Drop => self.board_erase(&ask.key, scope),
                    Change::Save(cal, e) => {
                        b.side = ask.back;
                        let done = super::change(|b| b.edit(&ask.key, &cal, scope, *e));
                        self.board_done(done, tr!("Cambios guardados"))
                    }
                }
            }
            Do::Undo => {
                let done = super::change(|b| b.undo());
                self.agenda_changed();
                let b = &mut self.panel.board;
                if b.draft.is_none() {
                    (b.side, b.key) = (Side::Day, None)
                }
                b.note = match done {
                    Ok(true) => Some((tr!("Deshecho").into(), false)),
                    Ok(false) => None,
                    Err(why) => Some((why, false)),
                }
            }
            Do::Field(slot) => {
                b.commit(&how, twelve);
                b.enter(slot);
                self.panel.keyboard = None
            }
            Do::Whole => {
                b.whole();
                b.show_times(&how, twelve)
            }
            Do::Side(side) => (b.side, b.fault) = (side, None),
            Do::Freq(f) => {
                b.freq(f);
                b.show_times(&how, twelve)
            }
            Do::Every(by) => {
                if let Some(r) = b.draft.as_mut().and_then(|d| d.rule.as_mut()) {
                    r.every = (r.every + by).clamp(1, 99)
                }
            }
            Do::Weekday(w) => {
                b.weekday(w);
                b.show_times(&how, twelve)
            }
            Do::Monthly(kind) => b.monthly(kind),
            Do::Stop(stop) => {
                b.stop(stop);
                b.show_times(&how, twelve);
                match stop {
                    super::board::Stop::Day => b.enter(Slot::Stop),
                    super::board::Stop::Count => b.enter(Slot::Count),
                    _ => {}
                }
            }
            Do::Alarm(m) => b.alarm(m),
            Do::Cal(id) => {
                if let Some(d) = &mut b.draft {
                    d.cal = id
                }
            }
            Do::Color(color) => {
                if let Some(d) = &mut b.draft {
                    d.color = color
                }
            }
            Do::Toggle(id) => {
                self.agenda_defs(true, |list| {
                    if let Some(d) = list.iter_mut().find(|d| d.id == id) {
                        d.on = !d.on
                    }
                });
            }
            Do::Accept => self.board_accept(),
            Do::More => {
                if let Some(h) = b.heard.clone() {
                    let home = super::with(|b| b.home.clone());
                    let e = h.event(&how, &home, self.c.agenda.remind());
                    let cal = self.board_target(&h.calendar);
                    let b = &mut self.panel.board;
                    b.forget_quick();
                    b.key = None;
                    b.begin(Draft::new(cal, e, &home), &how, twelve)
                }
            }
            Do::Copy => {
                if let Some(key) = b.key.clone() {
                    let found = super::with(|b| b.event(&key).map(|e| e.once(key.at)));
                    if let Some(mut e) = found {
                        e.uid = uid();
                        e.extra.clear();
                        let cal = b.target.clone();
                        let done = super::change(|b| b.add(&cal, e));
                        self.board_done(done, tr!("Copiado a tus eventos"))
                    }
                }
            }
            Do::Grow(Some(day)) => return self.board_open(Some(day)),
            Do::Grow(None) => return self.open(Page::Calendar),
        }
        self.panel()
    }
    fn board_target(&self, name: &str) -> String {
        if name.is_empty() {
            self.panel.board.target.clone()
        } else {
            self.agenda_target(name)
        }
    }
    fn board_edit(&mut self) {
        let Some(key) = self.panel.board.key.clone() else {
            return;
        };
        super::change(|b| b.refresh(&key.cal));
        let found = super::with(|b| {
            let c = b.calendar(&key.cal).filter(|c| !c.def.feed)?;
            let e = b.event(&key)?.once(key.at);
            Some((c.def.id.clone(), e, b.home.clone()))
        });
        let Some((cal, e, home)) = found else { return };
        let mut draft = Draft::new(cal, e, &home);
        draft.key = Some(key);
        let twelve = self.c.clock12;
        self.panel.board.begin(draft, &sense(), twelve)
    }
    fn board_accept(&mut self) {
        let how = sense();
        let Some(h) = self.panel.board.heard.clone() else {
            return;
        };
        let home = super::with(|b| b.home.clone());
        let e = h.event(&how, &home, self.c.agenda.remind());
        let cal = self.board_target(&h.calendar);
        let done = super::change(|b| b.add(&cal, e));
        if done.is_ok() {
            self.panel.board.forget_quick()
        }
        self.board_done(done, tr!("Evento agregado"));
        // Listo para escribir otro.
        self.panel.board.side = Side::Day;
        self.panel.board.focus = Some(Slot::Quick)
    }
    /// Un campo cambió desde un lector de pantalla.
    pub fn board_write(&mut self, slot: Slot, text: &str) {
        self.board_do(Do::Field(slot));
        if let Some(t) = self.panel.board.text_mut(slot) {
            t.all();
            if text.is_empty() {
                t.erase(Go::Left);
            } else {
                t.insert(text, Instant::now());
            }
        }
        self.board_typed(slot);
        self.panel.board.commit(&sense(), self.c.clock12);
        self.panel()
    }
    fn board_typed(&mut self, slot: Slot) {
        let b = &mut self.panel.board;
        b.note = None;
        if b.fault
            .as_ref()
            .is_some_and(|f| f.0.is_none_or(|s| s == slot))
        {
            b.fault = None
        }
        if slot == Slot::Quick {
            b.listen(&sense())
        }
    }
    fn board_reply(&mut self, slot: Slot, r: Reply) {
        let popup = self.popup;
        let Some(t) = self.panel.board.text_mut(slot) else {
            return;
        };
        let changed = match r {
            Reply::Copy(text) if !text.is_empty() => {
                recovery::copy(popup, &text);
                false
            }
            // Si no se pudo copiar, tampoco se borra.
            Reply::Cut(text) if !text.is_empty() && recovery::copy(popup, &text) => t.cut(),
            Reply::Paste => clips::paste(popup).is_some_and(|text| {
                // Un campo de un renglón recibe un renglón.
                let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
                let text = if slot == Slot::Notes { text } else { one };
                t.insert(&text, Instant::now())
            }),
            Reply::Changed => true,
            _ => false,
        };
        if changed {
            self.board_typed(slot)
        }
        self.panel()
    }
    /// El siguiente lugar con el tabulador. De los días solo cuenta el elegido: para los demás están
    /// las flechas.
    fn board_next(&self, from: Option<usize>, back: bool) -> Option<usize> {
        let (hits, day) = (&self.panel.hits, self.panel.board.day);
        let n = hits.len();
        let stop = |i: &usize| match &hits[*i].1 {
            Action::Agenda(super::Do::Page(Do::Pick(d))) => {
                *d == day && self.panel.board.side != Side::Card
            }
            _ => true,
        };
        let start = from.unwrap_or(if back { n } else { n - 1 });
        (1..=n)
            .map(|k| {
                if back {
                    (start + n - k) % n
                } else {
                    (start + k) % n
                }
            })
            .find(stop)
    }
    fn board_tab(&mut self, back: bool) {
        if self.panel.hits.is_empty() {
            return;
        }
        let (how, twelve) = (sense(), self.c.clock12);
        let b = &mut self.panel.board;
        let slot = b.focus;
        if !b.commit(&how, twelve) {
            return self.panel();
        }
        b.focus = None;
        let own = slot.map(|s| act(Do::Field(s)));
        let own = own.and_then(|a| self.panel.hits.iter().position(|h| h.1 == a));
        let next = self.board_next(own.or(self.panel.keyboard), back);
        let field = next.and_then(|i| match &self.panel.hits[i].1 {
            Action::Agenda(super::Do::Page(Do::Field(s))) => Some(*s),
            _ => None,
        });
        match field {
            Some(s) => {
                self.panel.keyboard = None;
                self.panel.board.enter(s)
            }
            None => {
                self.panel.keyboard = next;
                self.panel.reveal()
            }
        }
        self.panel()
    }
    /// Va a otro día con las flechas y deja el teclado sobre él.
    fn board_day(&mut self, day: Day) {
        self.panel.board.pick(day);
        self.panel();
        let own = act(Do::Pick(self.panel.board.day));
        self.panel.keyboard = self.panel.hits.iter().position(|h| h.1 == own);
        self.panel()
    }
    /// En el calendario chico: las flechas van de día en día y el mes las acompaña.
    fn board_small_key(&mut self, k: Stroke) -> Option<bool> {
        let day = self.panel.board.day;
        let on = self.panel.keyboard.and_then(|i| self.panel.hits.get(i));
        let on_day = on.is_none_or(|h| matches!(h.1, Action::Agenda(super::Do::Page(Do::Pick(_)))));
        if k.ctrl || !on_day {
            return None;
        }
        let by = match k.code {
            VK_LEFT => -1,
            VK_RIGHT => 1,
            VK_UP => -7,
            VK_DOWN => 7,
            VK_PRIOR => add_months(day, -1) - day,
            VK_NEXT => add_months(day, 1) - day,
            VK_T => here().0 - day,
            VK_RETURN => {
                self.board_do(Do::Grow(Some(day)));
                return Some(true);
            }
            VK_N => {
                self.board_do(Do::New);
                return Some(true);
            }
            _ => return None,
        };
        let ((y, m, _), (y2, m2, _)) = (date(here().0), date(day + by));
        self.panel.month = (y2 - y) * 12 + m2 - m;
        self.board_day(day + by);
        Some(true)
    }
    /// Una tecla en la página. Nada: que siga su camino de siempre.
    pub fn board_key(&mut self, msg: &MSG) -> Option<bool> {
        let focus = self
            .panel
            .board
            .focus
            .filter(|_| self.panel.keyboard.is_none());
        if msg.message == WM_CHAR {
            let letter = self.panel.board.letter(msg.wParam as u16);
            let slot = focus?;
            let c = letter.filter(|c| !c.is_control());
            if let (Some(c), Some(t)) = (c, self.panel.board.text_mut(slot)) {
                if t.insert(c.encode_utf8(&mut [0; 4]), Instant::now()) {
                    self.board_typed(slot);
                    self.panel()
                }
            }
            return Some(true);
        }
        if msg.message != WM_KEYDOWN {
            return None;
        }
        let k = Stroke {
            code: msg.wParam as u16,
            shift: down(VK_SHIFT),
            ctrl: down(VK_CONTROL) && !down(VK_MENU),
        };
        if k.code == VK_TAB {
            self.board_tab(k.shift);
            return Some(true);
        }
        if self.on_page(Page::Calendar) {
            return self.board_small_key(k);
        }
        match focus {
            Some(slot) => Some(self.board_edit_key(slot, k)),
            None => self.board_plain_key(k),
        }
    }
    fn board_edit_key(&mut self, slot: Slot, k: Stroke) -> bool {
        let (how, twelve) = (sense(), self.c.clock12);
        match k.code {
            VK_ESCAPE if slot == Slot::Quick => {
                let b = &mut self.panel.board;
                if b.quick.get().is_empty() {
                    b.focus = None
                } else {
                    b.forget_quick();
                    b.focus = Some(slot)
                }
                self.panel()
            }
            VK_ESCAPE => {
                // Primero suelta el campo; otro Esc cierra la ficha.
                let b = &mut self.panel.board;
                if b.fault.as_ref().is_some_and(|f| f.0 == Some(slot)) {
                    b.fault = None
                }
                b.show_times(&how, twelve);
                b.focus = None;
                self.panel()
            }
            VK_RETURN if slot == Slot::Quick => {
                if self.panel.board.heard.is_some() {
                    self.board_do(Do::Accept)
                }
            }
            VK_RETURN if slot == Slot::Notes && !k.ctrl => {
                if let Some(t) = self.panel.board.text_mut(slot) {
                    t.insert("\n", Instant::now());
                }
                self.panel()
            }
            VK_RETURN if matches!(slot, Slot::Stop | Slot::Count) => {
                self.board_do(Do::Side(Side::Form))
            }
            VK_RETURN => self.board_do(Do::Save),
            VK_S if k.ctrl => self.board_do(Do::Save),
            VK_UP | VK_DOWN if slot == Slot::Notes => {
                self.board_line(if k.code == VK_UP { -1 } else { 1 }, k.shift)
            }
            VK_UP | VK_DOWN => {
                let by = if k.code == VK_UP { 1 } else { -1 };
                self.panel.board.nudge(slot, by, &how, twelve);
                self.panel()
            }
            VK_HOME | VK_END => {
                let go = if k.code == VK_HOME {
                    Go::Start
                } else {
                    Go::End
                };
                if let Some(t) = self.panel.board.text_mut(slot) {
                    t.go(go, k.shift)
                }
                self.panel()
            }
            VK_PRIOR | VK_NEXT => {}
            _ => {
                let text = self.panel.board.text_mut(slot);
                match text.and_then(|t| t.key(k)) {
                    Some(r) => self.board_reply(slot, r),
                    // Una letra: llega después, ya armada.
                    None => return k.ctrl,
                }
            }
        }
        true
    }
    /// Sube o baja un renglón en las notas.
    fn board_line(&mut self, by: i32, select: bool) {
        let drawn = self
            .panel
            .board
            .drawn
            .iter()
            .find(|d| d.slot == Slot::Notes);
        let Some(lines) = drawn.map(|d| d.lines.clone()) else {
            return;
        };
        let card = &self.card;
        if let Some(t) = self.panel.board.text_mut(Slot::Notes) {
            let line = line_of(&lines, t.caret());
            let from = lines.get(line).map_or(0, |r| r.start);
            let x = t.get().get(from..t.caret()).unwrap_or("");
            let x = card.advance(x, 13);
            let next = line as i32 + by;
            let at = match lines.get(next.max(0) as usize) {
                _ if next < 0 => 0,
                Some(r) => t.nearest(r.clone(), x, |s| card.advance(s, 13)),
                None => t.get().len(),
            };
            t.put(at, select)
        }
        self.panel()
    }
    fn board_plain_key(&mut self, k: Stroke) -> Option<bool> {
        let (day, view, side) = {
            let b = &self.panel.board;
            (b.day, b.view, b.side)
        };
        let writing = self.panel.board.draft.is_some();
        // Con el teclado en un botón, las flechas recorren botones.
        let on = self.panel.keyboard.and_then(|i| self.panel.hits.get(i));
        let on_day = on.is_none_or(|h| matches!(h.1, Action::Agenda(super::Do::Page(Do::Pick(_)))));
        match k.code {
            VK_ESCAPE => match side {
                Side::Repeat | Side::Alarms | Side::Calendar => self.board_do(Do::Side(Side::Form)),
                Side::Form | Side::Ask => self.board_do(Do::Cancel),
                Side::Card => self.board_do(Do::Pick(day)),
                Side::Day => return None,
            },
            VK_Z if k.ctrl => self.board_do(Do::Undo),
            VK_S if k.ctrl && writing => self.board_do(Do::Save),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if !on_day || writing => {
                let back = matches!(k.code, VK_LEFT | VK_UP);
                self.panel.keyboard = self.board_next(self.panel.keyboard, back);
                self.panel.reveal();
                self.panel()
            }
            VK_LEFT => self.board_day(day - 1),
            VK_RIGHT => self.board_day(day + 1),
            VK_UP | VK_DOWN => {
                let by = if k.code == VK_UP { -1 } else { 1 };
                match view {
                    View::Month => self.board_day(day + 7 * by),
                    _ => self.board_scroll(by),
                }
            }
            VK_PRIOR | VK_NEXT if !writing => {
                self.board_do(Do::Step(if k.code == VK_PRIOR { -1 } else { 1 }))
            }
            VK_RETURN if on_day && !writing => {
                let first = super::with(|b| b.days(day, 1).into_iter().next());
                match first {
                    Some(i) => self.board_do(Do::Show(i.key)),
                    None => self.board_do(Do::New),
                }
            }
            VK_DELETE if side == Side::Card => self.board_do(Do::Delete),
            _ if k.ctrl || writing || down(VK_MENU) => return None,
            VK_T => self.board_do(Do::Today),
            VK_N => self.board_do(Do::New),
            VK_M => self.board_do(Do::View(View::Month)),
            // Semana o week.
            VK_S | VK_W => self.board_do(Do::View(View::Week)),
            VK_A => self.board_do(Do::View(View::List)),
            VK_E if side == Side::Card => self.board_do(Do::Edit),
            VK_Q | VK_DIVIDE => self.board_do(Do::Field(Slot::Quick)),
            _ => return None,
        }
        Some(true)
    }
    fn board_scroll(&mut self, by: i32) {
        match self.panel.board.view {
            View::Week => {
                let s = self.panel.board.scroll.unwrap_or(0);
                self.panel.board.scroll = Some((s + by * STEP).max(0));
                self.panel()
            }
            View::List => self.action(Action::Scroll(by)),
            View::Month => self.board_do(Do::Step(by)),
        }
    }
    pub fn board_wheel(&mut self, by: i32, at: (i32, i32)) {
        let b = &self.panel.board;
        if b.drag.is_some() {
            return;
        }
        if at.0 < 710 {
            return self.board_scroll(by);
        }
        // Sobre una fecha o una hora la cambia; sobre el mes chico, pasa de mes.
        let field = b.drawn.iter().find(|d| d.has(at)).map(|d| d.slot);
        match field {
            Some(s) if b.focus == Some(s) && s != Slot::Notes && s != Slot::Quick => {
                let (how, twelve) = (sense(), self.c.clock12);
                if self.panel.board.nudge(s, -by, &how, twelve) {
                    self.panel()
                }
            }
            None if b.side == Side::Day && b.view != View::Month && at.1 < 340 => {
                self.board_do(Do::Month(by))
            }
            _ => {}
        }
    }
    /// El puntero en la página. Devuelve si ya se ocupó de él.
    pub fn board_touch(&mut self, what: Touch, at: (i32, i32)) -> bool {
        if !self.on_page(Page::Agenda) {
            return false;
        }
        match what {
            Touch::Down => self.board_press(at),
            Touch::Drag => self.board_move(at),
            Touch::Up => self.board_drop(),
            Touch::Lost => {
                if self.panel.board.drag.take().is_some() {
                    self.panel()
                }
                false
            }
        }
    }
    fn board_hold(&mut self, drag: Drag) {
        self.panel.board.drag = Some(drag);
        self.panel.keyboard = None;
        unsafe {
            SetCapture(self.popup);
        }
    }
    /// Segundo clic seguido en el mismo lugar.
    fn board_twice(&mut self, at: (i32, i32)) -> bool {
        let wait = unsafe { GetDoubleClickTime() };
        let near = |p: (i32, i32)| (p.0 - at.0).abs() <= SLACK && (p.1 - at.1).abs() <= SLACK;
        let last = self.panel.board.click.replace((Instant::now(), at));
        let twice = last.is_some_and(|(t, p)| t.elapsed().as_millis() <= wait.into() && near(p));
        if twice {
            self.panel.board.click = None
        }
        twice
    }
    fn board_caret(&mut self, slot: Slot, at: (i32, i32), select: bool) {
        let drawn = self.panel.board.drawn.iter().find(|d| d.slot == slot);
        let Some(d) = drawn.cloned() else { return };
        let card = &self.card;
        let Some(t) = self.panel.board.text_mut(slot) else {
            return;
        };
        let line = match d.lines.len() {
            0 => 0..t.get().len(),
            n => {
                let line = ((at.1 - d.top) / 19).clamp(0, n as i32 - 1);
                d.lines[line as usize].clone()
            }
        };
        let to = t.nearest(line, at.0 as f32 - d.left, |s| card.advance(s, 13));
        t.put(to, select)
    }
    fn board_press(&mut self, at: (i32, i32)) -> bool {
        let field = self.panel.board.drawn.iter().find(|d| d.has(at));
        if let Some(slot) = field.map(|d| d.slot) {
            if self.panel.board.focus != Some(slot) {
                self.board_do(Do::Field(slot))
            }
            if self.board_twice(at) {
                if let Some(t) = self.panel.board.text_mut(slot) {
                    t.all()
                }
            } else {
                self.board_caret(slot, at, false);
                self.board_hold(Drag::Field(slot))
            }
            self.panel();
            return true;
        }
        let b = &self.panel.board;
        let inside = |a: &[i32; 4]| {
            (a[0]..a[0] + a[2]).contains(&at.0) && (a[1]..a[1] + a[3]).contains(&at.1)
        };
        // Con la ficha abierta la grilla solo muestra dónde quedaría.
        if b.draft.is_some() || b.ask.is_some() || b.view == View::List {
            return false;
        }
        let grid = b.grid;
        let block = b.blocks.iter().rev().find(|k| inside(&k.0));
        let hours = grid.hour > 0;
        // Un bloque puede asomar por encima de las horas al bajar la semana: ahí no se agarra.
        let block = block
            .filter(|k| k.1.band() || !hours || grid.has(at))
            .cloned();
        if let Some((area, item)) = block.filter(|k| !k.1.key.uid.is_empty()) {
            if self.board_twice(at) && !item.fixed {
                self.panel.board.key = Some(item.key);
                self.board_do(Do::Edit);
                return true;
            }
            let end = area[1] + area[3];
            let edge = hours && !item.band() && !item.fixed && at.1 >= end - 7;
            self.panel.board.grab(item, at, edge);
            unsafe {
                SetCapture(self.popup);
            }
            return true;
        }
        if !grid.has(at) {
            return false;
        }
        let twice = self.board_twice(at);
        if hours {
            let here = grid.wall(at, self.panel.board.scroll.unwrap_or(0));
            // Con doble clic, la media hora donde cae. Arrastrando se afina de a un cuarto.
            let step = if twice { 1800 } else { 900 };
            let from = here.div_euclid(step) * step;
            let from = from.min(wall(grid.day(at), 24 * 3600 - step));
            if twice {
                self.board_begin(from, from + 3600);
                self.panel()
            } else {
                self.board_hold(Drag::New { from, to: from })
            }
            return true;
        }
        if twice {
            let from = usual(grid.day(at), &sense());
            self.board_begin(from, from + 3600);
            self.panel();
            return true;
        }
        // Un clic en un día es un botón como cualquier otro.
        false
    }
    fn board_move(&mut self, at: (i32, i32)) -> bool {
        let start = self.panel.board.click.map(|c| c.1);
        let near = start.is_some_and(|s| (s.0 - at.0).abs().max((s.1 - at.1).abs()) < SLACK);
        match &self.panel.board.drag {
            Some(Drag::Field(slot)) => {
                let slot = *slot;
                self.board_caret(slot, at, true);
                self.panel()
            }
            Some(Drag::Move { item, .. } | Drag::Stretch { item, .. }) if item.fixed => {}
            Some(Drag::Move { moved: false, .. } | Drag::Stretch { moved: false, .. }) if near => {}
            Some(Drag::New { from, to }) if near && from == to => {}
            Some(_) => {
                let b = &mut self.panel.board;
                let [_, top, _, h] = b.grid.area;
                if b.grid.hour > 0 {
                    // Contra el borde, la semana acompaña.
                    let by = if at.1 < top + 14 {
                        -12
                    } else if at.1 > top + h - 14 {
                        12
                    } else {
                        0
                    };
                    let most = 24 * b.grid.hour - h;
                    b.scroll = b.scroll.map(|s| (s + by).clamp(0, most.max(0)))
                }
                if b.drag_to(at) {
                    self.panel()
                }
            }
            None => {
                let b = &mut self.panel.board;
                let hours = b.grid.hour > 0;
                let grid = b.grid;
                let inside = |a: &[i32; 4]| {
                    (a[0]..a[0] + a[2]).contains(&at.0) && (a[1]..a[1] + a[3]).contains(&at.1)
                };
                let found = b.blocks.iter().rev().find(|k| inside(&k.0));
                let found = found.filter(|k| k.1.band() || !hours || grid.has(at));
                let edge = found.is_some_and(|(a, i)| {
                    hours && !i.band() && !i.fixed && at.1 >= a[1] + a[3] - 7
                });
                let over = found.map(|k| k.1.key.clone());
                if edge && b.draft.is_none() {
                    unsafe {
                        SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_SIZENS));
                    }
                }
                if b.over != over {
                    b.over = over;
                    self.panel()
                }
                return false;
            }
        }
        true
    }
    fn board_drop(&mut self) -> bool {
        let b = &mut self.panel.board;
        let Some(drag) = b.drag.clone() else {
            return false;
        };
        let change = super::with(|book| b.drop(book));
        b.drag = None;
        unsafe {
            ReleaseCapture();
        }
        match drag {
            Drag::Field(_) => return true,
            Drag::New { from, to } if from == to => {
                b.pick(day_of(from));
                self.panel();
                return true;
            }
            Drag::New { from, to } => self.board_begin(from.min(to), from.max(to)),
            Drag::Move { item, .. } | Drag::Stretch { item, .. } => match change {
                Some((key, event)) => {
                    let cal = key.cal.clone();
                    self.board_change(key, cal, event, true)
                }
                None => {
                    self.board_event(&item.key);
                    return true;
                }
            },
        }
        self.panel();
        true
    }
    /// Lo que cambia solo con el reloj: la línea de ahora y lo que ya pasó.
    pub fn board_minute(&mut self) {
        let shown = self.on_page(Page::Agenda) || self.on_page(Page::Calendar);
        if shown && self.panel.board.drag.is_none() {
            self.panel()
        }
    }
    /// El puntero salió de la página.
    pub fn board_left(&mut self) {
        if self.panel.board.over.take().is_some() {
            self.panel()
        }
    }
}
