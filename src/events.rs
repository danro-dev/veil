use std::{
    cell::Cell,
    ptr::null_mut,
    sync::atomic::{AtomicU8, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{
        Power::*,
        RemoteDesktop::{WTSRegisterSessionNotification, WTSUnRegisterSessionNotification},
        SystemServices::GUID_CONSOLE_DISPLAY_STATE,
    },
    UI::{Accessibility::*, WindowsAndMessaging::*},
};
pub const CHANGE: u32 = WM_APP + 4;
pub const RESULT: u32 = WM_APP + 5;
pub const SYSTEM: u32 = WM_APP + 6;
pub const SHELL: u32 = WM_APP + 7;
/// Windows cambió sus colores o el tamaño del texto.
pub const LOOK: u32 = WM_APP + 9;
/// Cambió algo en el menú Inicio.
pub const APPS: u32 = WM_APP + 10;
thread_local! {static DOCK:Cell<HWND>=const{Cell::new(null_mut())};static TASKBAR:Cell<u32>=const{Cell::new(0)};}
/// Por qué VEIL no atiende lo que pasa.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum Pause {
    No,
    /// Hay un juego o una presentación: solo importa que termine.
    Quiet,
    /// Sesión bloqueada, equipo suspendido o pantalla apagada.
    Asleep,
}
static PAUSED: AtomicU8 = AtomicU8::new(Pause::No as u8);
pub fn paused() -> bool {
    PAUSED.load(Ordering::Relaxed) != Pause::No as u8
}
pub fn pause(why: Pause) {
    PAUSED.store(why as u8, Ordering::Relaxed)
}
/// En silencio alcanza con saber si cambió la ventana que se usa, o su tamaño.
fn matters(kind: u32, h: HWND) -> bool {
    let front = || h == unsafe { GetForegroundWindow() };
    match PAUSED.load(Ordering::Relaxed) {
        v if v == Pause::No as u8 => true,
        v if v == Pause::Quiet as u8 => {
            kind == EVENT_SYSTEM_FOREGROUND || kind == EVENT_OBJECT_LOCATIONCHANGE && front()
        }
        _ => false,
    }
}
pub fn ready(hwnd: isize) {
    if hwnd != 0 && !paused() {
        unsafe {
            PostMessageW(hwnd as HWND, RESULT, 0, 0);
        }
    }
}
unsafe extern "system" fn event(
    _: HWINEVENTHOOK,
    kind: u32,
    h: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if h.is_null() || object != 0 || child != 0 || !matters(kind, h) {
        return;
    }
    if kind != EVENT_SYSTEM_FOREGROUND && GetAncestor(h, GA_ROOT) != h {
        return;
    }
    let dock = DOCK.get();
    if !dock.is_null() {
        PostMessageW(dock, CHANGE, 0, 0);
    }
}
pub struct Hooks {
    dock: HWND,
    hooks: Vec<HWINEVENTHOOK>,
    power: HPOWERNOTIFY,
}
impl Hooks {
    pub fn new(dock: HWND) -> Self {
        unsafe {
            DOCK.set(dock);
            TASKBAR.set(RegisterWindowMessageW(
                crate::wide("TaskbarCreated").as_ptr(),
            ));
            let hooks = [
                EVENT_SYSTEM_FOREGROUND,
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_HIDE,
                EVENT_OBJECT_NAMECHANGE,
            ]
            .into_iter()
            .map(|e| {
                SetWinEventHook(
                    e,
                    e,
                    null_mut(),
                    Some(event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            })
            .filter(|h| !h.is_null())
            .collect();
            WTSRegisterSessionNotification(dock, 0);
            let power = RegisterPowerSettingNotification(
                dock,
                &GUID_CONSOLE_DISPLAY_STATE,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            );
            Self { dock, hooks, power }
        }
    }
}
impl Drop for Hooks {
    fn drop(&mut self) {
        unsafe {
            DOCK.set(null_mut());
            for &hook in &self.hooks {
                UnhookWinEvent(hook);
            }
            WTSUnRegisterSessionNotification(self.dock);
            if self.power != 0 {
                UnregisterPowerSettingNotification(self.power);
            }
        }
    }
}
pub unsafe fn notify(h: HWND, msg: u32, w: WPARAM, l: LPARAM) {
    if h != DOCK.get() || h.is_null() {
        return;
    }
    if msg != 0 && msg == TASKBAR.get() {
        PostMessageW(h, SHELL, 0, 0);
        return;
    }
    let (flag, stop) = match (msg, w as u32) {
        (WM_DISPLAYCHANGE, _) => {
            PostMessageW(h, CHANGE, 0, 0);
            return;
        }
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => (1, true),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => (1, false),
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => (2, true),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) => (2, false),
        (WM_POWERBROADCAST, PBT_POWERSETTINGCHANGE) if l != 0 => {
            let setting = &*(l as *const POWERBROADCAST_SETTING);
            if setting.DataLength < 4
                || setting.PowerSetting.data1 != GUID_CONSOLE_DISPLAY_STATE.data1
            {
                return;
            }
            (4, setting.Data[0] == 0)
        }
        _ => return,
    };
    PostMessageW(h, SYSTEM, flag, stop as isize);
}
pub fn second(hwnd: HWND, enable: bool) {
    unsafe {
        KillTimer(hwnd, 6);
        if enable {
            let now = crate::system::now();
            SetTimer(hwnd, 6, 1000 - now.wMilliseconds as u32, None);
        }
    }
}
