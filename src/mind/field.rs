//! El campo de la página del asistente: teclas, letras y puntero.
use super::{pics, Piece, PIECE};
use crate::{
    clips,
    desk::{Key, Reply, Touch},
    panel::{Page, Press},
    recovery,
    voice::Phase,
    Ui,
};
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

/// Letras que se pegan como parte de la pregunta. Más largo va aparte, como un texto para trabajar.
const SHORT: usize = 4000;

impl Ui {
    /// Si ya se atendió, o si falta convertirla en una letra. Nada si es del panel, como cuando hay
    /// un botón elegido con Tab.
    pub fn mind_key(&mut self, msg: &MSG) -> Option<bool> {
        let down = |k: u16| unsafe { GetKeyState(k as i32) } < 0;
        if msg.message == WM_KEYDOWN {
            if self.panel.keyboard.is_some() {
                return None;
            }
            let key = Key {
                code: msg.wParam as u16,
                shift: down(VK_SHIFT),
                ctrl: down(VK_CONTROL) && !down(VK_MENU),
            };
            if let Some(done) = self.mind_spoken(&key) {
                return done;
            }
            let tall = self.panel.height;
            let finding = self.panel.talk.over.is_some();
            match self.panel.talk.key(key, tall) {
                Press::Pass => return None,
                Press::Letter => return Some(false),
                Press::Scroll(by) => {
                    self.panel.scroll_by(by);
                    self.panel()
                }
                // Mantener Enter no vuelve a preguntar.
                Press::Do(_) if msg.lParam & 1 << 30 != 0 => {}
                Press::Do(what) => self.think(what),
                Press::Reply(r) => {
                    self.field_reply(r);
                    if finding {
                        self.mind_found()
                    }
                }
            }
            return Some(true);
        }
        if msg.message != WM_CHAR {
            return None;
        }
        let unit = msg.wParam as u16;
        let units = match (unit, self.mind.high.take()) {
            (0xd800..=0xdbff, _) => {
                self.mind.high = Some(unit);
                return Some(true);
            }
            (0xdc00..=0xdfff, Some(high)) => vec![high, unit],
            _ => vec![unit],
        };
        let letter = char::decode_utf16(units).next().and_then(|c| c.ok());
        if let Some(c) = letter.filter(|c| !c.is_control()) {
            // El espacio pulsa el botón elegido; cualquier otra letra vuelve al campo.
            if c == ' ' && self.panel.keyboard.is_some() {
                return None;
            }
            self.panel.keyboard = None;
            self.panel.talk.insert(c.encode_utf8(&mut [0; 4]));
            if self.panel.talk.over.is_some() {
                self.mind_found()
            }
            self.panel()
        }
        Some(true)
    }
    /// Cambió lo que se busca entre los modelos o las conversaciones.
    fn mind_found(&mut self) {
        self.panel.talk.rewind();
        self.mind_list();
        self.panel()
    }
    fn field_reply(&mut self, r: Reply) {
        let popup = self.popup;
        let talk = &mut self.panel.talk;
        match r {
            Reply::None => return,
            Reply::Copy(text) if !text.is_empty() => {
                recovery::copy(popup, &text);
            }
            // Si no se pudo copiar, tampoco se borra.
            Reply::Cut(text) if !text.is_empty() && recovery::copy(popup, &text) => {
                talk.own().cut();
            }
            Reply::Paste => match clips::paste(popup).map(|t| t.replace("\r\n", "\n")) {
                Some(t) if t.chars().count() > SHORT && talk.over.is_none() => {
                    talk.bring(Piece::new(None, t))
                }
                Some(t) => talk.insert(&t),
                None if pics::copied() && talk.over.is_none() => {
                    return self.mind_take(|ui| pics::paste(ui.popup, ui.dock as isize))
                }
                None => talk.status = tr!("No hay texto copiado").into(),
            },
            _ => {}
        }
        self.panel()
    }
    /// Con la voz en marcha, Enter manda lo dicho y Escape lo descarta. Escribir es dejar de hablar.
    fn mind_spoken(&mut self, key: &Key) -> Option<Option<bool>> {
        let show = &self.voice.show;
        let (on, big) = (show.phase != Phase::Off, show.big());
        match key.code {
            VK_ESCAPE if on || big => self.voice_hush(),
            VK_RETURN if show.hearing() => self.voice_talk(),
            VK_TAB => return None,
            _ if big => {
                self.voice_hush();
                return None;
            }
            _ => return None,
        }
        Some(Some(true))
    }
    pub fn mind_touch(&mut self, what: Touch, at: (i32, i32)) -> bool {
        if !self.on_page(Page::Mind) || !self.panel.talk.touch(&self.card, what, at) {
            return false;
        }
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
        self.panel();
        true
    }
}
impl Piece {
    /// Un texto para trabajar, si entra.
    pub fn new(file: Option<String>, text: String) -> Result<Self, String> {
        if text.trim().is_empty() {
            Err(if file.is_some() {
                tr!("El archivo está vacío")
            } else {
                tr!("No hay texto copiado")
            }
            .into())
        } else if text.chars().count() > PIECE {
            Err(say!(
                "Es demasiado largo: hasta {PIECE} letras",
                "It’s too long: up to {PIECE} characters"
            ))
        } else {
            Ok(Self { file, text })
        }
    }
}
