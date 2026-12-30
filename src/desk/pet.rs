//! La mascota: vive en un estante. De día se sienta y pasea, de noche duerme y con música baila.
use super::{
    art::{pet as art, pet::*, *},
    craft::*,
    kept::*,
    *,
};
use crate::draw::Ink;
use std::time::Instant;

const PLAY: u32 = 0;
/// Cada tramo del día hace una cosa. Se mueve al empezar y después se queda quieta.
const SLOT: i64 = 40_000;
/// Entre cuadros, en milisegundos: diez por segundo alcanzan para un gato.
const FRAME: u64 = 100;
/// Lo que dura un mimo.
const JOY: f32 = 3.2;

#[derive(Default)]
pub struct Pet {
    shelf: Kept,
    words: Stamp,
    petted: Option<Instant>,
    /// Hasta qué momento del tramo se mueve.
    busy: i64,
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "who",
            tr!("Quién es"),
            &[("cat", tr!("Un gatito")), ("rabbit", tr!("Un conejo"))],
        ),
        choice("coat", tr!("Pelo"), &COATS.map(|c| (c.0, tr!(c.1)))),
        option("title", tr!("Nombre"), "text", "".into()),
        toggle("music", tr!("Escuchar la música que suena"), true),
        toggle("walks", tr!("Pasear"), true),
    ]
}
/// Qué hace en un momento del día. `x` es dónde está, de 0 a 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Now {
    pose: Pose,
    x: f32,
    flip: bool,
    /// Milisegundos del tramo en los que se mueve.
    busy: i64,
}
/// Dónde queda sentada en cada tramo.
fn stop(slot: i64) -> f32 {
    // Un paseo cada tanto: la mayoría de los tramos se queda donde estaba.
    let own = |n: i64| hash(n as i32, 71) > 0.55;
    let from = (0..12).find(|i| own(slot - i)).unwrap_or(12);
    0.12 + 0.76 * hash((slot - from) as i32, 29)
}
/// `wide` es cuántas veces entra en el estante: con poco lugar no pasea.
fn doing(ms: i64, music: bool, walks: bool, wide: f32) -> Now {
    let (slot, t) = (ms.div_euclid(SLOT), ms.rem_euclid(SLOT));
    let hour = ms / 3_600_000;
    let here = if walks && wide > 1.6 { stop(slot) } else { 0.5 };
    let look = hash(slot as i32, 13) > 0.5;
    let sit = |pose, busy| Now {
        pose,
        x: here,
        flip: look,
        busy,
    };
    if music {
        return sit(Pose::Listen, SLOT);
    }
    if !(7..23).contains(&hour) {
        return Now {
            x: if wide > 1.6 { 0.2 } else { 0.5 },
            flip: false,
            ..sit(Pose::Sleep, 0)
        };
    }
    let before = if walks && wide > 1.6 {
        stop(slot - 1)
    } else {
        0.5
    };
    let far = here - before;
    // Tres segundos y medio por cada cuerpo de distancia.
    let long = (far.abs() * wide * 1500.) as i64;
    if far.abs() > 0.02 && t < long {
        let k = t as f32 / long as f32;
        return Now {
            pose: Pose::Walk,
            x: before + far * k,
            flip: far < 0.,
            busy: long + 2500,
        };
    }
    // Una siesta corta cada tanto.
    if hash(slot as i32, 47) > 0.82 && far.abs() <= 0.02 {
        return sit(Pose::Sleep, 5000);
    }
    sit(Pose::Sit, if far.abs() > 0.02 { long + 2500 } else { 2500 })
}
impl Pet {
    fn joyful(&self) -> Option<f32> {
        let t = self.petted?.elapsed().as_secs_f32();
        (t < JOY).then_some(t)
    }
}
impl Widget for Pet {
    fn every(&self, d: &Data) -> Option<Duration> {
        if self.joyful().is_some() || d.moves() && d.millis().rem_euclid(SLOT) < self.busy {
            return Some(Duration::from_millis(FRAME));
        }
        Some(Duration::from_millis(SLOT as u64))
    }
    fn settle(&mut self) -> bool {
        self.shelf.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let kind = if d.text("who") == "rabbit" {
            art::Kind::Rabbit
        } else {
            art::Kind::Cat
        };
        let name = Some(d.text("title")).filter(|n| !n.is_empty());
        let called = name.unwrap_or(match kind {
            art::Kind::Cat => tr!("El gatito"),
            art::Kind::Rabbit => tr!("El conejo"),
        });
        let playing = d.on("music") && d.song.is_some_and(|s| s.playing);
        let [w, h] = [p.w as f32, p.h as f32];
        let thick = if p.h < 100 { 9. } else { 15. };
        let floor = h - thick - 10.;
        // Las orejas del conejo sobresalen de su alto.
        let tall = if kind == art::Kind::Rabbit {
            0.72
        } else {
            0.87
        };
        let k = (floor * tall).min(128.);
        let wide = (w - 20.) / k;
        let mut now = doing(d.millis(), playing, d.on("walks"), wide);
        let mut t = d.millis() as f32 % 1_000_000. / 1000.;
        if let Some(own) = self.joyful() {
            (now.pose, t) = (Pose::Happy, own)
        }
        if !d.moves() {
            // Quieta: siempre la misma postura del tramo, sin caminar.
            t = 1.;
            if now.pose == Pose::Walk {
                now.pose = Pose::Sit
            }
        }
        self.busy = now.busy;
        let text = match now.pose {
            Pose::Sleep => say!("{called} duerme", "{called} is sleeping"),
            Pose::Listen => say!("{called} escucha música", "{called} is listening to music"),
            Pose::Walk => say!("{called} pasea", "{called} is taking a walk"),
            _ => say!(
                "{called} te mira. Tocá para hacerle un mimo.",
                "{called} looks at you. Click to pet it."
            ),
        };
        if p.t.contrast {
            // Sin colores propios no hay dibujo que se entienda: lo dice con palabras.
            p.target([6, 6, p.w - 12, p.h - 12], p.t.inner, &text, Act::Own(PLAY));
            let own = ink(14., p.t.fg);
            let list = p.b.broken(&text, w - 24., 3, &own);
            let top = (h - list.len() as f32 * 20.) / 2.;
            for (i, line) in list.iter().enumerate() {
                p.b.print(line, [12., top + i as f32 * 20., w - 24., 20.], &own)
            }
            return Ok(());
        }
        let skin = p.skin();
        let night = now.pose == Pose::Sleep;
        let ready = self.shelf.ready(p, (skin, thick as i32), move |b| {
            let shelf = b.film(|s| {
                let stuff = if skin.dark { Stuff::Walnut } else { Stuff::Oak };
                let form = Form::Box([5., h - thick - 7., w - 10., thick], 3.);
                ground(s, form, 5.);
                s.fill(form, |p, _| {
                    let v = part(h - thick - 7., h - 7., p[1]);
                    lit(stuff.at([p[0], p[1] * 1.7], &skin), 1.16 - 0.36 * v)
                });
                s.bevel(form, 1.4, thin(WHITE, 0.5), thin(BLACK, 0.4))
            });
            let bed = b.film(|s| {
                let (x, long) = if wide > 1.6 {
                    (10. + (w - 20.) * 0.2, k * 1.18)
                } else {
                    (w / 2., k * 1.2)
                };
                let tall = k * 0.2;
                cushion(
                    s,
                    [x - long / 2., floor - tall * 0.72, long, tall],
                    mix(skin.accent, WHITE, 0.12),
                )
            });
            vec![shelf, bed]
        });
        if !ready {
            return Ok(());
        }
        p.put(&self.shelf.films[0]);
        if let Some(name) = name {
            if thick > 12. {
                let stuff = if skin.dark { Stuff::Walnut } else { Stuff::Oak };
                let [strong, _] = inks(stuff, &skin);
                p.put(self.words.get(p, (name, skin), |b| {
                    let one = Ink {
                        bold: true,
                        ..ink(10.5, strong)
                    };
                    engrave(
                        b,
                        name,
                        [20., h - thick - 7.5, w - 40., thick],
                        &one,
                        stuff,
                        &skin,
                    )
                }))
            }
        }
        // La cama está puesta solo de noche o en una siesta en ese lugar.
        let bed = night && (now.x - if wide > 1.6 { 0.2 } else { 0.5 }).abs() < 0.01;
        if bed {
            p.put(&self.shelf.films[1])
        }
        let look = Look {
            kind,
            coat: coat(d.text("coat")),
            pose: now.pose,
            t,
            flip: now.flip,
            accent: skin.accent,
        };
        // Solo se pinta el pedazo donde está: el resto del estante ya está hecho.
        let side = [(k * 1.36) as i32, (k * 1.42) as i32];
        let x = 10. + (w - 20.) * now.x;
        let x = x.clamp(k * 0.5, w - k * 0.5);
        let mut s = p.slab(side);
        let foot = [side[0] as f32 / 2., side[1] as f32 - 0.17 * k];
        art::pet(&mut s, foot, k, look);
        let lift = if bed { k * 0.1 } else { 0. };
        p.put_at(&s.film(), [x - foot[0], floor + 1.5 - lift - foot[1]], 1.);
        let half = (k * 0.55) as i32;
        let area = [
            (x as i32 - half).max(0),
            (floor - k * 0.95) as i32,
            half * 2,
            (k * 0.95) as i32,
        ];
        p.spot(
            [area[0], area[1].max(0), area[2].min(p.w - area[0]), area[3]],
            &text,
            Act::Own(PLAY),
        );
        Ok(())
    }
    fn press(&mut self, _: u32, d: &Data) -> Reply {
        if d.moves() {
            self.petted = Some(Instant::now())
        }
        Reply::Redraw
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const HOUR: i64 = 3_600_000;
    #[test]
    fn it_sleeps_at_night_and_dances_with_music() {
        for h in [0, 3, 6, 23] {
            assert_eq!(
                doing(h * HOUR + 5, false, true, 4.).pose,
                Pose::Sleep,
                "{h}"
            )
        }
        assert_eq!(doing(3 * HOUR, true, true, 4.).pose, Pose::Listen);
        assert_ne!(doing(12 * HOUR, false, true, 4.).pose, Pose::Listen)
    }
    #[test]
    fn walks_have_no_jumps() {
        // Todo un día, de a cien milisegundos en los tramos en que se mueve.
        let mut last = doing(8 * HOUR, false, true, 4.);
        let mut walked = 0;
        for t in (8 * HOUR / 100..12 * HOUR / 100).map(|n| n * 100) {
            let now = doing(t, false, true, 4.);
            assert!((now.x - last.x).abs() < 0.03, "{t}: {last:?} {now:?}");
            assert!((0. ..=1.).contains(&now.x));
            walked += usize::from(now.pose == Pose::Walk);
            last = now
        }
        assert!(walked > 100, "{walked}");
        let still = |t| doing(t, false, false, 4.).pose != Pose::Walk;
        assert!((8 * HOUR / 1000..10 * HOUR / 1000).all(|n| still(n * 1000)))
    }
    #[test]
    fn it_rests_most_of_the_time() {
        let day = (7 * HOUR / SLOT)..(23 * HOUR / SLOT);
        let many = day.end - day.start;
        let busy: i64 = day.map(|n| doing(n * SLOT, false, true, 3.).busy).sum();
        assert!(busy < many * SLOT / 5, "{}", busy * 100 / (many * SLOT))
    }
}
