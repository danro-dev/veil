//! Lo que el asistente puede hacer en VEIL: una lista cerrada, sin nada que borre, mande mensajes ni
//! corra comandos. Lo que pide se revisa como cualquier dato ajeno.
use super::{style, wire::Tool};
use crate::agenda::{
    event::Scope,
    rule::{Freq, Rule},
};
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
    pub repeat: Option<Repeat>,
    /// Minutos antes. Nada: lo que tenga elegido la persona.
    pub remind: Option<u32>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Repeat {
    Daily,
    /// De lunes a viernes.
    Work,
    Weekly,
    Monthly,
    Yearly,
}
impl Repeat {
    const ALL: [(&str, Self); 5] = [
        ("daily", Self::Daily),
        ("weekdays", Self::Work),
        ("weekly", Self::Weekly),
        ("monthly", Self::Monthly),
        ("yearly", Self::Yearly),
    ];
    pub fn rule(self) -> Rule {
        match self {
            Self::Daily => Rule::new(Freq::Daily),
            Self::Work => Rule {
                days: (0..5).map(|d| (0, d)).collect(),
                ..Rule::new(Freq::Weekly)
            },
            Self::Weekly => Rule::new(Freq::Weekly),
            Self::Monthly => Rule::new(Freq::Monthly),
            Self::Yearly => Rule::new(Freq::Yearly),
        }
    }
}
/// Lo que cambia de un evento que ya está. Lo que no se nombra queda igual.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// Cómo lo nombró VEIL al leerle el calendario.
    pub id: String,
    pub title: Option<String>,
    pub day: Option<[i32; 3]>,
    pub start: Option<u32>,
    pub minutes: Option<u32>,
    pub place: Option<String>,
    pub scope: Scope,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    New,
    Add,
    /// En vez de todo lo que había.
    Replace,
}
/// Lo que necesita permiso, que se pide una vez: leer lo de la persona, mirar su equipo y buscar en
/// internet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Private {
    Notes,
    Agenda,
    Machine,
    Web,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// Minutos.
    Timer(u32),
    /// No molestar hasta esta hora, en minutos desde la medianoche. Nada: volver a avisar.
    Quiet(Option<u32>),
    Event(Event),
    Look(Look),
    /// Deshacer lo último que hizo.
    Back,
    Open(String),
    Search {
        text: String,
        web: bool,
    },
    /// Buscar en internet y leer lo que se encontró.
    Find(String),
    /// Cómo está el equipo y, si se nombra, qué hay de un programa.
    Machine(Option<String>),
    /// Una automatización de la persona, por su identificador.
    Run(String),
    /// Qué notas y listas hay, y una entera.
    Pages,
    Page(String),
    Write {
        to: Option<String>,
        text: String,
        how: How,
    },
    /// Tareas nuevas en una lista, y marcar o desmarcar las que hay.
    Tasks {
        to: Option<String>,
        add: Vec<String>,
    },
    Check {
        to: Option<String>,
        which: Vec<String>,
        done: bool,
    },
    /// Lo que hay desde un día, o los eventos que dicen algo.
    Agenda {
        from: [i32; 3],
        days: u32,
        text: Option<String>,
    },
    Change(Change),
    Cancel(String, Scope),
    /// Uno nuevo en el escritorio.
    Widget(&'static str),
}
impl Want {
    /// El dibujo con que se cuenta lo que hizo.
    pub fn glyph(&self) -> char {
        match self {
            Want::Timer(_) => '\u{e916}',
            Want::Quiet(_) => '\u{e708}',
            Want::Event(_) | Want::Agenda { .. } | Want::Change(_) => '\u{e787}',
            Want::Cancel(..) => '\u{e74d}',
            Want::Look(_) => '\u{e790}',
            Want::Back => '\u{e7a7}',
            Want::Open(_) => '\u{e8a7}',
            Want::Search { .. } => '\u{e721}',
            Want::Find(_) => '\u{e774}',
            Want::Machine(_) => '\u{e977}',
            Want::Run(_) => '\u{e945}',
            Want::Pages | Want::Page(_) | Want::Write { .. } => '\u{e70b}',
            Want::Tasks { .. } | Want::Check { .. } => '\u{e9d5}',
            Want::Widget(_) => '\u{e71d}',
        }
    }
    /// Fue a mirar algo: se puede ver qué encontró.
    pub fn looks(&self) -> bool {
        matches!(
            self,
            Want::Agenda { .. } | Want::Find(_) | Want::Machine(_) | Want::Pages | Want::Page(_)
        )
    }
}
/// Cómo tiene que quedar VEIL. Tema, modo y escena, por su identificador; lo demás, de la lista.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub theme: Option<String>,
    pub mode: Option<&'static str>,
    /// Vacío la saca.
    pub scene: Option<String>,
    pub set: Vec<style::Set>,
}
/// Lo que hay para elegir: nombre e identificador.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    pub themes: Vec<(String, String)>,
    pub scenes: Vec<(String, String)>,
    pub runs: Vec<(String, String)>,
    /// Cómo se ve VEIL ahora.
    pub look: Vec<String>,
    /// El servicio no busca en internet: lo que hay es Wikipedia.
    pub wiki: bool,
    /// El servicio no puede recibir datos personales: lo que lee lo de la persona no se ofrece.
    pub trial: bool,
}
fn widgets() -> Vec<&'static str> {
    crate::desk::KINDS.iter().map(|k| k.id).collect()
}
const SCOPES: [(&str, Scope); 3] = [
    ("this", Scope::One),
    ("following", Scope::Rest),
    ("all", Scope::All),
];
const MODES: [&str; 3] = ["dark", "light", "windows"];
/// Con qué nombre se pide sacar la escena.
const NONE: &str = "none";

impl Want {
    /// Sale del equipo o queda anotado: primero se muestra y se pregunta.
    pub fn asks(&self) -> bool {
        matches!(
            self,
            Want::Event(_)
                | Want::Run(_)
                | Want::Change(_)
                | Want::Cancel(..)
                | Want::Write {
                    how: How::Replace,
                    ..
                }
        )
    }
    /// Le muestra algo de la persona al servicio de IA.
    pub fn private(&self) -> Option<Private> {
        match self {
            Want::Pages | Want::Page(_) | Want::Check { .. } => Some(Private::Notes),
            Want::Agenda { .. } | Want::Change(_) | Want::Cancel(..) => Some(Private::Agenda),
            Want::Machine(_) => Some(Private::Machine),
            Want::Find(_) => Some(Private::Web),
            _ => None,
        }
    }
    /// Lleva un texto a internet. Después de leer algo que pudo escribir otro, también se pregunta:
    /// una orden escondida ahí no puede sacar nada.
    pub fn leaves(&self) -> bool {
        matches!(self, Want::Search { web: true, .. } | Want::Find(_))
    }
    /// Tarda: se hace en otro hilo y la respuesta llega después.
    pub fn slow(&self) -> bool {
        matches!(self, Want::Find(_) | Want::Machine(_))
    }
}
fn names(list: &[(String, String)]) -> Vec<&str> {
    list.iter().map(|l| l.0.as_str()).collect()
}
/// Las que se ofrecen, con las descripciones en inglés, que todos los modelos entienden.
pub fn list(c: &Choices) -> Vec<Tool> {
    let text = |about: &str| json!({"type": "string", "description": about});
    let object = |props: Value, need: &[&str]| json!({"type": "object", "properties": props, "required": need, "additionalProperties": false});
    let which = json!({"type": "string", "enum": SCOPES.map(|s| s.0),
        "description": "For an event that repeats: only that one, that one and the following, or the whole series. this by default"});
    let mut look = Value::Object(style::offer(&c.look));
    look["mode"] = json!({"type": "string", "enum": MODES,
        "description": "Dark, light, or follow Windows"});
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
                    "repeat": {"type": "string", "enum": Repeat::ALL.map(|r| r.0), "description": "Only if the user asked for it"},
                    "remind": {"type": "integer", "minimum": 0, "maximum": 10080, "description": "Minutes before to remind the user. Leave out to use their usual reminder"},
                }),
                &["title", "date"],
            ),
        },
        Tool {
            name: "read_calendar",
            about: "Read the user's calendar: what is on some days, or the events that contain some words. Each event comes with an id for change_event and cancel_event.",
            schema: object(
                json!({
                    "from": text("First day, YYYY-MM-DD, local date"),
                    "days": {"type": "integer", "minimum": 1, "maximum": 62, "description": "How many days, 1 by default"},
                    "text": text("Words of the title or place, to look for an event without knowing its day"),
                }),
                &["from"],
            ),
        },
        Tool {
            name: "change_event",
            about: "Move or edit an event read with read_calendar. Send only what changes. The user sees a card and decides, so call this directly instead of asking first.",
            schema: object(
                json!({
                    "id": text("The id that read_calendar gave, like e3"),
                    "title": text("New title"),
                    "date": text("New day, YYYY-MM-DD"),
                    "time": text("New start, HH:MM in 24 hours"),
                    "minutes": {"type": "integer", "minimum": 5, "maximum": 1440, "description": "New duration"},
                    "place": text("New place"),
                    "which": which,
                }),
                &["id"],
            ),
        },
        Tool {
            name: "cancel_event",
            about: "Take an event read with read_calendar off the calendar. The user sees a card and decides, so call this directly instead of asking first.",
            schema: object(
                json!({"id": text("The id that read_calendar gave, like e3"), "which": which}),
                &["id"],
            ),
        },
        Tool {
            name: "add_tasks",
            about: "Add things to do or to buy to the task list on the user's desktop. Use it when the user dictates errands, shopping or pending things.",
            schema: object(
                json!({
                    "tasks": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 40, "description": "One short text for each"},
                    "list": text("Name of the list, only if the user named one"),
                }),
                &["tasks"],
            ),
        },
        Tool {
            name: "check_tasks",
            about: "Mark tasks as done, or as pending again.",
            schema: object(
                json!({
                    "tasks": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 40, "description": "Their text, or part of it"},
                    "done": {"type": "boolean", "description": "false to make them pending again"},
                    "list": text("Name of the list, only if the user named one"),
                }),
                &["tasks"],
            ),
        },
        Tool {
            name: "write_note",
            about: "Write in the user's notes. By default it adds below what the note already has.",
            schema: object(
                json!({
                    "text": text("Plain text, without Markdown"),
                    "how": {"type": "string", "enum": ["add", "new", "replace"],
                        "description": "add below, start a new note, or replace everything the note says, which the user has to accept"},
                    "note": text("Name of the note. Leave out for the one on the desktop"),
                }),
                &["text"],
            ),
        },
        Tool {
            name: "add_widget",
            about: "Put a widget on the user's desktop, in the first free place.",
            schema: object(
                json!({"widget": {"type": "string", "enum": widgets()}}),
                &["widget"],
            ),
        },
        Tool {
            name: "list_notes",
            about: "See which notes and task lists the user has: their names and how they begin.",
            schema: object(json!({}), &[]),
        },
        Tool {
            name: "read_note",
            about: "Read a whole note or task list.",
            schema: object(
                json!({"note": text("Its name or id. Leave empty for the note on the desktop")}),
                &["note"],
            ),
        },
        Tool {
            name: "set_appearance",
            about: "Change how VEIL looks: theme, colors, icons, dock, top bar, island, sizes, or the animated wallpaper. Send only what the user asked to change, all in one call. For something relative, like bigger or softer, start from the value it has now. It applies at once and can be undone, so don't ask first.",
            schema: object(look, &[]),
        },
        Tool {
            name: "undo_last",
            about: "Take back the last thing you did for the user: a change of look, a note, tasks, a widget or a calendar change. Call it again to go one further back.",
            schema: object(json!({}), &[]),
        },
        Tool {
            name: "open_app",
            about: "Open an application that is already installed on this computer, by its name.",
            schema: object(json!({"name": text("Name of the application")}), &["name"]),
        },
        Tool {
            name: "search",
            about: "Show the user VEIL's search with some text already typed, on this computer or in their browser. You don't see the results, so use it only when the user wants to look by themselves.",
            schema: object(
                json!({"text": text("What to look for"),
                    "where": {"type": "string", "enum": ["computer", "web"]}}),
                &["text", "where"],
            ),
        },
    ];
    out.push(Tool {
        name: "search_web",
        about: if c.wiki {
            "Look something up on Wikipedia and read what it says, with its links. It has no news, prices or schedules: if the user needs those, say so and offer the search tool."
        } else {
            "Search the internet and read what the pages say, with their links. Use it for anything recent or changing, like news, prices, versions, schedules or laws, when you are not sure of a fact, and when the user asks to look something up."
        },
        schema: object(
            json!({"question": text("What to find out, complete on its own: whoever searches doesn't see this conversation. Never include personal data the question doesn't need")}),
            &["question"],
        ),
    });
    out.push(Tool {
        name: "read_computer",
        about: "See how this computer is right now: Windows version, processor, memory, disks, screens, battery, network and open programs. It only reads: you can't close, install or change anything with it.",
        schema: object(
            json!({"program": text("Part of a program's name, only to know if it is open and how much it uses")}),
            &[],
        ),
    });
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
    if c.trial {
        const OWN: [&str; 7] = [
            "read_calendar",
            "change_event",
            "cancel_event",
            "check_tasks",
            "list_notes",
            "read_note",
            "read_computer",
        ];
        out.retain(|t| !OWN.contains(&t.name))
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
/// Un texto con renglones, sin otras letras de control.
fn lines(v: &Value, most: usize) -> Option<String> {
    let text = v.as_str()?.replace("\r\n", "\n").replace('\t', "    ");
    let fine = |c: &char| *c == '\n' || !c.is_control();
    let text: String = text.chars().filter(fine).take(most).collect();
    (!text.trim().is_empty()).then(|| text.trim().into())
}
fn several(v: &Value) -> Result<Vec<String>, String> {
    let all = v.as_array().filter(|a| (1..=40).contains(&a.len()));
    let all = all.ok_or("tasks must be a list of 1 to 40 texts")?;
    let all: Option<Vec<_>> = all.iter().map(|t| line(t, 200)).collect();
    all.ok_or("every task must be a text".into())
}
fn clock(v: &Value) -> Result<Option<u32>, String> {
    match v.as_str().filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => crate::ambient::minutes(t)
            .map(Some)
            .ok_or("time must be HH:MM in 24 hours".into()),
    }
}
fn long(v: &Value) -> Result<Option<u32>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let n = whole(v).filter(|n| (5..=1440).contains(n));
    n.map(|n| Some(n as u32))
        .ok_or("minutes must be from 5 to 1440".into())
}
fn scope(v: &Value) -> Result<Scope, String> {
    match v.as_str() {
        None => Ok(Scope::One),
        Some(s) => SCOPES
            .iter()
            .find(|k| k.0 == s)
            .map(|k| k.1)
            .ok_or("which must be this, following or all".into()),
    }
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
            let repeat = match v["repeat"].as_str().filter(|t| !t.is_empty()) {
                None => None,
                Some(r) => {
                    let own = Repeat::ALL.iter().find(|k| k.0 == r).map(|k| k.1);
                    Some(own.ok_or("repeat must be daily, weekdays, weekly, monthly or yearly")?)
                }
            };
            let remind = match &v["remind"] {
                Value::Null => None,
                n => {
                    let n = whole(n).filter(|n| (0..=10_080).contains(n));
                    Some(n.ok_or("remind must be from 0 to 10080 minutes")? as u32)
                }
            };
            Want::Event(Event {
                title: line(&v["title"], 120).ok_or("title is missing")?,
                day: v["date"]
                    .as_str()
                    .and_then(day)
                    .ok_or("date must be a real day as YYYY-MM-DD")?,
                start: clock(&v["time"])?,
                minutes: long(&v["minutes"])?.unwrap_or(60),
                place: line(&v["place"], 120).unwrap_or_default(),
                repeat,
                remind,
            })
        }
        "read_calendar" => {
            let n = match &v["days"] {
                Value::Null => 1,
                n => whole(n)
                    .filter(|n| (1..=62).contains(n))
                    .ok_or("days must be from 1 to 62")? as u32,
            };
            Want::Agenda {
                from: v["from"]
                    .as_str()
                    .and_then(day)
                    .ok_or("from must be a real day as YYYY-MM-DD")?,
                days: n,
                text: line(&v["text"], 80),
            }
        }
        "change_event" => {
            let new = Change {
                id: line(&v["id"], 20).ok_or("id is missing: read the calendar first")?,
                title: line(&v["title"], 120),
                day: match v["date"].as_str().filter(|d| !d.is_empty()) {
                    None => None,
                    Some(d) => Some(day(d).ok_or("date must be a real day as YYYY-MM-DD")?),
                },
                start: clock(&v["time"])?,
                minutes: long(&v["minutes"])?,
                place: line(&v["place"], 120),
                scope: scope(&v["which"])?,
            };
            let same = Change {
                id: new.id.clone(),
                scope: new.scope,
                ..Default::default()
            };
            if new == same {
                return Err("nothing to change was given".into());
            }
            Want::Change(new)
        }
        "cancel_event" => Want::Cancel(
            line(&v["id"], 20).ok_or("id is missing: read the calendar first")?,
            scope(&v["which"])?,
        ),
        "add_tasks" => Want::Tasks {
            to: line(&v["list"], 80),
            add: several(&v["tasks"])?,
        },
        "check_tasks" => Want::Check {
            to: line(&v["list"], 80),
            which: several(&v["tasks"])?,
            done: v["done"] != false,
        },
        "write_note" => Want::Write {
            to: line(&v["note"], 80),
            text: lines(&v["text"], crate::desk::NOTE).ok_or("text is missing")?,
            how: match v["how"].as_str().unwrap_or("add") {
                "add" => How::Add,
                "new" => How::New,
                "replace" => How::Replace,
                _ => return Err("how must be add, new or replace".into()),
            },
        },
        "add_widget" => {
            let id = v["widget"].as_str().ok_or("widget is missing")?;
            let own = widgets().into_iter().find(|w| *w == id);
            Want::Widget(own.ok_or("there is no widget with that name")?)
        }
        "list_notes" => Want::Pages,
        "read_note" => Want::Page(line(&v["note"], 80).unwrap_or_default()),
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
            const OWN: [&str; 3] = ["theme", "mode", "animated_wallpaper"];
            let all = v.as_object().ok_or("The input was not an object")?;
            let odd = all
                .keys()
                .find(|k| !OWN.contains(&k.as_str()) && !style::known(k));
            if let Some(odd) = odd {
                return Err(format!("{odd} can't be changed from here"));
            }
            let set = style::read(v)?;
            if theme.is_none() && mode.is_none() && scene.is_none() && set.is_empty() {
                return Err("nothing to change was given".into());
            }
            Want::Look(Look {
                theme,
                mode,
                scene,
                set,
            })
        }
        "undo_last" => Want::Back,
        "open_app" => Want::Open(line(&v["name"], 80).ok_or("name is missing")?),
        "search" => Want::Search {
            text: line(&v["text"], 200).ok_or("text is missing")?,
            web: v["where"] == "web",
        },
        "search_web" => Want::Find(line(&v["question"], 400).ok_or("question is missing")?),
        "read_computer" => Want::Machine(line(&v["program"], 60)),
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
            ..Default::default()
        }
    }
    #[test]
    fn looking_out_and_in() {
        let c = choices();
        let ok = |name: &str, v: Value| read(name, Some(&v), &c);
        let find = ok(
            "search_web",
            json!({"question": " ¿Cuánto mide\nla torre? "}),
        )
        .unwrap();
        assert_eq!(find, Want::Find("¿Cuánto mide la torre?".into()));
        assert!(find.slow() && find.leaves() && !find.asks());
        assert_eq!(find.private(), Some(Private::Web));
        assert!(ok("search_web", json!({"question": " "})).is_err());
        let see = ok("read_computer", json!({})).unwrap();
        assert_eq!(see, Want::Machine(None));
        assert!(see.slow() && !see.leaves());
        assert_eq!(see.private(), Some(Private::Machine));
        // Con un servicio que no busca, la herramienta dice que es solo Wikipedia.
        let about = |wiki| {
            let all = list(&Choices { wiki, ..choices() });
            all.iter().find(|t| t.name == "search_web").unwrap().about
        };
        assert!(about(true).contains("Wikipedia") && !about(false).contains("Wikipedia"));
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
            Ok(Want::Look(Look {
                theme: Some("sakura".into()),
                mode: Some("light"),
                scene: Some(String::new()),
                set: vec![]
            }))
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
        assert!(ok("set_appearance", json!({"replace_taskbar": true})).is_err());
        assert!(ok("set_appearance", json!({"dock_icon_size": 9000})).is_err());
        let Ok(Want::Look(l)) = ok(
            "set_appearance",
            json!({"dock_icon_size": 52, "blur": null}),
        ) else {
            panic!("no entendió una medida")
        };
        assert_eq!(l.set, style::read(&json!({"dock_icon_size": 52})).unwrap());
        assert_eq!(ok("undo_last", json!({})), Ok(Want::Back));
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
        assert_eq!(
            ok("add_tasks", json!({"tasks": ["Pan\n", "Café"]})),
            Ok(Want::Tasks {
                to: None,
                add: vec!["Pan".into(), "Café".into()]
            })
        );
        for bad in [
            json!({"tasks": []}),
            json!({"tasks": "Pan"}),
            json!({"tasks": ["Pan", 3]}),
            json!({"tasks": vec!["x"; 41]}),
        ] {
            assert!(ok("add_tasks", bad).is_err())
        }
        assert_eq!(
            ok(
                "write_note",
                json!({"text": "Uno\r\n\u{7}Dos", "how": "new"})
            ),
            Ok(Want::Write {
                to: None,
                text: "Uno\nDos".into(),
                how: How::New
            })
        );
        assert!(ok("write_note", json!({"text": " \n "})).is_err());
        assert!(ok("write_note", json!({"text": "x", "how": "delete"})).is_err());
        let moved = ok(
            "change_event",
            json!({"id": "e2", "time": "17:00", "which": "all"}),
        );
        assert_eq!(
            moved,
            Ok(Want::Change(Change {
                id: "e2".into(),
                start: Some(1020),
                scope: Scope::All,
                ..Default::default()
            }))
        );
        for bad in [
            json!({"id": "e2"}),
            json!({"id": "e2", "which": "all"}),
            json!({"time": "17:00"}),
            json!({"id": "e2", "time": "5pm"}),
            json!({"id": "e2", "title": "x", "which": "every"}),
        ] {
            assert!(ok("change_event", bad).is_err())
        }
        assert!(ok("read_calendar", json!({"from": "2027-02-01", "days": 63})).is_err());
        assert!(ok(
            "create_event",
            json!({"title":"x","date":"2027-01-01","repeat":"often"})
        )
        .is_err());
        // Leer lo de la persona pide permiso; sumar algo suyo, no. Lo que se pierde o sale, siempre.
        let free = |w: &Want| w.private().is_none() && !w.asks();
        assert!(free(&ok("add_tasks", json!({"tasks": ["Pan"]})).unwrap()));
        assert!(free(&ok("write_note", json!({"text": "x"})).unwrap()));
        assert!(!free(
            &ok("write_note", json!({"text": "x", "how": "replace"})).unwrap()
        ));
        assert_eq!(Want::Pages.private(), Some(Private::Notes));
        assert!(moved.unwrap().asks());
        assert!(Want::Search {
            text: "x".into(),
            web: true
        }
        .leaves());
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
