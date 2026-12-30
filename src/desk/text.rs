//! Texto que se escribe dentro de un widget: cursor, selección, deshacer y renglones.
use super::{Area, Key, Paper, Reply};
use std::{ops::Range, time::Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

/// Hasta dónde crece una nota.
pub const LIMIT: usize = 20_000;
type Past = (String, usize);
#[derive(Default)]
pub struct Text {
    s: String,
    caret: usize,
    /// Otro extremo de lo seleccionado.
    anchor: Option<usize>,
    past: Vec<Past>,
    future: Vec<Past>,
    /// Última letra escrita: una ráfaga se deshace junta.
    typed: Option<Instant>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Go {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}
impl Text {
    pub fn new(s: &str) -> Self {
        let s: String = s.replace("\r\n", "\n").chars().take(LIMIT).collect();
        Self {
            caret: s.len(),
            s,
            ..Default::default()
        }
    }
    pub fn get(&self) -> &str {
        &self.s
    }
    pub fn caret(&self) -> usize {
        self.caret
    }
    pub fn selection(&self) -> Range<usize> {
        let other = self.anchor.unwrap_or(self.caret);
        self.caret.min(other)..self.caret.max(other)
    }
    pub fn selected(&self) -> &str {
        &self.s[self.selection()]
    }
    fn record(&mut self) {
        self.past.push((self.s.clone(), self.caret));
        if self.past.len() > 100 {
            self.past.remove(0);
        }
        self.future.clear()
    }
    fn replace(&mut self, range: Range<usize>, with: &str) {
        self.s.replace_range(range.clone(), with);
        self.caret = range.start + with.len();
        self.anchor = None
    }
    /// Escribe en lugar de lo seleccionado. Devuelve si cambió algo.
    pub fn insert(&mut self, text: &str, now: Instant) -> bool {
        let clean: String = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', "    ")
            .chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .collect();
        let range = self.selection();
        if clean.is_empty() || self.s.len() - range.len() + clean.len() > LIMIT {
            return false;
        }
        let one = clean.chars().count() == 1 && range.is_empty();
        let word = one && !clean.contains([' ', '\n']);
        let burst = |t: Instant| now.duration_since(t).as_millis() < 900;
        if !(word && self.typed.is_some_and(burst)) {
            self.record()
        }
        self.typed = one.then_some(now);
        self.replace(range, &clean);
        true
    }
    fn target(&self, go: Go) -> usize {
        let (left, right) = self.s.split_at(self.caret);
        let word = |c: &char| c.is_alphanumeric();
        match go {
            Go::Left => left
                .chars()
                .next_back()
                .map_or(0, |c| self.caret - c.len_utf8()),
            Go::Right => self.caret + right.chars().next().map_or(0, char::len_utf8),
            Go::WordLeft => {
                let gap: usize = left
                    .chars()
                    .rev()
                    .take_while(|c| !word(c))
                    .map(char::len_utf8)
                    .sum();
                let rest = &left[..left.len() - gap];
                let own: usize = rest
                    .chars()
                    .rev()
                    .take_while(word)
                    .map(char::len_utf8)
                    .sum();
                self.caret - gap - own
            }
            Go::WordRight => {
                let own: usize = right.chars().take_while(word).map(char::len_utf8).sum();
                let gap: usize = right[own..]
                    .chars()
                    .take_while(|c| !word(c))
                    .map(char::len_utf8)
                    .sum();
                self.caret + own + gap
            }
            Go::Start => 0,
            Go::End => self.s.len(),
        }
    }
    pub fn go(&mut self, go: Go, select: bool) {
        let range = self.selection();
        // Sin Mayús, una flecha primero suelta lo seleccionado.
        let at = match go {
            Go::Left if !select && !range.is_empty() => range.start,
            Go::Right if !select && !range.is_empty() => range.end,
            go => self.target(go),
        };
        self.put(at, select)
    }
    /// Lleva el cursor a una posición de letra.
    pub fn put(&mut self, at: usize, select: bool) {
        let mut at = at.min(self.s.len());
        while !self.s.is_char_boundary(at) {
            at -= 1
        }
        self.anchor = select.then(|| self.anchor.unwrap_or(self.caret));
        self.caret = at;
        self.typed = None
    }
    pub fn all(&mut self) {
        self.anchor = Some(0);
        self.caret = self.s.len()
    }
    /// Borra lo seleccionado o hasta donde llegaría ese movimiento.
    pub fn erase(&mut self, go: Go) -> bool {
        let mut range = self.selection();
        if range.is_empty() {
            let to = self.target(go);
            range = to.min(self.caret)..to.max(self.caret)
        }
        if range.is_empty() {
            return false;
        }
        self.record();
        self.typed = None;
        self.replace(range, "");
        true
    }
    pub fn undo(&mut self) -> bool {
        let Some(old) = self.past.pop() else {
            return false;
        };
        self.future.push((self.s.clone(), self.caret));
        (self.s, self.caret) = old;
        (self.anchor, self.typed) = (None, None);
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.future.pop() else {
            return false;
        };
        self.past.push((self.s.clone(), self.caret));
        (self.s, self.caret) = next;
        (self.anchor, self.typed) = (None, None);
        true
    }
    /// Renglones que entran en un ancho. Una palabra más larga que el renglón se parte.
    pub fn wrap(&self, wide: f32, mut measure: impl FnMut(&str) -> f32) -> Vec<Range<usize>> {
        let mut out = vec![];
        let mut start = 0;
        for line in self.s.split('\n') {
            let (mut from, mut used) = (start, 0.);
            let mut at = start;
            for word in line.split_inclusive(' ') {
                // El espacio del final puede colgar: no obliga a cortar.
                let own = measure(word.trim_end_matches(' '));
                if used + own > wide && at > from {
                    out.push(from..at);
                    (from, used) = (at, 0.)
                }
                if own > wide {
                    let mut part = 0.;
                    for (i, c) in word.char_indices() {
                        let w = measure(&word[i..i + c.len_utf8()]);
                        if part + w > wide && at + i > from {
                            out.push(from..at + i);
                            (from, part) = (at + i, 0.)
                        }
                        part += w
                    }
                    used = part
                } else {
                    used += measure(word)
                }
                at += word.len()
            }
            out.push(from..at);
            start = at + 1
        }
        out
    }
}
impl Text {
    /// Teclas que valen en cualquier texto. Nada: no es una de ellas.
    pub fn key(&mut self, k: Key) -> Option<Reply> {
        let (left, right) = if k.ctrl {
            (Go::WordLeft, Go::WordRight)
        } else {
            (Go::Left, Go::Right)
        };
        let done = |changed: bool| {
            if changed {
                Reply::Changed
            } else {
                Reply::Redraw
            }
        };
        Some(match k.code {
            VK_LEFT => {
                self.go(left, k.shift);
                Reply::Redraw
            }
            VK_RIGHT => {
                self.go(right, k.shift);
                Reply::Redraw
            }
            VK_BACK => done(self.erase(left)),
            VK_DELETE => done(self.erase(right)),
            VK_Z if k.ctrl && !k.shift => done(self.undo()),
            VK_Z | VK_Y if k.ctrl => done(self.redo()),
            VK_A if k.ctrl => {
                self.all();
                Reply::Redraw
            }
            VK_C if k.ctrl => Reply::Copy(self.selected().into()),
            VK_X if k.ctrl => Reply::Cut(self.selected().into()),
            VK_V if k.ctrl => Reply::Paste,
            _ => return None,
        })
    }
    /// Quita lo seleccionado, después de copiarlo.
    pub fn cut(&mut self) -> bool {
        !self.selection().is_empty() && self.erase(Go::Left)
    }
    /// Un renglón que se corre para que el cursor quede a la vista. Devuelve dónde empieza.
    pub fn paint_line(&self, p: &Paper, area: Area, size: i32) -> f32 {
        self.show_line(p.b, p.t, area, size, true)
    }
    /// Lo mismo fuera de un widget. Sin el teclado no se ve el cursor.
    pub fn show_line(
        &self,
        b: &crate::Canvas,
        t: &crate::Theme,
        [x, y, w, h]: Area,
        size: i32,
        on: bool,
    ) -> f32 {
        let to = |at: usize| b.advance(&self.s[..at], size);
        let caret = to(self.caret);
        let shift = if on {
            (caret - w as f32 + 4.).max(0.)
        } else {
            0.
        };
        let left = x as f32 - shift;
        let top = y + (h - size * 4 / 3) / 2;
        b.clip([x, y, w, h]);
        let r = self.selection();
        if !r.is_empty() {
            let (from, till) = (to(r.start), to(r.end));
            let tone = crate::theme::alpha(t.accent, 0.35);
            let wide = (till - from).ceil() as i32;
            b.rect((left + from) as i32, top, wide, size * 4 / 3 + 1, 2, tone)
        }
        b.write(&self.s, [left, top as f32], size, t.fg);
        if on {
            b.rect((left + caret) as i32, top, 2, size * 4 / 3 + 1, 0, t.accent)
        }
        b.unclip();
        left
    }
    /// Letra más cercana a una distancia desde el comienzo de un tramo.
    pub fn nearest(&self, r: Range<usize>, x: f32, mut measure: impl FnMut(&str) -> f32) -> usize {
        let mut last = (r.start, 0.);
        for (i, c) in self.s[r.clone()].char_indices() {
            let end = r.start + i + c.len_utf8();
            let far = measure(&self.s[r.start..end]);
            if x < (last.1 + far) / 2. {
                return last.0;
            }
            last = (end, far)
        }
        last.0
    }
}
/// Renglón donde está una posición. En un corte por ancho, el de abajo.
pub fn line_of(lines: &[Range<usize>], at: usize) -> usize {
    lines
        .iter()
        .rposition(|r| r.start <= at)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn typed(t: &mut Text, s: &str, at: Instant) {
        for c in s.chars() {
            t.insert(&c.to_string(), at);
        }
    }
    #[test]
    fn writes_and_undoes_by_bursts() {
        let mut t = Text::new("");
        let now = Instant::now();
        typed(&mut t, "año", now);
        typed(&mut t, " nuevo", now);
        assert_eq!(t.get(), "año nuevo");
        assert!(t.undo());
        assert_eq!(t.get(), "año");
        assert!(t.undo());
        assert_eq!(t.get(), "");
        assert!(!t.undo());
        while t.redo() {}
        assert_eq!((t.get(), t.caret()), ("año nuevo", 10));
        // Una pausa separa lo que se deshace.
        typed(&mut t, "s", now + Duration::from_secs(5));
        t.undo();
        assert_eq!(t.get(), "año nuevo");
        t.insert("\u{7}", now);
        assert_eq!(t.get(), "año nuevo");
    }
    #[test]
    fn moves_by_letters_and_words() {
        let mut t = Text::new("El café, mañana 🙂");
        t.go(Go::Left, false);
        assert_eq!(&t.get()[t.caret()..], "🙂");
        t.go(Go::WordLeft, false);
        assert_eq!(&t.get()[t.caret()..], "mañana 🙂");
        t.go(Go::WordLeft, true);
        assert_eq!(t.selected(), "café, ");
        assert!(t.erase(Go::Left));
        assert_eq!(t.get(), "El mañana 🙂");
        t.go(Go::Start, false);
        t.go(Go::WordRight, true);
        assert_eq!(t.selected(), "El ");
        t.go(Go::Right, false);
        assert_eq!((t.caret(), t.selected()), (3, ""));
        t.all();
        t.insert("nada", Instant::now());
        assert_eq!(t.get(), "nada");
        assert!(t.erase(Go::WordLeft) && !t.erase(Go::Left));
        // Una posición dentro de una letra larga baja a su comienzo.
        let mut t = Text::new("ñu");
        t.put(1, false);
        assert_eq!(t.caret(), 0);
    }
    #[test]
    fn lines_fit() {
        let ten = |s: &str| s.chars().count() as f32 * 10.;
        let t = Text::new("uno dos tres\n\nesternocleido");
        let lines = t.wrap(70., ten);
        let text: Vec<_> = lines.iter().map(|r| &t.get()[r.clone()]).collect();
        assert_eq!(text, ["uno dos ", "tres", "", "esterno", "cleido"]);
        assert_eq!(line_of(&lines, 0), 0);
        assert_eq!(line_of(&lines, 8), 1);
        assert_eq!(line_of(&lines, 13), 2);
        assert_eq!(line_of(&lines, t.get().len()), 4);
        assert_eq!(Text::new("").wrap(70., ten), vec![0..0]);
        assert_eq!(t.nearest(0..8, 26., ten), 3);
        assert_eq!(
            (t.nearest(0..8, 0., ten), t.nearest(0..8, 900., ten)),
            (0, 8)
        );
    }
}
