//! El Markdown que escriben los modelos: títulos, listas, tablas, negrita, código, fórmulas y
//! enlaces. Lo que no se reconoce queda como está. Primero se separa en bloques y después se acomoda en renglones.
use super::{ink, math};
pub use ink::title;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Face {
    #[default]
    Plain,
    Bold,
    Italic,
    Code,
    Link,
    /// Partes de un cuadro de código: palabras del lenguaje, nombres, textos, números y comentarios.
    Key,
    Name,
    Said,
    Digit,
    Aside,
}
impl Face {
    /// Va con letra de ancho fijo.
    pub fn mono(self) -> bool {
        !matches!(self, Face::Plain | Face::Bold | Face::Italic | Face::Link)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub face: Face,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// Nivel de título, o cero.
    Text(u8, Vec<Span>),
    /// Cuánto entra, qué lleva adelante y el texto.
    Item(u8, String, Vec<Span>),
    Quote(Vec<Span>),
    /// El lenguaje, si lo dijo, y el texto.
    Code(String, String),
    /// Una fórmula en su propio renglón.
    Sum(String),
    Table(Table),
    Line,
}
/// Una tarea por hacer y una hecha.
pub const OPEN: &str = "☐";
pub const DONE: &str = "☑";
/// La primera fila son los nombres de las columnas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub rows: Vec<Vec<Vec<Span>>>,
    /// Las que van contra la derecha, como los números.
    pub right: Vec<bool>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub blocks: Vec<Block>,
    /// Los enlaces, una vez cada uno. Solo `https`.
    pub links: Vec<String>,
}
/// El sitio al que va un enlace, para mostrarlo aunque el texto diga otra cosa.
pub fn site(url: &str) -> Option<String> {
    let a = crate::net::Address::parse(url).filter(|a| a.secure)?;
    url.starts_with("https://").then(|| {
        let host = a.host.trim_start_matches("www.");
        // Un nombre con letras de otro alfabeto puede hacerse pasar por otro: se muestra igual, pero
        // se marca que no es lo que parece.
        if host.is_ascii() {
            host.to_owned()
        } else {
            format!("{host} (!)")
        }
    })
}
fn push(out: &mut Vec<Span>, text: &str, face: Face) {
    if text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(s) if s.face == face && face != Face::Link => s.text.push_str(text),
        _ => out.push(Span {
            text: text.into(),
            face,
        }),
    }
}
/// Texto entre dos marcas iguales, si la segunda está.
fn between<'a>(rest: &'a str, mark: &str) -> Option<(&'a str, &'a str)> {
    let inner = rest.strip_prefix(mark)?;
    let at = inner.find(mark)?;
    let own = &inner[..at];
    let tight = !own.starts_with(' ') && !own.ends_with(' ') && !own.is_empty();
    tight.then(|| (own, &inner[at + mark.len()..]))
}
fn spans(line: &str, links: &mut Vec<String>) -> Vec<Span> {
    let mut out = vec![];
    let (mut rest, mut before) = (line, ' ');
    let mut keep = |url: &str| {
        if site(url).is_some() && !links.iter().any(|l| l == url) && links.len() < 12 {
            links.push(url.into())
        }
    };
    while let Some(c) = rest.chars().next() {
        let edge = !before.is_alphanumeric();
        let sum = |open: &str, shut: &str| {
            let (own, r) = rest.strip_prefix(open)?.split_once(shut)?;
            Some((math::flat(own).replace('\n', " "), Face::Italic, r))
        };
        let found = match c {
            '\\' if rest.starts_with("\\(") && rest.contains("\\)") => sum("\\(", "\\)"),
            '\\' if rest.starts_with("\\[") && rest.contains("\\]") => sum("\\[", "\\]"),
            '$' if rest.starts_with("$$") => sum("$$", "$$").filter(|f| !f.0.is_empty()),
            '$' if edge => between(rest, "$")
                .filter(|(t, r)| math::likely(t) && !r.starts_with(|c: char| c.is_ascii_digit()))
                .map(|(t, r)| (math::flat(t), Face::Italic, r)),
            '`' => between(rest, "`").map(|(t, r)| (t.to_owned(), Face::Code, r)),
            '*' if rest.starts_with("**") => {
                between(rest, "**").map(|(t, r)| (plain(t), Face::Bold, r))
            }
            '_' if rest.starts_with("__") && edge => {
                between(rest, "__").map(|(t, r)| (plain(t), Face::Bold, r))
            }
            '*' => between(rest, "*").map(|(t, r)| (plain(t), Face::Italic, r)),
            // Un nombre_con_guiones no es letra cursiva.
            '_' if edge => between(rest, "_")
                .filter(|(_, r)| !r.starts_with(char::is_alphanumeric))
                .map(|(t, r)| (plain(t), Face::Italic, r)),
            '[' => link(rest).map(|(text, url, r)| {
                keep(url);
                let shown = match site(url) {
                    Some(s) if !text.contains(&s) => format!("{text} ({s})"),
                    Some(_) => text.to_owned(),
                    None => format!("{text} ({url})"),
                };
                (shown, Face::Link, r)
            }),
            'h' if edge && (rest.starts_with("https://") || rest.starts_with("http://")) => {
                let end = rest
                    .find(|c: char| c.is_whitespace() || "<>\"`|".contains(c))
                    .unwrap_or(rest.len());
                let url = rest[..end].trim_end_matches(['.', ',', ';', ':', ')', '!', '?', '*']);
                keep(url);
                Some((url.to_owned(), Face::Link, &rest[url.len()..]))
            }
            '\\' => rest[1..]
                .chars()
                .next()
                .filter(char::is_ascii_punctuation)
                .map(|p| (p.to_string(), Face::Plain, &rest[2..])),
            _ => None,
        };
        match found {
            Some((text, face, r)) => {
                push(&mut out, &text, face);
                before = text.chars().next_back().unwrap_or(' ');
                rest = r
            }
            None => {
                let (own, r) = rest.split_at(c.len_utf8());
                push(&mut out, own, Face::Plain);
                before = c;
                rest = r
            }
        }
    }
    out
}
/// Dentro de una negrita no se buscan más marcas: solo se sacan las de código.
fn plain(text: &str) -> String {
    text.replace('`', "")
}
fn link(rest: &str) -> Option<(&str, &str, &str)> {
    let (text, after) = rest.strip_prefix('[')?.split_once("](")?;
    let (url, after) = after.split_once(')')?;
    let url = url.split_whitespace().next()?;
    (!text.is_empty() && !text.contains(['[', '\n'])).then_some((text, url, after))
}
fn heading(line: &str) -> Option<(u8, &str)> {
    let n = line.bytes().take_while(|b| *b == b'#').count();
    let rest = line[n..].strip_prefix(' ')?;
    ((1..=6).contains(&n)).then(|| (n as u8, rest.trim().trim_end_matches('#').trim_end()))
}
/// Lo que lleva adelante un renglón de una lista, y el resto.
fn bullet(line: &str) -> Option<(String, &str)> {
    for mark in ["- ", "* ", "+ ", "• "] {
        if let Some(rest) = line.strip_prefix(mark) {
            let done = |m: &str| rest.strip_prefix(m).map(str::trim_start);
            if let Some(rest) = done("[ ]") {
                return Some((OPEN.into(), rest));
            }
            if let Some(rest) = done("[x]").or(done("[X]")) {
                return Some((DONE.into(), rest));
            }
            return Some(("•".into(), rest));
        }
    }
    let n = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line[n..]
        .strip_prefix(". ")
        .or_else(|| line[n..].strip_prefix(") "))?;
    ((1..=3).contains(&n)).then(|| (format!("{}.", &line[..n]), rest))
}
/// Las celdas de una fila, sin las barras de los bordes. Una barra dentro de un código no corta.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let (mut out, mut own, mut code, mut skip) = (vec![], String::new(), false, false);
    for c in line.chars() {
        if c == '|' && !code && !skip {
            out.push(std::mem::take(&mut own));
            continue;
        }
        if skip && c == '|' {
            own.pop();
        }
        skip = c == '\\' && !skip;
        code ^= c == '`';
        own.push(c)
    }
    if !own.trim().is_empty() {
        out.push(own)
    }
    out.iter().map(|c| c.trim().to_owned()).collect()
}
/// El renglón que separa los nombres de las filas, y qué columnas van a la derecha.
fn ruler(line: &str) -> Option<Vec<bool>> {
    if !line.contains('|') || !line.contains('-') {
        return None;
    }
    let all = cells(line);
    let fine = |c: &String| {
        let bare = c.trim_matches(':');
        !bare.is_empty() && bare.bytes().all(|b| b == b'-')
    };
    let right = |c: &String| c.ends_with(':') && !c.starts_with(':');
    (!all.is_empty() && all.iter().all(fine)).then(|| all.iter().map(right).collect())
}
/// Tope de columnas: más que esto no es una tabla para leer.
const COLUMNS: usize = 12;
pub fn read(text: &str) -> Doc {
    let mut doc = Doc::default();
    let mut code: Option<(usize, String, String)> = None;
    // Una fórmula que sigue en otros renglones, y con qué se cierra.
    let mut sum: Option<(&str, String)> = None;
    let mut lines = text.lines().peekable();
    // Un renglón seguido de otro es el mismo párrafo solo si no hay nada en el medio.
    let mut open = false;
    while let Some(raw) = lines.next() {
        let line = raw.trim_start();
        if let Some((shut, body)) = &mut sum {
            let end = line.find(*shut);
            body.push_str(&line[..end.unwrap_or(line.len())]);
            body.push('\n');
            if end.is_some() {
                doc.blocks.push(Block::Sum(math::flat(body)));
                sum = None
            }
            continue;
        }
        let fence = line.starts_with("```") || line.starts_with("~~~");
        if let Some((indent, lang, body)) = &mut code {
            if fence {
                let (lang, done) = (std::mem::take(lang), std::mem::take(body));
                doc.blocks.push(Block::Code(lang, done.trim_end().into()));
                code = None
            } else {
                let cut = (raw.len() - line.len()).min(*indent);
                let own = raw.get(cut..).unwrap_or(raw);
                body.push_str(&own.replace('\t', "    "));
                body.push('\n')
            }
            open = false;
            continue;
        }
        if fence {
            let lang = line.trim_start_matches(['`', '~']).trim();
            let lang = lang.split([' ', ',', '{', ':']).next().unwrap_or_default();
            code = Some((raw.len() - line.len(), lang.to_lowercase(), String::new()));
            open = false;
            continue;
        }
        let line = line.trim_end();
        if line.is_empty() {
            open = false;
            continue;
        }
        // Una fórmula aparte: `$$ … $$` o `\[ … \]`, en uno o en varios renglones.
        let opens = [("$$", "$$"), ("\\[", "\\]")]
            .into_iter()
            .find(|o| line.starts_with(o.0));
        if let Some((mark, shut)) = opens {
            let own = &line[2..];
            match own.find(shut) {
                Some(end) if own[end + 2..].trim().is_empty() => {
                    doc.blocks.push(Block::Sum(math::flat(&own[..end])));
                    open = false;
                    continue;
                }
                None if mark == "\\[" || own.is_empty() || lines.peek().is_some() => {
                    sum = Some((shut, format!("{own}\n")));
                    open = false;
                    continue;
                }
                _ => {}
            }
        }
        let next = lines.peek().filter(|_| line.contains('|'));
        if let Some(right) = next.and_then(|l| ruler(l)) {
            let wide = right.len().min(COLUMNS);
            let mut row = |line: &str| {
                let mut all = cells(line);
                all.resize(wide, String::new());
                all.iter()
                    .map(|c| spans(&c.replace("<br>", " "), &mut doc.links))
                    .collect()
            };
            let mut table = Table {
                rows: vec![row(line)],
                right,
            };
            lines.next();
            while let Some(l) = lines.next_if(|l| l.contains('|')) {
                table.rows.push(row(l))
            }
            doc.blocks.push(Block::Table(table));
            open = false;
            continue;
        }
        let depth = ((raw.len() - raw.trim_start().len()) / 2).min(4) as u8;
        let bare: String = line.chars().filter(|c| *c != ' ').collect();
        if bare.len() >= 3
            && ["-", "*", "_"]
                .iter()
                .any(|m| bare.replace(m, "").is_empty())
        {
            doc.blocks.push(Block::Line);
            open = false
        } else if let Some((n, rest)) = heading(line) {
            let own = spans(rest, &mut doc.links);
            doc.blocks.push(Block::Text(n, own));
            open = false
        } else if let Some((mark, rest)) = bullet(line) {
            let own = spans(rest, &mut doc.links);
            doc.blocks.push(Block::Item(depth, mark, own));
            open = true
        } else if let Some(rest) = line.strip_prefix('>') {
            let own = spans(rest.trim_start(), &mut doc.links);
            doc.blocks.push(Block::Quote(own));
            open = false
        } else {
            let own = spans(line, &mut doc.links);
            match doc.blocks.last_mut() {
                Some(Block::Item(_, _, all)) if open && raw.starts_with(' ') => {
                    push(all, " ", Face::Plain);
                    all.extend(own)
                }
                // Los modelos cortan los renglones a propósito: se respeta.
                Some(Block::Text(0, all)) if open => {
                    push(all, "\n", Face::Plain);
                    all.extend(own)
                }
                _ => doc.blocks.push(Block::Text(0, own)),
            }
            open = true
        }
    }
    if let Some((_, lang, body)) = code {
        doc.blocks.push(Block::Code(lang, body.trim_end().into()))
    }
    if let Some((_, body)) = sum {
        doc.blocks.push(Block::Sum(math::flat(&body)))
    }
    doc
}
/// Para leerlo o anotarlo sin marcas.
pub fn words(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub x: f32,
    pub text: String,
    pub face: Face,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Desde arriba del texto entero.
    pub y: i32,
    pub tall: i32,
    pub size: i32,
    pub quote: bool,
    pub pieces: Vec<Piece>,
}
/// Todo acomodado en un ancho.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub rows: Vec<Row>,
    pub codes: Vec<Pane>,
    pub lines: Vec<i32>,
    pub grids: Vec<Grid>,
    pub links: Vec<String>,
    pub tall: i32,
}
/// Un cuadro de código: desde dónde, cuánto, en qué lenguaje y lo que dice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pane {
    pub y: i32,
    pub tall: i32,
    pub lang: String,
    pub text: String,
}
impl Pane {
    /// La página que es, entera, si es algo que se puede abrir.
    pub fn page(&self) -> Option<std::borrow::Cow<'_, str>> {
        use std::borrow::Cow;
        let start: String = self.text.trim_start().chars().take(14).collect();
        let start = start.to_ascii_lowercase();
        if self.lang.eq_ignore_ascii_case("svg") || start.starts_with("<svg") {
            return Some(Cow::Owned(format!(
                "<!doctype html><meta charset=\"utf-8\"><style>body{{margin:0;height:100vh;display:grid;place-items:center}}svg{{max-width:96vw;max-height:96vh}}</style>{}",
                self.text
            )));
        }
        // Un pedazo para copiar en otra página también dice «html»: tiene que poder andar sola.
        let whole = ["<!doctype html", "<html"]
            .iter()
            .any(|s| start.starts_with(s));
        let html = self.lang.eq_ignore_ascii_case("html")
            || self.lang.is_empty() && start.starts_with('<');
        let works = ["<body", "<canvas", "<script", "<style"]
            .iter()
            .any(|tag| self.text.contains(tag));
        (whole || html && works).then_some(Cow::Borrowed(&self.text))
    }
}
/// El dibujo de una tabla: su lugar, hasta dónde llegan los nombres y las rayas entre filas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    pub y: i32,
    pub tall: i32,
    pub wide: i32,
    pub head: i32,
    pub lines: Vec<i32>,
}
/// Lugar del nombre y el botón de copiar, arriba de un cuadro de código.
pub const CODE_HEAD: i32 = 36;
const CODE_PAD: i32 = 12;
type Measure<'a> = &'a mut dyn FnMut(&str, Face, i32) -> f32;

/// El tamaño de letra de siempre.
pub const SIZE: i32 = 14;
pub fn lay(doc: &Doc, wide: i32, measure: Measure) -> Laid {
    lay_in(doc, wide, SIZE, measure)
}
/// Con otro tamaño para el texto: lo demás lo acompaña.
pub fn lay_in(doc: &Doc, wide: i32, size: i32, measure: Measure) -> Laid {
    // Renglones con aire: una vez y media la letra.
    let base = (size, size * 3 / 2);
    let more = size - SIZE;
    let mut out = Laid {
        links: doc.links.clone(),
        ..Default::default()
    };
    let mut y = 0;
    let mut before: Option<&Block> = None;
    for b in &doc.blocks {
        let item = |b: &Block| matches!(b, Block::Item(..));
        let quote = |b: &Block| matches!(b, Block::Quote(_));
        y += match before {
            None => 0,
            Some(a) if item(a) && item(b) => 3,
            Some(a) if quote(a) && quote(b) => 0,
            _ if matches!(b, Block::Text(1.., _)) => 14 + more,
            Some(Block::Text(1.., _)) => 5,
            _ => 9 + more,
        };
        before = Some(b);
        match b {
            Block::Text(level, spans) => {
                let (size, tall, bold) = match level {
                    0 => (base.0, base.1, false),
                    1 => (size + 4, size + 11, true),
                    2 => (size + 2, size + 9, true),
                    _ => (base.0, base.1, true),
                };
                flow(
                    &mut out,
                    spans,
                    [0, wide],
                    &mut y,
                    (size, tall),
                    bold,
                    measure,
                )
            }
            Block::Item(depth, mark, spans) => {
                let left = *depth as i32 * 16;
                let own = match mark.as_str() {
                    // Las casillas se dibujan, no se escriben.
                    OPEN | DONE => size + 9,
                    _ if mark.ends_with('.') => measure(mark, Face::Plain, size).ceil() as i32 + 8,
                    _ => 16,
                }
                .max(16);
                let first = out.rows.len();
                flow(
                    &mut out,
                    spans,
                    [left + own, wide],
                    &mut y,
                    base,
                    false,
                    measure,
                );
                if out.rows.len() == first {
                    out.rows.push(Row {
                        y,
                        tall: base.1,
                        size,
                        quote: false,
                        pieces: vec![],
                    });
                    y += base.1
                }
                out.rows[first].pieces.insert(
                    0,
                    Piece {
                        x: left as f32 + 2.,
                        text: mark.clone(),
                        face: Face::Plain,
                    },
                )
            }
            Block::Quote(spans) => {
                let first = out.rows.len();
                flow(&mut out, spans, [14, wide], &mut y, base, false, measure);
                for r in &mut out.rows[first..] {
                    r.quote = true
                }
            }
            Block::Code(lang, text) => {
                let top = y;
                y += CODE_HEAD;
                let most = (wide - CODE_PAD) as f32;
                let small = size - 1;
                let tall = small * 18 / 13;
                let (mut row, mut x) = (vec![], CODE_PAD as f32);
                let mut close = |row: &mut Vec<Piece>, x: &mut f32| {
                    out.rows.push(Row {
                        y,
                        tall,
                        size: small,
                        quote: false,
                        pieces: std::mem::take(row),
                    });
                    y += tall;
                    *x = CODE_PAD as f32
                };
                // El código no se corta por palabras: importa dónde empieza cada renglón.
                for (part, face) in ink::paint(lang, text) {
                    for (i, line) in text[part].split('\n').enumerate() {
                        if i > 0 {
                            close(&mut row, &mut x)
                        }
                        let mut rest = line;
                        while !rest.is_empty() {
                            let room = most - x;
                            let fit = fitting(rest, room, &mut |s| measure(s, face, small));
                            let own = measure(&rest[..fit], face, small);
                            // Una letra que ya no entra baja, salvo que el renglón esté vacío.
                            if own > room && !row.is_empty() {
                                close(&mut row, &mut x);
                                continue;
                            }
                            row.push(Piece {
                                x,
                                text: rest[..fit].into(),
                                face,
                            });
                            x += own;
                            rest = &rest[fit..];
                            if !rest.is_empty() {
                                close(&mut row, &mut x)
                            }
                        }
                    }
                }
                close(&mut row, &mut x);
                y += CODE_PAD;
                out.codes.push(Pane {
                    y: top,
                    tall: y - top,
                    lang: lang.clone(),
                    text: text.clone(),
                })
            }
            Block::Sum(text) => {
                // Al medio, un poco más grande y con aire.
                let (size, tall) = (size + 2, size + 11);
                y += 4;
                for line in text.lines() {
                    let span = Span {
                        text: line.into(),
                        face: Face::Italic,
                    };
                    let own = measure(line, Face::Italic, size).ceil() as i32;
                    let left = ((wide - own) / 2).max(0);
                    flow(
                        &mut out,
                        &[span],
                        [left, wide],
                        &mut y,
                        (size, tall),
                        false,
                        measure,
                    )
                }
                y += 4
            }
            Block::Table(table) => grid(&mut out, table, wide, &mut y, base, measure),
            Block::Line => {
                out.lines.push(y + 4);
                y += 9
            }
        }
    }
    out.tall = y;
    out
}
/// Aire a cada lado de una celda.
const CELL: i32 = 10;
/// Las columnas se reparten el ancho según lo que dicen. Si ni así entran, cada fila se cuenta como
/// una lista con el nombre de cada columna adelante.
fn grid(out: &mut Laid, table: &Table, wide: i32, y: &mut i32, base: (i32, i32), measure: Measure) {
    let size = base.0 - 1;
    let line = (size, size * 3 / 2);
    let cols = table.right.len().min(COLUMNS);
    let bold = |f: Face, head: bool| {
        if head && f == Face::Plain {
            Face::Bold
        } else {
            f
        }
    };
    let mut least = vec![0f32; cols];
    let mut most = vec![0f32; cols];
    for (i, row) in table.rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate().take(cols) {
            let mut own = 0.;
            for s in cell {
                let face = bold(s.face, i == 0);
                own += measure(&s.text, face, size);
                for w in s.text.split(' ') {
                    least[c] = least[c].max(measure(w, face, size).min(150.))
                }
            }
            // El fondo del código en línea ocupa un poco más.
            most[c] = most[c].max(own + 2. * CHIP)
        }
    }
    let pad = (2 * CELL) as f32;
    let room = wide as f32 - pad * cols as f32;
    let (need, want): (f32, f32) = (least.iter().sum(), most.iter().sum());
    if need > room {
        for row in &table.rows[1..] {
            for (c, cell) in row.iter().enumerate().take(cols) {
                let name = &table.rows[0][c];
                if words(cell).is_empty() {
                    continue;
                }
                let mut all = vec![];
                if c > 0 && !words(name).is_empty() {
                    push(&mut all, &format!("{}: ", words(name)), Face::Bold)
                }
                all.extend(cell.iter().cloned());
                let left = if c == 0 { 0 } else { 14 };
                flow(out, &all, [left, wide], y, base, c == 0, measure)
            }
            *y += 8
        }
        return;
    }
    let widths: Vec<i32> = (0..cols)
        .map(|c| {
            let own = if want <= room {
                most[c]
            } else {
                // A cada una lo que no puede dejar de tener, y el resto según lo que le falta.
                let lack = (want - need).max(1.);
                least[c] + (room - need) * (most[c] - least[c]).max(0.) / lack
            };
            own.ceil() as i32 + 2 * CELL
        })
        .collect();
    let mut own = Grid {
        y: *y,
        wide: widths.iter().sum::<i32>().min(wide),
        ..Default::default()
    };
    for (i, row) in table.rows.iter().enumerate() {
        *y += 7;
        let top = *y;
        let mut all: Vec<Row> = vec![];
        let mut left = 0;
        for (c, cell) in row.iter().enumerate().take(cols) {
            let mut one = Laid::default();
            let mut down = 0;
            let edges = [left + CELL, left + widths[c] - CELL];
            flow(&mut one, cell, edges, &mut down, line, i == 0, measure);
            for (n, mut r) in one.rows.into_iter().enumerate() {
                if table.right[c] {
                    let end = r.pieces.last();
                    let end = end.map_or(0., |p| p.x + measure(p.text.trim_end(), p.face, size));
                    let by = (edges[1] as f32 - end).max(0.);
                    r.pieces.iter_mut().for_each(|p| p.x += by)
                }
                // Lo de todas las columnas a una misma altura es un solo renglón.
                match all.get_mut(n) {
                    Some(own) => own.pieces.append(&mut r.pieces),
                    None => all.push(Row {
                        y: top + n as i32 * line.1,
                        ..r
                    }),
                }
            }
            left += widths[c]
        }
        *y = top + (all.len().max(1) as i32) * line.1 + 7;
        out.rows.append(&mut all);
        if i == 0 {
            own.head = *y - own.y
        } else if i + 1 < table.rows.len() {
            own.lines.push(*y)
        }
    }
    own.tall = *y - own.y;
    out.grids.push(own)
}
/// Cuántas letras entran en un ancho: al menos una.
fn fitting(text: &str, wide: f32, measure: &mut dyn FnMut(&str) -> f32) -> usize {
    // Un renglón enorme no se mide entero en cada vuelta: se sabe que no entra.
    if text.len() < 2000 && measure(text) <= wide {
        return text.len();
    }
    let (mut used, mut end) = (0., 0);
    for (i, c) in text.char_indices() {
        let next = i + c.len_utf8();
        used += measure(&text[i..next]);
        if used > wide && end > 0 {
            break;
        }
        end = next
    }
    end
}
/// Aire entre el código en línea y lo que tiene al lado.
const CHIP: f32 = 3.;
/// Acomoda palabras de varios estilos entre dos bordes.
fn flow(
    out: &mut Laid,
    spans: &[Span],
    [left, right]: [i32; 2],
    y: &mut i32,
    (size, tall): (i32, i32),
    bold: bool,
    measure: Measure,
) {
    let face = |f: Face| {
        if bold && f == Face::Plain {
            Face::Bold
        } else {
            f
        }
    };
    // Partes pegadas, aunque cambien de estilo, son una sola palabra.
    let mut words: Vec<Vec<(String, Face)>> = vec![vec![]];
    for s in spans {
        for part in s.text.split_inclusive([' ', '\n']) {
            let end = part.ends_with([' ', '\n']);
            if let Some(w) = words.last_mut() {
                w.push((part.into(), face(s.face)))
            }
            if end {
                words.push(vec![])
            }
        }
    }
    let most = (right - left).max(20) as f32;
    let (mut row, mut x) = (vec![], 0.);
    let mut close = |row: &mut Vec<Piece>, x: &mut f32| {
        out.rows.push(Row {
            y: *y,
            tall,
            size,
            quote: false,
            pieces: std::mem::take(row),
        });
        *y += tall;
        *x = 0.
    };
    for word in words.iter().filter(|w| !w.is_empty()) {
        // El fondo del código en línea sobresale un poco de cada lado.
        let chip = word.iter().any(|w| w.1 == Face::Code);
        let room = most - 2. * CHIP * chip as usize as f32;
        let bare: f32 = word
            .iter()
            .map(|(t, f)| measure(t.trim_end_matches([' ', '\n']), *f, size))
            .sum();
        if x > 0. && x + bare > room {
            close(&mut row, &mut x)
        }
        for (text, f) in word {
            let mut rest = text.trim_end_matches('\n');
            while !rest.is_empty() {
                let own = rest.trim_end_matches(' ');
                let fit = if x + measure(own, *f, size) <= room {
                    rest.len()
                } else if x > 0. && bare <= room {
                    0
                } else {
                    let n = fitting(own, room - x, &mut |s| measure(s, *f, size));
                    // Al final de un renglón empezado, una letra que no entra baja entera.
                    let over = x > 0. && measure(&own[..n], *f, size) > room - x;
                    n * !over as usize
                };
                if fit == 0 {
                    close(&mut row, &mut x);
                    continue;
                }
                let part = &rest[..fit];
                let wide = measure(part, *f, size);
                let code = *f == Face::Code;
                match row.last_mut() {
                    Some(Piece { text, face, .. }) if code && *face == *f => text.push_str(part),
                    // Cada palabra en su lugar: medir de a una y dibujar todo junto no da lo mismo,
                    // y la diferencia se junta al cambiar de estilo.
                    last => {
                        if last.is_some_and(|p| (p.face == Face::Code) != code) {
                            x += CHIP
                        }
                        row.push(Piece {
                            x: left as f32 + x,
                            text: part.into(),
                            face: *f,
                        })
                    }
                }
                x += wide;
                rest = &rest[fit..];
                if !rest.is_empty() {
                    close(&mut row, &mut x)
                }
            }
            if text.ends_with('\n') {
                close(&mut row, &mut x)
            }
        }
    }
    if !row.is_empty() {
        close(&mut row, &mut x)
    }
}
#[cfg(test)]
mod test {
    use super::*;
    fn span(text: &str, face: Face) -> Span {
        Span {
            text: text.into(),
            face,
        }
    }
    fn one(line: &str) -> Vec<Span> {
        spans(line, &mut vec![])
    }
    #[test]
    fn marks_inside_a_line() {
        assert_eq!(
            one("Usá **`cargo`** y `a * b`, *sí*."),
            [
                span("Usá ", Face::Plain),
                span("cargo", Face::Bold),
                span(" y ", Face::Plain),
                span("a * b", Face::Code),
                span(", ", Face::Plain),
                span("sí", Face::Italic),
                span(".", Face::Plain),
            ]
        );
        // Lo que no es una marca queda igual, y una sin cerrar también: la respuesta va llegando.
        for same in [
            "2 * 3 * 4",
            "un_nombre_largo",
            "**a medio",
            "[sin](",
            "``",
            "a ** b",
        ] {
            assert_eq!(words(&one(same)), same);
            assert!(one(same).iter().all(|s| s.face == Face::Plain), "{same}")
        }
        assert_eq!(words(&one(r"\*no\*")), "*no*");
    }
    #[test]
    fn links_say_where_they_go() {
        let doc = read("Mirá [tu banco](https://malo.example/x) y https://rust-lang.org/es. [no](http://a.com) [js](javascript:alert(1))");
        assert_eq!(
            doc.links,
            ["https://malo.example/x", "https://rust-lang.org/es"]
        );
        let Block::Text(0, all) = &doc.blocks[0] else {
            panic!()
        };
        let text = words(all);
        assert!(text.contains("tu banco (malo.example)"), "{text}");
        assert!(text.contains("no (http://a.com)"), "{text}");
        assert_eq!(site("https://www.a.com/b").as_deref(), Some("a.com"));
        assert_eq!(site("https://аpple.com").as_deref(), Some("аpple.com (!)"));
        assert_eq!((site("http://a.com"), site("file:///c:/x")), (None, None));
    }
    #[test]
    fn blocks() {
        let doc = read("# Título\nUno\ndos\n\ntres\n- a\n  sigue\n  - b\n1. c\n\n---\n> cita\n```rust\nfn x() {\n    1\n}\n```\nfin\n```\nabierto");
        let kinds: Vec<_> = doc
            .blocks
            .iter()
            .map(|b| match b {
                Block::Text(n, s) => format!("t{n}:{}", words(s)),
                Block::Item(d, m, s) => format!("{d}{m}{}", words(s)),
                Block::Quote(s) => format!(">{}", words(s)),
                Block::Code(l, s) => format!("`{l}|{s}"),
                Block::Sum(s) => format!("={s}"),
                Block::Table(t) => {
                    let row = |r: &Vec<Vec<Span>>| {
                        r.iter().map(|c| words(c)).collect::<Vec<_>>().join("/")
                    };
                    t.rows.iter().map(row).collect::<Vec<_>>().join("//")
                }
                Block::Line => "-".into(),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "t1:Título",
                "t0:Uno\ndos",
                "t0:tres",
                "0•a sigue",
                "1•b",
                "01.c",
                "-",
                ">cita",
                "`rust|fn x() {\n    1\n}",
                "t0:fin",
                "`|abierto"
            ]
        );
    }
    #[test]
    fn rows_fit() {
        let mut ten = |s: &str, _: Face, _: i32| s.chars().count() as f32 * 10.;
        let doc =
            read("uno dos **tres**cuatro\n\n- esternocleidomastoideo\n\n```\n1234567890abc\n```");
        let laid = lay(&doc, 100, &mut ten);
        for r in &laid.rows {
            for p in &r.pieces {
                let end = p.x + p.text.trim_end().chars().count() as f32 * 10.;
                assert!(end <= 100.5, "{p:?}")
            }
        }
        let text: Vec<String> = laid
            .rows
            .iter()
            .map(|r| r.pieces.iter().map(|p| p.text.as_str()).collect())
            .collect();
        // «trescuatro» no se separa aunque cambie de estilo.
        assert_eq!(&text[..2], ["uno dos ", "trescuatro"]);
        assert!(text[2].starts_with('•'));
        assert_eq!(laid.codes.len(), 1);
        let code = &laid.codes[0];
        assert_eq!(code.y + code.tall, laid.tall);
        assert_eq!(lay(&read(""), 100, &mut ten).tall, 0);
        // Cualquier corte de un texto se puede dibujar.
        let long = "**a** `b` [c](https://d.e) é🙂 \n- x\n\n|a|b|\n|--|:-:|\n|`c|d`|$$\\frac{1}{ñ}$$|\n\n$$\nx^2\n$$\n\\[y_1\\]\n```rs\nlet y = \"é\"; // z";
        for (i, _) in long.char_indices() {
            lay(&read(&long[..i]), 30, &mut ten);
            lay_in(&read(&long[..i]), 300, 17, &mut ten);
        }
    }
    #[test]
    fn tables_keep_their_columns() {
        let mut ten = |s: &str, _: Face, _: i32| s.chars().count() as f32 * 10.;
        let text = "Precios:\n| Qué | Cuánto |\n|:--|--:|\n| Pan | 1 |\n| `a|b` \\| c | 2500 |\n| Solo |\nFin | de todo";
        let doc = read(text);
        let Block::Table(t) = &doc.blocks[1] else {
            panic!("{doc:?}")
        };
        assert_eq!(t.right, [false, true]);
        let rows: Vec<Vec<String>> = (t.rows.iter())
            .map(|r| r.iter().map(|c| words(c)).collect())
            .collect();
        // Una barra dentro de un código no corta la celda, y a una fila corta no le falta nada.
        assert_eq!(rows[2], ["a|b | c", "2500"]);
        assert_eq!(rows[3], ["Solo", ""]);
        // Un renglón con una barra suelta sigue siendo de la tabla: así lo entiende todo el mundo.
        assert_eq!(rows.len(), 5);
        let laid = lay(&doc, 400, &mut ten);
        let grid = &laid.grids[0];
        assert!(grid.wide <= 400 && grid.y + grid.tall == laid.tall);
        // Los números terminan todos a la misma altura.
        let ends: Vec<f32> = (laid.rows.iter())
            .filter(|r| r.y > grid.y + grid.head)
            .filter_map(|r| r.pieces.iter().rfind(|p| p.x > 100.))
            .map(|p| p.x + p.text.trim_end().chars().count() as f32 * 10.)
            .collect();
        assert!(
            ends.len() >= 2 && ends.windows(2).all(|e| e[0] == e[1]),
            "{ends:?}"
        );
        // Donde no entra, cada fila se cuenta como una lista.
        let slim = lay(&doc, 90, &mut ten);
        assert!(slim.grids.is_empty());
        let all: String = (slim.rows.iter())
            .flat_map(|r| &r.pieces)
            .map(|p| p.text.as_str())
            .collect();
        assert!(all.contains("Cuánto: 2500"), "{all}");
        // Dos renglones con barras no son una tabla.
        assert!(matches!(read("a | b\nc | d").blocks[0], Block::Text(0, _)));
    }
    #[test]
    fn formulas_are_read() {
        let doc =
            read("Sale $E = mc^2$ y cuesta $5 o $10.\n\n$$\n\\sqrt{x}\n$$\n\\[a \\leq b\\]\nfin");
        let Block::Text(0, all) = &doc.blocks[0] else {
            panic!()
        };
        assert_eq!(words(all), "Sale E = mc² y cuesta $5 o $10.");
        assert!(
            matches!(&doc.blocks[1], Block::Sum(s) if s.contains('√')),
            "{doc:?}"
        );
        assert_eq!(doc.blocks[2], Block::Sum("a ≤ b".into()));
    }
    #[test]
    fn what_can_be_opened() {
        let page = |lang: &str, text: &str| {
            let (lang, text) = (lang.to_owned(), text.to_owned());
            let own = Pane {
                lang,
                text,
                ..Default::default()
            };
            own.page().map(|p| p.into_owned())
        };
        let whole = "\n<!DOCTYPE html><title>Hola</title>";
        assert_eq!(page("html", whole).as_deref(), Some(whole));
        assert!(page("", whole).is_some() && page("HTML", "<canvas></canvas>").is_some());
        // Un pedazo suelto, u otro lenguaje que lo nombra, solo se copia.
        assert!(page("html", "<li>uno</li>").is_none());
        assert!(page("js", "const s = '<canvas>'").is_none() && page("", "ls <body").is_none());
        let drawing = page("svg", "<svg viewBox=\"0 0 9 9\"></svg>").unwrap();
        assert!(drawing.starts_with("<!doctype html>") && drawing.ends_with("</svg>"));
    }
}
