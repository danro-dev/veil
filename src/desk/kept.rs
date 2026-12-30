//! Capas de los objetos: se pintan una vez, en otro hilo, y se guardan mientras nada cambie.
use super::{
    art::{Skin, Stuff},
    craft::{self, Color, Film, Slab},
    Paper,
};
use crate::{
    draw::{Canvas, Ink, Word},
    events,
    theme::{self, Theme},
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        mpsc::{channel, Receiver},
        Mutex,
    },
};

fn number(key: impl Hash, p: &Paper) -> u64 {
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    (p.w, p.h, (p.b.zoom() * 1000.) as i32).hash(&mut h);
    h.finish()
}
/// Una lámina en blanco del tamaño del widget, para quien arma las capas.
pub struct Bench {
    pub size: [i32; 2],
    pub zoom: f32,
}
impl Bench {
    pub fn film(&self, f: impl FnOnce(&mut Slab)) -> Film {
        self.part(self.size, f)
    }
    pub fn part(&self, size: [i32; 2], f: impl FnOnce(&mut Slab)) -> Film {
        let mut s = Slab::new(size, self.zoom);
        f(&mut s);
        s.film()
    }
}
/// Una tanda de capas a la vez: al arrancar no se juntan diez hilos pintando.
static TURN: Mutex<()> = Mutex::new(());
#[derive(Default)]
pub struct Kept {
    key: u64,
    size: [i32; 2],
    pub films: Vec<Film>,
    wait: Option<(u64, Receiver<Vec<Film>>)>,
}
impl Kept {
    /// Deja listas las capas de esta clave. Mientras se pintan siguen las anteriores, si las hay del
    /// mismo tamaño. Devuelve si hay algo para poner.
    pub fn ready(
        &mut self,
        p: &Paper,
        key: impl Hash,
        make: impl FnOnce(&Bench) -> Vec<Film> + Send + 'static,
    ) -> bool {
        let key = number(key, p);
        let desk = Bench {
            size: [p.w, p.h],
            zoom: p.b.zoom(),
        };
        let px = [p.b.w, p.b.h];
        if self.size != px {
            (self.key, self.size) = (0, px);
            self.films.clear();
            self.wait = None
        }
        if self.key == key {
            return true;
        }
        if self.wait.as_ref().is_some_and(|w| w.0 == key) {
            return !self.films.is_empty();
        }
        // Sin ventana a quien avisar es una vista previa o una prueba: se espera acá.
        if p.dock == 0 {
            self.films = make(&desk);
            self.key = key;
            return true;
        }
        let (send, wait) = channel();
        let dock = p.dock;
        std::thread::spawn(move || {
            let _turn = TURN.lock();
            let _ = send.send(make(&desk));
            events::ready(dock)
        });
        self.wait = Some((key, wait));
        !self.films.is_empty()
    }
    /// Llegaron las que se esperaban.
    pub fn settle(&mut self) -> bool {
        let Some((key, films)) = self
            .wait
            .as_ref()
            .and_then(|(key, w)| Some((*key, w.try_recv().ok()?)))
        else {
            return false;
        };
        (self.key, self.films, self.wait) = (key, films, None);
        true
    }
}
/// Una lámina que depende de lo que se escribe en ella: se rehace cuando cambia.
#[derive(Default)]
pub struct Stamp {
    /// Cambia cada vez que se rehace.
    pub key: u64,
    pub film: Film,
    /// Lo que dice, para quien usa un lector de pantalla.
    words: Vec<Word>,
}
impl Stamp {
    /// Con letras, del tamaño del widget.
    pub fn get(&mut self, p: &Paper, key: impl Hash, f: impl FnOnce(&Canvas)) -> &Film {
        self.part(p, [p.w, p.h], key, f)
    }
    pub fn part(
        &mut self,
        p: &Paper,
        size: [i32; 2],
        key: impl Hash,
        f: impl FnOnce(&Canvas),
    ) -> &Film {
        // Si recién ahora hay un lector, se escribe otra vez para saber qué dice.
        let key = number((key, size, crate::uia::live()), p);
        if self.key != key || self.film.w == 0 {
            let [w, h] = size.map(|v| ((v as f32 * p.b.zoom()).round() as i32).max(1));
            let own = Canvas::new(w, h);
            own.clear();
            own.scale(p.b.zoom());
            f(&own);
            self.film = Film {
                w,
                h,
                data: own.kept(),
            };
            (self.key, self.words) = (key, own.words())
        }
        for (area, text) in &self.words {
            p.b.told(*area, text)
        }
        &self.film
    }
    /// Con letras blancas y su sombra alrededor: se leen sobre un líquido, un cielo o una foto.
    pub fn shaded(
        &mut self,
        p: &Paper,
        strong: f32,
        key: impl Hash,
        f: impl FnOnce(&Canvas),
    ) -> &Film {
        let old = self.key;
        self.get(p, key, f);
        if self.key != old {
            let far = |v: f32| ((v * p.b.zoom()).round() as i32).max(1);
            let dark = craft::thin(craft::BLACK, strong);
            let mut all = self.film.haze(far(3.6), dark);
            let near = self.film.haze(far(1.3), dark);
            all.lay(&near, 0, 0, 1.);
            all.lay(&self.film, 0, 0, 1.);
            self.film = all
        }
        &self.film
    }
    /// Sin letras: dibujada con `craft`.
    pub fn drawn(&mut self, p: &Paper, key: impl Hash, f: impl FnOnce(&mut Slab)) -> &Film {
        let key = number(key, p);
        if self.key != key || self.film.w == 0 {
            let mut s = Slab::new([p.w, p.h], p.b.zoom());
            f(&mut s);
            self.film = s.film();
            self.key = key
        }
        &self.film
    }
}
impl Paper<'_> {
    pub fn put(&self, film: &Film) {
        self.put_at(film, [0., 0.], 1.)
    }
    pub fn put_at(&self, film: &Film, at: [f32; 2], alpha: f32) {
        self.b.lay(&film.data, film.size(), at, alpha)
    }
    /// Una lámina del tamaño del widget, para lo que cambia en cada cuadro.
    pub fn slab(&self, size: [i32; 2]) -> Slab {
        Slab::new(size, self.b.zoom())
    }
    pub fn skin(&self) -> Skin {
        skin(self.t)
    }
    /// El diseño elegido. Con contraste alto no hay objetos: vale el plano.
    pub fn design<'d>(&self, d: &'d super::Data) -> &'d str {
        if self.t.contrast {
            "flat"
        } else {
            d.text("design")
        }
    }
    /// Una parte sensible sobre un objeto, que se realza con su propia forma.
    pub fn spot(&mut self, area: [i32; 4], name: &str, act: super::Act) -> bool {
        self.hits.push((area, name.into(), act));
        self.over == Some(area)
    }
    /// Lo mismo con otros colores: una hoja de papel tiene los suyos aunque el tema sea oscuro.
    pub fn on(&mut self, t: &Theme, f: impl FnOnce(&mut Paper)) {
        f(&mut Paper {
            b: self.b,
            t,
            w: self.w,
            h: self.h,
            dock: self.dock,
            icons: self.icons,
            hits: self.hits,
            over: self.over,
        })
    }
}
pub fn skin(t: &Theme) -> Skin {
    let own = |c: u32| craft::rgb(c & 0xff_ffff);
    Skin {
        dark: theme::ratio(t.fg, 0xff00_0000) > 6.,
        accent: own(t.accent),
        bg: own(t.bg),
        fg: own(t.fg),
    }
}
pub fn hex(c: Color) -> u32 {
    let v = |i: usize| (c[i].clamp(0., 1.) * 255. + 0.5) as u32;
    v(3) << 24 | v(0) << 16 | v(1) << 8 | v(2)
}
/// Tinta que se lee sobre este material, y otra más suave.
pub fn inks(stuff: Stuff, skin: &Skin) -> [u32; 2] {
    if stuff.dark(skin) {
        [0xfff6_f4ef, 0xffd9_d5cc]
    } else {
        [0xff22_2328, 0xff4b_4a4a]
    }
}
/// Los colores del tema puestos sobre un papel de este color.
pub fn printed(t: &Theme, paper: Color) -> Theme {
    let mut own = t.clone();
    let behind = hex(paper) | 0xff00_0000;
    own.fg = 0xff2b_2a30;
    own.bg = 0xffff_fdf6;
    own.contrast = false;
    let mut out = super::loose(&own, behind);
    out.muted = theme::mix(behind, out.fg, 0.78);
    out.edge = theme::mix(behind, out.fg, 0.5);
    out.panel = behind;
    // El acento del tema puede ser claro: se oscurece hasta que se lea como tinta.
    for i in 0..10 {
        if theme::ratio(out.accent, behind) >= 4.5 {
            break;
        }
        out.accent = theme::mix(t.accent, out.fg, i as f32 / 9.)
    }
    out.tile = theme::alpha(out.accent, 0.16);
    out
}
/// El material elegido o, si no se eligió, el que le queda mejor a este diseño.
pub fn made(d: &super::Data, usual: Stuff) -> Stuff {
    match d.text("stuff") {
        "" | "auto" => usual,
        id => Stuff::find(id),
    }
}
/// Dónde va el cuerpo de un objeto que ocupa todo el widget: abajo queda lugar para la sombra.
pub fn body([w, h]: [i32; 2]) -> [f32; 4] {
    [5., 4., w as f32 - 10., h as f32 - 11.]
}
/// Un texto grabado en el material: la tinta, y el canto de abajo que agarra la luz.
pub fn engrave(b: &Canvas, s: &str, area: [f32; 4], ink: &Ink, stuff: Stuff, skin: &Skin) {
    let edge = if stuff.dark(skin) {
        0x6600_0000
    } else {
        0x73ff_ffff
    };
    let shift = if stuff.dark(skin) { -0.8 } else { 0.8 };
    let low = Ink {
        color: edge,
        ..*ink
    };
    b.print(s, [area[0], area[1] + shift, area[2], area[3]], &low);
    b.print(s, area, ink)
}
/// Letra de imprenta con esta tinta.
pub fn ink(size: f32, color: u32) -> Ink<'static> {
    Ink {
        size,
        color,
        ..Default::default()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ink_is_readable_on_everything() {
        let mut c = crate::Config::factory();
        for mode in ["dark", "light"] {
            c.mode = mode.into();
            let t = Theme::with(&c, "", true);
            for note in crate::desk::art::office::NOTES {
                let paper = craft::rgb(note.2);
                let own = printed(&t, paper);
                let behind = hex(paper) | 0xff00_0000;
                for (what, col, least) in [
                    ("fg", own.fg, 7.),
                    ("muted", own.muted, 4.5),
                    ("accent", own.accent, 4.4),
                ] {
                    let r = theme::ratio(col, behind);
                    assert!(r >= least, "{mode} {} {what}: {r}", note.0)
                }
            }
            let skin = skin(&t);
            for stuff in [
                Stuff::Matte,
                Stuff::Steel,
                Stuff::Walnut,
                Stuff::Oak,
                Stuff::Tint,
            ] {
                // Vale el peor punto del material, no el promedio.
                for (x, y) in [(10., 10.), (80., 41.), (33., 70.), (150., 22.)] {
                    let under = hex(stuff.at([x, y], &skin)) | 0xff00_0000;
                    let r = theme::ratio(inks(stuff, &skin)[0], under);
                    assert!(r >= 3.4, "{mode} {stuff:?}: {r}")
                }
            }
        }
    }
}
