//! El aspecto que el asistente puede cambiar: una lista cerrada, con lo que admite cada cosa. Nada
//! de acá pide permiso porque todo se puede deshacer; lo que toca a Windows no está.
use super::{hands::Undo, tools::Look, *};
use crate::{
    catalog::Toggle,
    config,
    dress::{coat, ink},
    knob::Knob,
    lang::pick,
    theme::Config,
    themes::hex,
};
use serde_json::{json, Map, Value};

/// Lo que admite: una palabra de una lista con su nombre, un número, sí o no, o un color.
enum Kind {
    Pick(&'static [(&'static str, &'static str)]),
    Measure(Knob),
    Switch(Toggle),
    /// `true` es el acento y `false` el de las placas: cambian las palabras que valen además de un
    /// color.
    Color(bool),
}
use Kind::*;
struct Part {
    /// Con qué nombre lo pide el modelo.
    id: &'static str,
    /// Cómo se lo llama en «Aspecto: …».
    name: &'static str,
    /// Para el modelo. Vacío si el nombre alcanza.
    about: &'static str,
    key: &'static str,
    kind: Kind,
}
const ORNAMENTS: [(&str, &str); 7] = {
    let mut all = [("theme", "Del tema"); 7];
    let mut i = 0;
    while i < 6 {
        all[i + 1] = crate::charm::NAMES[i];
        i += 1
    }
    all
};
const SIDES: [(&str, &str); 3] = [
    ("left", "Izquierda"),
    ("center", "Centro"),
    ("right", "Derecha"),
];
const fn part(
    id: &'static str,
    name: &'static str,
    about: &'static str,
    key: &'static str,
    kind: Kind,
) -> Part {
    Part {
        id,
        name,
        about,
        key,
        kind,
    }
}
/// Se aplican en este orden: el material trae su tinte y el tamaño del dock mueve sus medidas, y lo
/// que se pidió aparte manda sobre eso.
#[rustfmt::skip]
const PARTS: [Part; 32] = [
    part("accent", "acento", "Accent color as #rrggbb, or theme or wallpaper to follow it", "seed", Color(true)),
    part("material", "material", "What dock, bar and panels are made of", "material", Pick(&crate::theme::MATERIALS)),
    part("glass_tint", "tinte del cristal", "Percent; lower is more see-through", "tint", Measure(Knob::Tint)),
    part("dock_opacity", "opacidad del dock", "Percent, only without glass", "opacity", Measure(Knob::Opacity)),
    part("shadow", "sombra", "Percent", "shadow", Measure(Knob::Shadow)),
    part("border", "borde", "Thickness of the edges", "border", Measure(Knob::Border)),
    part("panel_corners", "redondeo de paneles", "", "panel_radius", Measure(Knob::PanelRadius)),
    part("ornament", "adorno", "Little drawings next to titles", "ornament", Pick(&ORNAMENTS)),
    part("icon_style", "estilo de iconos", "original leaves the icons as they are", "icon_style", Pick(&crate::plates::STYLES)),
    part("icon_shape", "forma de iconos", "Not for original or mono", "icon_shape", Pick(&crate::plates::SHAPES)),
    part("icon_color", "color de iconos", "Of their plates: #rrggbb, icon for each one's own, accent or theme", "icon_color", Color(false)),
    part("dock_position", "lugar del dock", "Edge of the screen", "dock_edge", Pick(&[("bottom", "Abajo"), ("left", "Izquierda"), ("right", "Derecha"), ("top", "Arriba")])),
    part("dock_alignment", "alineación del dock", "Along its edge; left is the top on a vertical dock", "alignment", Pick(&SIDES)),
    part("dock_icon_size", "iconos del dock", "Pixels", "size", Measure(Knob::Size)),
    part("dock_corners", "redondeo del dock", "", "radius", Measure(Knob::Radius)),
    part("dock_gap", "separación del dock", "Between icons", "gap", Measure(Knob::Gap)),
    part("dock_margin", "distancia al borde", "From the dock to the edge of the screen", "margin", Measure(Knob::Margin)),
    part("dock_zoom", "ampliación", "How much icons grow under the pointer; 1 is off", "zoom", Measure(Knob::Zoom)),
    part("dock_hides", "ocultar el dock", "Hide the dock while a window covers it", "auto_hide", Switch(Toggle::Hide)),
    part("bar_visible", "barra", "The top bar", "bar", Switch(Toggle::Bar)),
    part("bar_shape", "forma de la barra", "", "bar_shape", Pick(&[("curve", "Curva"), ("float", "Flotante"), ("flat", "Recta")])),
    part("bar_height", "altura de la barra", "Pixels", "bar_height", Measure(Knob::BarHeight)),
    part("island_visible", "isla", "The island at the top center", "island.on", Switch(Toggle::Island)),
    part("island_shape", "forma de la isla", "", "island.style", Pick(&[("notch", "Muesca"), ("pill", "Píldora")])),
    part("island_color", "color de la isla", "bar follows the bar; glass is see-through", "island.color", Pick(&[("black", "Negro"), ("bar", "Como la barra"), ("glass", "Cristal")])),
    part("island_opacity", "opacidad de la isla", "Percent, not with color bar", "island.tint", Measure(Knob::IslandTint)),
    part("text_size", "tamaño del texto", "Percent", "text_scale", Measure(Knob::TextScale)),
    part("panel_size", "tamaño de paneles", "Percent, menus and panels", "panel_scale", Measure(Knob::PanelScale)),
    part("blur", "desenfoque", "Glass blur behind dock, bar and panels", "blur", Switch(Toggle::Blur)),
    part("animations", "animaciones", "", "motion", Switch(Toggle::Motion)),
    part("widgets_visible", "widgets", "The widgets on the desktop", "show_desk", Switch(Toggle::Desk)),
    part("assistant_side", "lugar del asistente", "Where this panel opens", "mind.side", Pick(&SIDES)),
];
#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    Word(&'static str),
    Number(f32),
    On(bool),
    Color(String),
}
/// Una de las cosas de la lista y cómo tiene que quedar.
#[derive(Clone, Debug, PartialEq)]
pub struct Set(usize, Data);

/// Cómo está cada cosa, con las palabras del modelo: sin eso no puede hacer algo «un poco más».
pub fn now(c: &Config) -> Vec<String> {
    let one = |p: &Part| match &p.kind {
        Color(true) => match c.accent_from.as_str() {
            "manual" => c.seed.clone(),
            _ if c.theme.is_empty() && !c.wallpaper => c.seed.clone(),
            _ if c.theme.is_empty() => "wallpaper".into(),
            from => from.to_owned(),
        },
        Color(false) => c.icon_color.clone(),
        Switch(t) => t.get(c).to_string(),
        Measure(k) => {
            let v = if k.percent() {
                k.get(c) * 100.
            } else {
                k.get(c)
            };
            format!("{}", (v * 10.).round() / 10.)
        }
        Pick(_) => config::read(c, p.key).unwrap_or_default(),
    };
    PARTS.iter().map(one).collect()
}
/// Límites como los dice el modelo: lo que se muestra en por ciento va en por ciento.
fn range(k: Knob) -> (f32, f32) {
    let (min, max, _) = k.range();
    if k.percent() {
        ((min * 100.).round(), (max * 100.).round())
    } else {
        (min, max)
    }
}
/// La parte de la herramienta que ofrece todo esto.
pub fn offer(now: &[String]) -> Map<String, Value> {
    let one = |(i, p): (usize, &Part)| {
        let mut about = p.about.to_owned();
        if let Some(v) = now.get(i) {
            if !about.is_empty() {
                about += ". "
            }
            about += &format!("Now {v}")
        }
        let mut v = match &p.kind {
            Pick(all) => {
                let all: Vec<_> = all.iter().map(|k| k.0).collect();
                json!({"type": "string", "enum": all})
            }
            Measure(k) => {
                let (min, max) = range(*k);
                json!({"type": "number", "minimum": min, "maximum": max})
            }
            Switch(_) => json!({"type": "boolean"}),
            Color(_) => json!({"type": "string"}),
        };
        if !about.is_empty() {
            v["description"] = about.into()
        }
        (p.id.to_owned(), v)
    };
    PARTS.iter().enumerate().map(one).collect()
}
/// Lee lo que pidió. El error es para el modelo.
pub fn read(v: &Value) -> Result<Vec<Set>, String> {
    let mut out = vec![];
    for (i, p) in PARTS.iter().enumerate() {
        let own = &v[p.id];
        if own.is_null() {
            continue;
        }
        let word = own.as_str().map(|s| s.trim().to_lowercase());
        let value = match &p.kind {
            Pick(all) => {
                let known = |w: &String| all.iter().find(|k| k.0 == w.as_str()).map(|k| k.0);
                word.as_ref().and_then(known).map(Data::Word)
            }
            Measure(k) => {
                let (min, max) = range(*k);
                let n = own.as_f64().map(|n| n as f32);
                let n = n.filter(|n| (min..=max).contains(n));
                let n = n.ok_or(format!("{} goes from {min} to {max}", p.id))?;
                Some(Data::Number(if k.percent() { n / 100. } else { n }))
            }
            Switch(_) => own.as_bool().map(Data::On),
            Color(accent) => {
                let known: &[&'static str] = if *accent {
                    &["theme", "wallpaper"]
                } else {
                    &["icon", "accent", "theme"]
                };
                let own = word
                    .as_ref()
                    .and_then(|w| known.iter().find(|k| **k == w.as_str()));
                match own {
                    Some(k) => Some(Data::Word(k)),
                    None => word.filter(|w| hex(w).is_some()).map(Data::Color),
                }
            }
        };
        let value = value.ok_or(format!("{} does not accept that value", p.id))?;
        out.push(Set(i, value))
    }
    Ok(out)
}
/// Los nombres que se entienden, para avisar de los demás.
pub fn known(id: &str) -> bool {
    PARTS.iter().any(|p| p.id == id)
}
impl Set {
    /// Lo escribe en la configuración.
    fn put(&self, c: &mut Config) -> Option<()> {
        let p = &PARTS[self.0];
        match (&p.kind, &self.1) {
            (Color(true), Data::Color(v)) => ink(c, v),
            // Sin tema, el acento sale del fondo o es el que se eligió.
            (Color(true), Data::Word(from)) if c.theme.is_empty() => {
                c.wallpaper = *from == "wallpaper"
            }
            (Color(true), Data::Word(from)) => c.accent_from = (*from).into(),
            (Color(false), Data::Color(v)) => c.icon_color.clone_from(v),
            (Color(false), Data::Word(v)) => c.icon_color = (*v).into(),
            (Measure(k), Data::Number(n)) => k.set(c, *n),
            (Switch(t), Data::On(on)) => {
                if t.get(c) != *on {
                    t.flip(c)
                }
            }
            (Pick(_), Data::Word(id)) if p.key == "material" => coat(c, id)?,
            (Pick(_), Data::Word(id)) => {
                *c = config::put(c, p.key, id)?;
                if p.key == "island.color" {
                    c.island.clear_up()
                }
            }
            _ => return None,
        }
        Some(())
    }
    /// Cómo se lo cuenta a la persona.
    fn told(&self, c: &Config) -> String {
        let p = &PARTS[self.0];
        let value = match (&p.kind, &self.1) {
            (Pick(all), Data::Word(id)) => {
                let own = all.iter().find(|k| k.0 == *id).map_or("", |k| k.1);
                // En inglés, «abajo» de la pantalla no es «hacia abajo».
                match own {
                    "Abajo" => pick("abajo", "bottom").into(),
                    "Arriba" => pick("arriba", "top").into(),
                    own => tr!(own).to_lowercase(),
                }
            }
            (Color(_), Data::Word(id)) => match *id {
                "theme" => pick("el del tema", "from the theme").into(),
                "wallpaper" => pick("el del fondo", "from the wallpaper").into(),
                "accent" => pick("el del acento", "the accent").into(),
                _ => pick("el de cada uno", "their own").into(),
            },
            (Measure(k), _) => k.text(c),
            (_, Data::On(true)) => pick("sí", "on").into(),
            (_, Data::On(false)) => pick("no", "off").into(),
            (_, Data::Color(v)) => v.clone(),
            _ => String::new(),
        };
        format!("{} {value}", tr!(p.name))
    }
}
/// Nombres que se traducen al mostrarlos.
#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    let own = PARTS.iter().flat_map(|p| match &p.kind {
        Pick(all) => all.iter().map(|k| k.1).collect(),
        _ => vec![],
    });
    PARTS.iter().map(|p| p.name).chain(own)
}
impl Ui {
    /// Cambia lo que se pidió, todo junto: se deshace de una vez.
    pub(super) fn mind_look(&mut self, look: Look) -> Result<(String, String), String> {
        let before = self.c.clone();
        let mut c = before.clone();
        let mut did = vec![];
        if let Some(id) = look.theme {
            let file = crate::themes::find(&id).ok_or("that theme is no longer there")?;
            c = crate::panel::dressed(&c, &id, c.theme_shape);
            let name = tr!(&file.name).to_owned();
            did.push(say!("tema {name}", "theme {name}"))
        }
        if let Some(m) = look.mode {
            c.mode = m.into();
            did.push(
                match m {
                    "dark" => tr!("modo oscuro"),
                    "light" => tr!("modo claro"),
                    _ => tr!("modo de Windows"),
                }
                .into(),
            )
        }
        for set in &look.set {
            set.put(&mut c)
                .ok_or(format!("{} could not be changed", PARTS[set.0].id))?;
            if PARTS[set.0].key == "size" {
                self.follow(&before, &mut c)
            }
        }
        // Se cuenta como quedó de verdad, ya redondeado.
        did.extend(look.set.iter().map(|s| s.told(&c)));
        c.validate()
            .map_err(|_| "that combination is not possible".to_owned())?;
        if c != self.c {
            self.save(c)
        }
        if let Some(id) = look.scene {
            did.push(if id.is_empty() {
                tr!("sin fondo animado").into()
            } else {
                let all = &self.mind.choices.scenes;
                let name = all.iter().find(|s| s.1 == id).map_or("", |s| s.0.as_str());
                say!("fondo {name}", "{name} wallpaper")
            });
            self.wall(if id.is_empty() {
                crate::panel::Wall::Off
            } else {
                crate::panel::Wall::On(id)
            })
        }
        let trail = config::trail(&before, &self.c);
        if trail.is_empty() {
            return Ok((
                "It already looked like that: nothing changed.".into(),
                tr!("Ya estaba así").into(),
            ));
        }
        self.mind.undo = Some(Undo::Look(trail));
        // En el renglón entran dos o tres: las demás se cuentan.
        let fit = if did.len() > 3 { 2 } else { 3 };
        let more = did.len().saturating_sub(fit);
        did.truncate(fit);
        let mut list = did.join(", ");
        if more > 0 {
            list += &say!(" y {more} más", " and {more} more")
        }
        Ok((
            "Done, and it already shows. The user has an Undo button next to it; you can also take it back with undo_last.".into(),
            say!("Aspecto: {list}", "Look: {list}"),
        ))
    }
}
#[cfg(test)]
mod test {
    use super::*;

    fn one(v: Value) -> Result<Vec<Set>, String> {
        read(&v)
    }
    #[test]
    fn everything_offered_works_and_comes_back() {
        crate::draw::init();
        let base = Config::factory();
        let seen = now(&base);
        assert_eq!(seen.len(), PARTS.len());
        let all = offer(&seen);
        let mut ids: Vec<_> = PARTS.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!((all.len(), ids.len()), (PARTS.len(), PARTS.len()));
        for (i, p) in PARTS.iter().enumerate() {
            // Lo que se le dice que hay ahora tiene que ser algo que después entienda.
            let v = match &p.kind {
                Measure(_) => json!(seen[i].parse::<f32>().unwrap()),
                Switch(_) => json!(seen[i] == "true"),
                _ => json!(seen[i]),
            };
            let own = one(json!({p.id: v})).unwrap_or_else(|e| panic!("{}: {e}", p.id));
            let mut c = base.clone();
            own[0].put(&mut c).unwrap();
            assert_eq!(now(&c)[i], seen[i], "{}", p.id);
            let tries: Vec<Value> = match &p.kind {
                Pick(all) => all.iter().map(|k| json!(k.0)).collect(),
                Measure(k) => vec![json!(range(*k).0), json!(range(*k).1)],
                Switch(_) => vec![json!(true), json!(false)],
                Color(true) => vec![json!("#12ab34"), json!("wallpaper"), json!("theme")],
                Color(false) => vec![json!("#12ab34"), json!("accent"), json!("icon")],
            };
            for v in tries {
                let own = one(json!({p.id: v})).unwrap_or_else(|e| panic!("{}: {e}", p.id));
                for theme in ["", "noche"] {
                    let mut c = base.clone();
                    c.theme = theme.into();
                    let before = c.clone();
                    own[0].put(&mut c).unwrap_or_else(|| panic!("{} {v}", p.id));
                    c.validate().unwrap();
                    assert!(!own[0].told(&c).ends_with(' '), "{} {v}", p.id);
                    // Se puede deshacer aunque la persona haya cambiado otra cosa después.
                    let trail = config::trail(&before, &c);
                    let mut after = c.clone();
                    after.seconds = !after.seconds;
                    let back = config::back(&after, &trail).expect(p.id);
                    after = before;
                    after.seconds = !after.seconds;
                    assert_eq!(back, after, "{}", p.id);
                }
            }
        }
    }
    #[test]
    fn nothing_outside_the_list() {
        for bad in [
            json!({"dock_icon_size": 500}),
            json!({"dock_icon_size": "52"}),
            json!({"glass_tint": 0.7}),
            json!({"icon_style": "wood"}),
            json!({"accent": "red"}),
            json!({"accent": "#12345"}),
            json!({"animations": "yes"}),
            json!({"dock_position": "middle"}),
        ] {
            assert!(one(bad.clone()).is_err(), "{bad}")
        }
        assert_eq!(one(json!({"replace_taskbar": true})), Ok(vec![]));
        assert!(!known("replace_taskbar") && !known("language") && known("accent"));
        // Lo que toca a Windows o a lo privado no se ofrece.
        for key in [
            "replace_taskbar",
            "reserve_bar",
            "sync_taskbar",
            "hotkeys",
            "privacy",
            "mind.on",
        ] {
            assert!(PARTS.iter().all(|p| !p.key.starts_with(key)), "{key}")
        }
    }
    /// Lo que arrastra a otras cosas va antes que ellas: si no, taparía lo que se pidió aparte.
    #[test]
    fn what_was_asked_wins() {
        let at = |id: &str| PARTS.iter().position(|p| p.id == id).unwrap();
        assert!(at("material") < at("glass_tint") && at("material") < at("blur"));
        assert!(at("dock_icon_size") < at("dock_gap") && at("dock_icon_size") < at("dock_corners"));
        assert!(at("island_color") < at("island_opacity"));
    }
    #[test]
    fn a_later_change_is_respected() {
        let a = Config::factory();
        let mut b = a.clone();
        (b.size, b.island.tint) = (60, 0.6);
        b.names.insert("x".into(), "Equis".into());
        let trail = config::trail(&a, &b);
        assert_eq!(config::back(&b, &trail), Some(a.clone()));
        b.size = 61;
        assert_eq!(config::back(&b, &trail), None);
        assert!(config::trail(&a, &a).is_empty())
    }
}
