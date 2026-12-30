//! Miniaturas de la galería: cada widget dibujado de verdad, en otro hilo y una sola vez.
use super::{craft::Film, grid::Grid, live::Face, *};
use crate::events;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::mpsc::{channel, Receiver},
};

/// La vista previa de las opciones de un widget puesto se guarda con este nombre.
pub const OWN: &str = "?";
type Made = (String, u64, Film);
#[derive(Default)]
pub struct Thumbs {
    /// A quién avisar cuando hay una nueva. Cero: se dibujan en el momento.
    pub dock: isize,
    /// Lo que hoy se sabe del clima, la agenda y lo demás, para la vista previa de uno propio.
    pub out: Option<Outside>,
    films: HashMap<String, (u64, Film)>,
    asked: HashMap<String, u64>,
    wait: Vec<Receiver<Made>>,
}
/// Un pedido: qué widget, en qué lugar y si se le pone contenido de muestra.
struct Order {
    name: String,
    key: u64,
    spot: Spot,
    room: [i32; 2],
    dress: bool,
}
fn looks(c: &Config, t: &Theme, zoom: f32) -> u64 {
    let mut h = DefaultHasher::new();
    (
        t.contrast, t.glass, t.bg, t.panel, t.fg, t.accent, t.tile, t.muted,
    )
        .hash(&mut h);
    (t.radius, t.inner, &t.font, t.rim, t.glow).hash(&mut h);
    ((zoom * 100.) as i32, crate::lang::spanish(), c.clock12).hash(&mut h);
    h.finish()
}
/// Uno recién agregado, con algo adentro para que se entienda qué es.
pub fn sampled(kind: &str) -> Spot {
    let mut spot = Spot {
        id: "muestra".into(),
        ..offered(kind)
    };
    if kind == "links" {
        let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into());
        let list = ["explorer.exe", "notepad.exe", "regedit.exe"];
        let list = list.map(|n| Value::from(format!("{windows}\\{n}")));
        spot.options
            .insert("links".into(), Value::Array(list.into()));
    }
    spot
}
impl Order {
    fn draw(&self, c: &Config, t: &Theme, zoom: f32, out: &Outside) -> Film {
        let [w, h] = Grid::size(self.spot.cells());
        let [rw, rh] = self.room.map(|v| v as f32);
        let fit = (rw / w as f32).min(rh / h as f32).min(1.);
        let Some(mut face) = Face::new(self.spot.clone(), fit * zoom) else {
            return Film::default();
        };
        face.portrait(c, t, out, self.dress);
        Film {
            w: face.canvas.w,
            h: face.canvas.h,
            data: face.canvas.kept(),
        }
    }
}
impl Thumbs {
    /// Pide las que falten de estos tipos, cada una para un recuadro de este tamaño.
    pub fn shelf(&mut self, kinds: &[&str], room: [i32; 2], c: &Config, t: &Theme, zoom: f32) {
        let key = looks(c, t, zoom);
        let orders = (kinds.iter())
            // Una escena necesita su navegador: queda con su signo.
            .filter(|id| **id != "scene" && self.asked.get(**id) != Some(&key))
            .map(|id| Order {
                name: (*id).into(),
                key,
                spot: sampled(id),
                room,
                dress: true,
            })
            .collect();
        self.send(orders, c, t, zoom, Outside::sample())
    }
    /// La vista previa de uno puesto, con sus opciones de ahora.
    pub fn own(&mut self, spot: &Spot, room: [i32; 2], c: &Config, t: &Theme, zoom: f32) {
        let mut h = DefaultHasher::new();
        (
            looks(c, t, zoom),
            &spot.id,
            &spot.size,
            format!("{:?}", spot.options),
        )
            .hash(&mut h);
        let key = h.finish();
        if spot.kind == "scene" || self.asked.get(OWN) == Some(&key) {
            return;
        }
        let order = Order {
            name: OWN.into(),
            key,
            spot: spot.clone(),
            room,
            dress: false,
        };
        let sample = Outside::sample();
        // Lo de verdad si ya se sabe, y si no de muestra: es para ver cómo queda.
        let out = self
            .out
            .as_ref()
            .map_or_else(Outside::sample, |own| Outside {
                weather: own.weather.clone().or(sample.weather),
                stale: own.stale,
                agenda: if own.agenda.is_empty() {
                    sample.agenda
                } else {
                    own.agenda.clone()
                },
                volume: own.volume.or(sample.volume),
                bin: own.bin.or(sample.bin),
            });
        self.send(vec![order], c, t, zoom, out)
    }
    fn send(&mut self, orders: Vec<Order>, c: &Config, t: &Theme, zoom: f32, out: Outside) {
        if orders.is_empty() {
            return;
        }
        for o in &orders {
            self.asked.insert(o.name.clone(), o.key);
        }
        if self.dock == 0 {
            for o in orders {
                let film = o.draw(c, t, zoom, &out);
                self.films.insert(o.name, (o.key, film));
            }
            return;
        }
        let (send, wait) = channel();
        let (c, t, dock) = (c.clone(), t.clone(), self.dock);
        std::thread::spawn(move || {
            for o in orders {
                let film = o.draw(&c, &t, zoom, &out);
                if send.send((o.name, o.key, film)).is_err() {
                    return;
                }
                events::ready(dock)
            }
        });
        self.wait.push(wait)
    }
    /// Llegó alguna. Las que se pidieron con otros colores ya no sirven.
    pub fn settle(&mut self) -> bool {
        let mut new = false;
        let (films, asked) = (&mut self.films, &self.asked);
        self.wait.retain(|w| loop {
            match w.try_recv() {
                Ok((name, key, film)) => {
                    if asked.get(&name) == Some(&key) {
                        films.insert(name, (key, film));
                        new = true
                    }
                }
                Err(e) => break e == std::sync::mpsc::TryRecvError::Empty,
            }
        });
        new
    }
    pub fn get(&self, name: &str) -> Option<&Film> {
        self.films.get(name).map(|f| &f.1).filter(|f| f.w > 1)
    }
    /// Al cerrar el panel no hace falta guardarlas.
    pub fn clear(&mut self) {
        self.films.clear();
        self.asked.clear();
        self.wait.clear()
    }
}
