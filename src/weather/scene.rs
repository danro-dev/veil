//! El cielo en movimiento: capas guardadas que se corren despacio, y lo que cae.
use super::{
    draw::{clouds, heaven, land, Air},
    Sky,
};
use crate::{desk::craft::*, events};
use std::sync::mpsc::{channel, Receiver};

/// Medida, cielo, hora y luna: si nada de esto cambió, las capas sirven.
type Key = ([i32; 3], Sky, [i32; 2], bool);
#[derive(Default)]
struct Layers {
    back: Film,
    /// Las nubes de lejos y las de cerca, y lo que avanza cada una por segundo.
    clouds: [Film; 2],
    front: Film,
    round: Film,
    drops: Vec<Film>,
}
#[derive(Default)]
pub struct Scene {
    key: Option<Key>,
    own: Layers,
    wait: Option<(Key, Receiver<Layers>)>,
    done: Film,
    /// A quién avisar cuando un cielo nuevo está listo. Cero: se espera acá mismo.
    pub dock: isize,
}
impl Scene {
    /// Llegó un cielo que se estaba pintando.
    pub fn settle(&mut self) -> bool {
        let new = (self.wait.as_ref()).and_then(|(key, w)| Some((*key, w.try_recv().ok()?)));
        let Some((key, own)) = new else {
            return false;
        };
        (self.key, self.own, self.wait) = (Some(key), own, None);
        true
    }
    /// Compone un cuadro de `w` por `h` unidades. `time` son segundos; quieto, siempre el mismo.
    /// Nada mientras el primero se está pintando.
    pub fn frame(
        &mut self,
        [w, h]: [i32; 2],
        zoom: f32,
        r: i32,
        air: &Air,
        time: f32,
    ) -> Option<&Film> {
        let key = (
            [w, h, (zoom * 100.) as i32],
            air.sky,
            // Un paso cada veinte minutos: no se nota y no se rehace a cada rato.
            [(air.day * 40.) as i32, (air.phase * 30.) as i32],
            air.south,
        );
        if self.key != Some(key) && self.wait.as_ref().is_none_or(|w| w.0 != key) {
            let air = *air;
            if self.dock == 0 {
                self.own = Layers::new([w, h], zoom, r, &air);
                self.key = Some(key)
            } else {
                let (send, wait) = channel();
                let dock = self.dock;
                std::thread::spawn(move || {
                    let _ = send.send(Layers::new([w, h], zoom, r, &air));
                    events::ready(dock)
                });
                self.wait = Some((key, wait))
            }
        }
        // Mientras llega el nuevo sigue el anterior, si es de la misma medida.
        if self.key.is_none_or(|k| k.0 != key.0) {
            return None;
        }
        let own = &self.own;
        let done = &mut self.done;
        (done.w, done.h) = (own.back.w, own.back.h);
        done.data.clone_from(&own.back.data);
        for (film, speed) in own.clouds.iter().zip([1.6, 3.4]) {
            if film.w > 0 {
                let x = (time * speed * zoom) as i32 % film.w;
                done.lay(film, x, 0, 1.);
                done.lay(film, x - film.w, 0, 1.)
            }
        }
        done.lay(&own.front, 0, 0, 1.);
        fall(done, &own.drops, air.sky, zoom, time);
        if air.sky == Sky::Storm {
            // Un resplandor suave cada tanto, nunca un parpadeo.
            let t = time.rem_euclid(11.) - 7.;
            let k = (1. - (t / 0.5 - 1.).abs()).max(0.) * 0.2;
            if k > 0. {
                let v = (k * 255.) as u16;
                for p in done.data.as_chunks_mut::<4>().0 {
                    for c in &mut p[..3] {
                        *c = (u16::from(*c) + (255 - u16::from(*c)) * v / 255) as u8
                    }
                }
            }
        }
        done.mask(&own.round);
        Some(done)
    }
}
impl Layers {
    fn new(size: [i32; 2], zoom: f32, r: i32, air: &Air) -> Self {
        let wide = size.map(|v| v as f32);
        let paint = |f: &dyn Fn(&mut Slab)| {
            let mut s = Slab::new(size, zoom);
            f(&mut s);
            s.film()
        };
        let clouds = [false, true].map(|near| {
            if air.sky == Sky::Clear {
                return Film::default();
            }
            paint(&|s| clouds(s, wide, air, near))
        });
        let all = Form::Box([0., 0., wide[0], wide[1]], r as f32);
        let drops = match air.sky {
            Sky::Drizzle | Sky::Rain | Sky::Storm => [(9., 0.34), (14., 0.5)]
                .map(|(long, a): (f32, f32)| {
                    let mut s = Slab::new([5, 17], zoom);
                    let form = Form::Line([3.2, 1.5], [1.4, long + 1.], 1.);
                    let c = rgb(0xdcecff);
                    s.fill(form, |p, _| thin(c, a * part(0., long, p[1])));
                    s.film()
                })
                .into(),
            Sky::Snow => [(1.1, 0.6), (1.7, 0.8), (2.5, 0.95)]
                .map(|(r, a): (f32, f32)| {
                    let mut s = Slab::new([8, 8], zoom);
                    s.shadow(Form::Disc([4., 4.], r), [0., 0.], 1.1, thin(WHITE, a));
                    s.film()
                })
                .into(),
            _ => vec![],
        };
        Self {
            back: paint(&|s| heaven(s, wide, air)),
            clouds,
            front: paint(&|s| {
                land(s, wide, air);
                dusk(s, wide, air)
            }),
            round: paint(&|s| s.flat(all, WHITE)),
            drops,
        }
    }
}
/// Una sombra a la izquierda y al pie, donde van las letras blancas. Con nieve hace falta más.
fn dusk(s: &mut Slab, [w, h]: [f32; 2], air: &Air) {
    let (low, side) = match air.sky {
        _ if air.night() => (0.2, 0.05),
        Sky::Snow => (0.6, 0.38),
        Sky::Clear => (0.42, 0.12),
        _ => (0.46, 0.34),
    };
    s.fill(Form::Box([0., 0., w, h], 0.), |p, _| {
        let foot = part(h * 0.45, h * 0.82, p[1]) * low;
        let left = (1. - part(w * 0.1, w * 0.72, p[0])) * side;
        thin(rgb(0x0b1b30), 1. - (1. - foot) * (1. - left))
    })
}
fn fall(on: &mut Film, drops: &[Film], sky: Sky, zoom: f32, time: f32) {
    let (w, h) = (on.w as f32, on.h as f32);
    let room = w * h / (zoom * zoom * 88_000.);
    let many = match sky {
        Sky::Drizzle => 45.,
        Sky::Rain => 110.,
        Sky::Storm => 150.,
        Sky::Snow => 90.,
        _ => return,
    };
    let snow = sky == Sky::Snow;
    for i in 0..(many * room) as i32 {
        let kind = i as usize % drops.len();
        let near = 0.7 + kind as f32 * 0.35;
        let speed = near * zoom * if snow { 22. } else { 430. };
        let tall = h + 40. * zoom;
        let y = (hash(i, 3) * tall + time * speed).rem_euclid(tall) - 20. * zoom;
        let x = hash(i, 5) * (w + 60. * zoom);
        // La lluvia cae inclinada; la nieve se hamaca.
        let x = if snow {
            x + (time * (0.5 + hash(i, 8) * 0.6) + i as f32).sin() * 9. * zoom
        } else {
            x - y * 0.12
        };
        on.lay(&drops[kind], x as i32, y as i32, 1.)
    }
}
