//! Registro opcional del área de VEIL. No cambia el estado de Explorer.
use crate::{dock::Edge, wide, Display};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
pub const CHANGED: u32 = WM_APP + 12;
thread_local! {
    static DIRTY: Cell<bool>=const{Cell::new(false)};
    static RESTART: u32=unsafe{RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())};
    static RESET: Cell<bool>=const{Cell::new(false)};
}
pub fn notify(msg: u32, w: usize) {
    if msg == CHANGED && w == ABN_POSCHANGED as usize {
        DIRTY.set(true)
    }
    if msg >= 0xc000 && RESTART.with(|m| msg == *m) {
        RESET.set(true)
    }
}
pub fn changed() -> (bool, bool) {
    (DIRTY.replace(false), RESET.replace(false))
}
pub struct Reservation {
    data: APPBARDATA,
    screen: isize,
    edge: Edge,
    depth: i32,
}
/// Franja de `depth` píxeles pegada a un borde.
fn band(mut r: RECT, edge: Edge, depth: i32) -> RECT {
    match edge {
        Edge::Top => r.bottom = r.top + depth,
        Edge::Bottom => r.top = r.bottom - depth,
        Edge::Left => r.right = r.left + depth,
        Edge::Right => r.left = r.right - depth,
    }
    r
}
impl Reservation {
    pub fn new(hwnd: HWND, d: Display, edge: Edge, depth: i32) -> Option<Self> {
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: CHANGED,
            uEdge: match edge {
                Edge::Top => ABE_TOP,
                Edge::Bottom => ABE_BOTTOM,
                Edge::Left => ABE_LEFT,
                Edge::Right => ABE_RIGHT,
            },
            ..Default::default()
        };
        if crate::paths::tame() || unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
            return None;
        }
        let mut slot = Self {
            data,
            screen: d.id,
            edge,
            depth,
        };
        slot.place(d);
        Some(slot)
    }
    pub fn top(&self) -> i32 {
        self.data.rc.top
    }
    /// Explorer ya apartó las ventanas maximizadas de esta reserva.
    pub fn settled(&self, work: RECT) -> bool {
        let r = self.data.rc;
        match self.edge {
            Edge::Top => r.bottom <= work.top,
            Edge::Bottom => r.top >= work.bottom,
            Edge::Left => r.right <= work.left,
            Edge::Right => r.left >= work.right,
        }
    }
    /// El área útil con el lado de esta reserva llevado hasta donde empieza.
    pub fn reach(&self, mut work: RECT) -> RECT {
        let r = self.data.rc;
        match self.edge {
            Edge::Top => work.top = r.top,
            Edge::Bottom => work.bottom = r.bottom,
            Edge::Left => work.left = r.left,
            Edge::Right => work.right = r.right,
        }
        work
    }
    fn place(&mut self, d: Display) {
        let mut proposal = self.data;
        proposal.rc = band(d.bounds, self.edge, self.depth);
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut proposal);
            proposal.rc = band(proposal.rc, self.edge, self.depth);
            let old = self.data.rc;
            let r = proposal.rc;
            if (r.left, r.top, r.right, r.bottom) != (old.left, old.top, old.right, old.bottom) {
                SHAppBarMessage(ABM_SETPOS, &mut proposal);
                self.data = proposal;
            }
        }
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut self.data);
        }
    }
}
pub fn update(
    slot: &mut Option<Reservation>,
    hwnd: HWND,
    d: Display,
    place: Option<(Edge, i32)>,
    (changed, reset): (bool, bool),
) {
    let other = |s: &Reservation| s.screen != d.id || place.is_some_and(|(e, _)| e != s.edge);
    if place.is_none() || reset || slot.as_ref().is_some_and(other) {
        *slot = None
    }
    if let Some((edge, depth)) = place {
        if let Some(s) = slot {
            if changed || s.depth != depth {
                s.depth = depth;
                s.place(d)
            }
        } else {
            *slot = Reservation::new(hwnd, d, edge, depth)
        }
    }
}
#[test]
fn bands_touch_their_edge() {
    let screen = RECT {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1080,
    };
    for (edge, rc) in [
        (Edge::Top, [-1920, 0, 0, 60]),
        (Edge::Bottom, [-1920, 1020, 0, 1080]),
        (Edge::Left, [-1920, 0, -1860, 1080]),
        (Edge::Right, [-60, 0, 0, 1080]),
    ] {
        let r = band(screen, edge, 60);
        assert_eq!([r.left, r.top, r.right, r.bottom], rc);
        // Lo que Windows deja libre al apartarla, y de vuelta hasta el borde.
        let mut work = screen;
        match edge {
            Edge::Top => work.top = r.bottom,
            Edge::Bottom => work.bottom = r.top,
            Edge::Left => work.left = r.right,
            Edge::Right => work.right = r.left,
        }
        let slot = std::mem::ManuallyDrop::new(Reservation {
            data: APPBARDATA {
                rc: r,
                ..Default::default()
            },
            screen: 0,
            edge,
            depth: 60,
        });
        assert!(slot.settled(work) && !slot.settled(screen));
        let back = slot.reach(work);
        assert!((back.left, back.top) == (screen.left, screen.top));
        assert!((back.right, back.bottom) == (screen.right, screen.bottom));
    }
}
pub struct Extra {
    pub targets: crate::bar::Targets,
    pub hwnd: HWND,
    /// Curva que cuelga de la franja, en una ventana que deja pasar los clics.
    pub fold: HWND,
    pub canvas: crate::Canvas,
    pub display: Display,
    /// Identificador estable del monitor, para sus módulos propios.
    pub key: String,
    pub slot: Option<Reservation>,
}
impl Drop for Extra {
    fn drop(&mut self) {
        self.slot = None;
        unsafe {
            crate::glass::forget(self.hwnd);
            DestroyWindow(self.hwnd);
            DestroyWindow(self.fold);
        }
    }
}
