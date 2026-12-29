use crate::{
    draw::{Cache, Canvas},
    panel::Action,
    search::{Scope, Search, SCOPES},
    shell::WindowId,
    theme::{mix, Theme},
};
use std::{collections::HashMap, ptr::null};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::InvalidateRect},
    UI::WindowsAndMessaging::*,
};

const W: i32 = 900;
const H: i32 = 604;
type Area = [i32; 4];
#[derive(Clone, PartialEq)]
pub enum Target {
    Run(Action),
    Filter(Scope),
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

pub struct Overview {
    pub pending_focus: Option<std::time::Instant>,
    pub hwnd: HWND,
    pub search: Search,
    pub canvas: Canvas,
    pub pressed: Option<Target>,
    scale: f32,
    hits: Vec<(Area, Target)>,
    thumbs: HashMap<WindowId, Thumbnail>,
}
impl Overview {
    pub fn new(hwnd: HWND) -> Self {
        unsafe {
            let pref = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&pref as *const i32).cast(),
                4,
            );
        }
        Self {
            pending_focus: None,
            hwnd,
            search: Search::default(),
            canvas: Canvas::new(W, H),
            pressed: None,
            scale: 1.,
            hits: vec![],
            thumbs: HashMap::new(),
        }
    }
    pub fn layout(&mut self, work: RECT, dpi: f32) {
        let width = work.right - work.left;
        let height = work.bottom - work.top;
        let scale = dpi
            .min((width - 36) as f32 / W as f32)
            .min((height - 48) as f32 / H as f32)
            .max(0.25);
        let (w, h) = (
            (W as f32 * scale).round() as i32,
            (H as f32 * scale).round() as i32,
        );
        if self.canvas.w != w || self.canvas.h != h {
            self.canvas = Canvas::new(w, h)
        }
        self.scale = scale;
        self.canvas.scale(scale);
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                work.left + (width - w) / 2,
                work.top + (height - h) / 2,
                w,
                h,
                SWP_NOACTIVATE,
            );
        }
    }
    pub fn hit(&self, l: LPARAM) -> Option<Target> {
        let x = (l as i16 as f32 / self.scale) as i32;
        let y = ((l >> 16) as i16 as f32 / self.scale) as i32;
        self.hits
            .iter()
            .find(|([a, b, w, h], _)| (*a..a + w).contains(&x) && (*b..b + h).contains(&y))
            .map(|v| v.1.clone())
    }
    pub fn close(&mut self) {
        self.pending_focus = None;
        self.thumbs.clear();
        self.pressed = None;
        self.hits.clear();
        self.search.rows.clear();
        self.search.query.clear();
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }
    pub fn live_count(&self) -> usize {
        self.thumbs.len()
    }
    pub fn render(&mut self, cache: &mut Cache, t: &Theme, live: bool) {
        let s = &self.search;
        let b = &self.canvas;
        self.hits.clear();
        b.clear();
        b.rect(0, 0, W, H, 0, t.bg);
        let soft = mix(t.bg, t.accent, 0.075);
        b.text("VEIL", [26, 16, 78, 36], 19, t.accent, true, false);
        b.text("Vista general", [105, 16, 235, 36], 16, t.fg, false, false);
        if self.pending_focus.is_some() {
            b.text(
                "Hacé clic en la búsqueda antes de escribir",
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
        b.rect(839, 16, 34, 34, 17, t.tile);
        b.text("×", [839, 14, 34, 34], 21, t.fg, false, true);
        self.hits
            .push(([839, 16, 34, 34], Target::Run(Action::Close)));
        b.rect(26, 64, 848, 58, 22, t.tile);
        b.rect(48, 81, 19, 19, 10, t.accent);
        b.rect(51, 84, 13, 13, 7, t.tile);
        for i in 0..7 {
            b.rect(62 + i, 96 + i, 3, 3, 1, t.accent)
        }
        let placeholder = match s.scope {
            Scope::All => "Buscar ventanas, aplicaciones o acciones…",
            Scope::Apps => "Buscar una aplicación…",
            Scope::Windows => "Buscar por ventana o título…",
            Scope::Commands => "Buscar una acción…",
        };
        let text = if s.query.is_empty() {
            placeholder
        } else {
            &s.query
        };
        b.text(
            text,
            [86, 64, 763, 58],
            20,
            if s.query.is_empty() { t.muted } else { t.fg },
            false,
            false,
        );
        let mut left = 26;
        for ((scope, label), width) in SCOPES.into_iter().zip([78, 112, 136, 105]) {
            let area = [left, 136, width, 34];
            let on = scope == s.scope;
            b.rect(left, 136, width, 34, 17, if on { t.accent } else { soft });
            b.text(label, area, 14, if on { t.bg } else { t.fg }, on, true);
            self.hits.push((area, Target::Filter(scope)));
            left += width + 8;
        }
        if s.grid() && s.rows.len() > 6 {
            b.text(
                &format!(
                    "Página {} de {}",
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
        let rows = s.rows.iter().enumerate().skip(s.offset).take(6);
        self.thumbs.retain(|id, _| {
            live && s.grid()
                && rows
                    .clone()
                    .any(|(_, r)| r.action == Action::Focus(*id) && !r.minimized)
        });
        for (i, row) in rows {
            let n = (i - s.offset) as i32;
            let selected = s.selected == Some(i);
            let area = if s.grid() {
                [26 + n % 3 * 286, 186 + n / 3 * 182, 276, 172]
            } else {
                [26, 183 + n * 61, 848, 56]
            };
            self.hits.push((area, Target::Run(row.action.clone())));
            let [x, y, w, h] = area;
            if selected {
                b.rect(x, y, w, h, 17, t.accent)
            }
            b.rect(
                x + 2,
                y + 2,
                w - 4,
                h - 4,
                15,
                if selected { t.tile } else { soft },
            );
            if s.grid() {
                let mut preview = false;
                if live && !row.minimized {
                    if let Action::Focus(id) = row.action {
                        if let std::collections::hash_map::Entry::Vacant(v) = self.thumbs.entry(id)
                        {
                            if let Some(thumb) = Thumbnail::new(self.hwnd, id) {
                                v.insert(thumb);
                            }
                        }
                        preview = self.thumbs.get(&id).is_some_and(|thumb| {
                            thumb.place([x + 10, y + 10, w - 20, 102], self.scale)
                        });
                        if !preview {
                            self.thumbs.remove(&id);
                        }
                    }
                }
                b.rect(x + 9, y + 9, w - 18, 104, 10, t.bg);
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
                    "Minimizada"
                } else if Some(row.action.clone()) == s.origin.map(Action::Focus) {
                    "Actual"
                } else {
                    ""
                };
                let space = if marker.is_empty() { 0 } else { 86 };
                let monitor = row
                    .monitor
                    .map_or_else(String::new, |i| format!("P{i}   ·   "));
                b.text(
                    &format!("{monitor}{}", row.detail),
                    [x + inset, y + 140, w - inset - 10 - space, 22],
                    12,
                    t.muted,
                    false,
                    false,
                );
                if !marker.is_empty() {
                    b.text(
                        marker,
                        [x + w - 97, y + 140, 88, 22],
                        12,
                        t.accent,
                        true,
                        true,
                    );
                }
            } else {
                if row.icon.is_empty() {
                    b.text("→", [x + 9, y, 46, h], 24, t.accent, true, true)
                } else {
                    b.icon(cache, &row.icon, &row.title, x + 15, y + 11, 34)
                }
                b.text(
                    &row.title,
                    [x + 60, y + 4, w - 205, 26],
                    15,
                    t.fg,
                    true,
                    false,
                );
                b.text(
                    &row.detail,
                    [x + 60, y + 28, w - 205, 23],
                    13,
                    t.muted,
                    false,
                    false,
                );
                b.text(
                    row.verb(),
                    [x + w - 132, y, 120, h],
                    14,
                    t.accent,
                    true,
                    true,
                );
            }
        }
        if s.rows.is_empty() {
            b.text(
                if s.grid() {
                    "No hay ventanas visibles"
                } else {
                    "Sin resultados"
                },
                [20, 305, W - 40, 38],
                22,
                t.fg,
                true,
                true,
            );
            b.text(
                "Probá otro término o cambiá de categoría con Tab.",
                [20, 348, W - 40, 32],
                15,
                t.muted,
                false,
                true,
            );
        }
        b.rect(26, 555, 848, 1, 0, t.edge);
        b.text(
            if s.lost {
                "La selección ya no está disponible. Elegí otra con las flechas."
            } else {
                "Tab   Categoría       ↑ ↓   Elegir       Enter   Confirmar       Esc   Volver"
            },
            [26, 560, 848, 35],
            14,
            if s.lost { t.accent } else { t.muted },
            false,
            true,
        );
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
}
