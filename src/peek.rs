//! Vista de grupo sin activar ni cambiar la ventana en primer plano.
use crate::{
    cursor,
    draw::Canvas,
    glass::{self, Shape},
    overview::Thumbnail,
    shell::{Entry, WindowId},
    visible, Hit, Ui,
};
use std::time::Instant;
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

const WIDTH: i32 = 240;
const HEIGHT: i32 = 194;

fn page_size(room: i32, windows: usize) -> usize {
    windows.min((room / WIDTH).clamp(1, 4) as usize)
}

#[test]
fn frame_follows_the_actual_group() {
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        for windows in 1..=6 {
            let room = (1920. / scale) as i32;
            let count = page_size(room, windows);
            assert_eq!(count, windows.min(4));
            assert_eq!(
                (WIDTH * count as i32) as f32 * scale,
                240. * windows.min(4) as f32 * scale
            );
        }
    }
    assert_eq!(page_size(719, 4), 2);
}

pub struct Peek {
    pub hwnd: HWND,
    pub canvas: Canvas,
    candidate: Option<(WindowId, Instant)>,
    outside: Option<Instant>,
    group: Option<Entry>,
    thumbs: Vec<Thumbnail>,
    offset: usize,
    count: usize,
    scale: f32,
    position: POINT,
    pressed: Option<(WindowId, bool)>,
}
impl Peek {
    pub fn new() -> Self {
        Self {
            hwnd: crate::window(tr!("VEIL · Grupo"), false, true),
            canvas: Canvas::new(1, 1),
            candidate: None,
            outside: None,
            group: None,
            thumbs: vec![],
            offset: 0,
            count: 0,
            scale: 1.,
            position: POINT::default(),
            pressed: None,
        }
    }
    pub fn shown(&self) -> bool {
        self.group.is_some()
    }
    fn hit(&self) -> Option<(WindowId, bool)> {
        let p = cursor();
        let (x, y) = (p.x - self.position.x, p.y - self.position.y);
        if !(0..self.canvas.w).contains(&x) || !(0..self.canvas.h).contains(&y) {
            return None;
        }
        let logical = |v: i32| (v as f32 / self.scale) as i32;
        let (x, y) = (logical(x), logical(y));
        let id = self
            .group
            .as_ref()?
            .windows
            .get(self.offset + (x / WIDTH) as usize)?
            .id;
        Some((id, x % WIDTH >= 202 && y < 36))
    }
    fn resize(&mut self, room: i32, windows: usize, scale: f32) {
        let px = |v: i32| (v as f32 * scale).round() as i32;
        self.count = page_size(room, windows);
        self.scale = scale;
        self.canvas = Canvas::new(px(WIDTH * self.count as i32), px(HEIGHT));
        self.canvas.scale(scale);
    }
    pub fn hide(&mut self) {
        visible(self.hwnd, false);
        self.thumbs.clear();
        self.group = None;
        self.candidate = None;
        self.outside = None;
        self.offset = 0;
        self.pressed = None;
        unsafe {
            KillTimer(self.hwnd, 3);
        }
    }
}
impl Ui {
    pub fn queue_peek(&mut self) {
        if self.opened() || self.pressed.is_some() {
            return;
        }
        let Hit::App(i) = self.pointer().0 else {
            if !self.peek.shown() {
                self.peek.hide()
            }
            return;
        };
        let Some(a) = self.apps.get(i).filter(|a| !a.windows.is_empty()) else {
            self.peek.hide();
            return;
        };
        let target = a.windows[0].id;
        if self
            .peek
            .candidate
            .as_ref()
            .is_some_and(|(k, _)| *k == target)
        {
            return;
        }
        self.peek.hide();
        self.peek.candidate = Some((target, Instant::now()));
        unsafe {
            SetTimer(self.peek.hwnd, 3, 80, None);
        }
    }
    fn update_peek(&mut self) {
        let Some((target, start)) = self.peek.candidate else {
            return;
        };
        let p = cursor();
        let above = self.peek.shown() && self.peek.hit().is_some();
        let over = matches!(self.pointer().0,Hit::App(i) if self.apps.get(i).is_some_and(|a|a.windows.iter().any(|w|w.id==target)))
            && unsafe { WindowFromPoint(p) } == self.dock;
        if self.opened() || self.dodge.hidden() || self.pressed.is_some() {
            self.peek.hide();
            return;
        }
        if !over && !above {
            if !self.peek.shown()
                || self
                    .peek
                    .outside
                    .get_or_insert_with(Instant::now)
                    .elapsed()
                    .as_millis()
                    > 320
            {
                self.peek.hide()
            }
            return;
        }
        self.peek.outside = None;
        if start.elapsed().as_millis() < 460 {
            return;
        }
        let Some(app) = self
            .apps
            .iter()
            .find(|a| a.windows.iter().any(|w| w.id == target))
        else {
            self.peek.hide();
            return;
        };
        if self.peek.group.as_ref() == Some(app) {
            return;
        }
        if self.peek.shown() {
            self.peek.hide();
            return;
        }
        self.peek.group = Some(app.clone());
        let edge = self.l.edge;
        let dock = if edge.tall() { self.l.width } else { 0 };
        let room = ((self.work.right - self.work.left - dock) as f32 / self.scale) as i32;
        self.peek.resize(room, app.windows.len(), self.scale);
        let (w, h) = (self.peek.canvas.w, self.peek.canvas.h);
        let [_, _, long, deep] = edge.flat([0, 0, w, h], 0);
        let [at, ..] = edge.flat([p.x, p.y, 1, 1], 0);
        let work = edge.flat_rect(self.work);
        let along = (at - long / 2).clamp(work.left, (work.right - long).max(work.left));
        let across = (self.peek_line() - deep).max(work.top);
        let [x, y, ..] = edge.out([along, across, long, deep], 0);
        self.peek.position = POINT { x, y };
        self.paint_peek(true);
    }
    /// Hasta dónde llega la vista de grupo a través: deja ver el icono ampliado.
    fn peek_line(&self) -> i32 {
        let px = |v: f32| (v * self.scale).round() as i32;
        let (l, o) = (&self.l, self.dock_origin);
        let [_, dock, ..] = l.edge.flat([o.x, o.y, l.width, l.height], 0);
        // El lienzo del dock ya incluye el espacio del nombre y del icono ampliado.
        dock - px(6.)
    }
    pub fn preview_group(&mut self) {
        let Some(mut app) = self
            .apps
            .iter()
            .max_by_key(|a| a.windows.len())
            .filter(|a| !a.windows.is_empty())
            .cloned()
        else {
            return;
        };
        for (i, w) in app.windows.iter_mut().enumerate() {
            w.title = say!("Ventana {}", "Window {}", i + 1)
        }
        let room = ((self.work.right - self.work.left) as f32 / self.scale) as i32;
        self.peek.resize(room, 1, self.scale);
        let mut single = app.clone();
        single.windows.truncate(1);
        single.windows[0].minimized = true;
        self.peek.group = Some(single);
        self.paint_peek(false);
        self.peek.canvas.save("group-single.preview.png");
        self.peek.resize(room, app.windows.len(), self.scale);
        self.peek.group = Some(app);
        self.paint_peek(false);
        self.peek.canvas.save("group.preview.png");
        assert_eq!(unsafe { IsWindowVisible(self.peek.hwnd) }, 0);
        println!(
            "Grupo: {} ventanas en la página, {} miniaturas DWM",
            self.peek.count,
            self.peek.thumbs.len()
        );
        self.peek.hide();
        assert!(self.peek.thumbs.is_empty());
    }
    fn paint_peek(&mut self, show: bool) {
        let peek = &mut self.peek;
        let Some(app) = &peek.group else { return };
        peek.thumbs.clear();
        let b = &peek.canvas;
        b.clear();
        let whole = [0, 0, WIDTH * peek.count as i32, HEIGHT];
        let radius = self.t.menu;
        b.rect(0, 0, whole[2], whole[3], radius, self.t.panel);
        b.frame(whole, radius, &self.t, 1.);
        for (i, w) in app
            .windows
            .iter()
            .skip(peek.offset)
            .take(peek.count)
            .enumerate()
        {
            let x = i as i32 * WIDTH;
            b.text(&w.title, [x + 12, 0, 184, 36], 13, self.t.fg, true, false);
            b.glyph("\u{e711}", [x + 202, 0, 38, 36], 11, self.t.accent);
            b.rect(x + 8, 37, 224, 122, (radius - 8).clamp(4, 10), self.t.tile);
            let thumb = if self.c.live_previews && !w.minimized {
                Thumbnail::new(peek.hwnd, w.id)
                    .filter(|t| t.place([x + 12, 40, 216, 116], peek.scale))
            } else {
                None
            };
            if let Some(t) = thumb {
                peek.thumbs.push(t)
            } else {
                b.icon(&mut self.cache, &app.path, &app.name, x + 96, 74, 48)
            }
            let label = if w.minimized {
                tr!("Minimizada")
            } else {
                &app.name
            };
            b.text(
                &format!(
                    "{} / {}   ·   {label}",
                    peek.offset + i + 1,
                    app.windows.len()
                ),
                [x + 6, 159, 228, 35],
                13,
                self.t.muted,
                false,
                true,
            );
        }
        let (x, y) = (peek.position.x, peek.position.y);
        let r = Shape::Round((radius as f32 * peek.scale).round() as i32);
        glass::place(peek.hwnd, [x, y, b.w, b.h], [0, 0, b.w, b.h], r, 255);
        b.present(peek.hwnd, x, y, 255);
        if show {
            visible(peek.hwnd, true)
        }
    }
    pub fn peek_input(&mut self, msg: &MSG) -> bool {
        match msg.message {
            WM_TIMER => self.update_peek(),
            WM_LBUTTONDOWN => self.peek.pressed = self.peek.hit(),
            WM_LBUTTONUP => {
                if let Some((id, close)) = self
                    .peek
                    .pressed
                    .take()
                    .filter(|v| Some(*v) == self.peek.hit())
                {
                    self.peek.hide();
                    if close {
                        crate::shell::control(id, 8)
                    } else {
                        crate::shell::focus(id, false)
                    }
                }
            }
            WM_MOUSEWHEEL => {
                if let Some(a) = &self.peek.group {
                    let count = self.peek.count;
                    let last = (a.windows.len() - 1) / count * count;
                    self.peek.offset = if (msg.wParam >> 16) as i16 > 0 {
                        self.peek.offset.saturating_sub(count)
                    } else {
                        (self.peek.offset + count).min(last)
                    };
                    self.peek.pressed = None;
                    self.paint_peek(true)
                }
            }
            _ => return false,
        }
        true
    }
}
