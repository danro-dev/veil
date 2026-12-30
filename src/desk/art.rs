//! Los objetos del escritorio, dibujados con `craft`. Cada función arma capas con lo que recibe y
//! nada más: se pueden pintar en otro hilo y guardarse. La luz viene siempre de arriba.
use super::craft::*;

pub mod gauge;
pub mod office;
pub mod pet;
pub mod sound;
pub mod time;
pub mod trinket;

/// De qué color es el mundo: claro u oscuro, y el acento del tema.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub dark: bool,
    pub accent: Color,
    pub bg: Color,
    pub fg: Color,
}
impl std::hash::Hash for Skin {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.dark.hash(h);
        for c in [self.accent, self.bg, self.fg] {
            c.map(f32::to_bits).hash(h)
        }
    }
}
/// De qué está hecho un cuerpo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stuff {
    /// Plástico o esmalte: claro u oscuro según el tema.
    Matte,
    Steel,
    Walnut,
    Oak,
    /// Del color de acento.
    Tint,
}
impl Stuff {
    pub fn find(id: &str) -> Self {
        match id {
            "steel" => Self::Steel,
            "walnut" => Self::Walnut,
            "oak" => Self::Oak,
            "tint" => Self::Tint,
            _ => Self::Matte,
        }
    }
    pub fn at(self, p: At, skin: &Skin) -> Color {
        match self {
            Self::Matte if skin.dark => rubber(p, rgb(0x2a2c32)),
            Self::Matte => rubber(p, rgb(0xf1eee8)),
            Self::Steel if skin.dark => brushed(p, rgb(0x52565e)),
            Self::Steel => brushed(p, rgb(0xc9ccd1)),
            Self::Walnut => wood(p, rgb(0x4a2c1b), rgb(0x8a5a38)),
            Self::Oak => wood(p, rgb(0xb98a55), rgb(0xe3bd87)),
            Self::Tint => rubber(p, lit(skin.accent, 0.86)),
        }
    }
    /// Si lo que se escriba encima tiene que ser claro.
    pub fn dark(self, skin: &Skin) -> bool {
        light(self.at([31., 17.], skin)) < 0.52
    }
}
/// Sombra de algo apoyado: una pegada al borde y otra ancha.
pub fn ground(s: &mut Slab, form: Form, lift: f32) {
    s.shadow(form, [0., lift * 0.55], lift * 1.1, thin(BLACK, 0.3));
    s.shadow(form, [0., 0.8], 1.5, thin(BLACK, 0.34))
}
/// Un cuerpo macizo: material, luz de arriba y cantos matados.
pub fn case(s: &mut Slab, area: [f32; 4], r: f32, stuff: Stuff, skin: &Skin) {
    let form = Form::Box(area, r);
    ground(s, form, 4.);
    let [_, y, _, h] = area;
    s.fill(form, |p, _| {
        lit(stuff.at(p, skin), 1.05 - 0.13 * part(y, y + h, p[1]))
    });
    s.bevel(form, 1.7, thin(WHITE, 0.55), thin(BLACK, 0.34));
    s.bevel(form, 5., thin(WHITE, 0.12), thin(BLACK, 0.16))
}
/// Un hueco en el cuerpo, con su fondo.
pub fn well(s: &mut Slab, form: Form, low: Color) {
    let grown = match form {
        Form::Box([x, y, w, h], r) => Form::Box([x - 1., y - 1., w + 2., h + 2.], r + 1.),
        Form::Disc(c, r) => Form::Disc(c, r + 1.),
        f => f,
    };
    s.bevel(grown, 1.6, thin(BLACK, 0.4), thin(WHITE, 0.5));
    s.flat(form, low);
    s.sunk(form, [0., 2.], 6., thin(BLACK, 0.5));
    s.sunk(form, [0., 0.6], 1.6, thin(BLACK, 0.5))
}
/// Reflejo de un cristal: una franja de luz cruzada, más fuerte arriba.
pub fn sheen(s: &mut Slab, form: Form, area: [f32; 4], a: f32) {
    let [x, y, w, h] = area;
    s.fill(form, |p, _| {
        let (u, v) = ((p[0] - x) / w, (p[1] - y) / h);
        let t = u + v * 0.62;
        let band = part(0.98, 0.94, t) * (0.35 + 0.65 * part(0.95, 0.1, t));
        let second = part(1.04, 1.07, t) * part(1.2, 1.17, t) * 0.55;
        thin(WHITE, (band + second) * a * part(1.25, 0.2, v))
    })
}
/// El reflejo de un vidrio redondo: una medialuna arriba y otra, tenue, abajo.
pub fn dome(s: &mut Slab, c: At, r: f32, a: f32) {
    let body = Form::Disc(c, r);
    let under = Form::Disc([c[0] + r * 0.16, c[1] + r * 0.34], r * 1.02);
    s.minus(body, under, |p, _| {
        let v = part(c[1] - r, c[1] + r * 0.1, p[1]);
        thin(WHITE, a * (1. - v * 0.8))
    });
    let over = Form::Disc([c[0] - r * 0.05, c[1] - r * 0.1], r * 1.01);
    s.minus(body, over, |_, _| thin(WHITE, a * 0.35))
}
/// Un tornillo con su ranura.
pub fn screw(s: &mut Slab, c: At, r: f32, turn: f32) {
    let head = Form::Disc(c, r);
    s.shadow(head, [0., 0.6], 1., thin(BLACK, 0.4));
    s.fill(head, |p, _| spun(c, p, rgb(0xb8bcc2)));
    s.bevel(head, r * 0.4, thin(WHITE, 0.6), thin(BLACK, 0.4));
    s.flat(
        Form::Line(
            around(c, r * 0.62, turn),
            around(c, r * 0.62, turn + 0.5),
            r * 0.3,
        ),
        thin(BLACK, 0.55),
    )
}
/// Un botón que se aprieta, sin su signo.
pub fn key(s: &mut Slab, area: [f32; 4], r: f32, c: Color, down: bool) {
    let form = Form::Box(area, r);
    if down {
        s.fill(form, |p, _| rubber(p, lit(c, 0.88)));
        s.sunk(form, [0., 1.6], 3.5, thin(BLACK, 0.45));
        return;
    }
    s.shadow(form, [0., 1.6], 2.6, thin(BLACK, 0.5));
    let [_, y, _, h] = area;
    s.fill(form, |p, _| {
        lit(rubber(p, c), 1.1 - 0.2 * part(y, y + h, p[1]))
    });
    s.bevel(form, 1.4, thin(WHITE, 0.5), thin(BLACK, 0.35))
}
