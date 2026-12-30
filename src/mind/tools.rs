//! Lo que el asistente puede hacer en VEIL: una lista cerrada, sin nada que borre, mande mensajes ni
//! corra comandos. Lo que pide se revisa como cualquier dato ajeno.
use super::wire::Tool;
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub title: String,
    /// Año, mes y día.
    pub day: [i32; 3],
    /// Minutos desde la medianoche. Nada: todo el día.
    pub start: Option<u32>,
    pub minutes: u32,
    pub place: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// Minutos.
    Timer(u32),
    /// No molestar hasta esta hora, en minutos desde la medianoche. Nada: volver a avisar.
    Quiet(Option<u32>),
    Event(Event),
    /// Tema, modo y escena, por su identificador.
    Look {
        theme: Option<String>,
        mode: Option<&'static str>,
        scene: Option<String>,
    },
    Open(String),
    Search {
        text: String,
        web: bool,
    },
    /// Una automatización de la persona, por su identificador.
    Run(String),
}
/// Lo que hay para elegir: nombre e identificador.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    pub themes: Vec<(String, String)>,
    pub scenes: Vec<(String, String)>,
    pub runs: Vec<(String, String)>,
}
const MODES: [&str; 3] = ["dark", "light", "windows"];
/// Con qué nombre se pide sacar la escena.
const NONE: &str = "none";

impl Want {
    /// Sale del equipo o queda anotado: primero se muestra y se pregunta.
    pub fn asks(&self) -> bool {
        matches!(self, Want::Event(_) | Want::Run(_))
    }
}
fn names(list: &[(String, String)]) -> Vec<&str> {
    list.iter().map(|l| l.0.as_str()).collect()
}
/// Las que se ofrecen, con las descripciones en inglés, que todos los modelos entienden.
pub fn list(c: &Choices) -> Vec<Tool> {
    let text = |about: &str| json!({"type": "string", "description": about});
    let object = |props: Value, need: &[&str]| json!({"type": "object", "properties": props, "required": need, "additionalProperties": false});
    let mut look = json!({"mode": {"type": "string", "enum": MODES,
        "description": "Dark, light, or follow Windows"}});
    if !c.themes.is_empty() {
        look["theme"] = json!({"type": "string", "enum": names(&c.themes)})
    }
    if !c.scenes.is_empty() {
        let mut all = names(&c.scenes);
        all.push(NONE);
        look["animated_wallpaper"] = json!({"type": "string", "enum": all,
            "description": "Animated desktop background; none turns it off"})
    }
    let mut out = vec![
        Tool {
            name: "set_timer",
            about: "Start a countdown timer on the user's desktop. Use it when the user asks for a timer or to be reminded in some minutes.",
            schema: object(
                json!({"minutes": {"type": "integer", "minimum": 1, "maximum": 600}}),
                &["minutes"],
            ),
        },
        Tool {
            name: "do_not_disturb",
            about: "Hold VEIL's notifications until a time of the day, or let them through again. Send either until or off.",
            schema: object(
                json!({"until": text("HH:MM in 24 hours, local time"),
                    "off": {"type": "boolean", "description": "true to turn it off now"}}),
                &[],
            ),
        },
        Tool {
            name: "create_event",
            about: "Propose a calendar event. The user sees a card and decides whether to add it, so call this directly instead of asking first.",
            schema: object(
                json!({
                    "title": text("Short title"),
                    "date": text("YYYY-MM-DD, local date"),
                    "time": text("HH:MM in 24 hours, local time. Leave out for an all-day event"),
                    "minutes": {"type": "integer", "minimum": 5, "maximum": 1440, "description": "Duration, 60 by default"},
                    "place": text("Where, if the user said it"),
                }),
                &["title", "date"],
            ),
        },
        Tool {
            name: "set_appearance",
            about: "Change how VEIL looks: its color theme, dark or light mode, or the animated wallpaper. Send only what the user asked to change.",
            schema: object(look, &[]),
        },
        Tool {
            name: "open_app",
            about: "Open an application that is already installed on this computer, by its name.",
            schema: object(json!({"name": text("Name of the application")}), &["name"]),
        },
        Tool {
            name: "search",
            about: "Open VEIL's search with some text already typed, on this computer or on the web. You don't see the results: the user does.",
            schema: object(
                json!({"text": text("What to look for"),
                    "where": {"type": "string", "enum": ["computer", "web"]}}),
                &["text", "where"],
            ),
        },
    ];
    if !c.runs.is_empty() {
        out.push(Tool {
            name: "run_automation",
            about: "Run one of the automations the user set up. The user confirms it first, so call this directly instead of asking.",
            schema: object(
                json!({"name": {"type": "string", "enum": names(&c.runs)}}),
                &["name"],
            ),
        })
    }
    out
}
/// Un texto corto, en un renglón y sin letras de control.
fn line(v: &Value, most: usize) -> Option<String> {
    let text = v.as_str()?.replace(['\n', '\r', '\t'], " ");
    let text = text.trim();
    let fine = !text.is_empty() && !text.contains(char::is_control);
    fine.then(|| text.chars().take(most).collect())
}
fn whole(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| {
        let f = v.as_f64()?;
        (f.fract() == 0. && f.abs() < 1e9).then_some(f as i64)
    })
}
fn day(text: &str) -> Option<[i32; 3]> {
    crate::desk::day(text)?;
    let mut parts = text.trim().split('-').map(|p| p.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}
/// Convierte un pedido en algo que VEIL sabe hacer. El error es para el modelo.
pub fn read(name: &str, input: Option<&Value>, c: &Choices) -> Result<Want, String> {
    let v = input.ok_or("The input was not valid JSON")?;
    let pick = |list: &[(String, String)], v: &Value| {
        let name = v.as_str().unwrap_or_default();
        let same = |l: &&(String, String)| l.0.eq_ignore_ascii_case(name);
        list.iter().find(same).map(|l| l.1.clone())
    };
    Ok(match name {
        "set_timer" => {
            let n = whole(&v["minutes"]).filter(|n| (1..=600).contains(n));
            Want::Timer(n.ok_or("minutes must be a whole number from 1 to 600")? as u32)
        }
        "do_not_disturb" => match v["until"].as_str().filter(|t| !t.is_empty()) {
            Some(t) => Want::Quiet(Some(
                crate::ambient::minutes(t).ok_or("until must be HH:MM in 24 hours")?,
            )),
            None if v["off"] == true => Want::Quiet(None),
            None => return Err("until is missing".into()),
        },
        "create_event" => {
            let start = match v["time"].as_str().filter(|t| !t.is_empty()) {
                None => None,
                Some(t) => {
                    Some(crate::ambient::minutes(t).ok_or("time must be HH:MM in 24 hours")?)
                }
            };
            let minutes = match &v["minutes"] {
                Value::Null => 60,
                n => whole(n)
                    .filter(|n| (5..=1440).contains(n))
                    .ok_or("minutes must be from 5 to 1440")? as u32,
            };
            Want::Event(Event {
                title: line(&v["title"], 120).ok_or("title is missing")?,
                day: v["date"]
                    .as_str()
                    .and_then(day)
                    .ok_or("date must be a real day as YYYY-MM-DD")?,
                start,
                minutes,
                place: line(&v["place"], 120).unwrap_or_default(),
            })
        }
        "set_appearance" => {
            let theme = match &v["theme"] {
                Value::Null => None,
                t => Some(pick(&c.themes, t).ok_or("there is no theme with that name")?),
            };
            let mode = match v["mode"].as_str() {
                None => None,
                Some(m) => Some(
                    *MODES
                        .iter()
                        .find(|k| **k == m)
                        .ok_or("mode must be dark, light or windows")?,
                ),
            };
            let scene = match &v["animated_wallpaper"] {
                Value::Null => None,
                s if s == NONE => Some(String::new()),
                s => Some(pick(&c.scenes, s).ok_or("there is no wallpaper with that name")?),
            };
            if theme.is_none() && mode.is_none() && scene.is_none() {
                return Err("nothing to change was given".into());
            }
            Want::Look { theme, mode, scene }
        }
        "open_app" => Want::Open(line(&v["name"], 80).ok_or("name is missing")?),
        "search" => Want::Search {
            text: line(&v["text"], 200).ok_or("text is missing")?,
            web: v["where"] == "web",
        },
        "run_automation" => {
            Want::Run(pick(&c.runs, &v["name"]).ok_or("there is no automation with that name")?)
        }
        _ => return Err("there is no tool with that name".into()),
    })
}
/// La aplicación instalada que se llama así. Solo si no hay duda: el nombre entero, o la única que
/// empieza con él.
pub fn installed<'a>(name: &str, all: &'a [crate::apps::App]) -> Option<&'a crate::apps::App> {
    let fold = |s: &str| crate::rank::fold(s).trim().to_owned();
    let want = fold(name);
    if want.is_empty() {
        return None;
    }
    if let Some(a) = all.iter().find(|a| fold(&a.name) == want) {
        return Some(a);
    }
    let starts = |a: &&crate::apps::App| {
        let own = fold(&a.name);
        own.strip_prefix(&want).is_some_and(|r| r.starts_with(' '))
            || own.ends_with(&format!(" {want}"))
    };
    let mut some = all.iter().filter(starts);
    let first = some.next()?;
    some.next().is_none().then_some(first)
}
#[cfg(test)]
mod test {
    use super::*;
    use crate::apps::App;

    fn choices() -> Choices {
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        Choices {
            themes: vec![pair("Sakura", "sakura")],
            scenes: vec![pair("Lluvia", "lluvia")],
            runs: vec![pair("Apagar luces", "a1")],
        }
    }
    #[test]
    fn only_what_is_on_the_list() {
        let c = choices();
        let ok = |name: &str, v: Value| read(name, Some(&v), &c);
        assert_eq!(ok("set_timer", json!({"minutes": 5})), Ok(Want::Timer(5)));
        assert_eq!(ok("set_timer", json!({"minutes": 5.0})), Ok(Want::Timer(5)));
        for bad in [
            json!({"minutes": 0}),
            json!({"minutes": 601}),
            json!({"minutes": "5"}),
            json!({"minutes": 2.5}),
            json!({}),
            json!([]),
        ] {
            assert!(ok("set_timer", bad).is_err())
        }
        assert_eq!(
            ok(
                "set_appearance",
                json!({"theme": "sakura", "mode": "light", "animated_wallpaper": "none"})
            ),
            Ok(Want::Look {
                theme: Some("sakura".into()),
                mode: Some("light"),
                scene: Some(String::new())
            })
        );
        assert_eq!(
            ok("do_not_disturb", json!({"until": "17:00"})),
            Ok(Want::Quiet(Some(1020)))
        );
        assert_eq!(
            ok("do_not_disturb", json!({"off": true})),
            Ok(Want::Quiet(None))
        );
        for bad in [
            json!({}),
            json!({"until": "25:00"}),
            json!({"until": "5pm"}),
            json!({"off": false}),
        ] {
            assert!(ok("do_not_disturb", bad).is_err())
        }
        assert!(ok("set_appearance", json!({})).is_err());
        assert!(ok("set_appearance", json!({"theme": "../../x"})).is_err());
        assert_eq!(
            ok("run_automation", json!({"name": "apagar luces"})),
            Ok(Want::Run("a1".into()))
        );
        assert!(ok("run_automation", json!({"name": "https://malo"})).is_err());
        assert!(ok("run_command", json!({"name": "calc"})).is_err());
        assert!(read("open_app", None, &c).is_err());
        let e = ok(
            "create_event",
            json!({"title": "Dentista\n", "date": "2027-02-28", "time": "15:30"}),
        );
        let Ok(Want::Event(e)) = e else { panic!() };
        assert_eq!(
            (e.day, e.start, e.minutes, e.title.as_str()),
            ([2027, 2, 28], Some(930), 60, "Dentista")
        );
        for bad in [
            json!({"title":"x","date":"2027-02-30"}),
            json!({"title":"x","date":"mañana"}),
            json!({"title":"x","date":"2027-01-01","time":"25:00"}),
            json!({"title":"","date":"2027-01-01"}),
        ] {
            assert!(ok("create_event", bad).is_err())
        }
        // Solo lo que sale del equipo o se anota pide permiso.
        assert!(Want::Run("a1".into()).asks() && !Want::Timer(5).asks());
        // Sin automatizaciones, ni se la nombra.
        assert_eq!(list(&c).len(), list(&Choices::default()).len() + 1);
        for t in list(&c) {
            assert_eq!(t.schema["type"], "object", "{}", t.name)
        }
    }
    #[test]
    fn opens_only_without_doubt() {
        let app = |n: &str| App {
            name: n.into(),
            ..Default::default()
        };
        let all = [
            app("Spotify"),
            app("Visual Studio Code"),
            app("Microsoft Word"),
            app("WordPad"),
            app("Paint"),
            app("Paint 3D"),
            app("Música Uno"),
            app("Música Dos"),
        ];
        let found = |n: &str| installed(n, &all).map(|a| a.name.as_str());
        assert_eq!(found("spotify"), Some("Spotify"));
        assert_eq!(found("word"), Some("Microsoft Word"));
        assert_eq!(found("paint"), Some("Paint"));
        assert_eq!(found("musica"), None);
        assert_eq!(found("cmd"), None);
        assert_eq!(found(""), None);
    }
}
