//! Widgets del escritorio: qué hay, dónde va cada uno y qué se elige de él. Las ventanas están en
//! `desk/live.rs`. Se dibujan con `Canvas`: ninguno abre un navegador, salvo la escena.
pub mod art;
mod bin;
mod buttons;
mod calendar;
mod climate;
mod clock;
mod cooker;
mod count;
pub mod craft;
mod deck;
mod edit;
mod gauges;
pub mod grid;
mod habits;
mod kept;
mod links;
mod live;
pub mod load;
mod lunar;
mod music;
mod notes;
mod orders;
mod ornament;
pub mod pages;
mod pet;
mod photos;
mod plans;
mod power;
mod quote;
mod scenery;
mod sheet;
#[cfg(debug_assertions)]
mod show;
mod system;
mod tasks;
pub mod text;
pub mod thumbs;
mod volume;
mod watch;
mod world;
/// Letras que entran en una nota.
pub use text::LIMIT as NOTE;

use crate::{
    draw::{Cache, Canvas},
    media,
    panel::Do,
    scene::{Item, Opt},
    Action, Config, Theme,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
    time::Duration,
};
use toml::Value;
use windows_sys::Win32::Foundation::SYSTEMTIME;

pub use clock::{day_name, fit, long_date, month_name, short_date};
pub use count::{Count, Dial, Turn};
#[cfg(debug_assertions)]
pub use live::under;
pub use live::{Desk, SAVE, TICK};
pub use notes::folder as notes_folder;
pub use notes::list as notes;
pub use notes::taken as note_taken;
pub use sheet::{fresh as fresh_note, usual as usual_note, Sheet};
pub use text::{line_of, Go, Text};

pub type Values = BTreeMap<String, Value>;
type Area = [i32; 4];
/// Tope de widgets: cada uno es una ventana.
const MOST: usize = 40;
const SIZES: [&str; 3] = ["small", "medium", "large"];

/// Un widget puesto, como se guarda en `[[desk]]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub id: String,
    pub kind: String,
    /// Identificador estable de la pantalla. Vacío es la del dock.
    #[serde(default)]
    pub screen: String,
    #[serde(default)]
    pub cell: [i32; 2],
    /// `small`, `medium` o `large`. La escena usa celdas: `4x3`.
    #[serde(default = "medium")]
    pub size: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: Values,
}
fn medium() -> String {
    "medium".into()
}
/// «4x3» en celdas.
fn free_size(text: &str) -> Option<[i32; 2]> {
    let (w, h) = text.split_once('x')?;
    let size = [w.parse().ok()?, h.parse().ok()?];
    let fits = (2..=16).contains(&size[0]) && (1..=10).contains(&size[1]);
    fits.then_some(size)
}
impl Spot {
    pub fn valid(&self) -> bool {
        crate::scene::name(&self.id)
            && crate::scene::name(&self.kind)
            && self.cell.iter().all(|v| (0..=200).contains(v))
            && (SIZES.contains(&self.size.as_str()) || free_size(&self.size).is_some())
            && self.options.len() <= 20
    }
    /// Celdas que ocupa. Con un tamaño que ese widget no tiene, el más parecido.
    pub fn cells(&self) -> [i32; 2] {
        let Some(kind) = find(&self.kind) else {
            return [2, 1];
        };
        if kind.sizes.is_empty() {
            return free_size(&self.size).unwrap_or([4, 3]);
        }
        let i = SIZES.iter().position(|s| *s == self.size).unwrap_or(1);
        kind.sizes[i.min(kind.sizes.len() - 1)]
    }
    /// El tamaño siguiente o el anterior. Una escena crece de a una celda.
    pub fn resized(&self, by: [i32; 2]) -> String {
        let Some(kind) = find(&self.kind) else {
            return self.size.clone();
        };
        if kind.sizes.is_empty() {
            let [w, h] = self.cells();
            let (w, h) = ((w + by[0]).clamp(2, 16), (h + by[1]).clamp(1, 10));
            return format!("{w}x{h}");
        }
        let last = kind.sizes.len() as i32 - 1;
        let now = kind.sizes.iter().position(|s| *s == self.cells());
        let next = (now.unwrap_or(0) as i32 + by[0] + by[1]).clamp(0, last);
        SIZES[next as usize].into()
    }
    /// Tamaño de este widget que más se acerca a estas celdas.
    pub fn sized_like(&self, [w, h]: [i32; 2]) -> String {
        let Some(kind) = find(&self.kind) else {
            return self.size.clone();
        };
        if kind.sizes.is_empty() {
            return format!("{}x{}", w.clamp(2, 16), h.clamp(1, 10));
        }
        let far = |s: &[i32; 2]| (s[0] - w).pow(2) + (s[1] - h).pow(2);
        let best = (0..kind.sizes.len()).min_by_key(|i| far(&kind.sizes[*i]));
        SIZES[best.unwrap_or(0)].into()
    }
    /// Lo elegido o, si falta o no sirve, lo de fábrica.
    pub fn value(&self, o: &Opt) -> Value {
        let own = self.options.get(&o.id);
        own.and_then(|v| accept(o, v))
            .or_else(|| accept(o, &o.value))
            .unwrap_or_else(|| o.value.clone())
    }
    /// Guarda una opción. La de fábrica no ocupa lugar en el archivo.
    pub fn put(&mut self, o: &Opt, v: &Value) {
        let Some(v) = accept(o, v) else { return };
        if accept(o, &o.value).as_ref() == Some(&v) {
            self.options.remove(&o.id);
        } else {
            self.options.insert(o.id.clone(), v);
        }
    }
    pub fn all(&self) -> Values {
        let list = options(&self.kind);
        list.iter().map(|o| (o.id.clone(), self.value(o))).collect()
    }
}
pub fn valid(list: &[Spot]) -> bool {
    list.len() <= MOST
        && list
            .iter()
            .enumerate()
            .all(|(i, s)| s.valid() && !list[..i].iter().any(|o| o.id == s.id))
}
/// Un identificador que no use nadie: `clock`, `clock2`, `clock3`…
pub fn fresh_id(list: &[Spot], kind: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|n| match n {
            1 => kind.to_owned(),
            n => format!("{kind}{n}"),
        })
        .find(|id| !list.iter().any(|s| s.id == *id) && !taken(id))
        .unwrap_or_default()
}

pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub about: &'static str,
    /// En celdas, de menor a mayor. Vacío: el que se quiera.
    pub sizes: &'static [[i32; 2]],
    /// En qué estante de la galería va.
    pub group: Group,
    options: fn() -> Vec<Opt>,
    make: fn(&Spot) -> Box<dyn Widget>,
    /// Diseños que son un objeto entero: no llevan placa de cristal detrás.
    objects: &'static [&'static str],
    /// Con qué opciones se agrega uno nuevo. Los que ya estaban siguen como estaban.
    fresh: &'static [(&'static str, &'static str)],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Time,
    Day,
    Machine,
    Joy,
}
impl Group {
    pub const ALL: [Self; 4] = [Self::Time, Self::Day, Self::Machine, Self::Joy];
    pub fn name(self) -> &'static str {
        match self {
            Self::Time => tr!("Tiempo"),
            Self::Day => tr!("El día"),
            Self::Machine => tr!("El equipo"),
            Self::Joy => tr!("Por gusto"),
        }
    }
    pub fn kinds(self) -> Vec<&'static Kind> {
        KINDS.iter().filter(|k| k.group == self).collect()
    }
}
/// Si con estas opciones es un objeto y no una placa.
pub fn object(kind: &str, values: &Values) -> bool {
    let text = |id: &str| values.get(id).and_then(Value::as_str).unwrap_or("");
    // Un temporizador no tiene hojas que arrancar.
    let fits = kind != "count" || text("mode") == "date";
    fits && find(kind).is_some_and(|k| k.objects.contains(&text("design")))
}
/// Por qué una opción no cambia nada con lo que hay elegido. Se muestra apagada, con el motivo.
pub fn idle(kind: &str, id: &str, values: &Values) -> Option<&'static str> {
    let text = |id: &str| values.get(id).and_then(Value::as_str).unwrap_or("");
    let design = text("design");
    let other = Some(tr!("El diseño elegido no lo usa"));
    match (kind, id) {
        (_, "back") if object(kind, values) => other,
        ("clock", "stuff") if !matches!(design, "dial" | "flap" | "lcd" | "nixie") => other,
        ("clock", "face") if !matches!(design, "dial" | "lcd") => other,
        ("clock", "sweep") if design != "dial" => other,
        ("clock", "seconds") if matches!(design, "words" | "nixie" | "huge" | "stack") => other,
        ("music", "stuff") if !matches!(design, "vinyl" | "tape") => other,
        ("system", "stuff") if design != "gauges" => other,
        ("notes", "color") if design == "flat" => other,
        ("tasks", "color") if design == "flat" => other,
        ("photos", "stuff") if design != "frame" => other,
        ("quote", "color") if design == "flat" => other,
        ("count", "design") if text("mode") != "date" => Some(tr!("Solo con una fecha")),
        ("count", "minutes") if text("mode") != "timer" => Some(tr!("Solo en el temporizador")),
        ("count", "work" | "rest") if text("mode") != "pomodoro" => {
            Some(tr!("Solo en el pomodoro"))
        }
        ("count", "date") if text("mode") != "date" => Some(tr!("Solo con una fecha")),
        ("count", "sound") if text("mode") == "date" => Some(tr!("Una fecha no suena")),
        _ => None,
    }
}
/// Un widget nuevo, con el diseño con que se lo ofrece.
pub fn offered(kind: &str) -> Spot {
    let mut spot = sample(kind);
    let list = options(kind);
    for (id, v) in find(kind).map_or(&[][..], |k| k.fresh) {
        if let Some(o) = list.iter().find(|o| o.id == *id) {
            spot.put(o, &(*v).into())
        }
    }
    spot
}
/// De qué está hecho el cuerpo. De fábrica, lo que mejor le queda a cada diseño.
fn stuff() -> Opt {
    choice(
        "stuff",
        tr!("Material"),
        &[
            ("auto", tr!("Del diseño")),
            ("matte", tr!("Esmalte")),
            ("steel", tr!("Acero")),
            ("walnut", tr!("Nogal")),
            ("oak", tr!("Roble")),
            ("tint", tr!("Acento")),
        ],
    )
}
pub static KINDS: [Kind; 23] = [
    Kind {
        id: "clock",
        name: "Reloj",
        icon: "\u{e823}",
        about: "De agujas, de fichas, de cristal líquido o de válvulas",
        sizes: &[[1, 1], [2, 1], [4, 2]],
        group: Group::Time,
        options: clock::options,
        make: |_| Box::<clock::Clock>::default(),
        objects: &["dial", "flap", "lcd", "nixie"],
        fresh: &[("design", "dial")],
    },
    Kind {
        id: "calendar",
        name: "Calendario",
        icon: "\u{e787}",
        about: "El mes, con hoy marcado",
        sizes: &[[2, 2]],
        group: Group::Time,
        options: calendar::options,
        make: |_| Box::<calendar::Calendar>::default(),
        objects: &[],
        fresh: &[],
    },
    Kind {
        id: "music",
        name: "Música",
        icon: "\u{e8d6}",
        about: "Un tocadiscos, un casete o una tapa grande",
        sizes: &[[2, 1], [2, 2], [4, 1]],
        group: Group::Joy,
        options: music::options,
        make: |_| Box::<music::Music>::default(),
        objects: &["vinyl", "tape", "cover"],
        fresh: &[("design", "vinyl")],
    },
    Kind {
        id: "system",
        name: "Sistema",
        icon: "\u{e9d9}",
        about: "Procesador, memoria, disco y red",
        sizes: &[[2, 1], [2, 2], [4, 2]],
        group: Group::Machine,
        options: system::options,
        make: |_| Box::<system::Load>::default(),
        objects: &["gauges", "rings"],
        fresh: &[("design", "gauges")],
    },
    Kind {
        id: "battery",
        name: "Batería",
        icon: "\u{e83f}",
        about: "Carga y tiempo que queda",
        sizes: &[[1, 1], [2, 1]],
        group: Group::Machine,
        options: power::options,
        make: |_| Box::<power::Battery>::default(),
        objects: &["cell"],
        fresh: &[("design", "cell")],
    },
    Kind {
        id: "notes",
        name: "Notas",
        icon: "\u{e70b}",
        about: "Un papel de color o un cuaderno, en un archivo tuyo",
        sizes: &[[2, 2], [4, 2]],
        group: Group::Day,
        options: notes::options,
        make: |s| Box::new(notes::Notes::open(notes::path(s))),
        objects: &["sticky", "book"],
        fresh: &[("design", "sticky")],
    },
    Kind {
        id: "tasks",
        name: "Tareas",
        icon: "\u{e9d5}",
        about: "Una libreta para marcar y ordenar",
        sizes: &[[2, 2], [2, 4]],
        group: Group::Day,
        options: tasks::options,
        make: |s| Box::new(tasks::Tasks::open(notes::path(s))),
        objects: &["pad"],
        fresh: &[("design", "pad")],
    },
    Kind {
        id: "links",
        name: "Accesos",
        icon: "\u{e71b}",
        about: "Aplicaciones, archivos y carpetas",
        sizes: &[[2, 1], [4, 1]],
        group: Group::Machine,
        options: links::options,
        make: |_| Box::new(links::Links),
        objects: &[],
        fresh: &[],
    },
    Kind {
        id: "photos",
        name: "Fotos",
        icon: "\u{eb9f}",
        about: "Las de una carpeta, enmarcadas o en una pila",
        sizes: &[[2, 2], [4, 2]],
        group: Group::Joy,
        options: photos::options,
        make: |_| Box::<photos::Photos>::default(),
        objects: &["polaroid", "frame", "stack"],
        fresh: &[("design", "polaroid")],
    },
    Kind {
        id: "count",
        name: "Cuenta atrás",
        icon: "\u{e916}",
        about: "Un temporizador, o los días hasta una fecha",
        sizes: &[[2, 1]],
        group: Group::Time,
        options: count::options,
        make: |_| Box::<count::Count>::default(),
        objects: &["sheet"],
        fresh: &[("design", "sheet")],
    },
    Kind {
        id: "scene",
        name: "Escena",
        icon: "\u{e8b2}",
        about: "Una escena de Fondos en un recuadro",
        sizes: &[],
        group: Group::Joy,
        options: scenery::options,
        make: |_| Box::new(scenery::Scenery),
        objects: &[],
        fresh: &[],
    },
    Kind {
        id: "weather",
        name: "Clima",
        icon: "\u{e706}",
        about: "El cielo de tu ciudad, las horas y la semana",
        sizes: &[[2, 1], [2, 2], [4, 2]],
        group: Group::Day,
        options: climate::options,
        make: |_| Box::<climate::Climate>::default(),
        objects: &["window"],
        fresh: &[],
    },
    Kind {
        id: "agenda",
        name: "Agenda",
        icon: "\u{e8bf}",
        about: "Lo próximo de tus calendarios",
        sizes: &[[2, 2], [4, 2], [2, 4]],
        group: Group::Day,
        options: plans::options,
        make: |_| Box::<plans::Plans>::default(),
        objects: &["paper"],
        fresh: &[],
    },
    Kind {
        id: "world",
        name: "Relojes del mundo",
        icon: "\u{e774}",
        about: "La hora en otras ciudades",
        sizes: &[[2, 1], [4, 1], [4, 2]],
        group: Group::Time,
        options: world::options,
        make: |_| Box::<world::World>::default(),
        objects: &["wall"],
        fresh: &[],
    },
    Kind {
        id: "moon",
        name: "Luna",
        icon: "\u{e708}",
        about: "La fase de esta noche y las que vienen",
        sizes: &[[1, 1], [2, 2], [4, 2]],
        group: Group::Time,
        options: lunar::options,
        make: |_| Box::<lunar::Lunar>::default(),
        objects: &["sky"],
        fresh: &[],
    },
    Kind {
        id: "habits",
        name: "Hábito",
        icon: "\u{e73e}",
        about: "Un cuadrito por día y tu racha",
        sizes: &[[2, 1], [2, 2], [4, 2]],
        group: Group::Day,
        options: habits::options,
        make: |s| Box::new(habits::Habits::open(habits::path(s))),
        objects: &["board"],
        fresh: &[],
    },
    Kind {
        id: "pomodoro",
        name: "Pomodoro",
        icon: "\u{e823}",
        about: "Un temporizador de cocina: girá la perilla",
        sizes: &[[2, 2]],
        group: Group::Time,
        options: cooker::options,
        make: |_| Box::<cooker::Cooker>::default(),
        objects: &["cooker"],
        fresh: &[],
    },
    Kind {
        id: "quote",
        name: "Frase del día",
        icon: "\u{e8bd}",
        about: "Una frase por día, de tu lista o de la nuestra",
        sizes: &[[2, 1], [2, 2], [4, 1]],
        group: Group::Joy,
        options: quote::options,
        make: |_| Box::<quote::Quote>::default(),
        objects: &["card"],
        fresh: &[],
    },
    Kind {
        id: "pet",
        name: "Mascota",
        icon: "\u{eb68}",
        about: "Un gatito o un conejo que duerme, camina y escucha música",
        sizes: &[[2, 1], [2, 2], [4, 2]],
        group: Group::Joy,
        options: pet::options,
        make: |_| Box::<pet::Pet>::default(),
        objects: &[""],
        fresh: &[],
    },
    Kind {
        id: "buttons",
        name: "Botones",
        icon: "\u{e765}",
        about: "Una botonera con las acciones que elijas",
        sizes: &[[2, 1], [2, 2], [4, 1]],
        group: Group::Machine,
        options: buttons::options,
        make: |_| Box::<buttons::Buttons>::default(),
        objects: &["pad"],
        fresh: &[],
    },
    Kind {
        id: "volume",
        name: "Volumen",
        icon: "\u{e767}",
        about: "Una perilla de verdad",
        sizes: &[[1, 1], [2, 2]],
        group: Group::Machine,
        options: volume::options,
        make: |_| Box::<volume::Volume>::default(),
        objects: &["knob"],
        fresh: &[],
    },
    Kind {
        id: "bin",
        name: "Papelera",
        icon: "\u{e74d}",
        about: "Cuánto hay y vaciarla, con aviso",
        sizes: &[[1, 1], [2, 2]],
        group: Group::Machine,
        options: bin::options,
        make: |_| Box::<bin::Bin>::default(),
        objects: &[""],
        fresh: &[],
    },
    Kind {
        id: "ornament",
        name: "Adorno",
        icon: "\u{e734}",
        about: "Cinta, flores, corazones o estrellas",
        sizes: &[[1, 1], [2, 1], [4, 1]],
        group: Group::Joy,
        options: ornament::options,
        make: |_| Box::<ornament::Ornament>::default(),
        objects: &[""],
        fresh: &[],
    },
];
pub fn find(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}
/// Opciones propias y, al final, el fondo, que es de todos.
pub fn options(kind: &str) -> Vec<Opt> {
    let Some(k) = find(kind) else {
        return vec![];
    };
    let mut out = (k.options)();
    // Una foto y una escena ocupan todo su lugar, y hay objetos que nunca llevan placa.
    if !matches!(kind, "photos" | "scene") && k.objects != [""] {
        out.push(choice(
            "back",
            tr!("Fondo"),
            &[
                ("glass", tr!("Cristal")),
                ("solid", tr!("Placa")),
                ("text", tr!("Solo texto")),
            ],
        ))
    }
    out
}
fn option(id: &str, label: &str, kind: &str, value: Value) -> Opt {
    Opt {
        id: id.into(),
        label: label.into(),
        kind: kind.into(),
        min: 0.,
        max: 100.,
        step: 1.,
        items: vec![],
        value,
    }
}
fn choice(id: &str, label: &str, items: &[(&str, &str)]) -> Opt {
    let mut o = option(id, label, "choice", items[0].0.into());
    o.items = items
        .iter()
        .map(|(value, label)| Item {
            value: (*value).into(),
            label: (*label).into(),
        })
        .collect();
    o
}
fn toggle(id: &str, label: &str, on: bool) -> Opt {
    option(id, label, "toggle", on.into())
}
fn range(id: &str, label: &str, [min, max]: [f64; 2], usual: f64) -> Opt {
    let mut o = option(id, label, "range", usual.into());
    (o.min, o.max) = (min, max);
    o
}
/// Fecha «2027-01-31» en días desde el año 0, para restar.
pub fn day(text: &str) -> Option<i32> {
    let mut parts = text.trim().splitn(3, '-').map(|p| p.parse::<i32>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1970..=9999).contains(&y) || !(1..=12).contains(&m) {
        return None;
    }
    let (_, _, days, _) = crate::system::month(y, m, 0);
    (1..=days).contains(&d).then(|| days_to(y, m, d))
}
fn days_to(y: i32, m: i32, d: i32) -> i32 {
    // El año empieza en marzo: el día de más queda al final.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + d
}
/// Como `Opt::accept`, con los tipos que solo tienen los widgets.
fn accept(o: &Opt, v: &Value) -> Option<Value> {
    let local = |p: &str| Path::new(p).is_absolute();
    match o.kind.as_str() {
        "folder" => {
            let path = v.as_str()?;
            (path.is_empty() || local(path)).then(|| path.into())
        }
        "date" => {
            let text = v.as_str()?.trim();
            (text.is_empty() || day(text).is_some()).then(|| text.into())
        }
        "zone" => {
            let key = v.as_str()?;
            (key.is_empty() || crate::system::zone_time(key).is_some()).then(|| key.into())
        }
        "note" | "scene" => {
            let id = v.as_str()?;
            (id.is_empty() || crate::scene::name(id)).then(|| id.into())
        }
        "action" => {
            let id = v.as_str()?;
            (id.is_empty() || crate::catalog::action(id).is_some()).then(|| id.into())
        }
        "links" => {
            let list = v.as_array()?;
            let kept = list.iter().filter_map(|v| v.as_str());
            let kept = kept.filter(|p| local(p) || crate::apps::pinnable(p));
            Some(Value::Array(
                kept.take(links::MOST).map(Into::into).collect(),
            ))
        }
        _ => o.accept(v),
    }
}

/// Minutos desde un día fijo, en hora local.
pub fn minute(t: &SYSTEMTIME) -> i64 {
    let day = i64::from(days_to(t.wYear.into(), t.wMonth.into(), t.wDay.into()));
    day * 1440 + i64::from(t.wHour) * 60 + i64::from(t.wMinute)
}
/// Lo escrito en una nota, o en la primera si no se dice cuál.
pub fn read_note(id: &str) -> String {
    let id = Some(id.to_owned()).filter(|id| !id.is_empty());
    let Some(id) = id.or_else(|| notes().into_iter().next()) else {
        return String::new();
    };
    notes::Paged::open(notes::folder().join(format!("{id}.txt"))).1
}
/// Un widget de muestra, con su propio nombre como identificador.
pub fn sample(kind: &str) -> Spot {
    Spot {
        id: kind.into(),
        kind: kind.into(),
        screen: String::new(),
        cell: [0, 0],
        size: medium(),
        options: Default::default(),
    }
}
/// Batería: cuánto queda, si está enchufado y por cuánto tiempo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Charge {
    /// Sin batería, nada.
    pub percent: Option<u8>,
    pub plugged: bool,
    /// Segundos que quedan, según Windows.
    pub left: Option<u32>,
}
/// Todo lo que un widget puede mirar para dibujarse.
pub struct Data<'a> {
    pub c: &'a Config,
    pub now: SYSTEMTIME,
    /// Tamaño en celdas.
    pub cells: [i32; 2],
    pub options: &'a Values,
    pub song: Option<&'a media::Session>,
    pub load: &'a VecDeque<load::Sample>,
    pub charge: Charge,
    /// Se está escribiendo en él.
    pub typing: bool,
    /// Con ahorro de energía nada se mueve más de una vez por minuto.
    pub calm: bool,
    /// Su escena está en marcha detrás.
    pub live: bool,
    pub out: &'a Outside,
}
/// Lo que viene de otras partes de VEIL.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outside {
    pub weather: Option<crate::weather::Report>,
    /// De cuándo es ese pronóstico, si no se pudo renovar.
    pub stale: Option<i64>,
    pub agenda: Vec<crate::agenda::Happening>,
    /// Volumen general y si está callado.
    pub volume: Option<(u8, bool)>,
    /// Lo que hay en la Papelera: cuántas cosas y cuántos bytes.
    pub bin: Option<(i64, i64)>,
}
impl Outside {
    /// De mentira, para las vistas previas y las pruebas.
    pub fn sample() -> Self {
        let now = crate::ambient::unix();
        let soon = (now / 3600 + 1) * 3600;
        let event = |id: &str, title: &str, place: &str, at: i64, long: i64, color| {
            crate::agenda::Happening {
                id: id.into(),
                title: title.into(),
                place: place.into(),
                start: at,
                end: at + long,
                color,
                ..Default::default()
            }
        };
        Self {
            weather: Some(crate::weather::Report::sample(now)),
            stale: None,
            agenda: vec![
                event("1", tr!("Café con Ana"), "", soon, 3600, 0xff4f_9cf0),
                event("2", tr!("Dentista"), "", soon + 7200, 1800, 0xfff0_6a6a),
                event(
                    "3",
                    tr!("Clase de cerámica"),
                    tr!("Taller"),
                    soon + 86_400,
                    7200,
                    0xff56_b98a,
                ),
                event(
                    "4",
                    tr!("Cumple de Leo"),
                    "",
                    soon + 3 * 86_400,
                    0,
                    0xffe7_a93c,
                ),
            ],
            volume: Some((62, false)),
            bin: Some((14, 38 << 20)),
        }
    }
}
impl Data<'_> {
    /// Se puede mover algo: ni ahorro de energía ni animaciones apagadas.
    pub fn moves(&self) -> bool {
        !self.calm && crate::motion::allowed(self.c)
    }
    /// Milisegundos del día, para lo que gira parejo.
    pub fn millis(&self) -> i64 {
        let t = &self.now;
        (i64::from(t.wHour) * 3600 + i64::from(t.wMinute) * 60 + i64::from(t.wSecond)) * 1000
            + i64::from(t.wMilliseconds)
    }
    pub fn text(&self, id: &str) -> &str {
        self.options.get(id).and_then(Value::as_str).unwrap_or("")
    }
    pub fn on(&self, id: &str) -> bool {
        self.options.get(id).and_then(Value::as_bool) == Some(true)
    }
    pub fn number(&self, id: &str) -> f64 {
        let v = self.options.get(id);
        v.and_then(Value::as_float).unwrap_or_default()
    }
}
/// Lo que hace un clic en una parte del widget.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Run(Action),
    /// Lo resuelve el propio widget.
    Own(u32),
    /// Abre sus opciones.
    Options,
    /// En la placa de uno que falló.
    Retry,
    Remove,
}
/// Lo que pide un widget después de atender un clic o una tecla.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Reply {
    #[default]
    None,
    Redraw,
    /// Cambió algo que hay que guardar.
    Changed,
    /// Quiere el teclado.
    Type,
    /// Terminó de escribir.
    Done,
    Copy(String),
    Cut(String),
    Paste,
    /// Algo que resuelve VEIL.
    Run(Action),
    /// Volumen general, de 0 a 1.
    Level(f32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down,
    Drag,
    Up,
    /// Otra ventana se quedó con el puntero.
    Lost,
}
/// Tecla con lo que se mantiene apretado.
#[derive(Clone, Copy, Debug, Default)]
pub struct Key {
    pub code: u16,
    pub shift: bool,
    pub ctrl: bool,
}
/// Un widget. El tipo, los tamaños y las opciones están en `KINDS`.
pub trait Widget {
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String>;
    /// Cada cuánto se vuelve a dibujar solo, en hora justa. Nada: solo si algo cambia.
    fn every(&self, _: &Data) -> Option<Duration> {
        None
    }
    fn press(&mut self, _: u32, _: &Data) -> Reply {
        Reply::None
    }
    /// El puntero, antes que las partes sensibles. Si al apretar contesta algo, se queda con él
    /// hasta que se suelte.
    fn touch(&mut self, _: Touch, _at: [i32; 2]) -> Reply {
        Reply::None
    }
    fn wheel(&mut self, _: i32) -> Reply {
        Reply::None
    }
    fn key(&mut self, _: Key) -> Reply {
        Reply::None
    }
    fn letter(&mut self, _: char) -> Reply {
        Reply::None
    }
    fn paste(&mut self, _: &str) -> Reply {
        Reply::None
    }
    fn cut(&mut self) -> Reply {
        Reply::None
    }
    /// Dejó de escribirse en él.
    fn leave(&mut self) {}
    /// Otro lugar pudo haber cambiado su archivo.
    fn reread(&mut self) {}
    /// Escribe lo pendiente. Se llama medio segundo después de un cambio, al bloquear y al salir.
    fn flush(&mut self) {}
    /// Cuándo hay que avisar algo, aunque el widget esté tapado.
    fn alarm(&self) -> Option<std::time::Instant> {
        None
    }
    /// Llegó la hora: qué decir y si suena.
    fn ring(&mut self) -> Option<(String, bool)> {
        None
    }
    /// Contenido de muestra, para la galería. No se guarda.
    fn dress(&mut self) {}
    /// Llegó algo de un hilo. Devuelve si hay que dibujarlo.
    fn settle(&mut self) -> bool {
        false
    }
}
/// Donde dibuja un widget, en unidades.
pub struct Paper<'a> {
    pub b: &'a Canvas,
    pub t: &'a Theme,
    pub w: i32,
    pub h: i32,
    /// Ventana del dock, a la que avisan los hilos.
    pub dock: isize,
    pub icons: &'a mut Cache,
    hits: &'a mut Vec<(Area, String, Act)>,
    over: Option<Area>,
}
impl Paper<'_> {
    /// Parte sensible, con realce al pasar por encima.
    pub fn target(&mut self, area: Area, r: i32, name: &str, act: Act) {
        let [x, y, w, h] = area;
        if self.over == Some(area) {
            self.b.rect(x, y, w, h, r, self.t.soft(0.12))
        }
        self.hits.push((area, name.into(), act))
    }
    pub fn button(&mut self, area: Area, icon: &str, size: i32, name: &str, act: Act) {
        self.target(area, self.t.inner.min(area[3] / 2), name, act);
        self.b.glyph(icon, area, size, self.t.fg)
    }
    /// Un mensaje en el medio, para cuando no hay nada que mostrar.
    pub fn note(&self, text: &str, icon: &str) {
        let (b, t, mid) = (self.b, self.t, self.h / 2);
        if self.h > 120 {
            b.glyph(icon, [0, mid - 46, self.w, 40], 26, t.muted);
            b.text(
                text,
                [10, mid + 2, self.w - 20, 26],
                13,
                t.muted,
                false,
                true,
            )
        } else {
            b.text(text, [10, 0, self.w - 20, self.h], 13, t.muted, false, true)
        }
    }
}
/// Colores para un texto suelto: el rol que más contrasta con lo que hay detrás.
pub fn loose(t: &Theme, behind: u32) -> Theme {
    use crate::theme::{mix, ratio};
    let mut out = t.clone();
    if ratio(t.fg, behind) < ratio(t.bg, behind) {
        (out.fg, out.bg) = (t.bg | 0xff00_0000, t.fg)
    }
    // Sin placa no hay color propio detrás: los tonos intermedios parten de lo que se ve.
    out.muted = mix(behind, out.fg, 0.86);
    if ratio(t.accent, behind) < 3. {
        out.accent = mix(t.accent, out.fg, 0.55)
    }
    if ratio(out.accent, behind) < 3. {
        out.accent = out.fg
    }
    out.glass = true;
    out
}

/// Qué widget va en qué celda de cada pantalla: índice en la lista, pantalla y celda.
/// Los de una pantalla que no está pasan a la del dock, detrás de los suyos, sin perder su lugar.
pub fn spread(
    list: &[Spot],
    screens: &[(String, grid::Grid)],
    main: usize,
) -> Vec<(usize, usize, [i32; 2])> {
    let home = |s: &Spot| {
        let own = screens.iter().position(|d| d.0 == s.screen);
        (own.unwrap_or(main), own.is_none() && !s.screen.is_empty())
    };
    let mut out = vec![];
    for (n, (_, grid)) in screens.iter().enumerate() {
        let mut here: Vec<usize> = (0..list.len())
            .filter(|i| find(&list[*i].kind).is_some() && home(&list[*i]).0 == n)
            .collect();
        here.sort_by_key(|i| home(&list[*i]).1);
        let blocks: Vec<_> = here
            .iter()
            .map(|i| (list[*i].cell, list[*i].cells()))
            .collect();
        let cells = grid::settle(grid, &blocks);
        out.extend(
            here.into_iter()
                .zip(cells)
                .filter_map(|(i, c)| Some((i, n, c?))),
        )
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    static NONE: std::sync::LazyLock<(Config, Values, VecDeque<load::Sample>)> =
        std::sync::LazyLock::new(|| (Config::factory(), Values::new(), VecDeque::new()));
    /// Datos vacíos, para llamar a un widget sin ventana.
    pub fn data() -> Data<'static> {
        static OUT: std::sync::LazyLock<Outside> = std::sync::LazyLock::new(Outside::default);
        Data {
            out: &OUT,
            c: &NONE.0,
            now: crate::system::now(),
            cells: [2, 2],
            options: &NONE.1,
            song: None,
            load: &NONE.2,
            charge: Charge::default(),
            typing: false,
            calm: false,
            live: false,
        }
    }
    #[test]
    fn a_monitor_leaves_and_returns() {
        let screen = |key: &str, w, h, x| {
            let work = windows_sys::Win32::Foundation::RECT {
                left: x,
                top: 0,
                right: x + w,
                bottom: h,
            };
            (key.to_owned(), grid::Grid::new(work, 0, 1., x + w / 2))
        };
        let put = |id: &str, screen: &str, cell| Spot {
            id: id.into(),
            screen: screen.into(),
            cell,
            ..spot("calendar", "medium")
        };
        let list = [
            put("a", "B", [0, 0]),
            put("b", "", [0, 0]),
            put("c", "B", [15, 3]),
            put("d", "A", [4, 0]),
        ];
        let both = [screen("A", 1366, 728, 0), screen("B", 1920, 1040, 1366)];
        let home = spread(&list, &both, 0);
        assert_eq!(
            home,
            [
                (0, 1, [0, 0]),
                (1, 0, [0, 0]),
                (2, 1, [15, 3]),
                (3, 0, [4, 0])
            ]
        );
        // Sin la segunda, los suyos buscan lugar en la del dock y nadie los pisa.
        let alone = spread(&list, &both[..1], 0);
        assert_eq!(alone.len(), 4);
        assert_eq!((alone[1], alone[3]), ((1, 0, [0, 0]), (3, 0, [4, 0])));
        for (i, a) in alone.iter().enumerate() {
            assert!(alone[..i]
                .iter()
                .all(|b| !grid::hit((a.2, [2, 2]), (b.2, [2, 2]))));
        }
        // La lista no cambió: al volver, cada uno a su sitio.
        assert_eq!(spread(&list, &both, 0), home);
    }
    pub fn spot(kind: &str, size: &str) -> Spot {
        Spot {
            size: size.into(),
            ..sample(kind)
        }
    }
    #[test]
    fn saved_and_read_back() {
        let mut c = Config::factory();
        assert!(c.desk.is_empty(), "sin pedirlo no aparece ninguno");
        c.desk = KINDS.iter().map(|k| spot(k.id, "large")).collect();
        c.desk[0].put(&options("clock")[0], &"hands".into());
        let back = Config::parse(&toml::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        c.desk[1].id = "clock".into();
        assert!(Config::parse(&toml::to_string(&c).unwrap()).is_err());
        let one = |text: &str| {
            Config::parse(&format!(
                "{}\n{text}",
                include_str!("../config.example.toml")
            ))
        };
        assert!(one("[[desk]]\nid = \"a1\"\nkind = \"clock\"").is_ok());
        // De otra versión: se conserva aunque no se sepa dibujar.
        assert!(one("[[desk]]\nid = \"a1\"\nkind = \"futuro\"").is_ok());
        for bad in [
            "id = \"../a\"",
            "id = \"a\"\ncell = [-1, 0]",
            "id = \"a\"\nsize = \"99x1\"",
        ] {
            assert!(
                one(&format!("[[desk]]\nkind = \"clock\"\n{bad}")).is_err(),
                "{bad}"
            );
        }
    }
    #[test]
    fn sizes_step_and_stop() {
        let mut s = spot("clock", "small");
        assert_eq!(s.cells(), [1, 1]);
        s.size = s.resized([1, 0]);
        assert_eq!((s.size.as_str(), s.cells()), ("medium", [2, 1]));
        s.size = s.resized([0, 5]);
        assert_eq!(s.cells(), [4, 2]);
        assert_eq!(s.sized_like([1, 2]), "small");
        // Un calendario tiene un solo tamaño: cualquier nombre sirve.
        assert_eq!(spot("calendar", "large").cells(), [2, 2]);
        let mut s = spot("scene", "medium");
        assert_eq!(s.cells(), [4, 3]);
        s.size = s.resized([-9, 1]);
        assert_eq!((s.size.as_str(), s.valid()), ("2x4", true));
    }
    #[test]
    fn options_are_checked() {
        for k in &KINDS {
            let list = options(k.id);
            for (i, o) in list.iter().enumerate() {
                assert!(accept(o, &o.value).is_some(), "{} {}", k.id, o.id);
                assert!(!list[..i].iter().any(|v| v.id == o.id));
                assert!(o.label.chars().count() <= 40 && crate::scene::name(&o.id));
            }
        }
        let mut s = spot("clock", "small");
        let o = &options("clock")[0];
        s.put(o, &"inventado".into());
        assert!(s.options.is_empty());
        s.put(o, &"hands".into());
        assert_eq!(s.value(o), "hands".into());
        s.put(o, &o.value);
        assert!(s.options.is_empty());
        s.options.insert(o.id.clone(), 4.into());
        assert_eq!(s.value(o), o.value, "un valor roto usa el de fábrica");
    }
    #[test]
    fn dates() {
        let gap = |a, b| day(b).unwrap() - day(a).unwrap();
        assert_eq!(gap("2026-12-29", "2027-01-01"), 3);
        assert_eq!(gap("2028-02-28", "2028-03-01"), 2);
        assert_eq!(gap("2027-02-28", "2027-03-01"), 1);
        assert_eq!(gap("2024-01-01", "2025-01-01"), 366);
        for bad in ["", "2027-02-29", "2027-13-01", "27-1-1", "hoy"] {
            assert!(day(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn new_names() {
        let list = [spot("clock", "small")];
        assert_eq!(fresh_id(&list, "clock", |_| false), "clock2");
        assert_eq!(fresh_id(&list, "clock", |id| id == "clock2"), "clock3");
        assert_eq!(fresh_id(&[], "notes", |_| false), "notes");
    }
    /// Un texto suelto se lee sobre cualquier fondo, con el tema claro y con el oscuro.
    #[test]
    fn loose_text_is_readable() {
        use crate::theme::ratio;
        let mut c = Config::factory();
        for mode in ["dark", "light"] {
            c.mode = mode.into();
            let t = Theme::with(&c, "", true);
            for behind in [0xff000000, 0xffffffff, 0xff808080, 0xff2b3a67, 0xfff2a65a] {
                let own = loose(&t, behind);
                assert!(ratio(own.fg, behind) >= 4., "{mode} {behind:x}");
                assert!(ratio(own.muted, behind) >= 2.8, "{mode} {behind:x}");
                assert!(ratio(own.accent, behind) >= 3., "{mode} {behind:x}");
            }
        }
    }
}
