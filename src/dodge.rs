//! Cuándo se aparta el dock. No llama a Windows: se prueba con tiempos y rectángulos.
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::RECT;

/// Lo observado en una comprobación.
#[derive(Clone, Copy, Default)]
pub struct Scene {
    /// Juego, video o presentación a pantalla completa.
    pub full: bool,
    /// Una ventana ocupa el sitio del dock y la preferencia permite ocultarlo.
    pub covered: bool,
    /// El puntero está en el borde que lo hace volver.
    pub edge: bool,
    /// Del otro lado del borde sigue otra pantalla: el puntero lo cruza sin querer.
    pub shared: bool,
    /// Hay un botón pulsado: puede ser una selección o un cambio de tamaño.
    pub dragging: bool,
    /// El dock está en uso: puntero encima, miniaturas, reordenado o panel abierto.
    pub used: bool,
}
#[derive(Default)]
pub struct Dodge {
    hidden: bool,
    since: Option<Instant>,
    deadline: Option<Instant>,
}
impl Dodge {
    pub fn pending(&self) -> Option<u32> {
        self.deadline.map(|d| {
            d.saturating_duration_since(Instant::now())
                .as_millis()
                .max(1) as u32
        })
    }
    pub fn hidden(&self) -> bool {
        self.hidden
    }
    /// Devuelve si el dock tiene que cambiar ahora. Un motivo pasajero no lo mueve.
    pub fn step(&mut self, s: Scene, now: Instant) -> bool {
        self.deadline = None;
        let hide = s.full || s.covered && !s.edge && !s.used;
        if hide == self.hidden {
            self.since = None;
            return false;
        }
        let wait = if s.full || s.used {
            0
        } else if hide {
            220
        } else if s.covered && (s.dragging || s.shared) {
            // Arrastrar algo hasta el dock sigue siendo posible, con intención.
            450
        } else {
            100
        };
        let since = *self.since.get_or_insert(now);
        if now.duration_since(since) < Duration::from_millis(wait) {
            self.deadline = Some(since + Duration::from_millis(wait));
            return false;
        }
        self.hidden = hide;
        self.since = None;
        true
    }
}
/// Si la ventana invade el dock. Rozarlo unos píxeles no cuenta.
pub fn covers(dock: &RECT, win: &RECT, slack: i32) -> bool {
    win.left.max(dock.left) + slack < win.right.min(dock.right)
        && win.top.max(dock.top) + slack < win.bottom.min(dock.bottom)
}
#[cfg(test)]
fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}
#[test]
fn only_real_overlap_counts() {
    let dock = rect(400, 1000, 1500, 1070);
    for (win, expected) in [
        (rect(0, 28, 1920, 1080), true),
        (rect(0, 28, 960, 1080), true),
        (rect(600, 200, 1200, 1030), true),
        // Encima del dock, a un lado, en otra pantalla o apenas tocándolo.
        (rect(600, 200, 1200, 990), false),
        (rect(0, 600, 390, 1080), false),
        (rect(1920, 0, 3840, 1080), false),
        (rect(600, 200, 1200, 1003), false),
    ] {
        assert_eq!(covers(&dock, &win, 5), expected, "{}", win.bottom);
    }
}
#[cfg(test)]
struct Clock(Dodge, Instant);
#[cfg(test)]
impl Clock {
    /// Mantiene la escena y devuelve a los cuántos milisegundos cambió el dock.
    fn hold(&mut self, s: Scene, ms: u64) -> Option<u64> {
        let mut changed = None;
        for at in (0..ms).step_by(10) {
            if self.0.step(s, self.1 + Duration::from_millis(at)) {
                assert!(changed.is_none(), "parpadeo");
                changed = Some(at)
            }
        }
        self.1 += Duration::from_millis(ms);
        changed
    }
}
#[test]
fn hides_and_returns_without_flicker() {
    let mut c = Clock(Dodge::default(), Instant::now());
    let free = Scene::default();
    let covered = Scene {
        covered: true,
        ..free
    };
    let edge = Scene {
        edge: true,
        ..covered
    };
    let used = Scene {
        used: true,
        ..covered
    };
    // Una ventana que solo pasa por delante no lo mueve.
    assert_eq!(c.hold(covered, 150), None);
    assert_eq!(c.hold(free, 50), None);
    assert_eq!(c.hold(covered, 1000), Some(220));
    // Rozar el borde tampoco; quedarse en él, sí.
    assert_eq!(c.hold(edge, 60), None);
    assert_eq!(c.hold(covered, 50), None);
    assert_eq!(c.hold(edge, 400), Some(100));
    // Mientras se usa permanece, y se aparta al terminar.
    assert_eq!(c.hold(used, 3000), None);
    assert_eq!(c.hold(covered, 1000), Some(220));
    // Con un botón pulsado hace falta insistir.
    let dragging = Scene {
        dragging: true,
        ..edge
    };
    assert_eq!(c.hold(dragging, 300), None);
    assert_eq!(c.hold(covered, 20), None);
    assert_eq!(c.hold(dragging, 1000), Some(450));
    assert_eq!(c.hold(covered, 1000), Some(220));
    // Y en un borde que da a otra pantalla, también.
    let shared = Scene {
        shared: true,
        ..edge
    };
    assert_eq!(c.hold(shared, 1000), Some(450));
    // Al quedar libre el sitio vuelve solo.
    c.hold(covered, 1000);
    assert_eq!(c.hold(free, 500), Some(100));
    assert!(!c.0.hidden());
}
#[test]
fn full_screen_wins_at_once() {
    let mut c = Clock(Dodge::default(), Instant::now());
    let full = Scene {
        full: true,
        edge: true,
        used: true,
        ..Default::default()
    };
    assert_eq!(c.hold(full, 1000), Some(0));
    assert_eq!(c.hold(Scene::default(), 500), Some(100));
}
