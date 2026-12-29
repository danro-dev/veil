//! Solo activar el destino al pasar. Nunca aceptar una transferencia de datos.
use crate::{shell, Hit, Ui, WindowId};
use std::{cell::Cell, rc::Rc, time::Instant};
use windows::{
    core::{implement, Ref, Result},
    Win32::{
        Foundation::{HWND, POINTL},
        System::{Com::IDataObject, Ole::*, SystemServices::MODIFIERKEYS_FLAGS},
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

#[implement(IDropTarget)]
struct Hover(Rc<Cell<bool>>);
impl IDropTarget_Impl for Hover_Impl {
    fn DragEnter(
        &self,
        _: Ref<IDataObject>,
        key: MODIFIERKEYS_FLAGS,
        p: &POINTL,
        e: *mut DROPEFFECT,
    ) -> Result<()> {
        self.0.set(true);
        self.DragOver(key, p, e)
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        if !e.is_null() {
            unsafe { *e = DROPEFFECT_NONE }
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.0.set(false);
        Ok(())
    }
    fn Drop(
        &self,
        _: Ref<IDataObject>,
        key: MODIFIERKEYS_FLAGS,
        p: &POINTL,
        e: *mut DROPEFFECT,
    ) -> Result<()> {
        self.0.set(false);
        self.DragOver(key, p, e)
    }
}
pub struct Registration(HWND);
impl Drop for Registration {
    fn drop(&mut self) {
        unsafe {
            let _ = RevokeDragDrop(self.0);
            OleUninitialize();
        }
    }
}
#[derive(Default)]
pub struct Drag {
    over: Rc<Cell<bool>>,
    target: Option<(WindowId, Instant)>,
    activated: Option<WindowId>,
}
impl Drag {
    pub fn register(&self, dock: windows_sys::Win32::Foundation::HWND) -> Result<Registration> {
        let target: IDropTarget = Hover(self.over.clone()).into();
        unsafe {
            OleInitialize(None)?;
            if let Err(e) = RegisterDragDrop(HWND(dock), &target) {
                OleUninitialize();
                return Err(e);
            }
        }
        Ok(Registration(HWND(dock)))
    }
}
impl Ui {
    pub fn drag_tick(&mut self) {
        if !self.drag.over.get() {
            if self.drag.target.take().is_some() {
                unsafe {
                    KillTimer(self.dock, 4);
                }
            }
            self.drag.activated = None;
            return;
        }
        self.peek.hide();
        let Hit::App(index) = self.pointer().0 else {
            self.drag.target = None;
            unsafe {
                KillTimer(self.dock, 4);
            }
            return;
        };
        let Some(w) = self.apps.get(index).and_then(|a| a.windows.first()) else {
            self.drag.target = None;
            unsafe {
                KillTimer(self.dock, 4);
            }
            return;
        };
        if self.drag.target.is_none_or(|(id, _)| id != w.id) {
            self.drag.target = Some((w.id, Instant::now()));
            unsafe {
                SetTimer(self.dock, 4, 100, None);
            }
        } else if self.drag.activated != Some(w.id)
            && self
                .drag
                .target
                .is_some_and(|(_, t)| t.elapsed().as_millis() >= 520)
        {
            self.drag.activated = Some(w.id);
            shell::focus(w.id, false)
        }
    }
}
#[test]
fn registration() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            crate::wide("STATIC").as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    assert!(!hwnd.is_null());
    let d = Drag::default();
    drop(d.register(hwnd).unwrap());
    drop(d.register(hwnd).unwrap());
    unsafe {
        DestroyWindow(hwnd);
    }
}
