//! Herramientas cortas: temporizador, mantener despierto, notas rápidas y buscar en los menús.
use crate::{
    clips,
    desk::{self, Count, Key, Reply, Touch, Turn},
    paths,
    quick::Tile,
    recovery, Page, Ui,
};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    System::{
        Diagnostics::Debug::MessageBeep,
        Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED},
    },
    UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{KillTimer, SetTimer, MB_ICONASTERISK, MSG, WM_CHAR, WM_KEYDOWN},
    },
};

/// Fin de «mantener despierto», una sola vez.
pub const AWAKE: usize = 24;
/// Temporizador de la píldora: cada segundo mientras se ve, o solo al final.
pub const TEMPO: usize = 25;
pub const PRESETS: [u32; 5] = [5, 10, 15, 25, 45];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    /// Minutos.
    Timer(u32),
    Pomodoro,
    Go,
    Again,
    Skip,
    Stop,
    /// Minutos, o hasta apagarlo.
    Awake(Option<u32>),
    Sleep,
    Dropper,
    Note,
    /// La nota siguiente o la anterior.
    Turn(i32),
    NewNote,
    Commands,
}
#[derive(Default)]
pub struct Short {
    pub count: Option<Count>,
    /// Sin hora de fin, hasta apagarlo.
    pub awake: Option<Option<Instant>>,
    /// Lo que terminó mientras no se podía mostrar.
    pub late: Option<String>,
    high: Option<u16>,
}
/// «45 min» o «1 h 20 min». Se redondea hacia arriba.
fn minutes(left: Duration) -> String {
    let m = left.as_secs().div_ceil(60);
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}
fn hold(on: bool) {
    let extra = if on {
        ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
    } else {
        0
    };
    // Vale para este hilo, que vive tanto como VEIL. Al salir, Windows lo olvida solo.
    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS | extra);
    }
}
impl Short {
    /// Lo que se agrega bajo la hora: símbolos y texto.
    pub fn below(&self, now: Instant) -> Option<(String, String)> {
        let left = self
            .awake
            .flatten()
            .map(|e| e.saturating_duration_since(now));
        let mut icons = String::new();
        if self.awake.is_some() {
            icons.push('\u{ec32}')
        }
        let text = match (&self.count, left) {
            (Some(c), _) => {
                icons.push('\u{e916}');
                c.shown(now)
            }
            (None, Some(left)) => minutes(left),
            _ => String::new(),
        };
        (!icons.is_empty()).then_some((icons, text))
    }
}
impl Ui {
    pub fn short(&mut self, what: Do) {
        let now = Instant::now();
        match what {
            Do::Timer(m) => self.short.count = Some(Count::begin(m, false, now)),
            Do::Pomodoro => self.short.count = Some(Count::begin(25, true, now)),
            Do::Go | Do::Again | Do::Skip => {
                let turn = match what {
                    Do::Go => Turn::Go,
                    Do::Again => Turn::Again,
                    _ => Turn::Skip,
                };
                if let Some(c) = &mut self.short.count {
                    c.turn(turn, now)
                }
            }
            Do::Stop => self.short.count = None,
            Do::Awake(m) => {
                let end = m.map(|m| now + Duration::from_secs(u64::from(m) * 60));
                self.short.awake = Some(end);
                hold(true);
                self.awake_wait();
                let text = match m {
                    Some(m) => say!(
                        "Despierto {}",
                        "Awake {}",
                        minutes(Duration::from_secs(m as u64 * 60))
                    ),
                    None => tr!("Despierto hasta que lo apagues").into(),
                };
                self.tell("\u{ec32}", &text, None)
            }
            Do::Sleep => {
                self.short.awake = None;
                hold(false);
                self.awake_wait();
                self.tell("\u{ec32}", tr!("El equipo vuelve a suspenderse solo"), None)
            }
            Do::Dropper => return self.start_dropper(),
            Do::Note if self.on_page(Page::Note) => return self.dismiss(true),
            Do::Note => return self.open_note(None),
            Do::NewNote => return self.open_note(Some(desk::fresh_note())),
            Do::Turn(by) => {
                let list = desk::notes();
                let own = self.panel.sheet.as_ref().map(|s| s.id.clone());
                let at = own.and_then(|id| list.iter().position(|n| *n == id));
                let n = list.len() as i32;
                if n > 0 {
                    let i = at.map_or(0, |i| (i as i32 + by).rem_euclid(n));
                    self.open_note(Some(list[i as usize].clone()))
                }
                return;
            }
            Do::Commands => {
                if !self.showing(Page::Overview) {
                    self.open(Page::Overview)
                }
                self.action(crate::Action::Query(">".into()));
                return;
            }
        }
        self.short_changed()
    }
    /// Lo que muestran la píldora, el mosaico y la página.
    fn short_changed(&mut self) {
        // La píldora aparece aunque el reloj del dock esté apagado: tiene que verse.
        let shown = self.m.under.is_some();
        self.short_notes();
        if shown != self.m.under.is_some() {
            self.layout()
        }
        self.tempo_wait();
        self.render();
        self.island_changed();
        if self.on_page(Page::Timer) || self.on_page(Page::Controls) {
            self.refit()
        }
    }
    pub fn short_notes(&mut self) {
        let now = Instant::now();
        self.m.under = self.short.below(now);
        let notes = &mut self.panel.quick.notes;
        match self.short.awake {
            Some(end) => {
                let text = end.map_or(tr!("Hasta apagarlo").into(), |e| {
                    say!(
                        "Faltan {}",
                        "{} left",
                        minutes(e.saturating_duration_since(now))
                    )
                });
                notes.insert(Tile::Awake, text)
            }
            None => notes.remove(&Tile::Awake),
        };
        match &self.short.count {
            Some(c) => notes.insert(Tile::Timer, c.shown(now)),
            None => notes.remove(&Tile::Timer),
        };
        let count = self.short.count.as_ref();
        self.panel.tempo = count.map(|c| c.face(now));
    }
    fn awake_wait(&self) {
        let left = self.short.awake.flatten();
        let left = left.map(|e| e.saturating_duration_since(Instant::now()));
        unsafe {
            KillTimer(self.dock, AWAKE);
            if let Some(left) = left {
                SetTimer(self.dock, AWAKE, left.as_millis() as u32 + 20, None);
            }
        }
    }
    pub fn awake_tick(&mut self) {
        let end = self.short.awake.flatten();
        if end.is_some_and(|e| e <= Instant::now()) {
            self.short.awake = None;
            hold(false);
            if self.quiet.on() || self.sleep_mask != 0 {
                self.short_notes()
            } else {
                self.short_changed()
            }
        }
        self.awake_wait()
    }
    /// Un pulso por segundo solo si alguien lo ve; si no, uno al final.
    pub fn tempo_wait(&self) {
        let now = Instant::now();
        let end = self.short.count.as_ref().and_then(Count::end);
        unsafe {
            KillTimer(self.dock, TEMPO);
            let Some(end) = end else { return };
            let left = end.saturating_duration_since(now).as_millis() as u32;
            let dock = !self.dodge.hidden() && !self.quiet.on();
            let seen = dock || self.on_page(Page::Timer) || self.on_page(Page::Controls);
            // La isla tiene su propio segundero.
            // Se redondea hacia arriba: la cifra cambia al pasar cada segundo justo.
            let next = if seen && left > 1000 {
                left % 1000 + 5
            } else {
                left + 5
            };
            SetTimer(self.dock, TEMPO, next.max(10), None);
        }
    }
    pub fn tempo_tick(&mut self) {
        let done = self.short.count.as_mut().and_then(Count::finish);
        if let Some(text) = done {
            if !self.short.count.as_ref().is_some_and(Count::pomodoro) {
                self.short.count = None
            }
            if !paths::isolated() {
                unsafe {
                    MessageBeep(MB_ICONASTERISK);
                }
            }
            if self.quiet.on() {
                self.short.late = Some(text);
                return self.short_notes();
            }
            self.tell("\u{e916}", &text, None);
        }
        if !self.quiet.on() {
            self.short_changed()
        }
    }
    pub fn open_note(&mut self, id: Option<String>) {
        self.close_note();
        let id = id.unwrap_or_else(|| desk::usual_note(&self.c));
        // Un widget con la misma nota guarda lo suyo antes de que se lea.
        self.desk_save();
        self.panel.sheet = Some(desk::Sheet::open(&id));
        if self.on_page(Page::Note) {
            self.panel.keyboard = None;
            self.panel()
        } else {
            self.open(Page::Note)
        }
    }
    /// Guarda la nota abierta y se la cuenta a los widgets que muestran la misma.
    pub fn close_note(&mut self) {
        if let Some(mut s) = self.panel.sheet.take() {
            s.editor().leave();
            self.desk_reread(&s.id)
        }
    }
    fn note_reply(&mut self, r: Reply) {
        let popup = self.popup;
        let Some(s) = &mut self.panel.sheet else {
            return;
        };
        match r {
            Reply::None => return,
            Reply::Done => return self.dismiss(true),
            Reply::Copy(text) if !text.is_empty() => {
                recovery::copy(popup, &text);
            }
            // Si no se pudo copiar, tampoco se borra.
            Reply::Cut(text) if !text.is_empty() && recovery::copy(popup, &text) => {
                s.editor().cut();
            }
            Reply::Paste => {
                if let Some(text) = clips::paste(popup) {
                    s.editor().paste(&text);
                }
            }
            _ => {}
        }
        unsafe {
            SetTimer(self.dock, desk::SAVE, 500, None);
        }
        self.panel()
    }
    pub fn note_touch(&mut self, what: Touch, at: (i32, i32)) -> bool {
        if !self.on_page(Page::Note) {
            return false;
        }
        let sheet = self.panel.sheet.as_mut();
        let Some(r) = sheet.and_then(|s| s.touch(what, at)) else {
            return false;
        };
        unsafe {
            match what {
                Touch::Down => {
                    self.panel.keyboard = None;
                    SetCapture(self.popup);
                }
                Touch::Up => {
                    ReleaseCapture();
                }
                _ => {}
            }
        }
        self.note_reply(r);
        true
    }
    pub fn note_wheel(&mut self, by: i32) {
        if let Some(r) = self.panel.sheet.as_mut().map(|s| s.editor().wheel(by)) {
            self.note_reply(r)
        }
    }
    /// Teclas de la nota: si ya se atendió, o si falta convertirla en una letra. Nada si es del
    /// panel, como cuando hay un botón elegido con Tab.
    pub fn note_key(&mut self, msg: &MSG) -> Option<bool> {
        if self.panel.keyboard.is_some() {
            return None;
        }
        let s = self.panel.sheet.as_mut()?;
        let down = |k: u16| unsafe { GetKeyState(k as i32) } < 0;
        if msg.message == WM_KEYDOWN {
            let key = Key {
                code: msg.wParam as u16,
                shift: down(VK_SHIFT),
                ctrl: down(VK_CONTROL) && !down(VK_MENU),
            };
            let own = matches!(
                key.code,
                VK_LEFT..=VK_DOWN | VK_PRIOR..=VK_HOME | VK_BACK | VK_DELETE
            );
            if key.code == VK_TAB || key.code == VK_ESCAPE {
                return None;
            }
            let r = s.editor().key(key);
            self.note_reply(r);
            return Some(own || key.ctrl);
        }
        if msg.message != WM_CHAR {
            return None;
        }
        let unit = msg.wParam as u16;
        let units = match (unit, self.short.high.take()) {
            (0xd800..=0xdbff, _) => {
                self.short.high = Some(unit);
                return Some(true);
            }
            (0xdc00..=0xdfff, Some(high)) => vec![high, unit],
            _ => vec![unit],
        };
        let letter = char::decode_utf16(units).next().and_then(|c| c.ok());
        if let Some(c) = letter.filter(|c| !c.is_control() || *c == '\r') {
            let r = s.editor().letter(c);
            self.note_reply(r)
        }
        Some(true)
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn time_in_words() {
        let show = |s| minutes(Duration::from_secs(s));
        assert_eq!(
            (show(1), show(60), show(61)),
            ("1 min".into(), "1 min".into(), "2 min".into())
        );
        assert_eq!(
            (show(3600), show(4800)),
            ("1 h".into(), "1 h 20 min".into())
        )
    }
    #[test]
    fn what_the_pill_says() {
        let now = Instant::now();
        let mut s = Short::default();
        assert_eq!(s.below(now), None);
        s.awake = Some(None);
        assert_eq!(s.below(now), Some(("\u{ec32}".into(), String::new())));
        s.awake = Some(Some(now + Duration::from_secs(1800)));
        assert_eq!(s.below(now).unwrap().1, "30 min");
        s.count = Some(Count::begin(5, false, now));
        assert_eq!(
            s.below(now),
            Some(("\u{ec32}\u{e916}".into(), "05:00".into()))
        )
    }
    #[test]
    fn keeps_the_computer_awake_and_lets_go() {
        // Cada llamada devuelve lo que valía antes.
        let now = || unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        hold(true);
        assert_eq!(now() & ES_DISPLAY_REQUIRED, ES_DISPLAY_REQUIRED);
        hold(true);
        hold(false);
        assert_eq!(now() & (ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED), 0)
    }
}
