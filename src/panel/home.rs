//! Inicio de Personalización: el escritorio en miniatura, los caminos más usados y los perfiles.
use super::{settings::*, *};
use crate::{glass, Ui};
use std::sync::mpsc::{channel, Receiver};

type Photo = ([i32; 2], Vec<u8>);
/// La vista previa. Se rehace cuando cambia la configuración, el tamaño o el fondo.
#[derive(Default)]
pub struct Hero {
    /// Imagen del fondo de Windows, leída fuera del hilo de la interfaz, y de qué archivo es.
    photo: Option<Photo>,
    path: String,
    wait: Option<Receiver<Option<Photo>>>,
    of: Option<(Config, i32)>,
    shot: Option<Canvas>,
}
impl Ui {
    /// Pide la imagen del fondo si cambió.
    pub fn ask_hero(&mut self) {
        let hero = &mut self.panel.hero;
        if hero.path == self.wall || self.wall.is_empty() {
            return;
        }
        hero.path.clone_from(&self.wall);
        let (send, wait) = channel();
        hero.wait = Some(wait);
        let (dock, wall) = (self.dock as isize, self.wall.clone());
        std::thread::spawn(move || {
            let _ = send.send(crate::library::softened(wall.as_ref(), 900, 0, 0));
            crate::events::ready(dock)
        });
    }
    /// La imagen que llegó. Devuelve si hay que volver a dibujar.
    pub fn hero_ready(&mut self) -> bool {
        let hero = &mut self.panel.hero;
        let Some(photo) = hero.wait.as_ref().and_then(|w| w.try_recv().ok()) else {
            return false;
        };
        (hero.wait, hero.photo, hero.shot) = (None, photo, None);
        self.on_page(Page::Settings)
    }
}
impl Panel {
    pub(super) fn home_rows(&self, c: &Config) -> Vec<Row> {
        // El nombre va en los dos idiomas: hay que poder encontrarlo desde el que no se entiende.
        let tongues = [("English", "en"), ("Español", "es")];
        let tongues =
            tongues.map(|(name, id)| (name, Action::Set("language", id), c.language == id));
        let mut rows = vec![
            Row::new(tr!("Tu escritorio ahora"), "", Kind::Hero),
            Row::new(
                "Language · Idioma",
                "language",
                Kind::Choice(tongues.into()),
            )
            .words("english inglés español spanish"),
            Row::title(tr!("Hacelo tuyo")),
            Row::new(tr!("Caminos"), "", Kind::Doors(self.ways(c))),
            Row::title(tr!("Perfil")),
        ];
        for (id, name, own) in &self.profiles {
            let on = c.profile == *id;
            let text = if on { tr!("En uso") } else { tr!("Usar") };
            let use_it = Action::Profile(id.clone());
            rows.push(if *own {
                let drop = Action::DropProfile(id.clone());
                Row::new(
                    name,
                    "",
                    Kind::Pair(text.into(), use_it, tr!("Borrar").into(), drop),
                )
            } else {
                Row::button(name, text, use_it).words(tr!("perfil modo"))
            })
        }
        rows.push(
            Row::new(tr!("Guardar el actual"), "", Kind::Input(Field::Profile))
                .words(tr!("perfil nombre")),
        );
        rows.push(Row::note(
            tr!("Un perfil cambia tema, medidas, módulos y comportamiento. Tus anclados, atajos y pantallas quedan como están."),
            2,
        ));
        rows.push(Row::title("Windows"));
        let stuck = self.compat.stuck.is_some();
        let state = if c.replace_taskbar && stuck {
            tr!("No pude ocultarla · volver a probar")
        } else if c.replace_taskbar {
            tr!("Oculta · volver a mostrarla")
        } else {
            tr!("A la vista")
        };
        let show = if c.replace_taskbar && stuck {
            Action::Windows(crate::compat::Do::Hide)
        } else if c.replace_taskbar {
            Action::ShowTaskbar
        } else {
            Action::Section(section::BAR)
        };
        rows.push(Row::button(tr!("Barra de Windows"), state, show).words("tareas"));
        rows
    }
    /// A dónde ir desde Inicio y cómo está hoy cada cosa.
    fn ways(&self, c: &Config) -> Vec<Door> {
        let theme = self.themes.iter().find(|v| v.0 == c.theme);
        let theme = theme.map_or(tr!("A medida").to_owned(), |v| v.1.name.clone());
        let state = |on: bool| if on { tr!("En uso") } else { tr!("Sin usar") }.to_owned();
        let to = |i| Action::Section(i);
        let tile = |i: usize, title, detail: String| Door {
            icon: section::NAMES[i].1,
            title,
            detail,
            action: to(i),
        };
        let widgets = c.desk.len();
        vec![
            tile(section::LOOK, tr!("Tema"), theme),
            Door {
                icon: "\u{eb9f}",
                title: tr!("Fondos"),
                detail: tr!("Fotos, videos y más").into(),
                action: Action::Page(Page::Backgrounds),
            },
            tile(
                section::DESK,
                "Widgets",
                say!("{widgets} en el escritorio", "{widgets} on the desktop"),
            ),
            tile(section::ISLAND, tr!("Isla"), state(c.island.on)),
            Door {
                icon: "\u{e99a}",
                ..tile(section::LINKS, tr!("Asistente de IA"), state(c.mind.on))
            },
            Door {
                icon: "\u{e706}",
                ..tile(
                    section::AGENDA,
                    tr!("Clima"),
                    if c.weather.on && !c.weather.place.is_empty() {
                        c.weather.place.clone()
                    } else {
                        state(c.weather.on)
                    },
                )
            },
            tile(
                section::MENUS,
                tr!("Menús"),
                tr!("Clic derecho a tu manera").into(),
            ),
            tile(section::KEYS, tr!("Atajos"), {
                let n = c.hotkeys.values().filter(|v| !v.is_empty()).count();
                say!("{n} combinaciones", "{n} shortcuts")
            }),
            tile(section::BAR, tr!("Barra"), {
                let used = crate::modules::lists(c, "");
                let n = used.iter().flatten().count();
                say!("{n} módulos", "{n} modules")
            }),
        ]
    }
}
impl Painter<'_> {
    pub(super) fn hero(&mut self, y: i32, c: &Config) {
        let area = [self.l.left + 2, y + 2, self.l.edge - self.l.left + 8, HERO];
        if !self.shown(area[1], area[3]) {
            return;
        }
        let (b, t) = (self.b, self.t);
        let k = b.w as f32 / self.b_w() as f32;
        let hero = &mut self.p.hero;
        if hero
            .of
            .as_ref()
            .is_none_or(|(old, w)| old != c || *w != b.w && !self.p.pulled)
        {
            (hero.of, hero.shot) = (Some((c.clone(), b.w)), None)
        }
        if hero.shot.is_none() {
            let own = Theme::with(c, &self.p.wall, c.blur && glass::active());
            let px = [area[2], HERO].map(|v| (v as f32 * k).round() as i32);
            let shot = look::miniature(
                c,
                &own,
                px,
                k * 0.72,
                self.p.hero.photo.as_ref(),
                &mut crate::draw::Cache::default(),
            );
            self.p.hero.shot = Some(shot)
        }
        if let Some(shot) = &self.p.hero.shot {
            b.place(shot, area)
        }
        b.stroke(area, 14, 1., t.soft(0.16))
    }
}
