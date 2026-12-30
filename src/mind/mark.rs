//! El poco Markdown que escriben los modelos: títulos, listas, negrita, código y enlaces. Lo que no
//! se reconoce queda como está. Primero se separa en bloques y después se acomoda en renglones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Face {
    #[default]
    Plain,
    Bold,
    Italic,
    Code,
    Link,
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
    Code(String),
    Line,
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
        let found = match c {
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
                return Some(("☐".into(), rest));
            }
            if let Some(rest) = done("[x]").or(done("[X]")) {
                return Some(("☑".into(), rest));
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
pub fn read(text: &str) -> Doc {
    let mut doc = Doc::default();
    let mut code: Option<(usize, String)> = None;
    // Un renglón seguido de otro es el mismo párrafo solo si no hay nada en el medio.
    let mut open = false;
    for raw in text.lines() {
        let line = raw.trim_start();
        let fence = line.starts_with("```") || line.starts_with("~~~");
        if let Some((indent, body)) = &mut code {
            if fence {
                let done = std::mem::take(body);
                doc.blocks.push(Block::Code(done.trim_end().into()));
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
            code = Some((raw.len() - line.len(), String::new()));
            open = false;
            continue;
        }
        let line = line.trim_end();
        if line.is_empty() {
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
    if let Some((_, body)) = code {
        doc.blocks.push(Block::Code(body.trim_end().into()))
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
    /// Un cuadro de código: desde dónde, cuánto y lo que dice.
    pub codes: Vec<(i32, i32, String)>,
    pub lines: Vec<i32>,
    pub links: Vec<String>,
    pub tall: i32,
}
/// Lugar del nombre y el botón de copiar, arriba de un cuadro de código.
pub const CODE_HEAD: i32 = 36;
const CODE_PAD: i32 = 12;
type Measure<'a> = &'a mut dyn FnMut(&str, Face, i32) -> f32;

pub fn lay(doc: &Doc, wide: i32, measure: Measure) -> Laid {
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
            _ if matches!(b, Block::Text(1.., _)) => 14,
            Some(Block::Text(1.., _)) => 5,
            _ => 9,
        };
        before = Some(b);
        match b {
            Block::Text(level, spans) => {
                let (size, tall, bold) = match level {
                    0 => (14, 21, false),
                    1 => (18, 25, true),
                    2 => (16, 23, true),
                    _ => (14, 21, true),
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
                let own = if mark.ends_with('.') {
                    measure(mark, Face::Plain, 14).ceil() as i32 + 8
                } else {
                    16
                }
                .max(16);
                let first = out.rows.len();
                flow(
                    &mut out,
                    spans,
                    [left + own, wide],
                    &mut y,
                    (14, 21),
                    false,
                    measure,
                );
                if out.rows.len() == first {
                    out.rows.push(Row {
                        y,
                        tall: 21,
                        size: 14,
                        quote: false,
                        pieces: vec![],
                    });
                    y += 21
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
                flow(
                    &mut out,
                    spans,
                    [14, wide],
                    &mut y,
                    (14, 21),
                    false,
                    measure,
                );
                for r in &mut out.rows[first..] {
                    r.quote = true
                }
            }
            Block::Code(text) => {
                let top = y;
                y += CODE_HEAD;
                let wide = (wide - 2 * CODE_PAD) as f32;
                for line in text.split('\n') {
                    // El código no se corta por palabras: importa dónde empieza cada renglón.
                    let mut rest = line;
                    loop {
                        let fit = fitting(rest, wide, &mut |s| measure(s, Face::Code, 13));
                        out.rows.push(Row {
                            y,
                            tall: 18,
                            size: 13,
                            quote: false,
                            pieces: vec![Piece {
                                x: CODE_PAD as f32,
                                text: rest[..fit].into(),
                                face: Face::Code,
                            }],
                        });
                        y += 18;
                        rest = &rest[fit..];
                        if rest.is_empty() {
                            break;
                        }
                    }
                }
                y += CODE_PAD;
                out.codes.push((top, y - top, text.clone()))
            }
            Block::Line => {
                out.lines.push(y + 4);
                y += 9
            }
        }
    }
    out.tall = y;
    out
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
                Block::Code(s) => format!("`{s}"),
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
                "`fn x() {\n    1\n}",
                "t0:fin",
                "`abierto"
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
        let (top, tall, _) = laid.codes[0];
        assert_eq!(top + tall, laid.tall);
        assert_eq!(lay(&read(""), 100, &mut ten).tall, 0);
        // Cualquier corte de un texto se puede dibujar.
        let long = "**a** `b` [c](https://d.e) é🙂 \n- x\n```\ny";
        for (i, _) in long.char_indices() {
            lay(&read(&long[..i]), 30, &mut ten);
        }
    }
}
