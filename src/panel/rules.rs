//! Reglas en Personalización: la lista y la edición de una.
use super::{
    settings::{Kind, Row, TOP},
    *,
};
use crate::rules::{self, Do, Part, Rule, THEN, WHEN};

impl Panel {
    pub(super) fn rules_list(&self, c: &Config) -> Vec<Row> {
        let mut rows = vec![
            Row::title(tr!("Reglas")),
            Row::note(
                tr!("Cuando algo se cumple, VEIL cambia lo que elijas; al terminar, vuelve lo de antes."),
                1,
            ),
        ];
        for (i, r) in c.rules.iter().enumerate() {
            let now = self.rules.iter().any(|a| a.0 == i);
            let state = match (r.on, now) {
                (true, true) => tr!("En curso"),
                (true, false) => tr!("Encendida"),
                _ => tr!("Apagada"),
            };
            let kind = Kind::Pair(
                state.into(),
                Action::Rule(Do::Flip(i)),
                tr!("Editar").into(),
                Action::Rule(Do::Edit(i)),
            );
            rows.push(Row::new(tr!(&r.name), "", kind).words(tr!("regla automático cuando")))
        }
        rows.push(Row::button(
            tr!("Otra regla"),
            tr!("Agregar"),
            Action::Rule(Do::Add),
        ));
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
            (tr!(name).to_owned(), go, r.when == *id)
        });
        let thens = THEN.iter().map(|(id, name)| {
            let go = Action::Rule(Do::Then(i, id));
            (tr!(name).to_owned(), go, r.then == *id)
        });
        let mut rows = vec![
            Row::new(
                tr!("Usar esta regla"),
                "",
                Kind::Switch(Action::Rule(Do::Flip(i)), r.on),
            ),
            input(tr!("Nombre"), Part::Name),
            Row::new(tr!("Cuando"), "", Kind::Names(whens.collect())),
        ];
        let choose = |label: &str, now: String, part| {
            let text = if now.is_empty() {
                tr!("Elegir…").into()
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
                rows.push(choose(tr!("Qué aplicación"), name, Part::Value))
            }
            "unplugged" => {}
            when => {
                let hint = WHEN.iter().find(|w| w.0 == when).map_or("", |w| tr!(w.2));
                rows.push(input(hint, Part::Value))
            }
        }
        rows.push(Row::new(tr!("Entonces"), "", Kind::Names(thens.collect())));
        let target = r.target.clone();
        match r.then.as_str() {
            "profile" => {
                let name = self.profiles.iter().find(|p| p.0 == target);
                let name = name.map_or(target.clone(), |p| p.1.clone());
                rows.push(choose(tr!("Qué perfil"), name, Part::Target))
            }
            "theme" => {
                let name = self.themes.iter().find(|t| t.0 == target);
                let name = name.map_or(target.clone(), |t| t.1.name.clone());
                rows.push(choose(tr!("Qué tema"), name, Part::Target))
            }
            "space" => rows.push(choose(tr!("Qué espacio"), target, Part::Target)),
            "scene" => {
                let known = self.back.scenes.iter().find(|k| k.scene.id == target);
                let name = known.map_or(target.clone(), |k| k.scene.name.clone());
                rows.push(choose(tr!("Qué escena"), name, Part::Target))
            }
            "wallpaper" => {
                let text = if target.is_empty() {
                    tr!("Elegir…").into()
                } else {
                    crate::shell::stem(&target)
                };
                let go = Action::Rule(Do::File(i));
                rows.push(Row::button(tr!("Qué imagen"), &text, go))
            }
            "notice" => rows.push(input(tr!("Qué dice"), Part::Target)),
            "hook" => {
                let flow = c.hooks.list.iter().find(|f| f.id == target);
                let name = flow.map_or(String::new(), |f| f.name.clone());
                rows.push(choose(tr!("Qué automatización"), name, Part::Target))
            }
            _ => {}
        }
        rows.push(Row::note(note(r), 1));
        rows.push(Row::button(
            tr!("Ya no la quiero"),
            tr!("Quitar regla"),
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
                .map(|a| (a.0.clone(), a.1.clone(), tr!("Aplicación")))
                .collect();
        }
        match r.then.as_str() {
            "profile" => {
                let list = self.profiles.iter();
                list.map(|p| (p.0.clone(), p.1.clone(), tr!("Perfil")))
                    .collect()
            }
            "theme" => {
                let list = self.themes.iter();
                list.map(|t| (t.0.clone(), t.1.name.clone(), tr!("Tema")))
                    .collect()
            }
            "space" => {
                let list = c.spaces.iter();
                list.map(|s| (s.name.clone(), s.name.clone(), tr!("Espacio")))
                    .collect()
            }
            "scene" => self.known_scenes(),
            "hook" => {
                let list = c.hooks.list.iter();
                list.map(|f| (f.id.clone(), f.name.clone(), tr!("Automatización")))
                    .collect()
            }
            _ => vec![],
        }
    }
}
fn note(r: &Rule) -> &'static str {
    match (r.when.as_str(), r.then.as_str()) {
        ("hours", _) if !r.value.contains('-') => {
            tr!("Una hora sola cambia y queda así. Con dos, «22:00-07:00», al terminar vuelve lo de antes.")
        }
        (_, "space" | "notice" | "rest" | "hook") => tr!("Ocurre una vez cada vez que se cumple."),
        (_, "dock") => tr!("Acercá el puntero al borde para verlo igual."),
        _ => tr!("Al terminar vuelve lo de antes, salvo lo que hayas cambiado vos mientras tanto."),
    }
}
impl Painter<'_> {
    pub(super) fn rule(&mut self, i: usize, unit: i32, c: &Config) {
        let title = c.rules.get(i).map(rules::describe);
        self.heading(&title.unwrap_or(tr!("Esa regla ya no está").into()));
        let rows = self.p.rule_rows(i, c);
        self.rows_list(rows, TOP + 42, unit, c)
    }
}
