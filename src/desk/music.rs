//! Lo que suena, con sus controles.
use super::{
    deck::{time, Deck},
    *,
};
use crate::media::{Order, Session};
use std::time::Instant;

#[derive(Default)]
pub struct Music(Deck);
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[
                ("flat", tr!("Plano")),
                ("vinyl", tr!("Tocadiscos")),
                ("tape", tr!("Casete")),
                ("cover", tr!("Tapa")),
            ],
        ),
        stuff(),
    ]
}
impl Music {
    fn cover(p: &Paper, s: &Session, area: Area) {
        let (b, t) = (p.b, p.t);
        let r = t.inner.min(area[2] / 4);
        if let Some(art) = &s.cover {
            b.cover(art, area, r, t)
        } else {
            b.rect(area[0], area[1], area[2], area[3], r, t.soft(0.12));
            b.glyph("\u{e8d6}", area, area[2] / 3, t.accent)
        }
    }
    fn controls(p: &mut Paper, s: &Session, [x, y, w, h]: Area) {
        let id = || s.id.clone();
        let play = if s.playing { s.can.pause } else { s.can.play };
        let (icon, name) = if s.playing {
            ("\u{e769}", tr!("Pausar"))
        } else {
            ("\u{e768}", tr!("Reproducir"))
        };
        let list = [
            (
                s.can.previous,
                "\u{e892}",
                tr!("Anterior"),
                Order::Previous(id()),
            ),
            (play, icon, name, Order::Toggle(id())),
            (s.can.next, "\u{e893}", tr!("Siguiente"), Order::Next(id())),
        ];
        let step = w / 3;
        for (i, (on, icon, name, order)) in list.into_iter().enumerate() {
            if on {
                let area = [x + i as i32 * step, y, step, h];
                let act = Act::Run(Action::Player(order));
                p.button(area, icon, if i == 1 { 17 } else { 14 }, name, act)
            }
        }
    }
    /// Avance de la canción, si la aplicación lo informa.
    fn track(p: &Paper, s: &Session, [x, y, w]: [i32; 3]) {
        if s.length > 0. {
            let part = (s.at(Instant::now()) / s.length).clamp(0., 1.);
            p.b.rect(x, y, w, 4, 2, p.t.soft(0.2));
            p.b.rect(x, y, (f64::from(w) * part) as i32, 4, 2, p.t.accent)
        }
    }
}
impl Widget for Music {
    fn every(&self, d: &Data) -> Option<Duration> {
        let playing = d.song.is_some_and(|s| s.playing);
        if matches!(d.text("design"), "vinyl" | "tape") && d.moves() {
            // Gira solo mientras suena y se ve. El brazo que baja pide algún cuadro más.
            let ms = if self.0.moving() { 33 } else { 66 };
            if playing || self.0.moving() {
                return Some(Duration::from_millis(ms));
            }
        }
        let moving = playing && d.song.is_some_and(|s| s.length > 0.) && d.cells != [2, 1];
        moving.then(|| Duration::from_secs(if d.calm { 60 } else { 5 }))
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let design = p.design(d);
        if matches!(design, "vinyl" | "tape" | "cover") {
            self.0.paint(p, d, design);
            return Ok(());
        }
        let (b, t, w, h) = (p.b, p.t, p.w, p.h);
        let Some(s) = d.song else {
            p.note(tr!("Nada en reproducción"), "\u{e8d6}");
            return Ok(());
        };
        let words = |x: i32, y: i32, wide: i32, big: i32| {
            b.text(&s.title, [x, y, wide, big + 8], big, t.fg, true, false);
            let line = [x, y + big + 7, wide, big + 6];
            b.text(&s.artist, line, big - 2, t.muted, false, false)
        };
        match d.cells {
            [2, 2] => {
                let side = 86;
                Self::cover(p, s, [(w - side) / 2, 12, side, side]);
                let line = |y, size, col, bold| (([10, y, w - 20, size + 8]), size, col, bold);
                for (text, (area, size, col, bold)) in [
                    (&s.title, line(101, 14, t.fg, true)),
                    (&s.artist, line(120, 12, t.muted, false)),
                ] {
                    b.text(text, area, size, col, bold, true)
                }
                Self::track(p, s, [16, 143, w - 32]);
                Self::controls(p, s, [22, 151, w - 44, 32])
            }
            [4, 1] => {
                Self::cover(p, s, [10, 10, h - 20, h - 20]);
                words(h + 4, 12, w - h - 162, 15);
                Self::controls(p, s, [w - 150, 14, 138, 36]);
                Self::track(p, s, [h + 4, 64, w - h - 110]);
                if s.length > 0. {
                    let left = s.at(Instant::now());
                    let text = format!("{} / {}", time(left), time(s.length));
                    b.figures(&text, [w - 100, 54, 92, 22], 11, t.muted, false)
                }
            }
            _ => {
                Self::cover(p, s, [10, 10, 44, 44]);
                words(62, 11, w - 70, 14);
                Self::controls(p, s, [56, 52, w - 64, 30])
            }
        }
        Ok(())
    }
    fn settle(&mut self) -> bool {
        self.0.settle()
    }
}
