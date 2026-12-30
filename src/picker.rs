//! Cuentagotas. La lupa la dibuja Windows; VEIL lee un solo píxel, el que se elige.
use crate::{
    cursor, displays, motion, overlay, paths, recovery, visible, wide, window, Canvas, Theme, Ui,
};
use std::{
    sync::atomic::{AtomicIsize, Ordering},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::{Dwm::DwmFlush, Gdi::*},
    UI::{Input::KeyboardAndMouse::*, Magnification::*, WindowsAndMessaging::*},
};

pub const TICK: usize = 26;
/// Píxeles que muestra la lupa por lado. Impar: el elegido queda justo en el medio.
const CELLS: i32 = 21;
const ZOOM: i32 = 8;

/// La tapa, para que lleve el puntero en cruz.
static COVER: AtomicIsize = AtomicIsize::new(0);
pub fn covers(h: HWND) -> bool {
    !h.is_null() && COVER.load(Ordering::Relaxed) == h as isize
}
pub struct Dropper {
    /// Cubre las pantallas sin verse, para que el clic no llegue a lo que haya debajo.
    pub cover: HWND,
    lens: HWND,
    glass: HWND,
    /// Borde y mira, por encima de la lupa.
    ring: HWND,
    canvas: Canvas,
    side: i32,
    since: Instant,
}
/// Lugar de la lupa: cerca del puntero y siempre dentro de la pantalla.
fn beside(p: POINT, r: &RECT, side: i32) -> [i32; 2] {
    let gap = side / 6;
    let one = |p: i32, low: i32, high: i32| {
        if p + gap + side <= high {
            p + gap
        } else {
            (p - gap - side).max(low)
        }
    };
    [one(p.x, r.left, r.right), one(p.y, r.top, r.bottom)]
}
/// `COLORREF` de Windows a `0xffrrggbb`.
fn color(c: u32) -> u32 {
    0xff00_0000 | (c & 0xff) << 16 | c & 0xff00 | (c >> 16 & 0xff)
}
pub fn hex(c: u32) -> String {
    format!("#{:06x}", c & 0xff_ffff)
}
fn pixel(p: POINT) -> Option<u32> {
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let c = GetPixel(dc, p.x, p.y);
        ReleaseDC(std::ptr::null_mut(), dc);
        (c != CLR_INVALID).then(|| color(c))
    }
}
impl Dropper {
    fn open(t: &Theme, scale: f32) -> Option<Self> {
        unsafe {
            if MagInitialize() == 0 {
                return None;
            }
            let zoom = (ZOOM as f32 * scale).round() as i32;
            let side = CELLS * zoom;
            let cover = window(tr!("VEIL · Cuentagotas"), true, true);
            SetLayeredWindowAttributes(cover, 0, 1, LWA_ALPHA);
            let [x, y, w, h] = [
                SM_XVIRTUALSCREEN,
                SM_YVIRTUALSCREEN,
                SM_CXVIRTUALSCREEN,
                SM_CYVIRTUALSCREEN,
            ]
            .map(|v| GetSystemMetrics(v));
            SetWindowPos(cover, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
            let lens = window(tr!("VEIL · Lupa"), false, true);
            SetLayeredWindowAttributes(lens, 0, 255, LWA_ALPHA);
            SetWindowPos(lens, HWND_TOPMOST, 0, 0, side, side, SWP_NOACTIVATE);
            SetWindowRgn(lens, CreateEllipticRgn(0, 0, side + 1, side + 1), 0);
            let glass = CreateWindowExW(
                0,
                wide("Magnifier").as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                side,
                side,
                lens,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            let ring = overlay(tr!("VEIL · Mira"));
            let mut m = MAGTRANSFORM::default();
            (m.v[0], m.v[4], m.v[8]) = (zoom as f32, zoom as f32, 1.);
            MagSetWindowTransform(glass, &mut m);
            let mut own = [cover, lens, ring];
            MagSetWindowFilterList(glass, MW_FILTERMODE_EXCLUDE, 3, own.as_mut_ptr());
            let canvas = Canvas::new(side, side);
            canvas.clear();
            canvas.stroke([1, 1, side - 2, side - 2], side / 2, 2. * scale, t.fg);
            // Dos marcos, claro y oscuro: alguno se ve sobre cualquier color.
            let at = side / 2 - zoom / 2;
            canvas.stroke([at - 2, at - 2, zoom + 4, zoom + 4], 1, 1., 0xff00_0000);
            canvas.stroke([at - 1, at - 1, zoom + 2, zoom + 2], 1, 1., 0xffff_ffff);
            let out = Self {
                cover,
                lens,
                glass,
                ring,
                canvas,
                side,
                since: Instant::now(),
            };
            COVER.store(cover as isize, Ordering::Relaxed);
            (!glass.is_null()).then_some(out)
        }
    }
    fn follow(&self, p: POINT) {
        let screens = displays();
        let here = screens.iter().find(|d| {
            let r = d.bounds;
            (r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y)
        });
        let bounds = here.unwrap_or(&screens[0]).bounds;
        let [x, y] = beside(p, &bounds, self.side);
        let half = CELLS / 2;
        let from = RECT {
            left: p.x - half,
            top: p.y - half,
            right: p.x + half + 1,
            bottom: p.y + half + 1,
        };
        unsafe {
            MagSetWindowSource(self.glass, from);
            let keep = SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER;
            SetWindowPos(self.lens, std::ptr::null_mut(), x, y, 0, 0, keep);
            InvalidateRect(self.glass, std::ptr::null(), 0);
        }
        self.canvas.present(self.ring, x, y, 255)
    }
    fn hide(&self) {
        for h in [self.ring, self.lens, self.cover] {
            visible(h, false)
        }
    }
}
impl Drop for Dropper {
    fn drop(&mut self) {
        COVER.store(0, Ordering::Relaxed);
        unsafe {
            for h in [self.ring, self.lens, self.cover] {
                DestroyWindow(h);
            }
            MagUninitialize();
        }
    }
}
impl Ui {
    pub fn start_dropper(&mut self) {
        if self.dropper.is_some() {
            return;
        }
        self.dismiss(false);
        self.menu.hide(false);
        let at = crate::monitor_at(cursor());
        let scale = displays()
            .iter()
            .find(|d| d.id == at)
            .map_or(1., |d| d.scale);
        let Some(d) = Dropper::open(&self.t, scale) else {
            return self.tell("\u{ef3c}", tr!("Windows no pudo abrir la lupa"), None);
        };
        d.follow(cursor());
        for h in [d.cover, d.lens, d.ring] {
            visible(h, true)
        }
        unsafe {
            SetForegroundWindow(d.cover);
            SetFocus(d.cover);
            let every = if motion::allowed(&self.c) { 16 } else { 33 };
            SetTimer(self.dock, TICK, every, None);
        }
        self.dropper = Some(d);
        self.tell("\u{ef3c}", tr!("Clic copia el color · Esc cancela"), None)
    }
    pub fn stop_dropper(&mut self) {
        unsafe {
            KillTimer(self.dock, TICK);
        }
        self.dropper = None
    }
    pub fn dropper_tick(&mut self) {
        let Some(d) = &self.dropper else { return };
        // Otra ventana al frente: ya no se está eligiendo nada.
        if crate::active() != d.cover as isize && d.since.elapsed().as_millis() > 500 {
            return self.stop_dropper();
        }
        d.follow(cursor())
    }
    /// Lee el píxel elegido, sin la tapa ni la lupa delante.
    pub fn dropper_pick(&mut self, p: POINT) -> Option<u32> {
        let d = self.dropper.as_ref()?;
        d.hide();
        unsafe {
            DwmFlush();
            DwmFlush();
        }
        let c = pixel(p);
        self.stop_dropper();
        let Some(c) = c else {
            self.tell("\u{ef3c}", tr!("Ese color no se puede leer"), None);
            return None;
        };
        let text = hex(c);
        // Una prueba no toca el portapapeles.
        let copied = paths::isolated() || recovery::copy(self.dock, &text);
        let text = if copied {
            say!("{text} copiado", "{text} copied")
        } else {
            text
        };
        self.tell("\u{ef3c}", &text, Some(c));
        Some(c)
    }
    pub fn dropper_input(&mut self, msg: &MSG) -> bool {
        match msg.message {
            WM_LBUTTONUP => {
                self.dropper_pick(cursor());
            }
            // Cerrar una ventana de VEIL llega así.
            m if m == WM_RBUTTONUP || m == WM_APP + 1 => self.stop_dropper(),
            WM_KEYDOWN => {
                let by = match msg.wParam as u16 {
                    VK_ESCAPE => {
                        self.stop_dropper();
                        return true;
                    }
                    VK_RETURN | VK_SPACE => {
                        self.dropper_pick(cursor());
                        return true;
                    }
                    VK_LEFT => (-1, 0),
                    VK_RIGHT => (1, 0),
                    VK_UP => (0, -1),
                    VK_DOWN => (0, 1),
                    _ => return true,
                };
                // Las flechas afinan de a un píxel.
                let p = cursor();
                unsafe {
                    SetCursorPos(p.x + by.0, p.y + by.1);
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN => {}
            _ => return false,
        }
        true
    }
}
#[test]
fn lens_stays_on_screen() {
    let r = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    for (x, y) in [(0, 0), (1919, 0), (0, 1079), (1919, 1079), (960, 540)] {
        let [l, t] = beside(POINT { x, y }, &r, 168);
        assert!(l >= 0 && t >= 0 && l + 168 <= 1920 && t + 168 <= 1080);
        // Nunca encima del píxel que se elige.
        assert!(!((l..l + 168).contains(&x) && (t..t + 168).contains(&y)))
    }
}
#[test]
fn colors_in_words() {
    assert_eq!(hex(color(0x00_30_80_ff)), "#ff8030");
    assert_eq!(hex(color(0)), "#000000")
}
