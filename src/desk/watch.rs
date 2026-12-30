//! Relojes que son un objeto: de agujas, de fichas que caen, de cristal líquido y de válvulas.
use super::{
    art::{time as art, *},
    craft::*,
    kept::*,
    *,
};
use crate::draw::Ink;
use std::time::Instant;

/// Lo que tarda en caer una ficha, y cuánto después sale la de al lado.
const FALL: f32 = 0.42;
const NEXT: f32 = 0.09;

/// La hora ya decidida: la de acá o la de otro lugar.
pub struct Time {
    pub h: u16,
    pub m: u16,
    pub s: Option<u16>,
    /// Con 12 horas, si es AM o PM.
    pub half: Option<&'static str>,
    /// Otra ciudad.
    pub place: Option<String>,
    pub date: bool,
}
impl Time {
    fn digits(&self) -> [u16; 4] {
        let h = if self.half.is_some() {
            (self.h + 11) % 12 + 1
        } else {
            self.h
        };
        [h / 10, h % 10, self.m / 10, self.m % 10]
    }
    fn pair(&self, i: usize) -> String {
        let d = self.digits();
        match i {
            2 => format!("{:02}", self.s.unwrap_or(0)),
            i => format!("{}{}", d[i * 2], d[i * 2 + 1]),
        }
    }
    /// Lo que va abajo o al costado, en una línea.
    fn below(&self, now: &SYSTEMTIME, long: bool) -> String {
        match &self.place {
            Some(name) => name.clone(),
            None if !self.date => String::new(),
            None if long => long_date(now),
            None => short_date(now),
        }
    }
}
#[derive(Default)]
pub struct Watch {
    body: Kept,
    words: Stamp,
    lit: Stamp,
    /// El resplandor de las cifras, y de cuáles es.
    halo: (u64, Film),
    cards: [[Stamp; 2]; 3],
    /// Lo que mostraba cada ficha antes de la que está cayendo.
    shown: [String; 3],
    old: [String; 3],
    turned: Option<Instant>,
}
impl Watch {
    pub fn settle(&mut self) -> bool {
        self.body.settle()
    }
    /// Una ficha está cayendo.
    pub fn falling(&self) -> bool {
        self.turned.is_some()
    }
    pub fn paint(&mut self, p: &mut Paper, d: &Data, design: &str, t: &Time) {
        match design {
            "flap" => self.flap(p, d, t),
            "lcd" => self.lcd(p, d, t),
            "nixie" => self.nixie(p, d, t),
            _ => self.dial(p, d, t),
        }
    }
    fn dial(&mut self, p: &mut Paper, d: &Data, t: &Time) {
        let (skin, stuff) = (p.skin(), made(d, Stuff::Steel));
        let (small, large) = (d.cells[0] == 1, d.cells[0] == 4);
        let dark = match d.text("face") {
            "light" => false,
            "dark" => true,
            _ => skin.dark,
        };
        let h = p.h as f32;
        let r = [35., 82.][usize::from(large)];
        let (r, c) = if small {
            (39.5, [p.w as f32 / 2., h / 2. - 2.])
        } else {
            (r, [r + [11., 17.][usize::from(large)], h / 2. - 2.5])
        };
        let ready = self
            .body
            .ready(p, ("dial", dark, stuff, skin, small), move |b| {
                let front = b.film(|s| {
                    if !small {
                        case(s, body(b.size), if large { 24. } else { 18. }, stuff, &skin)
                    }
                    art::dial(s, c, r, dark, skin.accent, true)
                });
                vec![front, b.film(|s| dome(s, c, r * 0.9, 0.17))]
            });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        if !small {
            let left = c[0] + r + if large { 14. } else { 8. };
            let room = [left, 4., p.w as f32 - left - 12., h - 11.];
            let day = (d.now.wDay, d.now.wMonth, d.now.wDayOfWeek);
            let time = format!("{}:{}", t.pair(0), t.pair(1));
            let key = (&t.place, t.date, day, stuff, skin, large);
            // Con la fecha a la vista la hora ya la dicen las agujas: no hace falta repetirla.
            let own = (t.place.is_some() || !t.date).then_some(&time);
            let words = self
                .words
                .get(p, (key, own), |b| aside(b, room, d, t, own, stuff, &skin));
            p.put(words)
        }
        let minute = f32::from(t.m) / 60.;
        let hour = (f32::from(t.h % 12) + minute) / 12.;
        let second = t.s.map(|s| {
            let part = if d.on("sweep") && d.moves() {
                f32::from(d.now.wMilliseconds) / 1000.
            } else {
                0.
            };
            (f32::from(s) + part) / 60.
        });
        let side = (r * 2.3) as i32;
        let mut s = p.slab([side, side]);
        let mid = [side as f32 / 2.; 2];
        let red = rgb(0xe8432f);
        art::hands(&mut s, mid, r, [hour, minute], second, dark, red);
        p.put_at(&s.film(), [c[0] - mid[0], c[1] - mid[1]], 1.);
        p.put(&self.body.films[1])
    }
    fn flap(&mut self, p: &mut Paper, d: &Data, t: &Time) {
        let (skin, stuff) = (p.skin(), made(d, Stuff::Matte));
        let (small, large) = (d.cells[0] == 1, d.cells[0] == 4);
        let seconds = t.s.is_some() && !small;
        let places: Vec<[i32; 4]> = match (small, large, seconds) {
            (true, ..) => vec![[13, 11, 62, 31], [13, 44, 62, 31]],
            (_, false, false) => vec![[18, 16, 73, 48], [97, 16, 73, 48]],
            (_, false, true) => vec![[17, 18, 48, 44], [70, 18, 48, 44], [123, 18, 48, 44]],
            (_, true, false) => vec![[24, 22, 166, 112], [198, 22, 166, 112]],
            (_, true, true) => vec![[23, 26, 110, 100], [139, 26, 110, 100], [255, 26, 110, 100]],
        };
        let card = rgb(if skin.dark { 0x2b2d33 } else { 0x202227 });
        let size = [places[0][2], places[0][3]];
        let holes = places.clone();
        let key = ("flap", stuff, skin, small, large, seconds);
        let ready = self.body.ready(p, key, move |b| {
            let first = holes[0];
            let last = holes[holes.len() - 1];
            let pad = if large { 8 } else { 5 };
            let hole = [
                first[0] - pad,
                first[1] - pad + 1,
                last[0] + last[2] - first[0] + 2 * pad,
                last[1] + last[3] - first[1] + 2 * pad - 2,
            ]
            .map(|v| v as f32);
            let one = [0., 0., size[0] as f32, size[1] as f32];
            vec![
                b.film(|s| {
                    case(s, body(b.size), if large { 22. } else { 14. }, stuff, &skin);
                    well(s, Form::Box(hole, 8.), rgb(0x0b0c0e))
                }),
                b.part(size, |s| art::flap(s, one, card)),
                b.part(size, |s| art::hinge(s, one)),
            ]
        });
        if !ready {
            return;
        }
        let films = &self.body.films;
        p.put(&films[0]);
        let now: Vec<String> = (0..places.len()).map(|i| t.pair(i)).collect();
        let fresh = (0..places.len()).any(|i| self.shown[i] != now[i]);
        if fresh {
            // La primera vez aparecen puestas.
            let first = self.shown[0].is_empty() || p.dock == 0;
            self.old = std::mem::take(&mut self.shown);
            for (i, v) in now.iter().enumerate() {
                self.shown[i].clone_from(v)
            }
            self.turned = (!first && d.moves()).then(Instant::now)
        }
        let since = self.turned.map(|t| t.elapsed().as_secs_f32());
        let end = FALL + NEXT * places.len() as f32;
        if since.is_some_and(|s| s > end) {
            self.turned = None
        }
        let face = |b: &Canvas, text: &str| {
            b.lay(&films[1].data, films[1].size(), [0., 0.], 1.);
            let ink = Ink {
                face: "Bahnschrift",
                size: size[1] as f32 * 0.86,
                bold: true,
                color: 0xffee_ebe2,
                ..Default::default()
            };
            b.print(text, [2., 0., size[0] as f32 - 4., size[1] as f32], &ink);
            b.lay(&films[2].data, films[2].size(), [0., 0.], 1.)
        };
        for (i, [x, y, _, _]) in places.iter().enumerate() {
            let at = [*x as f32, *y as f32];
            let [new, old] = &mut self.cards[i];
            let new = new.part(p, size, (&self.shown[i], skin), |b| face(b, &self.shown[i]));
            let falls = self.old[i] != self.shown[i] && !self.old[i].is_empty();
            let k = since.map_or(1., |s| ((s - NEXT * i as f32) / FALL).clamp(0., 1.));
            if !falls || k >= 1. {
                p.put_at(new, at, 1.);
                continue;
            }
            let old = old.part(p, size, (&self.old[i], skin), |b| face(b, &self.old[i]));
            fall(p, [old, new], at, k * k)
        }
        let below = t.below(&d.now, true);
        if large && !below.is_empty() {
            let area = [24., p.h as f32 - 48., p.w as f32 - 48., 32.];
            let ink = ink(16., inks(stuff, &skin)[0]);
            engrave(p.b, &below, area, &ink, stuff, &skin)
        }
    }
    fn lcd(&mut self, p: &mut Paper, d: &Data, t: &Time) {
        let (skin, stuff) = (p.skin(), made(d, Stuff::Tint));
        let (small, large) = (d.cells[0] == 1, d.cells[0] == 4);
        let dark = match d.text("face") {
            "light" => false,
            "dark" => true,
            _ => skin.dark,
        };
        let [bx, by, bw, bh] = body([p.w, p.h]);
        let edge = if large { 15. } else { 8.5 };
        let glass = [bx + edge, by + edge, bw - 2. * edge, bh - 2. * edge];
        let (lamp, tint) = if dark {
            (rgb(0x0d1b1d), mix(rgb(0x86f2dc), skin.accent, 0.25))
        } else {
            (rgb(0xb7c6a2), rgb(0x1c281f))
        };
        let ready = self.body.ready(p, ("lcd", stuff, skin, dark), move |b| {
            vec![b.film(|s| {
                case(s, body(b.size), if large { 24. } else { 16. }, stuff, &skin);
                art::lcd(s, glass, if large { 12. } else { 7. }, lamp)
            })]
        });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        let [gx, gy, gw, gh] = glass;
        let below = if small {
            String::new()
        } else {
            t.below(&d.now, large)
        };
        let line = if below.is_empty() && t.half.is_none() || small {
            0.
        } else {
            [15., 30.][usize::from(large)]
        };
        let seconds = t.s.filter(|_| !small);
        // El ancho manda: cuatro cifras, los dos puntos y, si están, los segundos más chicos.
        let tall =
            (gh - line - [14., 30.][usize::from(large)]).min(gw * if small { 0.36 } else { 0.42 });
        let wide = tall * 0.56;
        let step = wide * 1.24;
        let extra = if seconds.is_some() { wide * 1.5 } else { 0. };
        let long = step * 4. - (step - wide) + wide * 0.5 + extra;
        let k = ((gw - 14.) / long).min(1.);
        let (tall, wide, step) = (tall * k, wide * k, step * k);
        let left = gx + (gw - long * k) / 2.;
        let top = gy + (gh - line - tall) / 2. + 1.;
        let digits = t.digits();
        let ghost = if dark { 0.05 } else { 0.06 };
        // Los dos puntos laten con los segundos, si se eligió verlos.
        let blink = seconds.is_none_or(|s| s % 2 == 0);
        let key = (digits, seconds, skin, dark, stuff);
        let film = self.lit.drawn(p, key, |s| {
            for (i, n) in digits.into_iter().enumerate() {
                let x = left + step * i as f32 + if i > 1 { wide * 0.5 } else { 0. };
                // El cero de las decenas no se enciende.
                let n = if i == 0 && n == 0 { 99 } else { n.into() };
                art::segments(s, [x, top, wide, tall], n, tint, ghost)
            }
            let x = left + step * 2. - wide * 0.02;
            for y in [0.3, 0.7] {
                let r = wide * 0.1;
                let dot = Form::Box([x, top + tall * y - r, r * 2., r * 2.], r * 0.3);
                s.flat(dot, thin(tint, if blink { 0.92 } else { ghost }))
            }
            if let Some(n) = seconds {
                let small = [wide * 0.56, tall * 0.56];
                let x = left + step * 4. + wide * 0.42;
                for (i, n) in [n / 10, n % 10].into_iter().enumerate() {
                    let x = x + small[0] * 1.26 * i as f32;
                    let area = [x, top + tall - small[1], small[0], small[1]];
                    art::segments(s, area, n.into(), tint, ghost)
                }
            }
        });
        p.put(film);
        if line > 0. {
            let ink = Ink {
                face: "Consolas",
                size: if large { 17. } else { 11. },
                bold: true,
                color: hex(tint) | 0xff00_0000,
                side: 0.,
                ..Default::default()
            };
            let y = gy + gh - line - if large { 6. } else { 1.5 };
            let area = [gx + 10., y, gw - 20., line];
            let half = t.half.unwrap_or("");
            p.b.print(&below, [area[0], y, area[2] - 24., line], &ink);
            p.b.print(half, area, &Ink { side: 1., ..ink })
        }
    }
    fn nixie(&mut self, p: &mut Paper, d: &Data, t: &Time) {
        let (skin, stuff) = (p.skin(), made(d, Stuff::Walnut));
        let (small, large) = (d.cells[0] == 1, d.cells[0] == 4);
        let (w, h) = (p.w as f32, p.h as f32);
        let ([wide, tall], step, foot) = match (small, large) {
            (true, _) => ([17., 46.], 19., 22.),
            (_, true) => ([66., 128.], 80., 44.),
            _ => ([33., 58.], 40., 24.),
        };
        // Un poco más de aire entre las horas y los minutos.
        let gap = step * 0.24;
        let left = (w - step * 4. - gap + (step - wide)) / 2.;
        let top = h - 7. - foot - tall * 0.9;
        let tubes: [[f32; 4]; 4] = std::array::from_fn(|i| {
            let x = left + step * i as f32 + if i > 1 { gap } else { 0. };
            [x, top, wide, tall]
        });
        let ready = self.body.ready(p, ("nixie", stuff, skin), move |b| {
            let back = b.film(|s| {
                let base = [6., h - 7. - foot, w - 12., foot];
                case(s, base, (foot * 0.22).min(9.), stuff, &skin);
                for t in tubes {
                    let form = Form::Box([t[0] - 2., h - 7. - foot + 1., t[2] + 4., 5.], 2.5);
                    s.shadow(form, [0., 1.], 3., thin(BLACK, 0.55));
                    art::tube(s, t)
                }
            });
            let front = b.film(|s| {
                for t in tubes {
                    art::glint(s, t)
                }
            });
            vec![back, front]
        });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        let digits = t.digits();
        let ink = Ink {
            face: "Segoe UI Light",
            size: tall * 0.62,
            color: 0xffff_d9a8,
            ..Default::default()
        };
        self.lit.get(p, digits, |b| {
            for (n, [x, y, w, h]) in digits.into_iter().zip(tubes) {
                // Dos trazos corridos engrosan el filamento sin cambiar de letra.
                for dx in [-0.35, 0.35] {
                    b.print(&n.to_string(), [x + dx, y + h * 0.1, w, h * 0.68], &ink)
                }
            }
        });
        let lit = &self.lit.film;
        if self.halo.0 != self.lit.key {
            let far = (tall * 0.1 * p.b.zoom()) as i32;
            let mut halo = lit.haze(far.max(3), rgb(0xff6a1a));
            halo.lay(&lit.haze((far / 3).max(1), rgb(0xff8a30)), 0, 0, 1.);
            self.halo = (self.lit.key, halo)
        }
        p.put(&self.halo.1);
        p.put(lit);
        p.put(&self.body.films[1]);
        let below = t.below(&d.now, true);
        if large && !below.is_empty() {
            let area = [24., h - 7. - foot, w - 48., foot];
            let ink = super::kept::ink(16., inks(stuff, &skin)[0]);
            engrave(p.b, &below, area, &ink, stuff, &skin)
        }
    }
}
/// Lo que va al lado del cuadrante: el día grande con su mes o, si no, la hora con cifras.
fn aside(
    b: &Canvas,
    [x, y, w, h]: [f32; 4],
    d: &Data,
    t: &Time,
    time: Option<&String>,
    stuff: Stuff,
    skin: &Skin,
) {
    let [strong, soft] = inks(stuff, skin);
    let large = h > 100.;
    let k = if large { 2.05 } else { 1. };
    let line = |s: &str, y: f32, h: f32, size: f32, color: u32, bold: bool| {
        let ink = Ink {
            bold,
            ..ink(size, color)
        };
        engrave(b, s, [x, y, w, h], &ink, stuff, skin)
    };
    let mid = y + h / 2.;
    let Some(time) = time else {
        let day = clock::DAYS[usize::from(d.now.wDayOfWeek) % 7];
        let month = crate::system::MONTHS[usize::from(d.now.wMonth).clamp(1, 12) - 1];
        line(tr!(day), mid - 30. * k, 16. * k, 11.5 * k, soft, false);
        let number = d.now.wDay.to_string();
        line(&number, mid - 15. * k, 30. * k, 31. * k, strong, true);
        return line(tr!(month), mid + 14. * k, 16. * k, 11.5 * k, soft, false);
    };
    let below = t.place.clone().unwrap_or_default();
    let up = if below.is_empty() { 0. } else { 9. * k };
    line(time, mid - 13. * k - up, 26. * k, 23. * k, strong, true);
    line(&below, mid + 5. * k, 18. * k, 12. * k, soft, false)
}
/// Una ficha a medio caer. Arriba ya se ve la nueva; abajo, todavía la vieja.
fn fall(p: &Paper, [old, new]: [&Film; 2], at: [f32; 2], k: f32) {
    let half = new.h / 2;
    let mid = at[1] + half as f32 / p.b.zoom();
    p.put_at(&new.band(0, half), at, 1.);
    p.put_at(&old.band(half, old.h), [at[0], mid], 1.);
    if k < 0.5 {
        let tall = ((half as f32) * (1. - k * 2.)).round() as i32;
        if tall > 0 {
            let mut leaf = old.band(0, half).squash(tall);
            leaf.shade(k * 0.7);
            p.put_at(&leaf, [at[0], mid - tall as f32 / p.b.zoom()], 1.)
        }
    } else {
        let tall = ((new.h - half) as f32 * (k * 2. - 1.)).round() as i32;
        if tall > 0 {
            let mut leaf = new.band(half, new.h).squash(tall);
            leaf.shade((1. - k) * 0.7);
            p.put_at(&leaf, [at[0], mid], 1.)
        }
    }
}
