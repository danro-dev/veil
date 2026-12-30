//! La luna de esta noche, calculada en el equipo: su fase, cuánto se ve y cuándo cambia.
use super::{craft::*, kept::*, *};
use crate::{
    ambient,
    draw::Ink,
    weather::{draw, local, moon},
};

/// Las cuatro fases con nombre: dónde caen y qué día.
const TURNS: [f32; 4] = [0., 0.25, 0.5, 0.75];

#[derive(Default)]
pub struct Lunar {
    body: Kept,
    words: Stamp,
}
pub fn options() -> Vec<Opt> {
    vec![choice(
        "design",
        tr!("Diseño"),
        &[("sky", tr!("Cielo de noche")), ("flat", tr!("Plano"))],
    )]
}
/// Un cielo sin nubes con sus estrellas, más claro donde está la luna.
fn night(s: &mut Slab, form: Form, moon: At, r: f32) {
    s.fill(form, |p, _| {
        let far = (p[0] - moon[0]).hypot(p[1] - moon[1]) / r;
        let deep = mix(rgb(0x2b3a74), rgb(0x0a0f28), part(0.8, 3.4, far));
        lit(deep, 0.94 + noise(p[0] * 0.05, p[1] * 0.05) * 0.12)
    })
}
fn stars(s: &mut Slab, [x, y, w, h]: [f32; 4], moon: At, r: f32, many: i32) {
    for i in 0..many {
        let at = [x + hash(i, 1) * w, y + hash(i, 2) * h];
        if (at[0] - moon[0]).hypot(at[1] - moon[1]) < r * 1.35 {
            continue;
        }
        let k = hash(i, 4);
        s.flat(
            Form::Disc(at, 0.45 + k * k * 0.75),
            thin(WHITE, 0.35 + k * 0.6),
        )
    }
}
/// En cuántos días, en palabras.
fn soon(now: i64, at: i64) -> String {
    match (at - now + 43_200) / 86_400 {
        ..=0 => tr!("hoy").into(),
        1 => tr!("mañana").into(),
        n => say!("en {n} días", "in {n} days"),
    }
}
impl Lunar {
    fn sky(&mut self, p: &mut Paper, d: &Data, phase: f32, next: &[(f32, i64)]) {
        let cells = d.cells;
        let south = moon::south();
        let order: Vec<i32> = next.iter().map(|n| (n.0 * 4.) as i32).collect();
        let ready = self
            .body
            .ready(p, ((phase * 180.) as i32, order.clone()), move |b| {
                vec![b.film(|s| {
                    if cells == [1, 1] {
                        // Un ojo de buey.
                        let c = [44., 42.];
                        let form = Form::Disc(c, 38.);
                        super::art::ground(s, form, 4.);
                        night(s, form, c, 27.);
                        stars(s, [12., 10., 64., 64.], c, 27., 34);
                        draw::moon(s, c, 26., phase, south);
                        s.bevel(form, 2.4, thin(WHITE, 0.5), thin(BLACK, 0.4));
                        return super::art::dome(s, c, 36., 0.1);
                    }
                    let area = body(b.size);
                    let form = Form::Box(area, 20.);
                    let (c, r) = if cells[0] == 2 {
                        ([94., 70.], 47.)
                    } else {
                        ([97., 89.], 61.)
                    };
                    super::art::ground(s, form, 4.);
                    night(s, form, c, r);
                    stars(s, [9., 8., area[2] - 8., area[3] - 8.], c, r, 90);
                    draw::moon(s, c, r, phase, south);
                    if cells[0] == 4 {
                        for (i, turn) in order.iter().enumerate() {
                            let at = [219., 86. + i as f32 * 24.];
                            draw::moon(s, at, 8., *turn as f32 / 4., south)
                        }
                    }
                    s.bevel(form, 1.5, thin(WHITE, 0.4), thin(BLACK, 0.4))
                })]
            });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        if cells == [1, 1] {
            return;
        }
        let now = ambient::unix();
        let full = next.iter().find(|n| n.0 == 0.5).map(|n| soon(now, n.1));
        let seen = crate::lang::percent((moon::lit(phase) * 100.).round() as u8);
        let seen = say!("{seen} iluminada", "{seen} lit");
        let dates: Vec<_> = next
            .iter()
            .map(|(turn, at)| (moon::name(*turn), short_date(&local(*at))))
            .collect();
        let words = self.words.shaded(p, 0.4, (&seen, &full, &dates), |b| {
            let one = Ink {
                bold: true,
                ..ink(15., 0xffff_ffff)
            };
            let two = ink(12., 0xffd9_e1f7);
            let name = moon::name(phase);
            if cells[0] == 2 {
                b.print(name, [12., 126., 164., 20.], &one);
                let below = match &full {
                    Some(when) => say!("{seen} · llena {when}", "{seen} · full {when}"),
                    None => seen.clone(),
                };
                return b.print(&below, [10., 145., 168., 18.], &two);
            }
            let left = |i: Ink<'static>| Ink { side: 0., ..i };
            b.print(
                name,
                [208., 18., 168., 26.],
                &Ink {
                    size: 19.,
                    ..left(one)
                },
            );
            b.print(&seen, [208., 42., 168., 18.], &left(two));
            for (i, (name, date)) in dates.iter().enumerate() {
                let y = 76. + i as f32 * 24.;
                b.print(name, [236., y, 82., 20.], &left(two));
                let end = Ink {
                    side: 1.,
                    color: 0xffff_ffff,
                    ..two
                };
                b.print(date, [316., y, 56., 20.], &end)
            }
        });
        p.put(words)
    }
}
impl Widget for Lunar {
    fn every(&self, _: &Data) -> Option<Duration> {
        Some(Duration::from_secs(3600))
    }
    fn settle(&mut self) -> bool {
        self.body.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let now = ambient::unix();
        let phase = moon::phase(now);
        let mut next: Vec<_> = TURNS.map(|t| (t, moon::next(now, t))).into();
        next.sort_by_key(|n| n.1);
        let name = moon::name(phase);
        if p.design(d) == "sky" {
            self.sky(p, d, phase, &next);
            return Ok(());
        }
        let (b, t) = (p.b, p.t);
        let mid = p.h / 2;
        if d.cells == [1, 1] {
            b.glyph("\u{e708}", [0, 12, p.w, 40], 30, t.fg);
            let size = fit(b, name, p.w - 8, 11, false);
            b.text(name, [2, 58, p.w - 4, 18], size, t.muted, false, true);
            return Ok(());
        }
        b.glyph("\u{e708}", [16, 16, 44, 44], 34, t.fg);
        let size = fit(b, name, p.w - 82, 15, true);
        b.text(name, [66, 14, p.w - 78, 24], size, t.fg, true, false);
        let seen = crate::lang::percent((moon::lit(phase) * 100.).round() as u8);
        let text = say!("{seen} iluminada", "{seen} lit");
        b.text(&text, [66, 36, p.w - 78, 20], 12, t.muted, false, false);
        for (i, (turn, at)) in next.iter().enumerate() {
            let y = mid - 16 + i as i32 * 24;
            let date = short_date(&local(*at));
            // En el mediano, sin el día de la semana: así entra «Cuarto menguante».
            let (left, room) = if p.w > 200 {
                (p.w / 2 + 24, 130)
            } else {
                (130, p.w - 140)
            };
            let date = match date.split_once(' ') {
                Some((_, rest)) if p.w < 200 => rest.to_owned(),
                _ => date,
            };
            let name = moon::name(*turn);
            let size = fit(b, name, left - 24, 13, false);
            b.text(name, [18, y, left - 20, 22], size, t.muted, false, false);
            let size = fit(b, &date, room - 2, 13, true);
            b.text(&date, [left, y, room, 22], size, t.fg, true, false)
        }
        Ok(())
    }
}
#[test]
fn days_to_the_next_one() {
    assert_eq!(soon(0, 3600), "hoy");
    assert_eq!(soon(0, 86_400), "mañana");
    assert_eq!(soon(0, 5 * 86_400), "en 5 días");
}
