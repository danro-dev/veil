//! El desplegable pertenece a Explorer. La aplicación recibe los clics originales,
//! con su propio menú, incluso si requiere doble clic para abrirse.
use crate::shell::wide;
use std::{sync::mpsc, time::Duration};
use windows::{
    core::Result,
    Win32::{Foundation::HWND, System::Com::*, UI::Accessibility::*},
};
use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::*};

fn named(class: &str) -> HWND {
    HWND(unsafe { FindWindowW(wide(class).as_ptr(), std::ptr::null()) })
}

fn owner(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h.0, &mut pid) };
    pid
}

fn popup(pid: u32) -> Option<HWND> {
    for class in [
        "TopLevelWindowForOverflowXamlIsland",
        "NotifyIconOverflowWindow",
    ] {
        let class = wide(class);
        let mut h = HWND::default();
        loop {
            h = HWND(unsafe {
                FindWindowExW(std::ptr::null_mut(), h.0, class.as_ptr(), std::ptr::null())
            });
            if h.0.is_null() {
                break;
            }
            if owner(h) == pid && unsafe { IsWindowVisible(h.0) != 0 } {
                return Some(h);
            }
        }
    }
    None
}

fn chevron(name: &str) -> bool {
    matches!(
        name.trim().to_lowercase().as_str(),
        "mostrar iconos ocultos"
            | "mostrar íconos ocultos"
            | "mostrar iconos ocultos ocultar"
            | "mostrar íconos ocultos ocultar"
            | "show hidden icons"
            | "show hidden icons hide"
            | "ocultar iconos ocultos"
            | "ocultar íconos ocultos"
            | "hide hidden icons"
    )
}

fn toggle(bar: HWND) -> Result<bool> {
    unsafe {
        let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let root = client.ElementFromHandle(super::content(bar))?;
        let all = root.FindAll(TreeScope_Descendants, &client.CreateTrueCondition()?)?;
        for i in 0..all.Length()? {
            let Ok(e) = all.GetElement(i) else { continue };
            // La barra puede estar oculta por VEIL. No simular clics por coordenadas.
            if e.CurrentClassName()
                .is_ok_and(|s| s == "SystemTray.NormalButton")
                && e.CurrentName().is_ok_and(|s| chevron(&s.to_string()))
            {
                e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?
                    .Invoke()?;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn position([left, top, right, bottom, center]: [i32; 5], w: i32, h: i32) -> (i32, i32) {
    (
        (center - w / 2).clamp(left, (right - w).max(left)),
        top.min(bottom - h),
    )
}

fn open(area: [i32; 5]) -> bool {
    let bar = named("Shell_TrayWnd");
    let pid = owner(bar);
    if pid == 0 {
        return false;
    }
    let closing = popup(pid).is_some();
    if !toggle(bar).unwrap_or(false) {
        return false;
    }
    if closing {
        return true;
    }
    // La isla XAML se crea al primer uso y puede cambiar de tamaño al cambiar de DPI.
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(16));
        let Some(h) = popup(pid) else { continue };
        let mut rect = RECT::default();
        unsafe {
            if GetWindowRect(h.0, &mut rect) == 0 {
                continue;
            }
            let (w, height) = (rect.right - rect.left, rect.bottom - rect.top);
            if w <= 0 || height <= 0 {
                continue;
            }
            let (x, y) = position(area, w, height);
            if (rect.left, rect.top) == (x, y) {
                return true;
            }
            SetWindowPos(
                h.0,
                std::ptr::null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
    popup(pid).is_some()
}

pub fn show(dock: isize, area: [i32; 5]) -> mpsc::Receiver<bool> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let ok = unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() {
                let opened = open(area);
                CoUninitialize();
                opened
            } else {
                false
            }
        };
        if tx.send(ok).is_ok() && dock != 0 {
            crate::events::ready(dock)
        }
    });
    rx
}

#[test]
fn anchors_on_either_display() {
    assert_eq!(position([8, 41, 1912, 1072, 1890], 293, 243), (1619, 41));
    assert_eq!(
        position([-1912, 41, -8, 1072, -1900], 293, 243),
        (-1912, 41)
    );
    assert!(chevron("Mostrar iconos ocultos") && chevron("Show hidden icons"));
    assert!(chevron("Mostrar iconos ocultos Ocultar"));
    assert!(!chevron("Indicador de entrada") && !chevron("Hex"));
}

#[test]
#[ignore = "Abre y cierra el desplegable real de Explorer sin pulsar ningún icono"]
fn native_icons() {
    let pid = owner(named("Shell_TrayWnd"));
    assert!(popup(pid).is_none());
    let area = [8, 50, 1500, 900, 1150];
    let run = || show(0, area).recv_timeout(Duration::from_secs(4)).unwrap();
    assert!(run());
    std::thread::sleep(Duration::from_millis(400));
    let h = popup(pid).expect("bandeja abierta");
    let mut rect = RECT::default();
    unsafe { GetWindowRect(h.0, &mut rect) };
    let closed = run();
    std::thread::sleep(Duration::from_millis(350));
    assert!(closed && popup(pid).is_none());
    assert_eq!(rect.top, area[1]);
    assert_eq!(rect.left + (rect.right - rect.left) / 2, area[4]);
}
