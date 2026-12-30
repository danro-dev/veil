//! La Papelera de Windows en un cesto: se ve si hay algo, se abre con un clic y se vacía con aviso.
use super::{
    art::{key, trinket},
    craft::*,
    kept::*,
    *,
};
use crate::{
    draw::Ink,
    extras::{self, Trash},
};
use std::time::Instant;

const EMPTY: u32 = 0;
const YES: u32 = 1;
const NO: u32 = 2;
/// Cuánto espera la pregunta antes de olvidarse.
const ASK: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct Bin {
    body: Kept,
    words: Stamp,
    asked: Option<Instant>,
}
pub fn options() -> Vec<Opt> {
    vec![toggle("count", tr!("Decir cuánto hay"), true)]
}
/// Cuánto se llena el dibujo, de 0 a 1. Va por escalones para no rehacerlo con cada archivo.
fn full(items: i64) -> f32 {
    match items {
        ..=0 => 0.,
        1..=3 => 0.2,
        4..=12 => 0.45,
        13..=60 => 0.7,
        _ => 1.,
    }
}
impl Widget for Bin {
    fn every(&self, _: &Data) -> Option<Duration> {
        self.asked.is_some().then(|| Duration::from_secs(1))
    }
    fn settle(&mut self) -> bool {
        self.body.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let (items, bytes) = d.out.bin.unwrap_or_default();
        let text = d
            .out
            .bin
            .map_or_else(String::new, |_| extras::describe(Trash { items, bytes }));
        let small = d.cells == [1, 1];
        if self.asked.is_some_and(|t| t.elapsed() > ASK) || items == 0 {
            self.asked = None
        }
        let open = Act::Run(Action::Extra(extras::Do::Open(extras::BIN.into())));
        let name = if text.is_empty() {
            tr!("Abrir la Papelera").to_owned()
        } else {
            say!(
                "Abrir la Papelera · {text}",
                "Open the Recycle Bin · {text}"
            )
        };
        let said = d.on("count") && !text.is_empty();
        let bin = match (small, said) {
            (true, true) => [23., 6., 42., 56.],
            (true, false) => [20., 6., 48., 70.],
            _ => [54., 9., 80., 96.],
        };
        let area = if small {
            [8, 4, p.w - 16, p.h - 8]
        } else {
            [44, 4, 100, 104]
        };
        let level = full(items);
        let skin = p.skin();
        if p.t.contrast {
            p.target(area, p.t.inner, &name, open);
            let size = if small { 30 } else { 48 };
            p.b.glyph(
                "\u{e74d}",
                [area[0], area[1], area[2], area[3] - 16],
                size,
                p.t.fg,
            )
        } else {
            let ready = self.body.ready(p, (level.to_bits(), skin, said), move |b| {
                vec![b.film(|s| trinket::bin(s, bin, level, &skin))]
            });
            if !ready {
                return Ok(());
            }
            p.put(&self.body.films[0]);
            if p.spot(area, &name, open) {
                let [x, y, w, h] = bin.map(|v| v as i32);
                p.b.stroke([x - 5, y - 3, w + 10, h + 7], 10, 1.6, alpha_white(p.t))
            }
        }
        // Va suelto sobre el fondo de pantalla, que puede ser claro: el texto lleva su propia base.
        let mut lines: Vec<([f32; 4], String, f32)> = vec![];
        if small && said {
            let short = if items == 0 {
                tr!("Vacía").into()
            } else {
                items.to_string()
            };
            lines.push(([4., 64., 80., 18.], short, 12.5))
        } else if !small {
            let text = if self.asked.is_some() {
                tr!("¿La vacío? No se puede deshacer.").into()
            } else if said {
                text
            } else {
                String::new()
            };
            lines.push(([4., 112., 180., 20.], text, 12.5))
        }
        if p.t.contrast {
            for (area, text, size) in &lines {
                p.b.print(text, *area, &ink(*size, p.t.fg))
            }
        } else {
            let film = self.words.get(p, lines_key(&lines), |b| {
                for (area, text, size) in &lines {
                    let one = Ink {
                        bold: true,
                        ..ink(*size, 0xffff_ffff)
                    };
                    if !text.is_empty() {
                        let [x, y, w, h] = *area;
                        let wide = (b.span(text, &one) + 16.).min(w);
                        let at = [x + (w - wide) / 2., y, wide, h].map(|v| v.round() as i32);
                        b.rect(at[0], at[1], at[2], at[3], at[3] / 2, 0xb814_171d)
                    }
                    b.print(text, *area, &one)
                }
            });
            p.put(film)
        }
        if small || items == 0 {
            return Ok(());
        }
        let buttons: Vec<(Area, &str, u32)> = if self.asked.is_some() {
            vec![
                ([24, 138, 66, 32], tr!("Vaciar"), YES),
                ([98, 138, 66, 32], tr!("No"), NO),
            ]
        } else {
            vec![([54, 138, 80, 32], tr!("Vaciar…"), EMPTY)]
        };
        for (area, text, what) in buttons {
            let [x, y, w, h] = area;
            if p.t.contrast {
                p.target(area, 8, text, Act::Own(what));
                p.b.stroke(area, 8, 1., p.t.fg);
                p.b.text(text, area, 13, p.t.fg, true, true);
                continue;
            }
            let over = p.spot(area, text, Act::Own(what));
            let danger = what == YES;
            let col = if danger {
                rgb(0xc93a30)
            } else {
                rgb(if skin.dark { 0x3a3d45 } else { 0xf6f3ec })
            };
            let mut s = p.slab([w, h]);
            key(
                &mut s,
                [3., 2., w as f32 - 6., h as f32 - 7.],
                9.,
                if over { lit(col, 1.1) } else { col },
                false,
            );
            p.put_at(&s.film(), [x as f32, y as f32], 1.);
            let tone = if danger || skin.dark {
                0xffff_ffff
            } else {
                0xff2a_2b30
            };
            p.b.text(text, [x, y - 2, w, h - 2], 13, tone, true, true)
        }
        Ok(())
    }
    fn press(&mut self, what: u32, _: &Data) -> Reply {
        match what {
            EMPTY => self.asked = Some(Instant::now()),
            YES if self.asked.take().is_some_and(|t| t.elapsed() <= ASK) => {
                return Reply::Run(Action::Extra(extras::Do::Empty));
            }
            _ => self.asked = None,
        }
        Reply::Redraw
    }
}
fn alpha_white(t: &Theme) -> u32 {
    crate::theme::alpha(t.accent, 0.9)
}
fn lines_key(lines: &[([f32; 4], String, f32)]) -> Vec<(String, u32)> {
    lines.iter().map(|l| (l.1.clone(), l.2.to_bits())).collect()
}
#[test]
fn emptying_needs_two_steps() {
    let (mut b, d) = (Bin::default(), super::tests::data());
    assert_eq!(b.press(YES, &d), Reply::Redraw, "sin preguntar no vacía");
    b.press(EMPTY, &d);
    b.press(NO, &d);
    assert_eq!(b.press(YES, &d), Reply::Redraw);
    b.press(EMPTY, &d);
    assert_eq!(
        b.press(YES, &d),
        Reply::Run(Action::Extra(extras::Do::Empty))
    );
    assert!(full(0) == 0. && full(2) < full(30) && full(9000) == 1.);
}
