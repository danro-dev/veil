//! Página de espacios de trabajo y disposiciones rápidas.
use super::*;
use crate::spaces::{Do, LAYOUTS};

const HEAD: i32 = 58;
const LEFT: i32 = 18;
const WIDE: i32 = 376;
const ROW: i32 = 98;
/// Lo que se ve de la lista antes de desplazarla.
const SHOWN: usize = 3;
const FOOT: i32 = 200;
impl Panel {
    pub(super) fn spaces_height(&self) -> i32 {
        let list = self.space_apps.len().clamp(1, SHOWN) as i32 * ROW;
        HEAD + list + FOOT
    }
}
impl Painter<'_> {
    pub(super) fn spaces(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let list = c.spaces.clone();
        let tall = self.p.size().1 - HEAD - FOOT;
        if list.is_empty() {
            b.text(
                tr!("Un botón arma tu escritorio"),
                [LEFT, HEAD + 8, WIDE, 28],
                15,
                t.fg,
                true,
                true,
            );
            b.paragraph(
                tr!("Acomodá tus ventanas y guardalas. Se recuerdan las aplicaciones y su lugar, no los documentos."),
                [LEFT + 20, HEAD + 38, WIDE - 40, 44],
                2,
                13,
                t.muted,
            )
        }
        self.begin_list(HEAD, tall - 6, list.len() as i32 * ROW);
        for (i, s) in list.iter().enumerate() {
            let y = HEAD + i as i32 * ROW - self.p.scroll;
            b.rect(LEFT, y, WIDE, ROW - 8, t.inner, self.surface);
            let field = Field::Space(i);
            let typed = self.typed(&field);
            let name = [LEFT + 2, y + 2, 200, 34];
            if typed.is_some() {
                b.rect(name[0], y + 4, 200, 30, t.inner, t.soft(0.12))
            }
            let text = typed.map_or(s.name.clone(), |t| format!("{t}|"));
            b.text(&text, [LEFT + 12, y + 2, 186, 34], 14, t.fg, true, false);
            self.target(
                name,
                &say!("Cambiar el nombre de {}", "Rename {}", s.name),
                Action::Write(field),
            );
            self.says(Role::Edit, State::Text(text), "", "");
            for (x, icon, verb, what) in [
                (72, "\u{e72c}", tr!("Guardar lo de ahora en"), Do::Again(i)),
                (36, "\u{e74d}", tr!("Quitar"), Do::Drop(i)),
            ] {
                let area = [LEFT + WIDE - x, y + 2, 34, 34];
                self.icon(
                    area,
                    icon,
                    &format!("{verb} {}", s.name),
                    Action::Space(what),
                    false,
                )
            }
            let apps = self.p.space_apps.get(i).cloned().unwrap_or_default();
            b.text(
                &apps,
                [LEFT + 12, y + 32, WIDE - 24, 18],
                12,
                t.muted,
                false,
                false,
            );
            let known = self.p.profiles.iter().find(|p| p.0 == s.profile);
            let look = known.map_or(tr!("Sin cambiar el perfil").into(), |p| {
                say!("Perfil {}", "{} profile", p.1)
            });
            self.named(
                [LEFT + 8, y + 54, 200, 32],
                &look,
                &format!("{}: {}", s.name, look.to_lowercase()),
                Action::Space(Do::Profile(i)),
                false,
            );
            self.named(
                [LEFT + 216, y + 54, WIDE - 224, 32],
                tr!("Abrir"),
                &say!("Abrir {}", "Open {}", s.name),
                Action::Space(Do::Open(i)),
                true,
            )
        }
        self.end_list();
        let mut y = HEAD + tall;
        let now = self.p.spaces.clone();
        let half = (WIDE - 8) / 2;
        let left = Action::Space(if now.running { Do::Cancel } else { Do::Keep });
        let text = if now.running {
            tr!("Cancelar")
        } else {
            tr!("Guardar como espacio")
        };
        self.button([LEFT, y, half, 38], text, left, now.running);
        let right = [LEFT + half + 8, y, half, 38];
        if now.undo {
            self.button(right, tr!("Deshacer"), Action::Space(Do::Undo), false)
        } else {
            b.rect(right[0], y, half, 38, t.inner, t.soft(0.03));
            b.text(tr!("Deshacer"), right, 14, t.muted, false, true)
        }
        y += 40;
        b.text(&now.text, [LEFT, y, WIDE, 24], 12, t.muted, false, true);
        y += 26;
        b.text(
            tr!("Acomodar la última ventana"),
            [LEFT + 4, y, WIDE, 26],
            13,
            t.accent,
            true,
            false,
        );
        y += 30;
        let mut flow = Flow::new(LEFT, y, WIDE, 8);
        for (area, (name, zones)) in flow.grid(4, 68, LAYOUTS.len()).into_iter().zip(LAYOUTS) {
            let name = tr!(name);
            let [x, y, w, h] = area;
            for (i, zone) in zones.iter().enumerate() {
                let at = |all: i32, part: f32| (all as f32 * part).round() as i32;
                let (l, u) = (x + at(w, zone[0]), y + at(h, zone[1]));
                let (r, d) = (x + at(w, zone[0] + zone[2]), y + at(h, zone[1] + zone[3]));
                let cell = [l, u, r - l, d - u];
                b.rect(l + 1, u + 1, r - l - 2, d - u - 2, 4, self.surface);
                b.outline([l + 1, u + 1, r - l - 2, d - u - 2], 4, t.soft(0.25));
                let label = say!("{name}, zona {}", "{name}, zone {}", i + 1);
                let what = Action::Space(Do::Zone(*zone));
                self.target(cell, &label, what.clone());
                self.tip(cell, &label, what)
            }
            b.text(name, [x - 4, y + h, w + 8, 20], 10, t.muted, false, true)
        }
    }
}
