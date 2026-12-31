//! Tareas: una lista para marcar y ordenar, en un archivo de texto que se puede leer sin VEIL.
use super::{
    art::office,
    craft::rgb,
    kept::{printed, Kept},
    notes::Paged,
    text::Text,
    *,
};
use std::{path::PathBuf, time::Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const ROW: i32 = 27;
const TOP: i32 = 36;
const SIZE: i32 = 13;
pub(super) const MOST: usize = 300;
const CLEAN: u32 = 1;

pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[("flat", tr!("Plano")), ("pad", tr!("Libreta"))],
        ),
        notes::paper(),
        option("title", tr!("Título"), "text", tr!("Tareas").into()),
        option("file", tr!("Lista"), "note", "".into()),
    ]
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Task {
    pub done: bool,
    pub text: String,
}
/// Una por renglón: `[ ] texto` o `[x] texto`. Un renglón sin marca es una tarea pendiente.
pub(super) fn parse(text: &str) -> Vec<Task> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim().trim_start_matches("- ");
            let (done, text) = match line.get(..3) {
                Some("[x]" | "[X]") => (true, &line[3..]),
                Some("[ ]") => (false, &line[3..]),
                _ => (false, line),
            };
            let text = text.trim();
            (!text.is_empty()).then(|| Task {
                done,
                text: text.into(),
            })
        })
        .take(MOST)
        .collect()
}
pub(super) fn write(list: &[Task]) -> String {
    list.iter()
        .map(|t| format!("[{}] {}\n", if t.done { "x" } else { " " }, t.text))
        .collect()
}
pub struct Tasks {
    file: Paged,
    list: Vec<Task>,
    /// Fila en la que se escribe y su texto. Una más que la última agrega.
    editing: Option<(usize, Text)>,
    /// Fila apretada, dónde y si ya se está llevando.
    held: Option<(usize, [i32; 2], bool)>,
    /// Altura del puntero mientras se lleva una fila.
    at: i32,
    top: i32,
    height: i32,
    sheet: Kept,
}
impl Tasks {
    pub fn open(path: PathBuf) -> Self {
        let (file, text) = Paged::open(path);
        Self {
            file,
            list: parse(&text),
            editing: None,
            held: None,
            at: 0,
            top: 0,
            height: 0,
            sheet: Kept::default(),
        }
    }
    fn row(&self, y: i32) -> Option<usize> {
        let i = (y - TOP + self.top).div_euclid(ROW);
        let shown = (TOP..TOP + self.height).contains(&y);
        (shown && i >= 0).then(|| (i as usize).min(self.list.len()))
    }
    fn most(&self) -> i32 {
        ((self.list.len() as i32 + 1) * ROW - self.height).max(0)
    }
    /// Termina lo que se estaba escribiendo. Sin texto, la tarea se va.
    fn commit(&mut self) -> bool {
        let Some((i, text)) = self.editing.take() else {
            return false;
        };
        let text = text.get().trim().to_owned();
        if i < self.list.len() {
            if self.list[i].text == text {
                return false;
            }
            if text.is_empty() {
                self.list.remove(i);
            } else {
                self.list[i].text = text
            }
        } else if text.is_empty() || self.list.len() >= MOST {
            return false;
        } else {
            self.list.push(Task { done: false, text })
        }
        true
    }
    fn edit(&mut self, i: usize) -> Reply {
        self.commit();
        let i = i.min(self.list.len());
        let text = self.list.get(i).map_or("", |t| &t.text);
        self.editing = Some((i, Text::new(text)));
        self.show(i);
        Reply::Type
    }
    fn show(&mut self, i: usize) {
        let y = i as i32 * ROW;
        self.top = self
            .top
            .clamp((y + ROW - self.height).max(0), y)
            .min(self.most())
    }
    fn typed(&mut self, f: impl FnOnce(&mut Text) -> bool) -> Reply {
        match self.editing.as_mut().is_some_and(|e| f(&mut e.1)) {
            true => Reply::Redraw,
            false => Reply::None,
        }
    }
    fn check(p: &Paper, y: i32, done: bool) {
        let (b, t) = (p.b, p.t);
        let area = [12, y + 5, 17, 17];
        if done {
            b.rect(12, y + 5, 17, 17, 5, t.accent);
            b.glyph("\u{e73e}", area, 10, t.bg | 0xff00_0000)
        } else {
            b.stroke(area, 5, 1.5, t.soft(0.45))
        }
    }
    /// El título, cuántas quedan y el botón que saca las hechas.
    fn head(&self, p: &mut Paper, d: &Data) {
        let (b, t, w) = (p.b, p.t, p.w);
        let left = self.list.iter().filter(|t| !t.done).count();
        // La tira de la libreta es más baja que el encabezado plano.
        let y = if p.design(d) == "pad" { 5 } else { 8 };
        b.text(d.text("title"), [12, y, w - 90, 24], 14, t.fg, true, false);
        if left < self.list.len() {
            let act = Act::Own(CLEAN);
            p.button(
                [w - 40, y, 30, 24],
                "\u{e74d}",
                12,
                tr!("Quitar las hechas"),
                act,
            )
        }
        if left > 0 {
            b.figures(&left.to_string(), [w - 74, y, 30, 24], 12, t.muted, true)
        }
    }
    fn rows(&mut self, p: &mut Paper) {
        let (b, t, w) = (p.b, p.t, p.w);
        self.top = self.top.clamp(0, self.most());
        b.clip([0, TOP, w, self.height]);
        for i in 0..=self.list.len() {
            let y = TOP + i as i32 * ROW - self.top;
            if y + ROW <= TOP || y >= TOP + self.height {
                continue;
            }
            // La parte sensible no sale del recorte: si no, taparía el título.
            let area = [
                6,
                y.max(TOP),
                w - 12,
                (y + ROW).min(TOP + self.height) - y.max(TOP),
            ];
            let task = self.list.get(i);
            let line = [36, y, w - 48, ROW];
            if let Some((_, text)) = self.editing.as_ref().filter(|e| e.0 == i) {
                b.rect(32, y + 2, w - 42, ROW - 4, 6, t.soft(0.09));
                Self::check(p, y, task.is_some_and(|t| t.done));
                text.paint_line(p, line, SIZE);
                b.clip([0, TOP, w, self.height]);
                continue;
            }
            let lifted = self.held.is_some_and(|h| h.0 == i && h.2);
            let Some(task) = task else {
                p.target(area, 6, tr!("Agregar una tarea"), Act::Own(100 + i as u32));
                b.glyph("\u{e710}", [12, y + 5, 17, 17], 11, t.muted);
                b.text(tr!("Agregar…"), line, SIZE, t.muted, false, false);
                continue;
            };
            p.target(area, 6, &task.text, Act::Own(100 + i as u32));
            if lifted {
                b.rect(6, y, w - 12, ROW, 6, crate::theme::alpha(t.accent, 0.2))
            }
            Self::check(p, y, task.done);
            let color = if task.done { t.muted } else { t.fg };
            b.text(&task.text, line, SIZE, color, false, false);
            if task.done {
                let long = b.measure(&task.text, SIZE, false).min(w - 48);
                b.rect(38, y + ROW / 2, long - 4, 1, 0, t.muted)
            }
        }
        if let Some((from, _, true)) = self.held {
            // Dónde quedaría la fila que se lleva.
            let to = self.row(self.at.clamp(TOP, TOP + self.height - 1));
            let to = to.unwrap_or(from).min(self.list.len().saturating_sub(1));
            let line = to + usize::from(to > from);
            let y = TOP + line as i32 * ROW - self.top;
            b.rect(12, y - 1, w - 24, 2, 1, t.accent)
        }
        b.unclip()
    }
}
impl Widget for Tasks {
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        if let Some(e) = &self.file.error {
            return Err(e.clone());
        }
        if p.design(d) != "pad" {
            self.head(p, d);
            self.height = p.h - TOP - 8;
            self.rows(p);
            return Ok(());
        }
        let color = d.text("color").to_owned();
        let cover = office::cover(&color);
        let ready = self.sheet.ready(p, color, move |b| {
            let [w, h] = b.size.map(|v| v as f32);
            let area = [6., 5., w - 12., h - 13.];
            let (first, step) = ((TOP - 5 + ROW) as f32, ROW as f32);
            vec![b.film(|s| {
                office::pad(s, area, first, step, cover);
            })]
        });
        if ready {
            p.put(&self.sheet.films[0])
        }
        // El título va en blanco sobre el lomo de tela; lo demás, con tinta sobre el papel.
        let own = printed(p.t, rgb(0xfffaea));
        let mut head = own.clone();
        (head.fg, head.muted) = (0xffff_ffff, 0xffff_f4e6);
        head.bg = 0xff20_2024;
        p.on(&head, |p| self.head(p, d));
        self.height = p.h - TOP - 18;
        p.on(&own, |p| self.rows(p));
        Ok(())
    }
    fn settle(&mut self) -> bool {
        self.sheet.settle()
    }
    fn dress(&mut self) {
        let text = tr!(
            "[x] Llamar al taller\n[ ] Comprar pan y café\n[ ] Pagar la luz\n[ ] Regar las plantas"
        );
        self.list = parse(text)
    }
    fn press(&mut self, what: u32, _: &Data) -> Reply {
        if what == CLEAN {
            self.commit();
            self.list.retain(|t| !t.done);
            return Reply::Changed;
        }
        Reply::None
    }
    fn touch(&mut self, what: Touch, at: [i32; 2]) -> Reply {
        if self.file.error.is_some() {
            return Reply::None;
        }
        match what {
            Touch::Down => {
                let Some(i) = self.row(at[1]) else {
                    return Reply::None;
                };
                if self.editing.is_none() && self.file.holds(&write(&self.list)) {
                    if let Some(new) = self.file.fresh() {
                        self.list = parse(&new)
                    }
                }
                if self.editing.as_ref().is_some_and(|e| e.0 == i) {
                    return Reply::Type;
                }
                self.held = Some((i, at, false));
                self.at = at[1];
                Reply::Redraw
            }
            Touch::Drag => {
                self.at = at[1];
                let last = self.list.len();
                if let Some((i, from, moving)) = &mut self.held {
                    *moving |= *i < last && (at[1] - from[1]).abs() > 6;
                    if *moving {
                        // Contra un borde, la lista acompaña.
                        let by =
                            i32::from(at[1] > TOP + self.height - 10) - i32::from(at[1] < TOP + 10);
                        self.top = (self.top + by * 6).clamp(0, self.most());
                        return Reply::Redraw;
                    }
                }
                Reply::None
            }
            Touch::Up => {
                let Some((i, _, moving)) = self.held.take() else {
                    return Reply::Redraw;
                };
                if moving {
                    let to = self.row(at[1].clamp(TOP, TOP + self.height - 1));
                    let to = to.unwrap_or(i).min(self.list.len().saturating_sub(1));
                    self.commit();
                    if i < self.list.len() && to < self.list.len() && i != to {
                        let task = self.list.remove(i);
                        self.list.insert(to, task);
                        return Reply::Changed;
                    }
                    return Reply::Redraw;
                }
                if at[0] < 34 && i < self.list.len() {
                    self.commit();
                    if let Some(task) = self.list.get_mut(i) {
                        task.done = !task.done
                    }
                    return Reply::Changed;
                }
                self.edit(i)
            }
            Touch::Lost => {
                self.held = None;
                Reply::Redraw
            }
        }
    }
    fn wheel(&mut self, by: i32) -> Reply {
        let old = self.top;
        self.top = (self.top + by * 2 * ROW).clamp(0, self.most());
        if self.top == old {
            Reply::None
        } else {
            Reply::Redraw
        }
    }
    fn key(&mut self, k: Key) -> Reply {
        let Some((i, text)) = &mut self.editing else {
            return Reply::None;
        };
        let i = *i;
        match k.code {
            VK_ESCAPE => {
                self.editing = None;
                Reply::Done
            }
            VK_UP | VK_DOWN => {
                let next = if k.code == VK_UP {
                    i.saturating_sub(1)
                } else {
                    i + 1
                };
                self.edit(next);
                Reply::Changed
            }
            VK_HOME | VK_END => {
                let far = if k.code == VK_HOME { 0 } else { usize::MAX };
                text.put(far, k.shift);
                Reply::Redraw
            }
            _ => match text.key(k) {
                // Se guarda al terminar la fila, no con cada letra.
                Some(Reply::Changed) => Reply::Redraw,
                other => other.unwrap_or(Reply::None),
            },
        }
    }
    fn letter(&mut self, c: char) -> Reply {
        if c == '\r' {
            let Some((i, text)) = &self.editing else {
                return Reply::None;
            };
            let (i, empty) = (*i, text.get().trim().is_empty());
            let adding = i >= self.list.len();
            self.commit();
            if empty && adding {
                return Reply::Done;
            }
            // Después de agregar una, la siguiente se escribe sin tocar el ratón.
            self.edit(if adding { usize::MAX } else { i + 1 });
            return Reply::Changed;
        }
        let mut own = [0; 4];
        let one: &str = c.encode_utf8(&mut own);
        self.typed(|t| t.insert(one, Instant::now()))
    }
    fn paste(&mut self, s: &str) -> Reply {
        let Some((i, _)) = self.editing.as_ref() else {
            return Reply::None;
        };
        // Varios renglones pegados al final son varias tareas.
        if *i >= self.list.len() && s.trim().contains('\n') {
            self.editing = None;
            let room = MOST - self.list.len().min(MOST);
            self.list.extend(parse(s).into_iter().take(room));
            self.edit(usize::MAX);
            return Reply::Changed;
        }
        let line = s.replace(['\r', '\n'], " ");
        self.typed(|t| t.insert(line.trim(), Instant::now()))
    }
    fn cut(&mut self) -> Reply {
        self.typed(Text::cut)
    }
    fn leave(&mut self) {
        self.commit();
        self.flush()
    }
    fn reread(&mut self) {
        let same = self.file.holds(&write(&self.list)) || self.list.is_empty();
        if same && self.editing.is_none() {
            if let Some(new) = self.file.fresh() {
                self.list = parse(&new);
                self.held = None;
                self.top = self.top.min(self.most())
            }
        }
    }
    fn flush(&mut self) {
        // Con lo mismo escrito de otra manera no se toca el archivo.
        let now = write(&self.list);
        if !self.file.holds(&now) && !(self.list.is_empty() && self.file.holds("")) {
            self.file.write(&now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn new(list: &str) -> Tasks {
        Tasks {
            file: Paged::default(),
            list: parse(list),
            editing: None,
            held: None,
            at: 0,
            top: 0,
            height: 144,
            sheet: Kept::default(),
        }
    }
    fn names(t: &Tasks) -> Vec<&str> {
        t.list.iter().map(|t| t.text.as_str()).collect()
    }
    fn click(t: &mut Tasks, x: i32, row: i32) -> Reply {
        let at = [x, TOP + row * ROW + 5];
        t.touch(Touch::Down, at);
        t.touch(Touch::Up, at)
    }
    #[test]
    fn written_as_plain_text() {
        let list = parse("[x] Pan\n\n- [ ] Queso\nLlamar a Ana\n[ ]\n");
        assert_eq!(list.len(), 3);
        assert!(list[0].done && !list[1].done);
        assert_eq!(write(&list), "[x] Pan\n[ ] Queso\n[ ] Llamar a Ana\n");
        assert_eq!(parse(&write(&list)), list);
        assert!(parse("ñ").len() == 1 && parse("").is_empty());
    }
    #[test]
    fn check_edit_and_add() {
        let mut t = new("Uno\nDos\n");
        assert_eq!(click(&mut t, 15, 1), Reply::Changed);
        assert!(t.list[1].done);
        assert_eq!(click(&mut t, 80, 0), Reply::Type);
        t.letter('!');
        assert_eq!(t.letter('\r'), Reply::Changed);
        assert_eq!(names(&t), ["Uno!", "Dos"]);
        // Esc deja la fila como estaba.
        t.letter('?');
        let esc = Key {
            code: VK_ESCAPE,
            ..Default::default()
        };
        assert_eq!(t.key(esc), Reply::Done);
        assert_eq!(names(&t), ["Uno!", "Dos"]);
        // Debajo de la última se agregan, una tras otra.
        click(&mut t, 80, 4);
        for c in "Tres\rCuatro\r".chars() {
            t.letter(c);
        }
        assert_eq!(names(&t), ["Uno!", "Dos", "Tres", "Cuatro"]);
        assert_eq!(t.letter('\r'), Reply::Done);
        // Borrar todo el texto quita la tarea.
        click(&mut t, 80, 0);
        t.editing.as_mut().unwrap().1 = Text::new("");
        t.leave();
        assert_eq!(names(&t), ["Dos", "Tres", "Cuatro"]);
        assert_eq!(t.press(CLEAN, &tests_data()), Reply::Changed);
        assert_eq!(names(&t), ["Tres", "Cuatro"]);
    }
    #[test]
    fn pasted_lines_are_tasks() {
        let mut t = new("Uno");
        click(&mut t, 80, 1);
        assert_eq!(t.paste("[x] Dos\r\nTres\r\n"), Reply::Changed);
        assert_eq!(names(&t), ["Uno", "Dos", "Tres"]);
        assert!(t.list[1].done);
        click(&mut t, 80, 0);
        t.paste(" y\nmedio");
        t.leave();
        assert_eq!(t.list[0].text, "Unoy medio");
    }
    #[test]
    fn dragging_reorders() {
        let mut t = new("A\nB\nC\nD\n");
        let y = |row: i32| TOP + row * ROW + 10;
        t.touch(Touch::Down, [60, y(0)]);
        assert_eq!(t.touch(Touch::Drag, [60, y(0) + 3]), Reply::None);
        assert_eq!(t.touch(Touch::Drag, [60, y(2)]), Reply::Redraw);
        assert_eq!(t.touch(Touch::Up, [60, y(2)]), Reply::Changed);
        assert_eq!(names(&t), ["B", "C", "A", "D"]);
        // Más allá del final queda última; si otra ventana roba el puntero, no pasa nada.
        t.touch(Touch::Down, [60, y(1)]);
        t.touch(Touch::Drag, [60, 900]);
        t.touch(Touch::Up, [60, 900]);
        assert_eq!(names(&t), ["B", "A", "D", "C"]);
        t.touch(Touch::Down, [60, y(1)]);
        t.touch(Touch::Drag, [60, y(3)]);
        t.touch(Touch::Lost, [60, y(3)]);
        assert_eq!(names(&t), ["B", "A", "D", "C"]);
    }
    fn tests_data() -> Data<'static> {
        super::super::tests::data()
    }
}
