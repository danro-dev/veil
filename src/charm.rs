//! Adornos del tema: un dibujo chico al lado de los títulos y en las puntas del dock, hecho con la
//! paleta. Con contraste alto no hay ninguno.
use crate::{
    draw::{Canvas, Fill, Track},
    theme::{mix, Theme},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Charm {
    #[default]
    None,
    Petals,
    Bows,
    Hearts,
    Stars,
    Sparkles,
}
pub const NAMES: [(&str, &str); 6] = [
    ("none", "Ninguno"),
    ("petals", "Pétalos"),
    ("bows", "Moños"),
    ("hearts", "Corazones"),
    ("stars", "Estrellas"),
    ("sparkles", "Destellos"),
];
const ALL: [Charm; 6] = [
    Charm::None,
    Charm::Petals,
    Charm::Bows,
    Charm::Hearts,
    Charm::Stars,
    Charm::Sparkles,
];
pub fn of(name: &str) -> Option<Charm> {
    let i = NAMES.iter().position(|n| n.0 == name)?;
    Some(ALL[i])
}
type Point = [f32; 2];
/// Contorno de un corazón entre -1 y 1.
pub fn heart(n: usize) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let y = 13. * a.cos() - 5. * (2. * a).cos() - 2. * (3. * a).cos() - (4. * a).cos();
            [a.sin().powi(3), -(y + 2.5) / 14.6]
        })
        .collect()
}
/// Lleva los puntos de un dibujo de -1 a 1 a su lugar, girados.
struct Spot {
    at: Point,
    half: f32,
    turn: f32,
}
impl Spot {
    fn go(&self, [x, y]: Point) -> Point {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        [
            self.at[0] + (x * cos - y * sin) * self.half,
            self.at[1] + (x * sin + y * cos) * self.half,
        ]
    }
    fn shape(&self, at: &[Point]) -> Track {
        Track::points(&at.iter().map(|p| self.go(*p)).collect::<Vec<_>>())
    }
    /// Una figura cerrada: arranque y curvas de tres puntos.
    fn curves(&self, from: Point, list: &[[Point; 3]]) -> Track {
        let p = Track::new();
        let mut last = from;
        for [a, b, to] in list {
            p.bend(self.go(last), self.go(*a), self.go(*b), self.go(*to));
            last = *to
        }
        p.close();
        p
    }
}
impl Charm {
    pub fn id(self) -> &'static str {
        NAMES[ALL.iter().position(|c| *c == self).unwrap_or(0)].0
    }
    /// Lo dibuja centrado en un punto. `side` es lo que ocupa.
    pub fn draw(self, b: &Canvas, at: Point, side: f32, turn: f32, t: &Theme) {
        if t.contrast || side < 4. {
            return;
        }
        let half = side / 2.;
        let spot = Spot { at, half, turn };
        let (main, other) = (t.accent, t.second);
        let ground = t.bg | 0xff00_0000;
        match self {
            Self::None => {}
            Self::Petals => {
                for i in 0..5 {
                    let petal = Spot {
                        turn: turn + 72. * i as f32,
                        at,
                        half,
                    };
                    let p = petal.curves(
                        [0., 0.04],
                        &[
                            [[-0.52, -0.3], [-0.44, -0.92], [-0.13, -1.]],
                            [[-0.08, -0.95], [-0.04, -0.88], [0., -0.8]],
                            [[0.04, -0.88], [0.08, -0.95], [0.13, -1.]],
                            [[0.44, -0.92], [0.52, -0.3], [0., 0.04]],
                        ],
                    );
                    b.paint(&p, &main.into());
                }
                for i in 0..5 {
                    let a = Spot {
                        turn: turn + 72. * i as f32,
                        at,
                        half,
                    };
                    let line = Track::new();
                    line.line(a.go([0., -0.06]), a.go([0., -0.34]));
                    b.follow(&line, half * 0.09, &mix(main, ground, 0.55).into())
                }
                let dot = Track::new();
                let r = half * 0.15;
                dot.add_oval([at[0] - r, at[1] - r, r * 2., r * 2.]);
                b.paint(&dot, &ground.into())
            }
            Self::Bows => {
                for side in [-1., 1.] {
                    let x = |v: f32| v * side;
                    let tail = spot.curves(
                        [x(0.02), 0.],
                        &[
                            [[x(0.16), 0.3], [x(0.34), 0.62], [x(0.66), 0.9]],
                            [[x(0.54), 0.9], [x(0.42), 0.9], [x(0.34), 0.86]],
                            [[x(0.3), 0.92], [x(0.27), 0.96], [x(0.24), 1.]],
                            [[x(0.08), 0.62], [x(-0.02), 0.3], [x(0.02), 0.]],
                        ],
                    );
                    b.paint(&tail, &mix(main, ground, 0.18).into());
                }
                for side in [-1., 1.] {
                    let x = |v: f32| v * side;
                    let loop_ = spot.curves(
                        [0., -0.04],
                        &[
                            [[x(0.26), -0.52], [x(0.86), -0.86], [x(0.98), -0.44]],
                            [[x(1.06), -0.1], [x(0.92), 0.36], [x(0.62), 0.3]],
                            [[x(0.4), 0.26], [x(0.16), 0.1], [0., -0.04]],
                        ],
                    );
                    b.paint(&loop_, &main.into());
                    // El revés de la cinta, que se ve por el hueco del lazo.
                    let inside = spot.curves(
                        [x(0.3), -0.1],
                        &[
                            [[x(0.5), -0.34], [x(0.76), -0.44], [x(0.8), -0.26]],
                            [[x(0.82), -0.02], [x(0.6), 0.04], [x(0.3), -0.1]],
                        ],
                    );
                    b.paint(&inside, &mix(main, ground, 0.42).into())
                }
                let r = half * 0.19;
                let knot = Track::round([at[0] - r, at[1] - r * 1.25, r * 2., r * 2.3], r * 0.8);
                b.paint(&knot, &mix(main, t.fg, 0.16).into())
            }
            Self::Hearts => {
                let p = spot.shape(&heart(48));
                b.paint(&p, &main.into());
                // Un brillo chico arriba a la izquierda.
                let shine = Track::new();
                shine.bend(
                    spot.go([-0.62, -0.28]),
                    spot.go([-0.62, -0.5]),
                    spot.go([-0.5, -0.62]),
                    spot.go([-0.36, -0.62]),
                );
                b.follow(&shine, half * 0.13, &mix(main, 0xff_ffff, 0.62).into())
            }
            Self::Stars => {
                star(b, &spot, main);
                let small = Spot {
                    at: spot.go([0.98, -0.72]),
                    half: half * 0.42,
                    turn: turn + 18.,
                };
                star(b, &small, other)
            }
            Self::Sparkles => {
                sparkle(b, &spot, main);
                for (at, k) in [([0.86, -0.78], 0.42), ([-0.74, 0.8], 0.3)] {
                    let small = Spot {
                        at: spot.go(at),
                        half: half * k,
                        turn,
                    };
                    sparkle(b, &small, other)
                }
            }
        }
    }
}
/// Cinco puntas redondeadas.
fn star(b: &Canvas, spot: &Spot, color: u32) {
    let at: Vec<Point> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 0.86 } else { 0.42 };
            let (sin, cos) = (i as f32 * 36_f32).to_radians().sin_cos();
            [sin * r, -cos * r]
        })
        .collect();
    let p = spot.shape(&at);
    b.paint(&p, &color.into());
    b.follow(&p, spot.half * 0.24, &color.into())
}
/// Cuatro puntas con los lados hacia adentro.
fn sparkle(b: &Canvas, spot: &Spot, color: u32) {
    let k = 0.13;
    let p = spot.curves(
        [0., -1.],
        &[
            [[k, -0.3], [0.3, -k], [1., 0.]],
            [[0.3, k], [k, 0.3], [0., 1.]],
            [[-k, 0.3], [-0.3, k], [-1., 0.]],
            [[-0.3, -k], [-k, -0.3], [0., -1.]],
        ],
    );
    b.paint(&p, &Fill::Flat(color))
}
#[test]
fn charms_stay_in_their_place() {
    crate::draw::init();
    let mut c = crate::Config::factory();
    c.theme = "kawaii".into();
    let t = Theme::with(&c, "", false);
    for (id, _) in NAMES {
        let charm = of(id).unwrap();
        assert_eq!(charm.id(), id);
        let b = Canvas::new(60, 60);
        b.clear();
        charm.draw(&b, [30., 30.], 30., 0., &t);
        let drawn = (0..3600).filter(|i| b.pixel(i % 60, i / 60) >> 24 > 40);
        assert_eq!(drawn.count() > 60, charm != Charm::None, "{id}");
        assert_eq!(b.pixel(3, 3) >> 24, 0);
        // Con contraste alto no se dibuja nada.
        b.clear();
        charm.draw(&b, [30., 30.], 30., 0., &Theme::plain());
        assert!((0..3600).all(|i| b.pixel(i % 60, i / 60) == 0));
    }
    assert!(of("gatos").is_none());
}
