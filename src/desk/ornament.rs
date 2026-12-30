//! Un adorno pegado al escritorio: cinta, flores, corazones o estrellas. No hace nada, y está bien.
use super::{
    art::{
        office,
        trinket::{sprig, sticker, Sticker},
    },
    craft::*,
    kept::*,
    *,
};
use crate::draw::Ink;

const COLORS: [(&str, &str, [u32; 3]); 6] = [
    ("pink", "Rosa", [0xf58fb0, 0xf9c0cf, 0xe85f8a]),
    ("lilac", "Lila", [0xb79bf0, 0xd8c8fa, 0x8d6be0]),
    ("blue", "Celeste", [0x7fbdf2, 0xbfe0fa, 0x4a94dd]),
    ("mint", "Menta", [0x7fd0b0, 0xc2ecd9, 0x45aa86]),
    ("yellow", "Amarillo", [0xf6cd55, 0xfbe7a6, 0xe8a92a]),
    ("red", "Rojo", [0xe8574a, 0xf7a79c, 0xbe3329]),
];
#[derive(Default)]
pub struct Ornament {
    body: Kept,
    words: Stamp,
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "shape",
            tr!("Qué es"),
            &[
                ("flowers", tr!("Flores")),
                ("hearts", tr!("Corazones")),
                ("stars", tr!("Estrellas")),
                ("tape", tr!("Cinta")),
            ],
        ),
        choice("color", tr!("Color"), &COLORS.map(|c| (c.0, tr!(c.1)))),
        option("title", tr!("Texto de la cinta"), "text", "".into()),
    ]
}
/// Dónde va cada figura: lugar en partes del ancho y del alto, tamaño, giro y color.
const ONE: [(At, f32, f32, usize); 3] = [
    ([0.56, 0.6], 0.3, 0.03, 0),
    ([0.25, 0.34], 0.17, -0.05, 1),
    ([0.76, 0.22], 0.13, 0.06, 2),
];
const ROW: [(At, f32, f32, usize); 7] = [
    ([0.5, 0.56], 0.33, 0.02, 0),
    ([0.29, 0.44], 0.24, -0.05, 2),
    ([0.71, 0.46], 0.25, 0.05, 1),
    ([0.13, 0.62], 0.18, 0.04, 1),
    ([0.87, 0.62], 0.18, -0.04, 0),
    ([0.4, 0.17], 0.09, 0.08, 1),
    ([0.62, 0.15], 0.1, -0.06, 2),
];
fn figures(s: &mut Slab, [w, h]: [f32; 2], kind: Sticker, tones: [Color; 3]) {
    let green = rgb(0x6aa566);
    let list: &[_] = if w < h * 1.3 { &ONE } else { &ROW };
    if kind == Sticker::Flower {
        // Las hojas salen de abajo de las flores.
        for (at, size, turn, _) in list {
            let c = [at[0] * w, at[1] * h];
            for side in [-1f32, 1.] {
                sprig(s, c, side * 0.25 + turn, size * h * 1.75, green)
            }
        }
    }
    for (at, size, turn, i) in list.iter().rev() {
        sticker(s, [at[0] * w, at[1] * h], size * h, *turn, kind, tones[*i])
    }
}
impl Widget for Ornament {
    fn settle(&mut self) -> bool {
        self.body.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let shape = d.text("shape").to_owned();
        if p.t.contrast {
            let glyph = match shape.as_str() {
                "hearts" => "\u{eb52}",
                "stars" => "\u{e735}",
                "tape" => "\u{e8ec}",
                _ => "\u{e706}",
            };
            p.b.glyph(glyph, [0, 0, p.w, p.h], 40, p.t.fg);
            return Ok(());
        }
        let color = COLORS.iter().find(|c| c.0 == d.text("color"));
        let color = color.unwrap_or(&COLORS[0]);
        let tones = color.2.map(rgb);
        let tape = shape == "tape";
        let ready = self.body.ready(p, (shape.clone(), color.0), move |b| {
            let size = b.size.map(|v| v as f32);
            let [w, h] = size;
            vec![b.film(|s| match shape.as_str() {
                "hearts" => figures(s, size, Sticker::Heart, tones),
                "stars" => figures(s, size, Sticker::Star, tones),
                "tape" => {
                    let c = [w / 2., h / 2.];
                    if w < 100. {
                        office::tape(s, [c[0], c[1] - 9.], 72., 21., 0.94, tones[1], false);
                        office::tape(s, [c[0], c[1] + 10.], 72., 21., 0.045, tones[0], true)
                    } else {
                        office::tape(s, c, w - 16., 32., 0.996, tones[0], true)
                    }
                }
                _ => figures(s, size, Sticker::Flower, tones),
            })]
        });
        if !ready {
            return Ok(());
        }
        p.put(&self.body.films[0]);
        let title = d.text("title");
        if tape && p.w > 100 && !title.is_empty() {
            let [w, h] = [p.w as f32, p.h as f32];
            p.put(self.words.get(p, title, |b| {
                b.hand("Segoe Print");
                let one = Ink {
                    bold: true,
                    ..ink(15., 0xff3a_2a34)
                };
                let area = [22., h / 2. - 15., w - 44., 30.];
                b.spun([w / 2., h / 2.], 0.996, || b.print(title, area, &one))
            }))
        }
        Ok(())
    }
}
