//! Archivos que entran y salen de la isla arrastrándolos. Solo se miran las rutas: nada se copia,
//! se mueve ni se abre.
use crate::shell;
use std::{cell::RefCell, rc::Rc};
use windows::{
    core::{implement, Ref, Result},
    Win32::{
        Foundation::{HWND, POINTL},
        System::{
            Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
            Ole::*,
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::Shell::{BHID_DataObject, DragQueryFileW, SHDoDragDrop, HDROP},
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// Entró, salió o soltó algo: hay que mirar la bandeja de entrada.
pub const NEWS: u32 = WM_APP + 41;
/// Archivos de una vez, y lo más largo que puede ser una ruta.
const MOST: u32 = 40;
const LONG: u32 = 32_768;

/// Lo que dejó el arrastre para la ventana.
#[derive(Default)]
pub struct Inbox {
    /// Hay archivos encima.
    pub over: bool,
    pub files: Vec<String>,
    /// Lo que se arrastra salió de acá: soltarlo de vuelta no hace nada.
    pub own: bool,
}
pub type Shared = Rc<RefCell<Inbox>>;

#[implement(IDropTarget)]
struct Door {
    inbox: Shared,
    dock: isize,
}
impl Door {
    fn over(&self, on: bool, files: Vec<String>) {
        {
            let mut b = self.inbox.borrow_mut();
            b.over = on;
            b.files.extend(files);
        }
        unsafe {
            PostMessageW(self.dock as _, NEWS, 0, 0);
        }
    }
    /// Quien arrastra dice qué admite. Nunca se le pide mover: borraría el original.
    fn answer(&self, e: *mut DROPEFFECT) {
        let b = self.inbox.borrow();
        if let Some(e) = unsafe { e.as_mut() } {
            *e = match *e {
                _ if !b.over || b.own => DROPEFFECT_NONE,
                e if e.0 & DROPEFFECT_LINK.0 != 0 => DROPEFFECT_LINK,
                e => DROPEFFECT(e.0 & DROPEFFECT_COPY.0),
            }
        }
    }
}
/// Rutas que trae un arrastre. Lo que no son archivos de verdad no trae ninguna.
fn paths(data: &IDataObject) -> Vec<String> {
    let format = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let mut out = vec![];
    unsafe {
        let Ok(mut medium) = data.GetData(&format) else {
            return out;
        };
        let drop = HDROP(medium.u.hGlobal.0);
        for i in 0..DragQueryFileW(drop, u32::MAX, None).min(MOST) {
            let long = DragQueryFileW(drop, i, None);
            if long == 0 || long >= LONG {
                continue;
            }
            let mut name = vec![0; long as usize + 1];
            DragQueryFileW(drop, i, Some(&mut name));
            out.push(shell::string(&name))
        }
        ReleaseStgMedium(&mut medium);
    }
    out
}
impl IDropTarget_Impl for Door_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        e: *mut DROPEFFECT,
    ) -> Result<()> {
        let files = data.as_ref().is_some_and(|d| !paths(d).is_empty());
        self.over(files, vec![]);
        self.answer(e);
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        self.answer(e);
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.over(false, vec![]);
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        e: *mut DROPEFFECT,
    ) -> Result<()> {
        self.answer(e);
        let own = self.inbox.borrow().own;
        let files = data.as_ref().filter(|_| !own).map(paths);
        self.over(false, files.unwrap_or_default());
        Ok(())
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
pub fn listen(hwnd: isize, dock: isize, inbox: Shared) -> Result<Registration> {
    let hwnd = HWND(hwnd as _);
    let door: IDropTarget = Door { inbox, dock }.into();
    unsafe {
        OleInitialize(None)?;
        if let Err(e) = RegisterDragDrop(hwnd, &door) {
            OleUninitialize();
            return Err(e);
        }
    }
    Ok(Registration(hwnd))
}
/// El archivo como lo ofrece el Explorador, con todos sus formatos.
fn data(path: &str) -> Result<IDataObject> {
    let item = shell::item(path).ok_or_else(windows::core::Error::empty)?;
    unsafe { item.BindToHandler(None, &BHID_DataObject) }
}
/// Arrastra un archivo hacia afuera. Vuelve cuando se suelta. Se ofrece copiar o crear un acceso
/// directo, nunca mover.
pub fn out(hwnd: isize, path: &str, inbox: &Shared) -> bool {
    let Ok(data) = data(path) else { return false };
    inbox.borrow_mut().own = true;
    let how = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0);
    let end = unsafe { SHDoDragDrop(Some(HWND(hwnd as _)), &data, None, how) };
    let mut b = inbox.borrow_mut();
    (b.own, b.over) = (false, false);
    end.is_ok_and(|e| e != DROPEFFECT_NONE)
}
/// Deja el archivo en el portapapeles, para pegarlo en una carpeta.
pub fn copy(path: &str) -> bool {
    if crate::paths::tame() {
        return true;
    }
    let Ok(data) = data(path) else { return false };
    unsafe { OleSetClipboard(&data).is_ok() && OleFlushClipboard().is_ok() }
}
/// Lo que sale por un lado entra por el otro: el mismo objeto que se arrastra hacia afuera, soltado
/// en la puerta de entrada.
#[test]
fn what_goes_out_comes_in() {
    let dir = std::env::temp_dir().join(format!("veil-estante-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Presupuesto ñandú.txt");
    std::fs::write(&file, "hola").unwrap();
    let path = file.to_string_lossy().into_owned();
    unsafe { OleInitialize(None).unwrap() };
    let inbox = Shared::default();
    let door: IDropTarget = Door {
        inbox: inbox.clone(),
        dock: 0,
    }
    .into();
    let (keys, at) = (MODIFIERKEYS_FLAGS(0), POINTL::default());
    let all = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);
    {
        let data = data(&path).unwrap();
        let mut e = all;
        unsafe {
            door.DragEnter(&data, keys, at, &mut e).unwrap();
            assert!(e == DROPEFFECT_LINK && inbox.borrow().over);
            // Si solo deja mover, no se acepta.
            e = DROPEFFECT_MOVE;
            door.DragOver(keys, at, &mut e).unwrap();
            assert_eq!(e, DROPEFFECT_NONE);
            e = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0);
            door.Drop(&data, keys, at, &mut e).unwrap();
        }
        assert_eq!(e, DROPEFFECT_COPY);
        let files = std::mem::take(&mut inbox.borrow_mut().files);
        // El Explorador contesta con el nombre largo aunque se le haya dado el corto (`RUNNER~1`).
        let real = |f: &str| std::fs::canonicalize(f).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(real(&files[0]), real(&path));
        assert!(!inbox.borrow().over);
        // Lo que salió de acá no vuelve a entrar.
        inbox.borrow_mut().own = true;
        e = all;
        unsafe {
            door.DragEnter(&data, keys, at, &mut e).unwrap();
            assert_eq!(e, DROPEFFECT_NONE);
            door.Drop(&data, keys, at, &mut e).unwrap();
        }
        assert!(inbox.borrow().files.is_empty());
    }
    assert!(data(r"C:\no existe\nada.txt").is_err());
    drop(door);
    unsafe { OleUninitialize() };
    let _ = std::fs::remove_dir_all(dir);
}
