//! Fórmulas escritas como en LaTeX, pasadas a letras y signos comunes: «\frac{a}{b}» queda a/b y
//! «x^2», x². Alcanza para lo que entra en un renglón; lo que no se conoce queda como vino.
const SIGNS: &[(&str, &str)] = &[
    ("Delta", "Δ"),
    ("Gamma", "Γ"),
    ("Lambda", "Λ"),
    ("Leftarrow", "⇐"),
    ("Leftrightarrow", "⇔"),
    ("Omega", "Ω"),
    ("Phi", "Φ"),
    ("Pi", "Π"),
    ("Psi", "Ψ"),
    ("Rightarrow", "⇒"),
    ("Sigma", "Σ"),
    ("Theta", "Θ"),
    ("alpha", "α"),
    ("angle", "∠"),
    ("approx", "≈"),
    ("ast", "∗"),
    ("beta", "β"),
    ("bullet", "•"),
    ("cap", "∩"),
    ("cdot", "·"),
    ("cdots", "⋯"),
    ("chi", "χ"),
    ("circ", "°"),
    ("cup", "∪"),
    ("degree", "°"),
    ("delta", "δ"),
    ("div", "÷"),
    ("dots", "…"),
    ("ell", "ℓ"),
    ("emptyset", "∅"),
    ("epsilon", "ε"),
    ("equiv", "≡"),
    ("eta", "η"),
    ("exists", "∃"),
    ("forall", "∀"),
    ("gamma", "γ"),
    ("ge", "≥"),
    ("geq", "≥"),
    ("gg", "≫"),
    ("iff", "⇔"),
    ("implies", "⇒"),
    ("in", "∈"),
    ("infty", "∞"),
    ("int", "∫"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("land", "∧"),
    ("langle", "⟨"),
    ("lceil", "⌈"),
    ("ldots", "…"),
    ("le", "≤"),
    ("leftarrow", "←"),
    ("leq", "≤"),
    ("lfloor", "⌊"),
    ("ll", "≪"),
    ("lor", "∨"),
    ("mapsto", "↦"),
    ("mid", "|"),
    ("mp", "∓"),
    ("mu", "μ"),
    ("nabla", "∇"),
    ("ne", "≠"),
    ("neg", "¬"),
    ("neq", "≠"),
    ("notin", "∉"),
    ("nu", "ν"),
    ("omega", "ω"),
    ("oplus", "⊕"),
    ("otimes", "⊗"),
    ("parallel", "∥"),
    ("partial", "∂"),
    ("perp", "⊥"),
    ("phi", "φ"),
    ("pi", "π"),
    ("pm", "±"),
    ("prime", "′"),
    ("prod", "∏"),
    ("propto", "∝"),
    ("psi", "ψ"),
    ("rangle", "⟩"),
    ("rceil", "⌉"),
    ("rfloor", "⌋"),
    ("rho", "ρ"),
    ("rightarrow", "→"),
    ("setminus", "∖"),
    ("sigma", "σ"),
    ("sim", "∼"),
    ("simeq", "≃"),
    ("star", "⋆"),
    ("subset", "⊂"),
    ("subseteq", "⊆"),
    ("sum", "∑"),
    ("supset", "⊃"),
    ("supseteq", "⊇"),
    ("tau", "τ"),
    ("theta", "θ"),
    ("times", "×"),
    ("to", "→"),
    ("triangle", "△"),
    ("varepsilon", "ε"),
    ("varphi", "φ"),
    ("vee", "∨"),
    ("wedge", "∧"),
    ("xi", "ξ"),
    ("zeta", "ζ"),
];
const UP: (&str, &str) = (
    "0123456789+-=()abcdefghijklmnoprstuvwxyzABDEGHIJKLMNOPRTUVWβγδθφχ",
    "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻᴬᴮᴰᴱᴳᴴᴵᴶᴷᴸᴹᴺᴼᴾᴿᵀᵁⱽᵂᵝᵞᵟᶿᵠᵡ",
);
const DOWN: (&str, &str) = (
    "0123456789+-=()aehijklmnoprstuvxβγρφχ",
    "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵦᵧᵨᵩᵪ",
);
/// Un texto chico arriba o abajo, si todas sus letras existen así.
fn small(text: &str, (from, to): (&str, &str)) -> Option<String> {
    let one = |c: char| {
        // Los signos propios de las fórmulas valen como los del teclado.
        let c = if c == '−' { '-' } else { c };
        to.chars().nth(from.chars().position(|f| f == c)?)
    };
    text.chars().filter(|c| *c != ' ').map(one).collect()
}
/// Lo que va entre llaves, o la letra o el signo que sigue.
fn group(rest: &str) -> (String, &str) {
    let rest = rest.trim_start();
    if let Some(inner) = rest.strip_prefix('{') {
        let mut deep = 1;
        for (i, c) in inner.char_indices() {
            deep += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            if deep == 0 {
                return (flat(&inner[..i]), &inner[i + 1..]);
            }
        }
        return (flat(inner), "");
    }
    if let Some(after) = rest.strip_prefix('\\') {
        let n = name(after);
        let end = 1 + n.len().max(1).min(after.len());
        return (flat(&rest[..end]), &rest[end..]);
    }
    let end = rest.chars().next().map_or(0, char::len_utf8);
    (rest[..end].to_owned(), &rest[end..])
}
fn name(rest: &str) -> &str {
    let end = rest.find(|c: char| !c.is_ascii_alphabetic());
    &rest[..end.unwrap_or(rest.len())]
}
/// Con paréntesis si es más que un número o un nombre: si no, cambia lo que dice.
fn whole(text: &str) -> String {
    let text = text.trim();
    let one = text
        .chars()
        .all(|c| c.is_alphanumeric() || "√′².³".contains(c));
    if one || text.starts_with('(') && text.ends_with(')') && !text[1..].contains('(') {
        text.to_owned()
    } else {
        format!("({text})")
    }
}
/// La fórmula en un renglón. `\\` empieza otro.
pub fn flat(tex: &str) -> String {
    let (mut out, mut rest) = (String::new(), tex);
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        match c {
            '\\' => {
                let n = name(after);
                let next = &after[n.len()..];
                rest = match n {
                    "" => {
                        // `\,` y compañía son espacios; `\%`, el signo.
                        let Some(sign) = after.chars().next() else {
                            break;
                        };
                        match sign {
                            '\\' => out.push('\n'),
                            '!' => {}
                            ',' | ';' | ':' | ' ' => out.push(' '),
                            s => out.push(s),
                        }
                        &after[sign.len_utf8()..]
                    }
                    "frac" | "dfrac" | "tfrac" => {
                        let (a, next) = group(next);
                        let (b, next) = group(next);
                        out.push_str(&format!("{}/{}", whole(&a), whole(&b)));
                        next
                    }
                    "sqrt" => {
                        let (nth, next) = match next
                            .strip_prefix('[')
                            .and_then(|r| r.split_once(']'))
                        {
                            Some((nth, next)) => (small(&flat(nth), UP).unwrap_or_default(), next),
                            None => (String::new(), next),
                        };
                        let (own, next) = group(next);
                        out.push_str(&format!("{nth}√{}", whole(&own)));
                        next
                    }
                    "begin" | "end" => group(next).1,
                    "left" | "right" | "big" | "Big" | "bigl" | "bigr" | "Bigl" | "Bigr"
                    | "displaystyle" | "limits" | "nolimits" => {
                        // «\left.» es un paréntesis que no se ve.
                        next.strip_prefix('.').unwrap_or(next)
                    }
                    "quad" | "qquad" => {
                        out.push_str("  ");
                        next
                    }
                    "text" | "mathrm" | "mathbf" | "mathit" | "mathsf" | "mathcal" | "mathbb"
                    | "operatorname" | "boxed" | "vec" | "hat" | "bar" | "overline" | "textbf"
                    | "underline" => {
                        let (own, next) = group(next);
                        out.push_str(&own);
                        out.push_str(match n {
                            "vec" => "\u{20d7}",
                            "hat" => "\u{302}",
                            "bar" => "\u{304}",
                            _ => "",
                        });
                        next
                    }
                    _ => {
                        match SIGNS.binary_search_by(|s| s.0.cmp(n)) {
                            Ok(i) => out.push_str(SIGNS[i].1),
                            // «\sin» y «\log» se escriben como se leen.
                            Err(_) => out.push_str(n),
                        }
                        next
                    }
                }
            }
            '^' | '_' => {
                let (own, next) = group(after);
                let set = if c == '^' { UP } else { DOWN };
                match small(&own, set) {
                    _ if own == "°" || own == "′" => out.push_str(&own),
                    Some(s) => out.push_str(&s),
                    // «e^iπ» se leería como dos cosas.
                    None if c == '^' && own.chars().count() > 1 => {
                        out.push_str(&format!("^({own})"))
                    }
                    None => out.push_str(&format!("{c}{}", whole(&own))),
                }
                rest = next
            }
            '{' | '}' | '&' => rest = after,
            '-' => {
                out.push('−');
                rest = after
            }
            _ => {
                out.push(c);
                rest = after
            }
        }
    }
    let lines = out
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "));
    lines
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
/// Lo que hay entre dos signos de pesos es una fórmula y no dos precios.
pub fn likely(text: &str) -> bool {
    let tight = !text.starts_with(char::is_whitespace) && !text.ends_with(char::is_whitespace);
    let only = text.chars().all(|c| c.is_ascii_digit() || ".,".contains(c));
    let signs = text.contains(['\\', '^', '_', '=', '+', '<', '>', '{']);
    // Una sola letra es una variable: «sea $x$ el lado».
    let one = text.chars().count() <= 2 && text.starts_with(char::is_alphabetic);
    tight && !text.is_empty() && !only && (signs || one)
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn formulas_read_as_written_by_hand() {
        for (tex, want) in [
            (r"E = mc^2", "E = mc²"),
            (r"\frac{a+b}{2}", "(a+b)/2"),
            (r"\frac{1}{2}", "1/2"),
            (
                r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
                "x = (−b ± √(b² − 4ac))/2a",
            ),
            (r"\sum_{i=1}^{n} i", "∑ᵢ₌₁ⁿ i"),
            (r"a_{ij} \le \pi r^{2}", "aᵢⱼ ≤ π r²"),
            (r"\sqrt[3]{x}", "³√x"),
            (r"90^\circ", "90°"),
            (r"e^{i\pi} + 1 = 0", "e^(iπ) + 1 = 0"),
            (r"\text{si } x > 0", "si x > 0"),
            (
                r"\begin{aligned} a &= b \\ c &= d \end{aligned}",
                "a = b\nc = d",
            ),
            (r"\left( \sin x \right)", "( sin x )"),
            (r"50\%", "50%"),
            (r"\noexiste y", "noexiste y"),
        ] {
            assert_eq!(flat(tex), want, "{tex}")
        }
        // Cortado en cualquier lado no se cae: la respuesta va llegando.
        let long = r"x = \frac{-b \pm \sqrt[3]{b^{2} - 4ac}}{2a} \\ \text{fin}";
        for (i, _) in long.char_indices() {
            flat(&long[..i]);
        }
    }
    #[test]
    fn signs_are_in_order() {
        assert!(SIGNS.windows(2).all(|w| w[0].0 < w[1].0));
        for (from, to) in [UP, DOWN] {
            assert_eq!(from.chars().count(), to.chars().count())
        }
    }
    #[test]
    fn money_is_not_a_formula() {
        for yes in ["x", "x^2", r"\pi", "a = b", "n_1"] {
            assert!(likely(yes), "{yes}")
        }
        for no in ["5", "5 y ", " 3", "10,50", "20 cada uno o ", ""] {
            assert!(!likely(no), "{no}")
        }
    }
}
