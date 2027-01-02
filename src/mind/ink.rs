//! De qué clase es cada parte de un código, para darle color. No entiende el lenguaje: reconoce
//! comentarios, textos, números y las palabras que casi todos comparten.
use super::mark::Face;
use std::ops::Range;

/// Lo que cambia de un lenguaje a otro.
struct Way {
    /// Con qué empieza un comentario hasta el final del renglón.
    notes: &'static [&'static str],
    /// Y uno que puede seguir en otros.
    blocks: &'static [(&'static str, &'static str)],
    quotes: &'static str,
    words: &'static str,
    /// Mayúsculas y minúsculas dan lo mismo.
    loose: bool,
}
const C: (&str, &str) = ("/*", "*/");
const COMMON: &str = "as async await break case catch class const continue default defer delete do else enum export extends extern false final finally for foreach from func function if implements import in instanceof interface is let module namespace new nil null of override package private protected public readonly return sealed self static struct super switch this throw throws true try type typeof undefined union unless until using var virtual void volatile while with yield auto bool boolean byte char double float int long object short signed string unsigned";
const RUST: &str = "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while bool char f32 f64 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize Option Result Some None Ok Err Vec String Box";
const PYTHON: &str = "and as assert async await break case class continue def del elif else except False finally for from global if import in is lambda match None nonlocal not or pass raise return True try while with yield self int str float bool list dict set tuple print len range";
const SHELL: &str = "case do done elif else esac exit export fi for function if in local return select set shift source then trap unset until while echo cd sudo";
const POWER: &str = "begin break catch class continue data do dynamicparam else elseif end exit filter finally for foreach from function if in param process return switch throw trap try until using while -eq -ne -gt -ge -lt -le -like -match -and -or -not";
const SQL: &str = "add all alter and as asc between by case check column constraint create database default delete desc distinct drop else end exists foreign from full group having in index inner insert into is join key left like limit not null on or order outer primary references right select set table then union unique update values view when where with int integer varchar text date boolean";
const DATA: &str = "true false null yes no on off";
const SHEET: &str =
    "import media keyframes supports font-face important from to auto none inherit initial unset";

fn way(lang: &str) -> Option<Way> {
    let own = |notes, blocks, quotes, words| Way {
        notes,
        blocks,
        quotes,
        words,
        loose: false,
    };
    Some(match lang {
        "rust" | "rs" => own(&["//"], &[C], "\"'", RUST),
        "python" | "py" | "python3" => own(
            &["#"],
            &[("\"\"\"", "\"\"\""), ("'''", "'''")],
            "\"'",
            PYTHON,
        ),
        "bash" | "sh" | "shell" | "zsh" | "console" | "dockerfile" | "makefile" | "make" => {
            own(&["#"], &[], "\"'", SHELL)
        }
        "powershell" | "ps1" | "pwsh" => Way {
            loose: true,
            ..own(&["#"], &[("<#", "#>")], "\"'", POWER)
        },
        "sql" | "sqlite" | "postgresql" | "mysql" => Way {
            loose: true,
            ..own(&["--"], &[C], "'\"", SQL)
        },
        "json" | "jsonc" | "json5" => own(&["//"], &[C], "\"", DATA),
        "yaml" | "yml" | "toml" | "ini" | "conf" | "env" => own(&["#", ";"], &[], "\"'", DATA),
        "html" | "xml" | "svg" | "vue" | "xaml" => own(&[], &[("<!--", "-->")], "\"'", ""),
        "css" | "scss" | "less" => own(&[], &[C], "\"'", SHEET),
        "ruby" | "rb" | "perl" | "r" | "elixir" => own(&["#"], &[], "\"'", PYTHON),
        "lua" | "haskell" | "hs" => own(&["--"], &[], "\"'", COMMON),
        "text" | "txt" | "plain" | "plaintext" | "markdown" | "md" | "diff" | "log" => return None,
        // Casi todo lo demás se parece a C. Sin nombre, se prueba igual.
        _ => own(&["//"], &[C], "\"'`", COMMON),
    })
}
/// Cómo se muestra el nombre del lenguaje. Nada: no lo dijo.
pub fn title(lang: &str) -> Option<String> {
    Some(
        match lang {
            "" => return None,
            "js" | "javascript" | "mjs" => "JavaScript",
            "ts" | "typescript" => "TypeScript",
            "jsx" | "tsx" => "React",
            "py" | "python" | "python3" => "Python",
            "rs" | "rust" => "Rust",
            "cs" | "csharp" | "c#" => "C#",
            "cpp" | "c++" | "cc" => "C++",
            "c" => "C",
            "go" | "golang" => "Go",
            "sh" | "shell" | "console" => "Shell",
            "bash" => "Bash",
            "ps1" | "powershell" | "pwsh" => "PowerShell",
            "html" => "HTML",
            "css" => "CSS",
            "json" => "JSON",
            "yaml" | "yml" => "YAML",
            "toml" => "TOML",
            "xml" => "XML",
            "svg" => "SVG",
            "sql" => "SQL",
            "php" => "PHP",
            "text" | "txt" | "plaintext" | "plain" => return None,
            other => {
                let mut c = other.chars();
                let first = c.next()?;
                return Some(first.to_uppercase().chain(c).take(24).collect());
            }
        }
        .into(),
    )
}
/// Las partes de un código, en orden y sin huecos.
pub fn paint(lang: &str, text: &str) -> Vec<(Range<usize>, Face)> {
    let Some(way) = way(lang) else {
        return vec![(0..text.len(), Face::Code)];
    };
    let tags = matches!(lang, "html" | "xml" | "svg" | "vue" | "xaml");
    let pairs = matches!(
        lang,
        "json"
            | "jsonc"
            | "json5"
            | "yaml"
            | "yml"
            | "toml"
            | "ini"
            | "conf"
            | "env"
            | "css"
            | "scss"
            | "less"
    );
    let words: Vec<&str> = way.words.split(' ').collect();
    let mut out: Vec<(Range<usize>, Face)> = vec![];
    let mut add = |r: Range<usize>, f: Face| match out.last_mut() {
        _ if r.is_empty() => {}
        Some(l) if l.1 == f => l.0.end = r.end,
        _ => out.push((r, f)),
    };
    let mut i = 0;
    // Dentro de una etiqueta de HTML.
    let mut tag = false;
    while i < text.len() {
        let rest = &text[i..];
        let c = rest.chars().next().unwrap_or(' ');
        let line = rest.find('\n').unwrap_or(rest.len());
        let before = text[..i].chars().next_back();
        if let Some((open, shut)) = way.blocks.iter().find(|b| rest.starts_with(b.0)) {
            let end = rest[open.len()..].find(shut);
            let end = end.map_or(rest.len(), |e| open.len() + e + shut.len());
            let face = if open.starts_with(['"', '\'']) {
                Face::Said
            } else {
                Face::Aside
            };
            add(i..i + end, face);
            i += end;
            continue;
        }
        // «#fff» y «http://» no son comentarios: antes tiene que haber aire.
        let free = before.is_none_or(|b| b.is_whitespace() || ";{})(,".contains(b));
        if free && way.notes.iter().any(|n| rest.starts_with(n)) {
            add(i..i + line, Face::Aside);
            i += line;
            continue;
        }
        if way.quotes.contains(c) && !(tags && !tag) {
            if let Some(end) = closes(rest, c, lang) {
                // En JSON, lo que está antes de los dos puntos es un nombre.
                let key = pairs && rest[end..].trim_start().starts_with(':');
                add(i..i + end, if key { Face::Name } else { Face::Said });
                i += end;
                continue;
            }
        }
        if tags && c == '<' {
            let end = rest[1..]
                .find(|c: char| !(c.is_alphanumeric() || "/!-:?".contains(c)))
                .map_or(rest.len(), |e| e + 1);
            add(i..i + end, Face::Key);
            tag = true;
            i += end;
            continue;
        }
        if tags && tag && c == '>' {
            add(i..i + 1, Face::Key);
            tag = false;
            i += 1;
            continue;
        }
        let word =
            |c: char| c.is_alphanumeric() || c == '_' || c == '-' && (way.loose || pairs || tags);
        if c.is_ascii_digit() && !before.is_some_and(|b| b.is_alphanumeric() || b == '_') {
            let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || "._".contains(c)));
            let end = end.unwrap_or(rest.len());
            add(i..i + end, Face::Digit);
            i += end;
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '-' && way.loose {
            let end = rest.find(|c: char| !word(c)).unwrap_or(rest.len()).max(1);
            let own = &rest[..end];
            let after = rest[end..].trim_start_matches(' ');
            let known = if way.loose {
                words.iter().any(|w| w.eq_ignore_ascii_case(own))
            } else {
                words.contains(&own)
            };
            // Una orden de PowerShell es un verbo, un guion y un nombre.
            let order = matches!(lang, "powershell" | "ps1" | "pwsh")
                && own.split_once('-').is_some_and(|(a, b)| {
                    !a.is_empty() && b.starts_with(|c: char| c.is_ascii_uppercase())
                });
            let face = if tags {
                if tag {
                    Face::Name
                } else {
                    Face::Code
                }
            } else if pairs && (after.starts_with(':') || after.starts_with('=')) {
                Face::Name
            } else if known {
                Face::Key
            } else if order || after.starts_with('(') && lang != "sql" {
                Face::Name
            } else {
                Face::Code
            };
            add(i..i + end, face);
            i += end;
            continue;
        }
        add(i..i + c.len_utf8(), Face::Code);
        i += c.len_utf8()
    }
    out
}
/// Dónde termina un texto entre comillas. Nada: esa comilla es otra cosa.
fn closes(rest: &str, quote: char, lang: &str) -> Option<usize> {
    let mut skip = false;
    for (n, (i, c)) in rest.char_indices().enumerate().skip(1) {
        if skip {
            skip = false;
            continue;
        }
        match c {
            '\\' => skip = true,
            // Solo las invertidas siguen en otro renglón.
            '\n' if quote != '`' => return None,
            // En Rust, «'a» es un nombre y no un texto.
            _ if quote == '\'' && n > 3 && matches!(lang, "rust" | "rs") => return None,
            c if c == quote => return Some(i + 1),
            _ => {}
        }
    }
    None
}
#[cfg(test)]
mod test {
    use super::*;
    fn has(lang: &str, text: &str, want: &[(&str, Face)]) {
        let all = paint(lang, text);
        // Juntas dicen lo mismo que el original.
        let whole: String = all.iter().map(|p| &text[p.0.clone()]).collect();
        assert_eq!(whole, text);
        for (part, face) in want {
            let found = all
                .iter()
                .any(|p| text[p.0.clone()].trim() == *part && p.1 == *face);
            let seen: Vec<_> = all.iter().map(|p| (&text[p.0.clone()], p.1)).collect();
            assert!(found, "{lang}: «{part}» {face:?} en {seen:?}")
        }
    }
    #[test]
    fn each_part_has_its_kind() {
        use Face::*;
        has(
            "rust",
            "fn main() { let x: &'a str = \"hola\"; // fin\n}",
            &[
                ("fn", Key),
                ("main", Name),
                ("let", Key),
                ("\"hola\"", Said),
                ("// fin", Aside),
            ],
        );
        has(
            "python",
            "def f(n):\n    \"\"\"Doc\"\"\"\n    return n * 2.5  # doble",
            &[
                ("def", Key),
                ("f", Name),
                ("\"\"\"Doc\"\"\"", Said),
                ("2.5", Digit),
                ("# doble", Aside),
            ],
        );
        has(
            "powershell",
            "Get-ChildItem -Recurse | Sort-Object Length # x",
            &[
                ("Get-ChildItem", Name),
                ("Sort-Object", Name),
                ("# x", Aside),
            ],
        );
        has(
            "html",
            "<p class=\"a\">2 > 1</p>",
            &[("<p", Key), ("class", Name), ("\"a\"", Said), ("</p>", Key)],
        );
        has(
            "json",
            "{\"a\": \"b\", \"n\": 12, \"t\": true}",
            &[
                ("\"a\"", Name),
                ("\"b\"", Said),
                ("12", Digit),
                ("true", Key),
            ],
        );
        has(
            "css",
            "a { color: #fff; width: 20px }",
            &[("color", Name), ("width", Name), ("20px", Digit)],
        );
        has(
            "sql",
            "SELECT a FROM t -- x",
            &[("SELECT", Key), ("FROM", Key), ("-- x", Aside)],
        );
        has(
            "js",
            "const u = `a\nb`; fetch('http://x') /* y",
            &[
                ("const", Key),
                ("`a\nb`", Said),
                ("'http://x'", Said),
                ("/* y", Aside),
            ],
        );
        has("text", "if (x) 1", &[("if (x) 1", Code)]);
        // Sin cerrar, una comilla no se traga lo que sigue.
        has("", "it's\nreturn 1", &[("return", Key), ("1", Digit)]);
    }
    #[test]
    fn names_to_show() {
        assert_eq!(title("js").as_deref(), Some("JavaScript"));
        assert_eq!(title("kotlin").as_deref(), Some("Kotlin"));
        assert_eq!((title(""), title("text")), (None, None));
    }
}
