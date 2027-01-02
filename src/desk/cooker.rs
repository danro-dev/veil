//! El pomodoro como un temporizador de cocina: se gira hasta los minutos que se quieran y arranca.
use super::{
    art::gauge as art,
    count::{Count, Turn},
    craft::*,
    kept::*,
    *,
};
use crate::draw::Ink;
use std::time::Instant;

const GO: u32 = 0;
const AGAIN: u32 = 1;
const SKIP: u32 = 2;
const C: At = [94., 90.];
/// Radios: el cuerpo, la escala que gira y el botón del medio.
const BODY: f32 = 79.;
const PLATE: f32 = 61.;
const HEART: f32 = 28.;
const COLORS: [(&str, &str, u32); 4] = [
    ("red", "Rojo", 0xe2452f),
    ("mint", "Menta", 0x4fb79a),
    ("cream", "Crema", 0xf1e2c4),
    ("blue", "Celeste", 0x4f9ee0),
];

#[derive(Default)]
pub struct Cooker {
    count: Count,
    body: Kept,
    plate: Stamp,
    numbers: Stamp,
    words: Stamp,
    /// Dónde estaba el puntero, cuánto marcaba y si ya se movió.
    held: Option<(f32, f32, bool)>,
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[("cooker", tr!("De cocina")), ("flat", tr!("Plano"))],
        ),
        choice("color", tr!("Color"), &COLORS.map(|c| (c.0, tr!(c.1)))),
        range("work", tr!("Trabajo (min)"), [5., 60.], 25.),
        range("rest", tr!("Descanso (min)"), [1., 30.], 5.),
        toggle("sound", tr!("Avisar con un sonido"), true),
    ]
}
impl Cooker {
    /// Lo que marca, en vueltas: una entera es una hora.
    fn turn(&self) -> f32 {
        (self.count.left_now().as_secs_f32() / 3600.).min(1.)
    }
    fn face(&self) -> String {
        let s = self.count.left_now().as_secs_f64().ceil() as u64;
        format!("{}:{:02}", s / 60, s % 60)
    }
    fn paint_cooker(&mut self, p: &mut Paper, d: &Data) {
        let own = COLORS.iter().find(|c| c.0 == d.text("color"));
        let col = rgb(own.unwrap_or(&COLORS[0]).2);
        let pale = light(col) > 0.6;
        let ready = self.body.ready(p, col.map(f32::to_bits), move |b| {
            let base = b.film(|s| {
                art::cooker(s, C, BODY, col);
                // La marca que dice cuánto falta, apuntando hacia adentro.
                let tip = [C[0], C[1] - PLATE - 1.5];
                let v = [
                    [tip[0] - 5.5, tip[1] - 10.],
                    [tip[0] + 5.5, tip[1] - 10.],
                    tip,
                ];
                let mark = Form::Poly(&v, 0.8);
                let tone = if pale { rgb(0x4a3f33) } else { WHITE };
                s.shadow(mark, [0., 0.8], 1.6, thin(BLACK, 0.4));
                s.flat(mark, tone);
                for x in [21., 167.] {
                    super::art::key(s, [x - 14., 151., 28., 26.], 13., col, false)
                }
            });
            let heart = b.film(|s| {
                let c = Form::Disc(C, HEART);
                s.shadow(c, [0., 2.4], 4.5, thin(BLACK, 0.45));
                s.shadow(c, [0., 0.8], 1.4, thin(BLACK, 0.4));
                s.fill(c, |p, _| {
                    lit(
                        rgb(0xfdfbf6),
                        1.03 - 0.12 * part(C[1] - HEART, C[1] + HEART, p[1]),
                    )
                });
                s.bevel(c, 1.8, thin(WHITE, 0.9), thin(BLACK, 0.22))
            });
            vec![base, heart]
        });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        // La escala avanza de a diez segundos: más seguido no se nota y habría que rehacerla.
        let turn = (self.turn() * 360.).ceil() / 360.;
        let rest = self.count.resting();
        let wedge = if rest {
            rgb(0x2f9d86)
        } else {
            mix(col, rgb(0xd8402b), if pale { 0.8 } else { 0. })
        };
        let key = (turn.to_bits(), wedge.map(f32::to_bits));
        p.put(
            self.plate
                .drawn(p, key, |s| art::timer(s, C, PLATE, turn, wedge)),
        );
        p.put(self.numbers.get(p, turn.to_bits(), |b| {
            for i in 0..12 {
                let a = turn - i as f32 / 12.;
                let one = Ink {
                    bold: true,
                    ..ink(10.5, 0xff33_353a)
                };
                let at = around(C, PLATE * 0.7, a);
                b.spun(at, a, || {
                    b.print(
                        &(i * 5).to_string(),
                        [at[0] - 12., at[1] - 7., 24., 14.],
                        &one,
                    )
                })
            }
        }));
        p.put(&self.body.films[1]);
        let (text, running) = (self.face(), self.count.running());
        let area = [C[0] as i32 - 27, C[1] as i32 - 27, 54, 54];
        let over = p.spot(area, &self.said(&text, running), Act::Own(GO));
        let again = p.spot([5, 148, 32, 32], tr!("Volver a empezar"), Act::Own(AGAIN));
        let skip = p.spot(
            [151, 148, 32, 32],
            tr!("Pasar a la otra tanda"),
            Act::Own(SKIP),
        );
        let words = self
            .words
            .get(p, (&text, running, over, again, skip, pale), |b| {
                let dark = 0xff2a_2b30;
                let one = Ink {
                    bold: true,
                    ..ink(17., dark)
                };
                b.print(&text, [64., 72., 60., 22.], &one);
                let glyph = if running { "\u{e769}" } else { "\u{e768}" };
                b.glyph(
                    glyph,
                    [84, 95, 20, 16],
                    12,
                    if over { 0xffc0_3020 } else { 0xff5a_5b62 },
                );
                let tone = if pale { 0xff4a_3f33 } else { 0xffff_ffff };
                for (x, icon, over) in [(5, "\u{e72c}", again), (151, "\u{e893}", skip)] {
                    b.glyph(icon, [x, 147, 32, 32], if over { 15 } else { 12 }, tone)
                }
            });
        p.put(words)
    }
    fn said(&self, time: &str, running: bool) -> String {
        let what = if running {
            tr!("Pausar")
        } else {
            tr!("Empezar")
        };
        format!("{what} · {} · {time}", self.count.named())
    }
}
impl Widget for Cooker {
    fn every(&self, d: &Data) -> Option<Duration> {
        let step = if d.calm { 60 } else { 1 };
        self.count.running().then(|| Duration::from_secs(step))
    }
    fn settle(&mut self) -> bool {
        self.body.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        self.count
            .tune(d.number("work"), d.number("rest"), d.on("sound"));
        if p.design(d) == "cooker" {
            self.paint_cooker(p, d);
            return Ok(());
        }
        let (b, t, w) = (p.b, p.t, p.w);
        let (text, running) = (self.face(), self.count.running());
        b.text(
            &self.count.named(),
            [10, 14, w - 20, 22],
            13,
            t.muted,
            false,
            true,
        );
        b.figures(&text, [10, 42, w - 20, 58], 44, t.fg, true);
        let part = self.turn();
        b.rect(20, 110, w - 40, 5, 2, t.soft(0.16));
        b.rect(20, 110, ((w - 40) as f32 * part) as i32, 5, 2, t.accent);
        let glyph = if running { "\u{e769}" } else { "\u{e768}" };
        let name = self.said(&text, running);
        b.rect(w / 2 - 20, 130, 40, 40, 20, t.soft(0.12));
        p.button([w / 2 - 20, 130, 40, 40], glyph, 17, &name, Act::Own(GO));
        p.button(
            [26, 134, 34, 32],
            "\u{e72c}",
            14,
            tr!("Volver a empezar"),
            Act::Own(AGAIN),
        );
        p.button(
            [w - 60, 134, 34, 32],
            "\u{e893}",
            14,
            tr!("Pasar a la otra tanda"),
            Act::Own(SKIP),
        );
        Ok(())
    }
    fn press(&mut self, what: u32, d: &Data) -> Reply {
        self.count
            .tune(d.number("work"), d.number("rest"), d.on("sound"));
        let turn = match what {
            GO if self.count.left_now().is_zero() => Turn::Again,
            GO => Turn::Go,
            AGAIN => Turn::Again,
            _ => Turn::Skip,
        };
        self.count.push(turn);
        self.count
            .tune(d.number("work"), d.number("rest"), d.on("sound"));
        Reply::Redraw
    }
    /// Se agarra del aro y se gira. El medio y las teclas son partes comunes.
    fn touch(&mut self, what: Touch, at: [i32; 2]) -> Reply {
        let at = at.map(|v| v as f32);
        let far = (at[0] - C[0]).hypot(at[1] - C[1]);
        match (what, self.held) {
            (Touch::Down, _) if (HEART + 1.0..BODY).contains(&far) => {
                self.held = Some((turn_of(C, at), self.turn(), false));
                Reply::Redraw
            }
            (Touch::Drag, Some((last, value, moved))) => {
                let now = turn_of(C, at);
                // Por el lado corto: cruzar las doce no da una vuelta entera.
                let by = (now - last + 0.5).rem_euclid(1.) - 0.5;
                let value = (value + by).clamp(0., 1.);
                let moved = moved || by.abs() > 0.002;
                self.held = Some((now, value, moved));
                if moved {
                    self.count.wind((value * 60.).round())
                }
                Reply::Redraw
            }
            (Touch::Up | Touch::Lost, Some((_, value, moved))) => {
                self.held = None;
                if moved && value * 60. >= 0.5 {
                    self.count.push(Turn::Go)
                }
                Reply::Redraw
            }
            _ => Reply::None,
        }
    }
    fn wheel(&mut self, by: i32) -> Reply {
        let running = self.count.running();
        let now = self.turn() * 60.;
        // De a un minuto entero, hacia arriba o hacia abajo.
        let next = if by < 0 {
            (now + 0.01).floor() + 1.
        } else {
            (now - 0.01).ceil() - 1.
        };
        self.count.wind(next.clamp(0., 60.));
        if running && next > 0. {
            self.count.push(Turn::Go)
        }
        Reply::Redraw
    }
    fn alarm(&self) -> Option<Instant> {
        self.count.end()
    }
    fn ring(&mut self) -> Option<(String, bool)> {
        self.count.ring()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn at(turn: f32) -> [i32; 2] {
        around(C, 70., turn).map(|v| v.round() as i32)
    }
    #[test]
    fn turning_sets_the_minutes_and_starts() {
        let mut c = Cooker::default();
        c.count.tune(25., 5., true);
        c.count.wind(0.);
        assert_eq!(
            c.touch(Touch::Down, [94, 90]),
            Reply::None,
            "el medio es un botón"
        );
        assert_eq!(c.touch(Touch::Down, at(0.9)), Reply::Redraw);
        for i in 1..=12 {
            c.touch(Touch::Drag, at(0.9 + i as f32 * 0.02));
        }
        let left = c.count.left_now().as_secs() / 60;
        assert!((13..=16).contains(&left), "{left}");
        assert!(!c.count.running());
        c.touch(Touch::Up, at(0.14));
        assert!(c.count.running());
        c.wheel(-1);
        assert!(c.count.running(), "la rueda no la detiene")
    }
    /// Quieta, para que el resultado no dependa de cuánto corra el reloj entre dos líneas.
    #[test]
    fn the_wheel_goes_to_whole_minutes() {
        let mut c = Cooker::default();
        for (from, by, to) in [
            (14., -1, 900),
            (14., 1, 780),
            (14.5, -1, 900),
            (14.5, 1, 840),
            // Recién arrancada ya le falta un pelo: igual cuenta como el minuto entero.
            (13.9999, -1, 900),
            (60., -1, 3600),
            (0., 1, 0),
        ] {
            c.count.wind(from);
            c.wheel(by);
            assert_eq!(c.count.left_now().as_secs(), to, "{from} {by}");
            assert!(!c.count.running())
        }
    }
    #[test]
    fn a_plain_click_on_the_ring_changes_nothing() {
        let mut c = Cooker::default();
        c.count.tune(25., 5., true);
        c.touch(Touch::Down, at(0.3));
        c.touch(Touch::Up, at(0.3));
        assert!(!c.count.running() && c.count.left_now().as_secs() == 1500)
    }
    #[test]
    fn it_stops_at_an_hour() {
        let mut c = Cooker::default();
        c.count.tune(25., 5., true);
        c.touch(Touch::Down, at(0.));
        for i in 1..90 {
            c.touch(Touch::Drag, at(i as f32 * 0.05));
        }
        assert_eq!(c.count.left_now().as_secs(), 3600)
    }
}
