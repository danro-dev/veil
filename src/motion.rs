//! Entradas y salidas cortas. Se pueden invertir a mitad de camino sin saltos.
use crate::theme::Config;

/// La salida es más breve: quien cierra ya terminó de mirar.
const ENTER: f32 = 0.17;
const EXIT: f32 = 0.11;

#[derive(Default)]
pub struct Presence {
    shown: bool,
    t: f32,
}
impl Presence {
    /// Quieta, a la vista o no.
    pub fn new(shown: bool) -> Self {
        let mut new = Self::default();
        new.set(shown, false);
        new
    }
    pub fn set(&mut self, shown: bool, animate: bool) {
        self.shown = shown;
        if !animate {
            self.t = if shown { 1. } else { 0. }
        }
    }
    pub fn restart(&mut self, animate: bool) {
        self.t = 0.;
        self.set(true, animate)
    }
    pub fn moving(&self) -> bool {
        self.t != if self.shown { 1. } else { 0. }
    }
    /// Avanza y devuelve si hay que volver a presentar la superficie.
    pub fn tick(&mut self, dt: f32) -> bool {
        let before = self.moving();
        self.t = if self.shown {
            (self.t + dt / ENTER).min(1.)
        } else {
            (self.t - dt / EXIT).max(0.)
        };
        before
    }
    pub fn gone(&self) -> bool {
        !self.shown && self.t == 0.
    }
    pub fn amount(&self) -> f32 {
        self.ease()
    }
    fn ease(&self) -> f32 {
        1. - (1. - self.t).powi(3)
    }
    pub fn alpha(&self) -> u8 {
        (self.ease() * 255.).round() as u8
    }
    /// Lo que falta recorrer de una distancia en píxeles.
    pub fn offset(&self, distance: i32) -> i32 {
        ((1. - self.ease()) * distance as f32).round() as i32
    }
}
/// Respeta `motion` y la preferencia de animaciones de Windows.
pub fn allowed(c: &Config) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let mut on = 1i32;
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut on as *mut i32).cast(),
            0,
        )
    };
    c.motion && (read == 0 || on != 0)
}
#[test]
fn enter_and_reverse() {
    let mut p = Presence::default();
    assert!(p.gone() && !p.moving());
    p.set(true, true);
    let mut last = p.offset(100);
    assert_eq!((last, p.alpha()), (100, 0));
    for _ in 0..4 {
        assert!(p.tick(0.016));
        assert!(p.offset(100) < last);
        last = p.offset(100);
    }
    // Invertir conserva la posición y nunca retrocede de golpe.
    p.set(false, true);
    assert_eq!(p.offset(100), last);
    p.tick(0.016);
    assert!(p.offset(100) > last && !p.gone());
    for _ in 0..10 {
        p.tick(0.016);
    }
    assert!(p.gone() && !p.tick(0.016));
}
#[test]
fn no_motion_is_immediate() {
    let mut p = Presence::default();
    p.set(true, false);
    assert_eq!((p.alpha(), p.offset(40), p.moving()), (255, 0, false));
    p.set(false, false);
    assert!(p.gone());
}
