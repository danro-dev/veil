//! La música como objeto: un tocadiscos, un casete en su reproductor y una tapa grande.
use super::{
    art::{sound as art, *},
    craft::*,
    kept::*,
    *,
};
use crate::{
    draw::Ink,
    media::{Cover, Order, Session},
    theme,
};
use std::{sync::Arc, time::Instant};

/// Vueltas por segundo de un disco de 33.
const SPEED: f32 = 33.333 / 60.;
/// Lo que tarda el brazo en llegar al disco.
const REACH: f32 = 0.9;

#[derive(Default)]
pub struct Deck {
    body: Kept,
    words: Stamp,
    arm: Stamp,
    /// Cuánto giró, y desde cuándo se cuenta.
    spin: f32,
    last: Option<Instant>,
    playing: bool,
    /// Cuándo empezó a moverse el brazo.
    moved: Option<Instant>,
}
/// Un botón: dónde, su signo, su nombre y qué pide.
type Press = ([i32; 4], &'static str, &'static str, Order);

pub fn time(v: f64) -> String {
    format!("{}:{:02}", v as u64 / 60, v as u64 % 60)
}
/// Los botones que esta canción admite, cada uno en su lugar.
fn presses(s: Option<&Session>, places: &[Option<[i32; 4]>; 3]) -> Vec<Press> {
    let Some(s) = s else { return vec![] };
    let id = || s.id.clone();
    let (can, icon, name) = if s.playing {
        (s.can.pause, "\u{e769}", tr!("Pausar"))
    } else {
        (s.can.play, "\u{e768}", tr!("Reproducir"))
    };
    let all = [
        (
            s.can.previous,
            "\u{e892}",
            tr!("Anterior"),
            Order::Previous(id()),
        ),
        (can, icon, name, Order::Toggle(id())),
        (s.can.next, "\u{e893}", tr!("Siguiente"), Order::Next(id())),
    ];
    let placed = all.into_iter().zip(places);
    placed
        .filter_map(|((on, icon, name, order), at)| Some((((*at)?), icon, name, order, on)))
        .filter(|v| v.4)
        .map(|(at, icon, name, order, _)| (at, icon, name, order))
        .collect()
}
/// La tapa como la leen las figuras.
fn art_of(c: &Option<Arc<Cover>>) -> art::Art<'_> {
    let c = c.as_ref()?;
    (c.pixels.len() >= 256 * 256 * 4).then_some((&c.pixels[..], 256))
}
impl Deck {
    pub fn settle(&mut self) -> bool {
        self.body.settle()
    }
    /// El brazo va o vuelve.
    pub fn moving(&self) -> bool {
        self.moved.is_some()
    }
    /// Cuánto bajó el brazo, de 0 a 1, y cuánto giró el disco. Sin animaciones, llega de una.
    fn turn(&mut self, d: &Data, playing: bool) -> f32 {
        let now = Instant::now();
        let gap = self.last.replace(now).map(|t| now - t);
        let gap = gap.map_or(0., |g| g.as_secs_f32());
        // Tras un rato tapado no se recupera lo que no se vio.
        if playing && d.moves() && gap < 1. {
            self.spin = (self.spin + gap * SPEED).fract()
        }
        if self.playing != playing {
            self.playing = playing;
            self.moved = d.moves().then_some(now)
        }
        let k = self.moved.map_or(1., |t| t.elapsed().as_secs_f32() / REACH);
        if k >= 1. {
            self.moved = None
        }
        let k = k.min(1.);
        if playing {
            k
        } else {
            1. - k
        }
    }
    pub fn paint(&mut self, p: &mut Paper, d: &Data, design: &str) {
        let song = d.song;
        let down = self.turn(d, song.is_some_and(|s| s.playing));
        let part = song.filter(|s| s.length > 0.).map_or(0., |s| {
            (s.at(Instant::now()) / s.length).clamp(0., 1.) as f32
        });
        match design {
            "tape" => self.tape(p, d, song, part),
            "cover" => self.cover(p, d, song, part),
            _ => self.vinyl(p, d, song, part, down),
        }
    }
    fn vinyl(&mut self, p: &mut Paper, d: &Data, song: Option<&Session>, part: f32, down: f32) {
        let (skin, stuff) = (p.skin(), made(d, Stuff::Walnut));
        let art = song.and_then(|s| s.cover.clone());
        let tint = tint(song, &skin);
        let square = d.cells == [2, 2];
        let (c, r): (At, f32) = if square {
            ([75., 73.], 60.)
        } else {
            ([45., 41.5], 33.)
        };
        let base = [c[0] + r * 1.36, c[1] - r * 0.74];
        let (screen, places): (_, [Option<[i32; 4]>; 3]) = match d.cells {
            [2, 2] => (
                Some([14, 141, 94, 34]),
                [Some([115, 141, 28, 34]), None, Some([147, 141, 28, 34])],
            ),
            [4, 1] => (
                Some([110, 14, 176, 57]),
                [Some([298, 25, 36, 36]), None, Some([340, 25, 36, 36])],
            ),
            _ => (
                None,
                [Some([106, 45, 34, 32]), None, Some([143, 45, 34, 32])],
            ),
        };
        let places = [places[0], Some(disc(c, r)), places[2]];
        let keys = presses(song, &places);
        let caps: Vec<[i32; 4]> = [places[0], places[2]].into_iter().flatten().collect();
        let ready = self
            .body
            .ready(p, ("vinyl", stuff, skin, d.cells), move |b| {
                vec![b.film(|s| {
                    case(s, body(b.size), 14., stuff, &skin);
                    art::record(s, c, r, &skin);
                    if let Some(a) = screen {
                        art::screen(s, a.map(|v| v as f32), 6.)
                    }
                    for a in caps {
                        key(s, inset(a, 2.), 7., rgb(0xd8d2c6), false)
                    }
                })]
            });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        let side = (r * 0.8) as i32;
        let mut s = p.slab([side, side]);
        let mid = [side as f32 / 2.; 2];
        art::label(&mut s, mid, r * 0.36, self.spin, art_of(&art), tint);
        p.put_at(&s.film(), [c[0] - mid[0], c[1] - mid[1]], 1.);
        // El brazo avanza con la canción: se redibuja cuando se nota.
        let turn = art::arm_turn(down, part);
        let lift = (down * std::f32::consts::PI).sin().max(0.) * 0.8 + (1. - down) * 0.15;
        let key = ((turn * 1500.) as i32, (lift * 24.) as i32, d.cells);
        p.put(
            self.arm
                .drawn(p, key, |s| art::arm(s, base, r * 1.5, turn, lift)),
        );
        match screen {
            Some(a) => self.shown(p, song, a, part),
            None => {
                let room = [101., 9., 78., 32.];
                self.engraved(p, song, room, stuff, &skin)
            }
        }
        caps_on(p, keys, true)
    }
    fn tape(&mut self, p: &mut Paper, d: &Data, song: Option<&Session>, part: f32) {
        let (skin, stuff) = (p.skin(), made(d, Stuff::Matte));
        let tint = tint(song, &skin);
        let (tape, screen, places): ([f32; 4], _, [Option<[i32; 4]>; 3]) = match d.cells {
            [2, 2] => (
                [15., 13., 158., 104.],
                None,
                [14, 68, 122].map(|x| Some([x, 129, 52, 42])),
            ),
            [4, 1] => (
                [12., 9., 112., 68.],
                Some([136, 14, 134, 57]),
                [280, 313, 346].map(|x| Some([x, 21, 32, 42])),
            ),
            _ => (
                [12., 9., 112., 68.],
                None,
                [None, Some([131, 9, 46, 33]), Some([131, 44, 46, 33])],
            ),
        };
        let keys = presses(song, &places);
        let caps: Vec<[i32; 4]> = places.into_iter().flatten().collect();
        let light = skin.dark;
        let ready = self.body.ready(
            p,
            ("tape", stuff, skin, d.cells, tint.map(f32::to_bits)),
            move |b| {
                vec![b.film(|s| {
                    case(s, body(b.size), 14., stuff, &skin);
                    let [x, y, w, h] = tape;
                    well(
                        s,
                        Form::Box([x - 3., y - 3., w + 6., h + 6.], 8.),
                        rgb(0x17181c),
                    );
                    art::tape(s, tape, tint, &skin);
                    for a in caps {
                        let cap = rgb(if light { 0x4a4d55 } else { 0xf4f1ea });
                        key(s, inset(a, 2.), 5., cap, false)
                    }
                })]
            },
        );
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        // Dónde quedaron las ruedas: la misma cuenta que hace la figura.
        let [x, y, w, h] = tape;
        let k = w / 160.;
        let (ly, lh) = (y + 8. * k, h * 0.62);
        let win = [x + w * 0.24, ly + lh * 0.45, w * 0.52, h * 0.235];
        let size = [win[2] as i32 + 2, win[3] as i32 + 2];
        let mut s = p.slab(size);
        let room = [0.5, 0.5, win[2], win[3]];
        let mid = room[1] + win[3] / 2.;
        // Lo que se desenrolla de una se enrolla en la otra.
        for (x, wound) in [(win[3] * 0.5, 1. - part), (win[2] - win[3] * 0.5, part)] {
            art::reel(
                &mut s,
                [x + 0.5, mid],
                win[3] * 0.33,
                self.spin,
                wound * 0.62,
                room,
            )
        }
        p.put_at(&s.film(), [win[0] - 0.5, win[1] - 0.5], 1.);
        let label = [x + 15. * k, ly + 1. * k, w - 30. * k, lh * 0.4];
        let (title, artist) = names(song);
        let line = if d.cells == [2, 2] && !artist.is_empty() {
            format!("{title} · {artist}")
        } else {
            title
        };
        let words = self.words.get(p, (&line, "tape"), |b| {
            let ink = Ink {
                face: "Segoe Print",
                side: 0.,
                ..ink(15.5 * k, 0xff2b_3350)
            };
            b.print(&line, label, &ink)
        });
        p.put(words);
        if let Some(a) = screen {
            self.shown(p, song, a, part)
        }
        caps_on(p, keys, !light)
    }
    fn cover(&mut self, p: &mut Paper, d: &Data, song: Option<&Session>, part: f32) {
        let skin = p.skin();
        let art = song.and_then(|s| s.cover.clone());
        let (id, tint) = (art.as_ref().map_or(0, |c| c.key), deep(tint(song, &skin)));
        let square = d.cells == [2, 2];
        let all = body([p.w, p.h]);
        let own = art.clone();
        let ready = self
            .body
            .ready(p, ("cover", skin, id, tint.map(f32::to_bits)), move |b| {
                vec![b.film(|s| {
                    let [x, y, w, h] = all;
                    let whole = Form::Box(all, 16.);
                    ground(s, whole, 4.);
                    let side = if square { w.max(h) } else { h };
                    let art = art_of(&own);
                    s.fill(whole, |p, _| {
                        let (u, v) = ((p[0] - x) / side, (p[1] - y) / side);
                        let back = lit(tint, 1.16 - 0.3 * part_of(y, h, p[1]));
                        let Some((data, n)) = art.filter(|_| u <= 1.) else {
                            return back;
                        };
                        let photo = craft::sample(data, [n, n], u, v);
                        let veil = if square {
                            // Abajo se funde con el color de la canción, para que se lea.
                            ease(((v - 0.4) / 0.3).clamp(0., 1.))
                        } else {
                            ease(((u - 0.72) / 0.28).clamp(0., 1.))
                        };
                        mix(photo, back, veil * 0.97)
                    });
                    if art.is_none() {
                        // Sin tapa, un disco apenas marcado en el color.
                        let c = if square {
                            [x + w / 2., y + h * 0.28]
                        } else {
                            [x + h / 2., y + h / 2.]
                        };
                        for r in if square {
                            [0.21, 0.155, 0.1]
                        } else {
                            [0.27, 0.2, 0.13]
                        } {
                            let r = h * r;
                            s.flat(Form::Ring(c, r, 1.4), thin(WHITE, 0.24))
                        }
                        s.flat(
                            Form::Disc(c, h * if square { 0.042 } else { 0.055 }),
                            thin(WHITE, 0.55),
                        )
                    }
                    s.bevel(whole, 1.4, thin(WHITE, 0.4), thin(BLACK, 0.3))
                })]
            });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        let (room, bar, places): ([f32; 4], [f32; 3], [[i32; 4]; 3]) = match d.cells {
            [2, 2] => (
                [18., 92., 152., 36.],
                [18., 134., 152.],
                [34, 76, 118].map(|x| [x, 141, 36, 34]),
            ),
            [4, 1] => (
                [92., 12., 158., 38.],
                [92., 62., 158.],
                [262, 300, 338].map(|x| [x, 24, 36, 36]),
            ),
            _ => (
                [88., 8., 90., 36.],
                [0.; 3],
                [86, 117, 148].map(|x| [x, 44, 30, 32]),
            ),
        };
        let (title, artist) = names(song);
        let words = self.words.get(p, (&title, &artist, "cover"), |b| {
            let one = Ink {
                bold: true,
                side: if square { 0.5 } else { 0. },
                ..ink(14.5, 0xffff_ffff)
            };
            let [x, y, w, h] = room;
            b.print(&title, [x, y, w, h * 0.54], &one);
            let two = Ink {
                size: 12.,
                bold: false,
                color: 0xe6ff_ffff,
                ..one
            };
            b.print(&artist, [x, y + h * 0.52, w, h * 0.46], &two)
        });
        p.put(words);
        if bar[2] > 0. && song.is_some_and(|s| s.length > 0.) {
            let [x, y, w] = bar.map(|v| v as i32);
            p.b.rect(x, y, w, 3, 1, 0x47ff_ffff);
            p.b.rect(x, y, (w as f32 * part) as i32, 3, 1, 0xffff_ffff)
        }
        caps_on(p, presses(song, &places.map(Some)), false)
    }
    /// En la pantalla: título, quién, y por dónde va.
    fn shown(&mut self, p: &Paper, song: Option<&Session>, area: [i32; 4], part: f32) {
        let [x, y, w, h] = area.map(|v| v as f32);
        let (title, artist) = names(song);
        let roomy = h > 50.;
        let long = song.filter(|s| roomy && s.length > 0.);
        let text = long.map(|s| {
            let now = s.at(Instant::now()).min(s.length);
            format!("{} / {}", time(now), time(s.length))
        });
        let key = (&title, &artist, &text, (part * w) as i32, area);
        let film = self.words.get(p, key, |b| {
            let one = Ink {
                side: 0.,
                bold: true,
                ..ink(if roomy { 14. } else { 11.5 }, 0xffff_e2b0)
            };
            let two = Ink {
                size: if roomy { 12. } else { 10.5 },
                bold: false,
                color: 0xffd9_b98a,
                ..one
            };
            let row = if roomy { 19. } else { h / 2. - 1. };
            let top = y + if roomy { 3. } else { 1.5 };
            b.print(&title, [x + 8., top, w - 16., row], &one);
            b.print(&artist, [x + 8., top + row - 1., w - 16., row], &two);
            if let Some(text) = &text {
                let low = y + h - 15.;
                let wide = b.span(text, &Ink { size: 10.5, ..two });
                b.print(
                    text,
                    [x + 8., low - 1., w - 16., 12.],
                    &Ink {
                        size: 10.5,
                        side: 1.,
                        ..two
                    },
                );
                let track = w - 24. - wide;
                b.rect(
                    (x + 8.) as i32,
                    low as i32 + 4,
                    track as i32,
                    3,
                    1,
                    0x40ff_c070,
                );
                b.rect(
                    (x + 8.) as i32,
                    low as i32 + 4,
                    (track * part) as i32,
                    3,
                    1,
                    0xffff_c070,
                )
            }
        });
        p.put(film)
    }
    /// Grabado en el cuerpo, cuando no hay lugar para una pantalla.
    fn engraved(
        &mut self,
        p: &Paper,
        song: Option<&Session>,
        [x, y, w, h]: [f32; 4],
        stuff: Stuff,
        skin: &Skin,
    ) {
        let (title, artist) = names(song);
        let [strong, soft] = inks(stuff, skin);
        let film = self.words.get(p, (&title, &artist, stuff, *skin), |b| {
            let one = Ink {
                bold: true,
                ..ink(12.5, strong)
            };
            if artist.is_empty() {
                // Sin quién, el título puede usar los dos renglones.
                let list = b.broken(&title, w, 2, &one);
                let row = h / 2.;
                let top = y + (h - row * list.len() as f32) / 2.;
                for (i, line) in list.iter().enumerate() {
                    engrave(
                        b,
                        line,
                        [x, top + row * i as f32, w, row],
                        &one,
                        stuff,
                        skin,
                    )
                }
                return;
            }
            engrave(b, &title, [x, y, w, h * 0.55], &one, stuff, skin);
            let two = ink(11.5, soft);
            engrave(b, &artist, [x, y + h * 0.5, w, h * 0.5], &two, stuff, skin)
        });
        p.put(film)
    }
}
fn part_of(from: f32, long: f32, v: f32) -> f32 {
    ((v - from) / long).clamp(0., 1.)
}
fn inset([x, y, w, h]: [i32; 4], by: f32) -> [f32; 4] {
    [
        x as f32 + by,
        y as f32 + by,
        w as f32 - 2. * by,
        h as f32 - 2. * by,
    ]
}
fn disc(c: At, r: f32) -> [i32; 4] {
    [c[0] - r, c[1] - r, r * 2., r * 2.].map(|v| v as i32)
}
fn names(song: Option<&Session>) -> (String, String) {
    song.map_or_else(
        || (tr!("Nada en reproducción").into(), String::new()),
        |s| (s.title.clone(), s.artist.clone()),
    )
}
/// El color de la canción o, sin tapa, el acento.
fn tint(song: Option<&Session>, skin: &Skin) -> Color {
    let own = song.and_then(|s| s.cover.as_ref()?.color);
    own.map_or(skin.accent, |c| rgb(c & 0xff_ffff))
}
/// El mismo color, tan oscuro como haga falta para escribir en blanco.
pub fn deep(c: Color) -> Color {
    let mut k = 1.;
    while k > 0.1 && theme::ratio(0xffff_ffff, hex(lit(c, k * 1.16)) | 0xff00_0000) < 5.2 {
        k -= 0.05
    }
    lit(c, k)
}
/// Los signos de las teclas y su parte sensible.
fn caps_on(p: &mut Paper, keys: Vec<Press>, dark: bool) {
    for (area, icon, name, order) in keys {
        let over = p.spot(area, name, Act::Run(Action::Player(order)));
        let round = area[2] > 60;
        let r = if round { area[2] / 2 } else { 8 };
        if over {
            p.b.rect(area[0], area[1], area[2], area[3], r, 0x2bff_ffff)
        }
        if round {
            // Sobre el disco el signo aparece solo al pasar: el objeto no lleva carteles.
            if over {
                let [x, y, w, h] = area;
                let at = [x + w / 2 - 17, y + h / 2 - 17, 34, 34];
                p.b.rect(at[0], at[1], 34, 34, 17, 0xb814_1518);
                p.b.glyph(icon, at, 15, 0xffff_ffff)
            }
            continue;
        }
        let ink = if dark { 0xff2a_2622 } else { 0xffff_ffff };
        p.b.glyph(icon, area, 14, ink)
    }
}
#[test]
fn white_reads_on_any_song() {
    for c in [0xffffff, 0xffe600, 0x9be7ff, 0x000000, 0xd01020, 0x808080] {
        let own = deep(rgb(c));
        let r = theme::ratio(0xffff_ffff, hex(lit(own, 1.16)) | 0xff00_0000);
        assert!(r >= 5., "{c:x}: {r}")
    }
}
