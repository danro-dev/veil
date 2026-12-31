//! Ventana de los menús: colocación, dibujo, teclado, submenús y confirmación.
//! Lo que lleva cada uno está en `menus.rs`.
use crate::{
    active, cursor,
    draw::Cache,
    glass::{self, Shape},
    menus::{self, Art, Command, Item},
    modules, motion,
    theme::{alpha, mix},
    uia::{self, Do, Node, State, Surface},
    visible, window, Action, Canvas, Config, Entry, Knob, Theme, Ui, WindowId,
};
use std::{
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const PAD: i32 = 6;
const LINE: i32 = 9;
/// Alto del encabezado y de la tira de botones, y lo mínimo que mide cada botón.
const HEAD: i32 = 56;
const STRIP: i32 = 60;
const CELL: i32 = 56;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}
/// Coloca un rectángulo junto a otro sin salir del monitor. Si no entra, prueba el lado opuesto.
pub fn place(
    [x, y, w, h]: [i32; 4],
    (width, height): (i32, i32),
    r: RECT,
    side: Side,
) -> ([i32; 2], Side) {
    use Side::*;
    let side = match side {
        Above if y - height < r.top && r.bottom - y - h > y - r.top => Below,
        Below if y + h + height > r.bottom && y - r.top > r.bottom - y - h => Above,
        Left if x - width < r.left && r.right - x - w > x - r.left => Right,
        Right if x + w + width > r.right && x - r.left > r.right - x - w => Left,
        v => v,
    };
    let (l, t) = match side {
        Above => (x + (w - width) / 2, y - height),
        Below => (x + (w - width) / 2, y + h),
        Left => (x - width, y),
        Right => (x + w, y),
    };
    (
        [
            l.clamp(r.left, (r.right - width).max(r.left)),
            t.clamp(r.top, (r.bottom - height).max(r.top)),
        ],
        side,
    )
}
/// El puntero va hacia el submenú si sigue entre el punto de salida y sus dos esquinas cercanas.
fn triangle([x, y]: [i32; 2], [ox, oy]: [i32; 2], edge: i32, top: i32, bottom: i32) -> bool {
    if ox == edge {
        return false;
    }
    let f = (x - ox) as f32 / (edge - ox) as f32;
    (0.0..=1.).contains(&f)
        && ((top - oy) as f32 * f..=(bottom - oy) as f32 * f).contains(&((y - oy) as f32))
}
/// Un lector nombra los botones de una tira por la fila y, de a tantos, el botón.
const COLUMN: usize = 1000;
pub struct Pane {
    hwnd: HWND,
    canvas: Canvas,
    rows: Vec<Item>,
    at: [i32; 2],
    width: i32,
    /// Alto visible de las filas, en unidades lógicas.
    inner: i32,
    row: i32,
    scale: f32,
    offset: usize,
    selected: Option<usize>,
    /// Botón señalado, si la fila elegida es una tira.
    col: usize,
    changed: Instant,
    down: bool,
    side: Side,
}
/// Alto de una fila en unidades lógicas.
fn tall(item: &Item, row: i32) -> i32 {
    match item.command {
        Command::Line => LINE,
        Command::Head(_) => HEAD,
        Command::Strip(_) => STRIP.max(row + 20),
        _ => row,
    }
}
impl Pane {
    fn new(
        hwnd: HWND,
        rows: Vec<Item>,
        anchor: [i32; 4],
        screen: RECT,
        side: Side,
        (c, k): (&Config, f32),
    ) -> Self {
        let scratch = Canvas::new(2, 2);
        let width = rows
            .iter()
            .map(|i| {
                match &i.command {
                    Command::Head(_) => {
                        let text = scratch.measure(&i.title, 14, true);
                        return (text.max(scratch.measure(&i.hint, 12, false)) + 78).min(300);
                    }
                    Command::Strip(items) => {
                        let wide = |i: &Item| scratch.measure(&i.hint, 11, false) + 8;
                        let cell = items.iter().map(wide).max().unwrap_or(0).max(CELL);
                        return items.len() as i32 * cell + 2 * PAD;
                    }
                    _ => {}
                }
                let extra = match i.command {
                    Command::Slide(_) => 172,
                    Command::Window(_) => 42,
                    _ if c.menus.shortcuts && !i.hint.is_empty() => {
                        scratch.measure(&i.hint, 12, false) + 24
                    }
                    _ => 20,
                };
                let ask = i.ask.as_ref();
                let ask = ask.map_or(0, |s| scratch.measure(s, 13, true) + 74);
                (scratch.measure(&i.title, 13, false) + extra).max(ask) + 46
            })
            .max()
            .unwrap_or(200)
            .clamp(200, 360)
            .min(((screen.right - screen.left) as f32 / k) as i32);
        let row = c.menus.row(c.touch);
        let total: i32 = rows.iter().map(|r| tall(r, row)).sum();
        let room = ((screen.bottom - screen.top) as f32 / k) as i32 - 2 * PAD;
        let inner = total.min(room.max(row));
        let size = (
            (width as f32 * k).round() as i32,
            ((2 * PAD + inner) as f32 * k).round() as i32,
        );
        let (at, side) = place(anchor, size, screen, side);
        let canvas = Canvas::new(size.0, size.1);
        canvas.scale(k);
        Self {
            hwnd,
            canvas,
            rows,
            at,
            width,
            inner,
            row,
            scale: k,
            offset: 0,
            selected: None,
            col: 0,
            changed: Instant::now(),
            down: false,
            side,
        }
    }
    fn height(&self, i: usize) -> i32 {
        tall(&self.rows[i], self.row)
    }
    /// Los botones de la fila, si es una tira.
    fn cells(&self, i: usize) -> Option<&[Item]> {
        match &self.rows[i].command {
            Command::Strip(items) => Some(items),
            _ => None,
        }
    }
    /// Lugar de un botón de la tira, en unidades lógicas.
    fn cell(&self, i: usize, col: usize) -> [i32; 4] {
        let n = self.cells(i).map_or(1, |c| c.len()) as i32;
        let (room, col) = (self.width - 2 * PAD, col as i32);
        let (l, r) = (room * col / n, room * (col + 1) / n);
        [PAD + l + 2, self.top(i) + 2, r - l - 4, self.height(i) - 4]
    }
    /// Botón de la tira a esta altura del ancho.
    fn column(&self, i: usize, x: i32) -> usize {
        let n = self.cells(i).map_or(1, |c| c.len()) as i32;
        ((self.local(x) - PAD) * n / (self.width - 2 * PAD).max(1)).clamp(0, n - 1) as usize
    }
    /// Lo que se ejecuta: la fila, o el botón elegido de la tira.
    fn chosen(&self, i: usize) -> &Item {
        self.cells(i)
            .and_then(|c| c.get(self.col))
            .unwrap_or(&self.rows[i])
    }
    /// Arriba de una fila, en unidades lógicas y desde la primera visible.
    fn top(&self, i: usize) -> i32 {
        PAD + (self.offset..i).map(|n| self.height(n)).sum::<i32>()
    }
    fn visible(&self) -> std::ops::Range<usize> {
        let mut used = 0;
        let mut end = self.offset;
        while end < self.rows.len() && used + self.height(end) <= self.inner {
            used += self.height(end);
            end += 1
        }
        self.offset..end
    }
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if !(self.at[0]..self.at[0] + self.canvas.w).contains(&x) {
            return None;
        }
        let y = ((y - self.at[1]) as f32 / self.scale).floor() as i32;
        self.visible()
            .find(|&i| (self.top(i)..self.top(i) + self.height(i)).contains(&y))
            .filter(|&i| !self.rows[i].still())
    }
    fn select(&mut self, n: usize) {
        if self.selected != Some(n) {
            self.changed = Instant::now();
            self.selected = Some(n)
        }
        self.offset = self.offset.min(n);
        while !self.visible().contains(&n) && self.offset < n {
            self.offset += 1
        }
    }
    /// Pasa a otro botón de la tira. Falso si no es una tira o ya está en la punta.
    fn sideways(&mut self, by: i32) -> bool {
        let Some(n) = self.selected else { return false };
        let Some(last) = self.cells(n).map(|c| c.len() - 1) else {
            return false;
        };
        let to = (self.col as i32 + by).clamp(0, last as i32) as usize;
        if to != self.col {
            (self.col, self.changed) = (to, Instant::now())
        }
        true
    }
    /// Fila siguiente o anterior que no sea un separador, dando la vuelta.
    fn step(&self, from: Option<usize>, delta: i32) -> usize {
        let n = self.rows.len() as i32;
        let start = from.map_or(if delta > 0 { -1 } else { 0 }, |i| i as i32);
        (1..=n)
            .map(|i| (start + i * delta).rem_euclid(n) as usize)
            .find(|&i| !self.rows[i].still())
            .unwrap_or(0)
    }
    fn wheel(&mut self, delta: i32) {
        let last = (0..self.rows.len())
            .find(|&i| (i..self.rows.len()).map(|n| self.height(n)).sum::<i32>() <= self.inner)
            .unwrap_or(0);
        self.offset = (self.offset as i32 + delta).clamp(0, last as i32) as usize;
        self.selected = None;
    }
    /// Zona de los deslizadores: inicio y ancho.
    fn track(&self) -> (i32, i32) {
        (self.width - 158, 104)
    }
    fn local(&self, x: i32) -> i32 {
        ((x - self.at[0]) as f32 / self.scale) as i32
    }
    /// De qué es el menú: icono, nombre y un dato.
    fn head(&self, row: &Item, art: &Art, [y, h]: [i32; 2], t: &Theme, icons: &mut Cache) {
        let (b, side) = (&self.canvas, 34);
        let (x, top) = (14, y + (h - side) / 2);
        match art {
            Art::App(path) => b.icon(icons, path, &row.title, x, top, side),
            Art::Logo => crate::brand::logo(b, [x, top, side], t),
            Art::Cover(cover) => b.cover(cover, [x, top, side, side], 9, t),
            Art::Glyph(g) => {
                let lit = mix(t.accent, t.fg, 0.14);
                b.gradient([x, top, side, side], 10, lit, t.accent, 60.);
                b.glyph(g, [x, top, side, side], 17, t.bg | 0xff00_0000)
            }
        }
        let (left, wide) = (x + side + 12, self.width - x - side - 26);
        if row.hint.is_empty() {
            return b.text(&row.title, [left, y, wide, h], 14, t.fg, true, false);
        }
        b.text(&row.title, [left, y + 9, wide, 21], 14, t.fg, true, false);
        b.text(
            &row.hint,
            [left, y + 28, wide, 19],
            12,
            t.muted,
            false,
            false,
        )
    }
    /// Los botones con icono y nombre corto.
    fn strip(&self, i: usize, items: &[Item], glow: f32, t: &Theme) {
        let b = &self.canvas;
        for (col, item) in items.iter().enumerate() {
            let area = self.cell(i, col);
            let [x, y, w, h] = area;
            let r = (t.menu - PAD).clamp(6, 14).min(t.menu.max(6));
            let on = item.on == Some(true);
            let over = self.selected == Some(i) && self.col == col;
            b.rect(x, y, w, h, r, if on { t.tile } else { t.soft(0.055) });
            if over {
                let strength = if self.down { 0.2 } else { 0.12 };
                b.rect(x, y, w, h, r, alpha(t.fg, strength * glow));
                if t.contrast {
                    b.stroke(area, r, t.border.max(1.), t.accent)
                }
            }
            let col = if item.id == "app.cerrar" {
                t.alert
            } else if on {
                t.accent
            } else {
                t.fg
            };
            let glyph = if item.face.is_empty() {
                item.icon
            } else {
                item.face
            };
            b.glyph(glyph, [x, y + 5, w, h - 25], 16, col);
            b.text(
                &item.hint,
                [x + 1, y + h - 21, w - 2, 17],
                11,
                t.fg,
                false,
                true,
            )
        }
    }
    fn paint(&self, t: &Theme, c: &Config, confirm: Option<usize>, icons: &mut Cache) {
        let b = &self.canvas;
        let (w, h) = (self.width, self.inner + 2 * PAD);
        let r = t.menu;
        let inner = (r - PAD).max(4).min(r.max(4));
        b.clear();
        b.pane([0, 0, w, h], r, t.panel, t, 1.);
        let marks = self.rows.iter().any(|r| r.on.is_some());
        let left = if c.menus.icons || marks { 40 } else { 16 };
        // El realce entra en 90 ms.
        let glow = if motion::allowed(c) {
            (self.changed.elapsed().as_secs_f32() / 0.09).min(1.)
        } else {
            1.
        };
        for i in self.visible() {
            let row = &self.rows[i];
            let (y, tall) = (self.top(i), self.height(i));
            if row.line() {
                b.rect(12, y + LINE / 2, w - 24, 1, 0, t.soft(0.14));
                continue;
            }
            match &row.command {
                Command::Head(art) => {
                    self.head(row, art, [y, tall], t, icons);
                    continue;
                }
                Command::Strip(items) => {
                    self.strip(i, items, glow, t);
                    continue;
                }
                _ => {}
            }
            let on = self.selected == Some(i) && !row.disabled();
            // Con el acento entero de fondo, lo de encima va con el color del panel.
            let full = on && c.menus.mark == "accent" && !t.contrast;
            if on {
                let area = [PAD, y, w - 2 * PAD, tall];
                match c.menus.mark.as_str() {
                    _ if full => {
                        let [a, z] = [mix(t.accent, t.fg, 0.1), t.accent].map(|v| alpha(v, glow));
                        b.gradient(area, inner, a, z, 90.)
                    }
                    "line" => {
                        b.rect(area[0], y, area[2], tall, inner, t.soft(0.05 * glow));
                        let long = ((tall - 14) as f32 * glow) as i32;
                        b.rect(PAD, y + (tall - long) / 2, 3, long, 1, t.accent)
                    }
                    _ => {
                        let strength = (t.tile >> 24) as f32 / 255. * glow;
                        b.rect(area[0], y, area[2], tall, inner, alpha(t.tile, strength))
                    }
                }
                if self.down {
                    b.rect(area[0], y, area[2], tall, inner, t.soft(0.08))
                }
                if t.contrast {
                    b.stroke(area, inner, t.border, t.accent)
                }
            }
            let col = if row.disabled() {
                t.muted
            } else if full {
                t.bg | 0xff00_0000
            } else if row.ask.is_some() || row.id == "app.cerrar" {
                t.alert
            } else {
                t.fg
            };
            let quiet = if full { col } else { t.muted };
            if confirm == Some(i) {
                if full {
                    // La pregunta lleva sus propios colores: necesita el fondo de siempre.
                    b.rect(PAD, y, w - 2 * PAD, tall, inner, t.panel | 0xff00_0000)
                }
                let ask = row.ask.as_deref().unwrap_or(tr!("¿Confirmar?"));
                b.text(ask, [16, y, w - 116, tall], 13, t.fg, true, false);
                b.text(tr!("Sí"), [w - 98, y, 44, tall], 13, t.alert, true, true);
                b.text(tr!("No"), [w - 54, y, 44, tall], 13, t.accent, true, true);
                continue;
            }
            if c.menus.icons || row.on.is_some() {
                let lit = on || c.menus.tint;
                let col = if lit && col == t.fg { t.accent } else { col };
                b.glyph(row.icon, [PAD, y, 34, tall], 14, col)
            }
            let edge = w - 14;
            match &row.command {
                Command::Slide(key) => {
                    let (x, long) = self.track();
                    b.text(
                        &row.title,
                        [left, y, x - left - 8, tall],
                        13,
                        col,
                        false,
                        false,
                    );
                    let mid = y + tall / 2;
                    let n = (long as f32 * key.fraction(c)) as i32;
                    b.rect(x, mid - 2, long, 4, 2, t.soft(0.25));
                    b.rect(x, mid - 2, n, 4, 2, if full { col } else { t.accent });
                    b.rect(x + n - 6, mid - 6, 12, 12, 6, col);
                    b.text(&key.text(c), [edge - 38, y, 42, tall], 13, col, true, true);
                }
                Command::Window(_) => {
                    b.text(
                        &row.title,
                        [left, y, edge - left - 26, tall],
                        13,
                        col,
                        false,
                        false,
                    );
                    if on {
                        b.glyph("\u{e711}", [edge - 24, y, 24, tall], 10, col)
                    }
                }
                Command::Sub(_) => {
                    b.text(
                        &row.title,
                        [left, y, edge - left - 18, tall],
                        13,
                        col,
                        false,
                        false,
                    );
                    b.glyph("\u{e76c}", [edge - 14, y, 14, tall], 9, quiet)
                }
                _ => {
                    let hint = if c.menus.shortcuts && !row.hint.is_empty() {
                        b.measure(&row.hint, 12, false) + 8
                    } else {
                        0
                    };
                    b.text(
                        &row.title,
                        [left, y, edge - left - hint, tall],
                        13,
                        col,
                        false,
                        false,
                    );
                    if hint > 0 {
                        b.text(
                            &row.hint,
                            [edge - hint, y, hint, tall],
                            12,
                            quiet,
                            false,
                            true,
                        )
                    }
                }
            }
        }
        if self.offset > 0 {
            b.glyph("\u{e70e}", [w / 2 - 8, 0, 16, 8], 8, t.muted)
        }
        if self.visible().end < self.rows.len() {
            b.glyph("\u{e70d}", [w / 2 - 8, h - 8, 16, 8], 8, t.muted)
        }
    }
    fn present(&self, radius: i32, offset: [i32; 2], alpha: u8) {
        let [x, y] = [0, 1].map(|i| self.at[i] + offset[i]);
        let (w, h) = (self.canvas.w, self.canvas.h);
        let r = (radius as f32 * self.scale).round() as i32;
        glass::place(
            self.hwnd,
            [x, y, w, h],
            [0, 0, w, h],
            Shape::Round(r),
            alpha,
        );
        self.canvas.present(self.hwnd, x, y, alpha);
    }
}
/// Desde dónde se abre un menú.
pub struct Origin {
    /// Control pulsado, en píxeles de pantalla.
    pub anchor: [i32; 4],
    /// Hacia dónde se abre.
    pub side: Side,
    pub monitor: isize,
    /// Sale de una fila de la vista, que sigue abierta detrás.
    pub over: bool,
}
pub struct Menu {
    pub hwnd: HWND,
    pub sub: HWND,
    root: Option<Pane>,
    child: Option<Pane>,
    kind: &'static str,
    app: Option<Entry>,
    origin: Option<WindowId>,
    monitor: isize,
    scale: f32,
    screen: RECT,
    /// Borde que el menú no puede pasar para no tapar el dock.
    floor: i32,
    inside: bool,
    mouse: [i32; 2],
    confirm: Option<(usize, Instant)>,
    presence: motion::Presence,
    recent: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    /// Recientes leídos que esperan a que el puntero deje libre el sitio.
    pending: Option<Vec<String>>,
    /// Aplicaciones que la última vez tenían recientes: se les reserva la fila.
    known: std::collections::HashSet<String>,
    drag: Option<Knob>,
    over: bool,
    /// La aplicación estaba en el dock: si se va, el menú ya no sirve.
    tied: bool,
    /// Filas que suma quien lo abre y que no conoce `menus::application`.
    pub extra: Vec<Item>,
    head: Option<Item>,
    /// El icono del encabezado puede llegar tarde: un cuadro más lo muestra.
    late: Option<Instant>,
}
impl Menu {
    pub fn new() -> Self {
        Self {
            hwnd: window(tr!("VEIL · Menú"), true, true),
            sub: window(tr!("VEIL · Submenú"), false, true),
            root: None,
            child: None,
            kind: "",
            app: None,
            origin: None,
            monitor: 0,
            scale: 1.,
            screen: RECT::default(),
            floor: 0,
            inside: false,
            mouse: [0; 2],
            confirm: None,
            presence: Default::default(),
            recent: None,
            pending: None,
            known: Default::default(),
            drag: None,
            over: false,
            tied: false,
            extra: vec![],
            head: None,
            late: None,
        }
    }
    pub fn opened(&self) -> bool {
        self.root.is_some()
    }
    fn pane(&mut self) -> &mut Pane {
        if self.inside {
            self.child.as_mut().unwrap()
        } else {
            self.root.as_mut().unwrap()
        }
    }
    fn close_child(&mut self) {
        visible(self.sub, false);
        self.inside = false;
        self.child = None;
        uia::touch(uia::MENU)
    }
    /// El menú y su submenú, para los lectores de pantalla.
    pub fn surfaces(&self, c: &Config) -> [Option<Surface>; 2] {
        let open = self.child.is_some();
        let build = |p: &Pane, inside: bool| {
            let title = self.head.as_ref().filter(|_| !inside && c.menus.head);
            let mut s = Surface::new(title.map_or(tr!("Menú"), |h| h.title.as_str()));
            s.menu = true;
            let px = |v: i32| (v as f32 * p.scale).round() as i32;
            let seen = p.visible();
            let confirm = self.confirm.filter(|_| self.inside == inside).map(|v| v.0);
            for (i, row) in p.rows.iter().enumerate().filter(|r| !r.1.still()) {
                if let Some(cells) = p.cells(i) {
                    for (col, item) in cells.iter().enumerate() {
                        let [x, y, w, h] = p.cell(i, col);
                        let area = [p.at[0] + px(x), p.at[1] + px(y), px(w), px(h)];
                        let source = i + COLUMN * (col + 1);
                        let name = item.title.clone();
                        let mut n = Node::new(uia::Kind::MenuItem, name, area, source);
                        n.away = !seen.contains(&i);
                        let here = self.inside == inside && p.selected == Some(i);
                        n.focus = here && p.col == col;
                        n.state = item.on.map_or(State::Plain, State::Toggle);
                        s.add((item.id, &item.title), n)
                    }
                    continue;
                }
                let away = !seen.contains(&i);
                let top = if away { 0 } else { p.top(i) };
                let area = [p.at[0], p.at[1] + px(top), p.canvas.w, px(p.height(i))];
                let mut n = Node::new(uia::Kind::MenuItem, row.title.clone(), area, i);
                n.help = row.hint.clone();
                n.away = away;
                n.off = row.disabled();
                n.focus = self.inside == inside && p.selected == Some(i);
                n.state = match &row.command {
                    Command::Slide(k) => {
                        let (min, max, step) = k.range();
                        let v = [k.get(c), min, max, step].map(f64::from);
                        n.kind = uia::Kind::Slider;
                        State::Range(v.map(|v| (v * 100.).round() / 100.))
                    }
                    Command::Sub(_) => State::Open(open && !inside && p.selected == Some(i)),
                    _ => row.on.map_or(State::Plain, State::Toggle),
                };
                if confirm == Some(i) {
                    let ask = row.ask.as_deref().unwrap_or(tr!("¿Confirmar?"));
                    n.name = say!(
                        "{ask} Enter confirma, Esc cancela",
                        "{ask} Enter confirms, Esc cancels"
                    )
                }
                s.add((row.id, &row.title), n)
            }
            s
        };
        [
            self.root.as_ref().map(|p| build(p, false)),
            self.child.as_ref().map(|p| build(p, true)),
        ]
    }
    /// Filas a la vista del menú o submenú en uso, con su lugar en la pantalla.
    #[cfg(debug_assertions)]
    pub fn places(&mut self) -> Vec<(String, [i32; 4])> {
        let p = self.pane();
        let px = |v: i32| (v as f32 * p.scale).round() as i32;
        p.visible()
            .map(|i| {
                let area = [p.at[0], p.at[1] + px(p.top(i)), p.canvas.w, px(p.height(i))];
                (p.rows[i].title.clone(), area)
            })
            .collect()
    }
    pub fn hide(&mut self, restore: bool) {
        if !self.opened() {
            return;
        }
        self.close_child();
        self.root = None;
        self.app = None;
        self.recent = None;
        self.pending = None;
        self.confirm = None;
        self.head = None;
        unsafe {
            KillTimer(self.hwnd, 11);
            if self.drag.take().is_some() {
                ReleaseCapture();
            }
        }
        let focus = active() == self.hwnd as isize;
        visible(self.hwnd, false);
        if let Some(id) = self
            .origin
            .take()
            .filter(|id| restore && focus && id.valid())
        {
            crate::shell::focus(id, false)
        }
    }
    fn draw(&self, t: &Theme, c: &Config, icons: &mut Cache) {
        if let Some(p) = &self.root {
            let ask = self.confirm.filter(|_| !self.inside).map(|v| v.0);
            p.paint(t, c, ask, icons);
            let v = self.presence.offset((6. * self.scale) as i32);
            let offset = match p.side {
                Side::Above => [0, v],
                Side::Below => [0, -v],
                Side::Left => [v, 0],
                Side::Right => [-v, 0],
            };
            p.present(t.menu, offset, self.presence.alpha())
        }
        if let Some(p) = &self.child {
            let ask = self.confirm.filter(|_| self.inside).map(|v| v.0);
            p.paint(t, c, ask, icons);
            p.present(t.menu, [0, 0], 255)
        }
        uia::touch(uia::MENU)
    }
    fn expand(&mut self, items: Vec<Item>, keyboard: bool, c: &Config) {
        let Some(p) = self.root.as_ref() else { return };
        let Some(index) = p.selected else { return };
        let y = p.at[1] + ((p.top(index) - PAD) as f32 * self.scale) as i32;
        let mut child = Pane::new(
            self.sub,
            items,
            [p.at[0] - 2, y, p.canvas.w + 4, 0],
            self.screen,
            Side::Right,
            (c, self.scale),
        );
        // En una lista larga, empezar por lo que está elegido.
        let chosen = child.rows.iter().position(|r| r.on == Some(true));
        if let Some(n) = chosen.filter(|_| child.visible().len() < child.rows.len()) {
            child.select(n);
            child.selected = None
        }
        if keyboard {
            child.select(chosen.unwrap_or(0))
        }
        self.child = Some(child);
        self.inside = keyboard;
        visible(self.sub, true)
    }
    /// Cambia el contenido sin mover la fila que está bajo el puntero. Si no puede, espera.
    fn replace(&mut self, rows: Vec<Item>, c: &Config) -> bool {
        let Some(old) = self.root.as_ref() else {
            return true;
        };
        let k = self.scale;
        let mut new = Pane::new(self.hwnd, rows, [0; 4], self.screen, old.side, (c, k));
        let px = |v: i32| (v as f32 * k).round() as i32;
        // Sin fila señalada queda quieto el lado que toca al dock.
        let mut y = old.at[1];
        if old.side == Side::Above {
            y += old.canvas.h - new.canvas.h
        }
        if let Some(i) = old.selected {
            let row = &old.rows[i];
            let Some(n) = new
                .rows
                .iter()
                .position(|r| r.id == row.id && r.title == row.title)
            else {
                return false;
            };
            new.select(n);
            (new.changed, new.col) = (old.changed, old.col);
            y = old.at[1] + px(old.top(i)) - px(new.top(n));
        }
        // Un píxel de más es el redondeo de la escala, no una fila sobre el dock.
        if y < self.screen.top || y + new.canvas.h > self.floor + 1 {
            return false;
        }
        new.at = [old.at[0], y];
        if old.side == Side::Left {
            new.at[0] += old.canvas.w - new.canvas.w
        }
        new.at[0] = new.at[0].min(self.screen.right - new.canvas.w);
        self.root = Some(new);
        true
    }
}
#[test]
fn placement() {
    let r = RECT {
        left: -1920,
        top: -100,
        right: 0,
        bottom: 980,
    };
    for x in [-1920, -20] {
        for y in [-100, 960] {
            for side in [Side::Above, Side::Below, Side::Left, Side::Right] {
                let ([l, t], _) = place([x, y, 20, 20], (300, 400), r, side);
                assert!((-1920..=-300).contains(&l) && (-100..=580).contains(&t));
            }
        }
    }
    assert_eq!(
        place([-500, 200, 10, 10], (250, 1600), r, Side::Above).0[1],
        -100
    );
    assert!(triangle([5, 3], [0, 0], 10, 0, 10));
    assert!(!triangle([5, 9], [0, 0], 10, 0, 10));
    assert!(triangle([-5, 3], [0, 0], -10, 0, 10));
}
#[test]
fn rows_scroll_and_skip_lines() {
    crate::draw::init();
    let mut c = Config::factory();
    c.menus.quick = false;
    let screen = RECT {
        left: 0,
        top: 0,
        right: 1366,
        bottom: 200,
    };
    let rows = menus::finish("dock", menus::sample("dock", &c), &c);
    let mut p = Pane::new(null_mut(), rows, [0; 4], screen, Side::Above, (&c, 1.));
    assert!(p.canvas.h <= 200 && p.visible().len() < p.rows.len());
    let mut at = None;
    for _ in 0..p.rows.len() * 2 {
        let n = p.step(at, 1);
        assert!(!p.rows[n].line());
        p.select(n);
        assert!(p.visible().contains(&n));
        // Cada fila visible se encuentra por su centro.
        assert_eq!(p.index(20, p.top(n) + p.height(n) / 2), Some(n));
        at = Some(n)
    }
    p.select(p.rows.len() - 1);
    p.wheel(-100);
    assert_eq!(p.offset, 0);
    p.wheel(100);
    assert_eq!(p.visible().end, p.rows.len());
}
#[test]
fn recents_do_not_move_the_pointed_row() {
    crate::draw::init();
    let mut c = Config::factory();
    c.menus.quick = false;
    let mut m = Menu {
        hwnd: null_mut(),
        sub: null_mut(),
        root: None,
        child: None,
        kind: "dock",
        app: None,
        origin: None,
        monitor: 0,
        scale: 1.25,
        screen: RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        floor: 1000,
        inside: false,
        mouse: [0; 2],
        confirm: None,
        presence: Default::default(),
        recent: None,
        pending: None,
        known: Default::default(),
        drag: None,
        over: false,
        tied: true,
        extra: vec![],
        head: None,
        late: None,
    };
    let app = Entry {
        windows: vec![crate::shell::Window {
            id: WindowId {
                hwnd: 1,
                pid: 0,
                thread: 0,
            },
            title: tr!("Ventana").into(),
            monitor: 0,
            minimized: false,
        }],
        ..Default::default()
    };
    let rows =
        |recent: Option<&[String]>| menus::finish("dock", menus::application(&app, recent), &c);
    let open = |m: &Menu| {
        Pane::new(
            null_mut(),
            rows(None),
            [400, 1000, 0, 0],
            m.screen,
            Side::Above,
            (&c, m.scale),
        )
    };
    let files = [tr!("Documento.txt").to_owned()];
    let y = |p: &Pane, id: &str| {
        let i = p.rows.iter().position(|r| r.id == id).unwrap();
        p.at[1] + (p.top(i) as f32 * p.scale).round() as i32
    };
    // Debajo del sitio nuevo: el menú crece hacia arriba.
    let mut pane = open(&m);
    let i = pane.rows.iter().position(|r| r.id == "app.nueva").unwrap();
    pane.select(i);
    let before = y(&pane, "app.nueva");
    m.root = Some(pane);
    assert!(m.replace(rows(Some(&files)), &c));
    let p = m.root.as_ref().unwrap();
    assert!((y(p, "app.nueva") - before).abs() <= 1);
    assert!(p.at[1] + p.canvas.h <= 1001);
    // Encima del sitio nuevo no se puede sin tapar el dock: espera.
    let mut pane = open(&m);
    pane.select(0);
    m.root = Some(pane);
    assert!(!m.replace(rows(Some(&files)), &c));
}
impl Ui {
    /// `rows` es el contenido de fábrica; aquí se aplican las preferencias de ese menú.
    pub fn open_menu(
        &mut self,
        kind: &'static str,
        rows: Vec<Item>,
        app: Option<Entry>,
        from: Origin,
    ) {
        let head = self.menu_head(kind, app.as_ref());
        let rows = menus::crown(menus::finish(kind, rows, &self.c), head.clone(), &self.c);
        if !from.over {
            self.give_way(false)
        }
        self.peek.hide();
        self.hide_hint();
        let d = crate::displays()
            .into_iter()
            .find(|d| d.id == from.monitor)
            .unwrap_or_else(|| crate::display(self.c.monitor));
        let menu = &mut self.menu;
        menu.hide(false);
        menu.origin = WindowId::get(active());
        menu.kind = kind;
        menu.monitor = d.id;
        // El menú entero acompaña al tamaño del texto: sus filas se miden solas.
        menu.scale = d.scale * self.c.text();
        menu.screen = d.work;
        let gap = (8. * d.scale) as i32;
        let [x, y, w, h] = from.anchor;
        let anchor = match from.side {
            Side::Above | Side::Below => [x, y - gap, w, h + 2 * gap],
            Side::Left | Side::Right => [x - gap, y, w + 2 * gap, h],
        };
        menu.floor = if from.side == Side::Above {
            y - gap
        } else {
            d.work.bottom
        };
        if let Some(entry) = app.as_ref().filter(|_| self.c.recent_files) {
            menu.recent = Some(crate::recent::request(entry.clone()));
        }
        let known = |a: &Entry| self.apps.iter().any(|app| app.key == a.key);
        menu.tied = app.as_ref().is_some_and(known);
        menu.over = from.over;
        menu.extra.clear();
        menu.app = app;
        menu.head = head;
        menu.late = Some(Instant::now());
        menu.root = Some(Pane::new(
            menu.hwnd,
            rows,
            anchor,
            d.work,
            from.side,
            (&self.c, d.scale * self.c.text()),
        ));
        menu.presence.restart(motion::allowed(&self.c));
        menu.draw(&self.t, &self.c, &mut self.dock_icons);
        visible(menu.hwnd, true);
        unsafe {
            SetForegroundWindow(menu.hwnd);
            SetFocus(menu.hwnd);
            SetTimer(menu.hwnd, 11, 16, None);
        }
    }
    /// De qué es el menú y cómo está eso ahora.
    fn menu_head(&self, kind: &str, app: Option<&Entry>) -> Option<Item> {
        let s = &self.panel.system;
        let glyph = |title: &str, detail: &str, g| Some(Item::head(title, detail, Art::Glyph(g)));
        match kind {
            "dock" => {
                let app = app?;
                let detail = match app.windows.len() {
                    0 if app.pinned => tr!("Fijada en el dock").to_owned(),
                    0 => tr!("Sin abrir").into(),
                    1 => tr!("1 ventana").into(),
                    n => say!("{n} ventanas", "{n} windows"),
                };
                Some(Item::head(&app.name, &detail, Art::App(app.path.clone())))
            }
            "flower" => {
                let themes = &self.panel.themes;
                let theme = themes.iter().find(|t| t.0 == self.c.theme).cloned();
                let theme = theme.or_else(|| {
                    let file = crate::themes::find(&self.c.theme)?;
                    Some((String::new(), file))
                });
                let detail = theme.map_or(tr!("A medida").to_owned(), |t| tr!(&t.1.name).into());
                Some(Item::head("VEIL", &detail, Art::Logo))
            }
            "media" => {
                let song = self.media.select(&self.c)?;
                let art = song.cover.clone();
                let art = art.map_or(Art::Glyph("\u{e8d6}"), Art::Cover);
                Some(Item::head(&song.title, &song.artist, art))
            }
            "sound" => {
                let level = tr!(s.sound.trim_start_matches("Vol "));
                glyph(tr!("Sonido"), level, crate::bar::sound(&s.sound))
            }
            "clock" => {
                let d = crate::system::now();
                let hour = crate::bar::hour(&self.c, d.wHour, d.wMinute, None);
                glyph(&hour, &crate::desk::long_date(&d), "\u{e823}")
            }
            "net" => {
                let name = if s.network.is_empty() {
                    tr!(s.net)
                } else {
                    &s.network
                };
                let detail = if s.network.is_empty() { "" } else { tr!(s.net) };
                glyph(name, detail, "\u{e701}")
            }
            "battery" => {
                let level = s.power.trim_start_matches("⚡ ");
                let charging = s.power.starts_with('⚡');
                let detail = if charging {
                    tr!("Cargando")
                } else {
                    tr!("Batería")
                };
                glyph(level, detail, "\u{e83f}")
            }
            "load" => {
                let now = say!(
                    "Procesador {} % · Memoria {} %",
                    "CPU {}% · Memory {}%",
                    s.cpu,
                    s.memory
                );
                glyph(tr!("Sistema"), &now, "\u{e9d9}")
            }
            _ => None,
        }
    }
    /// Si la última vez hubo recientes, el lugar se reserva al abrir.
    pub fn application_menu(&self, app: &Entry) -> Vec<Item> {
        let known = self.c.recent_files && self.menu.known.contains(&app.key);
        menus::application(app, known.then_some(&[]))
    }
    fn choose_menu(&mut self, keyboard: bool) {
        let m = &mut self.menu;
        let p = m.pane();
        let Some(n) = p.selected else { return };
        let row = p.chosen(n).clone();
        let at = p.local(cursor().x);
        let width = p.width;
        if row.disabled() || row.still() {
            return;
        }
        if row.ask.is_some() {
            let asked = m
                .confirm
                .is_some_and(|(i, t)| i == n && t.elapsed().as_secs() < 4);
            if !asked {
                m.confirm = Some((n, Instant::now()));
                m.draw(&self.t, &self.c, &mut self.dock_icons);
                return;
            }
            if !keyboard && at < width - 98 {
                return;
            }
            if !keyboard && at >= width - 54 {
                m.confirm = None;
                m.draw(&self.t, &self.c, &mut self.dock_icons);
                return;
            }
        }
        match row.command {
            Command::Sub(rows) => {
                m.expand(rows, keyboard, &self.c);
                m.draw(&self.t, &self.c, &mut self.dock_icons)
            }
            Command::Slide(k) => self.nudge(k, 1),
            Command::Window(id) if !keyboard && at >= width - 40 => self.close_window(id),
            command => {
                let app = m.app.clone();
                let (monitor, over) = (m.monitor, m.over);
                m.hide(false);
                // Lo que abre otra ventana cierra la vista; lo demás vuelve a ella.
                if over && matches!(command, Command::App(1 | 9 | 10) | Command::Window(_)) {
                    self.dismiss(false)
                }
                self.run_menu(command, app, monitor);
                if over && self.in_view() {
                    self.focus_view()
                }
            }
        }
    }
    pub fn menu_order(&mut self, h: HWND, n: Node, what: Do) {
        let m = &mut self.menu;
        let inside = h == m.sub;
        if inside && m.child.is_none() {
            return;
        }
        let row = n.source % COLUMN;
        if !inside && m.pane().selected != Some(row) {
            m.close_child()
        }
        m.inside = inside;
        m.pane().select(row);
        if let Some(col) = (n.source / COLUMN).checked_sub(1) {
            m.pane().col = col
        }
        match what {
            Do::Focus => m.draw(&self.t, &self.c, &mut self.dock_icons),
            Do::Open(false) => {
                m.close_child();
                m.draw(&self.t, &self.c, &mut self.dock_icons)
            }
            Do::Press | Do::Open(true) => self.choose_menu(true),
            Do::Set(v) => {
                if let Command::Slide(k) = m.pane().rows[row].command {
                    let before = self.c.clone();
                    let mut c = before.clone();
                    k.set(&mut c, v as f32);
                    self.follow(&before, &mut c);
                    self.save(c);
                    self.menu.draw(&self.t, &self.c, &mut self.dock_icons)
                }
            }
            Do::Write(_) => {}
        }
    }
    fn close_window(&mut self, id: WindowId) {
        self.menu.hide(false);
        if id.valid() {
            crate::shell::control(id, 8)
        }
    }
    fn run_menu(&mut self, command: Command, app: Option<Entry>, monitor: isize) {
        match command {
            Command::Run(action) => self.action(action),
            Command::Customize(kind) => {
                let index = menus::KINDS.iter().position(|k| k.0 == kind);
                self.panel.menu = index.unwrap_or_default();
                self.action(Action::Settings(crate::panel::section::MENUS))
            }
            Command::Ignore(id) => {
                let mut c = self.c.clone();
                c.media_ignore.push(id);
                self.save(c)
            }
            Command::Module(m) => {
                let screen = crate::monitor_key(monitor);
                let mut c = self.c.clone();
                let mut lists = modules::lists(&c, &screen);
                modules::flip(&mut lists, m);
                modules::store(&mut c, &screen, lists);
                self.save(c)
            }
            Command::Zone(key) => {
                let screen = crate::monitor_key(monitor);
                let mut c = self.c.clone();
                let mut lists = modules::lists(&c, &screen);
                let zone = modules::Module::Zone;
                let used = lists.iter().flatten().any(|id| id == zone.id());
                if used == key.is_empty() {
                    modules::flip(&mut lists, zone);
                    modules::store(&mut c, &screen, lists)
                }
                c.second_zone = key;
                self.save(c)
            }
            Command::EditBar => self.edit_bar(monitor),
            Command::Move(id) => {
                if let Some(app) = app {
                    move_group(&app, id)
                }
            }
            Command::Power(n) => {
                if !crate::paths::isolated() {
                    crate::system::power(n)
                }
            }
            Command::Window(id) => {
                if id.valid() {
                    crate::shell::focus(id, false)
                }
            }
            Command::App(which) => {
                if let Some(app) = app {
                    self.app_command(app, which)
                }
            }
            Command::Place(area) => {
                if let Some(w) = app.and_then(|a| a.windows.first().map(|w| w.id)) {
                    self.arrange_one(w, |_| area)
                }
            }
            Command::Above(on) => {
                for w in app.iter().flat_map(|a| &a.windows) {
                    crate::shell::set_above(w.id, on)
                }
            }
            Command::Alone => {
                let Some(app) = app else { return };
                let others = self.apps.iter().filter(|a| a.key != app.key);
                for w in others.flat_map(|a| &a.windows).filter(|w| !w.minimized) {
                    crate::shell::control(w.id, 5)
                }
            }
            Command::Sub(_)
            | Command::Slide(_)
            | Command::Line
            | Command::Head(_)
            | Command::Strip(_) => {}
        }
    }
    /// Suma los recientes cuando llegan. Devuelve si hay que volver a dibujar.
    fn recents(&mut self) -> bool {
        let m = &mut self.menu;
        if let Some(paths) = m.recent.as_ref().and_then(|r| r.try_recv().ok()) {
            m.recent = None;
            m.pending = Some(paths)
        }
        let (Some(paths), Some(app)) = (&m.pending, &m.app) else {
            return false;
        };
        // Un submenú abierto depende de la posición de su fila.
        if m.child.is_some() {
            return false;
        }
        let reserved = m
            .root
            .as_ref()
            .is_some_and(|p| p.rows.iter().any(|r| r.id == "app.recientes"));
        if paths.is_empty() {
            m.known.remove(&app.key);
            m.pending = None;
            if reserved {
                if let Some(row) = m
                    .root
                    .as_mut()
                    .and_then(|p| p.rows.iter_mut().find(|r| r.id == "app.recientes"))
                {
                    row.title = tr!("Sin recientes").into()
                }
            }
            return reserved;
        }
        m.known.insert(app.key.clone());
        let rows = menus::with(menus::application(app, Some(paths)), &m.extra);
        let rows = menus::finish("dock", rows, &self.c);
        let rows = menus::crown(rows, m.head.clone(), &self.c);
        if m.replace(rows, &self.c) {
            m.pending = None;
            return true;
        }
        false
    }
    pub fn menu_input(&mut self, msg: &MSG) -> bool {
        if !self.menu.opened() {
            return false;
        }
        if msg.message == WM_TIMER && msg.hwnd == self.menu.hwnd && self.recents() {
            self.menu.draw(&self.t, &self.c, &mut self.dock_icons)
        }
        let delay = self.c.menus.delay as u128;
        let m = &mut self.menu;
        if msg.hwnd != m.hwnd && msg.hwnd != m.sub {
            if matches!(msg.message, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
                m.hide(false)
            }
            return false;
        }
        let pt = cursor();
        match msg.message {
            WM_TIMER => {
                let gone = |a: &Entry| !self.apps.iter().any(|app| app.key == a.key);
                if active() != m.hwnd as isize || m.tied && m.app.as_ref().is_some_and(gone) {
                    m.hide(false);
                    return true;
                }
                let mut dirty = m.presence.tick(0.016);
                dirty |= m.late.take_if(|t| t.elapsed().as_millis() > 400).is_some();
                dirty |= [&m.root, &m.child]
                    .into_iter()
                    .flatten()
                    .any(|p| p.selected.is_some() && p.changed.elapsed().as_millis() < 120);
                if m.confirm
                    .is_some_and(|(_, time)| time.elapsed().as_secs() >= 4)
                {
                    m.confirm = None;
                    dirty = true
                }
                if m.child.is_none() {
                    let p = m.root.as_ref().unwrap();
                    if let Some(n) = p.selected {
                        if p.changed.elapsed().as_millis() >= delay
                            && p.index(pt.x, pt.y) == Some(n)
                        {
                            if let Command::Sub(items) = &p.rows[n].command {
                                m.expand(items.clone(), false, &self.c);
                                dirty = true
                            }
                        }
                    }
                }
                if !dirty {
                    return true;
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                if let Some(knob) = m.drag {
                    let p = m.root.as_ref().unwrap();
                    let (x, long) = p.track();
                    let mut c = self.c.clone();
                    knob.place(&mut c, (p.local(pt.x) - x) as f32 / long as f32);
                    let before = self.c.clone();
                    self.follow(&before, &mut c);
                    let m = &mut self.menu;
                    if msg.message == WM_LBUTTONUP {
                        m.drag = None;
                        unsafe {
                            ReleaseCapture();
                        }
                        self.save(c);
                        self.menu.draw(&self.t, &self.c, &mut self.dock_icons)
                    } else {
                        m.draw(&self.t, &c, &mut self.dock_icons)
                    }
                    return true;
                }
                let inside = msg.hwnd == m.sub;
                if inside && m.child.is_none() {
                    return true;
                }
                if m.inside != inside {
                    m.confirm = None
                }
                m.inside = inside;
                let Some(n) = m.pane().index(pt.x, pt.y) else {
                    return true;
                };
                if !inside && m.root.as_ref().unwrap().selected != Some(n) {
                    if let Some(child) = &m.child {
                        let edge = if child.side == Side::Right {
                            child.at[0]
                        } else {
                            child.at[0] + child.canvas.w
                        };
                        if msg.message == WM_MOUSEMOVE
                            && triangle(
                                [pt.x, pt.y],
                                m.mouse,
                                edge,
                                child.at[1],
                                child.at[1] + child.canvas.h,
                            )
                        {
                            return true;
                        }
                    }
                    m.close_child();
                    m.confirm = None;
                }
                m.mouse = [pt.x, pt.y];
                if m.pane().selected != Some(n) {
                    m.confirm = None
                }
                let p = m.pane();
                p.select(n);
                let col = p.column(n, pt.x);
                if p.cells(n).is_some() && p.col != col {
                    (p.col, p.changed) = (col, Instant::now())
                }
                m.pane().down = msg.message == WM_LBUTTONDOWN
                    || msg.message == WM_MOUSEMOVE && msg.wParam & 1 != 0;
                if msg.message == WM_LBUTTONDOWN {
                    if let Command::Slide(key) = m.pane().rows[n].command {
                        m.drag = Some(key);
                        unsafe {
                            SetCapture(m.hwnd);
                        }
                    }
                }
                if msg.message == WM_LBUTTONUP {
                    self.choose_menu(false);
                    return true;
                }
            }
            WM_MOUSEWHEEL => {
                let up = (msg.wParam >> 16) as i16 > 0;
                m.pane().wheel(if up { -2 } else { 2 })
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(msg.wParam as u32).filter(|c| c.is_alphanumeric())
                {
                    let p = m.pane();
                    let len = p.rows.len();
                    let n = p.selected.unwrap_or(len - 1);
                    let key = ch.to_lowercase().to_string();
                    if let Some(i) = (1..=len)
                        .map(|i| (i + n) % len)
                        .find(|&i| p.rows[i].title.to_lowercase().starts_with(&key))
                    {
                        p.select(i)
                    }
                }
            }
            WM_KEYDOWN => {
                let key = msg.wParam as u16;
                match key {
                    VK_F6 => {
                        self.native_choice();
                        return true;
                    }
                    VK_ESCAPE if m.confirm.is_some() => m.confirm = None,
                    VK_LEFT | VK_ESCAPE if m.child.is_some() => m.close_child(),
                    VK_ESCAPE => {
                        m.hide(true);
                        return true;
                    }
                    VK_LEFT | VK_RIGHT | VK_RETURN | VK_SPACE | VK_DELETE => {
                        let p = m.pane();
                        let by = match key {
                            VK_LEFT => -1,
                            VK_RIGHT => 1,
                            _ => 0,
                        };
                        if by != 0 && p.sideways(by) {
                            self.menu.draw(&self.t, &self.c, &mut self.dock_icons);
                            return true;
                        }
                        if let Some(n) = p.selected {
                            match p.rows[n].command {
                                Command::Slide(knob) if key != VK_DELETE => {
                                    self.nudge(knob, if key == VK_LEFT { -1 } else { 1 });
                                    self.menu.draw(&self.t, &self.c, &mut self.dock_icons);
                                    return true;
                                }
                                Command::Window(id) if key == VK_DELETE => {
                                    self.close_window(id);
                                    return true;
                                }
                                _ => {}
                            }
                            if key == VK_RETURN
                                || key == VK_SPACE
                                || key == VK_RIGHT && matches!(p.rows[n].command, Command::Sub(_))
                            {
                                self.choose_menu(true);
                                return true;
                            }
                        }
                    }
                    VK_HOME | VK_END | VK_UP | VK_DOWN => {
                        m.confirm = None;
                        if !m.inside {
                            m.close_child()
                        }
                        let p = m.pane();
                        let n = match key {
                            VK_HOME => p.step(None, 1),
                            VK_END => p.step(None, -1),
                            VK_UP => p.step(p.selected, -1),
                            _ => p.step(p.selected, 1),
                        };
                        p.select(n)
                    }
                    _ => return false,
                }
            }
            WM_APP_CLOSE | WM_CLOSE => {
                m.hide(true);
                return true;
            }
            _ => return false,
        }
        self.menu.draw(&self.t, &self.c, &mut self.dock_icons);
        true
    }
    /// F6: el mismo contenido en un menú de Windows, que los lectores de pantalla sí leen.
    fn native_choice(&mut self) {
        unsafe fn build(rows: &[Item], parent: &[usize], paths: &mut Vec<Vec<usize>>) -> HMENU {
            let list = CreatePopupMenu();
            for (i, row) in rows.iter().enumerate() {
                let path = [parent, &[i]].concat();
                let title = crate::wide(&row.title.replace('&', "&&"));
                match &row.command {
                    Command::Line => {
                        AppendMenuW(list, MF_SEPARATOR, 0, null());
                    }
                    Command::Head(_) => {
                        AppendMenuW(list, MF_STRING | MF_GRAYED, 0, title.as_ptr());
                    }
                    // Los botones van como filas sueltas.
                    Command::Strip(items) => {
                        for (col, item) in items.iter().enumerate() {
                            paths.push([parent, &[i, COLUMN + col]].concat());
                            let title = crate::wide(&item.title.replace('&', "&&"));
                            let on = item.on == Some(true);
                            let flags = MF_STRING | if on { MF_CHECKED } else { 0 };
                            AppendMenuW(list, flags, paths.len(), title.as_ptr());
                        }
                    }
                    Command::Sub(items) => {
                        let sub = build(items, &path, paths);
                        AppendMenuW(list, MF_POPUP, sub as usize, title.as_ptr());
                    }
                    _ => {
                        paths.push(path);
                        let mut flags = MF_STRING;
                        if row.disabled() {
                            flags |= MF_GRAYED
                        }
                        if row.on == Some(true) {
                            flags |= MF_CHECKED
                        }
                        AppendMenuW(list, flags, paths.len(), title.as_ptr());
                    }
                }
            }
            list
        }
        let m = &mut self.menu;
        m.close_child();
        let p = m.root.as_ref().unwrap();
        let mut paths = vec![];
        let chosen = unsafe {
            let list = build(&p.rows, &[], &mut paths);
            let id = TrackPopupMenu(list, TPM_RETURNCMD, p.at[0], p.at[1], 0, m.hwnd, null());
            DestroyMenu(list);
            (id as usize)
                .checked_sub(1)
                .and_then(|i| paths.get(i).cloned())
        };
        let Some(path) = chosen.filter(|_| self.menu.opened()) else {
            return;
        };
        self.menu.pane().select(path[0]);
        if let Some(col) = path.get(1).and_then(|c| c.checked_sub(COLUMN)) {
            self.menu.pane().col = col
        } else if path.len() > 1 {
            self.choose_menu(true);
            if !self.menu.inside {
                return;
            }
            self.menu.pane().select(path[1])
        }
        self.choose_menu(true)
    }
}
const WM_APP_CLOSE: u32 = WM_APP + 1;
/// Un menú de muestra suelto, a la escala pedida.
#[cfg(debug_assertions)]
pub fn picture(kind: &'static str, c: &Config, t: &Theme, scale: f32, icons: &mut Cache) -> Canvas {
    let screen = RECT {
        left: 0,
        top: 0,
        right: 5760,
        bottom: 3240,
    };
    let rows = menus::finish(kind, menus::sample(kind, c), c);
    let rows = menus::crown(rows, menus::sample_head(kind), c);
    let mut pane = Pane::new(null_mut(), rows, [0; 4], screen, Side::Above, (c, scale));
    pane.select(pane.step(Some(1), 1));
    pane.changed -= std::time::Duration::from_secs(1);
    pane.paint(t, c, None, icons);
    pane.canvas
}
pub fn preview(c: &Config, t: &Theme, suffix: &str) {
    let screen = RECT {
        left: 0,
        top: 0,
        right: 1366,
        bottom: 768,
    };
    let mut icons = Cache::default();
    for (kind, _) in menus::KINDS {
        let rows = menus::finish(kind, menus::sample(kind, c), c);
        let rows = menus::crown(rows, menus::sample_head(kind), c);
        let mut pane = Pane::new(null_mut(), rows, [0; 4], screen, Side::Above, (c, 1.25));
        pane.select(pane.step(Some(1), 1));
        pane.changed -= std::time::Duration::from_secs(1);
        let asks = pane.rows.iter().position(|r| r.ask.is_some());
        pane.paint(t, c, asks, &mut icons);
        pane.canvas
            .save(&format!("menu-{kind}{suffix}.preview.png"));
    }
}
fn move_group(app: &Entry, monitor: isize) {
    let displays = crate::displays();
    let Some(dst) = displays.iter().find(|d| d.id == monitor) else {
        return;
    };
    for w in &app.windows {
        if !w.id.valid() {
            continue;
        }
        let Some(src) = displays.iter().find(|d| d.id == w.id.monitor()) else {
            continue;
        };
        if src.id == dst.id {
            continue;
        }
        let Some(r) = crate::shell::frame(w.id) else {
            continue;
        };
        let x = dst.work.left
            + (r.left - src.work.left).clamp(
                0,
                (dst.work.right - dst.work.left - (r.right - r.left)).max(0),
            );
        let y = dst.work.top
            + (r.top - src.work.top).clamp(
                0,
                (dst.work.bottom - dst.work.top - (r.bottom - r.top)).max(0),
            );
        unsafe {
            SetWindowPos(
                w.id.hwnd as HWND,
                null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}
