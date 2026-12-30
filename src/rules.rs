//! «Cuando pase esto, hacé aquello». Lo que cambia una regla vive en memoria: el archivo guarda
//! siempre la configuración de la persona, así cerrar VEIL nunca deja un cambio a medias.
use crate::{
    ambient,
    dialogs::Purpose,
    panel::{Page, View},
    profiles, shell, wallpaper, Config, Ui,
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const MOST: usize = 20;
/// Una regla no cambia más seguido que esto: algo que va y viene no puede hacer parpadear.
const CALM: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    #[serde(default)]
    pub on: bool,
    pub when: String,
    #[serde(default)]
    pub value: String,
    pub then: String,
    #[serde(default)]
    pub target: String,
}
/// Identificador, nombre y qué se escribe al lado.
pub const WHEN: [(&str, &str, &str); 7] = [
    ("hours", "Hora", "22:00 o 22:00-07:00"),
    ("app", "Aplicación", ""),
    ("screen", "Pantallas", "Cuántas pantallas"),
    ("battery", "Poca batería", "Por ciento"),
    ("unplugged", "Sin enchufar", ""),
    ("network", "Red", "Nombre de la red"),
    ("idle", "Sin tocar nada", "Minutos"),
];
pub const THEN: [(&str, &str); 10] = [
    ("profile", "Cambiar perfil"),
    ("theme", "Cambiar tema"),
    ("space", "Abrir espacio"),
    ("wallpaper", "Cambiar fondo"),
    ("scene", "Poner escena"),
    ("dock", "Ocultar dock"),
    ("bar", "Ocultar barra"),
    ("notice", "Dar un aviso"),
    ("rest", "Reposo"),
    ("hook", "Correr automatización"),
];
impl Rule {
    /// Ocurre una vez: no hay nada que devolver cuando deja de cumplirse.
    fn once(&self) -> bool {
        matches!(self.then.as_str(), "space" | "notice" | "rest" | "hook") || self.point()
    }
    /// Una hora sola, sin final.
    fn point(&self) -> bool {
        self.when == "hours" && !self.value.contains('-')
    }
}
pub fn examples() -> Vec<Rule> {
    let one = |name: &str, when: &str, value: &str, then: &str, target: &str| Rule {
        name: name.into(),
        on: false,
        when: when.into(),
        value: value.into(),
        then: then.into(),
        target: target.into(),
    };
    vec![
        one(
            tr!("Noche tranquila"),
            "hours",
            "22:00-07:00",
            "profile",
            "concentracion",
        ),
        one(tr!("Poca batería"), "battery", "20", "dock", ""),
        one(
            tr!("Segunda pantalla"),
            "screen",
            "2",
            "notice",
            tr!("Tenés dos pantallas. ¿Abrís un espacio?"),
        ),
        one(tr!("Me levanté"), "idle", "10", "rest", ""),
    ]
}
pub fn valid(list: &[Rule]) -> bool {
    list.len() <= MOST
        && list.iter().all(|r| {
            (1..=40).contains(&r.name.chars().count())
                && r.value.chars().count() <= 260
                && r.target.chars().count() <= 260
                && WHEN.iter().any(|w| w.0 == r.when)
                && THEN.iter().any(|t| t.0 == r.then)
        })
}
/// Lo que pasa ahora. Todo se leyó antes: decidir no consulta nada.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Situation {
    /// Minutos desde la medianoche.
    pub minute: u32,
    /// Aplicación en uso, como la nombra el dock.
    pub app: String,
    pub screens: usize,
    /// Carga y si está enchufado. Nada en un equipo sin batería.
    pub battery: Option<(u8, bool)>,
    pub network: String,
    pub idle: Duration,
}
fn number(text: &str, usual: u32) -> u32 {
    text.trim()
        .trim_end_matches('%')
        .trim()
        .parse()
        .unwrap_or(usual)
}
pub fn holds(r: &Rule, s: &Situation) -> bool {
    let value = r.value.trim();
    match r.when.as_str() {
        "hours" => {
            let mut parts = value.split('-').map(|p| ambient::minutes(p.trim()));
            match (parts.next().flatten(), parts.next()) {
                (Some(from), None) => s.minute >= from,
                (Some(from), Some(Some(to))) if from <= to => (from..to).contains(&s.minute),
                (Some(from), Some(Some(to))) => s.minute >= from || s.minute < to,
                _ => false,
            }
        }
        "app" => !value.is_empty() && s.app == value.to_lowercase(),
        "screen" => s.screens >= number(value, 2).max(2) as usize,
        "battery" => s
            .battery
            .is_some_and(|(left, plugged)| !plugged && u32::from(left) <= number(value, 20)),
        "unplugged" => s.battery.is_some_and(|b| !b.1),
        "network" => !value.is_empty() && s.network.to_lowercase() == value.to_lowercase(),
        "idle" => s.idle >= Duration::from_secs(u64::from(number(value, 10).max(1)) * 60),
        _ => false,
    }
}
#[derive(Clone, Debug, Default)]
pub struct Memory {
    pub active: bool,
    changed: Option<Instant>,
    /// La persona la frenó. Vuelve a valer cuando deje de cumplirse.
    pub paused: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub rule: usize,
    pub start: bool,
}
/// Qué reglas empiezan y cuáles terminan.
pub fn decide(rules: &[Rule], s: &Situation, memory: &[Memory], now: Instant) -> Vec<Change> {
    let quiet = |m: &Memory| m.changed.is_none_or(|t| now.duration_since(t) >= CALM);
    rules
        .iter()
        .zip(memory)
        .enumerate()
        .filter(|(_, (r, m))| (r.on && !m.paused && holds(r, s)) != m.active && quiet(m))
        .map(|(rule, (_, m))| Change {
            rule,
            start: !m.active,
        })
        .collect()
}
/// Una clave que cambió: su lugar en el archivo, cómo estaba y cómo quedó.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    path: Vec<String>,
    old: Option<toml::Value>,
    new: Option<toml::Value>,
}
fn compare(a: &toml::Table, b: &toml::Table, at: &[String], out: &mut Vec<Patch>) {
    let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let path: Vec<_> = at.iter().chain([key]).cloned().collect();
        match (a.get(key), b.get(key)) {
            (x, y) if x == y => {}
            (Some(toml::Value::Table(x)), Some(toml::Value::Table(y))) => compare(x, y, &path, out),
            (x, y) => out.push(Patch {
                path,
                old: x.cloned(),
                new: y.cloned(),
            }),
        }
    }
}
pub fn diff(a: &Config, b: &Config) -> Vec<Patch> {
    let table = |c: &Config| toml::Table::try_from(c).unwrap_or_default();
    let mut out = vec![];
    compare(&table(a), &table(b), &[], &mut out);
    out
}
fn slot<'a>(data: &'a mut toml::Table, path: &[String]) -> Option<(&'a mut toml::Table, String)> {
    let (last, rest) = path.split_last()?;
    let mut at = data;
    for key in rest {
        at = at.get_mut(key)?.as_table_mut()?
    }
    Some((at, last.clone()))
}
/// Escribe `to` donde todavía esté `from`. Lo que la persona cambió a mano queda.
fn swap(data: &mut toml::Table, patches: &[Patch], back: bool) {
    for p in patches {
        let (from, to) = if back {
            (&p.new, &p.old)
        } else {
            (&p.old, &p.new)
        };
        if let Some((table, key)) = slot(data, &p.path) {
            if table.get(&key) == from.as_ref() {
                match to {
                    Some(v) => table.insert(key, v.clone()),
                    None => table.remove(&key),
                };
            }
        }
    }
}
fn patched<'a>(c: &Config, all: impl Iterator<Item = &'a [Patch]>, back: bool) -> Config {
    let Ok(mut data) = toml::Table::try_from(c) else {
        return c.clone();
    };
    for patches in all {
        swap(&mut data, patches, back)
    }
    let out: Option<Config> = data.try_into().ok();
    out.filter(|c| c.validate().is_ok())
        .unwrap_or_else(|| c.clone())
}
/// Lo que hizo una regla mientras se cumple.
struct Active {
    rule: usize,
    patches: Vec<Patch>,
    /// Cambió la imagen del escritorio.
    wall: bool,
    dock: bool,
    text: String,
}
#[derive(Default)]
pub struct Rules {
    memory: Vec<Memory>,
    active: Vec<Active>,
    /// Ya se miró una vez desde que arrancó.
    seen: bool,
}
impl Rules {
    pub fn hides_dock(&self) -> bool {
        self.active.iter().any(|a| a.dock)
    }
    /// La configuración de la persona, sin lo que pusieron las reglas.
    pub fn plain(&self, c: &Config) -> Config {
        if self.active.iter().all(|a| a.patches.is_empty()) {
            return c.clone();
        }
        let all = self.active.iter().rev().map(|a| a.patches.as_slice());
        patched(c, all, true)
    }
    /// Vuelve a poner lo de las reglas sobre una configuración recién leída.
    pub fn dressed(&self, c: &Config) -> Config {
        let all = self.active.iter().map(|a| a.patches.as_slice());
        patched(c, all, false)
    }
    /// Quita una regla. Si otra posterior cambió lo mismo, esa hereda lo que había antes.
    fn release(&mut self, rule: usize, c: &Config) -> Option<(Config, bool)> {
        let i = self.active.iter().position(|a| a.rule == rule)?;
        let mut gone = self.active.remove(i);
        for later in &mut self.active[i..] {
            for p in &mut later.patches {
                if let Some(own) = gone.patches.iter().position(|g| g.path == p.path) {
                    p.old = gone.patches.remove(own).old
                }
            }
        }
        let next = patched(c, std::iter::once(gone.patches.as_slice()), true);
        Some((next, gone.wall))
    }
    /// Reglas activas, para mostrarlas y poder frenarlas.
    pub fn shown(&self) -> Vec<(usize, String)> {
        let list = self.active.iter();
        list.map(|a| (a.rule, a.text.clone())).collect()
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Name,
    Value,
    Target,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Flip(usize),
    Edit(usize),
    Add,
    Drop(usize),
    When(usize, &'static str),
    Then(usize, &'static str),
    /// Deja de aplicarla hasta que vuelva a empezar.
    Pause(usize),
    /// Imagen para el fondo.
    File(usize),
}
impl Ui {
    pub fn rule(&mut self, what: Do) {
        let mut c = self.c.clone();
        match what {
            Do::Flip(i) => {
                if let Some(r) = c.rules.get_mut(i) {
                    r.on = !r.on
                }
            }
            Do::Edit(i) => {
                self.panel.section = crate::panel::section::CONTROL;
                if !self.on_page(Page::Settings) {
                    self.open(Page::Settings)
                }
                self.need_scenes();
                return self.show(View::Rule(i));
            }
            Do::Add => {
                if c.rules.len() >= MOST {
                    self.panel.status = say!(
                        "Se pueden guardar hasta {MOST}",
                        "You can save up to {MOST}"
                    );
                    return self.panel();
                }
                c.rules.push(Rule {
                    name: say!("Regla {}", "Rule {}", c.rules.len() + 1),
                    when: "hours".into(),
                    value: "22:00-07:00".into(),
                    then: "profile".into(),
                    ..Default::default()
                });
                let i = c.rules.len() - 1;
                self.save(c);
                return self.show(View::Rule(i));
            }
            Do::Drop(i) => {
                if i < c.rules.len() {
                    c.rules.remove(i);
                    self.panel.view = View::Rows;
                    return self.replace(c);
                }
            }
            Do::When(i, when) => {
                if let Some(r) = c.rules.get_mut(i).filter(|r| r.when != when) {
                    r.when = when.into();
                    r.value = match when {
                        "hours" => "22:00-07:00",
                        "screen" => "2",
                        "battery" => "20",
                        "idle" => "10",
                        _ => "",
                    }
                    .into()
                }
            }
            Do::Then(i, then) => {
                if let Some(r) = c.rules.get_mut(i).filter(|r| r.then != then) {
                    r.then = then.into();
                    r.target.clear()
                }
            }
            Do::Pause(i) => {
                if let Some(m) = self.rules.memory.get_mut(i) {
                    m.paused = true;
                    m.active = false;
                    m.changed = Some(Instant::now())
                }
                self.end_rule(i);
                self.panel.rules = self.rules.shown();
                if self.opened() {
                    self.refit()
                }
                return;
            }
            Do::File(i) => return self.ask_file(Purpose::RuleImage(i)),
        }
        if c != self.c {
            self.save(c)
        }
    }
    fn situation_now(&mut self, idle: Duration) -> Situation {
        let app = self
            .apps
            .iter()
            .find(|a| a.windows.iter().any(|w| w.id.hwnd == self.active));
        Situation {
            minute: ambient::now(),
            app: app.map(|a| a.key.clone()).unwrap_or_default(),
            screens: crate::displays().len(),
            battery: crate::system::battery(),
            network: self.panel.system.network.clone(),
            idle,
        }
    }
    /// Cambió la lista: se empieza de cero, sin perder lo que había antes de cada una.
    pub fn rules_changed(&mut self) {
        let mut c = self.c.clone();
        let list: Vec<_> = self.rules.active.iter().map(|a| a.rule).collect();
        let mut wall = false;
        for rule in list {
            if let Some((next, was)) = self.rules.release(rule, &c) {
                c = next;
                wall |= was
            }
        }
        if wall {
            self.lend_wall(None)
        }
        self.rules.memory = vec![];
        self.panel.rules = vec![];
        if c != self.c {
            self.apply(c)
        }
    }
    /// Antes de salir. La configuración no hace falta: en el archivo está la de la persona.
    pub fn end_rules(&mut self) {
        if self.rules.active.iter().any(|a| a.wall) {
            self.lend_wall(None);
            self.finish_walls()
        }
        self.rules.active.clear()
    }
    pub fn rules_tick(&mut self) {
        let n = self.c.rules.len();
        if !self.c.rules.iter().any(|r| r.on) && self.rules.active.is_empty() {
            self.rules.seen = true;
            return;
        }
        if self.rules.memory.len() != n {
            self.rules.memory = vec![Memory::default(); n]
        }
        let idle = crate::rest::idle().1;
        let s = self.situation_now(idle);
        let now = Instant::now();
        for (r, m) in self.c.rules.iter().zip(&mut self.rules.memory) {
            m.paused &= holds(r, &s)
        }
        let first = !std::mem::replace(&mut self.rules.seen, true);
        for change in decide(&self.c.rules, &s, &self.rules.memory, now) {
            let i = change.rule;
            let m = &mut self.rules.memory[i];
            m.active = change.start;
            m.changed = Some(now);
            let Some(r) = self.c.rules.get(i).cloned() else {
                continue;
            };
            if !change.start {
                self.end_rule(i)
            } else if !(first && r.once()) {
                // Al arrancar, lo que ocurre una sola vez no se repite.
                self.start_rule(i, &r)
            }
        }
        let shown = self.rules.shown();
        if shown != self.panel.rules {
            self.panel.rules = shown;
            if self.on_page(Page::Controls) {
                self.refit()
            }
        }
    }
    fn start_rule(&mut self, rule: usize, r: &Rule) {
        let c = self.c.clone();
        let mut next = None;
        let (mut wall, mut dock) = (false, false);
        let what = match r.then.as_str() {
            "profile" => {
                next = profiles::apply(&c, &r.target);
                let name = profiles::find(&r.target).map(|f| f.name);
                name.map(|n| say!("perfil {n}", "profile {n}"))
            }
            "theme" => {
                let name = crate::themes::find(&r.target).map(|f| f.name);
                next = name
                    .is_some()
                    .then(|| crate::panel::dressed(&c, &r.target, c.theme_shape));
                name.map(|n| say!("tema {n}", "theme {n}"))
            }
            "scene" => {
                let mut to = c.clone();
                to.scenes.active = r.target.clone();
                next = (!r.target.is_empty()).then_some(to);
                next.is_some().then(|| "escena".into())
            }
            "bar" => {
                let mut to = c.clone();
                to.bar = false;
                next = Some(to);
                Some(tr!("barra oculta").into())
            }
            "dock" => {
                dock = true;
                Some(tr!("dock oculto").into())
            }
            "wallpaper" => {
                wall = std::path::Path::new(&r.target).is_file();
                if wall {
                    self.lend_wall(Some(r.target.clone()))
                }
                wall.then(|| tr!("otro fondo").into())
            }
            "space" => {
                let i = c.spaces.iter().position(|s| s.name == r.target);
                if let Some(i) = i {
                    self.space(crate::spaces::Do::Open(i));
                    return;
                }
                None
            }
            "notice" => {
                let text = if r.target.is_empty() {
                    &r.name
                } else {
                    &r.target
                };
                return self.tell("\u{e823}", text, None);
            }
            "rest" => return self.rest_open(),
            "hook" => {
                if c.hooks.list.iter().any(|f| f.id == r.target) {
                    return self.hook(crate::hooks::Do::Run(r.target.clone()));
                }
                None
            }
            _ => None,
        };
        let Some(what) = what else {
            let text = say!(
                "«{}» no encontró qué cambiar",
                "“{}” found nothing to change",
                r.name
            );
            return self.tell("\u{e7ba}", &text, None);
        };
        let patches = next.as_ref().map(|to| diff(&c, to)).unwrap_or_default();
        if !r.point() {
            self.rules.active.push(Active {
                rule,
                patches,
                wall,
                dock,
                text: format!("{}: {what}", r.name),
            });
        }
        if let Some(to) = next.filter(|to| *to != c) {
            if r.point() {
                // Sin una hora de vuelta es un cambio como cualquier otro.
                self.save(to)
            } else {
                self.apply(to)
            }
        }
        self.tell(
            "\u{e823}",
            &say!("«{}»: {what}", "“{}”: {what}", r.name),
            None,
        );
        self.edge_again()
    }
    fn end_rule(&mut self, rule: usize) {
        if let Some((next, wall)) = self.rules.release(rule, &self.c) {
            if wall {
                self.lend_wall(None)
            }
            if next != self.c {
                self.apply(next)
            }
            self.edge_again()
        }
    }
    pub fn rule_picked(&mut self, i: usize, value: String) {
        let mut c = self.c.clone();
        if let Some(r) = c.rules.get_mut(i) {
            if r.when == "app" && self.panel.rule_part == Part::Value {
                r.value = value
            } else {
                r.target = value
            }
            self.save(c)
        }
    }
    pub fn rule_file(&mut self, i: usize, path: &std::path::Path) {
        let mut c = self.c.clone();
        if let Some(r) = c.rules.get_mut(i) {
            r.target = path.to_string_lossy().into_owned();
            self.save(c);
        }
        self.rule(Do::Edit(i))
    }
}
/// Cómo se cuenta una regla en su fila.
pub fn describe(r: &Rule) -> String {
    let when = WHEN.iter().find(|w| w.0 == r.when).map_or("", |w| tr!(w.1));
    let then = THEN.iter().find(|t| t.0 == r.then).map_or("", |t| tr!(t.1));
    let value = match r.when.as_str() {
        "app" => shell::stem(&r.value),
        _ => r.value.clone(),
    };
    let value = if value.is_empty() {
        value
    } else {
        format!(" {value}")
    };
    format!("{when}{value} · {then}")
}
/// Lo que pide una regla al hilo del fondo.
pub fn wall_order(file: Option<String>) -> wallpaper::Order {
    wallpaper::Order::Lend(file)
}
#[cfg(test)]
mod test {
    use super::*;
    fn rule(when: &str, value: &str) -> Rule {
        Rule {
            name: "Prueba".into(),
            on: true,
            when: when.into(),
            value: value.into(),
            then: "bar".into(),
            target: String::new(),
        }
    }
    fn at(hour: u32, minute: u32) -> Situation {
        Situation {
            minute: hour * 60 + minute,
            ..Default::default()
        }
    }
    #[test]
    fn conditions() {
        let night = rule("hours", "22:00-07:00");
        for (hour, minute, on) in [
            (21, 59, false),
            (22, 0, true),
            (3, 0, true),
            (6, 59, true),
            (7, 0, false),
        ] {
            assert_eq!(holds(&night, &at(hour, minute)), on, "{hour}:{minute}");
        }
        assert!(holds(&rule("hours", "09:00-18:00"), &at(9, 0)));
        assert!(!holds(&rule("hours", "09:00-18:00"), &at(18, 0)));
        assert!(holds(&rule("hours", "20:30"), &at(23, 0)));
        assert!(!holds(&rule("hours", "cualquiera"), &at(12, 0)));
        let s = Situation {
            app: r"c:\editor.exe".into(),
            screens: 2,
            battery: Some((18, false)),
            network: "Casa".into(),
            idle: Duration::from_secs(600),
            ..Default::default()
        };
        for (when, value, on) in [
            ("app", r"C:\Editor.exe", true),
            ("app", "", false),
            ("screen", "2", true),
            ("screen", "3", false),
            ("battery", "20 %", true),
            ("battery", "15", false),
            ("unplugged", "", true),
            ("network", "casa", true),
            ("network", "", false),
            ("idle", "10", true),
            ("idle", "11", false),
        ] {
            assert_eq!(holds(&rule(when, value), &s), on, "{when} {value}");
        }
        assert!(!holds(&rule("unplugged", ""), &at(1, 0)));
    }
    #[test]
    fn calm_and_paused() {
        let rules = [rule("screen", "2"), Rule::default()];
        let one = Situation {
            screens: 1,
            ..Default::default()
        };
        let two = Situation {
            screens: 2,
            ..Default::default()
        };
        let mut m = vec![Memory::default(); 2];
        let start = Instant::now();
        assert!(decide(&rules, &one, &m, start).is_empty());
        let begin = Change {
            rule: 0,
            start: true,
        };
        assert_eq!(decide(&rules, &two, &m, start), [begin]);
        m[0].active = true;
        m[0].changed = Some(start);
        // Un cable flojo no la prende y apaga.
        assert!(decide(&rules, &one, &m, start + CALM / 2).is_empty());
        let end = decide(&rules, &one, &m, start + CALM);
        assert_eq!((end[0].rule, end[0].start), (0, false));
        m[0].paused = true;
        assert_eq!(decide(&rules, &two, &m, start + CALM).len(), 1);
    }
    fn acts(rules: &mut Rules, rule: usize, from: &Config, to: &Config) {
        rules.active.push(Active {
            rule,
            patches: diff(from, to),
            wall: false,
            dock: false,
            text: String::new(),
        })
    }
    #[test]
    fn what_the_person_changes_stays() {
        let own = Config::factory();
        let mut shown = own.clone();
        shown.bar = false;
        shown.size = 60;
        let mut rules = Rules::default();
        acts(&mut rules, 0, &own, &shown);
        // El archivo sigue con lo de la persona y al releerlo vuelve lo de la regla.
        assert_eq!(rules.plain(&shown), own);
        assert_eq!(rules.dressed(&own), shown);
        let mut touched = shown.clone();
        touched.size = 44;
        assert_eq!(rules.plain(&touched).size, 44);
        let (end, _) = rules.release(0, &touched).unwrap();
        assert!(end.bar && end.size == 44);
        assert!(rules.active.is_empty());
    }
    #[test]
    fn two_rules_over_the_same_thing() {
        let own = Config::factory();
        let with = |size| Config {
            size,
            ..own.clone()
        };
        for first in [0, 1] {
            let mut rules = Rules::default();
            acts(&mut rules, 0, &own, &with(60));
            acts(&mut rules, 1, &with(60), &with(40));
            assert_eq!(rules.plain(&with(40)), own);
            let (c, _) = rules.release(first, &with(40)).unwrap();
            assert_eq!(c.size, if first == 0 { 40 } else { 60 });
            let (c, _) = rules.release(1 - first, &c).unwrap();
            assert_eq!(c, own);
        }
    }
    #[test]
    fn examples_are_valid_and_off() {
        let list = examples();
        assert!(valid(&list) && list.len() == 4 && list.iter().all(|r| !r.on));
        for r in &list {
            let known = r.then != "profile" || profiles::find(&r.target).is_some();
            assert!(known, "{}", r.name);
        }
        assert_eq!(describe(&list[1]), "Poca batería 20 · Ocultar dock");
        let mut bad = list;
        bad[0].then = "comando".into();
        assert!(!valid(&bad));
    }
}
