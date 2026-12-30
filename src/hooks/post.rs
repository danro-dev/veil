//! Lo que otro programa le cuenta a VEIL. Es texto ajeno: se recorta, se limpia y solo se muestra.
use serde_json::Value;

/// Iconos que se pueden pedir por su nombre, acá y en una automatización.
pub const ICONS: [(&str, &str); 16] = [
    ("bolt", "\u{e945}"),
    ("bell", "\u{ea8f}"),
    ("check", "\u{e73e}"),
    ("warning", "\u{e7ba}"),
    ("error", "\u{e783}"),
    ("info", "\u{e946}"),
    ("code", "\u{e943}"),
    ("mail", "\u{e715}"),
    ("home", "\u{e80f}"),
    ("light", "\u{e793}"),
    ("sync", "\u{e895}"),
    ("download", "\u{e896}"),
    ("calendar", "\u{e787}"),
    ("music", "\u{e8d6}"),
    ("star", "\u{e734}"),
    ("cloud", "\u{e753}"),
];
pub fn glyph(name: &str) -> &'static str {
    let found = ICONS.iter().find(|i| i.0 == name);
    found.map_or(ICONS[0].1, |i| i.1)
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notice {
    pub key: String,
    pub from: String,
    pub glyph: &'static str,
    pub title: String,
    pub text: String,
    pub color: Option<u32>,
    pub stays: bool,
    /// Solo `https`.
    pub link: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Going {
    pub key: String,
    pub glyph: &'static str,
    pub title: String,
    pub detail: String,
    pub part: Option<f32>,
    pub color: Option<u32>,
    pub done: bool,
}
/// Un texto que entra en un aviso: sin letras de control, sin renglones de más y con un tope.
pub fn text(v: &Value, most: usize) -> String {
    let own;
    let s = match v {
        Value::String(s) => s.as_str(),
        Value::Number(n) => {
            own = n.to_string();
            &own
        }
        _ => return String::new(),
    };
    tidy(s, most)
}
pub fn tidy(s: &str, most: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    for word in s.split(|c: char| c.is_whitespace() || c.is_control()) {
        // Letras que dan vuelta el sentido de lo que sigue: sirven para disfrazar un nombre.
        let word: String = word
            .chars()
            .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
            .collect();
        if word.is_empty() {
            continue;
        }
        if n > 0 {
            out.push(' ');
            n += 1
        }
        for c in word.chars() {
            if n >= most {
                out.push('…');
                return out;
            }
            out.push(c);
            n += 1
        }
    }
    out
}
fn icon(v: &Value, usual: &'static str) -> &'static str {
    match v.as_str() {
        Some(name) => ICONS.iter().find(|i| i.0 == name).map_or(usual, |i| i.1),
        None => usual,
    }
}
fn color(v: &Value) -> Option<u32> {
    crate::themes::hex(v.as_str()?)
}
fn object(v: &Value) -> Result<(), &'static str> {
    v.as_object().map(|_| ()).ok_or("send a JSON object")
}
pub fn news(v: &Value) -> Result<Notice, &'static str> {
    object(v)?;
    let mut n = Notice {
        key: text(&v["key"], 80),
        from: text(&v["from"], 40),
        glyph: icon(&v["icon"], ICONS[1].1),
        title: text(&v["title"], 120),
        text: text(&v["text"], 400),
        color: color(&v["color"]),
        stays: v["stays"] == true,
        link: link(&v["link"]),
    };
    if n.title.is_empty() {
        n.title = std::mem::take(&mut n.text)
    }
    if n.title.is_empty() {
        return Err("title is missing");
    }
    Ok(n)
}
pub fn link(v: &Value) -> Option<String> {
    let url = v.as_str()?.trim();
    crate::mind::mark::site(url).map(|_| url.to_owned())
}
pub fn live(v: &Value) -> Result<Going, &'static str> {
    object(v)?;
    let part = v["progress"].as_f64().filter(|f| f.is_finite());
    // Se acepta 0,4 y también 40.
    let part = part.map(|f| if f > 1. { f / 100. } else { f });
    let g = Going {
        key: text(&v["key"], 80),
        glyph: icon(&v["icon"], ICONS[10].1),
        title: text(&v["title"], 80),
        detail: text(&v["detail"], 60),
        part: part.map(|f| f.clamp(0., 1.) as f32),
        color: color(&v["color"]),
        done: v["done"] == true,
    };
    if g.key.is_empty() {
        return Err("key is missing");
    }
    if g.title.is_empty() && !g.done {
        return Err("title is missing");
    }
    Ok(g)
}
/// Lo que manda Claude Code en `Notification` y en `Stop`. Otros eventos no dicen nada.
pub fn claude(v: &Value) -> Result<Option<Notice>, &'static str> {
    object(v)?;
    let folder = v["cwd"].as_str().unwrap_or_default();
    let folder = folder.rsplit(['/', '\\']).find(|s| !s.is_empty());
    let folder = tidy(folder.unwrap_or_default(), 40);
    let session = text(&v["session_id"], 60);
    let mut n = Notice {
        key: format!("claude {session}"),
        from: "Claude Code".into(),
        glyph: glyph("code"),
        ..Default::default()
    };
    match v["hook_event_name"].as_str() {
        Some("Notification") => {
            n.title = text(&v["message"], 160);
            n.text = folder;
            if n.title.is_empty() {
                n.title = tr!("Claude Code te espera").into()
            }
            n.stays = true
        }
        Some("Stop") => {
            n.title = if folder.is_empty() {
                tr!("Claude Code terminó").into()
            } else {
                say!(
                    "Claude Code terminó en {folder}",
                    "Claude Code finished in {folder}"
                )
            };
            n.text = text(&v["last_assistant_message"], 200)
        }
        _ => return Ok(None),
    }
    Ok(Some(n))
}
#[cfg(test)]
mod test {
    use super::*;
    use serde_json::json;
    #[test]
    fn news_are_cleaned() {
        let n = news(&json!({"title": "Listo\n\n  el \u{202e}pedido\u{7}", "text": 42, "from": "n8n", "icon": "check",
            "color": "#30a0ff", "link": "https://ejemplo.com/a", "stays": true, "key": "a", "command": "calc.exe"}))
        .unwrap();
        assert_eq!(
            (n.title.as_str(), n.text.as_str()),
            ("Listo el pedido", "42")
        );
        assert_eq!((n.glyph, n.stays), ("\u{e73e}", true));
        assert_eq!(n.link.as_deref(), Some("https://ejemplo.com/a"));
        for bad in [
            "file:///c:/windows/system32/calc.exe",
            "http://a.com",
            "javascript:alert(1)",
            "ms-settings:privacy",
            r"\\malo\x",
            "https://",
            "HTTPS://a.com",
        ] {
            assert_eq!(
                news(&json!({"title": "x", "link": bad})).unwrap().link,
                None,
                "{bad}"
            )
        }
        // Un icono raro no rompe nada, y sin título sirve el texto.
        assert_eq!(
            news(&json!({"text": "solo", "icon": "../x"}))
                .unwrap()
                .title,
            "solo"
        );
        for bad in [
            json!({}),
            json!([]),
            json!("x"),
            json!({"title": {"a": 1}}),
            json!({"title": " \n"}),
        ] {
            assert!(news(&bad).is_err(), "{bad}")
        }
        let long = news(&json!({"title": "ñ".repeat(5000)})).unwrap();
        assert_eq!(long.title.chars().count(), 121)
    }
    #[test]
    fn what_goes_on() {
        let g =
            live(&json!({"key": "copia", "title": "Copia", "progress": 40, "detail": "2 de 5"}))
                .unwrap();
        assert_eq!((g.part, g.done), (Some(0.4), false));
        assert_eq!(
            live(&json!({"key": "a", "title": "b", "progress": -3}))
                .unwrap()
                .part,
            Some(0.)
        );
        assert!(live(&json!({"key": "a", "done": true})).unwrap().done);
        assert!(live(&json!({"title": "b"})).is_err() && live(&json!({"key": "a"})).is_err());
    }
    #[test]
    fn claude_code() {
        let n = claude(&json!({"session_id": "s1", "cwd": r"C:\Proyectos\veil", "hook_event_name": "Notification", "message": "Claude needs your permission"})).unwrap().unwrap();
        assert_eq!(
            (n.title.as_str(), n.text.as_str()),
            ("Claude needs your permission", "veil")
        );
        let n = claude(&json!({"session_id": "s1", "cwd": "/home/a/app/", "hook_event_name": "Stop", "last_assistant_message": "Hecho.\nTodo bien"})).unwrap().unwrap();
        assert_eq!(
            (n.title.as_str(), n.text.as_str()),
            ("Claude Code terminó en app", "Hecho. Todo bien")
        );
        assert_eq!(claude(&json!({"hook_event_name": "PreToolUse"})), Ok(None));
        assert!(claude(&json!(3)).is_err());
    }
}
