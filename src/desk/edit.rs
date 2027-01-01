//! Modo edición del escritorio: se arrastra con guía, se cambia el tamaño desde la esquina y se
//! guarda todo junto.
use super::{
    grid::{Block, Grid},
    *,
};
use crate::{cursor, displays, glass, monitor_key, recovery, visible, Display, Ui};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Bandeja: ancho, lugar de cada widget y columnas.
const W: i32 = 660;
const CARD: [i32; 2] = [100, 58];
const COLUMNS: i32 = 6;
/// Lado de la esquina que cambia el tamaño y del botón que quita.
const CORNER: i32 = 26;
const CLOSE: u32 = WM_APP + 1;
const LOST: u32 = WM_APP + 3;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Side,
    Cancel,
    Save,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus {
    Spot(usize),
    Corner(usize),
    Drop(usize),
    Kind(usize),
    Button(Step),
    /// Lo que queda de la bandeja: no hace nada, pero tapa.
    Plate,
}
/// El que se lleva en la mano. Mientras tanto no está en la lista.
struct Held {
    index: usize,
    spot: Spot,
    /// Como estaba: Esc lo devuelve. Nada si salió de la bandeja.
    home: Option<Spot>,
    /// Del puntero a su esquina, en píxeles.
    grab: [i32; 2],
    start: POINT,
    moved: bool,
    sizing: bool,
    /// Celda donde caería.
    cell: Option<[i32; 2]>,
}
pub struct Editor {
    pub monitor: isize,
    pub hwnd: HWND,
    list: Vec<Spot>,
    screens: Vec<(String, Grid)>,
    main: usize,
    /// Pantalla que se edita, dentro de `screens`.
    own: usize,
    pub work: RECT,
    scale: f32,
    pub canvas: Canvas,
    /// Lo que no se mueve mientras se arrastra.
    base: Vec<u8>,
    pictures: BTreeMap<String, ([i32; 2], Canvas)>,
    held: Option<Held>,
    focus: Option<Focus>,
    over: Option<Focus>,
    /// La bandeja, arriba en lugar de abajo.
    high: bool,
    targets: Vec<([i32; 4], Focus)>,
    /// Ya tuvo el teclado: si lo pierde, se guarda y se cierra.
    pub seen: bool,
}
impl Drop for Editor {
    fn drop(&mut self) {
        glass::forget(self.hwnd);
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
impl Editor {
    fn grid(&self) -> &Grid {
        &self.screens[self.own].1
    }
    /// Los de esta pantalla, con la celda donde se ven.
    fn here(&self) -> Vec<(usize, [i32; 2])> {
        let all = spread(&self.list, &self.screens, self.main);
        let own = all.into_iter().filter(|p| p.1 == self.own);
        own.map(|(i, _, cell)| (i, cell)).collect()
    }
    fn used(&self) -> Vec<Block> {
        let here = self.here().into_iter();
        here.map(|(i, cell)| (cell, self.list[i].cells())).collect()
    }
    /// Deja un widget en una celda de esta pantalla.
    fn settle(&mut self, index: usize, mut spot: Spot, cell: [i32; 2]) {
        spot.cell = cell;
        spot.screen.clone_from(&self.screens[self.own].0);
        let index = index.min(self.list.len());
        self.list.insert(index, spot);
        self.focus = Some(Focus::Spot(index))
    }
    fn fresh(&self, kind: usize) -> Spot {
        let kind = KINDS[kind].id;
        Spot {
            id: fresh_id(&self.list, kind, notes::taken),
            ..pages::shown(&self.list, offered(kind))
        }
    }
    /// Agrega uno en el primer hueco. Devuelve si había lugar.
    fn add(&mut self, kind: usize) -> bool {
        let spot = self.fresh(kind);
        let cell = self.grid().free([0, 0], spot.cells(), &self.used());
        let room = self.list.len() < MOST;
        if let Some(cell) = cell.filter(|_| room) {
            self.settle(self.list.len(), spot, cell);
            return true;
        }
        false
    }
    fn remove(&mut self, i: usize) {
        self.list.remove(i);
        self.focus = None
    }
    /// Corre el elegido hasta el próximo lugar libre en esa dirección.
    fn shift(&mut self, i: usize, [dx, dy]: [i32; 2]) {
        let Some((_, from)) = self.here().into_iter().find(|h| h.0 == i) else {
            return;
        };
        let spot = self.list.remove(i);
        let (used, size) = (self.used(), spot.cells());
        let mut cell = from;
        for n in 1.. {
            let next = [from[0] + dx * n, from[1] + dy * n];
            if self.grid().hold(next, size) != next {
                break;
            }
            if !used.iter().any(|u| grid::hit(*u, (next, size))) {
                cell = next;
                break;
            }
        }
        self.settle(i, spot, cell)
    }
    /// Cambia el tamaño si entra; si no, queda como estaba.
    fn resize(&mut self, i: usize, by: [i32; 2]) {
        let Some((_, from)) = self.here().into_iter().find(|h| h.0 == i) else {
            return;
        };
        let mut spot = self.list.remove(i);
        let size = spot.resized(by);
        let before = std::mem::replace(&mut spot.size, size);
        let cell = self.grid().free(from, spot.cells(), &self.used());
        if cell.is_none() {
            spot.size = before
        }
        self.settle(i, spot, cell.unwrap_or(from))
    }
    /// Sigue al puntero. Devuelve si cambió dónde caería.
    fn drag(&mut self, p: POINT) -> bool {
        let (grid, used) = (*self.grid(), self.used());
        let far = 4. * self.scale;
        let Some(h) = &mut self.held else {
            return false;
        };
        h.moved |= ((p.x - h.start.x).abs() + (p.y - h.start.y).abs()) as f32 > far;
        if !h.moved {
            return false;
        }
        let before = (h.cell, h.spot.size.clone());
        if h.sizing {
            let from = h.home.as_ref().map_or(h.spot.cell, |s| s.cell);
            let [x, y, ..] = grid.area(from, [1, 1]);
            let step = (grid::CELL + grid::GAP) as f32 * grid.scale;
            let cells = |v: i32, from: i32| (((v - from) as f32) / step).round().max(1.) as i32;
            let want = [cells(p.x + h.grab[0], x), cells(p.y + h.grab[1], y)];
            let new = h.spot.sized_like(want);
            let old = std::mem::replace(&mut h.spot.size, new);
            match grid.free(from, h.spot.cells(), &used) {
                Some(cell) => h.cell = Some(cell),
                None => h.spot.size = old,
            }
        } else {
            let size = h.spot.cells();
            let near = grid.near([p.x - h.grab[0], p.y - h.grab[1]], size);
            h.cell = grid.free(near, size, &used)
        }
        before != (h.cell, h.spot.size.clone())
    }
    /// Suelta lo que se lleva. Sin `keep`, vuelve a donde estaba.
    fn release(&mut self, keep: bool) {
        let Some(h) = self.held.take() else { return };
        let fresh = h.home.is_none();
        match (h.cell, h.home) {
            (Some(cell), _) if keep && h.moved => self.settle(h.index, h.spot, cell),
            (_, Some(home)) => {
                self.list.insert(h.index, home);
                self.focus = Some(Focus::Spot(h.index))
            }
            // Un clic en la bandeja, sin arrastrar, lo pone en el primer hueco.
            _ if keep && fresh && !h.moved => {
                let kind = KINDS.iter().position(|k| k.id == h.spot.kind);
                self.add(kind.unwrap_or(0));
            }
            _ => {}
        }
    }
    /// Dónde está en la pantalla una tarjeta o un botón de la bandeja, por su nombre.
    #[cfg(debug_assertions)]
    pub fn place(&self, name: &str) -> Option<[i32; 4]> {
        let what = match name {
            "Cancelar" => Focus::Button(Step::Cancel),
            "Guardar" => Focus::Button(Step::Save),
            _ => Focus::Kind(KINDS.iter().position(|k| k.name == name)?),
        };
        let ([x, y, w, h], _) = *self.targets.iter().find(|t| t.1 == what)?;
        Some([x + self.work.left, y + self.work.top, w, h])
    }
    fn stops(&self) -> Vec<Focus> {
        let mut here = self.here();
        here.sort_by_key(|(_, [x, y])| (*y, *x));
        let mut out: Vec<_> = here.into_iter().map(|h| Focus::Spot(h.0)).collect();
        out.extend((0..KINDS.len()).map(Focus::Kind));
        out.extend([Step::Side, Step::Cancel, Step::Save].map(Focus::Button));
        out
    }
    fn walk(&mut self, delta: i32) {
        let stops = self.stops();
        let n = stops.len() as i32;
        let now = self.focus.and_then(|f| stops.iter().position(|s| *s == f));
        let i = match now {
            Some(i) => (i as i32 + delta).rem_euclid(n),
            None if delta > 0 => 0,
            None => n - 1,
        };
        self.focus = Some(stops[i as usize])
    }
    fn hit(&self, p: POINT) -> Option<Focus> {
        let (x, y) = (p.x - self.work.left, p.y - self.work.top);
        let on = |[l, t, w, h]: [i32; 4]| (l..l + w).contains(&x) && (t..t + h).contains(&y);
        self.targets.iter().rev().find(|t| on(t.0)).map(|t| t.1)
    }
    /// Rectángulo en el lienzo de un widget puesto en una celda.
    fn area(&self, cell: [i32; 2], size: [i32; 2]) -> [i32; 4] {
        let [x, y, w, h] = self.grid().area(cell, size);
        [x - self.work.left, y - self.work.top, w, h]
    }
    fn picture(&self, id: &str, area: [i32; 4]) {
        if let Some((_, picture)) = self.pictures.get(id) {
            self.canvas.place(picture, area)
        }
    }
    /// Todo menos lo que se lleva en la mano.
    fn board(&mut self, t: &Theme) {
        let px = |v: i32| (v as f32 * self.scale).round() as i32;
        let (r, thin) = (px(t.radius.min(24)), (1.5 * self.scale).max(1.));
        let mut targets = vec![];
        let b = &self.canvas;
        b.clear();
        b.scale(1.);
        b.rect(0, 0, b.w, b.h, 0, crate::theme::alpha(t.bg, 0.5));
        let grid = self.grid();
        for y in 0..grid.rows {
            for x in 0..grid.columns {
                b.stroke(self.area([x, y], [1, 1]), r, 1., t.soft(0.16))
            }
        }
        for (i, cell) in self.here() {
            let spot = &self.list[i];
            let area = self.area(cell, spot.cells());
            let [x, y, w, h] = area;
            // Sin esto la grilla se vería a través del cristal.
            b.rect(x, y, w, h, r, crate::theme::alpha(t.bg, 0.92));
            self.picture(&spot.id, area);
            let on = [self.focus, self.over].contains(&Some(Focus::Spot(i)))
                || [Focus::Corner(i), Focus::Drop(i)]
                    .map(Some)
                    .contains(&self.over);
            targets.push((area, Focus::Spot(i)));
            if !on {
                b.stroke(area, r, 1., t.soft(0.4));
                continue;
            }
            b.stroke(area, r, 2. * thin, t.accent);
            let side = px(CORNER);
            let drop = [x + w - side - px(4), y + px(4), side, side];
            b.rect(drop[0], drop[1], side, side, side / 2, t.bg | 0xff00_0000);
            b.glyph("\u{e711}", drop, px(11), t.fg);
            targets.push((drop, Focus::Drop(i)));
            if find(&spot.kind).is_some_and(|k| k.sizes.len() != 1) {
                let corner = [x + w - side, y + h - side, side, side];
                let at = |v: i32| (corner[0] + side - px(v)) as f32;
                let low = (corner[1] + side) as f32;
                for v in [8, 13] {
                    let line = [[at(v), low - 6. * self.scale], [at(6), low - px(v) as f32]];
                    b.trail(&line, 2. * thin, t.accent)
                }
                targets.push((corner, Focus::Corner(i)))
            }
        }
        // Mientras se arrastra, la bandeja no tapa nada.
        if self.held.as_ref().is_none_or(|h| !h.moved) {
            self.tray(t, &mut targets)
        }
        self.targets = targets;
        self.base = self.canvas.snapshot()
    }
    fn tray(&self, t: &Theme, targets: &mut Vec<([i32; 4], Focus)>) {
        let b = &self.canvas;
        let rows = (KINDS.len() as i32 + COLUMNS - 1) / COLUMNS;
        let h = 74 + rows * (CARD[1] + 6) + 54;
        let k = self.scale.min((b.w - 16) as f32 / W as f32);
        let k = k.min((b.h - 16) as f32 / h as f32);
        let px = |v: i32| (v as f32 * k).round() as i32;
        let left = (b.w - px(W)) / 2;
        let top = if self.high {
            px(14)
        } else {
            b.h - px(h) - px(14)
        };
        let mut put = |[x, y, w, h]: [i32; 4], what| {
            targets.push(([left + px(x), top + px(y), px(w), px(h)], what));
            let on = self.focus == Some(what);
            (on, self.over == Some(what))
        };
        // La placa entera frena el clic: no agarra lo que tapa.
        put([0, 0, W, h], Focus::Plate);
        let card = Canvas::new(px(W), px(h));
        card.scale(k);
        card.clear();
        let solid = t.bg | 0xff00_0000;
        card.pane([0, 0, W, h], t.radius.min(24), solid, t, 1.);
        card.text(
            tr!("Editar escritorio"),
            [20, 12, 300, 30],
            17,
            t.fg,
            true,
            false,
        );
        let about = [self.over, self.focus].into_iter().flatten().find_map(|f| {
            let Focus::Kind(i) = f else { return None };
            Some(tr!(KINDS[i].about))
        });
        let hint =
            tr!("Arrastrá para mover; desde la esquina cambiás el tamaño. Supr quita el elegido.");
        let line = [20, 42, W - 40, 24];
        card.text(about.unwrap_or(hint), line, 13, t.muted, false, false);
        for (i, kind) in KINDS.iter().enumerate() {
            let n = i as i32;
            let [w, h] = CARD;
            let area = [18 + n % COLUMNS * (w + 5), 74 + n / COLUMNS * (h + 6), w, h];
            let (on, over) = put(area, Focus::Kind(i));
            let [x, y, ..] = area;
            card.rect(x, y, w, h, t.inner, t.soft(if over { 0.16 } else { 0.08 }));
            if on {
                card.outline(area, t.inner, t.accent)
            }
            card.glyph(kind.icon, [x, y + 6, w, 26], 17, t.accent);
            card.text(
                tr!(kind.name),
                [x + 2, y + 32, w - 4, 20],
                12,
                t.fg,
                false,
                true,
            )
        }
        let side = if self.high {
            tr!("Bandeja abajo")
        } else {
            tr!("Bandeja arriba")
        };
        for (x, w, name, step) in [
            (18, 140, side, Step::Side),
            (W - 18 - 266, 130, tr!("Cancelar"), Step::Cancel),
            (W - 18 - 130, 130, tr!("Guardar"), Step::Save),
        ] {
            let area = [x, h - 50, w, 36];
            let (on, over) = put(area, Focus::Button(step));
            let main = step == Step::Save;
            let fill = if main {
                t.tile
            } else {
                t.soft(if over { 0.16 } else { 0.08 })
            };
            card.rect(x, h - 50, w, 36, t.inner, fill);
            if on {
                card.outline(area, t.inner, t.accent)
            }
            card.text(name, area, 13, t.fg, main, true)
        }
        b.place(&card, [left, top, card.w, card.h])
    }
    fn paint(&self, t: &Theme) {
        self.canvas.blend(&self.base, 1.);
        if let Some(h) = self.held.as_ref().filter(|h| h.moved) {
            let b = &self.canvas;
            let r = (t.radius.min(24) as f32 * self.scale).round() as i32;
            let size = h.spot.cells();
            if let Some(cell) = h.cell {
                let area = self.area(cell, size);
                let [x, y, w, tall] = area;
                // Una guía de punta a punta cuando quedaría justo en el medio de la pantalla.
                if self.grid().centered(cell, size) {
                    let wide = (2. * self.scale).round().max(1.) as i32;
                    b.rect(x + (w - wide) / 2, 0, wide, b.h, 0, t.accent)
                }
                b.rect(x, y, w, tall, r, crate::theme::alpha(t.accent, 0.22));
                if h.sizing {
                    self.picture(&h.spot.id, area)
                }
                b.stroke(area, r, 3. * self.scale, t.accent)
            }
            if !h.sizing {
                let [w, tall] = Grid::size(size).map(|v| (v as f32 * self.scale) as i32);
                let p = cursor();
                let x = p.x - h.grab[0] - self.work.left;
                let y = p.y - h.grab[1] - self.work.top;
                self.picture(&h.spot.id, [x, y, w, tall])
            }
        }
        self.canvas
            .present(self.hwnd, self.work.left, self.work.top, 255)
    }
}
impl Ui {
    /// Pantallas con su identificador y su grilla, y cuál es la del dock.
    pub fn desk_screens(&self) -> (Vec<Display>, Vec<(String, Grid)>, usize) {
        let screens = displays();
        let grid = |d: &Display| Grid::new(self.free(d), 0, d.scale, d.middle());
        let grids = screens.iter().map(|d| (monitor_key(d.id), grid(d)));
        let grids = grids.collect();
        let main = screens.iter().position(|d| d.id == self.screen.0);
        (screens, grids, main.unwrap_or(0))
    }
    /// Pone uno en el primer hueco de la pantalla del dock, sin pasar por el modo edición.
    pub fn add_widget(&mut self, kind: &str) {
        let name = find(kind).map_or("Widget", |k| tr!(k.name));
        self.panel.status = match self.put_widget(kind) {
            Some(_) => say!(
                "{name}: ya está en el escritorio",
                "{name}: already on the desktop"
            ),
            None => tr!("No queda lugar en el escritorio. Quitá o achicá alguno").into(),
        };
        if self.opened() {
            self.panel()
        }
    }
    /// Lo mismo, sin decir nada: el identificador del nuevo, si había lugar.
    pub fn put_widget(&mut self, kind: &str) -> Option<String> {
        let (_, screens, main) = self.desk_screens();
        let mut c = self.c.clone();
        let mut spot = Spot {
            id: fresh_id(&c.desk, kind, notes::taken),
            screen: screens[main].0.clone(),
            ..pages::shown(&c.desk, offered(kind))
        };
        let all = spread(&c.desk, &screens, main).into_iter();
        let own = all.filter(|p| p.1 == main);
        let used: Vec<Block> = own.map(|(i, _, at)| (at, c.desk[i].cells())).collect();
        let free = screens[main].1.free([0, 0], spot.cells(), &used);
        spot.cell = free.filter(|_| c.desk.len() < MOST)?;
        let id = spot.id.clone();
        c.desk.push(spot);
        c.show_desk = true;
        self.replace(c);
        Some(id)
    }
    /// Abre el modo edición en una pantalla, con un widget elegido si se dice cuál.
    pub fn edit_desk(&mut self, monitor: isize, id: Option<&str>) {
        if recovery::safe() || self.invalid {
            return;
        }
        self.close_desk_edit(true);
        self.dismiss(false);
        self.set_aside(true);
        self.menu.hide(false);
        self.hide_hint();
        self.peek.hide();
        self.close_editor(false);
        self.stop_typing(false);
        self.desk_save();
        self.begin_desk_edit(monitor, id);
        let hwnd = self.desk.edit.as_ref().map(|e| e.hwnd);
        let Some(hwnd) = hwnd else { return };
        visible(hwnd, true);
        self.desk_cover();
        unsafe {
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
        }
    }
    /// Arma y dibuja el modo edición sin mostrarlo.
    pub fn begin_desk_edit(&mut self, monitor: isize, id: Option<&str>) {
        let (displays, screens, main) = self.desk_screens();
        let own = displays.iter().position(|d| d.id == monitor);
        let own = own.unwrap_or(main);
        let d = displays[own];
        let r = d.work;
        let list = self.c.desk.clone();
        let index = id.and_then(|id| list.iter().position(|s| s.id == id));
        self.desk.edit = Some(Editor {
            monitor: d.id,
            hwnd: crate::window(tr!("VEIL · Editar escritorio"), true, true),
            list,
            screens,
            main,
            own,
            work: r,
            scale: d.scale,
            canvas: Canvas::new((r.right - r.left).max(1), (r.bottom - r.top).max(1)),
            base: vec![],
            pictures: BTreeMap::new(),
            held: None,
            focus: index.map(Focus::Spot),
            over: None,
            high: false,
            targets: vec![],
            seen: false,
        });
        self.draw_desk_edit()
    }
    /// Un reloj de dos celdas a punto de quedar en el medio, con su guía.
    #[cfg(debug_assertions)]
    pub fn preview_middle(&mut self) {
        let own = std::mem::take(&mut self.c.desk);
        self.desk.pretend();
        let half = self.desk_screens().1[0].1.columns / 2;
        let spot = |kind: &str, cell| Spot {
            cell,
            size: "small".into(),
            ..super::sample(kind)
        };
        self.c.desk = vec![
            spot("calendar", [0, 0]),
            spot("weather", [half * 2 - 2, 0]),
            spot("music", [half - 3, 3]),
            spot("system", [half + 1, 3]),
        ];
        self.begin_desk_edit(self.screen.0, None);
        if let Some(e) = &mut self.desk.edit {
            e.held = Some(Held {
                index: 4,
                spot: Spot {
                    size: "medium".into(),
                    ..spot("clock", [half - 1, 0])
                },
                home: None,
                grab: [0, 0],
                start: POINT { x: 0, y: 0 },
                moved: true,
                sizing: true,
                cell: Some([half - 1, 0]),
            })
        }
        self.draw_desk_edit();
        if let Some(e) = self.desk.edit.take() {
            let sheet = Canvas::new(e.canvas.w, e.canvas.h);
            let all = [0, 0, sheet.w, sheet.h];
            sheet.photo(&crate::draw::sample_photo([640, 360]), [640, 360], all, 0);
            sheet.place(&e.canvas, all);
            sheet.save("widgets-centro.preview.png")
        }
        self.c.desk = own
    }
    /// Dibuja los que faltan o cambiaron de tamaño.
    fn desk_pictures(&mut self) {
        let Some(mut e) = self.desk.edit.take() else {
            return;
        };
        let held = e.held.as_ref().map(|h| &h.spot);
        let here: Vec<Spot> = e.here().into_iter().map(|h| e.list[h.0].clone()).collect();
        for spot in here.iter().chain(held) {
            let size = spot.cells();
            if e.pictures.get(&spot.id).is_some_and(|p| p.0 == size) {
                continue;
            }
            let picture = self.desk_picture(spot, e.scale, self.t.bg | 0xff00_0000);
            e.pictures.insert(spot.id.clone(), (size, picture));
        }
        self.desk.edit = Some(e)
    }
    fn draw_desk_edit(&mut self) {
        self.desk_pictures();
        if let Some(e) = &mut self.desk.edit {
            e.board(&self.t);
            e.paint(&self.t)
        }
    }
    pub fn close_desk_edit(&mut self, save: bool) {
        let Some(mut e) = self.desk.edit.take() else {
            return;
        };
        unsafe {
            ReleaseCapture();
        }
        e.release(save);
        let list = std::mem::take(&mut e.list);
        drop(e);
        let mut c = self.c.clone();
        if save && list != c.desk {
            c.show_desk = true;
            c.desk = list;
            self.save(c)
        }
        self.desk_sync();
        self.set_aside(false)
    }
    fn hold_spot(&mut self, held: Held) {
        let Some(e) = &mut self.desk.edit else { return };
        e.focus = None;
        e.held = Some(held);
        unsafe {
            SetCapture(e.hwnd);
        }
    }
    fn press_edit(&mut self, p: POINT) {
        let Some(e) = &mut self.desk.edit else { return };
        match e.hit(p) {
            Some(Focus::Kind(kind)) if e.list.len() < MOST => {
                let spot = e.fresh(kind);
                let [w, h] = Grid::size(spot.cells()).map(|v| (v as f32 * e.scale) as i32 / 2);
                let index = e.list.len();
                self.hold_spot(Held {
                    index,
                    spot,
                    home: None,
                    grab: [w, h],
                    start: p,
                    moved: false,
                    sizing: false,
                    cell: None,
                })
            }
            Some(what @ (Focus::Spot(i) | Focus::Corner(i))) => {
                let Some((_, cell)) = e.here().into_iter().find(|h| h.0 == i) else {
                    return;
                };
                let sizing = matches!(what, Focus::Corner(_));
                let home = e.list.remove(i);
                let [x, y, w, h] = e.grid().area(cell, home.cells());
                let grab = if sizing {
                    [x + w - p.x, y + h - p.y]
                } else {
                    [p.x - x, p.y - y]
                };
                let mut spot = home.clone();
                spot.cell = cell;
                let mut from = home.clone();
                from.cell = if sizing { cell } else { home.cell };
                self.hold_spot(Held {
                    index: i,
                    spot,
                    home: Some(from),
                    grab,
                    start: p,
                    moved: false,
                    sizing,
                    cell: Some(cell),
                })
            }
            other => {
                e.focus = other;
                self.draw_desk_edit()
            }
        }
    }
    fn step_edit(&mut self, step: Step) {
        match step {
            Step::Save => self.close_desk_edit(true),
            Step::Cancel => self.close_desk_edit(false),
            Step::Side => {
                if let Some(e) = &mut self.desk.edit {
                    e.high = !e.high
                }
                self.draw_desk_edit()
            }
        }
    }
    fn key_edit(&mut self, key: u16) -> bool {
        let down = |key: u16| unsafe { GetKeyState(key.into()) } < 0;
        let Some(e) = &mut self.desk.edit else {
            return false;
        };
        let way = match key {
            VK_LEFT => [-1, 0],
            VK_RIGHT => [1, 0],
            VK_UP => [0, -1],
            VK_DOWN => [0, 1],
            _ => [0, 0],
        };
        match (key, e.focus) {
            // Primero suelta lo que lleva; la segunda vez cancela todo.
            (VK_ESCAPE, _) if e.held.is_some() => {
                e.release(false);
                unsafe {
                    ReleaseCapture();
                }
            }
            (VK_ESCAPE, _) => {
                self.close_desk_edit(false);
                return true;
            }
            (VK_RETURN | VK_SPACE, Some(Focus::Button(step))) => {
                self.step_edit(step);
                return true;
            }
            (VK_RETURN, _) => {
                self.close_desk_edit(true);
                return true;
            }
            (VK_SPACE, Some(Focus::Kind(i))) => {
                e.add(i);
            }
            (VK_TAB, _) => e.walk(if down(VK_SHIFT) { -1 } else { 1 }),
            (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN, Some(Focus::Spot(i))) => {
                if down(VK_CONTROL) {
                    e.resize(i, way)
                } else {
                    e.shift(i, way)
                }
            }
            (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN, _) => e.walk(way[0] + way[1]),
            (VK_DELETE | VK_BACK, Some(Focus::Spot(i))) => e.remove(i),
            _ => return false,
        }
        self.draw_desk_edit();
        true
    }
    /// Mensajes de la ventana del modo edición.
    pub fn edit_input(&mut self, msg: &MSG) -> bool {
        let Some(e) = &mut self.desk.edit else {
            return false;
        };
        if msg.hwnd != e.hwnd {
            return false;
        }
        let p = cursor();
        match msg.message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.press_edit(p),
            WM_MOUSEMOVE => {
                if let Some(h) = &e.held {
                    let before = h.moved;
                    e.drag(p);
                    let moved = e.held.as_ref().is_some_and(|h| h.moved);
                    if moved && !before {
                        // Recién ahora se va la bandeja.
                        self.draw_desk_edit()
                    } else if moved {
                        self.desk_pictures();
                        if let Some(e) = &self.desk.edit {
                            e.paint(&self.t)
                        }
                    }
                } else {
                    let over = e.hit(p);
                    if e.over != over {
                        e.over = over;
                        self.draw_desk_edit()
                    }
                }
            }
            WM_LBUTTONUP => {
                unsafe {
                    ReleaseCapture();
                }
                if e.held.is_some() {
                    e.release(true);
                    return {
                        self.draw_desk_edit();
                        true
                    };
                }
                match e.hit(p).filter(|h| e.focus == Some(*h)) {
                    Some(Focus::Button(step)) => self.step_edit(step),
                    Some(Focus::Drop(i)) => {
                        e.remove(i);
                        self.draw_desk_edit()
                    }
                    _ => {}
                }
            }
            WM_KEYDOWN => return self.key_edit(msg.wParam as u16),
            WM_CLOSE | CLOSE => self.close_desk_edit(false),
            LOST if unsafe { GetCapture() } != msg.hwnd => {
                e.release(false);
                self.draw_desk_edit()
            }
            LOST | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONUP | WM_MOUSEWHEEL => {}
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Editor {
        crate::draw::init();
        let work = RECT {
            left: 0,
            top: 0,
            right: 1366,
            bottom: 728,
        };
        let spot = |kind: &str, size: &str, cell| Spot {
            cell,
            ..super::super::tests::spot(kind, size)
        };
        Editor {
            monitor: 0,
            hwnd: std::ptr::null_mut(),
            list: vec![
                spot("clock", "medium", [0, 0]),
                spot("calendar", "medium", [2, 0]),
                spot("notes", "large", [4, 0]),
            ],
            screens: vec![("A".into(), Grid::new(work, 0, 1., 683))],
            main: 0,
            own: 0,
            work,
            scale: 1.,
            canvas: Canvas::new(1366, 728),
            base: vec![],
            pictures: BTreeMap::new(),
            held: None,
            focus: None,
            over: None,
            high: false,
            targets: vec![],
            seen: false,
        }
    }
    fn hold(e: &mut Editor, i: usize, sizing: bool) {
        let home = e.list.remove(i);
        e.held = Some(Held {
            index: i,
            spot: home.clone(),
            home: Some(home),
            grab: [0, 0],
            start: POINT { x: 0, y: 0 },
            moved: false,
            sizing,
            cell: None,
        })
    }
    #[test]
    fn drag_never_overlaps() {
        let mut e = sample();
        let before = e.list.clone();
        hold(&mut e, 0, false);
        // Encima del calendario: cae en el hueco libre más cercano.
        let [x, y, ..] = e.grid().area([2, 1], [1, 1]);
        assert!(e.drag(POINT { x, y }));
        let cell = e.held.as_ref().unwrap().cell.unwrap();
        assert_eq!(cell, [2, 2]);
        e.release(true);
        assert_eq!((e.list[0].cell, e.list[0].screen.as_str()), ([2, 2], "A"));
        assert_eq!(e.focus, Some(Focus::Spot(0)));
        assert_eq!(e.list[1..], before[1..]);
        // Esc devuelve lo que se llevaba; soltar sin mover, también.
        let before = e.list.clone();
        for keep in [false, true] {
            hold(&mut e, 1, false);
            if !keep {
                e.drag(POINT { x: 900, y: 500 });
            }
            e.release(keep);
            assert_eq!(e.list, before);
        }
    }
    #[test]
    fn sizes_from_the_corner_and_the_keyboard() {
        let mut e = sample();
        hold(&mut e, 0, true);
        // Hacia abajo y a la derecha: el reloj grande no entra entre los otros y se corre.
        assert!(e.drag(POINT { x: 420, y: 210 }));
        e.release(true);
        assert_eq!(e.list[0].cells(), [4, 2]);
        let block = |e: &Editor, i: usize| (e.list[i].cell, e.list[i].cells());
        assert!((1..3).all(|i| !grid::hit(block(&e, 0), block(&e, i))));
        e.resize(0, [-1, 0]);
        assert_eq!(e.list[0].cells(), [2, 1]);
        // Un calendario no cambia.
        let before = e.list[1].clone();
        e.resize(1, [1, 0]);
        assert_eq!(e.list[1].cells(), before.cells());
    }
    #[test]
    fn arrows_jump_over_neighbours() {
        let mut e = sample();
        e.shift(0, [1, 0]);
        assert_eq!(e.list[0].cell, [8, 0], "salta el calendario y las notas");
        e.shift(0, [0, -1]);
        assert_eq!(e.list[0].cell, [8, 0], "arriba no hay más");
        e.shift(0, [-1, 0]);
        assert_eq!(e.list[0].cell, [0, 0]);
        e.remove(0);
        assert_eq!((e.list.len(), e.focus), (2, None));
        assert!(e.add(0));
        assert_eq!((e.list[2].id.as_str(), e.list[2].cell), ("clock", [0, 0]));
        for _ in 0..200 {
            e.add(1);
        }
        assert!(e.list.len() <= MOST && valid(&e.list));
    }
    #[test]
    fn everything_is_reachable() {
        let mut e = sample();
        let t = Theme::with(&Config::factory(), "", true);
        for high in [false, true] {
            e.high = high;
            for i in 0..3 {
                e.focus = Some(Focus::Spot(i));
                e.board(&t);
                let has = |f| e.targets.iter().any(|t| t.1 == f);
                assert!(has(Focus::Drop(i)));
                assert_eq!(has(Focus::Corner(i)), i != 1);
                assert!((0..KINDS.len()).all(|i| has(Focus::Kind(i))));
                assert!([Step::Side, Step::Cancel, Step::Save]
                    .into_iter()
                    .all(|s| has(Focus::Button(s))));
            }
            // Entre dos tarjetas de la bandeja no se agarra lo que hay detrás.
            let plate = e.targets.iter().find(|t| t.1 == Focus::Plate).unwrap().0;
            let (x, y) = (plate[0] + 4, plate[1] + 4);
            assert_eq!(e.hit(POINT { x, y }), Some(Focus::Plate));
            for (a, f) in &e.targets {
                assert!(a[2] >= 24 && a[3] >= 24, "{f:?}");
                assert!(a[0] >= 0 && a[1] >= 0 && a[0] + a[2] <= 1366 && a[1] + a[3] <= 728);
            }
        }
        // Tab recorre todo y vuelve al principio.
        let n = e.stops().len();
        e.focus = None;
        e.walk(1);
        let first = e.focus;
        (0..n).for_each(|_| e.walk(1));
        assert_eq!(e.focus, first);
    }
}
