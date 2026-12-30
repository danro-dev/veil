//! Las fotos de una carpeta, de a una. Se leen en otro hilo y solo al tamaño en que se ven.
use super::{
    art::{office, Stuff},
    kept::{made, Kept},
    *,
};
use crate::{events, library, library::shuffle, weather};
use std::{
    sync::mpsc::{channel, Receiver},
    time::Instant,
};

type Photo = ([i32; 2], Vec<u8>);
enum News {
    List(Vec<String>),
    Photo(String, Option<Photo>),
}
#[derive(Default)]
pub struct Photos {
    folder: String,
    list: Option<Vec<String>>,
    shown: Option<(String, Photo)>,
    /// Lugar en la lista de la última que se pidió.
    turn: usize,
    /// Cuándo cambia.
    next: Option<Instant>,
    wait: Option<Receiver<News>>,
    /// Lado mayor con que se piden, en píxeles.
    side: u32,
    dock: isize,
    /// Las anteriores, debajo en la pila.
    past: Vec<Photo>,
    body: Kept,
    /// Es la miniatura de la galería: no lee ninguna carpeta.
    sample: bool,
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[
                ("flat", tr!("Plano")),
                ("polaroid", tr!("Instantánea")),
                ("frame", tr!("Portarretrato")),
                ("stack", tr!("Pila de fotos")),
            ],
        ),
        stuff(),
        option("folder", tr!("Carpeta"), "folder", "".into()),
        range("minutes", tr!("Cambiar cada (min)"), [1., 60.], 10.),
        toggle("shuffle", tr!("En cualquier orden"), true),
    ]
}
/// Cuánto se inclina cada foto de la pila, de la de abajo a la de arriba, y cuánto se corre.
const LEAN: [(f32, [f32; 2]); 3] = [(-0.017, [-3., 1.]), (0.012, [3., 2.]), (-0.006, [0., -1.])];
impl Photos {
    /// Arma el objeto con la foto adentro. Vacío, el papel sin revelar.
    fn frame(&mut self, p: &mut Paper, d: &Data, design: &str) {
        let (skin, wood) = (p.skin(), made(d, Stuff::Oak));
        let which = match design {
            "frame" => 1,
            "stack" => 2,
            _ => 0,
        };
        let ready = self.body.ready(p, (which, skin, wood), move |b| {
            let [w, h] = b.size.map(|v| v as f32);
            let mid = [w / 2., h / 2.];
            if which == 1 {
                let mut hole = [0.; 4];
                let back =
                    b.film(|s| hole = office::frame(s, [7., 5., w - 14., h - 15.], wood, &skin));
                return vec![back, b.film(|s| office::gloss(s, hole, true))];
            }
            // Una por foto: el papel y, aparte, el brillo que va encima.
            let lean = &LEAN[if which == 2 { 0 } else { 2 }..];
            let mut out = vec![];
            for (turn, [dx, dy]) in lean {
                let turn = leaned(*turn, [w, h]);
                let mut hole = [0.; 4];
                let mut area = card_of(which, [w, h]);
                (area[0], area[1]) = (area[0] + dx, area[1] + dy);
                out.push(
                    b.film(|s| s.turned(mid, turn, |s| hole = office::polaroid(s, area, FOOT))),
                );
                out.push(b.film(|s| s.turned(mid, turn, |s| office::gloss(s, hole, false))))
            }
            out
        });
        if !ready {
            return;
        }
        let (b, films) = (p.b, &self.body.films);
        let [w, h] = [p.w as f32, p.h as f32];
        let shown = self.shown.as_ref().map(|s| &s.1);
        if which == 1 {
            p.put(&films[0]);
            let t = ((w - 14.).min(h - 15.) * 0.085).clamp(8., 17.) * 1.95;
            let hole = [7. + t, 5. + t, w - 14. - 2. * t, h - 15. - 2. * t];
            if let Some((size, pixels)) = shown {
                b.photo(pixels, *size, whole(hole), 0)
            }
            return p.put(&films[1]);
        }
        let lean = &LEAN[if which == 2 { 0 } else { 2 }..];
        for (i, (turn, [dx, dy])) in lean.iter().enumerate() {
            let over = lean.len() - 1 - i;
            let photo = if over == 0 {
                shown
            } else {
                self.past
                    .len()
                    .checked_sub(over)
                    .and_then(|n| self.past.get(n))
            };
            p.put(&films[i * 2]);
            let [x, y, cw, ch] = card_of(which, [w, h]);
            let side = (cw * 0.055).max(4.);
            let hole = [
                x + dx + side,
                y + dy + side,
                cw - side * 2.,
                ch - side - FOOT,
            ];
            if let Some((size, pixels)) = photo {
                b.spun([w / 2., h / 2.], leaned(*turn, [w, h]), || {
                    b.photo(pixels, *size, whole(hole), 0)
                })
            }
            p.put(&films[i * 2 + 1])
        }
    }
    fn look(&mut self, shuffled: bool) {
        let (send, wait) = channel();
        let (folder, dock) = (self.folder.clone(), self.dock);
        std::thread::spawn(move || {
            let mut list = library::album(Path::new(&folder));
            if shuffled {
                shuffle(&mut list, crate::ambient::unix() as u64)
            }
            let _ = send.send(News::List(list));
            events::ready(dock)
        });
        self.wait = Some(wait)
    }
    fn load(&mut self) {
        let Some(path) = self.list.as_ref().and_then(|l| l.get(self.turn)).cloned() else {
            return;
        };
        let (send, wait) = channel();
        let (side, dock) = (self.side, self.dock);
        std::thread::spawn(move || {
            let photo = library::open(Path::new(&path), side);
            let _ = send.send(News::Photo(path, photo));
            events::ready(dock)
        });
        self.wait = Some(wait)
    }
    fn advance(&mut self) {
        let Some(n) = self.list.as_ref().map(Vec::len).filter(|n| *n > 0) else {
            return;
        };
        if self.wait.is_none() && (n > 1 || self.shown.is_none()) {
            self.turn = (self.turn + 1) % n;
            self.load()
        }
    }
}
impl Widget for Photos {
    fn every(&self, d: &Data) -> Option<Duration> {
        let many = self.list.as_ref().is_some_and(|l| l.len() > 1);
        (many && !d.calm).then(|| Duration::from_secs(60))
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let folder = d.text("folder");
        if self.sample {
            match (p.design(d), &self.shown) {
                (design @ ("polaroid" | "frame" | "stack"), _) => self.frame(p, d, design),
                (_, Some((_, (size, pixels)))) => {
                    p.b.photo(pixels, *size, [0, 0, p.w, p.h], p.t.radius.min(24))
                }
                _ => {}
            }
            return Ok(());
        }
        if folder != self.folder {
            *self = Self {
                folder: folder.into(),
                ..Self::default()
            };
        }
        self.dock = p.dock;
        // Se recorta para llenar el lugar: el lado que sobra puede ser bastante más largo.
        let side = (p.w.max(p.h) as f32 * p.b.zoom() * 1.6) as u32;
        let bigger = self.side != 0 && side > self.side;
        self.side = side;
        let design = p.design(d);
        let object = matches!(design, "polaroid" | "frame" | "stack");
        if object {
            self.frame(p, d, design)
        }
        if folder.is_empty() {
            if object {
                // Un papel sin revelar que dice qué falta: el objeto no pierde su cuerpo.
                let text = tr!("Elegir una carpeta");
                p.spot([16, 12, p.w - 32, p.h - 32], text, Act::Options);
                return say_on_photo(p, tr!("Elegir una carpeta…"));
            }
            p.target(
                [8, 8, p.w - 16, p.h - 16],
                12,
                tr!("Elegir una carpeta"),
                Act::Options,
            );
            p.note(tr!("Elegir una carpeta…"), "\u{eb9f}");
            return Ok(());
        }
        if self.list.is_none() && self.wait.is_none() {
            self.look(d.on("shuffle"))
        }
        if bigger && self.wait.is_none() {
            self.load()
        }
        let now = Instant::now();
        let gap = Duration::from_secs_f64(d.number("minutes").clamp(1., 60.) * 60.);
        // Medio segundo de tolerancia: el aviso del minuto puede llegar apenas antes.
        if self
            .next
            .is_some_and(|t| now + Duration::from_millis(500) >= t)
        {
            self.next = Some(now + gap);
            self.advance()
        }
        let Some((path, (size, pixels))) = &self.shown else {
            let text = match &self.list {
                Some(l) if l.is_empty() => tr!("Sin imágenes en la carpeta"),
                Some(_) if self.wait.is_none() => tr!("No se pudo abrir la foto"),
                _ => tr!("Buscando fotos…"),
            };
            if object {
                return say_on_photo(p, text);
            }
            p.note(text, "\u{eb9f}");
            return Ok(());
        };
        self.next.get_or_insert(now + gap);
        let area = [0, 0, p.w, p.h];
        if !object {
            p.b.photo(pixels, *size, area, p.t.radius.min(24))
        }
        p.hits.push((area, tr!("Otra foto").into(), Act::Own(0)));
        if p.over.is_some() {
            let gap = if object { 62 } else { 44 };
            let at = [p.w - gap, p.h - gap - if object { 6 } else { 0 }, 34, 34];
            p.b.rect(at[0], at[1], 34, 34, 17, crate::theme::alpha(p.t.bg, 0.72));
            let open = Act::Run(Action::Launch(path.clone()));
            p.hits.push((at, tr!("Abrir la foto").into(), open));
            p.b.glyph("\u{e8a7}", at, 14, p.t.fg)
        }
        Ok(())
    }
    fn press(&mut self, _: u32, _: &Data) -> Reply {
        self.next = None;
        self.advance();
        Reply::None
    }
    /// Un paisaje dibujado, para la galería: sin mirar las fotos de nadie.
    fn dress(&mut self) {
        let mut shots = [
            (weather::Sky::Few, 0.3),
            (weather::Sky::Clear, 1.7),
            (weather::Sky::Clear, 0.94),
        ]
        .map(|(sky, day)| {
            let air = weather::draw::Air {
                sky,
                day,
                phase: 0.55,
                south: false,
            };
            let (size, wide) = ([260, 200], [260., 200.]);
            let mut s = craft::Slab::new(size, 1.);
            weather::draw::heaven(&mut s, wide, &air);
            weather::draw::clouds(&mut s, wide, &air, true);
            weather::draw::land(&mut s, wide, &air);
            let film = s.film();
            Some(([film.w, film.h], film.data))
        });
        self.shown = shots[2].take().map(|p| (String::new(), p));
        self.past = shots.into_iter().flatten().collect();
        self.sample = true
    }
    fn settle(&mut self) -> bool {
        let body = self.body.settle();
        let Some(news) = self.wait.as_ref().and_then(|w| w.try_recv().ok()) else {
            return body;
        };
        self.wait = None;
        match news {
            News::List(list) => {
                self.list = Some(list);
                self.turn = 0;
                self.load()
            }
            News::Photo(path, Some(photo)) => {
                if let Some((_, old)) = self.shown.replace((path, photo)) {
                    self.past.push(old);
                    if self.past.len() > 2 {
                        self.past.remove(0);
                    }
                }
            }
            // Una rota se saca de la lista y se sigue con la próxima.
            News::Photo(path, None) => {
                if let Some(list) = &mut self.list {
                    list.retain(|p| *p != path);
                    self.turn = self.turn.min(list.len().saturating_sub(1))
                }
                self.load()
            }
        }
        true
    }
}
/// Alto del pie blanco de una instantánea.
const FOOT: f32 = 28.;
/// Dónde va el papel de una instantánea en este widget.
/// Una foto ancha se inclina menos: si no, las puntas se salen de su lugar.
fn leaned(turn: f32, [w, h]: [f32; 2]) -> f32 {
    turn * (h / w).min(1.)
}
fn card_of(which: i32, [w, h]: [f32; 2]) -> [f32; 4] {
    // La pila necesita lugar para lo que asoma a los costados.
    let side = match (which, w > h * 1.4) {
        (2, true) => 24.,
        (2, false) => 23.,
        (_, true) => 14.,
        _ => 16.,
    };
    let edge = if which == 2 { 13. } else { 8. };
    [side, edge, w - side * 2., h - edge * 2. - 5.]
}
fn whole(a: [f32; 4]) -> [i32; 4] {
    let (l, t) = (a[0].floor(), a[1].floor());
    [l, t, (a[0] + a[2]).ceil() - l, (a[1] + a[3]).ceil() - t].map(|v| v as i32)
}
/// Un aviso escrito donde iría la foto.
fn say_on_photo(p: &Paper, text: &str) -> Result<(), String> {
    let (w, h) = (p.w as f32, p.h as f32);
    let own = kept::ink(14., 0xffe8_e4da);
    let list = p.b.broken(text, w - 72., 3, &own);
    let top = (h - 30. - list.len() as f32 * 20.) / 2.;
    for (i, line) in list.iter().enumerate() {
        p.b.print(line, [36., top + i as f32 * 20., w - 72., 20.], &own)
    }
    Ok(())
}
#[test]
fn shuffled_but_complete() {
    let names: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let (mut a, mut b) = (names.clone(), names.clone());
    shuffle(&mut a, 1);
    shuffle(&mut b, 2);
    assert!(a != names && a != b);
    a.sort_by_key(|v| v.parse::<u32>().unwrap());
    assert_eq!(a, names);
    shuffle(&mut [], 3);
}
/// Una foto rota no detiene a las demás y una carpeta vacía lo dice.
#[test]
fn an_album_moves_on() {
    crate::draw::init();
    let dir = std::env::temp_dir().join(format!("veil-album-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (i, color) in [0xffd03020, 0xff2040c0].into_iter().enumerate() {
        let b = Canvas::new(300, 200);
        b.rect(0, 0, 300, 200, 0, color);
        b.export(&dir.join(format!("{i}.png"))).unwrap()
    }
    std::fs::write(dir.join("rota.jpg"), "nada").unwrap();
    let mut p = Photos {
        folder: dir.to_string_lossy().into_owned(),
        side: 200,
        ..Default::default()
    };
    p.look(false);
    let wait = |p: &mut Photos| {
        let start = Instant::now();
        while p.wait.is_some() {
            p.settle();
            assert!(start.elapsed().as_secs() < 20);
            std::thread::sleep(Duration::from_millis(5))
        }
    };
    wait(&mut p);
    let first = p.shown.as_ref().unwrap();
    assert!(first.0.ends_with("0.png") && first.1 .0 == [200, 133]);
    p.advance();
    wait(&mut p);
    assert!(p.shown.as_ref().unwrap().0.ends_with("1.png"));
    p.advance();
    wait(&mut p);
    assert_eq!(p.list.as_ref().unwrap().len(), 2, "la rota se saca");
    std::fs::remove_dir_all(dir).unwrap();
}
