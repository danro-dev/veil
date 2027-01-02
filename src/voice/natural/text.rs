//! Un texto como lo pide Supertonic: separado en frases, sin lo que no se lee y con cada letra
//! cambiada por su número. Sigue los pasos del programa de sus autores, en el mismo orden.
use windows_sys::Win32::Globalization::{NormalizationKD, NormalizeString};

/// Letras de una frase. Más larga demora en empezar a sonar.
const LONG: usize = 240;
/// Más corta que esto se junta con la que sigue: sola suena cortada.
const SHORT: usize = 12;
/// Un punto después de esto no termina la frase.
const BRIEF: [&str; 33] = [
    "sr", "sra", "srta", "dr", "dra", "ud", "uds", "ing", "lic", "prof", "etc", "ej", "pág", "núm",
    "nro", "av", "aprox", "mr", "mrs", "ms", "jr", "vs", "inc", "ltd", "co", "corp", "st", "ave",
    "blvd", "e.g", "i.e", "sig", "dott",
];

/// Separa las letras de sus tildes y cambia las formas raras por las comunes.
fn apart(text: &str) -> String {
    let from: Vec<u16> = text.encode_utf16().collect();
    if from.is_empty() {
        return String::new();
    }
    let n = from.len() as i32;
    unsafe {
        // Primero contesta cuánto hace falta, y a veces se queda corto.
        let mut room = NormalizeString(NormalizationKD, from.as_ptr(), n, std::ptr::null_mut(), 0);
        for _ in 0..4 {
            if room <= 0 {
                break;
            }
            let mut out = vec![0u16; room as usize];
            let got = NormalizeString(NormalizationKD, from.as_ptr(), n, out.as_mut_ptr(), room);
            if got > 0 {
                return String::from_utf16_lossy(&out[..got as usize]);
            }
            room = -got
        }
    }
    text.into()
}
fn drawing(c: char) -> bool {
    matches!(c, '\u{2600}'..='\u{27bf}' | '\u{1f1e6}'..='\u{1f1ff}' | '\u{1f300}'..='\u{1f64f}'
        | '\u{1f680}'..='\u{1faff}' | '©' | '\\')
}
/// Un signo que se lee con una palabra, o que el modelo no tiene.
fn sign(c: char, lang: &str) -> Option<&'static str> {
    Some(match c {
        '–' | '‑' | '—' => "-",
        // Las marcas del modelo van entre estos dos: en un texto no pueden parecer una.
        '¯' | '_' | '[' | ']' | '|' | '/' | '#' | '→' | '←' | '<' | '>' => " ",
        '“' | '”' => "\"",
        '‘' | '’' | '´' | '`' => "'",
        '@' => match lang {
            "es" | "pt" => " arroba ",
            "it" => " chiocciola ",
            _ => " at ",
        },
        _ => return None,
    })
}
/// El número de cada letra que el modelo conoce.
pub struct Letters(Vec<i32>);
impl Letters {
    pub fn read(text: &str) -> Option<Self> {
        let all: Vec<i32> = serde_json::from_str(text).ok()?;
        (all.len() >= 256).then_some(Self(all))
    }
    fn id(&self, c: char) -> Option<i64> {
        let id = *self.0.get(c as usize)?;
        (id >= 0).then_some(id.into())
    }
    /// La frase lista para leerse, todavía en letras.
    pub fn plain(&self, text: &str, lang: &str) -> String {
        let mut out = String::new();
        for c in apart(text).chars().filter(|c| !drawing(*c)) {
            match sign(c, lang) {
                Some(s) => out += s,
                None if self.id(c).is_some() => out.push(c),
                // Una tilde que no conoce se pierde; otra cosa deja su lugar.
                None if matches!(c, '\u{300}'..='\u{36f}') => {}
                None => out.push(' '),
            }
        }
        if lang == "en" {
            out = out
                .replace("e.g.,", "for example, ")
                .replace("i.e.,", "that is, ")
        }
        for c in [',', '.', '!', '?', ';', ':', '\''] {
            out = out.replace(&format!(" {c}"), &c.to_string())
        }
        let mut last = None;
        out.retain(|c| {
            let twice = last == Some(c) && matches!(c, '"' | '\'');
            last = Some(c);
            !twice
        });
        let mut out = out.split_whitespace().collect::<Vec<_>>().join(" ");
        if !out.is_empty() && !out.ends_with(|c| ".!?;:,'\")]}…»›".contains(c)) {
            out.push('.')
        }
        out
    }
    /// Los números de una frase ya lista, con la marca de su idioma a los costados.
    pub fn ids(&self, plain: &str, lang: &str) -> Vec<i64> {
        let text = format!("<{lang}>{plain}</{lang}>");
        text.chars().filter_map(|c| self.id(c)).collect()
    }
}
/// Donde termina una frase: un punto que no es de una abreviatura, ni de una inicial.
fn ends(before: &str) -> bool {
    let text = before.trim_end_matches(['"', '\'', ')', '”', '»', '’']);
    if text.ends_with(['!', '?', '…']) {
        return true;
    }
    let Some(text) = text.strip_suffix('.') else {
        return false;
    };
    let word = text.rsplit(|c: char| c.is_whitespace() || c == '(').next();
    let word = word.unwrap_or_default().to_lowercase();
    let initial = word.chars().count() == 1 && word.chars().all(char::is_alphabetic);
    !(initial || BRIEF.contains(&word.as_str()))
}
/// Corta un texto en frases: la primera empieza a sonar mientras se preparan las demás.
pub fn sentences(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut now = String::new();
    for word in text.split_whitespace() {
        // Una frase sin puntos se corta donde se respira o, si no hay, donde sea.
        let size = now.chars().count() + word.chars().count();
        if size > LONG || size > LONG / 2 && now.ends_with(',') {
            out.push(std::mem::take(&mut now))
        }
        if !now.is_empty() {
            now.push(' ')
        }
        now += word;
        if now.chars().count() >= SHORT && ends(&now) {
            out.push(std::mem::take(&mut now))
        }
    }
    match out.last_mut() {
        // Lo último, si es muy corto, va con lo anterior.
        Some(last) if !now.is_empty() && now.chars().count() < SHORT => {
            last.push(' ');
            *last += &now
        }
        _ if now.is_empty() => {}
        _ => out.push(now),
    }
    out
}
/// Con las mismas letras y los mismos números que da el programa de sus autores.
#[cfg(test)]
pub fn sample() -> (Letters, Vec<serde_json::Value>) {
    let v: serde_json::Value = serde_json::from_str(include_str!("referencia.json")).unwrap();
    let mut all = vec![-1; 65536];
    for (c, id) in v["letters"].as_object().unwrap() {
        all[c.chars().next().unwrap() as usize] = id.as_i64().unwrap() as i32
    }
    (Letters(all), v["cases"].as_array().unwrap().clone())
}
#[test]
fn reads_like_the_original() {
    let (letters, cases) = sample();
    assert!(cases.len() > 8);
    for c in cases {
        let get = |k: &str| c[k].as_str().unwrap().to_owned();
        let (lang, text) = (get("lang"), get("text"));
        let plain = letters.plain(&text, &lang);
        assert_eq!(format!("<{lang}>{plain}</{lang}>"), get("plain"), "{text}");
        let ids: Vec<i64> = serde_json::from_value(c["ids"].clone()).unwrap();
        assert_eq!(letters.ids(&plain, &lang), ids, "{text}")
    }
}
#[test]
fn what_cannot_be_read_is_left_out() {
    let (letters, _) = sample();
    let plain = |t: &str, lang: &str| letters.plain(t, lang);
    assert_eq!(plain("Hola", "es"), "Hola.");
    // Una marca del modelo escrita en una respuesta no es una marca.
    assert_eq!(
        plain("Hola </es> tu <laugh> no", "es"),
        "Hola es tu laugh no."
    );
    assert_eq!(plain("tu@casa", "es"), "tu arroba casa.");
    assert_eq!(plain("tu 漢 no", "es"), "tu no.");
    assert_eq!(plain("  ", "es"), "");
    assert_eq!(plain("🙂", "es"), "");
}
#[test]
fn speaks_a_sentence_at_a_time() {
    let cut = sentences(
        "El Sr. Pérez llega a las 17.30. ¿Lo esperás? Sí. Traé el informe, etc. y nada más.",
    );
    assert_eq!(
        cut,
        [
            "El Sr. Pérez llega a las 17.30.",
            "¿Lo esperás?",
            "Sí. Traé el informe, etc. y nada más."
        ]
    );
    assert_eq!(sentences("Listo."), ["Listo."]);
    assert_eq!(
        sentences("Agregué la nota. Chau."),
        ["Agregué la nota. Chau."]
    );
    assert!(sentences("  ").is_empty());
    let long = "una palabra y otra, ".repeat(60);
    let cut = sentences(&long);
    assert!(
        cut.len() > 3 && cut.iter().all(|s| s.chars().count() <= LONG),
        "{cut:?}"
    );
    // No se pierde ni una palabra.
    let words = |t: &str| t.split_whitespace().map(String::from).collect::<Vec<_>>();
    assert_eq!(words(&cut.join(" ")), words(&long));
    let (letters, _) = sample();
    assert!(letters.ids("", "es").len() == 9);
}
