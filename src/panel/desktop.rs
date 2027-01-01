//! Sección Widgets: los widgets puestos, las opciones de cada uno y la vista de reposo.
use super::{settings::*, *};
use crate::{
    desk::{self, Spot},
    rest,
    scene::Opt,
};
use std::path::Path;
use toml::Value;

/// Lo que se puede pedir de los widgets y de la vista de reposo.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Modo edición, con un widget elegido si se dice cuál.
    Edit(Option<String>),
    /// Uno nuevo, por su tipo, en el primer hueco.
    Add(&'static str),
    Options(String),
    /// Elige de una lista el valor de esa opción del widget que se está mirando.
    Pick(String),
    Remove(String),
    /// Opción del widget que se está mirando.
    Set(String, Value),
    Nudge(String, i32),
    Folder(String),
    /// Agrega un acceso: un archivo o una carpeta.
    AddLink(bool),
    DropLink(usize),
    /// Abre la vista de reposo.
    Rest,
    RestFolder,
    Block(&'static str),
    /// Prepara el protector de pantalla y abre el panel de Windows.
    Saver,
}
fn name_of(path: &str) -> String {
    let path = Path::new(path);
    let name = path.file_stem().or(path.file_name());
    name.map_or(path.to_string_lossy(), |n| n.to_string_lossy())
        .into_owned()
}
impl Panel {
    /// Un widget puesto, por su identificador.
    pub fn placed<'a>(&self, c: &'a Config) -> Option<&'a Spot> {
        c.desk.iter().find(|s| s.id == self.widget)
    }
    /// Opción del widget que se está mirando.
    pub fn option(&self, c: &Config, id: &str) -> Option<Opt> {
        let kind = &self.placed(c)?.kind;
        desk::options(kind).into_iter().find(|o| o.id == id)
    }
    /// Reloj, Reloj 2, Reloj 3: iguales de nombre se distinguen por su orden.
    pub fn widget_name(c: &Config, i: usize) -> String {
        let s = &c.desk[i];
        let name = desk::find(&s.kind).map_or(tr!("Widget de otra versión"), |k| tr!(k.name));
        let before = c.desk[..i].iter().filter(|o| o.kind == s.kind).count();
        match before {
            0 => name.into(),
            n => format!("{name} {}", n + 1),
        }
    }
    pub(super) fn desk_rows(&self, c: &Config) -> Vec<Row> {
        let run = |what| Action::Desk(what);
        let set = |key: &'static str, now: &str, items: &[(&'static str, &'static str)]| {
            let items = items.iter();
            let items = items.map(|(l, v)| (*l, Action::Set(key, v), now == *v));
            Kind::Choice(items.collect())
        };
        let mut rows = vec![Row::title(tr!("Agregar al escritorio"))];
        rows.extend(desk::Group::ALL.map(|g| {
            Row::new(g.name(), "", Kind::Widgets(g)).words(tr!(
                "widget reloj notas tareas clima fotos calendario poner nuevo"
            ))
        }));
        rows.extend([
            Row::note(
                tr!("Van sobre el fondo, detrás de tus ventanas. Con Windows + D los ves."),
                1,
            ),
            Row::title(tr!("Los que tenés")),
            Row::toggle(Toggle::Desk, c).words(tr!("escritorio reloj notas")),
            Row::button(
                tr!("Lugar y tamaño"),
                tr!("Mover y ordenar"),
                run(Do::Edit(None)),
            )
            .words(tr!("editar escritorio arrastrar agregar grilla bandeja")),
        ]);
        if c.desk.is_empty() {
            rows.push(Row::note(tr!("Todavía no pusiste ninguno."), 1))
        }
        rows.extend(c.desk.iter().enumerate().map(|(i, s)| {
            let kind = Kind::Pair(
                tr!("Opciones").into(),
                run(Do::Options(s.id.clone())),
                tr!("Quitar").into(),
                run(Do::Remove(s.id.clone())),
            );
            Row::new(&Self::widget_name(c, i), "", kind).words(tr!("widget escritorio"))
        }));
        let r = &c.rest;
        rows.extend([
            Row::title(tr!("Vista de reposo")),
            Row::button(
                tr!("Tu hora, tu música y tu fondo"),
                tr!("Verla ahora"),
                run(Do::Rest),
            )
            .words(tr!("reposo descanso pantalla completa")),
            Row::knob(Knob::RestIdle),
            Row::new(
                tr!("Bloqueo"),
                "rest.lock",
                set(
                    "rest.lock",
                    &r.lock,
                    &[
                        (tr!("Nunca"), "never"),
                        (tr!("Al volver"), "after"),
                        (tr!("Al entrar"), "now"),
                    ],
                ),
            )
            .words(tr!("sesión clave seguridad")),
            Row::knob(Knob::RestGrace).unless(r.lock == "never", tr!("Solo si se bloquea")),
            Row::note(
                tr!("La vista de reposo no protege tu sesión. Para eso, activá el bloqueo."),
                1,
            ),
            Row::new(
                tr!("Fondo"),
                "rest.background",
                set(
                    "rest.background",
                    &r.background,
                    &[
                        (tr!("El tuyo"), "wallpaper"),
                        (tr!("Color"), "color"),
                        (tr!("Carpeta"), "folder"),
                        (tr!("Escena"), "scene"),
                    ],
                ),
            ),
        ]);
        if r.background == "folder" {
            let text = if r.folder.is_empty() {
                tr!("Elegir…").into()
            } else {
                name_of(&r.folder)
            };
            let mut row = Row::button(tr!("Carpeta de imágenes"), &text, run(Do::RestFolder));
            row.keys = vec!["rest.folder"];
            rows.push(row)
        }
        if r.background == "scene" {
            let known = self.back.scenes.iter().find(|k| k.scene.id == r.scene);
            let text = known.map_or(tr!("Elegir…"), |k| &k.scene.name);
            let pick = Action::Pick(Pick::RestScene);
            let mut row = Row::button(tr!("Escena de reposo"), text, pick);
            row.keys = vec!["rest.scene"];
            rows.push(row)
        }
        let picture = matches!(r.background.as_str(), "wallpaper" | "folder");
        rows.extend([
            Row::knob(Knob::RestBlur).unless(!picture, tr!("Solo con una imagen")),
            Row::knob(Knob::RestDim).unless(!picture, tr!("Solo con una imagen")),
        ]);
        let blocks = rest::BLOCKS.map(|(label, id)| {
            let on = r.blocks.iter().any(|b| b == id);
            (tr!(label), run(Do::Block(id)), on)
        });
        rows.push(Row::title(tr!(
            "Qué muestra. Las notas las ve cualquiera que pase."
        )));
        rows.push(Row::new("", "rest.blocks", Kind::Grid(blocks.to_vec())));
        if r.blocks.iter().any(|b| b == "notas") {
            let text = if r.note.is_empty() {
                tr!("La primera")
            } else {
                &r.note
            };
            let mut row = Row::button(tr!("Nota de reposo"), text, Action::Pick(Pick::RestNote));
            row.keys = vec!["rest.note"];
            rows.push(row)
        }
        rows.extend([
            Row::new(
                tr!("Lugar del texto"),
                "rest.layout",
                set(
                    "rest.layout",
                    &r.layout,
                    &[
                        (tr!("Centro"), "center"),
                        (tr!("Izquierda"), "left"),
                        (tr!("Esquina"), "corner"),
                    ],
                ),
            ),
            Row::new(
                tr!("En qué pantallas"),
                "rest.screens",
                set(
                    "rest.screens",
                    &r.screens,
                    &[
                        (tr!("Todas"), "all"),
                        (tr!("Principal"), "main"),
                        (tr!("Resto negro"), "black"),
                    ],
                ),
            )
            .words("monitor"),
            Row::new(tr!("Atajo de la vista"), "", Kind::Key("reposo.abrir")),
            Row::button(
                tr!("Protector de pantalla"),
                tr!("Preparar…"),
                run(Do::Saver),
            )
            .words(tr!("windows salvapantallas")),
            Row::note(
                tr!("Copia VEIL como protector y abre el panel de Windows para que lo elijas vos."),
                1,
            ),
        ]);
        rows
    }
    /// Una fila por opción del widget, sin escribirlas a mano.
    pub(super) fn widget_rows(&self, c: &Config) -> Vec<Row> {
        let Some(s) = self.placed(c) else {
            return vec![];
        };
        let set = |o: &Opt, v: Value| Action::Desk(Do::Set(o.id.clone(), v));
        let mut rows = vec![];
        let values = s.all();
        if s.kind != "scene" {
            rows.push(Row::new(tr!("Vista previa"), "", Kind::Portrait))
        }
        for (i, o) in desk::options(&s.kind).into_iter().enumerate() {
            let now = s.value(&o);
            let text = now.as_str().unwrap_or_default().to_owned();
            let picked = |name: Option<String>, none: &str| {
                let name = name.unwrap_or(none.into());
                Kind::Button(name, Action::Desk(Do::Pick(o.id.clone())))
            };
            let kind = match o.kind.as_str() {
                "range" => {
                    let v = now.as_float().unwrap_or(o.min);
                    Kind::Range(i, Box::new(o.clone()), v)
                }
                "toggle" => {
                    let on = now.as_bool().unwrap_or(false);
                    Kind::Switch(set(&o, (!on).into()), on)
                }
                "choice" => {
                    let items = o.items.iter().map(|v| {
                        let value = v.value.clone();
                        (v.label.clone(), set(&o, value.into()), v.value == text)
                    });
                    Kind::Names(items.collect())
                }
                "folder" => {
                    let pick = Action::Desk(Do::Folder(o.id.clone()));
                    if text.is_empty() {
                        Kind::Button(tr!("Elegir…").into(), pick)
                    } else {
                        Kind::Pair(
                            name_of(&text),
                            pick,
                            tr!("Quitar").into(),
                            set(&o, "".into()),
                        )
                    }
                }
                "zone" => {
                    let zone = crate::system::zone_time(&text).map(|_| crate::zones::label(&text));
                    picked(zone, tr!("La de este equipo"))
                }
                "scene" => {
                    let known = self.back.scenes.iter().find(|k| k.scene.id == text);
                    picked(known.map(|k| k.scene.name.clone()), tr!("Elegir…"))
                }
                "action" => {
                    let known = crate::catalog::find(&text);
                    picked(known.map(|a| a.title.into()), tr!("Nada"))
                }
                "note" => picked((!text.is_empty()).then_some(text), tr!("La propia")),
                "links" => {
                    let list = now.as_array().cloned().unwrap_or_default();
                    let paths = list.iter().filter_map(Value::as_str).enumerate();
                    rows.push(Row::new(
                        tr!("Agregar una aplicación"),
                        "",
                        Kind::Button(tr!("Elegir…").into(), Action::Desk(Do::Pick(o.id.clone()))),
                    ));
                    rows.push(Row::new(
                        tr!("Agregar otra cosa"),
                        "",
                        Kind::Pair(
                            tr!("Archivo…").into(),
                            Action::Desk(Do::AddLink(false)),
                            tr!("Carpeta…").into(),
                            Action::Desk(Do::AddLink(true)),
                        ),
                    ));
                    rows.extend(paths.map(|(i, path)| {
                        let known = self.links.iter().find(|l| l.1 == path);
                        let name = known.map_or_else(|| name_of(path), |l| l.0.clone());
                        Row::button(&name, tr!("Quitar"), Action::Desk(Do::DropLink(i)))
                    }));
                    continue;
                }
                _ => Kind::Input(Field::Widget {
                    widget: s.id.clone(),
                    id: o.id.clone(),
                }),
            };
            let why = desk::idle(&s.kind, &o.id, &values);
            rows.push(Row::new(&o.label, "", kind).unless(why.is_some(), why.unwrap_or_default()))
        }
        if rows.is_empty() {
            rows.push(Row::note(tr!("Este widget no tiene opciones."), 1))
        }
        rows.push(Row::title(""));
        rows.push(Row::new(
            tr!("Lugar y tamaño"),
            "",
            Kind::Pair(
                tr!("Mover y ordenar").into(),
                Action::Desk(Do::Edit(Some(s.id.clone()))),
                tr!("Quitar").into(),
                Action::Desk(Do::Remove(s.id.clone())),
            ),
        ));
        if matches!(s.kind.as_str(), "notes" | "tasks" | "habits") {
            rows.push(Row::note(
                tr!("Al quitarlo, su texto queda en la carpeta «notas» de VEIL."),
                1,
            ))
        }
        rows
    }
    /// Lo que se puede elegir para la opción del widget: valor, nombre y detalle.
    pub(super) fn widget_choices(&self, c: &Config) -> Vec<(String, String, &'static str)> {
        let Some(o) = self.picked(c) else {
            return vec![];
        };
        match o.kind.as_str() {
            "zone" => self.zone_choices(tr!("La de este equipo")),
            "scene" => self.known_scenes(),
            "action" => {
                let none = (String::new(), tr!("Nada").into(), "");
                std::iter::once(none)
                    .chain(self.choices(Pick::Extra, c))
                    .collect()
            }
            "note" => {
                let none = (String::new(), tr!("La propia").into(), "");
                let list = desk::notes()
                    .into_iter()
                    .map(|id| (id.clone(), id, tr!("Nota")));
                std::iter::once(none).chain(list).collect()
            }
            _ => {
                let links = self.links.iter();
                links
                    .map(|(name, path)| (path.clone(), name.clone(), tr!("Aplicación")))
                    .collect()
            }
        }
    }
    pub(super) fn known_scenes(&self) -> Vec<(String, String, &'static str)> {
        let list = self.back.scenes.iter().map(|k| &k.scene);
        list.map(|s| (s.id.clone(), s.name.clone(), tr!("Escena")))
            .collect()
    }
    /// La opción que se elige de una lista: la que se tocó o, si no, la primera que haya.
    pub fn picked(&self, c: &Config) -> Option<Opt> {
        let mut all = desk::options(&self.placed(c)?.kind);
        all.retain(listed);
        let own = all.iter().position(|o| o.id == self.chosen);
        (!all.is_empty()).then(|| all.swap_remove(own.unwrap_or(0)))
    }
}
/// Las opciones que se eligen de una lista aparte.
fn listed(o: &Opt) -> bool {
    matches!(
        o.kind.as_str(),
        "zone" | "scene" | "note" | "links" | "action"
    )
}
/// Alto de una tarjeta de la galería, con su aire.
pub(super) const CARD: i32 = 142;
impl Painter<'_> {
    /// Un estante de la galería: los widgets de un grupo, dibujados de verdad.
    pub(super) fn widget_shelf(&mut self, group: desk::Group, y: i32, c: &Config, visible: bool) {
        let (b, t) = (self.b, self.t);
        let kinds = group.kinds();
        let room = [self.l.edge - self.l.text, CARD - 6];
        let cols = self.l.shelf();
        let wide = (room[0] - 6 * (cols as i32 - 1)) / cols as i32;
        // El dibujo no crece con la ventana: así no hay que rehacerlos todos en cada tirón.
        let inside = [137, room[1] - 40];
        if visible {
            b.text(
                group.name(),
                [self.l.text, y, room[0], 26],
                13,
                t.fg,
                true,
                false,
            );
            let ids: Vec<_> = kinds.iter().map(|k| k.id).collect();
            self.p.samples.shelf(&ids, inside, c, t, b.zoom())
        }
        for (i, k) in kinds.iter().enumerate() {
            let (col, row) = ((i % cols) as i32, (i / cols) as i32);
            let area = [
                self.l.text + col * (wide + 6),
                y + 28 + row * CARD,
                wide,
                room[1],
            ];
            let [x, top, w, h] = area;
            let action = Action::Desk(Do::Add(k.id));
            let name = tr!(k.name);
            if visible {
                b.rect(x, top, w, h, t.inner, self.surface);
                self.glow(area, t.inner);
                match self.p.samples.get(k.id) {
                    Some(film) => {
                        let size = film.size().map(|v| v as f32 / b.zoom());
                        let at = [
                            x as f32 + (w as f32 - size[0]) / 2.,
                            (top + 8) as f32 + (inside[1] as f32 - size[1]) / 2.,
                        ];
                        b.lay(&film.data, film.size(), at, 1.)
                    }
                    None => b.glyph(k.icon, [x, top, w, h - 26], 30, t.accent),
                }
                b.text(name, [x + 4, top + h - 27, w - 8, 22], 13, t.fg, true, true)
            }
            self.tip(area, tr!(k.about), action.clone());
            self.push(area, &say!("Agregar {name}", "Add {name}"), action);
        }
    }
    /// El widget que se está mirando, con sus opciones de ahora.
    pub(super) fn portrait(&mut self, y: i32, h: i32, c: &Config, visible: bool) {
        let Some(spot) = self.p.placed(c).filter(|_| visible) else {
            return;
        };
        let (b, t, spot) = (self.b, self.t, spot.clone());
        let area = [self.l.text, y + 4, self.l.edge - self.l.text, h - 12];
        b.rect(area[0], area[1], area[2], area[3], t.inner, self.surface);
        let room = [area[2] - 24, area[3] - 12];
        self.p.samples.own(&spot, room, c, t, b.zoom());
        if let Some(film) = self.p.samples.get(desk::thumbs::OWN) {
            let size = film.size().map(|v| v as f32 / b.zoom());
            let at = [
                area[0] as f32 + (area[2] as f32 - size[0]) / 2.,
                area[1] as f32 + (area[3] as f32 - size[1]) / 2.,
            ];
            b.lay(&film.data, film.size(), at, 1.)
        }
    }
    pub(super) fn widget(&mut self, unit: i32, c: &Config) {
        let i = c.desk.iter().position(|s| s.id == self.p.widget);
        let title = i.map_or(tr!("Ese widget ya no está").into(), |i| {
            Panel::widget_name(c, i)
        });
        self.heading(&title);
        let rows = self.p.widget_rows(c);
        self.rows_list(rows, TOP + 42, unit, c)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_option_has_a_control() {
        let mut c = Config::factory();
        let mut p = Panel::default();
        c.desk = desk::KINDS.iter().map(|k| desk::sample(k.id)).collect();
        for k in &desk::KINDS {
            p.widget = k.id.into();
            let options = desk::options(k.id);
            let rows = p.widget_rows(&c);
            // «Accesos» usa dos filas para su lista y todas terminan con el lugar.
            assert!(rows.len() > options.len(), "{}", k.id);
            // Cada opción de lista abre la suya, aunque haya varias.
            for o in options.iter().filter(|o| listed(o)) {
                p.chosen.clone_from(&o.id);
                assert_eq!(p.picked(&c).unwrap().id, o.id, "{}", k.id)
            }
        }
        c.desk.push(Spot {
            id: "otro".into(),
            ..desk::sample("clock")
        });
        assert_eq!(Panel::widget_name(&c, 0), "Reloj");
        assert_eq!(Panel::widget_name(&c, desk::KINDS.len()), "Reloj 2");
        p.widget = "nadie".into();
        assert!(p.widget_rows(&c).is_empty() && p.widget_choices(&c).is_empty());
    }
}
