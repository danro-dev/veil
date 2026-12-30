//! Lanzador: qué muestra y dónde queda cada cosa. Sin ventanas ni dibujo.
use crate::{rank::fold, search::Search, Config, Entry};
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// Tabla `[launcher]` de config.toml.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Launcher {
    /// Qué abre el clic en el logo.
    pub flower: String,
    pub style: String,
    pub position: String,
    pub columns: i32,
    pub icon: i32,
    pub width: i32,
    pub height: i32,
    pub labels: bool,
    pub recent: bool,
    pub letters: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub name: String,
    pub apps: Vec<String>,
}
impl Default for Launcher {
    fn default() -> Self {
        Self {
            flower: "launcher".into(),
            style: "card".into(),
            position: "center".into(),
            columns: 6,
            icon: 48,
            width: 720,
            height: 600,
            labels: true,
            recent: true,
            letters: true,
            groups: vec![],
        }
    }
}
pub const NAME: usize = 40;
impl Launcher {
    pub fn valid(&self) -> bool {
        matches!(self.flower.as_str(), "launcher" | "overview" | "settings")
            && matches!(self.style.as_str(), "card" | "full" | "list")
            && matches!(self.position.as_str(), "center" | "dock" | "corner")
            && self.groups.len() <= 60
            && self.groups.iter().all(|g| {
                let n = g.name.chars().count();
                n > 0 && n <= NAME && g.apps.len() <= 200
            })
    }
    /// Suelta una aplicación sobre otra o sobre una carpeta. Devuelve la carpeta que quedó.
    pub fn join(&mut self, app: &str, onto: &Kind) -> Option<usize> {
        let i = match onto {
            Kind::Folder(i) => *i,
            Kind::App(other) if other != app => {
                self.groups.push(Group {
                    name: tr!("Carpeta").into(),
                    apps: vec![other.clone()],
                });
                self.groups.len() - 1
            }
            Kind::App(_) => return None,
        };
        let apps = &mut self.groups.get_mut(i)?.apps;
        if !apps.iter().any(|a| a == app) {
            apps.push(app.into())
        }
        Some(i)
    }
    /// Saca una aplicación. La carpeta que queda vacía desaparece.
    pub fn leave(&mut self, i: usize, app: &str) {
        if let Some(g) = self.groups.get_mut(i) {
            g.apps.retain(|a| a != app);
            if g.apps.is_empty() {
                self.groups.remove(i);
            }
        }
    }
    pub fn rename(&mut self, i: usize, name: &str) {
        let name: String = name.trim().chars().take(NAME).collect();
        if let Some(g) = self.groups.get_mut(i).filter(|_| !name.is_empty()) {
            g.name = name
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Ruta con la que se abre.
    App(String),
    Folder(usize),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub name: String,
    pub detail: String,
    pub kind: Kind,
    /// Las que muestra una carpeta en su icono.
    pub inside: Vec<String>,
}
impl Tile {
    fn app(name: &str, detail: &str, path: &str) -> Self {
        Self {
            name: name.into(),
            detail: detail.into(),
            kind: Kind::App(path.into()),
            inside: vec![],
        }
    }
}
/// Lugares de una grilla con secciones, en unidades lógicas desde el comienzo del contenido.
#[derive(Default)]
pub struct Grid {
    columns: usize,
    cell: [i32; 2],
    /// Primera ficha, cantidad y altura donde empieza cada sección.
    parts: Vec<(usize, usize, i32)>,
    pub total: i32,
}
/// Alto del título de una sección.
pub const HEAD: i32 = 32;
const GAP: i32 = 10;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
}
impl Grid {
    pub fn new(counts: &[usize], columns: usize, cell: [i32; 2]) -> Self {
        let (mut first, mut y, mut parts) = (0, 0, vec![]);
        for &n in counts {
            parts.push((first, n, y));
            first += n;
            y += HEAD + n.div_ceil(columns) as i32 * cell[1] + GAP;
        }
        Self {
            columns,
            cell,
            parts,
            total: y,
        }
    }
    pub fn len(&self) -> usize {
        self.parts.last().map_or(0, |p| p.0 + p.1)
    }
    fn part(&self, i: usize) -> Option<&(usize, usize, i32)> {
        self.parts.iter().find(|p| (p.0..p.0 + p.1).contains(&i))
    }
    pub fn place(&self, i: usize) -> [i32; 4] {
        let [w, h] = self.cell;
        let Some(&(first, _, y)) = self.part(i) else {
            return [0; 4];
        };
        let n = i - first;
        let (col, row) = ((n % self.columns) as i32, (n / self.columns) as i32);
        [col * w, y + HEAD + row * h, w, h]
    }
    /// Primera ficha de la sección siguiente o anterior, dando la vuelta.
    pub fn section(&self, i: usize, by: i32) -> usize {
        let firsts: Vec<usize> = self.parts.iter().filter(|p| p.1 > 0).map(|p| p.0).collect();
        let now = firsts.iter().rposition(|&f| f <= i).unwrap_or(0) as i32;
        let long = firsts.len().max(1) as i32;
        firsts
            .get((now + by).rem_euclid(long) as usize)
            .copied()
            .unwrap_or(0)
    }
    /// Secciones con la altura de su título.
    pub fn heads(&self) -> impl Iterator<Item = (usize, i32)> + '_ {
        self.parts.iter().map(|p| p.2).enumerate()
    }
    /// Fichas que tocan una franja. Se dibuja solo eso.
    pub fn visible(&self, top: i32, height: i32) -> Vec<Range<usize>> {
        let h = self.cell[1];
        let mut out = vec![];
        for &(first, count, y) in &self.parts {
            let from = ((top - y - HEAD).max(0) / h) as usize * self.columns;
            let low = top + height - y - HEAD;
            if low <= 0 || from >= count {
                continue;
            }
            let to = ((low + h - 1) / h) as usize * self.columns;
            out.push(first + from..first + to.min(count))
        }
        out
    }
    /// Se mueve como se ve: al cambiar de sección conserva la columna.
    pub fn step(&self, i: usize, go: Step) -> usize {
        let last = self.len().saturating_sub(1);
        let Some(p) = self.part(i) else { return 0 };
        let (first, count, _) = *p;
        let (n, c) = (i - first, self.columns);
        match go {
            Step::Left => i.saturating_sub(1),
            Step::Right => (i + 1).min(last),
            Step::Up if n >= c => i - c,
            Step::Up => {
                let above = self.parts.iter().rev().find(|p| p.0 < first && p.1 > 0);
                above.map_or(i, |&(first, count, _)| {
                    let row = (count - 1) / c * c;
                    first + (row + n % c).min(count - 1)
                })
            }
            Step::Down if n / c < (count - 1) / c => first + (n + c).min(count - 1),
            Step::Down => {
                let below = self.parts.iter().find(|p| p.0 > first && p.1 > 0);
                below.map_or(i, |&(first, count, _)| first + (n % c).min(count - 1))
            }
        }
    }
    /// Desplazamiento más cercano con el que una ficha se ve entera, con el título si es la primera.
    pub fn reveal(&self, i: usize, top: i32, height: i32) -> i32 {
        let [_, y, _, h] = self.place(i);
        let first = self.part(i).is_some_and(|p| i - p.0 < self.columns);
        let from = if first { y - HEAD } else { y };
        self.hold(top.min(from).max(y + h - height), height)
    }
    pub fn hold(&self, top: i32, height: i32) -> i32 {
        top.clamp(0, (self.total - height).max(0))
    }
}
/// Ficha que se arrastra con el puntero.
pub struct Dragged {
    pub tile: usize,
    from: [i32; 2],
    pub at: [i32; 2],
    /// Ya se movió lo suficiente: soltar no es un clic.
    pub moving: bool,
    /// Ficha que la recibiría.
    pub onto: Option<usize>,
}
impl Dragged {
    pub fn new(tile: usize, at: [i32; 2]) -> Self {
        Self {
            tile,
            from: at,
            at,
            moving: false,
            onto: None,
        }
    }
    pub fn follow(&mut self, at: [i32; 2]) {
        self.at = at;
        let far = (0..2).any(|i| (at[i] - self.from[i]).abs() > 6);
        self.moving |= far
    }
}
/// Lo que se ve en el lanzador y en qué punto está.
#[derive(Default)]
pub struct Board {
    pub titles: Vec<String>,
    pub tiles: Vec<Tile>,
    pub grid: Grid,
    pub letters: Vec<(char, usize)>,
    pub selected: Option<usize>,
    /// Desplazamiento actual y al que se dirige.
    pub scroll: f32,
    pub goal: i32,
    pub folder: Option<usize>,
    /// Nombre de carpeta que se está escribiendo.
    pub naming: Option<String>,
    pub drag: Option<Dragged>,
}
impl Board {
    pub fn open(&mut self) {
        *self = Self::default()
    }
    /// Rehace las fichas y conserva la selección si sigue estando.
    pub fn fill(&mut self, c: &Config, apps: &[Entry], s: &Search, columns: usize, cell: [i32; 2]) {
        let old = self.selected.and_then(|i| self.tiles.get(i).cloned());
        let l = &c.launcher;
        let mut parts: Vec<(String, Vec<Tile>)> = vec![];
        let known = |path: &str| s.known.iter().map(|k| &k.app).find(|a| a.path == path);
        let found = |paths: &[String]| -> Vec<Tile> {
            let list = paths.iter().filter_map(|p| known(p));
            list.map(|a| Tile::app(&a.name, &a.folder, &a.path))
                .collect()
        };
        if self.folder.is_some_and(|i| i >= l.groups.len()) {
            self.folder = None;
            self.naming = None
        }
        let mut all = 0;
        if let Some(g) = self.folder.and_then(|i| l.groups.get(i)) {
            parts.push((g.name.clone(), found(&g.apps)))
        } else {
            let pins = apps
                .iter()
                .filter(|a| a.pinned && !crate::extras::is(&a.path));
            let mut pins: Vec<_> = pins.map(|a| Tile::app(&a.name, "", &a.path)).collect();
            // Con las ventanas separadas, una aplicación ocupa varios lugares del dock.
            let mut seen = std::collections::HashSet::new();
            pins.retain(|t| matches!(&t.kind, Kind::App(p) if seen.insert(p.clone())));
            parts.push((tr!("Fijadas").into(), pins));
            if l.recent {
                let last = s.latest().take(columns.max(5));
                let last = last.map(|a| Tile::app(&a.name, &a.folder, &a.path));
                parts.push((tr!("Usadas últimamente").into(), last.collect()))
            }
            let folders = l.groups.iter().enumerate().map(|(i, g)| {
                let inside = found(&g.apps);
                let count = inside.len();
                Tile {
                    name: g.name.clone(),
                    detail: say!("{count} aplicaciones", "{count} apps"),
                    kind: Kind::Folder(i),
                    inside: g.apps.iter().take(4).cloned().collect(),
                }
            });
            parts.push((tr!("Carpetas").into(), folders.collect()));
            let every = s.known.iter().map(|k| &k.app);
            let every: Vec<_> = every
                .map(|a| Tile::app(&a.name, &a.folder, &a.path))
                .collect();
            all = every.len();
            parts.push((tr!("Todas").into(), every));
            parts.retain(|p| !p.1.is_empty());
        }
        let counts: Vec<usize> = parts.iter().map(|p| p.1.len()).collect();
        self.grid = Grid::new(&counts, columns.max(1), cell);
        self.titles = parts.iter().map(|p| p.0.clone()).collect();
        self.tiles = parts.into_iter().flat_map(|p| p.1).collect();
        self.letters = letters(&self.tiles, self.tiles.len() - all..self.tiles.len());
        self.selected = old.and_then(|old| {
            let near = self.selected?;
            let same = |i: &usize| self.tiles.get(*i) == Some(&old);
            Some(near)
                .filter(same)
                .or_else(|| (0..self.tiles.len()).find(same))
        });
    }
    /// Lleva la selección a una ficha y la deja a la vista.
    pub fn select(&mut self, i: usize, height: i32) {
        if self.tiles.is_empty() {
            self.selected = None;
            return;
        }
        let i = i.min(self.tiles.len() - 1);
        self.selected = Some(i);
        self.goal = self.grid.reveal(i, self.goal, height)
    }
    pub fn step(&mut self, go: Step, height: i32) {
        let i = self.selected.map_or(0, |i| self.grid.step(i, go));
        self.select(i, height)
    }
    pub fn section(&mut self, by: i32, height: i32) {
        // Sin nada elegido, la primera pulsación entra en la primera sección.
        let i = self.selected.map_or(0, |i| self.grid.section(i, by));
        self.select(i, height)
    }
    pub fn roll(&mut self, by: i32, height: i32) {
        self.goal = self.grid.hold(self.goal + by, height)
    }
    /// Deja arriba la primera que empieza con esa letra, o con la siguiente que haya.
    pub fn jump(&mut self, letter: char, height: i32) {
        let found = self.letters.iter().find(|l| l.0 >= letter);
        if let Some(&(_, i)) = found.or(self.letters.last()) {
            self.selected = Some(i);
            self.goal = self.grid.reveal(i, i32::MAX, height)
        }
    }
    /// Acerca el contenido a su lugar. Devuelve si se movió.
    pub fn tick(&mut self, dt: f32, animate: bool) -> bool {
        let goal = self.goal as f32;
        if self.scroll == goal {
            return false;
        }
        let left = goal - self.scroll;
        self.scroll = if !animate || left.abs() < 0.6 {
            goal
        } else {
            self.scroll + left * (1. - (-dt * 18.).exp())
        };
        true
    }
    pub fn moving(&self) -> bool {
        self.scroll != self.goal as f32
    }
    pub fn current(&self) -> Option<&Tile> {
        self.tiles.get(self.selected?)
    }
}
/// Letras que hay y su primera ficha. Lo que no empieza con letra va en «#».
fn letters(tiles: &[Tile], range: Range<usize>) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = vec![];
    for i in range {
        let first = fold(&tiles[i].name).chars().find(|c| c.is_alphanumeric());
        let letter = match first {
            Some(c) if c.is_alphabetic() => c.to_uppercase().next().unwrap_or(c),
            _ => '#',
        };
        if !out.iter().any(|l| l.0 == letter) {
            out.push((letter, i))
        }
    }
    out.sort_by_key(|l| l.0);
    out
}
#[test]
fn every_tile_has_its_own_place() {
    for (counts, columns) in [
        (vec![5, 6, 2, 220], 6),
        (vec![1000], 10),
        (vec![0, 3, 0, 7], 4),
        (vec![9], 1),
    ] {
        let g = Grid::new(&counts, columns, [100, 90]);
        let total: usize = counts.iter().sum();
        assert_eq!(g.len(), total);
        let mut seen = std::collections::HashSet::new();
        for i in 0..total {
            let [x, y, w, h] = g.place(i);
            assert!(seen.insert((x, y)), "{i} repite lugar");
            assert!(x + w <= columns as i32 * 100 && y + h <= g.total);
            // Al llevarla a la vista queda entera, y es de las que se dibujan.
            for top in [0, g.total / 2, g.total] {
                let top = g.reveal(i, top, 300);
                assert!(y >= top && y + h <= top + 300, "{i} desde {top}");
                assert!(g.visible(top, 300).iter().any(|r| r.contains(&i)));
            }
        }
        // Nunca se dibuja mucho más de lo que entra.
        for top in (0..g.total).step_by(37) {
            let n: usize = g.visible(top, 300).iter().map(ExactSizeIterator::len).sum();
            assert!(n <= columns * 6, "{n} fichas");
        }
    }
}
#[test]
fn arrows_reach_everything() {
    use Step::*;
    let g = Grid::new(&[5, 3, 14], 6, [100, 90]);
    // Baja a la sección siguiente en la misma columna, o a la última si es más corta.
    assert_eq!((g.step(1, Down), g.step(4, Down)), (6, 7));
    assert_eq!((g.step(6, Up), g.step(8, Up), g.step(12, Up)), (1, 5, 7));
    assert_eq!((g.step(0, Up), g.step(0, Left)), (0, 0));
    assert_eq!((g.step(21, Down), g.step(21, Right)), (21, 21));
    // Desde una fila llena a una más corta.
    assert_eq!((g.step(19, Down), g.step(17, Down)), (21, 21));
    for go in [Right, Down] {
        let mut i = 0;
        for _ in 0..40 {
            i = g.step(i, go)
        }
        assert!(i == 21 || go == Down && i >= 20, "{go:?} se quedó en {i}");
    }
}
#[cfg(test)]
fn sample(n: usize) -> Search {
    let mut s = Search::default();
    let names = ["Zeta", "Árbol", "7-Zip", "Editor", "ábaco"];
    let mut apps: Vec<_> = (0..n)
        .map(|i| crate::apps::App {
            name: format!("{} {i}", names[i % names.len()]),
            path: format!(r"C:\{i}.lnk"),
            key: format!(r"c:\{i}.exe"),
            folder: String::new(),
        })
        .collect();
    apps.sort_by_cached_key(|a| fold(&a.name));
    s.set_apps(&apps);
    s
}
#[test]
fn letters_and_scroll() {
    let c = Config::factory();
    let s = sample(1000);
    let mut b = Board::default();
    b.fill(&c, &[], &s, 6, [100, 90]);
    let list: String = b.letters.iter().map(|l| l.0).collect();
    assert_eq!(list, "#AEZ");
    b.jump('E', 400);
    let i = b.selected.unwrap();
    assert!(b.tiles[i].name.starts_with("Editor") && b.tiles[i - 1].name.starts_with(['Á', 'á']));
    // Una letra que no está lleva a la siguiente.
    b.jump('F', 400);
    assert!(b.current().unwrap().name.starts_with("Zeta"));
    let mut last = b.scroll;
    let mut frames = 0;
    while b.tick(0.016, true) {
        assert!(b.scroll > last && b.scroll <= b.goal as f32, "vuelve atrás");
        last = b.scroll;
        frames += 1;
        assert!(frames < 90);
    }
    assert!(!b.moving() && frames > 5);
    b.roll(-1_000_000, 400);
    assert!(b.tick(0.016, false) && b.scroll == 0.);
    b.roll(1_000_000, 400);
    assert_eq!(b.goal, b.grid.total - 400);
}
#[test]
fn folders() {
    let mut c = Config::factory();
    let s = sample(20);
    let (a, z) = (r"C:\3.lnk", r"C:\5.lnk");
    let l = &mut c.launcher;
    assert_eq!(l.join(a, &Kind::App(a.into())), None);
    let i = l.join(a, &Kind::App(z.into())).unwrap();
    assert_eq!(l.join(a, &Kind::Folder(i)), Some(i));
    assert_eq!(l.groups[i].apps, [z, a]);
    l.rename(i, "   ");
    assert_eq!(l.groups[i].name, tr!("Carpeta"));
    l.rename(i, &"Trabajo ".repeat(20));
    assert!(l.valid());
    l.rename(i, tr!("Trabajo"));
    let back = Config::parse(&toml::to_string(&c).unwrap()).unwrap();
    assert_eq!(back, c);
    let mut b = Board::default();
    b.fill(&c, &[], &s, 6, [100, 90]);
    assert_eq!(b.titles, [tr!("Carpetas"), tr!("Todas")]);
    assert_eq!((b.tiles.len(), b.tiles[0].inside.len()), (21, 2));
    // Las letras saltan entre todas, no entre las carpetas.
    assert!(b.letters.iter().all(|l| l.1 > 0));
    b.selected = Some(4);
    let before = b.current().cloned();
    b.folder = Some(i);
    b.fill(&c, &[], &s, 6, [100, 90]);
    assert_eq!(
        (b.titles.join(""), b.tiles.len()),
        (tr!("Trabajo").into(), 2)
    );
    b.folder = None;
    b.fill(&c, &[], &s, 6, [100, 90]);
    b.selected = Some(4);
    // Al borrar la carpeta, la selección sigue a su aplicación.
    c.launcher.leave(i, a);
    c.launcher.leave(i, z);
    assert!(c.launcher.groups.is_empty());
    b.folder = Some(i);
    b.fill(&c, &[], &s, 6, [100, 90]);
    assert_eq!((b.folder, b.current().cloned()), (None, before));
}
