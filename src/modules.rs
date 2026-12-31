//! Módulos de la barra: nombres, orden de fábrica y reparto del ancho. Aquí no se dibuja nada.
use crate::theme::Config;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Module {
    Start,
    /// El asistente, al lado del logo.
    Mind,
    Search,
    System,
    Title,
    Music,
    Windows,
    Clock,
    Zone,
    Language,
    Network,
    Sound,
    Battery,
    Load,
    Usb,
    Processes,
    Weather,
    Tray,
    Settings,
    Rule,
    Space,
    Text,
    /// El próximo evento del calendario.
    Event,
}
use Module::*;
/// Identificador del archivo, nombre visible, símbolo y zona de fábrica.
const TABLE: [(Module, &str, &str, &str, usize); 23] = [
    (Start, "inicio", "Inicio", "\u{e80f}", 0),
    (Mind, "asistente", "Asistente", crate::mind::GLYPH, 0),
    (Search, "buscar", "Buscar", "\u{e721}", 0),
    (System, "sistema", "Sistema", "\u{e7f4}", 0),
    (Title, "titulo", "Título", "\u{e8d2}", 0),
    (Music, "musica", "Música", "\u{e8d6}", 1),
    (Windows, "ventanas", "Ventanas", "\u{e737}", 1),
    (Clock, "reloj", "Reloj", "\u{e823}", 1),
    (Zone, "hora2", "Segunda hora", "\u{e774}", 1),
    (Language, "idioma", "Idioma", "\u{e765}", 2),
    (Network, "red", "Red", "\u{e701}", 2),
    (Sound, "sonido", "Sonido", "\u{e767}", 2),
    (Battery, "bateria", "Batería", "\u{e83f}", 2),
    (Load, "recursos", "CPU y memoria", "\u{e950}", 2),
    (Usb, "usb", "Expulsar USB", "\u{e88e}", 2),
    (Processes, "procesos", "Procesos", "\u{e9d9}", 2),
    (Weather, "clima", "Clima", "\u{e706}", 2),
    (Tray, "bandeja", "Bandeja", "\u{e70e}", 2),
    (Settings, "ajustes", "Ajustes", "\u{e713}", 2),
    (Rule, "separador", "Separador", "\u{e784}", 2),
    (Space, "espacio", "Espacio", "\u{e75d}", 2),
    (Text, "texto", "Texto fijo", "\u{e8c1}", 0),
    (Event, "evento", "Próximo evento", "\u{e787}", 1),
];
pub fn all() -> impl Iterator<Item = Module> {
    TABLE.into_iter().map(|r| r.0)
}
impl Module {
    fn row(self) -> (Module, &'static str, &'static str, &'static str, usize) {
        TABLE.into_iter().find(|r| r.0 == self).unwrap()
    }
    pub fn find(id: &str) -> Option<Self> {
        TABLE.into_iter().find(|r| r.1 == id).map(|r| r.0)
    }
    pub fn id(self) -> &'static str {
        self.row().1
    }
    pub fn name(self) -> &'static str {
        tr!(self.row().2)
    }
    pub fn icon(self) -> &'static str {
        self.row().3
    }
    /// Los que se pueden poner más de una vez.
    pub fn repeats(self) -> bool {
        matches!(self, Rule | Space)
    }
    /// Admite elegir entre icono, texto o ambos.
    pub fn looks(self) -> bool {
        matches!(self, Network | Sound | Battery | Load | Weather)
    }
    /// Turno para pasar al mínimo y turno para salir. Ajustes y reloj no salen nunca.
    fn turns(self) -> (u8, Option<u8>) {
        match self {
            Title => (0, Some(20)),
            Language => (1, Some(21)),
            Event => (1, Some(20)),
            Music => (2, Some(22)),
            Clock => (3, None),
            Battery => (4, Some(23)),
            Space => (5, Some(10)),
            Text => (6, Some(11)),
            Rule => (7, Some(12)),
            Load => (8, Some(13)),
            Zone => (9, Some(14)),
            Weather => (9, Some(15)),
            Usb => (30, Some(24)),
            Processes => (30, Some(25)),
            Windows => (30, Some(40)),
            System => (31, Some(32)),
            Search => (31, Some(33)),
            Mind => (31, Some(33)),
            Tray => (31, Some(34)),
            Sound => (31, Some(35)),
            Network => (31, Some(36)),
            Start => (31, Some(37)),
            Settings => (31, None),
        }
    }
}
pub type Lists = [Vec<String>; 3];
fn factory(zone: usize) -> Vec<String> {
    TABLE
        .into_iter()
        .filter(|r| {
            r.4 == zone && !matches!(r.0, Zone | Load | Weather | Rule | Space | Text | Event)
        })
        .map(|r| r.1.to_owned())
        .collect()
}
pub fn left() -> Vec<String> {
    factory(0)
}
pub fn center() -> Vec<String> {
    factory(1)
}
pub fn right() -> Vec<String> {
    factory(2)
}
/// Presentación y acciones de un módulo. Vacío significa «como viene de fábrica».
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub look: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub left: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub right: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub middle: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wheel: String,
}
pub type Table = BTreeMap<String, Options>;
/// Listas propias de un monitor. Se conservan aunque el monitor no esté conectado.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub id: String,
    pub left: Vec<String>,
    pub center: Vec<String>,
    pub right: Vec<String>,
}
pub fn lists(c: &Config, screen: &str) -> Lists {
    match c.screens.iter().find(|s| s.id == screen) {
        Some(s) => [s.left.clone(), s.center.clone(), s.right.clone()],
        None => [
            c.bar_left.clone(),
            c.bar_center.clone(),
            c.bar_right.clone(),
        ],
    }
}
/// Alguna barra, la general o la de un monitor, lleva este módulo.
pub fn uses(c: &Config, m: Module) -> bool {
    let general = [&c.bar_left, &c.bar_center, &c.bar_right];
    let own = c
        .screens
        .iter()
        .flat_map(|s| [&s.left, &s.center, &s.right]);
    c.bar
        && general
            .into_iter()
            .chain(own)
            .flatten()
            .any(|id| id == m.id())
}
/// Suma el asistente al lado del logo a las barras que se armaron antes de que existiera. Quien
/// sacó el logo eligió qué quiere ver: a esa barra no se le agrega nada.
pub fn welcome_mind(c: &mut Config) {
    let general = [&mut c.bar_left, &mut c.bar_center, &mut c.bar_right];
    let own = c
        .screens
        .iter_mut()
        .map(|s| [&mut s.left, &mut s.center, &mut s.right]);
    for bar in std::iter::once(general).chain(own) {
        if bar.iter().any(|l| l.iter().any(|id| id == Mind.id())) {
            continue;
        }
        for list in bar {
            if let Some(i) = list.iter().position(|id| id == Start.id()) {
                list.insert(i + 1, Mind.id().into());
                break;
            }
        }
    }
}
/// Guarda en el monitor si tiene listas propias; si no, en las generales.
pub fn store(c: &mut Config, screen: &str, [left, center, right]: Lists) {
    if let Some(s) = c.screens.iter_mut().find(|s| s.id == screen) {
        (s.left, s.center, s.right) = (left, center, right)
    } else {
        (c.bar_left, c.bar_center, c.bar_right) = (left, center, right)
    }
}
/// Módulos reconocidos, en orden y sin repetir los que solo pueden estar una vez.
pub fn resolve(lists: &Lists) -> Vec<(usize, Module)> {
    let mut out: Vec<(usize, Module)> = vec![];
    for (zone, list) in lists.iter().enumerate() {
        for m in list.iter().filter_map(|id| Module::find(id)) {
            if m.repeats() || !out.iter().any(|(_, other)| *other == m) {
                out.push((zone, m))
            }
        }
    }
    out
}
/// Quita el módulo de todas las zonas o lo devuelve a su sitio de fábrica.
pub fn flip(lists: &mut Lists, m: Module) {
    if lists.iter().flatten().any(|id| id == m.id()) {
        for list in lists.iter_mut() {
            list.retain(|id| id != m.id())
        }
        return;
    }
    let zone = m.row().4;
    let order = |id: &str| TABLE.iter().position(|r| r.1 == id);
    let own = order(m.id());
    let list = &mut lists[zone];
    // Antes del primero que en fábrica va después.
    let at = list
        .iter()
        .position(|id| order(id) > own)
        .unwrap_or(list.len());
    list.insert(at, m.id().into())
}

/// Lo que pide un módulo: ancho ideal, mínimo y aire a cada lado.
#[derive(Clone, Copy, Debug)]
pub struct Want {
    pub zone: usize,
    pub module: Module,
    pub ideal: i32,
    pub min: i32,
    pub pad: i32,
}
/// Borde izquierdo y ancho.
pub type Spot = Option<(i32, i32)>;
struct Fit<'a> {
    wants: &'a [Want],
    size: Vec<Option<i32>>,
    width: i32,
    margin: i32,
    gap: i32,
    /// Hueco para la isla en el eje, y el primero del centro que queda a su derecha.
    hole: i32,
    split: usize,
}
impl Fit<'_> {
    /// Reparte el centro a los dos lados del hueco sin cambiar el orden: la primera mitad a la
    /// izquierda. Cuenta también los que ahora no se ven, así nadie salta de lado cuando empieza o
    /// termina la música.
    fn divide(&mut self) {
        let own = (0..self.wants.len()).filter(|&i| self.wants[i].zone == 1);
        let own: Vec<usize> = own.collect();
        let half = own.get(own.len().div_ceil(2));
        self.split = half.copied().unwrap_or(self.wants.len())
    }
    /// Lo que ocupa el centro a cada lado del hueco.
    fn sides(&self) -> [i32; 2] {
        let mut out = [0; 2];
        for (i, w) in self.zone(1) {
            out[usize::from(i >= self.split)] += w
        }
        out
    }
    fn zone(&self, zone: usize) -> impl DoubleEndedIterator<Item = (usize, i32)> + '_ {
        self.wants
            .iter()
            .enumerate()
            .filter(move |(_, w)| w.zone == zone)
            .filter_map(|(i, w)| self.size[i].map(|s| (i, s + 2 * w.pad)))
    }
    fn total(&self, zone: usize) -> i32 {
        self.zone(zone).map(|(_, w)| w).sum()
    }
    /// Lo que queda en el eje: las ventanas; sin ellas el reloj; si no, el grupo entero.
    fn anchor(&self) -> Option<usize> {
        [Windows, Clock].into_iter().find_map(|m| {
            self.zone(1)
                .map(|v| v.0)
                .find(|&i| self.wants[i].module == m)
        })
    }
    fn middle(&self) -> Option<(i32, i32)> {
        if self.hole > 0 {
            let [left, right] = self.sides();
            let from = (self.width - self.hole) / 2;
            return Some((from - left, from + self.hole + right));
        }
        let total = self.total(1);
        if total == 0 {
            return None;
        }
        let axis = self.width / 2;
        let start = match self.anchor() {
            Some(a) => {
                let before: i32 = self.zone(1).take_while(|v| v.0 != a).map(|v| v.1).sum();
                axis - (self.size[a].unwrap() / 2) - self.wants[a].pad - before
            }
            None => axis - total / 2,
        };
        Some((start, start + total))
    }
    /// Píxeles que sobran a cada lado del centro.
    fn over(&self) -> (i32, i32) {
        let space = |w: i32| if w > 0 { w + self.gap } else { 0 };
        let left = self.margin + space(self.total(0));
        let right = self.width - self.margin - space(self.total(2));
        match self.middle() {
            Some((from, to)) => (left - from, to - right),
            None => (left - right, left - right),
        }
    }
    fn fits(&self) -> bool {
        let (l, r) = self.over();
        l <= 0 && r <= 0
    }
    /// Cuánto tiene que ceder este módulo para resolver el exceso de su lado.
    fn need(&self, i: usize) -> i32 {
        let (l, r) = self.over();
        match self.wants[i].zone {
            0 => l,
            2 => r,
            // Con el hueco en el eje cada lado se arregla solo.
            _ if self.hole > 0 => [l, r][usize::from(i >= self.split)],
            _ => match self.anchor() {
                Some(a) if a == i => 2 * l.max(r),
                Some(a) => {
                    if i < a {
                        l
                    } else {
                        r
                    }
                }
                None => 2 * l.max(r),
            },
        }
    }
    fn spots(&self) -> Vec<Spot> {
        let mut out = vec![None; self.wants.len()];
        let mut place = |zone: usize, mut x: i32| {
            for (i, w) in self.zone(zone) {
                out[i] = Some((x + self.wants[i].pad, self.size[i].unwrap()));
                x += w
            }
        };
        place(0, self.margin);
        if let Some((from, _)) = self.middle() {
            place(1, from)
        }
        place(2, self.width - self.margin - self.total(2));
        if self.hole > 0 {
            let right = (0..out.len()).filter(|&i| self.wants[i].zone == 1 && i >= self.split);
            for i in right {
                if let Some(spot) = &mut out[i] {
                    spot.0 += self.hole
                }
            }
        }
        out
    }
}
/// Reparte el ancho, dejando libre en el medio lo que ocupa la isla. En una pantalla donde no
/// entra ni lo indispensable a los lados, la barra gana y no hay hueco.
pub fn arrange(
    wants: &[Want],
    width: i32,
    margin: i32,
    gap: i32,
    hole: i32,
    snap: &dyn Fn(usize, i32) -> i32,
) -> Vec<Spot> {
    share(wants, width, margin, gap, hole, snap)
        .or_else(|| share(wants, width, margin, gap, 0, snap))
        .unwrap_or_default()
}
/// `snap` lleva un ancho al mayor que ese módulo sabe dibujar sin pasarse.
fn share(
    wants: &[Want],
    width: i32,
    margin: i32,
    gap: i32,
    hole: i32,
    snap: &dyn Fn(usize, i32) -> i32,
) -> Option<Vec<Spot>> {
    let mut fit = Fit {
        wants,
        size: wants
            .iter()
            .map(|w| (w.ideal > 0).then_some(w.ideal))
            .collect(),
        width,
        margin,
        gap,
        hole,
        split: 0,
    };
    fit.divide();
    let mut steps: Vec<(u8, usize, bool)> = vec![];
    for (i, w) in wants.iter().enumerate().filter(|(_, w)| w.ideal > 0) {
        let (shrink, remove) = w.module.turns();
        if w.min < w.ideal {
            steps.push((shrink, i, false))
        }
        steps.extend(remove.map(|turn| (turn, i, true)));
    }
    steps.sort();
    for &(_, i, remove) in &steps {
        if fit.fits() {
            break;
        }
        let need = fit.need(i);
        let Some(size) = fit.size[i].filter(|_| need > 0) else {
            continue;
        };
        fit.size[i] = if remove {
            None
        } else {
            Some(snap(i, (size - need).max(wants[i].min)))
        }
    }
    // Quitar uno grande puede dejar sitio para otro que ya había cedido.
    let mut back: Vec<_> = (0..wants.len()).filter(|&i| wants[i].ideal > 0).collect();
    back.sort_by_key(|&i| std::cmp::Reverse(wants[i].module.turns().1.unwrap_or(u8::MAX)));
    for i in back {
        let old = fit.size[i];
        if old == Some(wants[i].ideal) || !fit.fits() {
            continue;
        }
        fit.size[i] = Some(wants[i].ideal);
        let need = fit.need(i);
        if need > 0 {
            let size = wants[i].ideal - need;
            fit.size[i] = (size >= wants[i].min).then(|| snap(i, size));
        }
        if !fit.fits() || fit.size[i] < old {
            fit.size[i] = old
        }
    }
    (hole == 0 || fit.fits()).then(|| fit.spots())
}
/// Posición intermedia entre dos repartos. No cambia el orden, así que nada se pisa.
/// Un módulo que solo está en el segundo crece desde el hueco donde va a quedar.
pub fn blend(
    wants: &[Want],
    from: &[Spot],
    to: &[Spot],
    t: f32,
    (width, margin): (i32, i32),
) -> Vec<Spot> {
    let mix = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t).round() as i32;
    let hole = |i: usize| {
        let zone = wants[i].zone;
        let same = |n: &usize| wants[*n].zone == zone;
        let before = (0..i).rev().filter(same).find_map(|n| {
            let (x, w) = from[n]?;
            Some(x + w + wants[n].pad)
        });
        let after = || {
            (i + 1..wants.len()).filter(same).find_map(|n| {
                let (x, _) = from[n]?;
                Some(x - wants[n].pad)
            })
        };
        before
            .or_else(after)
            .unwrap_or([margin, width / 2, width - margin][zone])
    };
    (0..wants.len())
        .map(|i| {
            let (l, w) = to[i]?;
            let (x, old) = from[i].unwrap_or_else(|| (hole(i), 0));
            let (start, end) = (mix(x, l), mix(x + old, l + w));
            Some((start, end - start))
        })
        .collect()
}
#[cfg(test)]
pub fn shuffled(seed: &mut u32) -> Lists {
    let mut next = |n: usize| {
        // Congruencial lineal: siempre la misma secuencia en todas las máquinas.
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 16) as usize % n
    };
    let mut ids: Vec<String> = all().map(|m| m.id().to_owned()).collect();
    ids.push("separador".into());
    ids.push("inventado".into());
    let mut out = Lists::default();
    while !ids.is_empty() {
        let id = ids.remove(next(ids.len()));
        out[next(3)].push(id)
    }
    out
}
#[test]
fn identifiers() {
    for m in all() {
        assert_eq!(Module::find(m.id()), Some(m));
        assert!(!m.name().is_empty() && m.icon().chars().count() == 1);
    }
    let lists = [left(), center(), right()];
    assert_eq!(
        lists[0],
        ["inicio", "asistente", "buscar", "sistema", "titulo"]
    );
    assert_eq!(lists[1], ["musica", "ventanas", "reloj"]);
    assert_eq!(
        lists[2],
        ["idioma", "red", "sonido", "bateria", "usb", "procesos", "bandeja", "ajustes"]
    );
    let mut changed = lists.clone();
    flip(&mut changed, Sound);
    assert!(!changed[2].contains(&"sonido".to_owned()));
    flip(&mut changed, Sound);
    assert_eq!(changed, lists);
    let twice = [
        vec!["reloj".into(), "nada".into()],
        vec!["reloj".into(), "separador".into(), "separador".into()],
        vec![],
    ];
    assert_eq!(resolve(&twice), [(0, Clock), (1, Rule), (1, Rule)]);
}
#[test]
fn the_assistant_joins_older_bars() {
    let words = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let mut c = Config::factory();
    let mine = Screen {
        id: "a".into(),
        left: words(&["titulo"]),
        center: words(&["reloj", "inicio"]),
        right: vec![],
    };
    let bare = Screen {
        id: "b".into(),
        left: words(&["titulo"]),
        center: vec![],
        right: words(&["ajustes"]),
    };
    c.screens = vec![mine, bare.clone()];
    c.bar_left = words(&["inicio", "buscar"]);
    welcome_mind(&mut c);
    assert_eq!(c.bar_left, ["inicio", "asistente", "buscar"]);
    assert_eq!(c.screens[0].center, ["reloj", "inicio", "asistente"]);
    assert_eq!(c.screens[1], bare);
    // Otra vez no suma otro, tampoco si la persona lo llevó a otro lado.
    let once = c.clone();
    welcome_mind(&mut c);
    assert_eq!(c, once);
    c.bar_left = words(&["inicio"]);
    c.bar_right = words(&["asistente"]);
    let moved = c.clone();
    welcome_mind(&mut c);
    assert_eq!(c, moved);
}
#[test]
fn sharing_the_width() {
    let want = |zone, module, ideal, min| Want {
        zone,
        module,
        ideal,
        min,
        pad: 4,
    };
    let wants = [
        want(0, Title, 280, 70),
        want(1, Music, 200, 60),
        want(1, Windows, 260, 34),
        want(1, Clock, 150, 60),
        want(2, Battery, 60, 26),
        want(2, Settings, 26, 26),
    ];
    let free = |_: usize, w: i32| w;
    for width in [320, 480, 640, 900, 1280, 3840] {
        let spots = arrange(&wants, width, 6, 8, 0, &free);
        // Ajustes y reloj siguen a cualquier ancho.
        assert!(spots[3].is_some() && spots[5].is_some(), "{width}");
        let axis = spots[2].or(spots[3]).unwrap();
        assert!((axis.0 + axis.1 / 2 - width / 2).abs() <= 1, "{width}");
        let mut row: Vec<_> = spots.iter().flatten().collect();
        row.sort();
        assert!(row.windows(2).all(|v| v[0].0 + v[0].1 <= v[1].0), "{width}");
        assert!(row[0].0 >= 0 && row.last().map(|v| v.0 + v.1) <= Some(width));
        // El título sale antes que la música y la música antes que las ventanas.
        assert!(spots[1].is_some() || spots[0].is_none(), "{width}");
        assert!(spots[2].is_some() || spots[1].is_none(), "{width}");
    }
    // Con la isla en el medio nadie entra en su hueco, y el centro queda a los dos lados.
    for width in [320, 900, 1280, 1920, 3840] {
        let hole = 260;
        let spots = arrange(&wants, width, 6, 8, hole, &free);
        assert!(spots[3].is_some() && spots[5].is_some(), "{width}");
        let mut row: Vec<_> = spots.iter().flatten().collect();
        row.sort();
        assert!(row.windows(2).all(|v| v[0].0 + v[0].1 <= v[1].0), "{width}");
        if width >= 900 {
            let [from, to] = [(width - hole) / 2, (width + hole) / 2];
            assert!(
                row.iter().all(|(x, w)| x + w <= from || *x >= to),
                "{width}"
            );
            let clock = spots[3].unwrap();
            assert!(
                clock.0 >= to && spots[2].is_none_or(|v| v.0 + v.1 <= from),
                "{width}"
            )
        }
    }
    let wide = arrange(&wants, 3840, 6, 8, 0, &free);
    assert!(wide
        .iter()
        .zip(&wants)
        .all(|(s, w)| s.unwrap().1 == w.ideal));
    // La música entra desde su hueco y nadie se pisa por el camino.
    for width in [900, 1280, 1920] {
        let mut quiet = wants;
        quiet[1].ideal = 0;
        let (from, to) = (
            arrange(&quiet, width, 6, 8, 0, &free),
            arrange(&wants, width, 6, 8, 0, &free),
        );
        assert!(from[1].is_none() && to[1].is_some());
        for step in 0..=10 {
            let t = step as f32 / 10.;
            let now = blend(&wants, &from, &to, t, (width, 6));
            let row: Vec<_> = now.iter().flatten().collect();
            assert!(row.windows(2).all(|v| v[0].0 + v[0].1 <= v[1].0), "{t}");
            assert_eq!(now[2], to[2]);
        }
        assert_eq!(blend(&wants, &from, &to, 1., (width, 6)), to);
    }
}
