//! Los elementos COM pertenecen exclusivamente al hilo de automatización.
use crate::shell::wide;
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::{
    core::{Interface, Result},
    Win32::{Foundation::HWND, System::Com::*, UI::Accessibility::*},
};
use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
mod overflow;
pub use overflow::show;

// Con la barra oculta, UI Automation omite sus hijos al consultar Shell_TrayWnd.
fn content(bar: HWND) -> HWND {
    unsafe {
        let child = windows_sys::Win32::UI::WindowsAndMessaging::FindWindowExW(
            bar.0,
            std::ptr::null_mut(),
            wide("Windows.UI.Composition.DesktopWindowContentBridge").as_ptr(),
            std::ptr::null(),
        );
        if child.is_null() {
            bar
        } else {
            HWND(child)
        }
    }
}

pub struct Item {
    pub name: String,
    pub button: bool,
    element: IUIAutomationElement,
}
/// Cuántos controles tiene la bandeja, aunque no se vean.
pub fn count() -> Option<usize> {
    unsafe {
        let client: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let handle = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
        if handle.is_null() {
            return Some(0);
        }
        let root = client.ElementFromHandle(content(HWND(handle))).ok()?;
        let any = client.CreateTrueCondition().ok()?;
        let all = root.FindAll(TreeScope_Descendants, &any).ok()?;
        let tray = |i: i32| {
            let e = all.GetElement(i).ok()?;
            let class = e.CurrentClassName().ok()?.to_string();
            Some(class.starts_with("SystemTray."))
        };
        let all = 0..all.Length().ok()?;
        Some(all.filter(|&i| tray(i) == Some(true)).count())
    }
}
fn list() -> Result<Vec<Item>> {
    unsafe {
        let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let handle = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
        if handle.is_null() {
            return Ok(vec![]);
        }
        let root = client.ElementFromHandle(HWND(handle))?;
        let all = root.FindAll(TreeScope_Descendants, &client.CreateTrueCondition()?)?;
        let mut out = vec![];
        for i in 0..all.Length()? {
            let Ok(e) = all.GetElement(i) else { continue };
            let class = e.CurrentClassName().unwrap_or_default().to_string();
            let button = class == "Taskbar.TaskListButtonAutomationPeer";
            if !(button || class.starts_with("SystemTray."))
                || e.CurrentIsOffscreen().map_or(true, |v| v.as_bool())
            {
                continue;
            }
            let name = e.CurrentName().unwrap_or_default().to_string();
            if !name.trim().is_empty() {
                out.push(Item {
                    name,
                    button,
                    element: e,
                })
            }
        }
        out.sort_by_key(|i| i.button);
        Ok(out)
    }
}
impl Item {
    fn invoke(&self, menu: bool) -> Result<()> {
        unsafe {
            if self.element.CurrentName()? != self.name.as_str()
                || self.element.CurrentIsOffscreen()?.as_bool()
            {
                return Err(windows::core::Error::from_hresult(
                    windows::Win32::Foundation::E_FAIL,
                ));
            }
            if menu || self.button {
                return self
                    .element
                    .cast::<IUIAutomationElement3>()?
                    .ShowContextMenu();
            }
            self.element
                .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?
                .Invoke()
        }
    }
}
pub struct Session {
    pub rows: Receiver<(u64, Vec<String>)>,
    pub select: Sender<(u64, usize, bool)>,
}
pub fn start(dock: isize) -> Session {
    let (tx, rows) = channel();
    let (select, rx) = channel::<(u64, usize, bool)>();
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        {
            let mut version = 0;
            let mut previous = vec![];
            let mut items = vec![];
            loop {
                let fresh = list().unwrap_or_default();
                let labels: Vec<String> = fresh
                    .iter()
                    .map(|i| {
                        format!(
                            "{}{}",
                            if i.button { tr!("Menú · ") } else { "" },
                            i.name.split_whitespace().collect::<Vec<_>>().join(" ")
                        )
                    })
                    .collect();
                if version == 0 || labels != previous {
                    items = fresh;
                    version += 1;
                    previous = labels.clone();
                    if tx.send((version, labels)).is_err() {
                        break;
                    }
                    crate::events::ready(dock);
                }
                match rx.recv_timeout(std::time::Duration::from_secs(4)) {
                    Ok((requested, index, menu)) => {
                        if requested != version {
                            break;
                        }
                        if let Some(item) = items.get(index) {
                            if item.invoke(menu).is_err() {
                                windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                                std::ptr::null_mut(),
                                wide(tr!("El elemento cambió o Windows no admite esta acción. Usá la barra original.")).as_ptr(),
                                wide("VEIL").as_ptr(),48
                            );
                            }
                        }
                        break;
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                }
            }
        }
        CoUninitialize();
    });
    Session { rows, select }
}
#[test]
fn inspect_without_invoking() {
    let session = start(0);
    let (_, rows) = session
        .rows
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    println!(
        "Controles: {}; botones de aplicación: {}",
        rows.iter()
            .filter(|s| !s.starts_with(tr!("Menú · ")))
            .count(),
        rows.iter()
            .filter(|s| s.starts_with(tr!("Menú · ")))
            .count()
    );
    assert!(rows.iter().all(|s| !s.is_empty()));
}
