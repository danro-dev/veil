//! Notas: texto simple en un archivo tuyo dentro de `notas`. Quitar el widget no borra la nota.
use super::{
    text::{line_of, Go, Text},
    *,
};
use std::{fs, ops::Range, path::PathBuf};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const SIZE: i32 = 14;
const LINE: i32 = 20;
const EDGE: i32 = 14;

pub fn folder() -> PathBuf {
    #[cfg(test)]
    return std::env::temp_dir().join(format!("veil-notas-{}", std::process::id()));
    #[cfg(not(test))]
    crate::paths::root().join("notas")
}
/// Archivo de una nota: el elegido o, si no, uno con el nombre del widget.
pub fn path(s: &Spot) -> PathBuf {
    let own = s.options.get("file").and_then(Value::as_str);
    let id = own.filter(|id| crate::scene::name(id)).unwrap_or(&s.id);
    folder().join(format!("{id}.txt"))
}
pub fn taken(id: &str) -> bool {
    folder().join(format!("{id}.txt")).exists()
}
/// Notas que ya existen, para volver a mostrar una.
pub fn list() -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(folder())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "txt"))
        .filter_map(|f| Some(f.path().file_stem()?.to_str()?.to_owned()))
        .filter(|id| crate::scene::name(id))
        .collect();
    out.sort();
    out.truncate(60);
    out
}
pub fn options() -> Vec<Opt> {
    vec![option("file", tr!("Nota"), "note", "".into())]
}

/// Un archivo de texto que se guarda solo.
#[derive(Default)]
pub struct Paged {
    path: PathBuf,
    /// Lo último que se leyó o se escribió.
    known: String,
    pub error: Option<String>,
}
impl Paged {
    pub fn open(path: PathBuf) -> (Self, String) {
        let mut out = Self {
            path,
            ..Default::default()
        };
        let text = out.read().unwrap_or_else(|e| {
            out.error = Some(e);
            String::new()
        });
        (out, text)
    }
    fn read(&mut self) -> Result<String, String> {
        let broken = |_| tr!("No se pudo leer la nota").to_owned();
        let size = match fs::metadata(&self.path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.known.clear();
                return Ok(String::new());
            }
            m => m.map_err(broken)?.len(),
        };
        // Más larga de lo que se puede escribir: mostrarla cortada y guardarla la perdería.
        if size > text::LIMIT as u64 {
            return Err(tr!("La nota es demasiado larga").into());
        }
        let bytes = fs::read(&self.path).map_err(broken)?;
        let text =
            String::from_utf8(bytes).map_err(|_| tr!("La nota no es texto UTF-8").to_owned())?;
        self.known = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        Ok(self.known.clone())
    }
    /// ¿Está guardado todo esto?
    pub fn holds(&self, text: &str) -> bool {
        self.known == text
    }
    /// Lo que cambió desde otro programa. Nada si sigue igual.
    pub fn fresh(&mut self) -> Option<String> {
        let old = self.known.clone();
        match self.read() {
            Ok(new) => {
                self.error = None;
                (new != old).then_some(new)
            }
            Err(e) => {
                self.error = Some(e);
                None
            }
        }
    }
    /// Escribe en un archivo aparte y lo cambia de una vez. Lo que otro programa haya guardado
    /// mientras tanto queda en una copia. Devuelve si quedó guardado.
    pub fn write(&mut self, text: &str) -> bool {
        if self.error.is_some() || self.known == text {
            return true;
        }
        let ours = self.known.clone();
        let theirs = self.read().unwrap_or_default();
        let result = (|| -> std::io::Result<()> {
            if let Some(dir) = self.path.parent() {
                fs::create_dir_all(dir)?
            }
            if !theirs.is_empty() && theirs != ours && theirs != text {
                let copy = (1..100)
                    .map(|n| self.path.with_extension(format!("copia{n}.txt")))
                    .find(|p| !p.exists());
                if let Some(copy) = copy {
                    fs::copy(&self.path, copy)?;
                }
            }
            let new = self.path.with_extension("nuevo");
            fs::write(&new, text)?;
            fs::rename(&new, &self.path)
        })();
        self.known = if result.is_ok() { text.into() } else { ours };
        result.is_ok()
    }
}

pub struct Notes {
    file: Paged,
    text: Text,
    lines: Vec<Range<usize>>,
    /// Ancho y escala con que se partieron los renglones. Nada: hay que volver a partirlos.
    fitted: Option<(i32, f32)>,
    ruler: Option<Canvas>,
    top: i32,
    height: i32,
    /// Distancia que se conserva al subir y bajar.
    column: Option<f32>,
    /// El próximo dibujo muestra el cursor.
    follow: bool,
}
impl Notes {
    pub fn open(path: PathBuf) -> Self {
        let (file, text) = Paged::open(path);
        Self {
            file,
            text: Text::new(&text),
            lines: vec![],
            fitted: None,
            ruler: None,
            top: 0,
            height: 0,
            column: None,
            follow: false,
        }
    }
    fn fit(&mut self, wide: i32, scale: f32) {
        if self.fitted == Some((wide, scale)) {
            return;
        }
        let ruler = Canvas::new(1, 1);
        ruler.clear();
        ruler.scale(scale);
        let mut known = std::collections::HashMap::<String, f32>::new();
        self.lines = self.text.wrap(wide as f32, |s| match known.get(s) {
            Some(v) => *v,
            None => {
                let v = ruler.advance(s, SIZE);
                known.insert(s.into(), v);
                v
            }
        });
        self.ruler = Some(ruler);
        self.fitted = Some((wide, scale))
    }
    fn refit(&mut self) {
        if let Some((wide, scale)) = self.fitted.take() {
            self.fit(wide, scale)
        }
    }
    fn measure(&self, s: &str) -> f32 {
        self.ruler.as_ref().map_or(0., |r| r.advance(s, SIZE))
    }
    /// Letra bajo un punto del widget.
    fn at(&self, [x, y]: [i32; 2]) -> usize {
        let last = self.lines.len() as i32 - 1;
        let line = ((y - 10 + self.top) / LINE).clamp(0, last.max(0));
        self.on_line(line as usize, (x - EDGE) as f32)
    }
    fn on_line(&self, line: usize, x: f32) -> usize {
        let Some(r) = self.lines.get(line).cloned() else {
            return 0;
        };
        // El espacio que cuelga al final pertenece al renglón, pero el cursor queda antes.
        let next = self.lines.get(line + 1);
        let hangs = next.is_some_and(|n| n.start == r.end);
        let end = if hangs && self.text.get()[r.clone()].ends_with(' ') {
            r.end - 1
        } else {
            r.end
        };
        self.text.nearest(r.start..end, x, |s| self.measure(s))
    }
    fn vertical(&mut self, by: i32, select: bool) {
        let line = line_of(&self.lines, self.text.caret());
        let from = self.lines.get(line).map_or(0, |r| r.start);
        let x = self
            .column
            .unwrap_or_else(|| self.measure(&self.text.get()[from..self.text.caret()]));
        let next = line as i32 + by;
        let at = if next < 0 {
            0
        } else if next >= self.lines.len() as i32 {
            self.text.get().len()
        } else {
            self.on_line(next as usize, x)
        };
        self.text.put(at, select);
        self.column = Some(x)
    }
    fn changed(&mut self) -> Reply {
        self.column = None;
        self.follow = true;
        self.refit();
        Reply::Changed
    }
    /// Cuánto se puede bajar.
    fn most(&self) -> i32 {
        (self.lines.len() as i32 * LINE - self.height).max(0)
    }
}
impl Widget for Notes {
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        if let Some(e) = &self.file.error {
            return Err(e.clone());
        }
        let (b, t) = (p.b, p.t);
        self.height = p.h - 20;
        self.fit(p.w - 2 * EDGE, b.zoom());
        if self.text.get().is_empty() && !d.typing {
            p.note(tr!("Escribí algo acá"), "\u{e70b}");
            return Ok(());
        }
        if std::mem::take(&mut self.follow) {
            let y = line_of(&self.lines, self.text.caret()) as i32 * LINE;
            self.top = self.top.clamp((y + LINE - self.height).max(0), y)
        }
        self.top = self.top.clamp(0, self.most());
        b.clip([0, 10, p.w, self.height]);
        let chosen = self.text.selection();
        let caret = line_of(&self.lines, self.text.caret());
        for (i, r) in self.lines.iter().enumerate() {
            let y = 10 + i as i32 * LINE - self.top;
            if y + LINE < 10 || y > 10 + self.height {
                continue;
            }
            let part = &self.text.get()[r.clone()];
            let to = |at: usize| b.advance(&part[..at - r.start], SIZE);
            if d.typing && chosen.start < r.end && chosen.end > r.start {
                let from = to(chosen.start.max(r.start));
                let till = to(chosen.end.min(r.end));
                let tone = crate::theme::alpha(t.accent, 0.35);
                let wide = (till - from).ceil() as i32;
                b.rect(EDGE + from as i32, y, wide, LINE, 2, tone)
            }
            b.write(part, [EDGE as f32, y as f32 + 1.], SIZE, t.fg);
            if d.typing && caret == i {
                let x = EDGE + to(self.text.caret().min(r.end)) as i32;
                b.rect(x, y + 1, 2, LINE - 2, 0, t.accent)
            }
        }
        b.unclip();
        if self.most() > 0 {
            let (all, h) = (self.height + self.most(), self.height);
            let long = (h * h / all).max(16);
            let y = 10 + (h - long) * self.top / self.most();
            b.rect(p.w - 6, y, 3, long, 1, t.soft(0.3))
        }
        Ok(())
    }
    fn touch(&mut self, what: Touch, at: [i32; 2]) -> Reply {
        if self.file.error.is_some() {
            return Reply::None;
        }
        match what {
            Touch::Down => {
                // Al empezar a escribir se parte de lo que diga el archivo ahora.
                self.reread();
                self.text.put(self.at(at), false);
                self.column = None;
                Reply::Type
            }
            Touch::Drag => {
                self.text.put(self.at(at), true);
                self.follow = true;
                Reply::Redraw
            }
            _ => Reply::Redraw,
        }
    }
    fn reread(&mut self) {
        if self.file.holds(self.text.get()) {
            if let Some(new) = self.file.fresh() {
                self.text = Text::new(&new);
                self.refit()
            }
        }
    }
    fn wheel(&mut self, by: i32) -> Reply {
        let old = self.top;
        self.top = (self.top + by * 2 * LINE).clamp(0, self.most());
        if self.top == old {
            Reply::None
        } else {
            Reply::Redraw
        }
    }
    fn key(&mut self, k: Key) -> Reply {
        self.follow = true;
        let page = (self.height / LINE - 1).max(1);
        let line = line_of(&self.lines, self.text.caret());
        match k.code {
            VK_ESCAPE => return Reply::Done,
            VK_UP => self.vertical(-1, k.shift),
            VK_DOWN => self.vertical(1, k.shift),
            VK_PRIOR => self.vertical(-page, k.shift),
            VK_NEXT => self.vertical(page, k.shift),
            VK_HOME | VK_END if k.ctrl => {
                let go = if k.code == VK_HOME {
                    Go::Start
                } else {
                    Go::End
                };
                self.column = None;
                self.text.go(go, k.shift)
            }
            VK_HOME | VK_END => {
                self.column = None;
                let far = if k.code == VK_HOME { 0. } else { f32::MAX };
                self.text.put(self.on_line(line, far), k.shift)
            }
            _ => {
                let Some(reply) = self.text.key(k) else {
                    return Reply::None;
                };
                self.column = None;
                return if reply == Reply::Changed {
                    self.changed()
                } else {
                    reply
                };
            }
        }
        Reply::Redraw
    }
    fn letter(&mut self, c: char) -> Reply {
        let mut own = [0; 4];
        let text = if c == '\r' {
            "\n"
        } else {
            c.encode_utf8(&mut own)
        };
        self.paste(text)
    }
    fn paste(&mut self, s: &str) -> Reply {
        if self.text.insert(s, std::time::Instant::now()) {
            return self.changed();
        }
        Reply::None
    }
    fn cut(&mut self) -> Reply {
        if self.text.cut() {
            return self.changed();
        }
        Reply::None
    }
    fn leave(&mut self) {
        self.text.put(self.text.caret(), false);
        self.flush()
    }
    fn flush(&mut self) {
        self.file.write(self.text.get());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn place(name: &str) -> PathBuf {
        let dir = folder().join(name);
        fs::create_dir_all(&dir).unwrap();
        dir.join("nota.txt")
    }
    fn key(code: u16) -> Key {
        Key {
            code,
            ..Default::default()
        }
    }
    #[test]
    fn a_note_is_kept() {
        crate::draw::init();
        let path = place("guardada");
        let mut n = Notes::open(path.clone());
        n.height = 60;
        n.fit(100, 1.);
        for c in "Comprar pan y queso".chars() {
            assert_eq!(n.letter(c), Reply::Changed);
        }
        assert!(n.lines.len() >= 2 && !path.exists());
        n.flush();
        assert_eq!(fs::read_to_string(&path).unwrap(), "Comprar pan y queso");
        // Subir y bajar conserva la columna.
        let end = n.text.caret();
        n.key(key(VK_UP));
        assert!(n.text.caret() < end);
        n.key(key(VK_DOWN));
        assert_eq!(n.text.caret(), end);
        n.key(key(VK_HOME));
        assert_eq!(n.text.caret(), n.lines.last().unwrap().start);
        assert_eq!(n.key(key(VK_ESCAPE)), Reply::Done);
        // Otro programa la cambió: se toma al volver a tocarla.
        fs::write(&path, "Uno\r\nDos").unwrap();
        assert_eq!(n.touch(Touch::Down, [500, 14]), Reply::Type);
        assert_eq!((n.text.get(), n.text.caret()), ("Uno\nDos", 3));
        n.letter('!');
        // La cambió mientras se escribía: no se pierde ninguna de las dos.
        fs::write(&path, "Tres").unwrap();
        n.flush();
        assert_eq!(fs::read_to_string(&path).unwrap(), "Uno!\nDos");
        let copy = path.with_extension("copia1.txt");
        assert_eq!(fs::read_to_string(copy).unwrap(), "Tres");
        // Volver a abrirla, por ejemplo después de quitar el widget.
        drop(n);
        assert_eq!(Notes::open(path.clone()).text.get(), "Uno!\nDos");
        fs::remove_dir_all(path.parent().unwrap()).unwrap()
    }
    #[test]
    fn a_strange_file_is_not_touched() {
        crate::draw::init();
        let path = place("rara");
        fs::write(&path, [0xff, 0xfe, 0x41, 0]).unwrap();
        let mut n = Notes::open(path.clone());
        assert!(n.file.error.is_some());
        n.letter('x');
        n.flush();
        assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe, 0x41, 0]);
        fs::write(&path, "a".repeat(text::LIMIT + 1)).unwrap();
        assert!(Notes::open(path.clone()).file.error.is_some());
        fs::remove_dir_all(path.parent().unwrap()).unwrap()
    }
}
