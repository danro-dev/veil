//! Reglas en Personalización: la lista y la edición de una.
use super::{
    settings::{Kind, Row, TOP},
    *,
};
use crate::rules::{self, Do, Part, Rule, THEN, WHEN};

impl Panel {
    pub(super) fn rules_list(&self, c: &Config) -> Vec<Row> {
        let mut rows = vec![
            Row::title("Reglas"),
            Row::note(
                "Cuando algo se cumple, VEIL cambia lo que elijas; al terminar, vuelve lo de antes.",
                1,
            ),
        ];
        for (i, r) in c.rules.iter().enumerate() {
            let now = self.rules.iter().any(|a| a.0 == i);
            let state = match (r.on, now) {
                (true, true) => "En curso",
                (true, false) => "Encendida",
                _ => "Apagada",
            };
            let kind = Kind::Pair(
                state.into(),
                Action::Rule(Do::Flip(i)),
                "Editar".into(),
                Action::Rule(Do::Edit(i)),
            );
            rows.push(Row::new(&r.name, "", kind).words("regla automático cuando"))
        }
        rows.push(Row::button("Otra regla", "Agregar", Action::Rule(Do::Add)));
        rows
    }
    /// Nombre de una aplicación de la lista, por su clave.
    pub(super) fn app_name(&self, key: &str) -> String {
        let known = self.apps.iter().find(|a| a.0 == key);
        known.map_or_else(|| crate::shell::stem(key), |a| a.1.clone())
    }
    pub(super) fn rule_rows(&self, i: usize, c: &Config) -> Vec<Row> {
        let Some(r) = c.rules.get(i) else {
            return vec![];
        };
        let input = |label: &str, part| Row::new(label, "", Kind::Input(Field::Rule(i, part)));
        let whens = WHEN.iter().map(|(id, name, _)| {
            let go = Action::Rule(Do::When(i, id));
            (name.to_string(), go, r.when == *id)
        });
        let thens = THEN.iter().map(|(id, name)| {
            let go = Action::Rule(Do::Then(i, id));
            (name.to_string(), go, r.then == *id)
        });
        let mut rows = vec![
            Row::new(
                "Usar esta regla",
                "",
                Kind::Switch(Action::Rule(Do::Flip(i)), r.on),
            ),
            input("Nombre", Part::Name),
            Row::new("Cuando", "", Kind::Names(whens.collect())),
        ];
        let choose = |label: &str, now: String, part| {
            let text = if now.is_empty() {
                "Elegir…".into()
            } else {
                now
            };
            Row::new(label, "", Kind::Button(text, Action::RulePick(i, part)))
        };
        match r.when.as_str() {
            "app" => {
                let name = if r.value.is_empty() {
                    String::new()
                } else {
                    self.app_name(&r.value)
                };
                rows.push(choose("Qué aplicación", name, Part::Value))
            }
            "unplugged" => {}
            when => {
                let hint = WHEN.iter().find(|w| w.0 == when).map_or("", |w| w.2);
                rows.push(input(hint, Part::Value))
            }
        }
        rows.push(Row::new("Entonces", "", Kind::Names(thens.collect())));
        let target = r.target.clone();
        match r.then.as_str() {
            "profile" => {
                let name = self.profiles.iter().find(|p| p.0 == target);
                let name = name.map_or(target.clone(), |p| p.1.clone());
                rows.push(choose("Qué perfil", name, Part::Target))
            }
            "theme" => {
                let name = self.themes.iter().find(|t| t.0 == target);
                let name = name.map_or(target.clone(), |t| t.1.name.clone());
                rows.push(choose("Qué tema", name, Part::Target))
            }
            "space" => rows.push(choose("Qué espacio", target, Part::Target)),
            "scene" => {
                let known = self.back.scenes.iter().find(|k| k.scene.id == target);
                let name = known.map_or(target.clone(), |k| k.scene.name.clone());
                rows.push(choose("Qué escena", name, Part::Target))
            }
            "wallpaper" => {
                let text = if target.is_empty() {
                    "Elegir…".into()
                } else {
                    crate::shell::stem(&target)
                };
                let go = Action::Rule(Do::File(i));
                rows.push(Row::button("Qué imagen", &text, go))
            }
            "notice" => rows.push(input("Qué dice", Part::Target)),
            _ => {}
        }
        rows.push(Row::note(note(r), 1));
        rows.push(Row::button(
            "Ya no la quiero",
            "Quitar regla",
            Action::Rule(Do::Drop(i)),
        ));
        rows
    }
    pub(super) fn rule_choices(&self, i: usize, c: &Config) -> Vec<(String, String, &'static str)> {
        let Some(r) = c.rules.get(i) else {
            return vec![];
        };
        if self.rule_part == Part::Value {
            let apps = self.apps.iter();
            return apps
                .map(|a| (a.0.clone(), a.1.clone(), "Aplicación"))
                .collect();
        }
        match r.then.as_str() {
            "profile" => {
                let list = self.profiles.iter();
                list.map(|p| (p.0.clone(), p.1.clone(), "Perfil")).collect()
            }
            "theme" => {
                let list = self.themes.iter();
                list.map(|t| (t.0.clone(), t.1.name.clone(), "Tema"))
                    .collect()
            }
            "space" => {
                let list = c.spaces.iter();
                list.map(|s| (s.name.clone(), s.name.clone(), "Espacio"))
                    .collect()
            }
            "scene" => self.known_scenes(),
            _ => vec![],
        }
    }
}
fn note(r: &Rule) -> &'static str {
    match (r.when.as_str(), r.then.as_str()) {
        ("hours", _) if !r.value.contains('-') => {
            "Una hora sola cambia y queda así. Con dos, «22:00-07:00», al terminar vuelve lo de antes."
        }
        (_, "space" | "notice" | "rest") => "Ocurre una vez cada vez que se cumple.",
        (_, "dock") => "Acercá el puntero al borde para verlo igual.",
        _ => "Al terminar vuelve lo de antes, salvo lo que hayas cambiado vos mientras tanto.",
    }
}
impl Painter<'_> {
    pub(super) fn rule(&mut self, i: usize, unit: i32, c: &Config) {
        let title = c.rules.get(i).map(rules::describe);
        self.heading(&title.unwrap_or("Esa regla ya no está".into()));
        let rows = self.p.rule_rows(i, c);
        self.rows_list(rows, TOP + 42, unit, c)
    }
}
