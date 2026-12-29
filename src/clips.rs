//! Historial del portapapeles. Apagado de fábrica, solo texto y solo en memoria.
use crate::{events, shell, wide};
use std::{
    ptr::null_mut,
    sync::mpsc::{channel, Receiver, Sender},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*, Threading::GetCurrentProcessId},
    UI::WindowsAndMessaging::GetWindowThreadProcessId,
};

const KEPT: usize = 50;
/// Letras de cada texto: lo que pasa de acá es un archivo, no algo que se vuelve a pegar.
const LONG: usize = 100_000;
pub const PAUSE: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: u64,
    pub text: String,
    pub fixed: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Fix(u64),
    Drop(u64),
    Clear,
    Pause,
}
/// Marcas con las que una aplicación pide que no se guarde lo que copió.
#[derive(Default)]
struct Marks {
    /// `ExcludeClipboardContentFromMonitorProcessing` o `Clipboard Viewer Ignore`.
    private: bool,
    /// `CanIncludeInClipboardHistory`, si está.
    history: Option<u32>,
}
fn allowed(m: &Marks) -> bool {
    !m.private && m.history != Some(0)
}
type Heard = (String, String);
#[derive(Default)]
pub struct Clips {
    pub list: Vec<Clip>,
    next: u64,
    paused: Option<Instant>,
    /// Escucha en curso: pedido de lectura y respuesta con programa y texto.
    work: Option<(isize, Sender<()>, Receiver<Heard>)>,
}
impl Clips {
    pub fn on(&self) -> bool {
        self.work.is_some()
    }
    pub fn paused(&self) -> bool {
        self.paused.is_some_and(|t| t.elapsed() < PAUSE)
    }
    /// Empieza o deja de escuchar. Al apagarlo se borra todo.
    pub fn listen(&mut self, on: bool, dock: isize) {
        if on == self.on() {
            return;
        }
        if let Some((hwnd, ..)) = self.work.take() {
            unsafe {
                RemoveClipboardFormatListener(hwnd as HWND);
            }
        }
        *self = Self {
            next: self.next,
            ..Default::default()
        };
        if !on || unsafe { AddClipboardFormatListener(dock as HWND) } == 0 {
            return;
        }
        let (ask, asks) = channel();
        let (reply, heard) = channel();
        std::thread::spawn(move || {
            while asks.recv().is_ok() {
                // Varios avisos seguidos son una sola copia.
                while asks.try_recv().is_ok() {}
                if let Some(v) = read() {
                    if reply.send(v).is_err() {
                        break;
                    }
                    events::ready(dock)
                }
            }
        });
        self.work = Some((dock, ask, heard))
    }
    pub fn changed(&self) {
        if let Some((_, ask, _)) = &self.work {
            if !self.paused() {
                let _ = ask.send(());
            }
        }
    }
    /// Guarda lo que llegó. `skip` son nombres de programa que se ignoran.
    pub fn settle(&mut self, skip: &[String]) -> bool {
        let Some((_, _, heard)) = &self.work else {
            return false;
        };
        let new: Vec<Heard> = heard.try_iter().collect();
        let before = self.next;
        for (program, text) in new {
            let ignored = skip.iter().any(|s| {
                let own = |v: &str| v.trim().to_lowercase().trim_end_matches(".exe").to_owned();
                own(s) == own(&program)
            });
            if !ignored && !self.paused() {
                self.add(text)
            }
        }
        before != self.next
    }
    fn add(&mut self, text: String) {
        if text.trim().is_empty() {
            return;
        }
        // Copiar otra vez lo mismo lo trae arriba, no lo repite.
        let old = self.list.iter().position(|c| c.text == text);
        let fixed = old.is_some_and(|i| self.list.remove(i).fixed);
        self.next += 1;
        self.list.insert(
            0,
            Clip {
                id: self.next,
                text,
                fixed,
            },
        );
        while self.list.len() > KEPT {
            let last = self.list.iter().rposition(|c| !c.fixed);
            self.list.remove(last.unwrap_or(KEPT));
        }
    }
    pub fn run(&mut self, what: Do) {
        match what {
            Do::Fix(id) => {
                if let Some(c) = self.list.iter_mut().find(|c| c.id == id) {
                    c.fixed = !c.fixed
                }
            }
            Do::Drop(id) => self.list.retain(|c| c.id != id),
            Do::Clear => self.list.retain(|c| c.fixed),
            Do::Pause if self.paused() => self.paused = None,
            Do::Pause => self.paused = Some(Instant::now()),
        }
    }
    /// Al bloquear la sesión no queda nada, tampoco lo fijado.
    pub fn forget(&mut self) {
        self.list.clear();
        if let Some((_, _, heard)) = &self.work {
            heard.try_iter().for_each(drop)
        }
    }
}
/// Programa de origen y texto, salvo que la aplicación haya pedido que no se guarde.
fn read() -> Option<Heard> {
    let format = |name: &str| unsafe { RegisterClipboardFormatW(wide(name).as_ptr()) };
    let has = |id: u32| id != 0 && unsafe { IsClipboardFormatAvailable(id) } != 0;
    // Otro programa puede tenerlo abierto un instante.
    let opened = (0..5).any(|i| {
        std::thread::sleep(Duration::from_millis(20 * i));
        unsafe { OpenClipboard(null_mut()) != 0 }
    });
    if !opened {
        return None;
    }
    let out = (|| unsafe {
        let private = [
            "ExcludeClipboardContentFromMonitorProcessing",
            "Clipboard Viewer Ignore",
        ];
        let history = format("CanIncludeInClipboardHistory");
        let marks = Marks {
            private: private.iter().any(|name| has(format(name))),
            // Si la marca está y no se puede leer, se toma como un no.
            history: has(history).then(|| number(GetClipboardData(history)).unwrap_or(0)),
        };
        if !allowed(&marks) {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(GetClipboardOwner(), &mut pid);
        let program = if pid == 0 || pid == GetCurrentProcessId() {
            String::new()
        } else {
            shell::stem(&shell::identity(pid).unwrap_or_default().0)
        };
        Some((program, text(GetClipboardData(13))?))
    })();
    unsafe {
        CloseClipboard();
    }
    out
}
/// El texto copiado, para pegarlo en una nota.
pub fn paste(owner: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(owner) == 0 {
            return None;
        }
        let out = text(GetClipboardData(13));
        CloseClipboard();
        out
    }
}
unsafe fn number(h: HANDLE) -> Option<u32> {
    if h.is_null() || GlobalSize(h) < 4 {
        return None;
    }
    let p = GlobalLock(h).cast::<u32>();
    let v = (!p.is_null()).then(|| p.read_unaligned());
    GlobalUnlock(h);
    v
}
unsafe fn text(h: HANDLE) -> Option<String> {
    if h.is_null() {
        return None;
    }
    let units = GlobalSize(h) / 2;
    let p = GlobalLock(h).cast::<u16>();
    if p.is_null() {
        return None;
    }
    let all = std::slice::from_raw_parts(p, units);
    let long = all.iter().position(|c| *c == 0).unwrap_or(units);
    let out = (long <= LONG).then(|| String::from_utf16_lossy(&all[..long]));
    GlobalUnlock(h);
    out
}
#[test]
fn private_copies_are_not_kept() {
    let m = |private, history| allowed(&Marks { private, history });
    assert!(m(false, None) && m(false, Some(1)));
    assert!(!m(true, None) && !m(false, Some(0)) && !m(true, Some(1)));
}
#[test]
fn fifty_and_the_fixed_ones_stay() {
    let mut c = Clips::default();
    c.add("primero".into());
    let first = c.list[0].id;
    c.run(Do::Fix(first));
    for i in 0..80 {
        c.add(format!("texto {i}"))
    }
    assert_eq!(c.list.len(), KEPT);
    assert_eq!(c.list[0].text, "texto 79");
    assert_eq!(c.list[KEPT - 1].text, "primero");
    // Repetir una copia la sube y conserva que estaba fijada.
    c.add("primero".into());
    assert!(c.list.len() == KEPT && c.list[0].fixed && c.list[0].text == "primero");
    c.add("  \n".into());
    assert_eq!(c.list[0].text, "primero");
    c.run(Do::Drop(c.list[1].id));
    assert_eq!(c.list.len(), KEPT - 1);
    c.run(Do::Clear);
    assert_eq!(c.list.len(), 1);
    c.run(Do::Pause);
    assert!(c.paused());
    c.run(Do::Pause);
    assert!(!c.paused());
    c.forget();
    assert!(c.list.is_empty() && !c.on());
}
