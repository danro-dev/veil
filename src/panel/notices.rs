//! Página de avisos.
use super::*;
use crate::notices::{ago, groups, Access, Do};
use crate::system::Command;

const HEAD: i32 = 58;
const LEFT: i32 = 18;
const WIDE: i32 = 376;
/// Título de una aplicación y un aviso.
const APP: i32 = 38;
const ROW: i32 = 76;
/// Lo más que ocupa la lista antes de desplazarse.
const MOST: i32 = 420;
impl Panel {
    fn notices_tall(&self) -> i32 {
        let apps = groups(&self.notices.list).len() as i32;
        apps * APP + self.notices.list.len() as i32 * ROW
    }
    pub(super) fn notices_height(&self) -> i32 {
        HEAD + self.notices_tall().clamp(150, MOST) + 62
    }
}
impl Painter<'_> {
    pub(super) fn notices(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let foot = self.p.size().1 - 56;
        let windows = Action::System(Command::Notifications);
        let feed = self.p.notices.clone();
        let (title, text, button) = match feed.access {
            _ if !c.notices.on => (
                tr!("VEIL todavía no lee tus avisos"),
                tr!("Los toma de Windows, los muestra acá y no los guarda en ningún lado."),
                Some((tr!("Mostrar avisos en VEIL"), Action::Notice(Do::Start))),
            ),
            Access::Denied => (
                tr!("Windows no permite leer los avisos"),
                tr!("Se habilita en Privacidad y seguridad, en «Notificaciones»."),
                Some((
                    tr!("Abrir el permiso en Windows  \u{2197}"),
                    settings("privacy-notifications"),
                )),
            ),
            Access::Broken => (
                tr!("Windows no está entregando los avisos"),
                tr!("Podés verlos en su propio panel."),
                None,
            ),
            _ => (tr!("No hay avisos"), "", None),
        };
        if feed.list.is_empty() || !c.notices.on {
            b.text(title, [LEFT, HEAD + 14, WIDE, 28], 15, t.fg, true, true);
            b.paragraph(text, [LEFT + 24, HEAD + 46, WIDE - 48, 44], 2, 13, t.muted);
            if let Some((name, action)) = button {
                self.button([LEFT + 60, HEAD + 98, WIDE - 120, 38], name, action, true)
            }
            return self.button(
                [LEFT, foot, WIDE, 38],
                tr!("Abrir los avisos de Windows"),
                windows,
                false,
            );
        }
        let now = crate::ambient::unix();
        self.begin_list(HEAD, foot - HEAD - 8, self.p.notices_tall());
        let mut y = HEAD - self.p.scroll;
        for (app, list) in groups(&feed.list) {
            let name = &list[0].name;
            let head = [LEFT, y + 2, WIDE - 40, 34];
            b.text(name, [LEFT + 6, y + 2, 250, 34], 13, t.accent, true, false);
            let count = list.len().to_string();
            b.text(
                &count,
                [LEFT + 260, y + 2, 70, 34],
                12,
                t.muted,
                false,
                true,
            );
            self.target(
                head,
                &say!("Abrir {name}", "Open {name}"),
                Action::Notice(Do::Open(app.into())),
            );
            self.icon(
                [LEFT + WIDE - 34, y + 2, 34, 34],
                "\u{e74d}",
                &say!("Descartar los de {name}", "Dismiss the ones from {name}"),
                Action::Notice(Do::DropApp(app.into())),
                false,
            );
            y += APP;
            for n in list {
                let area = [LEFT, y, WIDE, ROW - 6];
                b.rect(area[0], y, WIDE, ROW - 6, t.inner, self.surface);
                let body = [LEFT, y, WIDE - 36, ROW - 6];
                let seen = !c.notices.hide || self.p.over.is_some_and(|o| o.0 == body);
                b.text(&n.title, [LEFT + 12, y + 5, 236, 22], 13, t.fg, true, false);
                let when = ago(now - n.at);
                let long = b.measure(&when, 11, false) + 6;
                let area = [LEFT + WIDE - 38 - long, y + 5, long, 22];
                b.text(&when, area, 11, t.muted, false, false);
                let text = if seen {
                    &n.text
                } else {
                    tr!("Pasá el puntero para leerlo")
                };
                b.paragraph(text, [LEFT + 12, y + 28, WIDE - 56, 38], 2, 12, t.muted);
                self.target(
                    body,
                    &format!("{}: {}", n.name, n.title),
                    Action::Notice(Do::Open(app.into())),
                );
                self.icon(
                    [LEFT + WIDE - 34, y + 2, 32, 32],
                    "\u{e711}",
                    &say!("Descartar {}", "Dismiss {}", n.title),
                    Action::Notice(Do::Drop(n.id)),
                    false,
                );
                y += ROW
            }
        }
        self.end_list();
        let half = (WIDE - 8) / 2;
        self.button(
            [LEFT, foot, half, 38],
            tr!("Descartar todos"),
            Action::Notice(Do::DropAll),
            false,
        );
        self.button(
            [LEFT + half + 8, foot, half, 38],
            tr!("Abrir en Windows"),
            windows,
            false,
        )
    }
}
