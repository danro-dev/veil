//! La página del asistente: la conversación arriba y, abajo, lo que se está escribiendo.
use super::*;
use crate::{
    desk::{
        text::{line_of, Text},
        Key, Reply, Touch,
    },
    mind::{
        mark::{self, Block, Doc, Face, Laid, Span},
        tools::Want,
        Deed, Do, Piece, Turn, GLYPH,
    },
};
use std::{collections::HashMap, ops::Range, time::Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const LEFT: i32 = 18;
/// Donde empieza la conversación.
const TOP: i32 = 62;
const LINE: i32 = 20;
/// Renglones del campo antes de que se desplace.
const MOST: usize = 5;
/// Ancho del texto de la persona.
const BUBBLE: i32 = 330;

/// Una vuelta y cómo quedó acomodada.
struct Shown {
    turn: Turn,
    ask: Option<Laid>,
    answer: Option<Laid>,
    error: Option<Laid>,
}
/// Anchos ya medidos. Medir es lo caro de acomodar un texto que crece de a poco.
#[derive(Default)]
struct Widths(HashMap<(Face, i32), HashMap<String, f32>>);
impl Widths {
    fn of(&mut self, b: &Canvas, s: &str, face: Face, size: i32) -> f32 {
        let own = self.0.entry((face, size)).or_default();
        if let Some(w) = own.get(s) {
            return *w;
        }
        if own.len() > 6000 {
            own.clear()
        }
        let wide = b.advance_in(s, size, face);
        own.insert(s.into(), wide);
        wide
    }
}
#[derive(Default)]
pub struct Talk {
    pub busy: bool,
    pub thinking: bool,
    pub cards: Vec<(u64, Want, (String, String))>,
    pub who: &'static str,
    /// El equipo al que se le pregunta.
    pub place: String,
    pub model: String,
    /// Lo que se escribe sale de este equipo.
    pub away: bool,
    pub tools: bool,
    /// Qué falta para poder preguntar.
    pub lacks: Option<String>,
    pub field: Text,
    pub piece: Option<Piece>,
    pub status: String,
    turns: Vec<Shown>,
    widths: Widths,
    /// Letra y escala con que se midió.
    look: (String, u32),
    /// Hasta dónde llegaba la lista: si estaba al final, sigue al final.
    bottom: i32,
    /// Dónde quedó el campo, sus renglones y el primero que se ve.
    area: Area,
    lines: Vec<Range<usize>>,
    first: usize,
    drag: bool,
}
/// Lo que pide una tecla.
#[derive(Debug, PartialEq)]
pub enum Press {
    /// No es de esta página.
    Pass,
    /// Falta convertirla en una letra.
    Letter,
    Scroll(i32),
    Do(Do),
    Reply(Reply),
}
impl Talk {
    pub fn sync(&mut self, chat: &[Turn]) {
        if chat.len() > self.turns.len() {
            self.bottom = 0
        }
        self.turns.truncate(chat.len());
        for (i, t) in chat.iter().enumerate() {
            match self.turns.get_mut(i) {
                Some(s) if s.turn == *t => {}
                Some(s) => {
                    if (&s.turn.ask, &s.turn.piece) != (&t.ask, &t.piece) {
                        s.ask = None
                    }
                    s.answer = None;
                    s.error = None;
                    s.turn = t.clone()
                }
                None => self.turns.push(Shown {
                    turn: t.clone(),
                    ask: None,
                    answer: None,
                    error: None,
                }),
            }
        }
    }
    /// Al abrir la página se ve lo último.
    pub fn enter(&mut self) {
        self.bottom = 0;
        self.drag = false;
        self.status.clear()
    }
    pub fn clear(&mut self) {
        self.field = Text::default();
        self.first = 0;
        self.bottom = 0;
        self.status.clear()
    }
    /// Un texto para trabajar, o por qué no se pudo traer.
    pub fn bring(&mut self, piece: Result<Piece, String>) {
        self.status.clear();
        match piece {
            Ok(p) => self.piece = Some(p),
            Err(why) => self.status = why,
        }
    }
    /// Escribe donde está el cursor.
    pub fn insert(&mut self, text: &str) {
        if !self.field.insert(text, Instant::now()) && !text.is_empty() {
            self.status = tr!("No entra más texto").into()
        } else {
            self.status.clear()
        }
    }
    /// Sube o baja un renglón, a la misma altura.
    fn step(&mut self, by: i32, shift: bool) -> bool {
        let at = line_of(&self.lines, self.field.caret()) as i32;
        let next = at + by;
        let Some(to) = usize::try_from(next).ok().and_then(|n| self.lines.get(n)) else {
            return false;
        };
        let own = &self.lines[at as usize];
        let far = self.field.get()[own.start..self.field.caret()]
            .chars()
            .count();
        let line = &self.field.get()[to.clone()];
        let into = line.char_indices().nth(far).map_or(line.len(), |c| c.0);
        self.field.put(to.start + into, shift);
        true
    }
    pub fn key(&mut self, k: Key, tall: i32) -> Press {
        let long = self.lines.len() > 1;
        match k.code {
            VK_TAB => Press::Pass,
            VK_ESCAPE if self.busy => Press::Do(Do::Stop),
            VK_ESCAPE => Press::Pass,
            VK_RETURN if k.shift => {
                self.insert("\n");
                Press::Reply(Reply::Redraw)
            }
            VK_RETURN => Press::Do(Do::Send),
            VK_PRIOR => Press::Scroll(40 - tall),
            VK_NEXT => Press::Scroll(tall - 40),
            VK_UP | VK_DOWN => {
                let by = if k.code == VK_UP { -1 } else { 1 };
                if long && self.step(by, k.shift) {
                    Press::Reply(Reply::Redraw)
                } else {
                    Press::Scroll(by * 48)
                }
            }
            VK_HOME | VK_END => {
                let end = k.code == VK_END;
                let at = if k.ctrl {
                    if end {
                        self.field.get().len()
                    } else {
                        0
                    }
                } else {
                    let line = self.lines.get(line_of(&self.lines, self.field.caret()));
                    let line = line.cloned().unwrap_or(0..0);
                    if end {
                        line.end
                    } else {
                        line.start
                    }
                };
                self.field.put(at, k.shift);
                Press::Reply(Reply::Redraw)
            }
            _ => match self.field.key(k) {
                Some(r) => {
                    if r == Reply::Changed {
                        self.status.clear()
                    }
                    Press::Reply(r)
                }
                None => Press::Letter,
            },
        }
    }
    /// El puntero sobre el campo. Devuelve si hay que volver a dibujar.
    pub fn touch(&mut self, b: &Canvas, what: Touch, (x, y): (i32, i32)) -> bool {
        let [l, t, w, h] = self.area;
        let inside = (l..l + w).contains(&x) && (t..t + h).contains(&y);
        match what {
            Touch::Down if inside => self.drag = true,
            Touch::Drag if self.drag => {}
            Touch::Up | Touch::Lost if self.drag => {
                self.drag = false;
                return true;
            }
            _ => return false,
        }
        let row = (y - t - 9).div_euclid(LINE) + self.first as i32;
        let row = row.clamp(0, self.lines.len() as i32 - 1).max(0) as usize;
        if let Some(line) = self.lines.get(row).cloned() {
            let far = (x - l - 12) as f32;
            let at = self.field.nearest(line, far, |s| b.advance(s, 14));
            self.field.put(at, what == Touch::Drag)
        }
        true
    }
}
/// Texto corrido, sin marcas.
fn plain(text: &str) -> Doc {
    let span = Span {
        text: text.trim_end().into(),
        face: Face::Plain,
    };
    Doc {
        blocks: vec![Block::Text(0, vec![span])],
        links: vec![],
    }
}
fn mic(p: &Piece) -> &'static str {
    if p.file.is_some() {
        "\u{e8a5}"
    } else {
        "\u{e8c8}"
    }
}
impl Painter<'_> {
    pub(super) fn mind(&mut self) {
        // Aparte mientras se dibuja: se lee de ahí y se anotan los controles en el panel.
        let mut k = std::mem::take(&mut self.p.talk);
        self.talk(&mut k);
        self.p.talk = k
    }
    fn talk(&mut self, k: &mut Talk) {
        let (b, t) = (self.b, self.t);
        let (w, h) = self.p.size();
        let look = (t.font.clone(), b.zoom().to_bits());
        if k.look != look {
            k.look = look;
            k.widths.0.clear();
            for s in &mut k.turns {
                (s.ask, s.answer, s.error) = (None, None, None)
            }
        }
        let ready = k.lacks.is_none();
        if ready || !k.turns.is_empty() {
            let name = if k.model.is_empty() {
                k.who.to_owned()
            } else {
                format!("{} · {}", k.who, k.model)
            };
            b.text(
                &name,
                [LEFT, 36, w - 2 * LEFT, 18],
                12,
                t.muted,
                false,
                false,
            )
        }
        let set = Action::Settings(section::LINKS);
        let mut x = w - 84;
        self.icon(
            [x, 9, 32, 32],
            "\u{e713}",
            tr!("Ajustes del asistente"),
            set,
            false,
        );
        if !k.turns.is_empty() {
            for (glyph, name, what) in [
                ("\u{e70b}", tr!("Pasar a una nota"), Do::Note),
                ("\u{e710}", tr!("Conversación nueva"), Do::New),
            ] {
                x -= 36;
                self.icon([x, 9, 32, 32], glyph, name, Action::Mind(what), false)
            }
        }
        if let (true, Some(why)) = (k.turns.is_empty(), &k.lacks) {
            return self.absent(&why.clone(), k);
        }
        let top = self.composed(k, h);
        let room = top - 8 - TOP;
        if k.turns.is_empty() {
            self.empty(k, room)
        } else {
            let total = self.thread(k, 0, true) + 6;
            // Quien subió a releer se queda donde estaba.
            if self.p.scroll + 8 >= k.bottom {
                self.p.scroll = (total - room).max(0)
            }
            k.bottom = (total - room).max(0);
            self.begin_list(TOP, room, total);
            self.thread(k, TOP - self.p.scroll, false);
            self.end_list();
            if self.p.scroll > 0 {
                b.rect(0, TOP - 1, w, 1, 0, t.soft(0.1))
            }
        }
        self.composer(k, top)
    }
    /// Un texto centrado de varios renglones. Devuelve dónde termina.
    fn centered(&mut self, k: &mut Talk, text: &str, y: i32, wide: i32, col: u32) -> i32 {
        let (b, w) = (self.b, self.p.size().0);
        let laid = mark::lay(&plain(text), wide, &mut |s, f, n| k.widths.of(b, s, f, n));
        for r in &laid.rows {
            let text: String = r.pieces.iter().map(|p| p.text.as_str()).collect();
            let area = [(w - wide) / 2 - 8, y + r.y, wide + 16, r.tall];
            b.text(text.trim(), area, r.size, col, false, true)
        }
        y + laid.tall
    }
    /// Apagado, o le falta algo para andar.
    fn absent(&mut self, why: &str, k: &mut Talk) {
        let (b, t, w) = (self.b, self.t, self.p.size().0);
        b.rect(w / 2 - 32, 150, 64, 64, 20.max(t.inner), t.tile);
        b.glyph(GLYPH, [w / 2 - 32, 150, 64, 64], 28, t.accent);
        let title = tr!("Un asistente con tu propia clave");
        b.text(title, [LEFT, 234, w - 2 * LEFT, 30], 20, t.fg, true, true);
        let y = self.centered(k, why, 272, 330, t.muted);
        let area = [w / 2 - 110, y + 22, 220, 40];
        let act = Action::Settings(section::LINKS);
        self.strong(area, tr!("Elegir un servicio"), act)
    }
    /// El botón principal de una página: relleno con el acento.
    fn strong(&mut self, area: Area, name: &str, act: Action) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = area;
        b.rect(x, y, w, h, t.inner, t.accent);
        b.text(name, area, 14, t.bg | 0xff00_0000, true, true);
        self.target(area, name, act)
    }
    fn empty(&mut self, k: &mut Talk, room: i32) {
        let (b, t, w) = (self.b, self.t, self.p.size().0);
        let mut list = vec![
            ("\u{e8fd}", tr!("Dame tres ideas para una cena rápida")),
            ("\u{e715}", tr!("Escribí un correo para pedir una reunión")),
            ("\u{e943}", tr!("Explicame qué es una expresión regular")),
        ];
        if k.tools {
            list.insert(0, ("\u{e916}", tr!("Poné un temporizador de 25 minutos")))
        }
        let note = if k.away {
            say!(
                "Lo que escribas va a {} con tu clave. La conversación queda en la memoria de VEIL y se va al cerrarlo.",
                "What you write goes to {} with your key. The conversation stays in VEIL’s memory and is gone when you close it.",
                k.place
            )
        } else {
            tr!("El modelo corre en este equipo: lo que escribas no sale de acá. La conversación se va al cerrar VEIL.").into()
        };
        let small = room < 330;
        let mut y = TOP + if small { 6 } else { 34 };
        if !small {
            b.glyph(GLYPH, [LEFT, y, w - 2 * LEFT, 40], 30, t.accent);
            y += 48
        }
        let title = tr!("¿En qué te ayudo?");
        b.text(title, [LEFT, y, w - 2 * LEFT, 30], 20, t.fg, true, true);
        y += 46;
        for (glyph, text) in list {
            if y + 42 > TOP + room - 50 {
                break;
            }
            let area = [LEFT + 22, y, w - 2 * LEFT - 44, 42];
            b.rect(area[0], y, area[2], 42, t.inner, self.surface);
            b.glyph(glyph, [area[0] + 6, y, 36, 42], 15, t.accent);
            b.text(
                text,
                [area[0] + 44, y, area[2] - 54, 42],
                14,
                t.fg,
                false,
                false,
            );
            self.target(area, text, Action::Mind(Do::Suggest(text.into())));
            y += 48
        }
        b.paragraph(
            &note,
            [LEFT + 26, y + 8, w - 2 * LEFT - 52, 54],
            3,
            12,
            t.muted,
        )
    }
    /// Dibuja la conversación desde esa altura, o solo la mide. Devuelve dónde termina.
    fn thread(&mut self, k: &mut Talk, mut y: i32, dry: bool) -> i32 {
        let last = k.turns.len().saturating_sub(1);
        y += 6;
        for i in 0..k.turns.len() {
            y = self.turn(k, i, i == last, y, dry);
            y += 18
        }
        for i in 0..k.cards.len() {
            y = self.wish(k, i, y, dry) + 10
        }
        y
    }
    fn seen(&self, y: i32, h: i32) -> bool {
        y + h > self.p.top && y < self.p.top + self.p.height
    }
    fn turn(&mut self, k: &mut Talk, i: usize, last: bool, mut y: i32, dry: bool) -> i32 {
        let (b, t, w) = (self.b, self.t, self.p.size().0);
        let wide = w - 2 * LEFT;
        let (widths, s) = (&mut k.widths, &mut k.turns[i]);
        let mut measure = |s: &str, f: Face, n: i32| widths.of(b, s, f, n);
        // Lo de la persona, a la derecha.
        let turn = &s.turn;
        let ask = s
            .ask
            .get_or_insert_with(|| mark::lay(&plain(&turn.ask), BUBBLE - 28, &mut measure));
        let own = |r: &mark::Row, m: &mut dyn FnMut(&str, Face, i32) -> f32| {
            let end = r.pieces.last();
            end.map_or(0., |p| p.x + m(p.text.trim_end(), p.face, r.size))
        };
        let widest = ask.rows.iter().map(|r| own(r, &mut measure));
        let mut across = widest.fold(0., f32::max).ceil() as i32;
        let piece = turn.piece.as_ref().map(|p| (mic(p), p.name()));
        if let Some((_, name)) = &piece {
            across =
                across.max((measure(name, Face::Plain, 12).ceil() as i32 + 26).min(BUBBLE - 28))
        }
        let more = if piece.is_some() { 24 } else { 0 };
        let tall = ask.tall + 16 + more;
        let left = w - LEFT - across - 28;
        if !dry && self.seen(y, tall) {
            b.rect(left, y, across + 28, tall, t.inner.max(12), t.tile);
            if let Some((glyph, name)) = &piece {
                b.glyph(glyph, [left + 10, y + 7, 20, 20], 12, t.fg);
                b.text(
                    name,
                    [left + 34, y + 7, across - 18, 20],
                    12,
                    t.fg,
                    false,
                    false,
                )
            }
            self.rows(ask, [left + 14, y + 8 + more], across, &mut measure, false)
        }
        y += tall + 14;
        for d in &turn.did {
            if !dry && self.seen(y, 24) {
                b.glyph("\u{e73e}", [LEFT, y, 18, 24], 12, t.accent);
                b.text(d, [LEFT + 24, y, wide - 24, 24], 13, t.muted, false, false)
            }
            y += 26
        }
        let going = k.busy && last;
        let n = i + 1;
        if !turn.answer.is_empty() {
            let laid = s
                .answer
                .get_or_insert_with(|| mark::lay(&mark::read(&turn.answer), wide, &mut measure));
            if !dry {
                self.rows(laid, [LEFT, y], wide, &mut measure, going);
                for (c, (top, _, _)) in laid.codes.iter().enumerate() {
                    let area = [LEFT + wide - 36, y + top + 2, 32, 32];
                    let m = c + 1;
                    let name = say!(
                        "Copiar el código {m} de la respuesta {n}",
                        "Copy code {m} from answer {n}"
                    );
                    self.icon(area, "\u{e8c8}", &name, Action::Mind(Do::Code(i, c)), false)
                }
            }
            y += laid.tall + 8;
            // Los enlaces van aparte, con el sitio al que llevan de verdad.
            let (mut x, links) = (LEFT, laid.links.clone());
            for (j, url) in links.iter().enumerate() {
                let Some(site) = mark::site(url) else {
                    continue;
                };
                let own = (b.measure(&site, 13, false) + 44).min(wide);
                if x > LEFT && x + own > LEFT + wide {
                    x = LEFT;
                    y += 38
                }
                if !dry {
                    let area = [x, y, own, 32];
                    b.rect(x, y, own, 32, t.inner, self.surface);
                    b.glyph("\u{e8a7}", [x + 6, y, 24, 32], 12, t.accent);
                    b.text(&site, [x + 32, y, own - 38, 32], 13, t.fg, false, false);
                    let name = say!("Abrir {url}", "Open {url}");
                    self.target(area, &name, Action::Mind(Do::Link(url.clone())))
                }
                x += own + 6;
                if j + 1 == links.len() {
                    y += 38
                }
            }
        }
        if going {
            let calls = !k.cards.is_empty();
            if k.thinking && !calls {
                if !dry && self.seen(y, 28) {
                    b.glyph(GLYPH, [LEFT, y, 20, 28], 14, t.accent);
                    let text = tr!("Pensando…");
                    b.text(
                        text,
                        [LEFT + 28, y, wide - 28, 28],
                        14,
                        t.muted,
                        false,
                        false,
                    )
                }
                y += 32
            }
            return y;
        }
        if let Some(why) = &turn.error {
            let laid = s
                .error
                .get_or_insert_with(|| mark::lay(&plain(why), wide - 58, &mut measure));
            let buttons = last || turn.fix;
            let tall = laid.tall + 24 + if buttons { 42 } else { 0 };
            if !dry {
                b.rect(LEFT, y, wide, tall, t.inner, self.surface);
                b.glyph("\u{e783}", [LEFT + 8, y + 10, 32, 24], 16, t.alert);
                self.rows(laid, [LEFT + 44, y + 12], wide - 58, &mut measure, false);
                let mut x = LEFT + 40;
                let line = y + laid.tall + 20;
                let mut acts = vec![];
                if last {
                    acts.push((tr!("Reintentar"), Action::Mind(Do::Again), 110))
                }
                if turn.fix {
                    let set = Action::Settings(section::LINKS);
                    acts.push((tr!("Abrir Conexiones"), set, 150))
                }
                for (label, act, own) in acts {
                    self.button([x, line, own, 34], label, act, false);
                    x += own + 8
                }
            }
            y += tall + 6
        }
        if !turn.answer.is_empty() {
            if !dry {
                let copy = say!("Copiar la respuesta {n}", "Copy answer {n}");
                let act = Action::Mind(Do::Copy(i));
                self.icon([LEFT - 6, y, 32, 32], "\u{e8c8}", &copy, act, false);
                if last && turn.error.is_none() {
                    let again = Action::Mind(Do::Again);
                    let name = tr!("Volver a preguntar");
                    self.icon([LEFT + 30, y, 32, 32], "\u{e72c}", name, again, false)
                }
            }
            y += 34
        }
        y
    }
    /// Escribe un texto ya acomodado, solo la parte que se ve de la lista.
    fn rows(
        &self,
        laid: &Laid,
        [x, y]: [i32; 2],
        wide: i32,
        measure: &mut dyn FnMut(&str, Face, i32) -> f32,
        going: bool,
    ) {
        let room = [self.p.top, self.p.top + self.p.height];
        written(self.b, self.t, laid, [x, y, wide, 0], room, measure, going)
    }
    /// Un pedido que espera un sí.
    fn wish(&mut self, k: &Talk, i: usize, y: i32, dry: bool) -> i32 {
        let (b, t, w) = (self.b, self.t, self.p.size().0);
        let (id, want, (title, detail)) = &k.cards[i];
        let lines: Vec<_> = detail.lines().filter(|l| !l.is_empty()).collect();
        let tall = 40 + lines.len() as i32 * 20 + 52;
        if dry {
            return y + tall;
        }
        let wide = w - 2 * LEFT;
        b.rect(LEFT, y, wide, tall, t.inner.max(12), self.surface);
        b.stroke([LEFT, y, wide, tall], t.inner.max(12), 1., t.accent);
        let glyph = match want {
            Want::Event(_) => "\u{e787}",
            _ => crate::hooks::GLYPH,
        };
        b.glyph(glyph, [LEFT + 8, y + 8, 32, 32], 17, t.accent);
        b.text(
            title,
            [LEFT + 48, y + 8, wide - 60, 32],
            14,
            t.fg,
            true,
            false,
        );
        for (n, l) in lines.iter().enumerate() {
            let col = if n == 0 { t.fg } else { t.muted };
            let area = [LEFT + 48, y + 38 + n as i32 * 20, wide - 60, 20];
            b.text(l, area, 13, col, false, false)
        }
        let yes = match want {
            Want::Event(_) => tr!("Agregar"),
            _ => tr!("Correr"),
        };
        let line = y + tall - 46;
        let what = lines.first().copied().unwrap_or_default();
        let area = [LEFT + 48, line, 120, 34];
        b.rect(area[0], line, 120, 34, t.inner, t.accent);
        b.text(yes, area, 13, t.bg | 0xff00_0000, true, true);
        self.target(area, &format!("{yes}: {what}"), Action::Mind(Do::Yes(*id)));
        let area = [LEFT + 176, line, 80, 34];
        self.named(
            area,
            "No",
            &format!("No: {what}"),
            Action::Mind(Do::No(*id)),
            false,
        );
        y + tall
    }
    /// Acomoda el campo y dice dónde empieza lo de abajo.
    fn composed(&mut self, k: &mut Talk, h: i32) -> i32 {
        let (b, w) = (self.b, self.p.size().0);
        let wide = (w - 2 * LEFT - 26) as f32;
        let widths = &mut k.widths;
        k.lines = k.field.wrap(wide, |s| widths.of(b, s, Face::Plain, 14));
        let shown = k.lines.len().clamp(1, MOST);
        let at = line_of(&k.lines, k.field.caret());
        k.first = k.first.min(at).max((at + 1).saturating_sub(shown));
        k.first = k.first.min(k.lines.len() - shown.min(k.lines.len()));
        let field = shown as i32 * LINE + 16;
        let top = h - 14 - 42 - field;
        k.area = [LEFT, top, w - 2 * LEFT, field];
        top - if k.piece.is_some() { 212 } else { 0 }
    }
    fn composer(&mut self, k: &mut Talk, top: i32) {
        let (b, t, w) = (self.b, self.t, self.p.size().0);
        let [x, y, wide, tall] = k.area;
        if let Some(p) = &k.piece {
            self.piece(k, p, top)
        }
        let on = self.p.keyboard.is_none();
        b.rect(x, y, wide, tall + 42, t.inner.max(14), self.surface);
        if on && !t.contrast {
            b.stroke([x, y, wide, tall + 42], t.inner.max(14), 1., t.soft(0.22))
        } else if on {
            b.stroke([x, y, wide, tall + 42], t.inner.max(14), 2., t.accent)
        }
        let f = &k.field;
        let (s, pick) = (f.get(), f.selection());
        let hint = if k.piece.is_some() {
            tr!("O escribí qué querés hacer con el texto")
        } else {
            tr!("Escribí tu pregunta")
        };
        b.clip([x + 8, y + 2, wide - 16, tall - 2]);
        if s.is_empty() {
            // Un poco más allá del cursor, que si no tapa la primera letra.
            b.write(hint, [x as f32 + 17., y as f32 + 9.], 14, t.muted)
        }
        let at = line_of(&k.lines, f.caret());
        for (n, r) in k.lines.iter().enumerate().skip(k.first).take(MOST) {
            let line = y + 9 + (n - k.first) as i32 * LINE;
            let to = |i: usize| x as f32 + 13. + b.advance(&s[r.start..i], 14);
            let (from, till) = (pick.start.max(r.start), pick.end.min(r.end));
            if from < till {
                let (from, till) = (to(from), to(till));
                let tone = alpha(t.accent, 0.35);
                b.rect(
                    from as i32,
                    line,
                    (till - from).ceil() as i32,
                    LINE,
                    2,
                    tone,
                )
            }
            b.write(&s[r.clone()], [x as f32 + 13., line as f32], 14, t.fg);
            if n == at && on {
                b.rect(
                    to(f.caret().clamp(r.start, r.end)) as i32,
                    line,
                    2,
                    LINE,
                    0,
                    t.accent,
                )
            }
        }
        b.unclip();
        self.push(k.area, tr!("Tu pregunta"), Action::Mind(Do::Field));
        let state = State::Text(s.into());
        self.says(
            Role::Edit,
            state,
            tr!("Tu pregunta"),
            tr!("Enter manda y Mayús + Enter baja un renglón"),
        );
        let line = y + tall + 2;
        for (i, (glyph, name, what)) in [
            ("\u{e77f}", tr!("Sumar el texto copiado"), Do::Clip),
            ("\u{e723}", tr!("Sumar un archivo de texto"), Do::File),
        ]
        .into_iter()
        .enumerate()
        {
            let area = [x + 6 + i as i32 * 36, line, 32, 32];
            self.icon(area, glyph, name, Action::Mind(what), false)
        }
        let status = if !k.status.is_empty() {
            k.status.as_str()
        } else if s.is_empty() {
            ""
        } else {
            tr!("Mayús + Enter baja un renglón")
        };
        b.text(
            status,
            [x + 84, line, wide - 84 - 46, 32],
            12,
            t.muted,
            false,
            false,
        );
        let send = [w - LEFT - 40, line, 32, 32];
        let (glyph, name, what) = if k.busy {
            ("\u{e71a}", tr!("Parar"), Do::Stop)
        } else {
            ("\u{e74a}", tr!("Mandar"), Do::Send)
        };
        let live = k.busy || !s.trim().is_empty();
        let back = if live { t.accent } else { t.soft(0.12) };
        b.rect(send[0], line, 32, 32, 16, back);
        let col = if live { t.bg | 0xff00_0000 } else { t.muted };
        b.glyph(glyph, send, 14, col);
        self.glow(send, 16);
        self.tip(send, name, Action::Mind(what.clone()));
        self.push(send, name, Action::Mind(what))
    }
    /// El texto que se trajo: qué es, cómo empieza, a dónde va y qué se puede hacer con él.
    fn piece(&mut self, k: &Talk, p: &Piece, top: i32) {
        let (b, t, w) = (self.b, self.t, self.p.size().0);
        let wide = w - 2 * LEFT;
        b.rect(LEFT, top, wide, 204, t.inner.max(14), self.surface);
        b.glyph(mic(p), [LEFT + 8, top + 6, 28, 32], 14, t.accent);
        let name = [LEFT + 42, top + 6, wide - 84, 32];
        b.text(&p.name(), name, 13, t.fg, true, false);
        let area = [LEFT + wide - 38, top + 6, 32, 32];
        self.icon(
            area,
            "\u{e711}",
            tr!("Sacar el texto"),
            Action::Mind(Do::Drop),
            false,
        );
        let start: String = p.text.chars().take(400).collect();
        let start = start.split_whitespace().collect::<Vec<_>>().join(" ");
        b.paragraph(&start, [LEFT + 14, top + 40, wide - 28, 52], 3, 12, t.muted);
        let whole = if k.away {
            say!(
                "Al elegir, se manda entero a {}",
                "When you choose, all of it goes to {}",
                k.place
            )
        } else {
            tr!("Se lee en este equipo: no sale de acá").into()
        };
        b.text(
            &whole,
            [LEFT + 14, top + 96, wide - 28, 22],
            12,
            t.fg,
            false,
            false,
        );
        let mut flow = Flow::new(LEFT + 10, top + 124, wide - 20, 6);
        for (area, deed) in flow.grid(3, 34, 6).into_iter().zip(Deed::ALL) {
            let act = Action::Mind(Do::With(deed));
            b.rect(area[0], area[1], area[2], area[3], t.inner, t.soft(0.08));
            if t.contrast {
                b.stroke(area, t.inner, 1., t.edge)
            }
            b.text(deed.name(), area, 13, t.fg, false, true);
            self.target(area, deed.name(), act)
        }
    }
}
/// Escribe un texto ya acomodado entre esas dos alturas. `going`: todavía está llegando.
pub fn written(
    b: &Canvas,
    t: &Theme,
    laid: &Laid,
    [x, y, wide, _]: Area,
    [from, to]: [i32; 2],
    measure: &mut dyn FnMut(&str, Face, i32) -> f32,
    going: bool,
) {
    let seen = |y: i32, h: i32| y + h > from && y < to;
    for (top, tall, _) in &laid.codes {
        if seen(y + top, *tall) {
            b.rect(x, y + top, wide, *tall, t.inner, t.soft(0.075));
            let label = [x + 12, y + top + 2, wide - 60, 32];
            b.text(tr!("Código"), label, 12, t.muted, false, false)
        }
    }
    for line in laid.lines.iter().filter(|l| seen(y + **l, 1)) {
        b.rect(x, y + line, wide, 1, 0, t.soft(0.16))
    }
    let end = laid.rows.len().saturating_sub(1);
    for (i, r) in laid.rows.iter().enumerate() {
        let top = y + r.y;
        if !seen(top, r.tall) {
            continue;
        }
        if r.quote {
            b.rect(x, top, 3, r.tall, 1, t.edge)
        }
        let block = laid.codes.iter().any(|c| (c.0..c.0 + c.1).contains(&r.y));
        let line = top as f32 + (r.tall as f32 - r.size as f32 * 1.33) / 2.;
        let mut after = x as f32;
        for (j, p) in r.pieces.iter().enumerate() {
            let at = x as f32 + p.x;
            let own = measure(p.text.trim_end(), p.face, r.size);
            after = at + own;
            if p.face == Face::Code && !block {
                let tone = t.soft(0.12);
                b.rect(
                    at as i32 - 2,
                    top + 2,
                    own.ceil() as i32 + 4,
                    r.tall - 4,
                    4,
                    tone,
                )
            }
            let mark = j == 0 && p.text == "•";
            let col = if p.face == Face::Link || mark {
                t.accent
            } else if r.quote {
                t.muted
            } else {
                t.fg
            };
            b.write_in(&p.text, [at, line], r.size, col, p.face)
        }
        let text: String = r.pieces.iter().map(|p| p.text.as_str()).collect();
        b.told([x, top, wide, r.tall], text.trim());
        if going && i == end {
            b.rect(after as i32 + 3, top + 3, 7, r.tall - 6, 2, t.accent)
        }
    }
}
/// Una conversación de ejemplo, para dibujar la página sin preguntarle a nadie.
#[cfg(debug_assertions)]
pub fn example() -> Vec<Turn> {
    let turn = |ask: &str, answer: &str| Turn {
        ask: ask.into(),
        answer: answer.into(),
        ..Default::default()
    };
    if crate::lang::spanish() {
        vec![
            Turn {
                did: vec!["Temporizador de 25 min".into()],
                ..turn(
                    "Poné un temporizador de 25 minutos y contame cómo aprovecharlos",
                    "Listo. Para que rindan:\n\n- **Una sola tarea**, escrita antes de empezar.\n- Notificaciones en silencio.\n- Al terminar, *cinco minutos* lejos de la pantalla.",
                )
            },
            turn(
                "¿Cómo busco en PowerShell los archivos más grandes?",
                "Con `Get-ChildItem` y un orden por tamaño:\n\n```powershell\nGet-ChildItem -Recurse -File |\n    Sort-Object Length -Descending |\n    Select-Object -First 10 Name, Length\n```\n\nCambiá el `10` por los que quieras ver. Está explicado en [la documentación](https://learn.microsoft.com/powershell/).",
            ),
        ]
    } else {
        vec![
            Turn {
                did: vec!["25 min timer".into()],
                ..turn(
                    "Set a 25 minute timer and tell me how to make the most of it",
                    "Done. To make it count:\n\n- **One task only**, written down before you start.\n- Notifications on silent.\n- When it ends, *five minutes* away from the screen.",
                )
            },
            turn(
                "How do I find the largest files with PowerShell?",
                "With `Get-ChildItem`, sorted by size:\n\n```powershell\nGet-ChildItem -Recurse -File |\n    Sort-Object Length -Descending |\n    Select-Object -First 10 Name, Length\n```\n\nChange `10` to see more. It’s explained in [the documentation](https://learn.microsoft.com/powershell/).",
            ),
        ]
    }
}
impl Panel {
    /// Con esta conversación, para el video.
    #[cfg(debug_assertions)]
    pub fn promo_mind(&mut self, chat: Vec<Turn>) {
        self.talk.sync(&chat)
    }
    /// La página en uno de sus momentos, para dibujarla sin preguntarle a nadie: apagada, vacía,
    /// con una conversación, contestando, con un pedido, con un error y con un texto para mandar.
    #[cfg(debug_assertions)]
    pub fn sample_mind(&mut self, case: usize) {
        let mut k = Talk {
            who: "Claude",
            place: "api.anthropic.com".into(),
            model: "claude-opus-5-6".into(),
            away: true,
            tools: true,
            ..Default::default()
        };
        let mut chat = example();
        match case {
            0 => {
                k.lacks = Some(
                    tr!("El asistente está apagado. Elegí un servicio y encendelo para empezar")
                        .into(),
                );
                chat.clear()
            }
            1 => chat.clear(),
            2 => {}
            3 => {
                k.busy = true;
                chat.remove(0);
                let cut = chat[0].answer.len() / 2;
                let cut = (cut..).find(|i| chat[0].answer.is_char_boundary(*i));
                chat[0].answer.truncate(cut.unwrap_or(0))
            }
            4 => {
                let e = crate::mind::tools::Event {
                    title: if crate::lang::spanish() {
                        "Cena con Ana"
                    } else {
                        "Dinner with Ana"
                    }
                    .into(),
                    day: [2027, 1, 8],
                    start: Some(21 * 60),
                    minutes: 90,
                    place: String::new(),
                };
                let want = Want::Event(e);
                let text = crate::mind::describe(&want, &[]);
                (k.busy, k.thinking) = (true, true);
                k.cards = vec![(1, want, text)];
                chat.truncate(1);
                chat[0].ask = if crate::lang::spanish() {
                    "Agendá una cena con Ana el viernes a las 9"
                } else {
                    "Add dinner with Ana on Friday at 9"
                }
                .into();
                chat[0].did.clear();
                chat[0].answer.clear()
            }
            5 => {
                chat[1].answer.clear();
                chat[1].error =
                    Some(crate::mind::client::Fault::Key.text(crate::mind::client::Who::Claude));
                chat[1].fix = true
            }
            _ => {
                chat.clear();
                let text = if crate::lang::spanish() {
                    "Hola a todos: les paso el resumen de la reunión de ayer. Quedamos en adelantar la entrega una semana y en revisar el presupuesto con los números nuevos antes del jueves."
                } else {
                    "Hi all: here’s the summary of yesterday’s meeting. We agreed to move the delivery up a week and to review the budget with the new numbers before Thursday."
                };
                k.piece = Some(Piece {
                    file: None,
                    text: text.into(),
                });
                k.field = Text::new(if crate::lang::spanish() {
                    "Pasalo a una lista\ncon quién hace cada cosa"
                } else {
                    "Turn it into a list\nwith who does what"
                })
            }
        }
        k.sync(&chat);
        self.talk = k
    }
}
#[cfg(test)]
mod test {
    use super::*;
    fn key(code: u16) -> Key {
        Key {
            code,
            ..Default::default()
        }
    }
    fn paint(p: &mut Panel) {
        crate::draw::init();
        let c = Config::factory();
        let (w, h) = p.size();
        let b = Canvas::new(w, h);
        p.paint(&b, &Theme::solid(&c, ""), &c)
    }
    #[test]
    fn writes_several_lines() {
        let mut p = Panel::default();
        p.open(Page::Mind);
        p.sample_mind(1);
        paint(&mut p);
        assert_eq!(p.talk.lines.len(), 1);
        p.talk.insert("uno");
        let enter = Key {
            code: VK_RETURN,
            shift: true,
            ctrl: false,
        };
        assert_eq!(p.talk.key(enter, 100), Press::Reply(Reply::Redraw));
        p.talk.insert("dos y medio");
        paint(&mut p);
        assert_eq!(p.talk.lines.len(), 2);
        // Arriba sube un renglón a la misma altura; más arriba mueve la conversación.
        assert_eq!(p.talk.key(key(VK_UP), 100), Press::Reply(Reply::Redraw));
        assert_eq!(p.talk.field.caret(), 3);
        assert_eq!(p.talk.key(key(VK_UP), 100), Press::Scroll(-48));
        p.talk.key(key(VK_END), 100);
        assert_eq!(p.talk.field.caret(), 3);
        assert_eq!(p.talk.key(key(VK_RETURN), 100), Press::Do(Do::Send));
        assert_eq!(p.talk.key(key(VK_ESCAPE), 100), Press::Pass);
        p.talk.busy = true;
        assert_eq!(p.talk.key(key(VK_ESCAPE), 100), Press::Do(Do::Stop));
        // Veinte renglones: se ve la parte donde está el cursor.
        p.talk.insert(&"\nx".repeat(20));
        paint(&mut p);
        let at = line_of(&p.talk.lines, p.talk.field.caret());
        assert!((p.talk.first..p.talk.first + MOST).contains(&at));
    }
    #[test]
    fn follows_the_end_unless_reading() {
        let mut p = Panel::default();
        p.open(Page::Mind);
        p.sample_mind(2);
        let mut chat = example();
        chat[1].answer = "Un párrafo.\n\n".repeat(40);
        p.talk.sync(&chat);
        paint(&mut p);
        let end = p.scroll;
        assert!(end > 200);
        chat[1].answer.push_str("Y otro más.\n\nY otro.");
        p.talk.sync(&chat);
        paint(&mut p);
        assert!(p.scroll > end);
        p.scroll_by(-300);
        let here = p.scroll;
        chat[1].answer.push_str("\n\nSigue.");
        p.talk.sync(&chat);
        paint(&mut p);
        assert_eq!(p.scroll, here);
        // Una pregunta nueva vuelve al final.
        chat.push(Turn {
            ask: "¿Y?".into(),
            ..Default::default()
        });
        p.talk.sync(&chat);
        paint(&mut p);
        assert!(p.scroll > here)
    }
    #[test]
    fn a_link_says_where_it_goes() {
        let mut p = Panel::default();
        p.open(Page::Mind);
        p.sample_mind(1);
        let turn = Turn {
            ask: "x".into(),
            answer:
                "[tu banco](https://malo.example/a) y [otro](http://sin.cifrar) y [c](file:///c:/x)"
                    .into(),
            ..Default::default()
        };
        p.talk.sync(&[turn]);
        paint(&mut p);
        let links: Vec<_> = p
            .hits
            .iter()
            .filter(|h| matches!(h.1, Action::Mind(Do::Link(_))))
            .collect();
        assert_eq!(links.len(), 1);
        assert!(p
            .labels
            .iter()
            .any(|l| l.contains("https://malo.example/a")));
    }
}
