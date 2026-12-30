use crate::{
    draw::{Cache, Canvas},
    extras::{self, Face},
    menu::Side,
    shell::Entry,
    theme::{alpha, wave, Config, Material, Theme},
};
use windows_sys::Win32::Foundation::RECT;

pub fn time() -> String {
    let t = crate::system::now();
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}
/// Borde de la pantalla donde vive el dock.
///
/// Todo se calcula como si estuviera abajo: a lo largo del borde y a través, creciendo hacia él.
/// `out` y `flat` son la única conversión con lo que se ve.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Edge {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}
impl Edge {
    /// Arriba está la barra: con ella a la vista, el dock vuelve abajo.
    pub fn of(c: &Config) -> Self {
        match c.dock_edge.as_str() {
            "left" => Self::Left,
            "right" => Self::Right,
            "top" if !c.bar => Self::Top,
            _ => Self::Bottom,
        }
    }
    pub fn tall(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
    /// De «a lo largo, a través» a x, y. `deep` es la profundidad del lienzo, o 0 en la pantalla.
    pub fn out(self, [a, c, long, wide]: [i32; 4], deep: i32) -> [i32; 4] {
        match self {
            Self::Bottom => [a, c, long, wide],
            Self::Top => [a, deep - c - wide, long, wide],
            Self::Right => [c, a, wide, long],
            Self::Left => [deep - c - wide, a, wide, long],
        }
    }
    /// La inversa de `out`. Un punto es un rectángulo de 1 × 1.
    pub fn flat(self, [x, y, w, h]: [i32; 4], deep: i32) -> [i32; 4] {
        match self {
            Self::Bottom => [x, y, w, h],
            Self::Top => [x, deep - y - h, w, h],
            Self::Right => [y, x, h, w],
            Self::Left => [y, deep - x - w, h, w],
        }
    }
    pub fn flat_rect(self, r: RECT) -> RECT {
        let size = [r.right - r.left, r.bottom - r.top];
        let [a, c, long, wide] = self.flat([r.left, r.top, size[0], size[1]], 0);
        RECT {
            left: a,
            top: c,
            right: a + long,
            bottom: c + wide,
        }
    }
    /// Desplazamiento de `v` píxeles hacia afuera de la pantalla.
    pub fn push(self, v: i32) -> [i32; 2] {
        match self {
            Self::Bottom => [0, v],
            Self::Top => [0, -v],
            Self::Left => [-v, 0],
            Self::Right => [v, 0],
        }
    }
    /// Hacia dónde se abren los menús: el centro de la pantalla.
    pub fn inward(self) -> Side {
        match self {
            Self::Bottom => Side::Above,
            Self::Top => Side::Below,
            Self::Left => Side::Right,
            Self::Right => Side::Left,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Logo,
    App(usize),
    Clock,
    None,
}
#[derive(Default)]
pub struct Motion {
    pub attention: std::collections::HashSet<crate::shell::WindowId>,
    /// Avisos por aplicación.
    pub counts: std::collections::HashMap<String, usize>,
    pub zooms: Vec<f32>,
    pub offset: usize,
    /// Control elegido con el teclado.
    pub focus: Option<Hit>,
    pub hover: Option<f32>,
    /// Ancho relativo de cada aplicación de la lista. Lo que falta vale 1.
    pub grow: Vec<f32>,
    /// Rebote breve de la aplicación que se acaba de abrir.
    pub hop: Option<(String, f32)>,
    /// Cuáles de la lista son separadores: ocupan menos y no se amplían.
    pub slim: Vec<bool>,
    /// Nombre de la Papelera con lo que tiene.
    pub bin: Option<String>,
    /// Lo que está en marcha, bajo la hora: símbolos y texto.
    pub under: Option<(String, String)>,
}
impl Motion {
    /// Conserva el avance de lo que ya estaba y hace crecer lo recién llegado.
    pub fn arrive(&mut self, old: &[Entry], new: &[Entry], animate: bool) {
        let id = |a: &Entry| (a.path.clone(), a.windows.first().map(|w| w.id));
        let same = |a: &Entry, b: &Entry| a.path == b.path && (a.pinned || id(a) == id(b));
        self.grow = new
            .iter()
            .map(|a| match old.iter().position(|b| same(a, b)) {
                Some(i) => self.grow.get(i).copied().unwrap_or(1.),
                None if animate && !old.iter().any(|b| b.path == a.path) => 0.,
                None => 1.,
            })
            .collect();
    }
    fn slim(&self, i: usize) -> bool {
        self.slim.get(i + self.offset) == Some(&true)
    }
    fn width(&self, i: usize) -> f32 {
        self.grow.get(i + self.offset).copied().unwrap_or(1.)
    }
    fn lift(&self, key: &str, size: i32) -> i32 {
        self.hop
            .as_ref()
            .filter(|(k, _)| k == key)
            .map_or(0, |(_, t)| {
                // Dos saltos, el segundo más bajo.
                let wave = (t * std::f32::consts::TAU).sin().abs() * (1. - t);
                (wave * size as f32 * 0.42).round() as i32
            })
    }
    /// Avanza crecimiento y rebote. Devuelve si todavía hay movimiento.
    pub fn settle(&mut self, dt: f32) -> bool {
        for g in &mut self.grow {
            *g += (1. - *g) * (1. - (-dt * 18.).exp());
            if *g > 0.985 {
                *g = 1.
            }
        }
        if let Some((_, t)) = &mut self.hop {
            *t += dt / 0.46;
            if *t >= 1. {
                self.hop = None
            }
        }
        self.hop.is_some() || self.grow.iter().any(|g| *g < 1.)
    }
}
/// Lo más juntos que quedan los iconos cuando no hay lugar.
const TIGHT: i32 = 3;
pub struct Layout {
    /// Medidas de la ventana en la pantalla.
    pub width: i32,
    pub height: i32,
    pub edge: Edge,
    /// Las mismas medidas a lo largo del borde y a través.
    pub long: i32,
    pub deep: i32,
    pub size: i32,
    pub step: i32,
    pub count: usize,
    pad: i32,
    clock: i32,
    base: i32,
    /// Lo que los separadores dejan de ocupar.
    trim: i32,
    /// No entró del tamaño pedido.
    short: bool,
    spread: f32,
    zoom: f32,
    scale: f32,
}
impl Layout {
    pub fn new(c: &Config, n: usize, available: i32, scale: f32) -> Self {
        let px = |v: i32| (v as f32 * scale).round() as i32;
        // El aire acompaña al icono: un dock pequeño también tiene que verse fino.
        let auto = c.dock_pad <= crate::knob::AUTO_PAD;
        let mut pad = px(if auto {
            (c.size * 2 / 9).clamp(5, 12)
        } else {
            c.dock_pad
        });
        let edge = Edge::of(c);
        // De costado la hora va en dos líneas.
        let clock = match (c.clock, edge.tall()) {
            (false, _) => 0,
            (_, true) => px((48. * c.text()).round() as i32),
            _ => px((78. * c.text()).round() as i32),
        };
        let mut room = available - pad * 5 - clock;
        let zoom = c.zoom;
        let extra = (zoom - 1.) * (c.spread + 0.25);
        let (wanted, spots) = (px(c.size), n as f32 + 1. + extra);
        // Con muchos iconos primero se juntan y recién después se achican: si no, elegir otro
        // tamaño no se notaría.
        let fit = |room: i32| {
            if c.touch {
                return (px(c.gap), px(c.size.max(48)));
            }
            let left = (room as f32 - wanted as f32 * spots) / n.max(1) as f32;
            let gap = (left as i32).clamp(px(c.gap).min(px(TIGHT)), px(c.gap));
            let most = ((room - n as i32 * gap) as f32 / spots) as i32;
            (gap, wanted.min(most.max(px(18))))
        };
        let (mut gap, mut size) = fit(room);
        if size < wanted && auto {
            // Si no entra, el aire también cede: pedir más grande nunca lo deja más chico.
            pad = px(5);
            room = available - pad * 5 - clock;
            (gap, size) = fit(room)
        }
        let step = size + gap;
        let reserve = (size as f32 * extra).ceil() as i32;
        let count = n.min(((room - size - reserve) / step).max(1) as usize);
        let base = pad * 3 + size + clock + step * count as i32;
        // Lugar para el nombre: encima del icono o, de costado, a lo ancho.
        let label = if edge.tall() {
            px(300).max(pad * 2 + px(280))
        } else {
            px(80).max(pad * 2 + px(51))
        };
        let long = (base + reserve + pad * 2).min(available);
        let deep = (size as f32 * zoom).ceil() as i32 + label;
        let [_, _, width, height] = edge.out([0, 0, long, deep], deep);
        Self {
            width,
            height,
            edge,
            long,
            deep,
            size,
            step,
            count,
            pad,
            clock,
            base,
            trim: 0,
            short: size < wanted,
            spread: c.spread,
            zoom,
            scale,
        }
    }
    /// Tamaño al que tuvo que achicarse para entrar, en las medidas de la configuración.
    pub fn squeezed(&self) -> Option<i32> {
        self.short
            .then(|| (self.size as f32 / self.scale).round() as i32)
    }
    fn thin(&self) -> i32 {
        self.step * 2 / 5
    }
    /// Cuenta los separadores que se ven.
    pub fn trim(&mut self, m: &Motion) {
        let slim = (0..self.count).filter(|i| m.slim(*i)).count() as i32;
        self.trim = slim * (self.step - self.thin())
    }
    /// Lo que mide el fondo a través, sin contar cuántas aplicaciones hay: no cambia al abrir otra.
    pub fn thickness(c: &Config, scale: f32) -> i32 {
        Self::new(c, 0, i32::MAX / 4, scale).travel()
    }
    pub fn tick(&self, m: &mut Motion, c: &Config, dt: f32) -> bool {
        m.zooms.resize(self.count, 0.);
        let mut moving = false;
        for (i, z) in m.zooms.iter_mut().enumerate() {
            let goal = m.hover.map_or(0., |x| wave(x - i as f32, self.spread));
            if !c.motion || (goal - *z).abs() < 0.004 {
                *z = goal
            } else {
                *z += (goal - *z) * (1. - (-dt * 26.).exp());
                moving = true
            }
        }
        moving
    }
    /// Aire transparente bajo el fondo. Con distancia 0 el dock toca el borde.
    pub fn sink(&self) -> i32 {
        self.pad
    }
    /// Fondo en reposo dentro de la ventana. Es el sitio que otra aplicación puede tapar.
    pub fn rest(&self) -> RECT {
        let long = self.base - self.trim;
        let area = [
            (self.long - long) / 2,
            self.deep - self.pad - self.travel(),
            long,
            self.travel(),
        ];
        let [x, y, w, h] = self.edge.out(area, self.deep);
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }
    /// Lugar de un control dentro de la ventana, con la ampliación de este cuadro. A través ocupa
    /// todo el fondo en reposo.
    pub fn slot(&self, m: &Motion, hit: Hit) -> Option<[i32; 4]> {
        let (a, long) = self.along(m, hit)?;
        let c = self.deep - self.pad - self.travel();
        Some(self.edge.out([a, c, long, self.travel()], self.deep))
    }
    /// Comienzo y largo de un control.
    fn along(&self, m: &Motion, hit: Hit) -> Option<(i32, i32)> {
        let tiles = self.tiles(m);
        let left = (self.long - self.span(&tiles)) / 2;
        let first = left + self.pad * 2 + self.size;
        match hit {
            Hit::Logo => Some((left + self.pad, self.size)),
            Hit::App(i) => {
                let i = i.checked_sub(m.offset).filter(|i| *i < tiles.len())?;
                let before: i32 = tiles[..i].iter().map(|t| t.1).sum();
                Some((first + before, tiles[i].1))
            }
            Hit::Clock => {
                let all: i32 = tiles.iter().map(|t| t.1).sum();
                Some((first + all, self.clock))
            }
            Hit::None => None,
        }
    }
    /// Fondo del dock en este cuadro y su radio.
    pub fn back(&self, m: &Motion, c: &Config) -> ([i32; 4], i32) {
        let (area, r) = self.board(m, c);
        (self.edge.out(area, self.deep), r)
    }
    fn board(&self, m: &Motion, c: &Config) -> ([i32; 4], i32) {
        let w = self.span(&self.tiles(m));
        let h = self.travel();
        let r = if c.style == "material" && c.theme.is_empty() {
            h / 2
        } else {
            (c.radius as f32 * self.scale).round() as i32
        };
        ([(self.long - w) / 2, self.deep - self.pad - h, w, h], r)
    }
    /// Recorrido de entrada y salida.
    pub fn travel(&self) -> i32 {
        self.size + self.pad * 2
    }
    fn tiles(&self, m: &Motion) -> Vec<(i32, i32)> {
        self.sizes(m)
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let g = m.width(i);
                let (s, tile) = if m.slim(i) {
                    (self.size, self.thin())
                } else {
                    (s, s + self.step - self.size)
                };
                (
                    (s as f32 * g).round() as i32,
                    (tile as f32 * g).round() as i32,
                )
            })
            .collect()
    }
    fn span(&self, tiles: &[(i32, i32)]) -> i32 {
        self.base + tiles.iter().map(|(_, w)| w - self.step).sum::<i32>()
    }
    fn sizes(&self, m: &Motion) -> Vec<i32> {
        m.zooms
            .iter()
            .map(|z| (self.size as f32 * (1. + (self.zoom - 1.) * z)).round() as i32)
            .collect()
    }
    pub fn hit(&self, m: &Motion, x: i32, y: i32) -> (Hit, Option<f32>) {
        let [x, y, ..] = self.edge.flat([x, y, 1, 1], self.deep);
        let tiles = self.tiles(m);
        let w = self.span(&tiles);
        let left = (self.long - w) / 2;
        if x < left || x > left + w || y >= self.deep - 3 {
            return (Hit::None, None);
        }
        let mut start = left + self.pad * 2 + self.size;
        let bottom = self.deep - self.pad * 2;
        if x < start && y >= bottom - self.size - self.pad {
            return (Hit::Logo, None);
        }
        for (i, &(s, width)) in tiles.iter().enumerate() {
            if (start..start + width).contains(&x) && y >= bottom - s - self.pad {
                let t = i as f32 + (x - start) as f32 / width as f32 - 0.5;
                return (Hit::App(i + m.offset), Some(t));
            }
            start += width;
        }
        if self.clock > 0 && x >= start && y >= bottom - self.size - self.pad {
            return (Hit::Clock, None);
        }
        (Hit::None, None)
    }
    /// Extremos y separador: lo que queda del fondo entre controles, para su menú.
    pub fn rim(&self, m: &Motion, x: i32, y: i32) -> bool {
        let [x, y, ..] = self.edge.flat([x, y, 1, 1], self.deep);
        let w = self.span(&self.tiles(m));
        let left = (self.long - w) / 2;
        let bottom = self.deep - self.pad;
        let ends = [left, left + self.pad + self.size, left + w - self.pad];
        (bottom - self.travel()..bottom).contains(&y)
            && ends.iter().any(|a| (*a..a + self.pad).contains(&x))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        b: &Canvas,
        cache: &mut Cache,
        m: &Motion,
        apps: &[Entry],
        c: &Config,
        t: &Theme,
        active: isize,
        invalid: bool,
    ) {
        b.clear();
        let tiles = self.tiles(m);
        let px = |v: i32| (v as f32 * self.scale).round() as i32;
        let p = self.pad;
        let bottom = self.deep - p * 2;
        let place = |area| self.edge.out(area, self.deep);
        let fill = |area, r, col| {
            let [x, y, w, h] = place(area);
            b.rect(x, y, w, h, r, col)
        };
        let (board, r) = self.board(m, c);
        let back = place(board);
        let col = if t.glass || t.contrast {
            t.bar
        } else {
            alpha(t.bg, c.opacity)
        };
        b.pane(back, r, col, t, self.scale);
        if c.style == "glass" && !t.glass && !t.contrast && t.material == Material::Plain {
            let [x, y, w, h] = back;
            let (w, h) = if self.edge.tall() {
                (w / 2, h - 2)
            } else {
                (w - 2, h / 2)
            };
            b.rect(x + 1, y + 1, w, h, r, alpha(t.fg, 0.04));
        }
        let s = self.size;
        let [x, ..] = board;
        let [fx, fy, ..] = place([x + p, bottom - s, s, s]);
        let (cx, cy) = (fx + s / 2, fy + s - s / 2);
        let side = s * 23 / 25;
        let corner = (s - side) / 2;
        crate::brand::mark(b, [fx + corner, fy + corner, side], t.accent);
        if invalid {
            b.text(
                "!",
                [cx, cy - s / 2, s / 2, s / 2],
                px(15),
                t.alert,
                true,
                true,
            )
        }
        let mut start = x + p * 2 + s;
        fill([start - p / 2, bottom - s + 4, 1, s - 8], 0, t.edge);
        let mut label = None;
        for (i, (sz, tile)) in tiles.iter().enumerate() {
            let Some(a) = apps.get(i + m.offset) else {
                break;
            };
            let mid = start + tile / 2;
            let is_active = a.windows.iter().any(|w| w.id.hwnd == active);
            let top = bottom - sz - (m.zooms[i] * px(5) as f32) as i32 - m.lift(&a.key, s);
            if c.style == "material" && is_active {
                fill([mid - sz / 2 - 3, top - 3, sz + 6, sz + 6], sz / 3, t.tile);
            }
            let [ix, iy, ..] = place([mid - sz / 2, top, *sz, *sz]);
            let face = extras::face(&a.path);
            match &face {
                None => b.icon(cache, &a.path, &a.name, ix, iy, *sz),
                Some(Face::Icon(path)) => b.icon(cache, path, &a.name, ix, iy, *sz),
                Some(Face::Glyph(icon)) if !matches!(c.icon_style.as_str(), "original" | "") => {
                    let path = format!("{}{icon}", crate::plates::GLYPH);
                    b.icon(cache, &path, &a.name, ix, iy, *sz)
                }
                Some(Face::Glyph(icon)) => {
                    b.rect(ix, iy, *sz, *sz, sz / 4, t.tile);
                    b.glyph(icon, [ix, iy, *sz, *sz], sz * 9 / 20, t.fg)
                }
                Some(Face::Line) => fill([mid, bottom - s + 4, 1, s - 8], 0, t.edge),
            }
            if let Some(n) = m.counts.get(&a.key) {
                let text = if *n > 99 { "99+".into() } else { n.to_string() };
                let (high, size) = (px(17), px(11));
                let wide = (b.measure(&text, size, true) + px(8)).max(high);
                let area = [ix + sz - wide * 2 / 3, iy - px(2), wide, high];
                b.rect(area[0], area[1], wide, high, high / 2, t.accent);
                b.text(&text, area, size, t.bg, true, true)
            } else if a.windows.iter().any(|w| m.attention.contains(&w.id)) {
                let ix = ix + sz / 2 * 2 - px(11);
                b.rect(ix, iy, px(12), px(12), px(6), t.accent);
            }
            if !a.windows.is_empty() {
                let len = px(if is_active {
                    c.dot_size * 7 / 2
                } else if a.windows.len() > 1 {
                    c.dot_size * 2
                } else {
                    c.dot_size
                });
                let dot = px(c.dot_size);
                fill(
                    // Centrado en el relleno, por grande que sea.
                    [mid - len / 2, bottom + (p - dot).max(0) / 2, len, dot],
                    dot / 2,
                    if is_active {
                        t.accent
                    } else if a.windows.iter().all(|w| w.minimized) {
                        t.edge
                    } else {
                        t.muted
                    },
                );
            }
            let named = face != Some(Face::Line);
            if named && m.hover.is_some_and(|v| (v - i as f32).abs() <= 0.5) {
                let name = if a.path == extras::BIN {
                    m.bin.as_ref().unwrap_or(&a.name)
                } else if !c.group_windows {
                    a.windows.first().map_or(&a.name, |w| &w.title)
                } else {
                    &a.name
                };
                // Es la cantidad de avisos, no la insignia de la aplicación: se la nombra así.
                let name = match m.counts.get(&a.key) {
                    Some(1) => say!("{name} · 1 aviso", "{name} · 1 notification"),
                    Some(n) => say!("{name} · {n} avisos", "{name} · {n} notifications"),
                    None => name.clone(),
                };
                label = Some((mid, top, name))
            }
            start += tile;
        }
        if self.clock > 0 {
            let area = place([start + p / 2, bottom - s, self.clock - p / 2, s]);
            let [x, y, w, h] = area;
            b.rect(x, y, w, h, s / 2, t.tile);
            let size = (px(15) as f32 * c.text()) as i32;
            let now = time();
            let split = now.split_once(':').filter(|_| self.edge.tall());
            match split {
                _ if m.under.is_some() => self.busy(b, t, c, area, &now, m),
                Some((hour, minute)) => {
                    // Un dock angosto achica la hora antes que partirla.
                    let wide = b.measure("00", size, true).max(1);
                    let size = size.min(size * (w - 4) / wide);
                    let line = size * 6 / 5;
                    let y = y + h / 2 - line;
                    b.text(hour, [x, y, w, line], size, t.fg, true, true);
                    b.text(minute, [x, y + line, w, line], size, t.fg, true, true);
                }
                None => b.text(&now, area, size, t.fg, true, true),
            }
        }
        if let Some([x, y, w, h]) = m.focus.and_then(|f| self.slot(m, f)) {
            let r = (h.min(w) / 3).min((c.radius as f32 * self.scale) as i32);
            b.stroke([x, y, w, h], r, px(2) as f32, t.accent)
        }
        self.charms(b, m, c, t);
        crate::uia::touch(crate::uia::DOCK);
        if let Some((mid, top, name)) = label {
            let size = (px(13) as f32 * c.text()) as i32;
            let wide = b.measure(&name, size, false) + px(20);
            let (high, gap) = (px(31), px(44) - px(31));
            let area = if self.edge.tall() {
                let width = wide.clamp(px(64), px(260));
                let a = (mid - high / 2).clamp(0, (self.long - high).max(0));
                place([a, top - gap - width, high, width])
            } else {
                let width = wide.clamp(px(64), px(260).min(b.w));
                let left = (mid - width / 2).clamp(0, b.w - width);
                place([left, top - gap - high, width, high])
            };
            let [left, y, width, high] = area;
            b.pane(area, px(t.inner), t.bg | 0xff00_0000, t, self.scale);
            b.text(
                &name,
                [left + 4, y, width - 8, high],
                size,
                t.fg,
                false,
                true,
            );
        }
    }
}
impl Layout {
    /// El adorno del tema en las dos puntas, montado sobre el borde.
    fn charms(&self, b: &Canvas, m: &Motion, c: &Config, t: &Theme) {
        let ([x, y, w, h], r) = self.board(m, c);
        let side = (15. * self.scale).min(h as f32 * 0.5);
        // La esquina redondeada se corta a 45 grados: ahí pasa el borde.
        let inset = r.min(h / 2).min(w / 2) as f32 * 0.293;
        for (end, turn) in [(0, -24.), (1, 24.)] {
            let along = if end == 0 {
                x as f32 + inset
            } else {
                (x + w) as f32 - inset
            };
            let along = along.clamp(side * 0.6, self.long as f32 - side * 0.6);
            let across = (y as f32 + inset).max(side * 0.6);
            let [px, py, ..] = self
                .edge
                .out([along as i32, across as i32, 1, 1], self.deep);
            t.charm.draw(b, [px as f32, py as f32], side, turn, t)
        }
    }
    /// La hora y, debajo, lo que está en marcha.
    fn busy(&self, b: &Canvas, t: &Theme, c: &Config, area: [i32; 4], now: &str, m: &Motion) {
        let Some((icons, text)) = &m.under else {
            return;
        };
        let [x, y, w, h] = area;
        let px = |v: i32| (v as f32 * self.scale * c.text()).round() as i32;
        let fit = |size: i32, wide: i32, room: i32| {
            if wide > room {
                (size * room / wide).max(1)
            } else {
                size
            }
        };
        let size = px(14);
        let size = fit(size, b.measure(now, size, true), w - px(6));
        // Un símbolo ocupa su cuerpo y un poco de aire.
        let cell = |size: i32| size * 6 / 5;
        let signs = |size: i32| icons.chars().count() as i32 * cell(size);
        let words = |size: i32| match text.as_str() {
            "" => 0,
            text => b.measure(text, size, true),
        };
        // En un dock vertical no entran al lado: van en dos renglones.
        let stack = self.edge.tall() && !text.is_empty();
        let wide = |size: i32| {
            if stack {
                signs(size).max(words(size))
            } else {
                signs(size) + words(size)
            }
        };
        let small = px(11);
        let small = fit(small, wide(small), w - px(8));
        let (line, last) = (size * 6 / 5, small * 6 / 5);
        let rows = if stack { 2 } else { 1 };
        let top = y + (h - line - rows * last) / 2;
        b.text(now, [x, top, w, line], size, t.fg, true, true);
        let row = if stack { signs(small) } else { wide(small) };
        let mut left = x + (w - row) / 2;
        for icon in icons.chars() {
            let area = [left, top + line, cell(small), last];
            b.glyph(&icon.to_string(), area, small, t.accent);
            left += cell(small)
        }
        let area = if stack {
            [x, top + line + last, w, last]
        } else {
            [left, top + line, x + w - left, last]
        };
        b.text(text, area, small, t.fg, true, stack)
    }
}
#[cfg(test)]
impl Layout {
    /// Un píxel a lo largo y a través, donde se ve.
    fn pixel(&self, a: i32, c: i32) -> (i32, i32) {
        let [x, y, ..] = self.edge.out([a, c, 1, 1], self.deep);
        (x, y)
    }
}
/// La misma configuración en cada borde.
#[cfg(test)]
fn edges(c: &Config) -> [Config; 4] {
    ["bottom", "top", "left", "right"].map(|edge| {
        let mut c = c.clone();
        (c.dock_edge, c.bar) = (edge.into(), false);
        c
    })
}
#[test]
fn edges_convert_both_ways() {
    for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
        for deep in [0, 340] {
            for area in [[3, 7, 100, 20], [-1920, -40, 1, 1]] {
                assert_eq!(edge.flat(edge.out(area, deep), deep), area);
            }
        }
        // Hacia el borde es siempre hacia afuera de la pantalla.
        let screen = RECT {
            left: -1920,
            top: 40,
            right: 0,
            bottom: 1120,
        };
        let f = edge.flat_rect(screen);
        let [x, y, ..] = edge.out([f.left + 5, f.bottom - 1, 1, 1], 0);
        let [dx, dy] = edge.push(1);
        assert!(x >= screen.left && x < screen.right && y >= screen.top && y < screen.bottom);
        let (x, y) = (x + dx, y + dy);
        assert!(x < screen.left || x >= screen.right || y < screen.top || y >= screen.bottom);
    }
    let mut c = Config::factory();
    (c.dock_edge, c.bar) = ("top".into(), true);
    assert_eq!(Edge::of(&c), Edge::Bottom);
}
#[test]
fn every_edge_draws_inside() {
    crate::draw::init();
    let mut c = Config::factory();
    c.clock = true;
    let apps: Vec<Entry> = (0..9)
        .map(|i| Entry {
            name: format!("Una aplicación de nombre largo, la número {i}"),
            path: format!("veil:{i}"),
            key: i.to_string(),
            ..Default::default()
        })
        .collect();
    for (zoom, pad) in [(1., 3), (2.4, 24)] {
        (c.zoom, c.dock_pad) = (zoom, pad);
        let sizes = [1., 1.25, 1.5, 2.];
        let all = edges(&c)
            .into_iter()
            .flat_map(|c| sizes.map(|s| (c.clone(), s)));
        for (c, scale) in all {
            let t = Theme::with(&c, "", true);
            let l = Layout::new(&c, apps.len(), (1040. * scale) as i32, scale);
            let b = Canvas::new(l.width, l.height);
            for i in [0, 8] {
                let mut m = Motion {
                    hover: Some(i as f32),
                    ..Default::default()
                };
                l.tick(&mut m, &c, 1.);
                l.paint(&b, &mut Cache::default(), &m, &apps, &c, &t, 0, false);
                let ([x, y, w, h], _) = l.back(&m, &c);
                assert!(x >= 0 && y >= 0 && x + w <= b.w && y + h <= b.h);
                assert!(b.pixel(x + w / 2, y + h / 2) >> 24 > 100);
                // El nombre sale hacia el centro de la pantalla y entra entero: su marco no toca
                // el borde del lienzo.
                let far: Vec<u32> = (0..l.long)
                    .map(|a| l.pixel(a, 0))
                    .map(|(x, y)| b.pixel(x, y))
                    .collect();
                assert!(far.iter().all(|p| *p == 0), "{:?} {zoom} {i}", l.edge);
                let (mid, long) = l.along(&m, Hit::App(i)).unwrap();
                let top = l.deep - l.pad * 2 - (l.size as f32 * c.zoom) as i32;
                let (x, y) = l.pixel(mid + long / 2, top - (28. * scale) as i32);
                assert!(b.pixel(x, y) >> 24 > 100, "{:?} sin nombre", l.edge);
            }
        }
    }
}
#[test]
fn background_has_its_own_place() {
    let mut c = Config::factory();
    for (clock, touch) in [(true, false), (false, false), (true, true)] {
        (c.clock, c.touch) = (clock, touch);
        for c in edges(&c) {
            let l = Layout::new(&c, 6, 1800, 1.25);
            let mut m = Motion::default();
            l.tick(&mut m, &c, 1.);
            let r = l.rest();
            let area = [r.left, r.top, r.right - r.left, r.bottom - r.top];
            let [left, _, long, _] = l.edge.flat(area, l.deep);
            let level = l.deep - l.pad * 2 - l.size / 2;
            for a in [left, left + l.pad + l.size + l.pad / 2, left + long - 1] {
                let (x, y) = l.pixel(a, level);
                assert!(l.rim(&m, x, y), "{:?} {a}", l.edge)
            }
            // El centro de cada control sigue siendo del control.
            for hit in (0..6).map(Hit::App).chain([Hit::Logo, Hit::Clock]) {
                if hit == Hit::Clock && !clock {
                    continue;
                }
                let [x, y, w, h] = l.slot(&m, hit).unwrap();
                assert!(!l.rim(&m, x + w / 2, y + h / 2));
                assert!(l.hit(&m, x + w / 2, y + h / 2).0 == hit);
            }
        }
    }
}
#[test]
fn separators_take_less_room() {
    let mut c = Config::factory();
    c.clock = true;
    for c in edges(&c) {
        let mut l = Layout::new(&c, 6, 1800, 1.25);
        let mut m = Motion::default();
        l.tick(&mut m, &c, 1.);
        let full = l.span(&l.tiles(&m));
        m.slim = vec![false, false, true, false, false, false];
        l.trim(&m);
        let thin = l.span(&l.tiles(&m));
        assert!(thin < full - l.step / 2);
        // El sitio del fondo en reposo es el que se dibuja.
        let ([x, y, w, h], _) = l.back(&m, &c);
        let r = l.rest();
        assert_eq!((r.left, r.top, r.right, r.bottom), (x, y, x + w, y + h));
        for i in 0..6 {
            let [x, y, w, h] = l.slot(&m, Hit::App(i)).unwrap();
            assert_eq!(l.hit(&m, x + w / 2, y + h / 2).0, Hit::App(i), "{i}")
        }
    }
}
#[test]
fn hover_retains_target() {
    let mut c = Config::parse(include_str!("../config.example.toml")).unwrap();
    c.zoom = 1.7;
    c.motion = true;
    c.size = 39;
    c.gap = 8;
    for c in edges(&c) {
        let l = Layout::new(&c, 26, 1908, 1.25);
        for i in 0..l.count {
            let mut m = Motion::default();
            l.tick(&mut m, &c, 1.);
            let a = (l.long - l.base) / 2 + l.pad * 2 + l.size + l.step * i as i32 + l.step / 2;
            let (x, y) = l.pixel(a, l.deep - l.pad * 2 - l.size / 2);
            for _ in 0..50 {
                let (hit, f) = l.hit(&m, x, y);
                assert_eq!(hit, Hit::App(i));
                m.hover = f;
                l.tick(&mut m, &c, 0.016);
            }
            assert!(m.zooms[i] > 0.88);
            m.hover = None;
            l.tick(&mut m, &c, 1.);
            assert_eq!(l.sizes(&m)[i], l.size);
        }
    }
}
#[test]
fn expansion_fits() {
    let c = Config::parse(include_str!("../config.example.toml")).unwrap();
    for c in edges(&c) {
        for w in [700, 1024, 1366, 1920, 3840] {
            let l = Layout::new(&c, 28, w, 1.25);
            let mut m = Motion {
                hover: Some(5.),
                ..Default::default()
            };
            l.tick(&mut m, &c, 1.);
            assert!(l.long <= w);
            let grown = l.base + l.sizes(&m).iter().map(|s| s - l.size).sum::<i32>();
            assert_eq!(l.span(&l.tiles(&m)), grown);
            assert!(grown <= l.long, "{:?} {w}", l.edge);
        }
    }
}
#[test]
fn new_apps_grow_in_place() {
    let c = Config::parse(include_str!("../config.example.toml")).unwrap();
    let app = |path: &str| Entry {
        path: path.into(),
        key: path.into(),
        ..Default::default()
    };
    let (old, new) = (
        vec![app("a"), app("b")],
        vec![app("a"), app("nueva"), app("b")],
    );
    let mut m = Motion::default();
    m.arrive(&old, &new, true);
    assert_eq!(m.grow, [1., 0., 1.]);
    let l = Layout::new(&c, new.len(), 1920, 1.);
    l.tick(&mut m, &c, 1.);
    let mut last = l.span(&l.tiles(&m));
    while m.settle(0.016) {
        let now = l.span(&l.tiles(&m));
        assert!(now >= last);
        last = now;
    }
    assert!(last <= l.base);
    assert_eq!(l.span(&l.tiles(&m)), l.base);
    // Si llega otra a mitad de camino, la primera sigue donde estaba.
    m.grow[1] = 0.5;
    let next = vec![app("a"), app("nueva"), app("b"), app("otra")];
    m.arrive(&new, &next, true);
    assert_eq!(m.grow, [1., 0.5, 1., 0.]);
    m.arrive(&next, &new, false);
    assert_eq!(m.grow[2], 1.);
}
#[test]
fn hop_ends_where_it_started() {
    let mut m = Motion {
        hop: Some(("app".into(), 0.)),
        ..Default::default()
    };
    let mut highest = 0;
    while m.settle(0.01) {
        assert_eq!(m.lift("otra", 40), 0);
        highest = highest.max(m.lift("app", 40));
    }
    assert!((8..=17).contains(&highest));
    assert_eq!(m.lift("app", 40), 0);
}
/// Con muchos iconos fijos cada tamaño rápido tiene que notarse, o decir por qué no.
#[test]
fn quick_sizes_show_with_many_icons() {
    for (width, scale) in [(1920, 1.25), (1920, 1.), (2560, 1.5), (3840, 2.)] {
        for n in [6, 18, 27, 34] {
            let mut last: Option<Layout> = None;
            for size in [28, 39, 52, 68] {
                let mut c = Config::factory();
                c.clock = true;
                let base = crate::dress::measures(&c);
                c.size = size;
                crate::dress::proportion(base, &mut c);
                let l = Layout::new(&c, n, width, scale);
                let what = format!("{n} iconos de {size} en {width} al {scale}");
                if let Some(o) = &last {
                    assert!(l.size > o.size || l.squeezed().is_some(), "{what}");
                    assert!(l.size >= o.size, "{what}");
                }
                last = Some(l)
            }
        }
    }
}
