//! Las fotos de una carpeta, de a una. Se leen en otro hilo y solo al tamaño en que se ven.
use super::*;
use crate::{events, library};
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
}
pub fn options() -> Vec<Opt> {
    vec![
        option("folder", tr!("Carpeta"), "folder", "".into()),
        range("minutes", tr!("Cambiar cada (min)"), [1., 60.], 10.),
        toggle("shuffle", tr!("En cualquier orden"), true),
    ]
}
/// Orden al azar que no necesita una biblioteca: alcanza con que no se note el patrón.
fn shuffle(list: &mut [String], mut seed: u64) {
    for i in (1..list.len()).rev() {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        list.swap(i, (seed >> 33) as usize % (i + 1))
    }
}
impl Photos {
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
        if folder.is_empty() {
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
            match &self.list {
                Some(l) if l.is_empty() => p.note(tr!("Sin imágenes en la carpeta"), "\u{eb9f}"),
                Some(_) if self.wait.is_none() => {
                    p.note(tr!("No se pudo abrir la foto"), "\u{eb9f}")
                }
                _ => p.note(tr!("Buscando fotos…"), "\u{eb9f}"),
            }
            return Ok(());
        };
        self.next.get_or_insert(now + gap);
        let area = [0, 0, p.w, p.h];
        p.b.photo(pixels, *size, area, p.t.radius.min(24));
        p.hits.push((area, tr!("Otra foto").into(), Act::Own(0)));
        if p.over.is_some() {
            let at = [p.w - 44, p.h - 44, 34, 34];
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
    fn settle(&mut self) -> bool {
        let Some(news) = self.wait.as_ref().and_then(|w| w.try_recv().ok()) else {
            return false;
        };
        self.wait = None;
        match news {
            News::List(list) => {
                self.list = Some(list);
                self.turn = 0;
                self.load()
            }
            News::Photo(path, Some(photo)) => self.shown = Some((path, photo)),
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
