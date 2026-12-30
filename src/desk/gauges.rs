//! El equipo como tablero: relojes de aguja o anillos, y la curva del último minuto en una pantalla.
use super::{
    art::{gauge as art, *},
    craft::*,
    kept::*,
    load::{size, Sample},
    *,
};
use crate::draw::Ink;
use std::time::Instant;

const TONES: [Color; 3] = [rgb(0xff5a72), rgb(0x46c987), rgb(0x46a6ff)];

#[derive(Default)]
pub struct Gauges {
    body: Kept,
    words: Stamp,
    curve: Stamp,
    /// Dónde está cada aguja y adónde va, de 0 a 1.
    now: [f32; 4],
    goal: [f32; 4],
    last: Option<Instant>,
}
/// La red no tiene un máximo: se mide por cuántas cifras tiene, hasta 100 MB por segundo.
fn traffic(bytes: u64) -> f32 {
    ((bytes as f32 / 1024.).max(1.).log10() / 5.).clamp(0., 1.)
}
impl Gauges {
    pub fn settle(&mut self) -> bool {
        self.body.settle()
    }
    pub fn moving(&self) -> bool {
        let far = |i: usize| (self.goal[i] - self.now[i]).abs() > 0.012;
        (0..4).any(far)
    }
    /// Las agujas tienen peso: se acercan rápido y frenan.
    fn approach(&mut self, d: &Data, s: Sample) {
        let part = |v: u8| f32::from(v.min(100)) / 100.;
        self.goal = [
            part(s.cpu),
            part(s.memory),
            part(s.disk),
            traffic(s.down + s.up),
        ];
        let gap = self
            .last
            .replace(Instant::now())
            .map(|t| t.elapsed().as_secs_f32());
        // La primera vez, tras una pausa o sin animaciones, van directo a su lugar.
        let k = gap.filter(|g| *g < 3. && d.moves());
        let k = k.map_or(1., |g| 1. - (-g.min(0.12) * 9.).exp());
        for i in 0..4 {
            self.now[i] += (self.goal[i] - self.now[i]) * k
        }
        if !self.moving() {
            self.now = self.goal
        }
    }
    pub fn paint(&mut self, p: &mut Paper, d: &Data, design: &str) {
        let s = d.load.back().copied();
        self.approach(d, s.unwrap_or_default());
        if design == "rings" {
            self.rings(p, d, s)
        } else {
            self.needles(p, d, s)
        }
    }
    fn texts(s: Option<Sample>) -> [(&'static str, String); 4] {
        let percent = |v: u8| s.map_or("–".into(), |_| format!("{v}%"));
        let v = s.unwrap_or_default();
        [
            ("CPU", percent(v.cpu)),
            (tr!("Memoria"), percent(v.memory)),
            (tr!("Disco"), percent(v.disk)),
            (
                tr!("Red"),
                s.map_or("–".into(), |_| format!("{}/s", size(v.down + v.up))),
            ),
        ]
    }
    fn needles(&mut self, p: &mut Paper, d: &Data, s: Option<Sample>) {
        let (skin, stuff) = (p.skin(), made(d, Stuff::Matte));
        let large = d.cells == [4, 2];
        let (r, at): (f32, Vec<At>) = match d.cells {
            [2, 1] => (34., vec![[49., 42.5], [139., 42.5]]),
            [2, 2] => (
                39.,
                [[51., 49.], [137., 49.], [51., 135.], [137., 135.]].into(),
            ),
            _ => (41., (0..4).map(|i| [54. + i as f32 * 93.3, 51.]).collect()),
        };
        let places = at.clone();
        let glass = [17., 101., 354., 71.];
        let ready = self
            .body
            .ready(p, ("needles", stuff, skin, d.cells), move |b| {
                vec![b.film(|s| {
                    case(s, body(b.size), if large { 22. } else { 17. }, stuff, &skin);
                    for c in &places {
                        art::meter(s, *c, r, &skin)
                    }
                    if large {
                        sound::screen(s, glass, 8.)
                    }
                })]
            });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        let texts = Self::texts(s);
        let words = self.words.get(p, (&texts, skin), |b| {
            let [strong, soft] = if skin.dark {
                [0xfff4_f4f6, 0xffb9_bdc6]
            } else {
                [0xff24_262b, 0xff5a_5e68]
            };
            for (c, (name, value)) in at.iter().zip(&texts) {
                let (x, w) = (c[0] - r * 0.62, r * 1.24);
                let one = Ink {
                    bold: true,
                    ..ink(r * 0.29, strong)
                };
                // La de la red lleva la unidad en lugar del nombre: es la única que no es un porcentaje.
                let (value, name) = value.split_once(' ').unwrap_or((value, name));
                b.print(value, [x, c[1] + r * 0.2, w, r * 0.3], &one);
                b.print(
                    name,
                    [x, c[1] + r * 0.47, w, r * 0.26],
                    &ink(r * 0.25, soft),
                )
            }
        });
        p.put(words);
        let side = (r * 2.) as i32 + 2;
        for (c, v) in at.iter().zip(self.now) {
            let mut one = p.slab([side, side]);
            let mid = [side as f32 / 2.; 2];
            art::needle(&mut one, mid, r, v, &skin);
            p.put_at(&one.film(), [c[0] - mid[0], c[1] - mid[1]], 1.)
        }
        if large {
            self.history(p, d, glass)
        }
    }
    /// El último minuto en una pantalla: el procesador encima y la memoria detrás.
    fn history(&mut self, p: &Paper, d: &Data, [x, y, w, h]: [f32; 4]) {
        let load: Vec<Sample> = d.load.iter().rev().take(31).copied().collect();
        let last = load.first().copied();
        let speed = last.map(|s| (size(s.down), size(s.up)));
        let key = (
            load.iter().map(|s| (s.cpu, s.memory)).collect::<Vec<_>>(),
            &speed,
        );
        let film = self.curve.get(p, key, |b| {
            let (left, base, tall) = (x + 10., y + h - 9., h - 26.);
            let wide = w - 118.;
            for i in 0..4 {
                let y = base - tall * i as f32 / 3.;
                b.rect(left as i32, y as i32, wide as i32, 1, 0, 0x1fff_ffff)
            }
            for (get, tone) in [
                ((|s: &Sample| s.memory) as fn(&Sample) -> u8, TONES[1]),
                (|s: &Sample| s.cpu, TONES[0]),
            ] {
                let at: Vec<At> = load
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let v = f32::from(get(s).min(100)) / 100.;
                        [left + wide - wide * i as f32 / 30., base - tall * v]
                    })
                    .collect();
                if let [first, .., end] = at[..] {
                    let mut fill = at.clone();
                    fill.extend([[end[0], base], [first[0], base]]);
                    b.shape(&fill, theme_alpha(tone, 0.2));
                    b.trail(&at, 1.8, hex(tone) | 0xff00_0000)
                }
            }
            let line = |s: &str, y: f32, size: f32, color: u32, side: f32| {
                let ink = Ink {
                    side,
                    ..ink(size, color)
                };
                b.print(s, [x + w - 100., y, 90., 16.], &ink)
            };
            for (i, (name, tone)) in [("CPU", TONES[0]), (tr!("Memoria"), TONES[1])]
                .into_iter()
                .enumerate()
            {
                let own = Ink {
                    side: 0.,
                    bold: true,
                    ..ink(10., hex(mix(tone, WHITE, 0.25)) | 0xff00_0000)
                };
                b.print(name, [left + i as f32 * 60., y + 3., 58., 12.], &own)
            }
            if let Some((down, up)) = &speed {
                line(&format!("↓ {down}/s"), y + 14., 12.5, 0xffe8_ecf4, 1.);
                line(&format!("↑ {up}/s"), y + 31., 12.5, 0xffe8_ecf4, 1.);
                let free = last.map(|s| say!("{} libres", "{} free", size(s.free)));
                line(&free.unwrap_or_default(), y + 48., 11., 0xffa9_b1c0, 1.)
            }
        });
        p.put(film)
    }
    fn rings(&mut self, p: &mut Paper, d: &Data, s: Option<Sample>) {
        let skin = p.skin();
        let large = d.cells == [4, 2];
        let (c, r, wide): (At, [f32; 3], f32) = match d.cells {
            [2, 1] => ([46., 42.5], [31.5, 22., 12.5], 8.2),
            [2, 2] => ([94., 72.], [54., 38., 22.], 14.),
            _ => ([94., 91.], [70., 50., 30.], 17.5),
        };
        let glass = [186., 101., 185., 71.];
        let ready = self.body.ready(p, ("rings", skin, d.cells), move |b| {
            vec![b.film(|s| {
                case(
                    s,
                    body(b.size),
                    if large { 22. } else { 17. },
                    Stuff::Matte,
                    &skin,
                );
                if large {
                    sound::screen(s, glass, 8.)
                }
            })]
        });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        let side = (r[0] * 2. + wide + 8.) as i32;
        let mut one = p.slab([side, side]);
        let mid = [side as f32 / 2.; 2];
        for i in 0..3 {
            art::hoop(&mut one, mid, r[i], wide, self.now[i], TONES[i], &skin)
        }
        p.put_at(&one.film(), [c[0] - mid[0], c[1] - mid[1]], 1.);
        let texts = Self::texts(s);
        let cells = d.cells;
        let words = self.words.get(p, (&texts, skin), |b| {
            let [strong, soft] = inks(Stuff::Matte, &skin);
            for (i, (name, value)) in texts.iter().take(3).enumerate() {
                let own = i as f32;
                // Al lado o debajo, según dónde sobre lugar.
                let ([x, y, w], side) = match cells {
                    [2, 1] => ([90., 14. + own * 19.5, 82.], 0.),
                    [2, 2] => ([14. + own * 54., 141., 52.], 0.5),
                    _ => ([190. + own * 60., 26., 58.], 0.5),
                };
                let tone = hex(TONES[i]) | 0xff00_0000;
                let number = Ink {
                    bold: true,
                    ..ink(12.5, strong)
                };
                if cells == [2, 1] {
                    b.rect(x as i32, y as i32 + 5, 8, 8, 4, tone);
                    b.print(
                        name,
                        [x + 12., y, w - 46., 18.],
                        &Ink {
                            side: 0.,
                            ..ink(11., soft)
                        },
                    );
                    b.print(value, [x, y, w, 18.], &Ink { side: 1., ..number })
                } else {
                    let k = if large { 1.5 } else { 1. };
                    b.print(
                        value,
                        [x, y, w, 16. * k],
                        &Ink {
                            size: 13. * k,
                            side,
                            ..number
                        },
                    );
                    b.print(
                        name,
                        [x, y + 16. * k, w, 15. * k],
                        &ink(10.5 * k.min(1.15), soft),
                    );
                    b.rect((x + w / 2. - 9.) as i32, (y - 5.) as i32, 18, 3, 1, tone)
                }
            }
        });
        p.put(words);
        if large {
            self.short_history(p, d, glass)
        }
    }
    fn short_history(&mut self, p: &Paper, d: &Data, area: [f32; 4]) {
        let load: Vec<Sample> = d.load.iter().rev().take(31).copied().collect();
        let speed = load.first().map(|s| (size(s.down), size(s.up)));
        let key = (load.iter().map(|s| s.cpu).collect::<Vec<_>>(), &speed);
        let [x, y, w, h] = area;
        let film = self.curve.get(p, key, |b| {
            let base = y + h - 8.;
            let at: Vec<At> = load
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let v = f32::from(s.cpu.min(100)) / 100.;
                    [
                        x + w - 10. - (w - 20.) * i as f32 / 30.,
                        base - (h - 32.) * v,
                    ]
                })
                .collect();
            if let [first, .., end] = at[..] {
                let mut fill = at.clone();
                fill.extend([[end[0], base], [first[0], base]]);
                b.shape(&fill, theme_alpha(TONES[0], 0.24));
                b.trail(&at, 1.8, hex(TONES[0]) | 0xff00_0000)
            }
            if let Some((down, up)) = &speed {
                let text = format!("↓ {down}/s   ↑ {up}/s");
                b.print(
                    &text,
                    [x + 8., y + 4., w - 16., 15.],
                    &ink(11.5, 0xffe8_ecf4),
                )
            }
        });
        p.put(film)
    }
}
fn theme_alpha(c: Color, a: f32) -> u32 {
    crate::theme::alpha(hex(c) | 0xff00_0000, a)
}
#[test]
fn traffic_fits_the_dial() {
    assert_eq!((traffic(0), traffic(u64::MAX)), (0., 1.));
    let steps = [1 << 10, 100 << 10, 10 << 20, 100 << 20].map(traffic);
    assert!(steps.windows(2).all(|v| v[0] < v[1]), "{steps:?}");
}
