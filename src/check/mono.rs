//! Clics, teclas y arrastres al azar sobre todo lo que VEIL muestra, para encontrar lo que lo cierra
//! o lo traba. Nada sale de VEIL: `paths::tame` corta lo que tocaría el equipo o los programas.
//! `--check-mono --aislado <carpeta> [--semilla N] [--segundos N]`; la misma semilla repite el orden.
use super::*;
use crate::{desk, paths};
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{LPARAM, RECT},
    System::Threading::GetCurrentThreadId,
};

/// Lo último que se hizo. Si algo falla, se cuenta.
struct Trail(VecDeque<String>);
impl Drop for Trail {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("Antes del fallo:");
            self.0.iter().for_each(|s| println!("  {s}"))
        }
    }
}
impl Trail {
    fn note(&mut self, text: String) {
        if self.0.len() == 25 {
            self.0.pop_front();
        }
        self.0.push_back(text)
    }
}
struct Dice(u64);
impl Dice {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }
    fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.next(list.len())]
    }
}
/// Qué paso va y desde cuándo.
static NOW: Mutex<(String, Option<Instant>)> = Mutex::new((String::new(), None));
/// Si un paso no termina, cuenta cuál y corta: colgado, el hilo de ventanas no puede decirlo.
fn guard() {
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_millis(500));
        let (text, since) = NOW.lock().unwrap().clone();
        if since.is_some_and(|t| t.elapsed() > Duration::from_secs(10)) {
            println!("Trabado: {text}");
            std::process::exit(3)
        }
    });
}
fn again() {
    NOW.lock().unwrap().1 = Some(Instant::now())
}
fn mark(text: &str) {
    *NOW.lock().unwrap() = (text.into(), Some(Instant::now()))
}
/// Lo que cerraría la prueba o abriría un cartel que nadie puede contestar.
pub fn refuses(a: &Action) -> bool {
    let shut = matches!(
        a,
        Action::Exit | Action::Diagnostic | Action::Error | Action::Read(_) | Action::Tray(..)
    );
    shut && paths::tame()
}
unsafe extern "system" fn gather(h: HWND, out: LPARAM) -> i32 {
    let out = &mut *(out as *mut Vec<(HWND, RECT)>);
    let through = GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0;
    let mut r = RECT::default();
    if IsWindowVisible(h) != 0 && !through && GetWindowRect(h, &mut r) != 0 && r.right > r.left {
        out.push((h, r))
    }
    1
}
/// Las ventanas de VEIL que reciben clics, de adelante hacia atrás.
fn windows() -> Vec<(HWND, RECT)> {
    let mut out: Vec<(HWND, RECT)> = vec![];
    unsafe {
        let to = &mut out as *mut _ as LPARAM;
        EnumThreadWindows(GetCurrentThreadId(), Some(gather), to);
    }
    out
}
fn name(h: HWND) -> String {
    let mut text = [0u16; 80];
    let n = unsafe { GetWindowTextW(h, text.as_mut_ptr(), 80) };
    String::from_utf16_lossy(&text[..n as usize])
}
/// Sin F6: abre un menú de Windows, que espera una respuesta.
const KEYS: [u16; 24] = [
    VK_ESCAPE, VK_TAB, VK_RETURN, VK_SPACE, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END,
    VK_PRIOR, VK_NEXT, VK_DELETE, VK_BACK, VK_F2, VK_F3, VK_APPS, 0x41, 0x43, 0x45, 0x4e, 0x56,
    0x5a, 0x31,
];
const LETTERS: &str = "aeozñÁ 1290=>@:/?.+-%(\u{1f525}\u{301}";
const PAGES: [Page; 21] = [
    Page::Settings,
    Page::Settings,
    Page::Settings,
    Page::Apps,
    Page::Overview,
    Page::Launcher,
    Page::Clips,
    Page::Controls,
    Page::Sidebar,
    Page::System,
    Page::Media,
    Page::Calendar,
    Page::Tray,
    Page::Network,
    Page::Backgrounds,
    Page::Mixer,
    Page::Bluetooth,
    Page::Output,
    Page::Eject,
    Page::Spaces,
    Page::Timer,
];
impl Ui {
    /// Lo mismo que el bucle de VEIL: mensajes, relojes y lo que dejan listo los hilos.
    fn attend(&mut self) {
        let mut msg = MSG::default();
        // Con tope: una ventana que se vuelve a pedir sola no puede colgar la prueba.
        for _ in 0..200 {
            unsafe {
                if PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) == 0 {
                    return;
                }
                if !self.handle(&msg) {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                // Colgado es un mensaje que no termina, no una galería que se dibuja de a poco.
                again();
            }
        }
    }
    pub fn check_mono(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        let args: Vec<_> = std::env::args().collect();
        let given = |key: &str| {
            let i = args.iter().position(|a| a == key)?;
            args.get(i + 1)?.parse::<u64>().ok()
        };
        let clock = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
        let seed = given("--semilla").unwrap_or(clock.as_millis() as u64 | 1);
        let time = Duration::from_secs(given("--segundos").unwrap_or(45));
        println!("Semilla {seed}");
        paths::calm();
        guard();
        mark("arranque: fuentes");
        POINTER.set(Some((900, 500)));
        self.start_sources();
        self.sampler = Some(crate::monitor::Sampler::new(self.dock as isize));
        self.sync_player();
        mark("arranque: controles");
        self.start_control();
        mark("arranque: dock y barra");
        self.dock_in.set(true, false);
        self.layout();
        self.render();
        self.dock_icons.lazy(self.dock as isize);
        self.topbar();
        visible(self.dock, true);
        mark("arranque: widgets");
        self.put_desk(&desk::KINDS.each_ref().map(|k| k.id)[..6]);
        unsafe {
            SetTimer(self.dock, 1, 2000, None);
            SetTimer(self.dock, 5, 500, None);
        }
        let (mut dice, mut trail) = (Dice(seed), Trail(VecDeque::new()));
        let (start, mut steps) = (Instant::now(), 0);
        let mut slow: Vec<(u128, String)> = vec![];
        while start.elapsed() < time {
            let mut said = String::new();
            let begin = Instant::now();
            self.one_step(&mut dice, &mut |text| {
                mark(&text);
                trail.note(text.clone());
                said = text
            });
            mark(&format!("mensajes tras {said}"));
            slow.push((begin.elapsed().as_millis(), said));
            slow.sort_by_key(|s| std::cmp::Reverse(s.0));
            slow.truncate(8);
            self.attend();
            assert_eq!(self.panel.labels.len(), self.panel.hits.len());
            assert!(self.c.size > 0 && !self.invalid);
            steps += 1;
            if steps % 60 == 0 {
                // Cada tanto se sale de donde se esté: si no, la edición se lleva toda la prueba.
                trail.note("Esc hasta salir".into());
                for (h, _) in windows() {
                    self.send(h, WM_KEYDOWN, VK_ESCAPE as usize);
                }
            }
        }
        println!("{steps} pasos sin fallos. Los más lentos:");
        for (ms, text) in slow {
            println!("  {ms} ms · {text}")
        }
        mark("cierre");
        self.shut();
        self.stop_control();
        POINTER.set(None)
    }
    fn one_step(&mut self, dice: &mut Dice, note: &mut dyn FnMut(String)) {
        let all = windows();
        let what = dice.next(100);
        if all.is_empty() || what < 12 {
            let page = dice.pick(&PAGES);
            note(format!("abrir {page:?}"));
            return self.action(Action::Page(page));
        }
        // Lo de adelante recibe más: es donde está la persona.
        let (hwnd, r) = if dice.next(3) > 0 {
            all[0]
        } else {
            dice.pick(&all)
        };
        if hwnd == self.window || hwnd == self.float {
            self.swap_to(hwnd == self.window)
        }
        let place = name(hwnd);
        let mut at = (
            r.left + dice.next((r.right - r.left) as usize) as i32,
            r.top + dice.next((r.bottom - r.top) as usize) as i32,
        );
        let mut act = String::new();
        if hwnd == self.popup && !self.panel.hits.is_empty() && dice.next(5) > 0 {
            let (area, action) = &self.panel.hits[dice.next(self.panel.hits.len())];
            act = format!(" {:?} {action:?}", self.panel.page);
            let (x, y) = middle(*area);
            let k = self.panel_scale;
            at = (
                self.pos.x + (x as f32 * k) as i32,
                self.pos.y + (y as f32 * k) as i32,
            )
        }
        POINTER.set(Some(at));
        match what {
            12..60 => {
                note(format!("clic en «{place}» {at:?}{act}"));
                self.press(hwnd, at)
            }
            60..68 => {
                note(format!("clic derecho en «{place}» {at:?}{act}"));
                self.right(hwnd, at)
            }
            68..82 => {
                let key = dice.pick(&KEYS);
                note(format!("tecla {key:#x} en «{place}»"));
                self.send(hwnd, WM_KEYDOWN, key as usize);
                self.send(hwnd, WM_KEYUP, key as usize);
            }
            82..90 => {
                let letters: Vec<char> = LETTERS.chars().collect();
                let letter = dice.pick(&letters);
                note(format!("letra {letter:?} en «{place}»"));
                for unit in letter.encode_utf16(&mut [0; 2]) {
                    self.send(hwnd, WM_CHAR, *unit as usize);
                }
            }
            90..94 => {
                let turn: i16 = if dice.next(2) == 0 { 120 } else { -120 };
                note(format!("rueda {turn} en «{place}» {at:?}{act}"));
                self.send(hwnd, WM_MOUSEWHEEL, (turn as u16 as usize) << 16);
            }
            94..98 => {
                note(format!("arrastre en «{place}» desde {at:?}{act}"));
                self.send(hwnd, WM_MOUSEMOVE, 0);
                self.send(hwnd, WM_LBUTTONDOWN, 1);
                for _ in 0..4 {
                    at.0 += dice.next(300) as i32 - 150;
                    at.1 += dice.next(300) as i32 - 150;
                    POINTER.set(Some(at));
                    self.send(hwnd, WM_MOUSEMOVE, 1);
                }
                self.send(hwnd, WM_LBUTTONUP, 0);
            }
            98 => {
                note("cambio de pantalla".into());
                self.send(self.dock, WM_DISPLAYCHANGE, 0);
            }
            _ if self.window_up() && dice.next(2) == 0 => {
                // También agarrada de un borde, hasta lo más chico que se deje.
                let mut any = |most: i32| dice.next(most as usize) as i32;
                let area = [any(900), any(500), any(1900), any(1000)];
                note(format!("la ventana a {area:?}"));
                let [x, y, w, h] = area;
                unsafe {
                    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                    SetWindowPos(self.window, std::ptr::null_mut(), x, y, w, h, flags);
                }
            }
            _ => {
                note("un rato quieto".into());
                self.breathe(120)
            }
        }
    }
}
