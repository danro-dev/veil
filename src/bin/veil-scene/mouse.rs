//! Qué del ratón le llega a la página. Lo decide la persona, y lo que haya debajo del puntero.
use crate::scene::Reach;
use std::time::Duration;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Cada cuánto se cuenta el puntero sobre el escritorio, y cuánto más espaciado sobre una ventana.
pub const NEAR: Duration = Duration::from_millis(16);
pub const AWAY: Duration = Duration::from_millis(34);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Left,
    Right,
}
impl Button {
    /// Cómo figura entre las teclas apretadas.
    pub fn key(self) -> i32 {
        match self {
            Self::Left => COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON.0,
            Self::Right => COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON.0,
        }
    }
}
/// Algo que se hizo con el ratón. La rueda trae cuánto giró.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Move,
    Down(Button),
    Up(Button),
    Wheel(i16),
    Tilt(i16),
}
impl Act {
    /// Cómo se llama en el navegador, y su dato.
    pub fn event(self) -> (COREWEBVIEW2_MOUSE_EVENT_KIND, u32) {
        let turn = |n: i16| i32::from(n) as u32;
        match self {
            Self::Move => (COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE, 0),
            Self::Down(Button::Left) => (COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN, 0),
            Self::Down(Button::Right) => (COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN, 0),
            Self::Up(Button::Left) => (COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP, 0),
            Self::Up(Button::Right) => (COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP, 0),
            Self::Wheel(n) => (COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL, turn(n)),
            Self::Tilt(n) => (COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL, turn(n)),
        }
    }
    /// Lo que trae un aviso crudo de Windows. Vacío es que solo se movió. Los botones vienen como están
    /// en el ratón: con `swapped`, la persona los tiene al revés.
    pub fn raw(flags: u16, data: u16, swapped: bool) -> Vec<Self> {
        let flags = u32::from(flags);
        let (main, other) = match swapped {
            false => (Button::Left, Button::Right),
            true => (Button::Right, Button::Left),
        };
        [
            (RI_MOUSE_LEFT_BUTTON_DOWN, Self::Down(main)),
            (RI_MOUSE_LEFT_BUTTON_UP, Self::Up(main)),
            (RI_MOUSE_RIGHT_BUTTON_DOWN, Self::Down(other)),
            (RI_MOUSE_RIGHT_BUTTON_UP, Self::Up(other)),
            (RI_MOUSE_WHEEL, Self::Wheel(data as i16)),
            (RI_MOUSE_HWHEEL, Self::Tilt(data as i16)),
        ]
        .into_iter()
        .filter(|a| flags & a.0 != 0)
        .map(|a| a.1)
        .collect()
    }
    /// Uno de prueba, por su nombre.
    pub fn parse(text: &str, turn: i16) -> Option<Self> {
        Some(match text {
            "mueve" => Self::Move,
            "aprieta" => Self::Down(Button::Left),
            "suelta" => Self::Up(Button::Left),
            "aprieta-derecho" => Self::Down(Button::Right),
            "suelta-derecho" => Self::Up(Button::Right),
            "rueda" => Self::Wheel(turn),
            _ => return None,
        })
    }
}
/// Lo que eligió la persona para esta escena.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rules {
    pub reach: Reach,
    /// Mirar el puntero también sobre las ventanas: la posición y nada más.
    pub beyond: bool,
}
impl Rules {
    /// `bare` es que debajo está el escritorio vacío. `held`, que ese botón se apretó en la página: lo
    /// que empezó ahí termina ahí, para que no le quede un botón trabado.
    pub fn lets(self, act: Act, bare: bool, held: bool) -> bool {
        match act {
            Act::Move => held || self.reach > Reach::Still && (bare || self.beyond),
            Act::Up(_) => held,
            Act::Down(_) | Act::Wheel(_) | Act::Tilt(_) => self.reach == Reach::Clicks && bare,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_passes() {
        let click = Act::Down(Button::Left);
        let all = [Act::Move, click, Act::Wheel(120)];
        let rules = |reach, beyond| Rules { reach, beyond };
        let pass = |r: Rules, bare| all.map(|a| r.lets(a, bare, false));
        assert_eq!(pass(rules(Reach::Still, true), true), [false; 3]);
        assert_eq!(pass(rules(Reach::Mouse, false), true), [true, false, false]);
        assert_eq!(pass(rules(Reach::Clicks, false), true), [true; 3]);
        // Sobre una ventana o un icono, como mucho la posición.
        assert_eq!(pass(rules(Reach::Clicks, false), false), [false; 3]);
        for reach in [Reach::Mouse, Reach::Clicks] {
            assert_eq!(pass(rules(reach, true), false), [true, false, false])
        }
        // Un arrastre que salió del escritorio termina en la página, y otro botón no.
        let up = Act::Up(Button::Left);
        assert!(rules(Reach::Clicks, false).lets(up, false, true));
        assert!(rules(Reach::Clicks, false).lets(Act::Move, false, true));
        assert!(!rules(Reach::Clicks, true).lets(up, true, false));
    }
    #[test]
    fn what_windows_says() {
        assert!(Act::raw(0, 0, false).is_empty());
        assert_eq!(Act::raw(1, 0, false), [Act::Down(Button::Left)]);
        assert_eq!(Act::raw(1, 0, true), [Act::Down(Button::Right)]);
        // Varias cosas en un mismo aviso, en orden.
        assert_eq!(
            Act::raw(2 | 4, 0, false),
            [Act::Up(Button::Left), Act::Down(Button::Right)]
        );
        assert_eq!(Act::raw(0x400, -120i16 as u16, false), [Act::Wheel(-120)]);
        assert_eq!(Act::Wheel(-120).event().1 as i32, -120);
        // El botón del medio no se cuenta.
        assert!(Act::raw(0x10, 0, false).is_empty());
    }
}
