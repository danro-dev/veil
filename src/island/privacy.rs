//! Si algún programa está usando el micrófono o la cámara. Windows ya lo anota para su propia página
//! de privacidad: acá solo se lee, sin pedir permisos ni tocar los dispositivos.
use crate::{events, wide};
use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::{
        Registry::*,
        Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE},
    },
};

const STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
const EARS: u8 = 1;
const EYES: u8 = 2;

struct Inner {
    now: AtomicU8,
    stop: isize,
}
impl Drop for Inner {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.stop as HANDLE);
        }
    }
}
/// Mira mientras haga falta. El hilo duerme hasta que Windows anota un cambio.
#[derive(Default)]
pub struct Watch(Option<Arc<Inner>>);
impl Watch {
    pub fn set(&mut self, on: bool, dock: isize) {
        if on == self.0.is_some() {
            return;
        }
        if let Some(old) = self.0.take() {
            unsafe {
                SetEvent(old.stop as HANDLE);
            }
            return;
        }
        let stop = unsafe { CreateEventW(null(), 1, 0, null()) };
        if stop.is_null() {
            return;
        }
        let inner = Arc::new(Inner {
            now: AtomicU8::new(0),
            stop: stop as isize,
        });
        self.0 = Some(inner.clone());
        std::thread::spawn(move || run(&inner, dock));
    }
    /// Micrófono y cámara.
    pub fn now(&self) -> (bool, bool) {
        let v = self.0.as_ref().map_or(0, |i| i.now.load(Ordering::Relaxed));
        (v & EARS != 0, v & EYES != 0)
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.set(false, 0)
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
fn open(root: HKEY, path: &str) -> Option<Key> {
    let mut key = null_mut();
    let how = KEY_READ | KEY_NOTIFY;
    let ok = unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, how, &mut key) } == 0;
    ok.then_some(Key(key))
}
fn names(key: &Key) -> Vec<String> {
    let mut out = vec![];
    // Un registro dañado no puede dejar esto dando vueltas.
    for i in 0..2000 {
        let (mut name, mut long) = ([0u16; 256], 256);
        let end = unsafe {
            RegEnumKeyExW(
                key.0,
                i,
                name.as_mut_ptr(),
                &mut long,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if end != 0 {
            break;
        }
        out.push(crate::shell::string(&name))
    }
    out
}
/// Los nombres anotados en un lugar del registro de Windows.
pub fn keys(path: &str) -> Vec<String> {
    let mut key = null_mut();
    let root = HKEY_LOCAL_MACHINE;
    let ok = unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut key) } == 0;
    if ok {
        names(&Key(key))
    } else {
        vec![]
    }
}
fn number(key: &Key, app: &str, value: &str) -> Option<u64> {
    let (mut out, mut size) = (0u64, 8);
    let ok = unsafe {
        RegGetValueW(
            key.0,
            wide(app).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_QWORD,
            null_mut(),
            (&mut out as *mut u64).cast(),
            &mut size,
        )
    };
    (ok == 0).then_some(out)
}
/// Empezó a usarlo y todavía no terminó.
fn busy(start: Option<u64>, stop: Option<u64>) -> bool {
    start.is_some_and(|v| v > 0) && stop == Some(0)
}
fn used(root: &Key, what: &str) -> bool {
    let any = |path: &str| {
        let Some(key) = open(root.0, path) else {
            return false;
        };
        let apps = names(&key);
        apps.iter().any(|app| {
            let read = |v| number(&key, app, v);
            busy(read("LastUsedTimeStart"), read("LastUsedTimeStop"))
        })
    };
    any(what) || any(&format!(r"{what}\NonPackaged"))
}
fn run(inner: &Inner, dock: isize) {
    let Some(root) = open(HKEY_CURRENT_USER, STORE) else {
        return;
    };
    let event = unsafe { CreateEventW(null(), 0, 0, null()) };
    if event.is_null() {
        return;
    }
    loop {
        let what = REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME;
        // El aviso se pide antes de leer: un cambio en el medio no se pierde.
        let ok = unsafe { RegNotifyChangeKeyValue(root.0, 1, what, event, 1) } == 0;
        let ears = if used(&root, "microphone") { EARS } else { 0 };
        let eyes = if used(&root, "webcam") { EYES } else { 0 };
        if inner.now.swap(ears | eyes, Ordering::Relaxed) != ears | eyes {
            events::ready(dock)
        }
        let wait = [inner.stop as HANDLE, event];
        if !ok || unsafe { WaitForMultipleObjects(2, wait.as_ptr(), 0, INFINITE) } != 1 {
            break;
        }
    }
    unsafe {
        CloseHandle(event);
    }
}
#[test]
fn in_use_means_started_and_not_stopped() {
    assert!(busy(Some(5), Some(0)));
    assert!(!busy(Some(5), Some(9)) && !busy(None, Some(0)) && !busy(Some(0), Some(0)));
    assert!(!busy(Some(5), None));
    // Leer lo de este equipo no falla ni deja el hilo colgado.
    let mut w = Watch::default();
    w.set(true, 0);
    w.now();
    w.set(false, 0);
    assert_eq!(w.now(), (false, false));
}
