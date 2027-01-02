//! Ventana de la vista general, el lanzador, lo copiado y el cambiador: medidas y dibujo.
use crate::{
    draw::{Cache, Canvas},
    glass::{self, Shape},
    launcher::{Board, Kind, Tile, HEAD},
    mind::mark,
    panel::{Action, Page},
    search::{Home, Mode, Row, Scope, Search, PREFIXES, SCOPES},
    shell::{Entry, WindowId},
    theme::{alpha, mix, Theme},
    uia, Config,
};
use std::{collections::HashMap, time::Instant};
use windows_sys::Win32::{Foundation::*, Graphics::Dwm::*};

/// Alto de una fila con su aire.
const ROW: i32 = 61;
/// Ancho de la miniatura junto a la lista.
const SIDE: i32 = 300;
/// Ancho de la tira de letras.
const STRIP: i32 = 22;
type Area = [i32; 4];
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Run(Action),
    Filter(Scope),
    Tile(usize, Kind),
    Letters,
    Prefix(&'static str),
    /// Título de la carpeta abierta: cambia el nombre.
    Rename,
    Up,
    Power(usize),
}
pub(crate) struct Thumbnail(isize);
impl Drop for Thumbnail {
    fn drop(&mut self) {
        unsafe {
            DwmUnregisterThumbnail(self.0);
        }
    }
}
impl Thumbnail {
    pub(crate) fn new(dest: HWND, id: WindowId) -> Option<Self> {
        let mut thumb = 0;
        if !id.valid() || unsafe { DwmRegisterThumbnail(dest, id.hwnd as HWND, &mut thumb) } < 0 {
            return None;
        }
        Some(Self(thumb))
    }
    pub(crate) fn place(&self, [x, y, w, h]: Area, scale: f32) -> bool {
        let mut size = SIZE::default();
        unsafe {
            if DwmQueryThumbnailSourceSize(self.0, &mut size) < 0 || size.cx <= 0 || size.cy <= 0 {
                return false;
            }
            let ratio = (w as f32 / size.cx as f32).min(h as f32 / size.cy as f32);
            let dx = (size.cx as f32 * ratio).round() as i32;
            let dy = (size.cy as f32 * ratio).round() as i32;
            let left = x + (w - dx) / 2;
            let top = y + (h - dy) / 2;
            let px = |v: i32| (v as f32 * scale).round() as i32;
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                rcDestination: RECT {
                    left: px(left),
                    top: px(top),
                    right: px(left + dx),
                    bottom: px(top + dy),
                },
                opacity: 255,
                fVisible: 1,
                ..Default::default()
            };
            DwmUpdateThumbnailProperties(self.0, &props) >= 0
        }
    }
}
/// Reparto de la ventana, en unidades lógicas.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    x: i32,
    w: i32,
    /// Cuadro de búsqueda.
    field: [i32; 2],
    /// Fila de categorías, si se ve.
    chips: Option<i32>,
    pub top: i32,
    pub bottom: i32,
}
impl Frame {
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}
pub struct Overview {
    pub pending_focus: Option<Instant>,
    pub hwnd: HWND,
    pub origin: POINT,
    pub search: Search,
    pub board: Board,
    pub canvas: Canvas,
    pub pressed: Option<Target>,
    /// El botón se apretó dentro de esta ventana.
    pub down: bool,
    pub hover: Option<Target>,
    /// Lo que espera una segunda pulsación.
    pub confirm: Option<(Target, Instant)>,
    /// Aviso que reemplaza a las ayudas del pie.
    pub note: String,
    /// Se están leyendo las aplicaciones instaladas.
    pub loading: bool,
    pub full: bool,
    pub user: String,
    size: [i32; 2],
    /// Franja libre para el contenido a pantalla completa.
    inset: [i32; 4],
    scale: f32,
    radius: i32,
    hits: Vec<(Area, Target)>,
    thumbs: HashMap<WindowId, Thumbnail>,
}
impl Overview {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            pending_focus: None,
            hwnd,
            origin: POINT::default(),
            search: Search::default(),
            board: Board::default(),
            canvas: Canvas::new(1, 1),
            pressed: None,
            down: false,
            hover: None,
            confirm: None,
            note: String::new(),
            loading: false,
            full: false,
            user: std::env::var("USERNAME").unwrap_or_default(),
            size: [900, 604],
            inset: [0; 4],
            scale: 1.,
            radius: 20,
            hits: vec![],
            thumbs: HashMap::new(),
        }
    }
    /// Tamaño que pide cada contenido. Nada significa la pantalla entera.
    pub fn wanted(home: Home, c: &Config) -> Option<[i32; 2]> {
        let l = &c.launcher;
        match home {
            Home::Windows => Some([900, 604]),
            Home::Clips => Some([640, 560]),
            Home::Switch => Some([800, 452]),
            Home::Launcher if l.style == "full" => None,
            Home::Launcher => Some([l.width, l.height]),
        }
    }
    /// `free` es lo que dejan el dock y la barra.
    pub fn layout(&mut self, work: RECT, free: RECT, dpi: f32, size: Option<[i32; 2]>) {
        let width = work.right - work.left;
        let height = work.bottom - work.top;
        self.full = size.is_none();
        let (scale, w, h) = match size {
            Some([w, h]) => {
                let scale = dpi
                    .min((width - 36) as f32 / w as f32)
                    .min((height - 48) as f32 / h as f32)
                    .max(0.25);
                self.size = [w, h];
                let px = |v: i32| (v as f32 * scale).round() as i32;
                (scale, px(w), px(h))
            }
            None => {
                // Nunca menos lugar del que necesita la grilla más chica.
                let scale = dpi
                    .min(width as f32 / 560.)
                    .min(height as f32 / 400.)
                    .max(0.25);
                let unit = |v: i32| (v as f32 / scale).floor() as i32;
                self.size = [unit(width), unit(height)];
                self.inset = [
                    unit(free.left - work.left),
                    unit(free.top - work.top),
                    unit(work.right - free.right),
                    unit(work.bottom - free.bottom),
                ]
                .map(|v| v.max(0));
                (scale, width, height)
            }
        };
        if self.canvas.w != w || self.canvas.h != h {
            self.canvas = Canvas::new(w, h)
        }
        self.scale = scale;
        self.canvas.scale(scale);
        self.origin = POINT {
            x: work.left + (width - w) / 2,
            y: work.top + (height - h) / 2,
        };
        let page = self.frame().height() / ROW;
        self.search.page = page.max(1) as usize;
    }
    pub fn frame(&self) -> Frame {
        let [w, h] = self.size;
        let s = &self.search;
        match s.home {
            Home::Windows => Frame {
                x: 26,
                w: w - 52,
                field: [64, 58],
                chips: Some(136),
                top: 183,
                bottom: h - 49,
            },
            Home::Switch => Frame {
                x: 24,
                w: w - 48,
                field: [12, 40],
                chips: None,
                top: 60,
                bottom: h - 46,
            },
            _ => {
                let [left, top, right, bottom] = if self.full { self.inset } else { [0; 4] };
                let side = if self.full { 48 } else { 24 };
                let room = w - left - right - 2 * side;
                let wide = if self.full { room.min(1180) } else { room };
                let y = top + if self.full { 34 } else { 20 };
                let rows = s.home == Home::Launcher && !s.tiles();
                let chips = rows.then_some(y + 62);
                Frame {
                    x: left + side + (room - wide) / 2,
                    w: wide,
                    field: [y, 50],
                    chips,
                    top: y + if rows { 106 } else { 62 },
                    bottom: h - bottom - 50,
                }
            }
        }
    }
    fn strip(&self, c: &Config) -> i32 {
        if c.launcher.letters && self.board.folder.is_none() {
            STRIP
        } else {
            0
        }
    }
    /// Columnas y tamaño de cada ficha con el lugar que hay.
    fn cells(&self, c: &Config) -> (usize, [i32; 2]) {
        let l = &c.launcher;
        let room = self.frame().w - self.strip(c);
        if l.style == "list" {
            return (1, [room, l.icon.min(44) + 14]);
        }
        // A pantalla completa entran más columnas: la ficha no se estira sin límite.
        let widest = l.icon * 2 + 84;
        let columns = if self.full {
            (room / widest).max(l.columns)
        } else {
            l.columns
        };
        let columns = columns.min(room / (l.icon + 16)).max(1);
        let label = if l.labels { 28 } else { 0 };
        (columns as usize, [room / columns, l.icon + 24 + label])
    }
    /// Rehace el contenido con lo que hay ahora.
    pub fn fill(&mut self, c: &Config, apps: &[Entry], reset: bool) {
        self.search.rebuild(apps, reset);
        if self.search.home == Home::Launcher {
            let (columns, cell) = self.cells(c);
            self.board.fill(c, apps, &self.search, columns, cell);
            self.board.roll(0, self.frame().height())
        }
        self.search
            .fit((self.frame().height() / ROW).max(1) as usize)
    }
    /// Lleva lo dibujado a la ventana. Las miniaturas de DWM quedan encima del cristal, viajan con
    /// la ventana y se atenúan con ella.
    pub fn present(&self, dy: i32, alpha: u8) {
        let (x, y) = (self.origin.x, self.origin.y + dy);
        let (w, h) = (self.canvas.w, self.canvas.h);
        let r = Shape::Round((self.radius as f32 * self.scale).round() as i32);
        glass::place(self.hwnd, [x, y, w, h], [0, 0, w, h], r, alpha);
        self.canvas.present(self.hwnd, x, y, alpha);
    }
    /// Punto de la ventana en unidades lógicas.
    pub fn local(&self, l: LPARAM) -> [i32; 2] {
        [l as i16, (l >> 16) as i16].map(|v| (f32::from(v) / self.scale) as i32)
    }
    pub fn hit(&self, [x, y]: [i32; 2]) -> Option<Target> {
        self.spot([x, y]).map(|v| v.1.clone())
    }
    fn spot(&self, [x, y]: [i32; 2]) -> Option<&(Area, Target)> {
        self.hits
            .iter()
            .find(|([a, b, w, h], _)| (*a..a + w).contains(&x) && (*b..b + h).contains(&y))
    }
    /// Lugar en pantalla de un control, si se ve.
    pub fn place(&self, target: &Target) -> Option<Area> {
        let area = self.hits.iter().find(|h| h.1 == *target)?.0;
        Some(self.screen(area))
    }
    pub fn screen(&self, area: Area) -> Area {
        let [x, y, w, h] = area.map(|v| (v as f32 * self.scale).round() as i32);
        [self.origin.x + x, self.origin.y + y, w, h]
    }
    pub fn spots(&self) -> &[(Area, Target)] {
        &self.hits
    }
    /// El cuadro donde se escribe.
    pub fn box_area(&self) -> Area {
        let f = self.frame();
        [f.x, f.field[0], f.w, f.field[1]]
    }
    /// Letra que corresponde a una altura de la tira.
    pub fn letter(&self, y: i32) -> Option<char> {
        let f = self.frame();
        let list = &self.board.letters;
        let step = self.letter_step();
        let from = f.top + (f.height() - step * list.len() as i32) / 2;
        let last = list.len().checked_sub(1)? as i32;
        let i = ((y - from) / step.max(1)).clamp(0, last);
        list.get(i as usize).map(|l| l.0)
    }
    fn letter_step(&self) -> i32 {
        (self.frame().height() / self.board.letters.len().max(1) as i32).min(20)
    }
    /// Pide confirmar. Devuelve si ya se había pedido hace un momento.
    pub fn confirmed(&mut self, target: &Target) -> bool {
        let ready = self
            .confirm
            .take()
            .is_some_and(|(t, at)| t == *target && at.elapsed().as_secs() < 4);
        if !ready {
            self.confirm = Some((target.clone(), Instant::now()))
        }
        ready
    }
    /// Olvida el aviso y lo que esperaba confirmación.
    pub fn calm(&mut self) {
        self.confirm = None;
        self.note.clear()
    }
    pub fn close(&mut self) {
        self.calm();
        self.pending_focus = None;
        self.thumbs.clear();
        self.pressed = None;
        self.down = false;
        self.hover = None;
        self.board.drag = None;
        self.board.naming = None;
        self.hits.clear();
        self.search.close();
        crate::visible(self.hwnd, false);
        uia::touch(uia::VIEW)
    }
    pub fn live_count(&self) -> usize {
        self.thumbs.len()
    }
    fn soft(t: &Theme) -> u32 {
        if t.glass {
            alpha(t.accent, 0.1)
        } else {
            mix(t.bg, t.accent, 0.075)
        }
    }
    fn hot(&self, target: &Target) -> bool {
        self.hover.as_ref() == Some(target)
    }
    pub fn render(&mut self, cache: &mut Cache, t: &Theme, c: &Config, live: bool) {
        self.hits.clear();
        self.canvas.clear();
        self.radius = if self.full { 0 } else { t.radius };
        let [w, h] = self.size;
        let f = self.frame();
        // A pantalla completa el resto de una división puede dejar un píxel afuera.
        if self.full {
            self.canvas.rect(0, 0, w + 1, h + 1, self.radius, t.panel)
        } else {
            self.canvas.pane([0, 0, w, h], self.radius, t.panel, t, 1.)
        }
        if self.search.home == Home::Windows {
            self.title(t)
        }
        self.field(&f, t);
        self.chips(&f, t);
        let side = self.beside();
        let grid = self.search.grid();
        let wanted: Vec<WindowId> = {
            let s = &self.search;
            let rows = s.rows.iter().enumerate().skip(s.offset).take(6);
            rows.filter(|(i, r)| !r.minimized && (grid || side && s.selected == Some(*i)))
                .filter_map(|(_, r)| match r.action {
                    Action::Focus(id) => Some(id),
                    _ => None,
                })
                .collect()
        };
        self.thumbs.retain(|id, _| live && wanted.contains(id));
        if live {
            for id in wanted {
                if !self.thumbs.contains_key(&id) {
                    if let Some(thumb) = Thumbnail::new(self.hwnd, id) {
                        self.thumbs.insert(id, thumb);
                    }
                }
            }
        }
        if self.search.tiles() {
            self.tiles(cache, &f, t, c)
        } else if grid {
            self.windows(cache, t)
        } else {
            self.rows(cache, &f, t, side);
            if side {
                self.preview(cache, &f, t)
            }
        }
        if self.search.rows.is_empty() && !self.search.tiles() {
            self.empty(&f, t)
        }
        if self.loading {
            // Los resultados guardados siguen a la vista.
            let [y, tall] = f.field;
            self.canvas
                .rect(f.x + 22, y + tall - 3, f.w * 2 / 5, 2, 1, t.accent)
        }
        self.footer(&f, t);
        uia::touch(uia::VIEW)
    }
    /// Se muestra al costado la ventana elegida.
    fn beside(&self) -> bool {
        let s = &self.search;
        s.home == Home::Switch || s.home != Home::Clips && s.mode().0 == Mode::Windows
    }
    fn title(&mut self, t: &Theme) {
        let (s, b) = (&self.search, &self.canvas);
        b.text("VEIL", [26, 16, 78, 36], 19, t.accent, true, false);
        b.text(
            tr!("Vista general"),
            [105, 16, 235, 36],
            16,
            t.fg,
            false,
            false,
        );
        if self.pending_focus.is_some() {
            b.text(
                tr!("Hacé clic en la búsqueda antes de escribir"),
                [256, 16, 440, 36],
                15,
                t.accent,
                true,
                true,
            );
        }
        b.text(
            &format!("{}  /  {}", s.selected.map_or(0, |i| i + 1), s.rows.len()),
            [711, 16, 105, 36],
            14,
            t.muted,
            false,
            true,
        );
        let area = [839, 16, 34, 34];
        b.rect(839, 16, 34, 34, 17, t.tile);
        b.glyph("\u{e711}", area, 12, t.fg);
        self.hits.push((area, Target::Run(Action::Close)));
    }
    fn field(&mut self, f: &Frame, t: &Theme) {
        let (s, b) = (&self.search, &self.canvas);
        let ([y, tall], x, w) = (f.field, f.x, f.w);
        if s.home == Home::Switch {
            let area = [x + 2, y, w - 4, tall];
            return b.text(tr!("Cambiar de ventana"), area, 16, t.fg, true, false);
        }
        b.rect(x, y, w, tall, t.inner.max(8).min(tall / 2) + 8, t.tile);
        b.glyph("\u{e721}", [x + 14, y, 36, tall], 18, t.accent);
        let placeholder = match (s.home, s.scope) {
            (Home::Clips, _) => tr!("Buscar en lo que copiaste…"),
            (Home::Launcher, _) => tr!("Buscar aplicaciones, archivos, acciones…"),
            (_, Scope::All) => tr!("Buscar ventanas, aplicaciones o acciones…"),
            (_, Scope::Apps) => tr!("Buscar una aplicación…"),
            (_, Scope::Windows) => tr!("Buscar por ventana o título…"),
            (_, Scope::Commands) => tr!("Buscar una acción…"),
        };
        let empty = s.query.is_empty();
        let signs = empty && s.home == Home::Launcher && w >= 560;
        let many = s.signs().count() as i32;
        let room = w - 85 - if signs { many * 34 } else { 0 };
        let text = if empty { placeholder } else { &s.query };
        let size = if tall > 54 { 20 } else { 17 };
        let col = if empty { t.muted } else { t.fg };
        // Al escribir mucho se ve el final, que es donde está el cursor.
        let mut shown = text;
        while !empty && b.measure(shown, size, false) > room {
            let mut rest = shown.chars();
            rest.next();
            shown = rest.as_str()
        }
        b.text(shown, [x + 60, y, room, tall], size, col, false, false);
        if signs {
            for (i, (sign, ..)) in s.signs().enumerate() {
                let left = x + w - 10 - 34 * (many - i as i32);
                let area = [left, y + (tall - 32) / 2, 32, 32];
                let target = Target::Prefix(sign);
                if self.hot(&target) {
                    b.rect(area[0], area[1], 32, 32, 10, t.soft(0.1))
                }
                b.text(sign, area, 15, t.muted, true, true);
                self.hits.push((area, target))
            }
        }
    }
    fn chips(&mut self, f: &Frame, t: &Theme) {
        let Some(y) = f.chips else { return };
        let (s, b) = (&self.search, &self.canvas);
        let mut left = f.x;
        let mode = s.mode().0;
        if mode != Mode::All {
            // Con un prefijo las categorías no intervienen: se dice qué se está buscando.
            let sign = if mode == Mode::Files(true) {
                "//"
            } else {
                &s.query[..1]
            };
            let name = match mode {
                Mode::Files(true) => tr!("dentro de archivos"),
                _ => PREFIXES
                    .iter()
                    .find(|p| p.0 == sign)
                    .map_or("", |p| tr!(p.1)),
            };
            let text = format!("{sign}  {name}");
            let wide = b.measure(&text, 14, true) + 32;
            b.rect(left, y, wide, 34, 17, t.accent);
            b.text(&text, [left, y, wide, 34], 14, t.bg, true, true);
            return;
        }
        for ((scope, label), width) in SCOPES.into_iter().zip([78, 112, 136, 105]) {
            let label = tr!(label);
            let area = [left, y, width, 34];
            let on = scope == s.scope;
            let target = Target::Filter(scope);
            b.rect(
                left,
                y,
                width,
                34,
                17,
                if on { t.accent } else { Self::soft(t) },
            );
            if !on && self.hot(&target) {
                b.rect(left, y, width, 34, 17, t.soft(0.08))
            }
            b.text(label, area, 14, if on { t.bg } else { t.fg }, on, true);
            self.hits.push((area, target));
            left += width + 8;
        }
        if s.grid() && s.rows.len() > 6 {
            b.text(
                &say!(
                    "Página {} de {}",
                    "Page {} of {}",
                    s.offset / 6 + 1,
                    s.rows.len().div_ceil(6)
                ),
                [717, 136, 157, 34],
                13,
                t.muted,
                false,
                true,
            );
        }
    }
    /// Miniatura de una ventana en un lugar. Sin ella se ve su icono.
    fn picture(&mut self, row: &Row, area: Area) -> bool {
        let Action::Focus(id) = row.action else {
            return false;
        };
        let shown = self
            .thumbs
            .get(&id)
            .is_some_and(|thumb| thumb.place(area, self.scale));
        if !shown {
            self.thumbs.remove(&id);
        }
        shown
    }
    fn windows(&mut self, cache: &mut Cache, t: &Theme) {
        let offset = self.search.offset;
        let rows: Vec<Row> = self
            .search
            .rows
            .iter()
            .skip(offset)
            .take(6)
            .cloned()
            .collect();
        for (n, row) in rows.into_iter().enumerate() {
            let selected = self.search.selected == Some(offset + n);
            let n = n as i32;
            let area = [26 + n % 3 * 286, 186 + n / 3 * 182, 276, 172];
            let [x, y, w, _] = area;
            let target = Target::Run(row.action.clone());
            self.slab(area, &target, selected, t);
            self.hits.push((area, target));
            let preview = self.picture(&row, [x + 10, y + 10, w - 20, 102]);
            let b = &self.canvas;
            b.rect(x + 9, y + 9, w - 18, 104, 10, t.soft(0.06));
            if !preview {
                b.icon(cache, &row.icon, &row.detail, x + w / 2 - 25, y + 34, 50);
            } else {
                b.icon(cache, &row.icon, &row.detail, x + 14, y + 128, 28);
            }
            let inset = if preview { 49 } else { 13 };
            b.text(
                &row.title,
                [x + inset, y + 117, w - inset - 10, 25],
                14,
                t.fg,
                true,
                false,
            );
            let marker = if row.minimized {
                tr!("Minimizada")
            } else if Some(row.action.clone()) == self.search.origin.map(Action::Focus) {
                tr!("Actual")
            } else {
                ""
            };
            let space = if marker.is_empty() { 0 } else { 86 };
            b.text(
                &where_is(&row),
                [x + inset, y + 140, w - inset - 10 - space, 22],
                12,
                t.muted,
                false,
                false,
            );
            if !marker.is_empty() {
                let area = [x + w - 97, y + 140, 88, 22];
                b.text(marker, area, 12, t.accent, true, true);
            }
        }
    }
    /// Fondo de una fila o ficha.
    fn slab(&self, area: Area, target: &Target, selected: bool, t: &Theme) {
        let [x, y, w, h] = area;
        let fill = if selected { t.tile } else { Self::soft(t) };
        let b = &self.canvas;
        b.rect(x + 2, y + 2, w - 4, h - 4, t.inner, fill);
        if self.hot(target) && !selected {
            b.rect(x + 2, y + 2, w - 4, h - 4, t.inner, t.soft(0.07))
        }
        if selected {
            b.stroke(area, t.inner + 2, 2., t.accent)
        }
    }
    fn rows(&mut self, cache: &mut Cache, f: &Frame, t: &Theme, side: bool) {
        let s = &self.search;
        let (offset, mut y) = (s.offset, f.top);
        let mut count = s.page;
        if s.nothing {
            let text = say!("Nada con «{}»", "Nothing for “{}”", s.query.trim());
            let area = [f.x + 4, y, f.w - 8, 38];
            self.canvas.text(&text, area, 17, t.fg, true, false);
            y += 46;
            count = count.min(2)
        }
        if s.reply().is_some() {
            count = count.min(2);
            let tall = f.height() - 2 * ROW - 6;
            self.reply([f.x, y, f.w, tall], t);
            y += tall + 6
        }
        let s = &self.search;
        let w = f.w - if side { SIDE } else { 0 };
        let emoji = s.mode().0 == Mode::Emoji;
        let rows: Vec<Row> = s.rows.iter().skip(offset).take(count).cloned().collect();
        for (n, row) in rows.into_iter().enumerate() {
            let selected = self.search.selected == Some(offset + n);
            let area = [f.x, y + n as i32 * ROW, w, 56];
            let target = Target::Run(row.action.clone());
            self.slab(area, &target, selected, t);
            self.line(cache, area, &row, &target, emoji, t);
            self.hits.push((area, target))
        }
    }
    /// La respuesta del asistente, debajo de lo que se preguntó. Lo que no entra se lee en su página.
    fn reply(&self, [x, y, w, h]: Area, t: &Theme) {
        let (s, b) = (&self.search, &self.canvas);
        let Some(r) = s.reply() else { return };
        b.rect(x + 2, y + 2, w - 4, h - 4, t.inner, Self::soft(t));
        let area = [x + 20, y + 14, w - 40, h - 28];
        if let Some(why) = r.error.as_ref().filter(|_| r.text.is_empty()) {
            b.glyph("\u{e783}", [x + 14, y + 12, 30, 24], 17, t.alert);
            return b.paragraph(why, [x + 52, y + 14, w - 72, h - 28], 5, 15, t.fg);
        }
        if r.text.trim().is_empty() {
            b.glyph(crate::mind::GLYPH, [x + 14, y + 12, 30, 24], 17, t.accent);
            let text = tr!("Pensando…");
            return b.text(
                text,
                [x + 52, y + 12, w - 72, 24],
                15,
                t.muted,
                false,
                false,
            );
        }
        // Con esto alcanza para llenar la vista más alta.
        let end = r
            .text
            .char_indices()
            .nth(4000)
            .map_or(r.text.len(), |c| c.0);
        let mut known = HashMap::new();
        let mut measure = |s: &str, f: mark::Face, n: i32| {
            *known
                .entry((s.to_owned(), f, n))
                .or_insert_with(|| b.advance_in(s, n, f))
        };
        let laid = mark::lay(&mark::read(&r.text[..end]), area[2], &mut measure);
        let going = s.answering && end == r.text.len();
        // Solo renglones enteros: uno cortado al medio parece un error de dibujo.
        let ends = laid.rows.iter().map(|r| r.y + r.tall);
        let fits = ends.take_while(|e| *e <= area[3]).last().unwrap_or(0);
        let room = [area[1], area[1] + fits];
        b.clip([x + 2, y + 2, w - 4, h - 4]);
        crate::panel::written(b, t, &laid, area, room, &mut measure, going as usize);
        b.unclip()
    }
    fn line(
        &self,
        cache: &mut Cache,
        area: Area,
        row: &Row,
        target: &Target,
        emoji: bool,
        t: &Theme,
    ) {
        let ([x, y, w, h], b) = (area, &self.canvas);
        let disabled = matches!(row.action, Action::Disabled(_));
        let fg = if disabled { t.muted } else { t.fg };
        let spot = [x + 9, y, 46, h];
        let symbol = |c: char| ('\u{e000}'..='\u{f8ff}').contains(&c);
        if emoji {
            b.emoji(&row.icon, spot, 26, t.fg)
        } else if row.icon.starts_with(symbol) {
            let col = if disabled { t.muted } else { t.accent };
            b.glyph(&row.icon, spot, 19, col)
        } else if row.icon.is_empty() {
            b.text("→", spot, 24, t.accent, true, true)
        } else {
            b.icon(cache, &row.icon, &row.title, x + 15, y + 11, 34)
        }
        let asked = self.confirm.as_ref().is_some_and(|c| c.0 == *target);
        // Al lado de la miniatura no entra el verbo: la fila elegida lo dice en el pie.
        let verb = match () {
            _ if w < 520 && !asked => "",
            _ if disabled => tr!("No disponible"),
            _ if asked => tr!("¿Abrir igual?"),
            _ => row.verb(),
        };
        let room = w - 75 - if verb.is_empty() { 0 } else { 130 };
        let title = [x + 60, y + 4, room, 26];
        b.marked(&row.title, title, 15, [fg, t.accent], &row.marks);
        let detail = [x + 60, y + 28, room, 23];
        b.text(&where_is(row), detail, 13, t.muted, false, false);
        let area = [x + w - 132, y, 120, h];
        b.text(verb, area, 14, t.accent, true, true);
    }
    fn preview(&mut self, cache: &mut Cache, f: &Frame, t: &Theme) {
        let s = &self.search;
        let Some(row) = s.selected.and_then(|i| s.rows.get(i)).cloned() else {
            return;
        };
        let (x, w) = (f.x + f.w - SIDE + 14, SIDE - 14);
        let tall = f.height().min(236);
        self.canvas
            .rect(x, f.top + 2, w, tall, t.inner, Self::soft(t));
        let area = [x + 10, f.top + 12, w - 20, tall - 68];
        let live = self.picture(&row, area);
        let b = &self.canvas;
        if !live {
            let (mid, y) = (x + w / 2, f.top + (tall - 56) / 2);
            b.icon(cache, &row.icon, &row.detail, mid - 28, y - 24, 56)
        }
        let y = f.top + tall - 48;
        b.text(&row.title, [x + 12, y, w - 24, 24], 13, t.fg, true, false);
        let area = [x + 12, y + 22, w - 24, 20];
        b.text(&where_is(&row), area, 12, t.muted, false, false);
    }
    fn tiles(&mut self, cache: &mut Cache, f: &Frame, t: &Theme, c: &Config) {
        let list = c.launcher.style == "list";
        let strip = self.strip(c);
        let from = self.board.scroll.round() as i32;
        self.canvas.clip([f.x, f.top, f.w, f.height()]);
        let heads: Vec<_> = self.board.grid.heads().collect();
        for (i, y) in heads {
            let y = y - from;
            if y + HEAD < 0 || y > f.height() {
                continue;
            }
            self.head(i, f, y, t)
        }
        let drag = self.board.drag.as_ref().filter(|d| d.moving);
        let (held, onto) = (drag.map(|d| d.tile), drag.and_then(|d| d.onto));
        for i in self
            .board
            .grid
            .visible(from, f.height())
            .into_iter()
            .flatten()
        {
            let tile = &self.board.tiles[i];
            let [x, y, w, h] = self.board.grid.place(i);
            let area = [f.x + x, f.top + y - from, w, h];
            let target = Target::Tile(i, tile.kind.clone());
            let [l, top, w, h] = [area[0] + 3, area[1] + 2, w - 6, h - 4];
            let b = &self.canvas;
            if self.board.selected == Some(i) {
                b.rect(l, top, w, h, t.inner, t.tile);
                b.stroke([l, top, w, h], t.inner, 1.5, t.accent)
            } else if onto == Some(i) {
                b.rect(l, top, w, h, t.inner, Self::soft(t));
                b.stroke([l, top, w, h], t.inner, 2., t.accent)
            } else if self.hot(&target) {
                b.rect(l, top, w, h, t.inner, t.soft(0.08))
            }
            if held != Some(i) {
                self.tile(cache, area, tile, c, t)
            }
            // Lo que asoma solo un poco no se puede pulsar fuera de la lista.
            let low = area[1].max(f.top);
            let high = (area[1] + area[3]).min(f.bottom);
            if high - low > 8 {
                self.hits
                    .push(([area[0], low, area[2], high - low], target))
            }
        }
        self.canvas.unclip();
        let room = f.height();
        if self.board.grid.total > room {
            let tall = (room * room / self.board.grid.total).max(28);
            let left = self.board.grid.total - room;
            let y = f.top + (room - tall) * from.clamp(0, left) / left;
            let x = f.x + f.w + if self.full { 12 } else { 9 };
            self.canvas.rect(x, y, 3, tall, 1, t.soft(0.24))
        }
        if strip > 0 && self.board.letters.len() > 1 {
            self.letters(f, t)
        }
        if let Some(d) = self.board.drag.as_ref().filter(|d| d.moving) {
            let icon = c.launcher.icon.min(if list { 32 } else { 96 });
            let [x, y] = d.at.map(|v| v - icon / 2);
            if let Tile {
                kind: Kind::App(path),
                name,
                ..
            } = &self.board.tiles[d.tile]
            {
                self.canvas.icon(cache, path, name, x, y, icon)
            }
        }
        if self.board.tiles.is_empty() {
            let text = if self.loading {
                tr!("Leyendo aplicaciones…")
            } else if self.board.folder.is_some() {
                tr!("Esta carpeta está vacía")
            } else {
                tr!("No encontré aplicaciones")
            };
            let area = [f.x, f.top + f.height() / 2 - 20, f.w, 40];
            self.canvas.text(text, area, 18, t.fg, true, true)
        }
    }
    /// Título de una sección. El de una carpeta abierta se puede cambiar.
    fn head(&mut self, i: usize, f: &Frame, y: i32, t: &Theme) {
        let b = &self.canvas;
        let area = [f.x + 6, f.top + y, f.w - 40, HEAD];
        let title = &self.board.titles[i];
        if self.board.folder.is_none() {
            return b.text(title, area, 13, t.muted, true, false);
        }
        let back = [f.x, f.top + y, 34, HEAD];
        if self.hot(&Target::Up) {
            b.rect(back[0], back[1], back[2], back[3], 10, t.soft(0.1))
        }
        b.glyph("\u{e72b}", back, 13, t.fg);
        let naming = self.board.naming.as_ref();
        let text = naming.map_or(title.clone(), |v| format!("{v}▏"));
        let wide = (b.measure(&text, 15, true) + 24).clamp(120, f.w - 50);
        let name = [f.x + 38, f.top + y + 1, wide, HEAD - 2];
        if naming.is_some() {
            b.outline(name, 8, t.accent)
        } else if self.hot(&Target::Rename) {
            b.rect(name[0], name[1], name[2], name[3], 8, t.soft(0.1))
        }
        b.text(
            &text,
            [name[0] + 8, name[1], wide - 12, name[3]],
            15,
            t.fg,
            true,
            false,
        );
        self.hits.push((back, Target::Up));
        self.hits.push((name, Target::Rename))
    }
    fn tile(&self, cache: &mut Cache, [x, y, w, h]: Area, tile: &Tile, c: &Config, t: &Theme) {
        let b = &self.canvas;
        let l = &c.launcher;
        let list = l.style == "list";
        let icon = if list { l.icon.min(44) } else { l.icon };
        let [left, top] = if list {
            [x + 12, y + (h - icon) / 2]
        } else {
            [x + (w - icon) / 2, y + 12]
        };
        match &tile.kind {
            Kind::App(path) => b.icon(cache, path, &tile.name, left, top, icon),
            Kind::Folder(_) => {
                b.rect(left, top, icon, icon, icon / 4, Self::soft(t));
                b.outline([left, top, icon, icon], icon / 4, t.soft(0.16));
                let small = icon * 3 / 8;
                let pad = (icon - 2 * small) / 3;
                for (i, path) in tile.inside.iter().enumerate() {
                    let (col, row) = (i as i32 % 2, i as i32 / 2);
                    let at = |n: i32| pad + n * (small + pad);
                    b.icon(cache, path, "", left + at(col), top + at(row), small)
                }
            }
        }
        if list {
            let side = if tile.detail.is_empty() { 0 } else { w / 3 };
            let from = x + icon + 26;
            let area = [from, y, w - icon - 34 - side, h];
            b.text(&tile.name, area, 14, t.fg, false, false);
            let area = [x + w - side, y, side - 10, h];
            b.text(&tile.detail, area, 12, t.muted, false, false)
        } else if l.labels {
            let area = [x + 6, y + icon + 16, w - 12, 26];
            b.text(&tile.name, area, 12, t.fg, false, true)
        }
    }
    fn letters(&mut self, f: &Frame, t: &Theme) {
        let list = &self.board.letters;
        let step = self.letter_step();
        let n = list.len() as i32;
        let (x, y) = (f.x + f.w - STRIP + 4, f.top + (f.height() - step * n) / 2);
        // La letra de la primera ficha de «Todas» que está a la vista.
        let from = self.board.scroll as i32;
        let now = list
            .iter()
            .rev()
            .find(|l| self.board.grid.place(l.1)[1] - HEAD <= from)
            .map(|l| l.0);
        let size = (step - 3).clamp(8, 12);
        // Si no entran todas se escribe una de cada tantas; la tira sigue llevando a cualquiera.
        let every = (11 / step.max(1) + 1) as usize;
        for (i, (letter, _)) in list.iter().enumerate() {
            if i % every != 0 {
                continue;
            }
            let on = now == Some(*letter);
            let col = if on { t.accent } else { t.muted };
            let area = [x, y + i as i32 * step, STRIP - 4, step];
            self.canvas
                .text(&letter.to_string(), area, size, col, on, true)
        }
        self.hits
            .push(([x - 2, f.top, STRIP, f.height()], Target::Letters))
    }
    /// Qué decir cuando no hay filas.
    fn empty(&self, f: &Frame, t: &Theme) {
        let s = &self.search;
        let (mode, text) = s.mode();
        let short = text.chars().filter(|c| c.is_alphanumeric()).count() < 2;
        let none = say!("Nada con «{text}»", "Nothing for “{text}”");
        let hint = |sign: &str| {
            PREFIXES
                .iter()
                .find(|p| p.0 == sign)
                .map_or("", |p| tr!(p.2))
        };
        let (title, detail) = match mode {
            Mode::Files(_) if s.files.slow() => (tr!("Buscando archivos…"), ""),
            // Recién empieza: anunciarlo haría parpadear cada letra.
            Mode::Files(_) if s.files.waiting() => ("", ""),
            Mode::Files(_) if text.is_empty() => (tr!("Archivos"), hint("/")),
            Mode::Files(_) if short => (tr!("Archivos"), tr!("Escribí al menos dos letras")),
            Mode::Files(_) => (
                none.as_str(),
                tr!("El índice de Windows cubre tus carpetas habituales. Podés sumar otras en su configuración."),
            ),
            Mode::Calc => (tr!("Calculadora"), hint("=")),
            Mode::Web => (tr!("Buscar en la web"), hint("?")),
            Mode::Mind => (tr!("Preguntarle al asistente"), hint(crate::search::ASK)),
            Mode::Emoji if text.is_empty() => (tr!("Emojis y símbolos"), hint(":")),
            Mode::Clips if text.is_empty() => (
                tr!("Todavía no copiaste ningún texto"),
                tr!("Se guardan los últimos 50, solo en memoria. Se borran al salir y al bloquear."),
            ),
            _ if !crate::shell::seen() && (s.grid() || s.home == Home::Switch) => (
                tr!("VEIL no ve tus ventanas"),
                tr!("Está apagado en Personalización → Privacidad."),
            ),
            _ if s.grid() || s.home == Home::Switch => (tr!("No hay ventanas visibles"), ""),
            Mode::Windows if text.is_empty() => (tr!("No hay ventanas visibles"), ""),
            _ => (
                none.as_str(),
                tr!("Probá otro término o cambiá de categoría con Tab."),
            ),
        };
        let y = f.top + f.height() / 2 - 44;
        let b = &self.canvas;
        b.text(title, [f.x, y, f.w, 38], 21, t.fg, true, true);
        b.text(detail, [f.x, y + 42, f.w, 30], 14, t.muted, false, true);
    }
    fn footer(&mut self, f: &Frame, t: &Theme) {
        let b = &self.canvas;
        let (x, w, y) = (f.x, f.w, f.bottom);
        b.rect(x, y, w, 1, 0, t.soft(0.16));
        let area = [x + 4, y + 6, w - 8, 36];
        if !self.note.is_empty() || self.search.lost {
            let text = if self.search.lost {
                tr!("La selección ya no está disponible. Elegí otra con las flechas.")
            } else {
                &self.note
            };
            return b.text(text, area, 14, t.accent, false, true);
        }
        if self.search.tiles() {
            return self.dashboard(area, t);
        }
        let s = &self.search;
        let does = match s.current() {
            None => "",
            Some(Action::Copy(_) | Action::Paste(_)) => tr!("Enter copia"),
            Some(Action::Focus(_)) => tr!("Enter cambia a la ventana"),
            Some(Action::Web(_)) => tr!("Enter busca"),
            Some(Action::Mind(crate::mind::Do::Ask(_))) => tr!("Enter pregunta"),
            Some(_) => tr!("Enter abre"),
        };
        let more = match (s.home, does) {
            (Home::Switch, _) => tr!("Soltá Alt para cambiar   ·   Esc cancela").into(),
            (_, "") => tr!("Esc vuelve").into(),
            (_, does) => say!("{does}   ·   → más opciones", "{does}   ·   → more options"),
        };
        let wide = b.measure(&more, 13, false) + 12;
        let area = [x + w - wide, y + 6, wide, 36];
        b.text(&more, area, 13, t.muted, false, true);
        let slow = s.files.slow() && !s.rows.is_empty();
        if s.home != Home::Windows || !s.query.is_empty() || slow {
            let text = match s.home {
                _ if slow => tr!("Buscando archivos…"),
                Home::Clips if s.clips.paused() => tr!("En pausa: no se guarda lo que copies"),
                Home::Windows | Home::Launcher if s.mode().0 == Mode::All => {
                    tr!("Tab cambia la categoría")
                }
                _ => "",
            };
            let area = [x + 4, y + 6, w - wide - 8, 36];
            return b.text(text, area, 13, t.muted, false, false);
        }
        let mut left = x;
        for (sign, name, _) in s.signs() {
            let name = tr!(name);
            let wide = b.measure(sign, 14, true) + b.measure(name, 13, false) + 10;
            let area = [left, y + 8, wide, 32];
            let target = Target::Prefix(sign);
            if self.hot(&target) {
                b.rect(area[0], area[1], wide, 32, 10, t.soft(0.1))
            }
            let first = b.measure(sign, 14, true);
            let part = [left + 5, y + 8, first, 32];
            b.text(sign, part, 14, t.accent, true, false);
            let part = [left + first + 4, y + 8, wide - first, 32];
            b.text(name, part, 13, t.muted, false, false);
            self.hits.push((area, target));
            left += wide + 4
        }
    }
    /// Pie del lanzador: quién sos, ajustes y energía.
    fn dashboard(&mut self, [x, y, w, h]: Area, t: &Theme) {
        let b = &self.canvas;
        b.glyph("\u{e77b}", [x, y, 28, h], 15, t.muted);
        b.text(&self.user, [x + 34, y, w - 330, h], 13, t.fg, false, false);
        let mut right = x + w;
        let entries = [
            (Target::Power(3), "\u{e7e8}", tr!("Apagar")),
            (Target::Power(1), "\u{e708}", tr!("Suspender")),
            (
                Target::Run(Action::Page(Page::Settings)),
                "\u{e713}",
                tr!("Ajustes"),
            ),
        ];
        for (target, icon, name) in entries {
            let asked = self.confirm.as_ref().is_some_and(|c| c.0 == target);
            let text = if asked {
                say!("¿{name}?", "{name}?")
            } else {
                name.into()
            };
            let wide = b.measure(&text, 13, asked) + 42;
            let area = [right - wide, y + 2, wide, h - 4];
            let fill = match () {
                _ if asked => t.tile,
                _ if self.hot(&target) => t.soft(0.1),
                _ => 0,
            };
            b.rect(area[0], area[1], wide, h - 4, t.inner, fill);
            if asked {
                b.outline(area, t.inner, t.accent)
            }
            b.glyph(icon, [area[0] + 8, area[1], 20, h - 4], 14, t.fg);
            let part = [area[0] + 32, area[1], wide - 34, h - 4];
            b.text(&text, part, 13, t.fg, asked, false);
            self.hits.push((area, target));
            right -= wide + 4
        }
    }
    /// Mueve la selección de la grilla del lanzador.
    #[cfg(test)]
    fn move_tile(&mut self, go: crate::launcher::Step) {
        let height = self.frame().height();
        self.board.step(go, height)
    }
}
/// Pantalla y detalle de una fila.
fn where_is(row: &Row) -> String {
    let screen = row
        .monitor
        .map(|i| say!("Pantalla {i}   ·   ", "Display {i}   ·   "));
    format!("{}{}", screen.unwrap_or_default(), row.detail)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        apps::App,
        knob,
        launcher::{Group, Step},
    };
    fn view(n: usize) -> Overview {
        crate::draw::init();
        let mut v = Overview::new(std::ptr::null_mut());
        let apps: Vec<_> = (0..n)
            .map(|i| App {
                name: format!(
                    "{} aplicación {i}",
                    (b'A' + (i * 26 / n.max(1)) as u8) as char
                ),
                path: format!("veil:{i}"),
                key: format!("veil:{i}"),
                folder: "Carpeta".into(),
            })
            .collect();
        v.search.set_apps(&apps);
        v
    }
    fn screen(w: i32, h: i32) -> RECT {
        RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        }
    }
    thread_local! {
        /// Los iconos inventados no se vuelven a buscar en cada tamaño.
        static ICONS: std::cell::RefCell<Cache> = Default::default();
    }
    fn stage(v: &mut Overview, home: Home, c: &Config, [w, h]: [i32; 2], query: &str) {
        let work = screen(w, h);
        let free = RECT {
            bottom: h - 70,
            ..work
        };
        v.board.open();
        v.search.open(home, None, &[], Scope::All);
        v.layout(work, free, 1.25, Overview::wanted(home, c));
        v.search.query = query.into();
        v.fill(c, &[], true);
        let t = Theme::with(c, "", true);
        ICONS.with_borrow_mut(|icons| v.render(icons, &t, c, false));
    }
    fn check(v: &Overview, what: &str) {
        let [w, h] = v.size;
        for (i, ([x, y, wide, tall], a)) in v.hits.iter().enumerate() {
            let what = format!("{what}: {a:?} {:?}", [x, y, wide, tall]);
            assert!(
                *x >= 0 && *y >= 0 && x + wide <= w && y + tall <= h,
                "{what}"
            );
            for ([l, t, ww, hh], b) in &v.hits[..i] {
                let apart = x + wide <= *l || l + ww <= *x || y + tall <= *t || t + hh <= *y;
                assert!(apart, "{what} pisa {b:?}");
            }
        }
    }
    #[test]
    fn everything_stays_inside() {
        let mut v = view(220);
        let base = Config::factory();
        let knobs = [
            knob::Knob::LaunchColumns,
            knob::Knob::LaunchIcon,
            knob::Knob::LaunchWidth,
            knob::Knob::LaunchHeight,
        ];
        for style in ["card", "full", "list"] {
            for bits in 0..16 {
                let mut c = base.clone();
                c.launcher.style = style.into();
                for (i, k) in knobs.into_iter().enumerate() {
                    k.place(&mut c, ((bits >> i) & 1) as f32)
                }
                for size in [[1366, 768], [2560, 1400]] {
                    for query in ["", "aplicacion", "=2+2", "nada de nada", "@", "/"] {
                        stage(&mut v, Home::Launcher, &c, size, query);
                        check(&v, &format!("{style} {bits} {size:?} «{query}»"));
                        assert!(!query.is_empty() || v.hits.len() > 3);
                    }
                }
            }
        }
        for home in [Home::Windows, Home::Clips, Home::Switch] {
            for query in ["", "aplicacion", "?clima"] {
                stage(&mut v, home, &base, [1366, 768], query);
                check(&v, &format!("{home:?} «{query}»"))
            }
        }
    }
    #[test]
    fn writing_and_clearing_returns_to_the_same_tile() {
        let mut v = view(220);
        let c = Config::factory();
        stage(&mut v, Home::Launcher, &c, [1920, 1080], "");
        for _ in 0..9 {
            v.move_tile(Step::Down)
        }
        let before = (v.board.selected, v.board.goal);
        assert!(before.1 > 0);
        for ch in ['a', '\u{8}'] {
            v.search.edit(ch, &[]);
            v.fill(&c, &[], false)
        }
        assert_eq!((v.board.selected, v.board.goal), before);
        assert!(v.search.tiles());
    }
    #[test]
    fn the_strip_reaches_every_letter() {
        let mut v = view(220);
        let mut c = Config::factory();
        c.launcher.height = 400;
        stage(&mut v, Home::Launcher, &c, [1920, 1080], "");
        let f = v.frame();
        let seen: std::collections::HashSet<_> =
            (f.top..f.bottom).filter_map(|y| v.letter(y)).collect();
        assert_eq!(seen.len(), v.board.letters.len());
        assert_eq!(seen.len(), 26);
        // La vista general no tiene letras, y un clic ahí también pregunta.
        v.board.letters.clear();
        assert_eq!(v.letter(f.top + 40), None);
    }
    #[test]
    fn folder_header_and_confirm() {
        let mut v = view(20);
        let mut c = Config::factory();
        c.launcher.groups.push(Group {
            name: "Trabajo".into(),
            apps: vec!["veil:1".into(), "veil:2".into()],
        });
        stage(&mut v, Home::Launcher, &c, [1920, 1080], "");
        v.board.folder = Some(0);
        v.board.naming = Some("x".repeat(40));
        v.fill(&c, &[], false);
        let t = Theme::with(&c, "", false);
        v.render(&mut Cache::default(), &t, &c, false);
        check(&v, "carpeta");
        assert!(v.hits.iter().any(|h| h.1 == Target::Rename));
        let off = Target::Power(3);
        assert!(!v.confirmed(&off) && v.confirmed(&off) && !v.confirmed(&off));
        assert!(
            !v.confirmed(&Target::Power(1)),
            "otra acción no hereda la confirmación"
        );
    }
    #[test]
    #[ignore = "Mide el primer cuadro y el desplazamiento"]
    fn frame_times() {
        let c = Config::factory();
        for (n, style) in [
            (220, "card"),
            (1000, "card"),
            (1000, "full"),
            (1000, "list"),
        ] {
            let mut c = c.clone();
            c.launcher.style = style.into();
            let mut v = view(n);
            let t = Theme::with(&c, "", true);
            let start = Instant::now();
            stage(&mut v, Home::Launcher, &c, [1920, 1080], "");
            let first = start.elapsed();
            let height = v.frame().height();
            let mut cache = Cache::default();
            for (by, what) in [(4000, "iconos nuevos"), (-4000, "iconos leídos")] {
                v.board.roll(by, height);
                let (mut frames, start) = (0, Instant::now());
                while v.board.tick(0.016, true) {
                    v.render(&mut cache, &t, &c, false);
                    frames += 1
                }
                let each = start.elapsed().as_secs_f32() * 1000. / frames as f32;
                println!("{style} con {n}, {what}: {each:.2} ms por cuadro");
            }
            println!("{style} con {n}: primero {first:?}");
            assert!(first.as_millis() < 80);
        }
    }
}
