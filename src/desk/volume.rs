//! El volumen de Windows en una perilla torneada: se gira, se rueda o se calla con un clic.
use super::{
    art::{gauge as art, *},
    craft::*,
    kept::*,
    *,
};
use crate::{draw::Ink, panel::Page};

const MUTE: u32 = 0;
const MIXER: u32 = 1;

#[derive(Default)]
pub struct Volume {
    body: Kept,
    knob: Stamp,
    words: Stamp,
    /// Centro y radio de la perilla en el último dibujo.
    at: (At, f32),
    /// Ángulo del puntero, valor y si ya se movió.
    held: Option<(f32, f32, bool)>,
    /// Lo último que dijo Windows.
    known: f32,
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[("knob", tr!("Perilla")), ("flat", tr!("Plano"))],
        ),
        stuff(),
    ]
}
impl Volume {
    fn value(&self) -> f32 {
        self.held.map_or(self.known, |h| h.1)
    }
}
impl Widget for Volume {
    fn settle(&mut self) -> bool {
        self.body.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let (level, muted) = d.out.volume.unwrap_or((0, true));
        self.known = f32::from(level.min(100)) / 100.;
        let small = d.cells == [1, 1];
        let value = self.value();
        let part = (value * 100.).round() as u8;
        let text = match d.out.volume {
            None => tr!("Sin sonido").to_owned(),
            Some(_) if muted => tr!("Silenciado").into(),
            Some(_) => crate::lang::percent(part),
        };
        let name = say!(
            "Volumen: {text}. Tocá para silenciar.",
            "Volume: {text}. Click to mute."
        );
        let (c, r) = if small {
            ([44., 42.], 27.)
        } else {
            ([94., 80.], 50.)
        };
        self.at = (c, r);
        let whole = [
            c[0] as i32 - r as i32,
            c[1] as i32 - r as i32,
            r as i32 * 2,
            r as i32 * 2,
        ];
        if p.design(d) != "knob" {
            let (b, t) = (p.b, p.t);
            let icon = if muted { "\u{e74f}" } else { "\u{e767}" };
            p.target(whole, p.t.inner, &name, Act::Own(MUTE));
            let ring = [c[0] - r, c[1] - r, r * 2.];
            b.arc(ring, 5., [130., 280.], t.soft(0.16));
            if value > 0. && !muted {
                b.arc(ring, 5., [130., 280. * value], t.accent)
            }
            b.glyph(icon, whole, if small { 19 } else { 30 }, t.fg);
            if !small {
                b.text(&text, [10, 142, p.w - 20, 26], 17, t.fg, true, true)
            }
            return Ok(());
        }
        let (skin, stuff) = (p.skin(), made(d, Stuff::Matte));
        let ready = self.body.ready(p, (skin, stuff), move |b| {
            vec![b.film(|s| {
                if small {
                    // Sola, sobre un disco del material.
                    let base = Form::Disc(c, 39.);
                    ground(s, base, 4.);
                    s.fill(base, |p, _| {
                        lit(
                            stuff.at(p, &skin),
                            1.05 - 0.13 * super::craft::part(3., 81., p[1]),
                        )
                    });
                    s.bevel(base, 1.7, thin(WHITE, 0.55), thin(BLACK, 0.34))
                } else {
                    case(s, body(b.size), 22., stuff, &skin);
                    for x in [29., 159.] {
                        key(
                            s,
                            [x - 15., 143., 30., 27.],
                            9.,
                            if stuff.dark(&skin) {
                                rgb(0x35383f)
                            } else {
                                rgb(0xf7f4ee)
                            },
                            false,
                        )
                    }
                }
            })]
        });
        if !ready {
            return Ok(());
        }
        p.put(&self.body.films[0]);
        let [from, sweep] = art::SWEEP;
        let lit_part = if muted { 0. } else { value };
        let tone = mix(skin.accent, WHITE, 0.1);
        let knob = self.knob.drawn(p, (part, muted, skin, stuff), |s| {
            let metal = rgb(if skin.dark { 0x8d929b } else { 0xd3d6db });
            art::lamps(
                s,
                c,
                r * 1.27,
                if small { 15 } else { 25 },
                lit_part,
                tone,
                &skin,
            );
            let mark = if muted {
                rgb(0x60646d)
            } else {
                mix(skin.accent, WHITE, 0.25)
            };
            art::knob(s, c, r, from + sweep * value, metal, mark)
        });
        p.put(knob);
        if p.spot(whole, &name, Act::Own(MUTE)) && muted {
            p.b.glyph("\u{e74f}", whole, (r * 0.62) as i32, 0xff2a_2b30)
        }
        if small {
            return Ok(());
        }
        let loud = p.spot(
            [143, 140, 32, 32],
            tr!("Volumen de cada aplicación"),
            Act::Own(MIXER),
        );
        let mute = p.spot(
            [13, 140, 32, 32],
            if muted {
                tr!("Volver a escuchar")
            } else {
                tr!("Silenciar")
            },
            Act::Run(Action::Volume(0)),
        );
        let words = self
            .words
            .get(p, (&text, muted, skin, stuff, loud, mute), |b| {
                let [strong, _] = inks(stuff, &skin);
                let one = Ink {
                    bold: true,
                    ..ink(17., strong)
                };
                engrave(b, &text, [48., 145., 92., 22.], &one, stuff, &skin);
                let icon = if muted { "\u{e74f}" } else { "\u{e767}" };
                b.glyph(icon, [13, 140, 32, 32], if mute { 16 } else { 14 }, strong);
                b.glyph(
                    "\u{e9e9}",
                    [143, 140, 32, 32],
                    if loud { 16 } else { 14 },
                    strong,
                )
            });
        p.put(words);
        Ok(())
    }
    fn press(&mut self, what: u32, _: &Data) -> Reply {
        match what {
            MIXER => Reply::Run(Action::Page(Page::Mixer)),
            _ => Reply::Run(Action::Volume(0)),
        }
    }
    fn touch(&mut self, what: Touch, at: [i32; 2]) -> Reply {
        let (c, r) = self.at;
        let at = at.map(|v| v as f32);
        match (what, self.held) {
            (Touch::Down, _) if (at[0] - c[0]).hypot(at[1] - c[1]) <= r => {
                self.held = Some((turn_of(c, at), self.known, false));
                Reply::Redraw
            }
            (Touch::Drag, Some((last, value, moved))) => {
                let now = turn_of(c, at);
                let by = (now - last + 0.5).rem_euclid(1.) - 0.5;
                // Cerca del centro un píxel son muchos grados: ahí no se gira.
                if (at[0] - c[0]).hypot(at[1] - c[1]) < r * 0.2 {
                    self.held = Some((now, value, moved));
                    return Reply::None;
                }
                let value = (value + by / art::SWEEP[1]).clamp(0., 1.);
                let moved = moved || by.abs() > 0.004;
                self.held = Some((now, value, moved));
                if moved {
                    Reply::Level(value)
                } else {
                    Reply::None
                }
            }
            (Touch::Up, Some((_, value, moved))) => {
                self.held = None;
                if moved {
                    self.known = value;
                    Reply::Level(value)
                } else {
                    Reply::Run(Action::Volume(0))
                }
            }
            (Touch::Lost, Some(_)) => {
                self.held = None;
                Reply::Redraw
            }
            _ => Reply::None,
        }
    }
    fn wheel(&mut self, by: i32) -> Reply {
        Reply::Run(Action::Volume(-2 * by))
    }
}
#[test]
fn turning_and_clicking_are_different() {
    let mut v = Volume {
        at: ([94., 80.], 50.),
        known: 0.5,
        ..Default::default()
    };
    let at = |turn: f32| around([94., 80.], 40., turn).map(|v| v.round() as i32);
    assert_eq!(v.touch(Touch::Down, [5, 5]), Reply::None);
    v.touch(Touch::Down, at(0.));
    assert_eq!(v.touch(Touch::Up, at(0.)), Reply::Run(Action::Volume(0)));
    v.touch(Touch::Down, at(0.));
    let Reply::Level(up) = v.touch(Touch::Drag, at(0.1)) else {
        panic!("no giró")
    };
    assert!((up - 0.64).abs() < 0.03, "{up}");
    for i in 2..9 {
        v.touch(Touch::Drag, at(i as f32 * 0.1));
    }
    assert_eq!(v.touch(Touch::Up, at(0.8)), Reply::Level(1.));
    assert_eq!(v.wheel(-1), Reply::Run(Action::Volume(2)));
}
