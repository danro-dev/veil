//! Las ventanas de los widgets: al fondo, sin foco, con un solo reloj y sin dibujar lo que no se ve.
use super::{edit::Editor, grid::Grid, load::Loads, *};
use crate::{
    active, clips, cursor, displays, events,
    glass::{self, Shape},
    library, measure, paths, recovery,
    scene::Grant,
    shell::{self, WindowId},
    stage::{self, Stage},
    system, track_leave, uia, visible, Ui,
};
use std::{
    sync::mpsc::{channel, Receiver},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    System::Diagnostics::Debug::MessageBeep,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Temporizadores de la ventana del dock.
pub const TICK: usize = 17;
pub const SAVE: usize = 18;
const KEEP: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
/// Cada escena es un navegador entero: más de dos a la vez no valen lo que gastan.
const SCENES: usize = 2;

/// Lo que está pasando, igual para todos.
pub struct Look<'a> {
    pub c: &'a Config,
    pub t: &'a Theme,
    pub now: SYSTEMTIME,
    pub song: Option<&'a media::Session>,
    pub load: &'a VecDeque<load::Sample>,
    pub charge: Charge,
    pub calm: bool,
    pub typing: bool,
    pub live: bool,
    /// Color de lo que hay detrás.
    pub behind: u32,
    pub dock: isize,
    pub out: &'a Outside,
}
type Question<'a> = Box<dyn FnOnce(&mut dyn Widget, &Data) -> Reply + 'a>;
/// Un widget y su dibujo, sin ventana.
pub struct Face {
    pub spot: Spot,
    values: Values,
    widget: Box<dyn Widget>,
    broken: Option<String>,
    pub canvas: Canvas,
    scale: f32,
    hits: Vec<(Area, String, Act)>,
    over: Option<Area>,
}
impl Face {
    pub fn new(spot: Spot, scale: f32) -> Option<Self> {
        let make = find(&spot.kind)?.make;
        let widget = recovery::guarded(|| make(&spot))?;
        Some(Self {
            values: spot.all(),
            widget,
            broken: None,
            canvas: Canvas::new(1, 1),
            scale,
            hits: vec![],
            over: None,
            spot,
        })
    }
    /// Ya está dibujado así: mismo tamaño, escala y contenido. Un texto suelto nunca: sus colores
    /// son para el fondo de pantalla y al editar tiene una placa detrás.
    pub fn shows(&self, s: &Spot, scale: f32) -> bool {
        self.back() != "text"
            && self.spot.options == s.options
            && self.same(s)
            && self.scale == scale
            && self.spot.cells() == s.cells()
            && self.canvas.w > 1
    }
    /// Lo que se puede pulsar, por su nombre.
    #[cfg(debug_assertions)]
    pub fn names(&self) -> Vec<(Area, &str)> {
        self.hits.iter().map(|h| (h.0, h.1.as_str())).collect()
    }
    #[cfg(debug_assertions)]
    pub fn fine(&self) -> bool {
        self.broken.is_none()
    }
    /// Tiene un aviso pendiente.
    #[cfg(debug_assertions)]
    pub fn waits(&self) -> bool {
        self.widget.alarm().is_some()
    }
    /// Es el mismo y guarda lo mismo: no hay que hacerlo de nuevo.
    fn same(&self, s: &Spot) -> bool {
        let own = &self.spot;
        (&own.id, &own.kind) == (&s.id, &s.kind) && notes::path(own) == notes::path(s)
    }
    fn back(&self) -> &str {
        let back = self.values.get("back").and_then(Value::as_str);
        back.unwrap_or("glass")
    }
    /// Un objeto se dibuja entero: no lleva placa ni desenfoque detrás. Con contraste alto no hay
    /// objetos, solo placas.
    fn bare(&self, t: &Theme) -> bool {
        !t.contrast && self.broken.is_none() && object(&self.spot.kind, &self.values)
    }
    /// Llama al widget. Si falla, queda su placa y nadie más se entera.
    fn with<R: Default>(&mut self, l: &Look, f: impl FnOnce(&mut dyn Widget, &Data) -> R) -> R {
        if self.broken.is_some() {
            return R::default();
        }
        let data = Data {
            c: l.c,
            now: l.now,
            cells: self.spot.cells(),
            options: &self.values,
            song: l.song,
            load: l.load,
            charge: l.charge,
            typing: l.typing,
            calm: l.calm,
            live: l.live,
            out: l.out,
        };
        let widget = &mut *self.widget;
        recovery::guarded(|| f(widget, &data)).unwrap_or_else(|| {
            self.broken = Some(tr!("Tuvo un problema").into());
            R::default()
        })
    }
    pub fn draw(&mut self, l: &Look, icons: &mut Cache) {
        let [w, h] = Grid::size(self.spot.cells());
        let size = [w, h].map(|v| ((v as f32 * self.scale).round() as i32).max(1));
        if [self.canvas.w, self.canvas.h] != size {
            self.canvas = Canvas::new(size[0], size[1])
        }
        let own;
        let bare = self.bare(l.t);
        let text = !bare && self.back() == "text" && !l.t.contrast;
        let t = if text {
            own = loose(l.t, l.behind);
            &own
        } else {
            l.t
        };
        self.plate(t, [w, h], text || bare, l.live);
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        if self.broken.is_none() {
            // El lienzo se presta entero: el widget no puede verse a sí mismo.
            let canvas = std::mem::replace(&mut self.canvas, Canvas::new(1, 1));
            let over = self.over;
            let result = self.with(l, |widget, data| {
                let mut paper = Paper {
                    b: &canvas,
                    t,
                    w,
                    h,
                    dock: l.dock,
                    icons,
                    hits: &mut hits,
                    over,
                };
                widget.paint(&mut paper, data).err()
            });
            self.canvas = canvas;
            if result.is_some() {
                self.broken = result
            }
            if self.broken.is_some() {
                self.canvas.unclip();
                self.plate(t, [w, h], text, l.live)
            }
        }
        if self.broken.is_some() {
            hits.clear();
            self.excuse(t, [w, h], &mut hits)
        }
        self.hits = hits;
        if text {
            let soft = (3. * self.scale).round() as i32;
            self.canvas.halo(crate::theme::alpha(t.bg, 0.62), soft)
        }
    }
    /// La placa de uno que falló: qué pasó y las dos salidas.
    fn excuse(&self, t: &Theme, [w, h]: [i32; 2], hits: &mut Vec<(Area, String, Act)>) {
        let name = find(&self.spot.kind).map_or("Widget", |k| tr!(k.name));
        let b = &self.canvas;
        let wide = w > 120;
        let top = h / 2 - if wide { 34 } else { 30 };
        b.text(name, [6, top, w - 12, 20], 13, t.fg, true, true);
        if wide {
            let why = self.broken.as_deref().unwrap_or("");
            b.text(why, [8, top + 19, w - 16, 18], 12, t.muted, false, true)
        }
        let y = top + if wide { 40 } else { 26 };
        let half = (w - 24) / 2;
        for (i, (label, icon, act)) in [
            (tr!("Reintentar"), "\u{e72c}", Act::Retry),
            (tr!("Quitar"), "\u{e74d}", Act::Remove),
        ]
        .into_iter()
        .enumerate()
        {
            let area = [8 + i as i32 * (half + 8), y, half, 30];
            let tone = if self.over == Some(area) { 0.18 } else { 0.09 };
            b.rect(area[0], y, half, 30, 9, t.soft(tone));
            if wide {
                b.text(label, area, 12, t.fg, false, true)
            } else {
                b.glyph(icon, area, 13, t.fg)
            }
            hits.push((area, label.into(), act))
        }
    }
    fn plate(&self, t: &Theme, [w, h]: [i32; 2], text: bool, live: bool) {
        let b = &self.canvas;
        b.clear();
        b.scale(self.scale);
        // Un punto de opacidad no se ve, pero recibe el clic: lo que es transparente del todo lo
        // deja pasar.
        if text {
            return b.rect(0, 0, w, h, 0, 0x0100_0000);
        }
        if live {
            b.rect(0, 0, w, h, 0, 0x0100_0000);
            return b.frame([0, 0, w, h], 0, t, 1.);
        }
        let r = radius(t);
        let color = if self.back() == "solid" {
            t.bg | 0xff00_0000
        } else {
            t.panel
        };
        b.pane([0, 0, w, h], r, color, t, 1.)
    }
    /// Lo dibuja quieto y con datos prestados, para una miniatura. Sirve en cualquier hilo.
    pub fn portrait(&mut self, c: &Config, t: &Theme, out: &Outside, dress: bool) {
        if dress {
            let widget = &mut *self.widget;
            recovery::guarded(|| widget.dress());
        }
        let mut loads = Loads::default();
        loads.pretend();
        let song = crate::media::sample();
        // La hora de los relojes de vidriera: las agujas abiertas y sin tapar nada.
        let now = SYSTEMTIME {
            wHour: 10,
            wMinute: 9,
            wSecond: 36,
            wMilliseconds: 0,
            ..system::now()
        };
        let look = Look {
            c,
            t,
            now,
            song: Some(&song),
            load: &loads.list,
            charge: Charge {
                percent: Some(78),
                plugged: false,
                left: Some(4 * 3600),
            },
            calm: false,
            typing: false,
            live: false,
            behind: t.panel | 0xff00_0000,
            dock: 0,
            out,
        };
        self.draw(&look, &mut Cache::default())
    }
    fn hit(&self, [x, y]: [i32; 2]) -> Option<&(Area, String, Act)> {
        let inside = |[l, t, w, h]: Area| (l..l + w).contains(&x) && (t..t + h).contains(&y);
        self.hits.iter().rev().find(|h| inside(h.0))
    }
}
fn radius(t: &Theme) -> i32 {
    t.radius.min(24)
}

pub struct Tile {
    pub face: Face,
    pub hwnd: HWND,
    pub at: [i32; 4],
    monitor: isize,
    hidden: bool,
    /// Cambió algo mientras no se veía.
    pub stale: bool,
    /// Vuelta de su reloj en que se dibujó.
    turn: Option<i64>,
    pressed: Option<Area>,
    /// El widget se quedó con el puntero.
    held: bool,
}
impl Drop for Tile {
    fn drop(&mut self) {
        let widget = &mut *self.face.widget;
        recovery::guarded(|| widget.leave());
        glass::forget(self.hwnd);
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
impl Tile {
    fn new(face: Face) -> Self {
        let hwnd = crate::window("VEIL · Widget", false, true);
        uia::own(hwnd as isize);
        unsafe {
            SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, KEEP);
        }
        Self {
            face,
            hwnd,
            at: [0; 4],
            monitor: 0,
            hidden: false,
            stale: true,
            turn: None,
            pressed: None,
            held: false,
        }
    }
    /// Punto de la pantalla en unidades del widget.
    fn local(&self, p: POINT) -> [i32; 2] {
        let k = self.face.scale;
        [p.x - self.at[0], p.y - self.at[1]].map(|v| (v as f32 / k).floor() as i32)
    }
    fn present(&self, t: &Theme, live: bool) {
        let [x, y, ..] = self.at;
        let (w, h) = (self.face.canvas.w, self.face.canvas.h);
        if live || self.face.bare(t) || self.face.back() == "text" && !t.contrast {
            glass::forget(self.hwnd)
        } else {
            let r = Shape::Round((radius(t) as f32 * self.face.scale).round() as i32);
            glass::place(self.hwnd, [x, y, w, h], [0, 0, w, h], r, 255)
        }
        self.face.canvas.present(self.hwnd, x, y, 255);
        visible(self.hwnd, true);
        uia::touch(uia::DESK)
    }
    /// La quita de la vista mientras el modo edición la muestra a su manera.
    pub fn cover(&mut self) {
        glass::forget(self.hwnd);
        visible(self.hwnd, false);
        (self.hidden, self.stale) = (true, true)
    }
    fn put(&self, after: HWND) {
        unsafe {
            SetWindowPos(self.hwnd, after, 0, 0, 0, 0, KEEP);
        }
        glass::restack(self.hwnd)
    }
}

type Picture = ([i32; 2], Vec<u8>);
/// El fondo de pantalla en chico, para saber sobre qué se escribe un texto suelto.
#[derive(Default)]
struct Behind {
    wall: String,
    picture: Option<Picture>,
    wait: Option<Receiver<Option<Picture>>>,
}
impl Behind {
    fn look(&mut self, wall: &str, dock: isize) {
        if self.wall == wall {
            return;
        }
        self.wall = wall.into();
        self.picture = None;
        let (send, wait) = channel();
        let path = wall.to_owned();
        std::thread::spawn(move || {
            let _ = send.send(library::open(Path::new(&path), 240));
            events::ready(dock)
        });
        self.wait = Some(wait)
    }
    fn settle(&mut self) -> bool {
        let Some(new) = self.wait.as_ref().and_then(|w| w.try_recv().ok()) else {
            return false;
        };
        self.wait = None;
        self.picture = new;
        true
    }
    fn color(&self, at: [i32; 4], screen: RECT) -> Option<u32> {
        self.picture.as_ref().map(|p| under(p, at, screen))
    }
}
/// Color medio debajo de un recuadro, con la imagen llenando la pantalla.
pub fn under(([w, h], data): &Picture, at: [i32; 4], screen: RECT) -> u32 {
    let (sw, sh) = (screen.right - screen.left, screen.bottom - screen.top);
    let k = (sw as f32 / *w as f32).max(sh as f32 / *h as f32);
    let left = (*w as f32 * k - sw as f32) / 2.;
    let top = (*h as f32 * k - sh as f32) / 2.;
    let (mut sum, mut n) = ([0u32; 3], 0);
    for i in 0..144 {
        let part = [i % 12, i / 12].map(|v| (v as f32 + 0.5) / 12.);
        let x = (at[0] - screen.left) as f32 + at[2] as f32 * part[0];
        let y = (at[1] - screen.top) as f32 + at[3] as f32 * part[1];
        let x = (((x + left) / k) as i32).clamp(0, w - 1);
        let y = (((y + top) / k) as i32).clamp(0, h - 1);
        let p = &data[((y * w + x) * 4) as usize..][..3];
        for (s, v) in sum.iter_mut().zip([p[2], p[1], p[0]]) {
            *s += u32::from(v)
        }
        n += 1
    }
    let [r, g, b] = sum.map(|v| v / n);
    0xff00_0000 | r << 16 | g << 8 | b
}

/// Lo que cambia de una canción sin contar su avance: qué suena, si suena, su tapa y su permiso.
#[derive(Clone, Debug, PartialEq)]
struct Song {
    name: String,
    playing: bool,
    art: u64,
    /// Segundo de la canción en un instante fijo: cambia solo si alguien la adelantó.
    start: f64,
}
#[derive(Default)]
pub struct Desk {
    pub tiles: Vec<Tile>,
    pub edit: Option<Editor>,
    /// En cuál se escribe y qué ventana tenía el foco antes.
    typing: Option<(HWND, isize)>,
    /// `Win + D` levantó el escritorio y los widgets van justo encima.
    raised: bool,
    loads: Loads,
    measured: Option<i64>,
    charge: Charge,
    calm: bool,
    /// Primera mitad de una letra que Windows manda en dos.
    high: Option<u16>,
    /// Ventanas de la última vez que se miró qué se ve.
    frames: Vec<[i32; 4]>,
    behind: Behind,
    /// Pantallas y grillas con las que se acomodaron.
    pub grids: Vec<(String, Grid)>,
    song: Option<Song>,
    began: Option<Instant>,
    pub stages: BTreeMap<String, Stage>,
    pub out: Outside,
}
/// Milisegundos desde el año 0, en hora local: los relojes cambian en hora justa.
fn stamp(t: &SYSTEMTIME) -> i64 {
    let day = i64::from(days_to(t.wYear.into(), t.wMonth.into(), t.wDay.into()));
    let hour = day * 24 + i64::from(t.wHour);
    (hour * 3600 + i64::from(t.wMinute) * 60 + i64::from(t.wSecond)) * 1000
        + i64::from(t.wMilliseconds)
}
/// Milisegundos hasta la próxima vuelta de un reloj que da una cada tantos.
fn until(t: &SYSTEMTIME, every: i64) -> u64 {
    (every - stamp(t).rem_euclid(every)) as u64
}
fn desktop(h: HWND) -> bool {
    matches!(shell::class(h).as_str(), "Progman" | "WorkerW")
}
/// De arriba hacia abajo: lo que está justo encima del escritorio y las nuestras que quedaron debajo.
fn buried(own: &[HWND]) -> Option<(HWND, Vec<HWND>)> {
    let (mut above, mut found, mut under) = (std::ptr::null_mut(), None, vec![]);
    unsafe {
        let mut h = GetTopWindow(std::ptr::null_mut());
        // El orden puede cambiar mientras se recorre: con un tope, nunca da vueltas para siempre.
        for _ in 0..4000 {
            if h.is_null() {
                break;
            }
            if found.is_some() {
                if own.contains(&h) {
                    under.push(h)
                }
            } else if IsWindowVisible(h) != 0 && desktop(h) {
                found = Some(above)
            }
            above = h;
            h = GetWindow(h, GW_HWNDNEXT)
        }
    }
    Some((found?, under))
}
/// Las escenas van detrás de lo suyo: con un empujón cada una vuelve sola a su lugar.
fn follow() {
    let class = crate::wide("VeilScene");
    let mut h = std::ptr::null_mut();
    unsafe {
        loop {
            h = FindWindowExW(std::ptr::null_mut(), h, class.as_ptr(), std::ptr::null());
            if h.is_null() {
                return;
            }
            let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            if style & (WS_EX_TOOLWINDOW | WS_EX_TOPMOST) == WS_EX_TOOLWINDOW {
                SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, KEEP | SWP_ASYNCWINDOWPOS);
            }
        }
    }
}
impl Desk {
    fn find(&self, hwnd: HWND) -> Option<usize> {
        self.tiles.iter().position(|t| t.hwnd == hwnd)
    }
    pub fn pretend(&mut self) {
        self.loads.pretend()
    }
    pub fn loads(&self) -> &VecDeque<load::Sample> {
        &self.loads.list
    }
    pub fn index(&self, id: &str) -> Option<usize> {
        self.tiles.iter().position(|t| t.face.spot.id == id)
    }
    /// Al fondo, por encima solo del escritorio.
    fn sink(&mut self) {
        self.raised = false;
        for tile in &self.tiles {
            if self.typing.is_none_or(|t| t.0 != tile.hwnd) {
                tile.put(HWND_BOTTOM)
            }
        }
        follow()
    }
    fn flush(&mut self) {
        for tile in &mut self.tiles {
            let widget = &mut *tile.face.widget;
            if recovery::guarded(|| widget.flush()).is_none() {
                tile.face.broken = Some(tr!("No se pudo guardar").into())
            }
        }
    }
    /// Antes de bloquear, suspender o salir.
    pub fn rest(&mut self) {
        self.flush();
        self.loads.forget();
        self.edit = None;
        for (_, mut stage) in std::mem::take(&mut self.stages) {
            stage.close("")
        }
    }
    /// Nombre de lo que hay bajo el puntero. Lo que ya se lee no necesita ayuda.
    pub fn tip(&self, hwnd: HWND, p: POINT) -> Option<(Area, &str)> {
        let tile = &self.tiles[self.find(hwnd)?];
        let (area, name, _) = tile.face.hit(tile.local(p))?;
        let icon = area[2] <= 60 || tile.face.spot.kind == "links";
        icon.then_some((*area, name.as_str()))
    }
    /// Una parte de un widget en la pantalla, y su escala.
    pub fn part(&self, hwnd: HWND, area: Area) -> Option<([i32; 4], f32)> {
        let tile = &self.tiles[self.find(hwnd)?];
        let k = tile.face.scale;
        let [x, y, w, h] = area.map(|v| (v as f32 * k).round() as i32);
        Some(([tile.at[0] + x, tile.at[1] + y, w, h], k))
    }
    pub fn screen(&self, i: usize) -> isize {
        self.tiles[i].monitor
    }
    /// Lo que un lector encuentra en cada widget: sus partes pulsables y lo que dice.
    pub fn surfaces(&self) -> Vec<(HWND, uia::Surface)> {
        let read = |tile: &Tile| {
            let face = &tile.face;
            let name = find(&face.spot.kind).map_or("Widget", |k| tr!(k.name));
            let mut s = uia::Surface::new(name);
            let place = |area: Area| {
                let [x, y, w, h] = area.map(|v| (v as f32 * face.scale).round() as i32);
                [tile.at[0] + x, tile.at[1] + y, w, h]
            };
            // Un adorno no dice nada: al menos se sabe qué es y dónde está.
            if face.hits.is_empty() && face.canvas.words().is_empty() {
                let area = [tile.at[0], tile.at[1], face.canvas.w, face.canvas.h];
                let n = uia::Node::new(uia::Kind::Text, name.to_string(), area, usize::MAX);
                s.add("nombre", n)
            }
            let hits = face.hits.iter().enumerate();
            let mut nodes: Vec<_> = hits
                .map(|(i, (area, name, _))| {
                    let mut n = uia::Node::new(uia::Kind::Button, name.clone(), *area, i);
                    // Un widget no toma el teclado: se maneja desde el lector.
                    n.stop = false;
                    n
                })
                .collect();
            for (_, area, text) in crate::reader::loose(face.canvas.words(), &nodes) {
                let n = uia::Node::new(uia::Kind::Text, text, place(area), usize::MAX);
                s.add(("texto", area[0], area[1]), n)
            }
            for n in &mut nodes {
                n.area = place(n.area)
            }
            for (i, n) in nodes.into_iter().enumerate() {
                s.add((&face.hits[i].1, uia::mark(&face.hits[i].2)), n)
            }
            (tile.hwnd, s)
        };
        self.tiles.iter().filter(|t| !t.hidden).map(read).collect()
    }
}

impl Ui {
    /// Crea, mueve y quita ventanas para que el escritorio sea el de la configuración.
    pub fn desk_sync(&mut self) {
        let (screens, grids, main) = self.desk_screens();
        self.desk.grids.clone_from(&grids);
        self.sync_extras();
        if !self.c.show_desk || recovery::safe() || self.c.desk.is_empty() {
            if !self.desk.tiles.is_empty() {
                self.stop_typing(false);
                self.desk.tiles.clear();
                self.desk_stages();
                self.desk_schedule()
            }
            return;
        }
        let places = spread(&self.c.desk, &grids, main);
        let mut old = std::mem::take(&mut self.desk.tiles);
        for (i, n, cell) in places {
            let (spot, d) = (&self.c.desk[i], &screens[n]);
            let tile = match old.iter().position(|t| t.face.same(spot)) {
                Some(i) => Some(old.remove(i)),
                None => Face::new(spot.clone(), d.scale).map(Tile::new),
            };
            let Some(mut tile) = tile else { continue };
            let at = grids[n].1.area(cell, spot.cells());
            tile.stale |= tile.at != at || tile.face.spot != *spot || tile.face.scale != d.scale;
            tile.face.spot = spot.clone();
            tile.face.values = spot.all();
            (tile.at, tile.monitor, tile.face.scale) = (at, d.id, d.scale);
            self.desk.tiles.push(tile)
        }
        let gone = |h: HWND| old.iter().any(|o| o.hwnd == h);
        if self.desk.typing.is_some_and(|t| gone(t.0)) {
            self.desk.typing = None
        }
        drop(old);
        self.desk.charge = load::charge();
        self.look_behind();
        self.desk_look(true);
        if !self.desk.raised {
            self.desk.sink()
        }
        self.desk_order();
        self.desk_outside();
        self.desk_stages()
    }
    fn look_behind(&mut self) {
        if self.desk.tiles.iter().any(|t| t.face.back() == "text") {
            self.desk.behind.look(&self.wall, self.dock as isize)
        }
    }
    /// Los colores, la letra o el fondo cambiaron.
    pub fn desk_repaint(&mut self) {
        self.look_behind();
        for i in 0..self.desk.tiles.len() {
            self.paint_tile(i)
        }
    }
    pub fn desk_paint_kind(&mut self, kind: &str) {
        for i in 0..self.desk.tiles.len() {
            if self.desk.tiles[i].face.spot.kind == kind {
                self.paint_tile(i)
            }
        }
    }
    /// Un widget con todo lo que puede mirar, y los iconos aparte.
    fn at_tile<R>(&mut self, i: usize, f: impl FnOnce(&mut Tile, &Look, &mut Cache) -> R) -> R {
        let desk = &mut self.desk;
        let tile = &mut desk.tiles[i];
        let behind = if tile.face.back() == "text" {
            let screens = displays();
            let screen = screens.iter().find(|d| d.id == tile.monitor);
            screen.and_then(|d| desk.behind.color(tile.at, d.bounds))
        } else {
            None
        };
        let stage = desk.stages.get(&tile.face.spot.id);
        let look = Look {
            c: &self.c,
            t: &self.t,
            now: system::now(),
            song: self.media.select(&self.c),
            load: &desk.loads.list,
            charge: desk.charge,
            calm: desk.calm,
            typing: desk.typing.is_some_and(|t| t.0 == tile.hwnd),
            live: stage.is_some_and(Stage::ready),
            behind: behind.unwrap_or(self.t.bg | 0xff00_0000),
            dock: self.dock as isize,
            out: &desk.out,
        };
        f(tile, &look, &mut self.cache)
    }
    fn paint_tile(&mut self, i: usize) {
        if self.desk.tiles[i].hidden {
            self.desk.tiles[i].stale = true;
            return;
        }
        let _timing = measure::scope(5);
        self.at_tile(i, |tile, look, icons| {
            tile.face.draw(look, icons);
            tile.stale = false;
            let every = tile.face.with(look, |w, d| w.every(d));
            let turn = |e: Duration| stamp(&look.now).div_euclid(period(e));
            tile.turn = every.map(turn);
            tile.present(look.t, look.live)
        })
    }
    /// Pregunta algo a un widget y hace lo que conteste.
    fn ask_tile(&mut self, i: usize, f: impl FnOnce(&mut dyn Widget, &Data) -> Reply) {
        self.ask(i, Box::new(f))
    }
    fn ask(&mut self, i: usize, f: Question) {
        let (reply, failed, hwnd) = self.at_tile(i, |tile, look, _| {
            let fine = tile.face.broken.is_none();
            let reply = tile.face.with(look, f);
            (reply, fine && tile.face.broken.is_some(), tile.hwnd)
        });
        if failed {
            return self.paint_tile(i);
        }
        match reply {
            Reply::None => return,
            Reply::Redraw => self.paint_tile(i),
            Reply::Changed => {
                self.paint_tile(i);
                unsafe {
                    SetTimer(self.dock, SAVE, 500, None);
                }
            }
            Reply::Type => {
                self.start_typing(i);
                self.paint_tile(i)
            }
            Reply::Done => self.stop_typing(true),
            Reply::Run(a) => {
                self.paint_tile(i);
                self.action(a)
            }
            Reply::Level(v) => {
                self.paint_tile(i);
                self.slide_control(crate::panel::Slider::Volume, v)
            }
            Reply::Copy(text) => {
                if !text.is_empty() {
                    recovery::copy(hwnd, &text);
                }
            }
            Reply::Cut(text) => {
                // Si no se pudo copiar, tampoco se borra.
                if !text.is_empty() && recovery::copy(hwnd, &text) {
                    self.ask_tile(i, |w, _| w.cut())
                }
            }
            Reply::Paste => {
                if let Some(text) = clips::paste(hwnd) {
                    self.ask_tile(i, |w, _| w.paste(&text))
                }
            }
        }
        self.desk_schedule()
    }
    /// Lleva el teclado a un widget. Mientras tanto es una ventana como cualquiera.
    fn start_typing(&mut self, i: usize) {
        let hwnd = self.desk.tiles[i].hwnd;
        if self.desk.typing.is_some_and(|t| t.0 == hwnd) {
            return;
        }
        self.stop_typing(false);
        self.desk.typing = Some((hwnd, active()));
        self.desk.high = None;
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE as i32);
            SetWindowLongW(hwnd, GWL_EXSTYLE, style);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
        }
        glass::restack(hwnd)
    }
    /// Termina de escribir. Con `back` el foco vuelve a la ventana de antes.
    pub fn stop_typing(&mut self, back: bool) {
        let Some((hwnd, before)) = self.desk.typing.take() else {
            return;
        };
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) | WS_EX_NOACTIVATE as i32;
            SetWindowLongW(hwnd, GWL_EXSTYLE, style);
            if back && active() == hwnd as isize {
                if let Some(id) = WindowId::get(before).filter(|id| id.valid()) {
                    SetForegroundWindow(id.hwnd as HWND);
                }
            }
        }
        if let Some(i) = self.desk.find(hwnd) {
            let tile = &mut self.desk.tiles[i];
            let widget = &mut *tile.face.widget;
            if recovery::guarded(|| widget.leave()).is_none() {
                tile.face.broken = Some(tr!("No se pudo guardar").into())
            }
            if !self.desk.raised {
                self.desk.tiles[i].put(HWND_BOTTOM)
            }
            self.paint_tile(i)
        }
    }
    /// Mantiene los widgets justo encima del escritorio, también cuando `Win + D` lo levanta.
    pub fn desk_order(&mut self) {
        if self.desk.tiles.is_empty() {
            return;
        }
        let front = active();
        if self.desk.typing.is_some_and(|t| t.0 as isize != front) {
            self.stop_typing(false)
        }
        if desktop(front as HWND) {
            let own: Vec<_> = self.desk.tiles.iter().map(|t| t.hwnd).collect();
            let Some((above, under)) = buried(&own).filter(|b| !b.1.is_empty()) else {
                return;
            };
            let after = if above.is_null() { HWND_TOP } else { above };
            for tile in self.desk.tiles.iter().filter(|t| under.contains(&t.hwnd)) {
                tile.put(after)
            }
            follow();
            self.desk.raised = true;
            self.desk_look(true);
            self.desk_stages()
        } else if self.desk.raised && front != 0 && self.desk.typing.is_none() {
            self.desk.sink();
            self.desk_look(true);
            self.desk_stages()
        }
    }
    /// Qué widgets se ven. Los tapados no se dibujan hasta que vuelven.
    pub fn desk_look(&mut self, force: bool) {
        if self.desk.tiles.is_empty() {
            return;
        }
        let power = stage::power();
        let raised = self.desk.raised || desktop(active() as HWND);
        let windows = self.apps.iter().flat_map(|a| &a.windows);
        let frames: Vec<[i32; 4]> = windows
            .filter(|_| !raised)
            .filter_map(|w| shell::frame(w.id))
            .map(|r| [r.left, r.top, r.right, r.bottom])
            .collect();
        if !force && frames == self.desk.frames && power.saver == self.desk.calm && !power.full {
            return;
        }
        let rects: Vec<RECT> = frames
            .iter()
            .map(|r| RECT {
                left: r[0],
                top: r[1],
                right: r[2],
                bottom: r[3],
            })
            .collect();
        (self.desk.frames, self.desk.calm) = (frames, power.saver);
        let editing = self.desk.edit.as_ref().map(|e| e.monitor);
        let resting = self.rest.open();
        for i in 0..self.desk.tiles.len() {
            let tile = &mut self.desk.tiles[i];
            let typing = self.desk.typing.is_some_and(|t| t.0 == tile.hwnd);
            // Lo que tapa la pantalla puede ser la vista de reposo o el modo edición.
            let covered = resting || editing == Some(tile.monitor);
            let far = power.full || stage::cover(tile.at, &rects) > 0.98;
            // Al medir cuenta el peor caso, sin pedirle a nadie que despeje el escritorio.
            let far = far && !measure::on();
            tile.hidden = covered || !typing && far;
            if !tile.hidden && (tile.stale || self.turned(i)) {
                self.paint_tile(i)
            }
        }
        self.desk_schedule()
    }
    /// Milisegundos de una vuelta del reloj de este widget.
    fn every(&mut self, i: usize) -> Option<i64> {
        self.at_tile(i, |tile, look, _| tile.face.with(look, |w, d| w.every(d)))
            .map(period)
    }
    /// Su reloj dio otra vuelta desde que se dibujó.
    fn turned(&mut self, i: usize) -> bool {
        let now = stamp(&system::now());
        let turn = self.every(i).map(|e| now.div_euclid(e));
        turn.is_some() && self.desk.tiles[i].turn != turn
    }
    /// Arma el único reloj para el próximo que lo necesite.
    pub fn desk_schedule(&mut self) {
        let now = system::now();
        let mut wait: Option<u64> = None;
        for i in 0..self.desk.tiles.len() {
            // Un aviso se da aunque el widget esté tapado.
            let alarm = self.desk.tiles[i].face.widget.alarm();
            let left = alarm.map(|t| t.saturating_duration_since(Instant::now()));
            let left = left.map(|d| d.as_millis() as u64);
            let turn = if self.desk.tiles[i].hidden {
                None
            } else {
                self.every(i).map(|e| until(&now, e))
            };
            for ms in left.into_iter().chain(turn) {
                wait = Some(wait.map_or(ms, |w| w.min(ms)))
            }
        }
        unsafe {
            match wait {
                // Un poco después: antes de la hora justa se dibujaría la anterior. En algo que se
                // mueve no se nota y le comería un cuadro.
                Some(ms) => {
                    let late = if ms < 200 { 1 } else { 15 };
                    SetTimer(self.dock, TICK, ms.min(86_400_000) as u32 + late, None);
                }
                None => {
                    KillTimer(self.dock, TICK);
                }
            }
        }
    }
    pub fn desk_tick(&mut self) {
        for i in 0..self.desk.tiles.len() {
            let widget = &mut *self.desk.tiles[i].face.widget;
            if let Some((text, sound)) = recovery::guarded(|| widget.ring()).flatten() {
                self.announce(&text);
                if sound && !paths::isolated() {
                    unsafe {
                        MessageBeep(MB_ICONASTERISK);
                    }
                }
                self.paint_tile(i)
            }
        }
        let mut turned = vec![];
        for i in 0..self.desk.tiles.len() {
            if !self.desk.tiles[i].hidden && self.turned(i) {
                turned.push(i)
            }
        }
        let load = |i: &usize| self.desk.tiles[*i].face.spot.kind == "system";
        if turned.iter().any(load) {
            let now = stamp(&system::now()) / 1000;
            let since = self.desk.measured.map(|t| now - t);
            // Una aguja que se acomoda pide más cuadros que medidas.
            if since.is_none_or(|t| !(0..2).contains(&t)) {
                // Después de una pausa la curva empieza de nuevo.
                if since.is_some_and(|t| t > 5) && !self.desk.calm {
                    self.desk.loads.forget()
                }
                self.desk.measured = Some(now);
                self.desk.loads.ask(self.dock as isize);
                // Se dibuja al llegar la medida.
                turned.retain(|i| !load(i))
            }
        }
        for i in turned {
            self.paint_tile(i)
        }
        self.desk_schedule()
    }
    /// Lo que se mira cada dos segundos: enchufe, ventanas y escenas.
    pub fn desk_refresh(&mut self) {
        if self.desk.tiles.is_empty() {
            return;
        }
        self.desk_order();
        self.desk_look(false);
        let charge = load::charge();
        if charge != self.desk.charge {
            self.desk.charge = charge;
            self.desk_paint_kind("battery")
        }
        self.desk_outside();
        self.desk_stages()
    }
    /// Lo que muestran los widgets y viene de otras partes: agenda, volumen y Papelera.
    pub fn desk_outside(&mut self) {
        let has = |kind: &str| self.desk.tiles.iter().any(|t| t.face.spot.kind == kind);
        if has("agenda") {
            let next = self.agenda.next(12);
            if next != self.desk.out.agenda {
                self.desk.out.agenda = next;
                self.desk_paint_kind("agenda")
            }
        }
        let volume = self.panel.quick.sound.map(|s| (s.value, s.muted));
        if volume != self.desk.out.volume {
            self.desk.out.volume = volume;
            self.desk_paint_kind("volume")
        }
        let bin = self.extras.trash.map(|t| (t.items, t.bytes));
        if bin != self.desk.out.bin {
            self.desk.out.bin = bin;
            self.desk_paint_kind("bin")
        }
    }
    /// Llegó algo de un hilo.
    pub fn desk_ready(&mut self) {
        let loose = self.desk.behind.settle();
        if self.desk.loads.settle() {
            self.desk_paint_kind("system")
        }
        if self.panel.samples.settle()
            && self.opened()
            && self.panel.page == crate::panel::Page::Settings
        {
            self.panel()
        }
        for i in 0..self.desk.tiles.len() {
            let tile = &mut self.desk.tiles[i];
            let widget = &mut *tile.face.widget;
            let new = recovery::guarded(|| widget.settle()).unwrap_or(false);
            if new || loose && tile.face.back() == "text" {
                self.paint_tile(i)
            }
        }
        let mut changed = vec![];
        for (id, stage) in &mut self.desk.stages {
            if stage.listen().0 {
                changed.push(id.clone())
            }
        }
        for id in changed {
            if let Some(i) = self.desk.index(&id) {
                self.paint_tile(i)
            }
        }
    }
    /// La música cambió. El avance solo no cuenta: lo dibuja el reloj del widget.
    pub fn desk_music(&mut self) {
        if !self.desk.tiles.iter().any(|t| t.face.spot.kind == "music") {
            return;
        }
        let (now, began) = (
            Instant::now(),
            *self.desk.began.get_or_insert_with(Instant::now),
        );
        let new = self.media.select(&self.c).map(|s| {
            let past = if s.playing {
                now.duration_since(began).as_secs_f64() * s.rate
            } else {
                0.
            };
            Song {
                name: format!("{}|{}|{}|{:?}", s.id, s.title, s.artist, s.can),
                playing: s.playing,
                art: s.cover.as_ref().map_or(0, |c| c.key),
                start: s.at(now) - past,
            }
        });
        let same = match (&self.desk.song, &new) {
            (Some(a), Some(b)) => {
                (&a.name, a.playing, a.art) == (&b.name, b.playing, b.art)
                    && (a.start - b.start).abs() < 2.
            }
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.desk.song = new;
            self.desk_paint_kind("music");
            self.desk_schedule()
        }
    }
    pub fn desk_save(&mut self) {
        unsafe {
            KillTimer(self.dock, SAVE);
        }
        if let Some(s) = &mut self.panel.sheet {
            s.editor().flush()
        }
        self.desk.flush()
    }
    /// La nota cambió desde un panel: la vuelven a leer los widgets que la muestran.
    pub fn desk_reread(&mut self, id: &str) {
        self.desk_again(id, &["notes"])
    }
    /// La cambió algo que no es un widget ni un panel: la leen todos los que la muestran.
    pub fn page_changed(&mut self, id: &str) {
        self.desk_again(id, &["notes", "tasks"]);
        if let Some(s) = self.panel.sheet.as_mut().filter(|s| s.id == id) {
            s.editor().reread();
            if self.on_page(crate::Page::Note) {
                self.panel()
            }
        }
    }
    fn desk_again(&mut self, id: &str, kinds: &[&str]) {
        for i in 0..self.desk.tiles.len() {
            let spot = &self.desk.tiles[i].face.spot;
            let file = notes::path(spot);
            if kinds.contains(&&*spot.kind) && file.file_stem().is_some_and(|f| f == id) {
                self.ask_tile(i, |w, _| {
                    w.reread();
                    Reply::Redraw
                })
            }
        }
    }
    /// Una escena por widget que la pida, con el mismo criterio que la del escritorio.
    pub fn desk_stages(&mut self) {
        let mut wanted = vec![];
        for tile in &self.desk.tiles {
            let spot = &tile.face.spot;
            let id = tile.face.values.get("scene").and_then(Value::as_str);
            let id = id.filter(|id| spot.kind == "scene" && !tile.hidden && !id.is_empty());
            if let Some(id) = id.filter(|_| wanted.len() < SCENES) {
                wanted.push((spot.id.clone(), id.to_owned(), tile.at, tile.face.scale))
            }
        }
        let mut gone: Vec<String> = self.desk.stages.keys().cloned().collect();
        gone.retain(|k| !wanted.iter().any(|w| w.0 == *k));
        for key in gone {
            if let Some(mut stage) = self.desk.stages.remove(&key) {
                stage.close("")
            }
        }
        if wanted.is_empty() {
            return;
        }
        let power = stage::power();
        for (key, id, at, scale) in wanted {
            let Some((spec, options, may)) = self.box_scene(&key, &id, at, scale) else {
                continue;
            };
            let situation = stage::Situation {
                covered: vec![false],
                ..power.clone()
            };
            let song = self.media.select(&self.c);
            let system = &self.panel.system;
            let stage = self.desk.stages.entry(key.clone()).or_default();
            stage.dock = self.dock as isize;
            let before = stage.ready();
            stage.settle(Some((spec, options)), &situation, &self.c.scenes.battery);
            stage.theme(&self.t, self.c.dark());
            if may(Grant::Media) {
                stage.music(song)
            }
            if may(Grant::System) {
                stage.system(system.cpu, system.memory, stage::battery())
            }
            if before != stage.ready() {
                if let Some(i) = self.desk.index(&key) {
                    self.paint_tile(i)
                }
            }
        }
    }
    pub fn desk_read(&mut self, h: HWND, part: usize, what: uia::Do) {
        let Some(i) = self.desk.find(h).filter(|_| what == uia::Do::Press) else {
            return;
        };
        if let Some(act) = self.desk.tiles[i].face.hits.get(part).map(|h| h.2.clone()) {
            self.act(i, act)
        }
    }
    fn act(&mut self, i: usize, act: Act) {
        let id = self.desk.tiles[i].face.spot.id.clone();
        match act {
            Act::Run(a) => self.action(a),
            Act::Own(n) => self.ask_tile(i, |w, d| w.press(n, d)),
            Act::Options => self.action(Action::Desk(Do::Options(id))),
            Act::Remove => self.action(Action::Desk(Do::Remove(id))),
            Act::Retry => {
                let tile = &mut self.desk.tiles[i];
                if let Some(face) = Face::new(tile.face.spot.clone(), tile.face.scale) {
                    tile.face = face
                }
                self.paint_tile(i);
                self.desk_schedule()
            }
        }
    }
    fn point(&mut self, i: usize, at: Option<[i32; 2]>) {
        let face = &mut self.desk.tiles[i].face;
        let over = at.and_then(|at| face.hit(at)).map(|h| h.0);
        if face.over != over {
            face.over = over;
            self.paint_tile(i)
        }
    }
    /// Ratón y teclado de un widget. Devuelve si el mensaje era para él.
    pub fn desk_input(&mut self, msg: &MSG) -> bool {
        if self.edit_input(msg) {
            return true;
        }
        let Some(i) = self.desk.find(msg.hwnd) else {
            return false;
        };
        let at = self.desk.tiles[i].local(cursor());
        let down = |key: u16| unsafe { GetKeyState(key.into()) } < 0;
        match msg.message {
            WM_MOUSEMOVE => {
                track_leave(msg.hwnd);
                if self.desk.tiles[i].held {
                    self.ask_tile(i, |w, _| w.touch(Touch::Drag, at))
                } else {
                    self.point(i, Some(at));
                    self.queue_hint()
                }
            }
            0x02a3 => {
                self.point(i, None);
                self.hide_hint()
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.hide_hint();
                self.give_way(false);
                unsafe {
                    SetCapture(msg.hwnd);
                }
                let mut kept = false;
                let keep = &mut kept;
                self.ask_tile(i, |w, _| {
                    let reply = w.touch(Touch::Down, at);
                    *keep = reply != Reply::None;
                    reply
                });
                let tile = &mut self.desk.tiles[i];
                tile.held = kept;
                tile.pressed = tile.face.hit(at).filter(|_| !kept).map(|h| h.0);
                // Tocar otra cosa termina lo que se escribía en otro widget.
                if self.desk.typing.is_some_and(|t| t.0 != msg.hwnd) {
                    self.stop_typing(false)
                }
            }
            WM_LBUTTONUP => {
                let tile = &mut self.desk.tiles[i];
                let (held, pressed) = (std::mem::take(&mut tile.held), tile.pressed.take());
                let hit = tile.face.hit(at).cloned();
                unsafe {
                    ReleaseCapture();
                }
                if held {
                    self.ask_tile(i, |w, _| w.touch(Touch::Up, at))
                } else if let Some((_, _, act)) = hit.filter(|h| pressed == Some(h.0)) {
                    self.act(i, act)
                }
            }
            // Otra ventana se quedó con el puntero.
            m if m == WM_APP + 3 => {
                let tile = &mut self.desk.tiles[i];
                if tile.held && unsafe { GetCapture() } != msg.hwnd {
                    tile.held = false;
                    self.ask_tile(i, |w, _| w.touch(Touch::Lost, at))
                }
            }
            WM_RBUTTONUP => self.desk_menu(i),
            WM_MOUSEWHEEL => {
                let by = if (msg.wParam >> 16) as i16 > 0 { -1 } else { 1 };
                self.ask_tile(i, |w, _| w.wheel(by))
            }
            WM_KEYDOWN if self.desk.typing.is_some() => {
                let key = Key {
                    code: msg.wParam as u16,
                    shift: down(VK_SHIFT),
                    ctrl: down(VK_CONTROL) && !down(VK_MENU),
                };
                let own = matches!(
                    key.code,
                    VK_ESCAPE | VK_LEFT..=VK_DOWN | VK_PRIOR..=VK_HOME | VK_BACK | VK_DELETE
                );
                self.ask_tile(i, |w, _| w.key(key));
                // Lo demás sigue de largo hasta convertirse en una letra.
                return own || key.ctrl;
            }
            WM_CHAR if self.desk.typing.is_some() => {
                let unit = msg.wParam as u16;
                let units = match (unit, self.desk.high.take()) {
                    (0xd800..=0xdbff, _) => {
                        self.desk.high = Some(unit);
                        return true;
                    }
                    (0xdc00..=0xdfff, Some(high)) => vec![high, unit],
                    _ => vec![unit],
                };
                let letter = char::decode_utf16(units).next().and_then(|c| c.ok());
                if let Some(c) = letter.filter(|c| !c.is_control() || *c == '\r') {
                    self.ask_tile(i, |w, _| w.letter(c))
                }
            }
            // Alt + F4 termina de escribir: no cierra VEIL.
            m if m == WM_APP + 1 => self.stop_typing(true),
            WM_CLOSE => {}
            _ => return false,
        }
        true
    }
}
/// Nunca más de treinta cuadros por segundo.
fn period(every: Duration) -> i64 {
    every.as_millis().max(33) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(h: u16, m: u16, s: u16, ms: u16) -> SYSTEMTIME {
        SYSTEMTIME {
            wYear: 2026,
            wMonth: 12,
            wDay: 29,
            wHour: h,
            wMinute: m,
            wSecond: s,
            wMilliseconds: ms,
            ..Default::default()
        }
    }
    #[test]
    fn clocks_turn_on_the_hour() {
        let t = at(10, 59, 58, 250);
        assert_eq!(
            (
                until(&t, 1000),
                until(&t, 2000),
                until(&t, 60_000),
                until(&t, 40)
            ),
            (750, 1750, 1750, 30)
        );
        // El día cambia a la medianoche de acá.
        assert_eq!(until(&at(23, 59, 59, 0), 86_400_000), 1000);
        assert_eq!(until(&at(0, 0, 0, 0), 60_000), 60_000);
        assert_eq!(stamp(&at(0, 0, 0, 0)).rem_euclid(86_400_000), 0);
    }
    struct Bad(bool);
    impl Widget for Bad {
        fn paint(&mut self, _: &mut Paper, _: &Data) -> Result<(), String> {
            assert!(!self.0, "falla a propósito");
            Err("No hay datos".into())
        }
    }
    fn look<'a>(c: &'a Config, t: &'a Theme, load: &'a VecDeque<load::Sample>) -> Look<'a> {
        Look {
            c,
            t,
            now: at(10, 28, 0, 0),
            song: None,
            load,
            charge: Charge {
                percent: Some(64),
                plugged: false,
                left: Some(9000),
            },
            calm: false,
            typing: false,
            live: false,
            behind: 0xff30_4060,
            dock: 0,
            out: &OUT,
        }
    }
    static OUT: std::sync::LazyLock<Outside> = std::sync::LazyLock::new(Outside::sample);
    /// Uno que falla queda como una placa con salida; los demás ni se enteran.
    #[test]
    fn a_broken_widget_stays_alone() {
        crate::draw::init();
        let (c, load) = (Config::factory(), VecDeque::new());
        let t = Theme::with(&c, "", true);
        let look = look(&c, &t, &load);
        for (panics, why) in [(true, "Tuvo un problema"), (false, "No hay datos")] {
            for size in ["small", "medium"] {
                let mut face = Face::new(super::super::tests::spot("clock", size), 1.25).unwrap();
                face.widget = Box::new(Bad(panics));
                face.draw(&look, &mut Cache::default());
                assert_eq!(face.broken.as_deref(), Some(why));
                let acts: Vec<_> = face.hits.iter().map(|h| h.2.clone()).collect();
                assert_eq!(acts, [Act::Retry, Act::Remove]);
                // Ya roto, no se lo vuelve a llamar.
                assert_eq!(face.with(&look, |_, _| 7), 0);
            }
        }
    }
    /// Todos, en cada tamaño, fondo y escala: nada sensible se sale ni queda demasiado chico.
    #[test]
    fn every_widget_fits() {
        crate::draw::init();
        // Acá importan las medidas, no los dibujos: así tarda segundos y no minutos.
        craft::DRY.set(true);
        let mut c = Config::factory();
        c.clock12 = true;
        let load = (0..31)
            .map(|i| load::Sample {
                cpu: (i * 3) as u8,
                memory: 71,
                disk: 93,
                free: 40 << 30,
                down: 12 << 20,
                up: 900 << 10,
            })
            .collect();
        let song = media::sample();
        for mode in ["dark", "light"] {
            c.mode = mode.into();
            let t = Theme::with(&c, "", true);
            for k in &KINDS {
                // Cada diseño y cada color, no solo los tres primeros.
                let most = options(k.id).iter().map(|o| o.items.len()).max();
                for size in SIZES {
                    for n in 0..most.unwrap_or(0).max(3) {
                        let scale = [1., 1.25, 1.5][n % 3];
                        let mut spot = super::super::tests::spot(k.id, size);
                        for o in options(k.id) {
                            if let Some(item) = o.items.get(n % o.items.len().max(1)) {
                                spot.put(&o, &item.value.clone().into())
                            }
                        }
                        let mut look = look(&c, &t, &load);
                        look.song = (n > 0).then_some(&song);
                        look.typing = n == 1;
                        let mut face = Face::new(spot, scale).unwrap();
                        face.draw(&look, &mut Cache::default());
                        let what = format!("{} {size} ×{scale}", k.id);
                        assert_eq!(face.broken, None, "{what}");
                        let [w, h] = Grid::size(face.spot.cells());
                        assert_eq!(face.canvas.w, (w as f32 * scale).round() as i32, "{what}");
                        for ([x, y, cw, ch], name, _) in &face.hits {
                            let text = format!("{what} «{name}»");
                            assert!(*x >= 0 && *y >= 0 && x + cw <= w && y + ch <= h, "{text}");
                            assert!(*cw >= 24 && *ch >= 20 && !name.is_empty(), "{text}");
                        }
                    }
                }
            }
        }
    }
    /// Recién puestos, sin música ni cuentas andando, nadie se redibuja más de una vez por segundo.
    #[test]
    fn nothing_spins_at_rest() {
        crate::draw::init();
        craft::DRY.set(true);
        let (c, load) = (Config::factory(), VecDeque::new());
        let t = Theme::with(&c, "", true);
        for k in &KINDS {
            let spot = Spot {
                id: k.id.into(),
                ..offered(k.id)
            };
            let mut look = look(&c, &t, &load);
            let mut face = Face::new(spot, 1.).unwrap();
            face.draw(&look, &mut Cache::default());
            let every = face.with(&look, |w, d| w.every(d));
            let least = match k.id {
                // El segundero, y la mascota que a la noche duerme.
                "clock" => 1,
                "pet" => 0,
                _ => 2,
            };
            assert!(
                every.is_none_or(|e| e.as_secs() >= least),
                "{}: {every:?}",
                k.id
            );
            // En calma, con la batería baja o un juego abierto, ni eso.
            look.calm = true;
            let every = face.with(&look, |w, d| w.every(d));
            assert!(
                every.is_none_or(|e| e.as_secs() >= 2),
                "{} en calma: {every:?}",
                k.id
            )
        }
    }
    /// Al editar, un texto suelto se dibuja de nuevo para la placa que lo sostiene.
    #[test]
    fn loose_text_is_not_reused() {
        crate::draw::init();
        let (c, load) = (Config::factory(), VecDeque::new());
        let t = Theme::with(&c, "", true);
        for (back, same) in [("glass", true), ("solid", true), ("text", false)] {
            let mut spot = super::super::tests::spot("clock", "medium");
            let list = options("clock");
            let o = list.iter().find(|o| o.id == "back").unwrap();
            spot.put(o, &back.into());
            let mut face = Face::new(spot.clone(), 1.).unwrap();
            face.draw(&look(&c, &t, &load), &mut Cache::default());
            assert_eq!(face.shows(&spot, 1.), same, "{back}")
        }
    }
    #[test]
    fn what_is_behind_a_text() {
        // Mitad negra y mitad azul, en una pantalla más ancha que la imagen.
        let data = (0..100 * 100)
            .flat_map(|i| [if i % 100 < 50 { 0 } else { 255 }, 0, 0, 255].map(|v: u8| v))
            .collect();
        let b = Behind {
            picture: Some(([100, 100], data)),
            ..Default::default()
        };
        let screen = RECT {
            left: 1000,
            top: 0,
            right: 3000,
            bottom: 1000,
        };
        assert_eq!(b.color([1100, 100, 300, 300], screen), Some(0xff00_0000));
        assert_eq!(b.color([2500, 600, 300, 300], screen), Some(0xff00_00ff));
        assert_eq!(Behind::default().color([0; 4], screen), None);
    }
}
