//! Elegir el modelo del asistente: los que ofrece el servicio, con un buscador y lo que dice de cada
//! uno. La lista se ve igual en Personalización y arriba de la conversación.
use super::{settings::TOP, *};
use crate::{hooks::Mood, mind::client::Model};

/// Alto de cada modelo: nombre y, abajo, lo que se sabe.
pub const TALL: i32 = 50;

/// Los que tienen todo lo escrito, en el nombre, en lo que se manda o en lo que se dice de ellos.
pub fn matching<'a>(all: &'a [Model], query: &str) -> Vec<&'a Model> {
    let query = crate::search::fold(query);
    let words: Vec<_> = query.split_whitespace().collect();
    all.iter()
        .filter(|m| {
            words.is_empty() || {
                let text = format!("{} {} {}", m.name, m.id, m.about());
                let text = crate::search::fold(&text);
                words.iter().all(|w| text.contains(w))
            }
        })
        .collect()
}
/// Lo escrito como nombre de un modelo que no está en la lista. Nada: ya está, o no es un nombre.
pub fn other(all: &[Model], query: &str) -> Option<String> {
    let text = query.trim();
    let fine = text.len() >= 2 && text.len() <= 200 && !text.contains(char::is_whitespace);
    (fine && !all.iter().any(|m| m.id == text)).then(|| text.to_owned())
}
impl Panel {
    /// El nombre del modelo elegido, como lo llama su servicio.
    pub(super) fn model_name(&self, c: &Config) -> String {
        let id = c.mind.model();
        let own = self.web.models.iter().find(|m| m.id == id);
        own.map_or(id, Model::title).to_owned()
    }
}
impl Painter<'_> {
    /// Un modelo. `first` es el que elige Enter.
    pub(super) fn model(
        &mut self,
        m: &Model,
        [x, y, w, h]: Area,
        on: bool,
        first: bool,
        act: Action,
    ) {
        let (b, t) = (self.b, self.t);
        let area = [x, y, w, h - 4];
        if y + h > self.p.top && y < self.p.top + self.p.height {
            if on || first {
                b.rect(
                    x,
                    y,
                    w,
                    h - 4,
                    t.inner,
                    if on { t.tile } else { self.surface },
                )
            }
            self.glow(area, t.inner);
            let mut right = x + w - 12;
            if on {
                b.glyph("\u{e73e}", [right - 20, y, 20, h - 4], 13, t.accent);
                right -= 28
            }
            if m.free {
                let text = tr!("Gratis");
                let own = b.measure(text, 11, true) + 16;
                right -= own;
                b.rect(
                    right,
                    y + (h - 4) / 2 - 10,
                    own,
                    20,
                    10,
                    alpha(t.accent, 0.18),
                );
                b.text(
                    text,
                    [right, y + (h - 4) / 2 - 10, own, 20],
                    11,
                    t.accent,
                    true,
                    true,
                );
                right -= 8
            }
            let wide = right - x - 14;
            b.text(m.title(), [x + 14, y + 4, wide, 22], 13, t.fg, on, false);
            // Con nombre propio, abajo va además lo que se manda: hay varios que se llaman igual.
            let mut about = m.about();
            if m.free {
                about = about.split(" · ").skip(1).collect::<Vec<_>>().join(" · ")
            }
            if !m.name.is_empty() {
                about = if about.is_empty() {
                    m.id.clone()
                } else {
                    format!("{about} · {}", m.id)
                }
            }
            b.text(
                &about,
                [x + 14, y + 24, wide, 18],
                11,
                t.muted,
                false,
                false,
            );
        }
        let name = match m.about() {
            s if s.is_empty() => m.title().to_owned(),
            s => format!("{}, {s}", m.title()),
        };
        self.push(area, &name, act);
        self.option(true, on)
    }
    pub(super) fn models(&mut self, c: &Config) {
        let (b, t, l) = (self.b, self.t, self.l);
        let web = std::mem::take(&mut self.p.web);
        let list = matching(&web.models, &self.p.find);
        let other = other(&web.models, &self.p.find);
        let (left, wide) = (l.left + 8, l.edge - l.left - 8);
        let top = TOP + 42;
        // Mientras se busca la lista, o si no vino, se dice arriba de lo que ya se sabía.
        let told = matches!(web.mind.mood, Mood::Busy | Mood::Bad);
        let head = if told { 30 } else { 0 };
        if told {
            self.health(
                web.mind.mood,
                &web.mind.text,
                [left + 6, top, wide - 6, 26],
                1,
            )
        }
        if list.is_empty() && other.is_none() {
            let bare = self.p.find.is_empty();
            if !(bare && web.mind.mood == Mood::Busy) {
                let text = if bare {
                    tr!("No hay una lista: escribí el nombre del modelo")
                } else {
                    tr!("Nada coincide")
                };
                b.text(text, [left, 200, wide, 40], 15, t.fg, true, true)
            }
            self.p.web = web;
            return;
        }
        let rows = list.len() as i32 + other.is_some() as i32 + 1;
        self.begin_list(top + head, self.p.room() - 42 - head, rows * TALL);
        let now = c.mind.model();
        let searching = !self.p.find.is_empty();
        let mut y = top + head - self.p.scroll;
        for (i, m) in list.iter().enumerate() {
            let act = Action::Picked(m.id.clone());
            self.model(
                m,
                [left, y, wide, TALL],
                m.id == now,
                searching && i == 0,
                act,
            );
            y += TALL
        }
        if let Some(name) = other {
            let text = say!("Usar «{name}»", "Use “{name}”");
            let area = [left, y, wide, 36];
            self.button(area, &text, Action::Picked(name), false)
        } else {
            let text = tr!("¿No está? Escribí su nombre tal como lo llama el servicio");
            b.text(
                text,
                [left + 14, y, wide - 20, 30],
                12,
                t.muted,
                false,
                false,
            )
        }
        self.end_list();
        self.p.web = web
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn models_are_found_by_what_they_do() {
        let one = |id: &str, name: &str, free, sees| Model {
            id: id.into(),
            name: name.into(),
            free,
            sees,
            room: 128,
            ..Default::default()
        };
        let all = [
            one("openrouter/free", "Free Models Router", true, Some(true)),
            one("z-ai/glm-5.3:free", "GLM 5.3", true, None),
            one("acme/grande", "Grande", false, Some(true)),
        ];
        let ids =
            |q: &str| -> Vec<String> { matching(&all, q).iter().map(|m| m.id.clone()).collect() };
        assert_eq!(ids("").len(), 3);
        assert_eq!(ids("GLM free"), ["z-ai/glm-5.3:free"]);
        assert_eq!(ids("imágenes gratis"), ["openrouter/free"]);
        assert!(ids("nada de eso").is_empty());
        // Lo que no está se puede usar igual, si parece un nombre.
        assert_eq!(other(&all, " acme/otro "), Some("acme/otro".into()));
        assert_eq!(
            (other(&all, "acme/grande"), other(&all, "dos palabras")),
            (None, None)
        );
    }
}
