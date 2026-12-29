//! Registro opcional del área de VEIL. No cambia el estado de Explorer.
use crate::{wide, Display};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
pub const CHANGED: u32 = WM_APP + 12;
pub const HEIGHT: i32 = 36;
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
}
impl Reservation {
    pub fn new(hwnd: HWND, d: Display) -> Option<Self> {
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: CHANGED,
            uEdge: ABE_TOP,
            ..Default::default()
        };
        if unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
            return None;
        }
        let mut slot = Self { data, screen: d.id };
        slot.place(d);
        Some(slot)
    }
    pub fn top(&self) -> i32 {
        self.data.rc.top
    }
    fn place(&mut self, d: Display) {
        let mut proposal = self.data;
        proposal.rc = d.bounds;
        proposal.rc.bottom = proposal.rc.top + HEIGHT;
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut proposal);
            proposal.rc.bottom = proposal.rc.top + HEIGHT;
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
    enabled: bool,
    (changed, reset): (bool, bool),
) {
    if !enabled || reset || slot.as_ref().is_some_and(|s| s.screen != d.id) {
        *slot = None
    }
    if enabled {
        if let Some(s) = slot {
            if changed {
                s.place(d)
            }
        } else {
            *slot = Reservation::new(hwnd, d)
        }
    }
}
pub struct Extra {
    pub targets: crate::bar::Targets,
    pub hwnd: HWND,
    pub canvas: crate::Canvas,
    pub display: Display,
    pub slot: Option<Reservation>,
}
impl Drop for Extra {
    fn drop(&mut self) {
        self.slot = None;
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
