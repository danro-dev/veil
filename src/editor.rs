//! Modo edición de la barra: los módulos se despegan, se arrastran entre zonas y se guardan juntos.
use crate::{
    bar::{self, Metrics},
    cursor,
    glass::{self, Shape},
    modules::{self, Lists, Module},
    motion,
    uia::{self, Do, Node, Surface},
    visible, Canvas, Display, Theme, Ui,
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

type Area = [i32; 4];
const W: i32 = 560;
const CLOSE: u32 = WM_APP + 1;
const LOST: u32 = WM_APP + 3;
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Factory,
    Cancel,
    Save,
}
/// Un módulo puesto en la barra. El número distingue los que se repiten.
#[derive(Clone, Debug)]
struct Chip {
    serial: u32,
    id: String,
    /// Borde izquierdo y ancho en pantalla mientras se acomoda.
    x: f32,
    w: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus {
    Chip(u32),
    Free(Module),
    Button(Step),
}
struct Held {
    chip: Chip,
    /// Zona y posición donde caería. Nada si está fuera de la barra.
    over: Option<(usize, usize)>,
    /// Punto donde se apretó y si ya se movió lo bastante para ser un arrastre.
    start: POINT,
    moved: bool,
    fresh: bool,
    /// De dónde salió. Esc lo devuelve ahí.
    home: Option<(usize, usize)>,
}
pub struct Editor {
    pub monitor: isize,
    pub hwnd: HWND,
    key: String,
    canvas: Canvas,
    at: POINT,
    scale: f32,
    zones: [Vec<Chip>; 3],
    next: u32,
    held: Option<Held>,
    focus: Option<Focus>,
    targets: Vec<(Area, Focus)>,
}
impl Drop for Editor {
    fn drop(&mut self) {
        glass::forget(self.hwnd);
        uia::touch(uia::BAR);
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
/// Reparte anchos en tres zonas. El centro va en el eje y se corre solo si lo tapan.
fn spread(zones: &[Vec<i32>; 3], width: i32, margin: i32, gap: i32) -> [Vec<i32>; 3] {
    let total = |z: &Vec<i32>| z.iter().map(|w| w + gap).sum::<i32>() - gap;
    let left = margin + total(&zones[0]).max(0) + gap;
    let right = width - margin - total(&zones[2]).max(0) - gap;
    let middle = total(&zones[1]).max(0);
    let center = ((width - middle) / 2).min(right - middle).max(left);
    let start = [margin, center, width - margin - total(&zones[2]).max(0)];
    std::array::from_fn(|z| {
        let mut x = start[z];
        zones[z]
            .iter()
            .map(|w| {
                x += w + gap;
                x - w - gap
            })
            .collect()
    })
}
/// Zona y posición para un módulo soltado en `x`, sin contar el que se lleva en la mano.
fn slot(zones: &[Vec<i32>; 3], at: &[Vec<i32>; 3], width: i32, x: i32) -> (usize, usize) {
    let end = |z: usize| at[z].last().zip(zones[z].last()).map(|(x, w)| x + w);
    let axis = width / 2;
    let first = at[1].first().copied().unwrap_or(axis);
    let left = (end(0).unwrap_or(0) + first) / 2;
    let right = (end(1).unwrap_or(axis) + at[2].first().copied().unwrap_or(width)) / 2;
    let zone = if x < left {
        0
    } else if x > right {
        2
    } else {
        1
    };
    let index = at[zone]
        .iter()
        .zip(&zones[zone])
        .filter(|(l, w)| *l + *w / 2 < x)
        .count();
    (zone, index)
}
impl Editor {
    fn new(d: &Display, key: String, lists: Lists) -> Self {
        let hwnd = crate::window(tr!("VEIL · Editar barra"), true, true);
        uia::own(hwnd as isize);
        let mut e = Self {
            monitor: d.id,
            hwnd,
            key,
            canvas: Canvas::new(1, 1),
            at: POINT::default(),
            scale: d.scale,
            zones: Default::default(),
            next: 0,
            held: None,
            focus: None,
            targets: vec![],
        };
        e.fill(lists);
        e
    }
    fn fill(&mut self, lists: Lists) {
        self.zones = lists.map(|list| {
            list.into_iter()
                .map(|id| {
                    self.next += 1;
                    Chip {
                        serial: self.next,
                        id,
                        x: 0.,
                        w: 0.,
                    }
                })
                .collect()
        })
    }
    fn lists(&self) -> Lists {
        std::array::from_fn(|z| self.zones[z].iter().map(|c| c.id.clone()).collect())
    }
    /// Los que no están puestos, más los que se pueden repetir.
    fn free(&self) -> Vec<Module> {
        let used = |m: Module| {
            let held = self.held.iter().map(|h| &h.chip);
            let mut all = self.zones.iter().flatten().chain(held);
            all.any(|c| c.id == m.id())
        };
        modules::all()
            .filter(|m| m.repeats() || !used(*m))
            .collect()
    }
    /// Ancho de cada módulo: con nombre si entran todos, solo el icono si no.
    fn widths(&self, b: &Canvas, m: &Metrics) -> impl Fn(&str) -> i32 {
        let slot = m.icon + m.px(13);
        let (margin, gap) = bar::spacing(m);
        let full = move |id: &str, b: &Canvas| match Module::find(id) {
            Some(v) => slot + b.measure(v.name(), m.text, true) + m.px(3),
            None => 0,
        };
        let held = self.held.iter().map(|h| &h.chip);
        let chips = self.zones.iter().flatten().chain(held);
        let total: i32 = chips.map(|c| full(&c.id, b) + gap).sum();
        let names = total + 2 * margin + 4 * gap <= b.w;
        let table: Vec<_> = modules::all()
            .map(|v| (v.id(), if names { full(v.id(), b) } else { slot }))
            .collect();
        // Un identificador de otra versión se conserva, pero no se dibuja.
        move |id: &str| table.iter().find(|r| r.0 == id).map_or(0, |r| r.1)
    }
    /// Acerca cada módulo a su sitio. Devuelve si algo sigue en movimiento.
    pub fn settle(&mut self, b: &Canvas, m: &Metrics, dt: f32, animate: bool) -> bool {
        let width = self.widths(b, m);
        let (margin, gap) = bar::spacing(m);
        let mut zones: [Vec<i32>; 3] =
            std::array::from_fn(|z| self.zones[z].iter().map(|c| width(&c.id)).collect());
        let hole = self.held.as_ref().and_then(|h| h.over);
        if let (Some((z, i)), Some(h)) = (hole, &self.held) {
            zones[z].insert(i.min(self.zones[z].len()), width(&h.chip.id))
        }
        let at = spread(&zones, b.w, margin, gap);
        let t = if animate { 1. - (-dt * 22.).exp() } else { 1. };
        let mut moving = false;
        for (z, zone) in self.zones.iter_mut().enumerate() {
            for (i, chip) in zone.iter_mut().enumerate() {
                let i = i + hole.is_some_and(|h| h.0 == z && h.1 <= i) as usize;
                let (x, w) = (at[z][i] as f32, zones[z][i] as f32);
                // Recién puesto: aparece en su sitio.
                if chip.w == 0. && w > 0. {
                    (chip.x, chip.w) = (x, w);
                    moving = true
                }
                for (now, end) in [(&mut chip.x, x), (&mut chip.w, w)] {
                    let mut next = *now + (end - *now) * t;
                    if (end - next).abs() < 0.5 {
                        next = end
                    }
                    moving |= next != *now;
                    *now = next
                }
            }
        }
        moving
    }
    fn chip(b: &Canvas, t: &Theme, m: &Metrics, id: &str, [x, w]: [i32; 2], on: bool) {
        let Some(module) = Module::find(id) else {
            return;
        };
        let pad = m.px(2);
        let (y, h) = (m.inset + pad, m.body - 2 * pad);
        let slot = m.icon + m.px(13);
        b.rect(x, y, w, h, h / 2, t.tile);
        b.outline([x, y, w, h], h / 2, if on { t.accent } else { t.soft(0.3) });
        b.glyph(module.icon(), [x, y, slot.min(w), h], m.icon, t.accent);
        if w > slot {
            let area = [x + slot - m.px(3), y, w - slot + m.px(3), h];
            b.text(module.name(), area, m.text, t.fg, true, false)
        }
    }
    pub fn paint(&self, b: &Canvas, t: &Theme, m: &Metrics) {
        bar::back(b, t, m);
        for chip in self.zones.iter().flatten() {
            let on = self.focus == Some(Focus::Chip(chip.serial));
            let span = [chip.x.round() as i32, chip.w.round() as i32];
            Self::chip(b, t, m, &chip.id, span, on)
        }
    }
    #[cfg(debug_assertions)]
    pub fn spans(&self) -> Vec<(String, i32, i32)> {
        let chips = self.zones.iter().flatten();
        chips
            .map(|c| (c.id.clone(), c.x as i32, c.w as i32))
            .collect()
    }
    fn find(&self, x: i32) -> Option<u32> {
        self.zones
            .iter()
            .flatten()
            .find(|c| (c.x as i32..(c.x + c.w) as i32).contains(&x))
            .map(|c| c.serial)
    }
    fn place(&self, serial: u32) -> Option<(usize, usize)> {
        (0..3).find_map(|z| {
            let i = self.zones[z].iter().position(|c| c.serial == serial)?;
            Some((z, i))
        })
    }
    fn insert(&mut self, chip: Chip, (zone, i): (usize, usize)) {
        self.focus = Some(Focus::Chip(chip.serial));
        let i = i.min(self.zones[zone].len());
        self.zones[zone].insert(i, chip)
    }
    /// Pone un módulo disponible en su zona de fábrica.
    fn add(&mut self, m: Module) {
        let mut lists = self.lists();
        if m.repeats() {
            lists[1].push(m.id().into())
        } else {
            modules::flip(&mut lists, m)
        }
        let old = std::mem::take(&mut self.zones);
        self.fill(lists);
        // Los que ya estaban conservan su lugar para que el hueco se abra a la vista.
        for (z, zone) in self.zones.iter_mut().enumerate() {
            let mut before = old[z].iter();
            for chip in zone {
                if let Some(c) = before.clone().next().filter(|c| c.id == chip.id) {
                    *chip = c.clone();
                    before.next();
                } else {
                    self.focus = Some(Focus::Chip(chip.serial))
                }
            }
        }
    }
    /// Corre el módulo un lugar. En el extremo pasa a la zona siguiente.
    fn shift(&mut self, delta: i32) {
        let Some(Focus::Chip(serial)) = self.focus else {
            return;
        };
        let Some((z, i)) = self.place(serial) else {
            return;
        };
        let to = i as i32 + delta;
        let (zone, index) = if (0..self.zones[z].len() as i32).contains(&to) {
            (z, to as usize)
        } else if delta > 0 && z < 2 {
            (z + 1, 0)
        } else if delta < 0 && z > 0 {
            (z - 1, self.zones[z - 1].len())
        } else {
            return;
        };
        let chip = self.zones[z].remove(i);
        self.insert(chip, (zone, index))
    }
    fn remove(&mut self, serial: u32) {
        if let Some((z, i)) = self.place(serial) {
            let id = self.zones[z].remove(i).id;
            self.focus = Module::find(&id).map(Focus::Free)
        }
    }
    fn stops(&self) -> Vec<Focus> {
        let chips = self.zones.iter().flatten();
        let mut out: Vec<_> = chips
            .filter(|c| Module::find(&c.id).is_some())
            .map(|c| Focus::Chip(c.serial))
            .collect();
        out.extend(self.free().into_iter().map(Focus::Free));
        out.extend([Step::Factory, Step::Cancel, Step::Save].map(Focus::Button));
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
    fn hit(&self) -> Option<Focus> {
        let p = cursor();
        let at = |v: i32| (v as f32 / self.scale) as i32;
        let (x, y) = (at(p.x - self.at.x), at(p.y - self.at.y));
        self.targets
            .iter()
            .find(|([l, t, w, h], _)| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
            .map(|v| v.1)
    }
    /// Ventana con los módulos disponibles y los botones.
    fn draw(&mut self, t: &Theme, d: &Display, top: i32) {
        let free = self.free();
        let rows = (free.len() as i32 + 3) / 4;
        let h = 92 + rows * 42 + 58;
        let k = d
            .scale
            .min((d.work.right - d.work.left - 16) as f32 / W as f32);
        let px = |v: i32| (v as f32 * k).round() as i32;
        self.scale = k;
        if (self.canvas.w, self.canvas.h) != (px(W), px(h)) {
            self.canvas = Canvas::new(px(W), px(h));
            self.canvas.scale(k)
        }
        self.at = POINT {
            x: (d.work.left + d.work.right - px(W)) / 2,
            y: top + px(14),
        };
        let b = &self.canvas;
        self.targets.clear();
        b.clear();
        b.pane([0, 0, W, h], t.radius, t.panel, t, 1.);
        b.text(
            tr!("Editar barra"),
            [20, 12, 300, 32],
            17,
            t.fg,
            true,
            false,
        );
        b.text(
            tr!("Arrastrá los módulos en la barra. Los que sueltes afuera quedan acá."),
            [20, 44, W - 40, 28],
            13,
            t.muted,
            false,
            false,
        );
        for (i, m) in free.into_iter().enumerate() {
            let i = i as i32;
            let area = [18 + i % 4 * 132, 82 + i / 4 * 42, 126, 36];
            let [x, y, w, h] = area;
            b.rect(x, y, w, h, t.inner, t.soft(0.08));
            if self.focus == Some(Focus::Free(m)) {
                b.outline(area, t.inner, t.accent)
            }
            b.glyph(m.icon(), [x + 2, y, 32, h], 14, t.accent);
            b.text(m.name(), [x + 32, y, w - 34, h], 12, t.fg, false, false);
            self.targets.push((area, Focus::Free(m)))
        }
        for (x, w, name, step) in [
            (18, 126, tr!("De fábrica"), Step::Factory),
            (282, 126, tr!("Cancelar"), Step::Cancel),
            (414, 126, tr!("Guardar"), Step::Save),
        ] {
            let area = [x, h - 54, w, 38];
            let on = step == Step::Save;
            b.rect(
                x,
                area[1],
                w,
                38,
                t.inner,
                if on { t.tile } else { t.soft(0.08) },
            );
            if self.focus == Some(Focus::Button(step)) {
                b.outline(area, t.inner, t.accent)
            }
            b.text(name, area, 13, t.fg, on, true);
            self.targets.push((area, Focus::Button(step)))
        }
        let (w, h) = (b.w, b.h);
        let r = Shape::Round(px(t.radius));
        glass::place(
            self.hwnd,
            [self.at.x, self.at.y, w, h],
            [0, 0, w, h],
            r,
            255,
        );
        b.present(self.hwnd, self.at.x, self.at.y, 255);
        uia::touch(uia::EDITOR)
    }
    /// Módulos puestos, disponibles y botones, en el orden en que los recorre Tab.
    fn surface(&self, m: &Metrics, at: POINT) -> Surface {
        let mut s = Surface::new(tr!("Editar barra"));
        let px = |v: i32| (v as f32 * self.scale).round() as i32;
        for (i, stop) in self.stops().into_iter().enumerate() {
            let spot = self.targets.iter().find(|t| t.1 == stop);
            let area = spot
                .map(|([x, y, w, h], _)| [self.at.x + px(*x), self.at.y + px(*y), px(*w), px(*h)]);
            let (name, help) = match stop {
                Focus::Chip(serial) => {
                    let Some((z, n)) = self.place(serial) else {
                        continue;
                    };
                    let chip = &self.zones[z][n];
                    let name = Module::find(&chip.id).map_or("", |m| m.name());
                    let zone = [
                        tr!("a la izquierda"),
                        tr!("en el centro"),
                        tr!("a la derecha"),
                    ][z];
                    let name = say!(
                        "{name}, {zone}, {} de {}",
                        "{name}, {zone}, {} of {}",
                        n + 1,
                        self.zones[z].len()
                    );
                    let area = [at.x + chip.x as i32, at.y, chip.w as i32, m.reserve()];
                    let mut n = Node::new(uia::Kind::Item, name, area, i);
                    n.help = tr!("Alt y flechas lo mueven. Suprimir lo quita").into();
                    n.focus = self.focus == Some(stop);
                    s.add(("puesto", serial), n);
                    continue;
                }
                Focus::Free(m) => (
                    say!("Agregar {}", "Add {}", m.name()),
                    tr!("Espacio lo agrega"),
                ),
                Focus::Button(Step::Factory) => (tr!("De fábrica").into(), ""),
                Focus::Button(Step::Cancel) => (tr!("Cancelar").into(), ""),
                Focus::Button(Step::Save) => (tr!("Guardar").into(), ""),
            };
            let mut n = Node::new(uia::Kind::Button, name, area.unwrap_or_default(), i);
            n.help = help.into();
            n.focus = self.focus == Some(stop);
            s.add(uia::mark(&stop), n)
        }
        s
    }
}
impl Ui {
    /// Barra, medidas y esquina superior izquierda del monitor que se edita.
    fn edited(&self) -> Option<(HWND, Metrics, POINT)> {
        let e = self.editor.as_ref()?;
        let metrics = |scale| Metrics::new(&self.c, scale);
        if let Some(x) = self.extra.iter().find(|x| x.display.id == e.monitor) {
            let top = x.slot.as_ref().map(crate::appbar::Reservation::top);
            let y = top.unwrap_or(x.display.work.top);
            let at = POINT {
                x: x.display.work.left,
                y,
            };
            return Some((x.hwnd, metrics(x.display.scale), at));
        }
        let top = self
            .reservation
            .as_ref()
            .map(crate::appbar::Reservation::top);
        let at = POINT {
            x: self.work.left,
            y: top.unwrap_or(self.work.top),
        };
        Some((self.top, metrics(self.scale), at))
    }
    fn edited_canvas(&self) -> &Canvas {
        let id = self.editor.as_ref().map(|e| e.monitor);
        self.extra
            .iter()
            .find(|x| Some(x.display.id) == id)
            .map_or(&self.bar, |x| &x.canvas)
    }
    pub fn edit_bar(&mut self, monitor: isize) {
        self.dismiss(false);
        self.menu.hide(false);
        self.hide_hint();
        self.peek.hide();
        if !self.c.bar {
            return;
        }
        // Sin barra en esa pantalla se edita la principal.
        let main = crate::display(self.c.monitor);
        let d = self
            .extra
            .iter()
            .map(|e| e.display)
            .find(|d| d.id == monitor)
            .unwrap_or(main);
        let key = crate::monitor_key(d.id);
        let lists = modules::lists(&self.c, &key);
        self.editor = Some(Editor::new(&d, key, lists));
        self.settle_editor(1.);
        self.draw_editor();
        let hwnd = self.editor.as_ref().unwrap().hwnd;
        visible(hwnd, true);
        unsafe {
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
        }
    }
    /// Un cuadro de los huecos. Devuelve si falta movimiento.
    pub fn settle_editor(&mut self, dt: f32) -> bool {
        let Some((_, m, _)) = self.edited() else {
            return false;
        };
        let animate = motion::allowed(&self.c);
        let Some(mut e) = self.editor.take() else {
            return false;
        };
        let moving = e.settle(self.edited_canvas_of(e.monitor), &m, dt, animate);
        self.editor = Some(e);
        moving
    }
    fn edited_canvas_of(&self, id: isize) -> &Canvas {
        self.extra
            .iter()
            .find(|x| x.display.id == id)
            .map_or(&self.bar, |x| &x.canvas)
    }
    fn draw_editor(&mut self) {
        let Some((_, m, at)) = self.edited() else {
            return;
        };
        let id = self.editor.as_ref().map(|e| e.monitor);
        let Some(d) = crate::displays().into_iter().find(|d| Some(d.id) == id) else {
            // El monitor se desconectó: no queda dónde editar.
            self.close_editor(false);
            return;
        };
        if let Some(e) = &mut self.editor {
            e.draw(&self.t, &d, at.y + m.reserve())
        }
        self.topbar()
    }
    pub fn editor_surface(&self) -> Option<(HWND, Surface)> {
        let (_, m, at) = self.edited()?;
        let e = self.editor.as_ref()?;
        Some((e.hwnd, e.surface(&m, at)))
    }
    pub fn editor_order(&mut self, i: usize, what: Do) {
        let Some(e) = &mut self.editor else { return };
        let Some(stop) = e.stops().get(i).copied() else {
            return;
        };
        e.focus = Some(stop);
        match (what, stop) {
            (Do::Press, Focus::Button(step)) => return self.press_step(step),
            (Do::Press, Focus::Free(m)) => {
                e.add(m);
                self.animate()
            }
            _ => {}
        }
        self.draw_editor()
    }
    pub fn close_editor(&mut self, save: bool) {
        let Some(e) = self.editor.take() else { return };
        unsafe {
            ReleaseCapture();
        }
        visible(self.hint, false);
        if save {
            let mut c = self.c.clone();
            modules::store(&mut c, &e.key, e.lists());
            if c != self.c {
                self.save(c)
            }
        }
        drop(e);
        self.topbar()
    }
    fn press_step(&mut self, step: Step) {
        match step {
            Step::Save => self.close_editor(true),
            Step::Cancel => self.close_editor(false),
            Step::Factory => {
                if let Some(e) = &mut self.editor {
                    e.focus = None;
                    e.fill([modules::left(), modules::center(), modules::right()])
                }
                self.animate();
                self.draw_editor()
            }
        }
    }
    fn hold(&mut self, chip: Chip, home: Option<(usize, usize)>, window: HWND) {
        if let Some(e) = &mut self.editor {
            e.focus = None;
            e.held = Some(Held {
                chip,
                // Soltar sin mover lo deja donde estaba.
                over: home,
                start: cursor(),
                moved: false,
                fresh: home.is_none(),
                home,
            });
            unsafe {
                SetCapture(window);
            }
        }
    }
    fn drag_chip(&mut self) {
        let Some((_, m, at)) = self.edited() else {
            return;
        };
        let p = cursor();
        let near = p.y >= at.y - m.px(12) && p.y < at.y + m.reserve() + m.px(20);
        let b = self.edited_canvas();
        let Some(e) = &self.editor else { return };
        let Some(h) = &e.held else { return };
        let moved = h.moved || (p.x - h.start.x).abs() + (p.y - h.start.y).abs() > m.px(4);
        if !moved {
            return;
        }
        let width = e.widths(b, &m);
        let (margin, gap) = bar::spacing(&m);
        let zones: [Vec<i32>; 3] =
            std::array::from_fn(|z| e.zones[z].iter().map(|c| width(&c.id)).collect());
        let places = spread(&zones, b.w, margin, gap);
        let x = p.x - at.x;
        let over = near.then(|| slot(&zones, &places, b.w, x));
        let id = h.chip.id.clone();
        let wide = width(&id).max(1);
        let ghost = Canvas::new(wide, m.reserve());
        ghost.clear();
        let mid = [m.px(2), m.body - 2 * m.px(2)];
        ghost.rect(0, m.inset + mid[0], wide, mid[1], mid[1] / 2, self.t.bg);
        Editor::chip(&ghost, &self.t, &m, &id, [0, wide], true);
        let (x, y) = (p.x - wide / 2, p.y - m.reserve() / 2);
        crate::glass::place(
            self.hint,
            [x, y, wide, m.reserve()],
            [0, m.inset + mid[0], wide, mid[1]],
            Shape::Round(mid[1] / 2),
            255,
        );
        ghost.present(self.hint, x, y, 255);
        crate::raise(self.hint);
        visible(self.hint, true);
        let h = self.editor.as_mut().unwrap().held.as_mut().unwrap();
        h.moved = true;
        if h.over != over {
            h.over = over;
            self.animate()
        }
    }
    fn drop_home(&mut self) {
        if let Some(h) = self.editor.as_mut().and_then(|e| e.held.as_mut()) {
            h.over = h.home;
            h.moved = true;
            self.drop_chip()
        }
    }
    fn drop_chip(&mut self) {
        unsafe {
            ReleaseCapture();
        }
        visible(self.hint, false);
        let p = cursor();
        let origin = self.edited().map_or(0, |v| v.2.x);
        if let Some(e) = &mut self.editor {
            if let Some(h) = e.held.take() {
                match h.over {
                    Some(at) => {
                        let mut chip = h.chip;
                        if chip.w > 0. {
                            chip.x = (p.x - origin) as f32 - chip.w / 2.
                        }
                        e.insert(chip, at)
                    }
                    // Un clic sin arrastrar agrega el disponible.
                    None if h.fresh && !h.moved => {
                        if let Some(m) = Module::find(&h.chip.id) {
                            e.add(m)
                        }
                    }
                    None => {}
                }
            }
        }
        self.animate();
        self.draw_editor()
    }
    /// Mensajes de la barra que se edita y de su bandeja.
    pub fn editor_input(&mut self, msg: &MSG) -> bool {
        let Some((bar, _, at)) = self.edited() else {
            return false;
        };
        let Some(e) = &mut self.editor else {
            return false;
        };
        let tray = msg.hwnd == e.hwnd;
        if !tray && msg.hwnd != bar {
            return false;
        }
        match msg.message {
            WM_LBUTTONDOWN if !tray => {
                let x = cursor().x - at.x;
                let Some((z, i)) = e.find(x).and_then(|s| e.place(s)) else {
                    return true;
                };
                let chip = e.zones[z].remove(i);
                self.hold(chip, Some((z, i)), bar);
                self.topbar()
            }
            WM_LBUTTONDOWN => match e.hit() {
                Some(Focus::Free(m)) => {
                    e.next += 1;
                    let chip = Chip {
                        serial: e.next,
                        id: m.id().into(),
                        x: 0.,
                        w: 0.,
                    };
                    let window = e.hwnd;
                    self.hold(chip, None, window)
                }
                other => {
                    e.focus = other;
                    self.draw_editor()
                }
            },
            WM_MOUSEMOVE => {
                if e.held.is_some() {
                    self.drag_chip()
                }
            }
            WM_LBUTTONUP if e.held.is_some() => self.drop_chip(),
            WM_LBUTTONUP if tray => {
                if let Some(Focus::Button(step)) = e.hit().filter(|h| e.focus == Some(*h)) {
                    self.press_step(step)
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if tray => {
                let key = msg.wParam as u16;
                let alt = msg.message == WM_SYSKEYDOWN;
                match key {
                    VK_ESCAPE if e.held.is_some() => {
                        // Primero suelta lo que lleva; la segunda vez cancela todo.
                        self.drop_home()
                    }
                    VK_ESCAPE => self.close_editor(false),
                    VK_RETURN => match e.focus {
                        Some(Focus::Button(step)) => self.press_step(step),
                        _ => self.close_editor(true),
                    },
                    VK_LEFT | VK_RIGHT | VK_TAB | VK_UP | VK_DOWN => {
                        let shift = key == VK_TAB && unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
                        let back = matches!(key, VK_LEFT | VK_UP) || shift;
                        let delta = if back { -1 } else { 1 };
                        if alt && key == VK_TAB {
                            return false;
                        }
                        if alt {
                            e.shift(delta)
                        } else {
                            e.walk(delta)
                        }
                        self.animate();
                        self.draw_editor()
                    }
                    VK_DELETE | VK_BACK => {
                        if let Some(Focus::Chip(serial)) = e.focus {
                            e.remove(serial);
                            self.animate();
                            self.draw_editor()
                        }
                    }
                    VK_SPACE => match e.focus {
                        Some(Focus::Button(step)) => self.press_step(step),
                        Some(Focus::Free(m)) => {
                            e.add(m);
                            self.animate();
                            self.draw_editor()
                        }
                        _ => {}
                    },
                    _ => return false,
                }
            }
            WM_CLOSE | CLOSE => self.close_editor(false),
            // Otra ventana robó la captura en mitad de un arrastre.
            LOST if unsafe { GetCapture() } != msg.hwnd => self.drop_home(),
            LOST => {}
            WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONUP | WM_MOUSEWHEEL => {}
            _ => return false,
        }
        true
    }
    pub fn preview_editor(&mut self, suffix: &str) {
        let d = crate::display(self.c.monitor);
        let lists = [modules::left(), modules::center(), modules::right()];
        let mut e = Editor::new(&d, String::new(), lists);
        let m = Metrics::new(&self.c, self.scale);
        e.focus = Some(Focus::Chip(e.zones[1][0].serial));
        e.settle(&self.bar, &m, 1., false);
        e.paint(&self.bar, &self.t, &m);
        self.bar.save(&format!("bar-editar{suffix}.preview.png"));
        e.draw(&self.t, &d, 0);
        e.canvas.save(&format!("editar{suffix}.preview.png"));
    }
}
#[cfg(test)]
fn sample() -> Editor {
    crate::draw::init();
    let mut e = Editor {
        monitor: 0,
        hwnd: std::ptr::null_mut(),
        key: String::new(),
        canvas: Canvas::new(1, 1),
        at: POINT::default(),
        scale: 1.,
        zones: Default::default(),
        next: 0,
        held: None,
        focus: None,
        targets: vec![],
    };
    e.fill([modules::left(), modules::center(), modules::right()]);
    e
}
#[test]
fn chips_never_overlap() {
    let c = crate::Config::factory();
    for width in [640, 1024, 1920] {
        let b = Canvas::new(width, 60);
        let m = Metrics::new(&c, 1.);
        let mut e = sample();
        for extra in [Module::Zone, Module::Load, Module::Rule, Module::Rule] {
            e.add(extra)
        }
        e.zones[1].push(Chip {
            serial: 99,
            id: "inventado".into(),
            x: 0.,
            w: 0.,
        });
        e.settle(&b, &m, 1., false);
        let mut row: Vec<_> = e
            .zones
            .iter()
            .flatten()
            .filter(|c| c.w > 0.)
            .map(|c| (c.x as i32, (c.x + c.w) as i32))
            .collect();
        row.sort();
        assert!(row.windows(2).all(|v| v[0].1 <= v[1].0), "{width}: {row:?}");
        assert!(row[0].0 >= 0 && row.last().unwrap().1 <= width, "{width}");
        // Lo que esta versión no conoce se guarda igual.
        assert!(e.lists()[1].contains(&"inventado".to_owned()));
    }
}
#[test]
fn dropping_between_zones() {
    let widths = [vec![40, 40], vec![60], vec![30, 30]];
    let at = spread(&widths, 1000, 6, 4);
    assert_eq!((at[0][0], at[1][0]), (6, 470));
    assert_eq!(at[2][1] + 30, 994);
    assert_eq!(slot(&widths, &at, 1000, 0), (0, 0));
    assert_eq!(slot(&widths, &at, 1000, 60), (0, 1));
    assert_eq!(slot(&widths, &at, 1000, 200), (0, 2));
    assert_eq!(slot(&widths, &at, 1000, 480), (1, 0));
    assert_eq!(slot(&widths, &at, 1000, 520), (1, 1));
    assert_eq!(slot(&widths, &at, 1000, 999), (2, 2));
    let empty = [vec![], vec![], vec![]];
    let at = spread(&empty, 1000, 6, 4);
    let zones: Vec<_> = [100, 500, 900].map(|x| slot(&empty, &at, 1000, x).0).into();
    assert_eq!(zones, [0, 1, 2]);
}
#[test]
fn moving_with_the_keyboard() {
    let mut e = sample();
    let first = e.zones[0][0].serial;
    e.focus = Some(Focus::Chip(first));
    let count = modules::left().len();
    for _ in 0..count {
        e.shift(1)
    }
    assert_eq!(e.place(first), Some((1, 0)));
    e.shift(-1);
    assert_eq!(e.place(first), Some((0, count - 1)));
    e.remove(first);
    assert_eq!(e.focus, Some(Focus::Free(Module::Start)));
    assert!(e.free().contains(&Module::Start));
    e.add(Module::Start);
    assert_eq!(e.lists()[0], modules::left());
    let stops = e.stops().len();
    for _ in 0..stops {
        e.walk(1)
    }
    let last = e.focus;
    e.walk(1);
    e.walk(-1);
    assert_eq!(e.focus, last);
}
