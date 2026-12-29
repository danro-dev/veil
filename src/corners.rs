//! Esquinas activas: llevar el puntero a una esquina y esperar un momento hace algo.
//! Sin ganchos del ratón: se mira dónde está, y solo si alguna esquina tiene algo puesto.
use crate::{catalog, cursor, displays, paths, Config, Ui};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON},
        WindowsAndMessaging::{KillTimer, SetTimer},
    },
};

pub const TICK: usize = 23;
/// Pasar por la esquina camino a otra cosa no cuenta.
const WAIT: Duration = Duration::from_millis(200);
const NEAR: i32 = 3;
pub const NAMES: [&str; 4] = [
    "Arriba a la izquierda",
    "Arriba a la derecha",
    "Abajo a la izquierda",
    "Abajo a la derecha",
];

/// Identificadores del catálogo. Vacío es nada.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Corners {
    pub top_left: String,
    pub top_right: String,
    pub bottom_left: String,
    pub bottom_right: String,
}
impl Corners {
    pub fn all(&self) -> [&String; 4] {
        [
            &self.top_left,
            &self.top_right,
            &self.bottom_left,
            &self.bottom_right,
        ]
    }
    pub fn put(&mut self, i: usize, id: String) {
        let list = [
            &mut self.top_left,
            &mut self.top_right,
            &mut self.bottom_left,
            &mut self.bottom_right,
        ];
        if let Some(own) = list.into_iter().nth(i) {
            *own = id
        }
    }
    pub fn valid(&self) -> bool {
        let known = |id: &String| id.is_empty() || catalog::find(id).is_some();
        self.all().into_iter().all(known)
    }
    fn any(&self) -> bool {
        self.all().iter().any(|id| !id.is_empty())
    }
}
/// Esquina donde está el puntero. Las que dan a otra pantalla no cuentan: por ahí se pasa.
fn corner(p: POINT, screens: &[RECT]) -> Option<usize> {
    let inside =
        |r: &RECT, x: i32, y: i32| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y);
    let r = screens.iter().find(|r| inside(r, p.x, p.y))?;
    let left = p.x - r.left < NEAR;
    let top = p.y - r.top < NEAR;
    if !(left || r.right - p.x <= NEAR) || !(top || r.bottom - p.y <= NEAR) {
        return None;
    }
    let (x, side) = if left {
        (r.left, r.left - 1)
    } else {
        (r.right - 1, r.right)
    };
    let (y, end) = if top {
        (r.top, r.top - 1)
    } else {
        (r.bottom - 1, r.bottom)
    };
    let crossed = [(side, y), (x, end), (side, end)];
    let open = crossed
        .iter()
        .any(|(x, y)| screens.iter().any(|r| inside(r, *x, *y)));
    (!open).then_some(usize::from(!left) + 2 * usize::from(!top))
}
#[derive(Default)]
pub struct Waiting {
    at: Option<(usize, Instant)>,
    done: bool,
}
impl Waiting {
    /// Devuelve la esquina cuando se cumplió la espera. Una vez: hay que salir para repetir.
    fn step(&mut self, at: Option<usize>, busy: bool, now: Instant) -> Option<usize> {
        let Some(i) = at else {
            *self = Self::default();
            return None;
        };
        let since = match self.at {
            Some((own, since)) if own == i && !busy => since,
            _ => {
                // Arrastrando algo la espera no corre.
                self.at = Some((i, now));
                now
            }
        };
        if self.done || busy || now.duration_since(since) < WAIT {
            return None;
        }
        self.done = true;
        Some(i)
    }
}
impl Ui {
    /// El reloj corre solo si hay alguna esquina en uso.
    pub fn watch_corners(&mut self) {
        let on = self.c.corners.any() && !self.quiet.on();
        self.corner = Waiting::default();
        unsafe {
            if on {
                SetTimer(self.dock, TICK, 100, None);
            } else {
                KillTimer(self.dock, TICK);
            }
        }
    }
    pub fn corner_tick(&mut self) {
        let screens: Vec<_> = displays().iter().map(|d| d.bounds).collect();
        let at = corner(cursor(), &screens);
        let held = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .into_iter()
            .any(|k| unsafe { GetAsyncKeyState(k.into()) } < 0);
        let busy = held && !paths::isolated() || self.full || self.rest.open();
        let Some(i) = self.corner.step(at, busy, Instant::now()) else {
            return;
        };
        if let Some(a) = catalog::action(self.c.corners.all()[i]) {
            self.action(a)
        }
    }
    pub fn corner_picked(&mut self, i: usize, id: String) {
        let mut c: Config = self.c.clone();
        c.corners.put(i, id);
        self.save(c)
    }
}
#[cfg(test)]
mod test {
    use super::*;
    fn screen(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }
    #[test]
    fn only_outer_corners() {
        let at = |x, y, screens: &[RECT]| corner(POINT { x, y }, screens);
        let one = [screen(0, 0, 1920, 1080)];
        for (x, y, i) in [
            (0, 0, Some(0)),
            (1919, 0, Some(1)),
            (0, 1079, Some(2)),
            (1919, 1079, Some(3)),
            (2, 2, Some(0)),
            (3, 0, None),
            (960, 0, None),
            (0, 500, None),
        ] {
            assert_eq!(at(x, y, &one), i, "{x},{y}")
        }
        // Otra pantalla al lado: por ahí el puntero sigue de largo.
        let two = [one[0], screen(1920, 0, 3840, 1080)];
        assert_eq!(at(1919, 0, &two), None);
        assert_eq!(at(1920, 0, &two), None);
        assert_eq!((at(0, 0, &two), at(3839, 0, &two)), (Some(0), Some(1)))
    }
    #[test]
    fn waits_once_and_never_while_dragging() {
        let mut w = Waiting::default();
        let start = Instant::now();
        let ms = |n| start + Duration::from_millis(n);
        assert_eq!(w.step(Some(1), false, start), None);
        assert_eq!(w.step(Some(1), false, ms(199)), None);
        assert_eq!(w.step(Some(1), false, ms(200)), Some(1));
        assert_eq!(w.step(Some(1), false, ms(900)), None);
        assert_eq!(w.step(None, false, ms(1000)), None);
        // Con el botón apretado se vuelve a empezar al soltar.
        assert_eq!(w.step(Some(0), true, ms(1100)), None);
        assert_eq!(w.step(Some(0), true, ms(1900)), None);
        assert_eq!(w.step(Some(0), false, ms(2000)), None);
        assert_eq!(w.step(Some(0), false, ms(2100)), Some(0))
    }
    #[test]
    fn known_actions_only() {
        let mut c = Corners::default();
        assert!(c.valid() && !c.any());
        c.put(3, "reposo.abrir".into());
        assert!(c.valid() && c.any() && c.bottom_right == "reposo.abrir");
        c.put(0, "algo.raro".into());
        assert!(!c.valid())
    }
}
