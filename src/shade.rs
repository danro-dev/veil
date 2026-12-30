//! Sombra de las superficies. Va en una ventana propia que deja pasar los clics: dibujada dentro
//! del dock, su halo se quedaría con los clics de la aplicación de abajo.
//!
//! El interior queda vacío. El cristal desenfoca lo que tiene detrás y una sombra entera lo ensuciaría.
use crate::{glass::Shape, overlay, Canvas};
use std::{cell::RefCell, collections::HashMap};
use windows_sys::Win32::{
    Foundation::HWND, UI::HiDpi::GetDpiForWindow, UI::WindowsAndMessaging::*,
};

struct Shade {
    hwnd: HWND,
    canvas: Canvas,
    /// Las cuatro esquinas y de qué son. Un cambio de largo, como al ampliar iconos, no las repite.
    corners: (Canvas, [i32; 5]),
    /// Ancho, alto, radio y fuerza de lo que está dibujado.
    form: [i32; 4],
    /// Dónde está su ventana, y en qué parte del lienzo quedó la sombra.
    seat: [i32; 2],
    inside: [i32; 4],
    /// Lo que cambió del lienzo y falta llevar a la pantalla.
    dirty: Vec<[i32; 4]>,
    /// Con cuánta opacidad se llevó entera. `None` si hay que llevarla de nuevo.
    alpha: Option<u8>,
    shown: bool,
}
impl Drop for Shade {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
#[derive(Default)]
struct State {
    /// Opacidad del borde de la sombra, de 0 a 255.
    strength: i32,
    list: HashMap<usize, Shade>,
}
thread_local! {static STATE: RefCell<State> = RefCell::default();}

/// Cambia la fuerza. Con 0, o con contraste alto, no queda ninguna ventana.
pub fn refresh(strength: f32) {
    let strength = if crate::Theme::contrast() {
        0.
    } else {
        strength
    };
    STATE.with_borrow_mut(|s| {
        s.strength = (strength.clamp(0., 1.) * 230.) as i32;
        if s.strength == 0 {
            s.list.clear()
        }
    })
}
/// Desenfoque y caída para una escala de monitor.
fn spread(scale: f32) -> (i32, i32) {
    // Larga y suave: levanta la superficie sin dibujarle un contorno negro.
    ((34. * scale).round() as i32, (10. * scale).round() as i32)
}
/// Pinta solo el anillo que rodea a la silueta. Devuelve su posición dentro del lienzo.
pub fn ring(b: &Canvas, [w, h]: [i32; 2], r: i32, strength: i32, scale: f32) -> [i32; 2] {
    let (blur, drop) = spread(scale);
    b.clear();
    b.shadow([blur, blur + drop, w, h], r, blur, (strength as u32) << 24);
    b.hollow([blur, blur, w, h], r);
    [blur, blur]
}
/// Un anillo de la misma medida o, donde sobra lugar, apenas más grande que sus esquinas.
/// Estirarlo da la sombra de cualquier silueta más larga.
fn corners([w, h]: [i32; 2], r: i32, strength: i32, scale: f32) -> Canvas {
    let (blur, drop) = spread(scale);
    let most = 2 * (r + blur) + 4;
    let (w, h) = (w.min(most), h.min(most));
    let b = Canvas::new(w + blur * 2, h + blur * 2 + drop);
    ring(&b, [w, h], r, strength, scale);
    b
}
/// Lo que cambia entre dos sombras del mismo grosor y distinto largo: las dos puntas. Llevar la
/// sombra entera en cada cuadro de la ampliación costaba más que dibujar el dock.
fn strips(old: [i32; 4], new: [i32; 4], cap: [i32; 2]) -> Option<Vec<[i32; 4]>> {
    let (long, side) = match () {
        _ if (old[1], old[3]) == (new[1], new[3]) => (0, 1),
        _ if (old[0], old[2]) == (new[0], new[2]) => (1, 0),
        _ => return None,
    };
    let (a, b) = (old[long], new[long]);
    let (end_a, end_b) = (a + old[long + 2], b + new[long + 2]);
    let first = [a.min(b), a.max(b) + cap[long]];
    let last = [end_a.min(end_b) - cap[long], end_a.max(end_b)];
    let ends = if first[1] >= last[0] {
        vec![[first[0], last[1]]]
    } else {
        vec![first, last]
    };
    let part = |[from, to]: [i32; 2]| {
        let mut out = new;
        (out[long], out[long + 2]) = (from, to - from);
        (out[side], out[side + 2]) = (new[side], new[side + 2]);
        out
    };
    Some(ends.into_iter().map(part).collect())
}
/// Lugar de sobra que se reserva en el sentido en que una sombra cambia de largo.
const ROOM: i32 = 256;
/// Prepara la sombra de una silueta. Devuelve la ventana y dónde va, para moverla con las demás.
pub fn place(over: HWND, area: [i32; 4], part: [i32; 4], shape: Shape) -> Option<(HWND, [i32; 2])> {
    STATE.with_borrow_mut(|s| {
        let key = over as usize;
        let Shape::Round(r) = shape else {
            s.list.remove(&key);
            return None;
        };
        if s.strength == 0 || part[2] < 2 || part[3] < 2 {
            return None;
        }
        let scale = (unsafe { GetDpiForWindow(over) }.max(96)) as f32 / 96.;
        let (blur, drop) = spread(scale);
        let size = [part[2] + blur * 2, part[3] + blur * 2 + drop];
        let shade = s.list.entry(key).or_insert_with(|| Shade {
            hwnd: overlay(tr!("VEIL · Sombra")),
            canvas: Canvas::new(size[0], size[1]),
            corners: (Canvas::new(1, 1), [-1; 5]),
            form: [0; 4],
            seat: [0; 2],
            inside: [0; 4],
            dirty: vec![],
            alpha: None,
            shown: false,
        });
        let form = [part[2], part[3], r, s.strength];
        let at = [area[0] + part[0] - blur, area[1] + part[1] - blur];
        if shade.form != form {
            let most = 2 * (r + blur) + 4;
            let (w, h) = (part[2].min(most), part[3].min(most));
            let kind = [w, h, r, s.strength, (scale * 96.) as i32];
            let same = shade.corners.1 == kind;
            if !same {
                shade.corners = (corners([w, h], r, s.strength, scale), kind)
            }
            shade.fit(at, size, same);
            shade.form = form
        }
        let seat = [at[0] - shade.inside[0], at[1] - shade.inside[1]];
        if shade.seat != seat {
            shade.seat = seat;
            // Presentar vuelve a decir la posición.
            shade.alpha = None
        }
        Some((shade.hwnd, seat))
    })
}
/// Lleva el dibujo a la pantalla si cambió algo. `below` es la ventana que tiene justo encima.
pub fn present(over: HWND, below: HWND, alpha: u8) {
    STATE.with_borrow_mut(|s| {
        let Some(shade) = s.list.get_mut(&(over as usize)) else {
            return;
        };
        if shade.alpha != Some(alpha) {
            shade.alpha = Some(alpha);
            shade.dirty.clear();
            let [x, y] = shade.seat;
            shade.canvas.present(shade.hwnd, x, y, alpha)
        }
        for part in shade.dirty.drain(..) {
            shade
                .canvas
                .present_part(shade.hwnd, shade.seat, part, alpha)
        }
        let visible = unsafe { IsWindowVisible(over) } != 0;
        shade.set_shown(below, visible)
    })
}
impl Shade {
    /// Dibuja la sombra en su lienzo. Si solo cambió de largo y entra donde está, toca las puntas
    /// y la ventana no se mueve.
    fn fit(&mut self, at: [i32; 2], size: [i32; 2], same: bool) {
        let corners = &self.corners.0;
        let all = [self.canvas.w, self.canvas.h];
        let start = [at[0] - self.seat[0], at[1] - self.seat[1]];
        let inside = [start[0], start[1], size[0], size[1]];
        let fits = |i: usize| {
            start[i] >= 0 && start[i] + size[i] <= all[i] && all[i] <= size[i] * 2 + ROOM
        };
        if same && fits(0) && fits(1) {
            if let Some(parts) = strips(self.inside, inside, [corners.w / 2, corners.h / 2]) {
                for part in &parts {
                    self.canvas.stretch(corners, inside, *part)
                }
                self.dirty.extend(parts);
                self.inside = inside;
                return;
            }
        }
        // La primera vez va justa: la mayoría de las sombras no cambia nunca.
        let room = [0, 1].map(|i| {
            let grows = same && self.inside[i + 2] != size[i];
            if grows {
                ROOM
            } else {
                0
            }
        });
        let [w, h] = [size[0] + room[0], size[1] + room[1]];
        if all != [w, h] {
            self.canvas = Canvas::new(w, h)
        }
        self.inside = [room[0] / 2, room[1] / 2, size[0], size[1]];
        self.canvas.stretch(corners, self.inside, [0, 0, w, h]);
        self.alpha = None
    }
    fn set_shown(&mut self, below: HWND, show: bool) {
        if self.shown != show {
            self.shown = show;
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            let flags = flags | if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            unsafe {
                SetWindowPos(self.hwnd, below, 0, 0, 0, 0, flags);
            }
        }
    }
}
/// Acompaña a su ventana al mostrarse u ocultarse.
pub fn show(over: HWND, below: HWND, show: bool) {
    STATE.with_borrow_mut(|s| {
        if let Some(shade) = s.list.get_mut(&(over as usize)) {
            shade.set_shown(below, show)
        }
    })
}
pub fn restack(over: HWND, below: HWND) {
    STATE.with_borrow(|s| {
        if let Some(shade) = s.list.get(&(over as usize)) {
            unsafe {
                let keep = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
                SetWindowPos(shade.hwnd, below, 0, 0, 0, 0, keep);
            }
        }
    })
}
pub fn forget(over: HWND) {
    STATE.with_borrow_mut(|s| s.list.remove(&(over as usize)));
}
/// Cada sombra con la ventana que acompaña, para las comprobaciones.
#[cfg(debug_assertions)]
pub fn owners() -> Vec<(isize, isize)> {
    let pair = |(over, shade): (&usize, &Shade)| (shade.hwnd as isize, *over as isize);
    STATE.with_borrow(|s| s.list.iter().map(pair).collect())
}
#[test]
fn stretched_shadow_is_the_same() {
    crate::draw::init();
    for (r, scale) in [(22, 1.), (0, 1.25), (31, 1.5)] {
        let (blur, drop) = spread(scale);
        for (w, h) in [(700, 71), (1401, 180), (71, 603), (90, 91)] {
            let small = corners([w, h], r, 200, scale);
            let size = [w + blur * 2, h + blur * 2 + drop];
            let (a, b) = (Canvas::new(size[0], size[1]), Canvas::new(size[0], size[1]));
            ring(&a, [w, h], r, 200, scale);
            let all = [0, 0, size[0], size[1]];
            b.stretch(&small, all, all);
            let (a, b) = (a.snapshot(), b.snapshot());
            let worst = a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(worst < Some(4), "{r} {scale} {w}×{h}: {worst:?}");
        }
    }
}
/// Tocar solo las puntas deja lo mismo que dibujarla entera, a lo ancho y a lo alto.
#[test]
fn only_the_ends_change() {
    crate::draw::init();
    let (r, scale) = (22, 1.25);
    let (blur, drop) = spread(scale);
    for tall in [false, true] {
        let shape = |long: i32| if tall { [71, long] } else { [long, 71] };
        let small = corners(shape(700), r, 200, scale);
        let area = |from: i32, long: i32| {
            let [w, h] = shape(long);
            let [x, y] = if tall { [0, from] } else { [from, 0] };
            [x, y, w + blur * 2, h + blur * 2 + drop]
        };
        let [_, _, w, h] = area(0, 1000);
        let (part, whole) = (Canvas::new(w, h), Canvas::new(w, h));
        let mut old = area(100, 700);
        part.stretch(&small, old, [0, 0, w, h]);
        let mut touched = 0;
        for (from, long) in [
            (90, 721),
            (40, 830),
            (61, 777),
            (0, 1000),
            (100, 700),
            (300, 260),
        ] {
            let new = area(from, long);
            for p in strips(old, new, [small.w / 2, small.h / 2]).unwrap() {
                part.stretch(&small, new, p);
                touched += p[2] * p[3]
            }
            whole.stretch(&small, new, [0, 0, w, h]);
            assert!(part.snapshot() == whole.snapshot(), "{tall} {from} {long}");
            old = new
        }
        assert!(touched < w * h * 6 / 2, "se toca de más: {touched}");
    }
    // Si cambia de grosor hay que dibujarla entera.
    assert_eq!(strips([0, 0, 700, 90], [0, 0, 710, 95], [60, 60]), None);
}
#[test]
fn shadow_leaves_the_inside_empty() {
    crate::draw::init();
    for (w, h, r, scale) in [(300, 60, 22, 1.), (300, 60, 0, 1.25), (200, 200, 100, 1.5)] {
        let (blur, drop) = spread(scale);
        let b = Canvas::new(w + blur * 2, h + blur * 2 + drop);
        let [x, y] = ring(&b, [w, h], r, 230, scale);
        for (dx, dy) in [(w / 2, h / 2), (w / 2, 1), (w / 2, h - 2), (w - 2, h / 2)] {
            assert_eq!(b.pixel(x + dx, y + dy), 0, "{w} {r} {dx} {dy}");
        }
        assert!(b.pixel(x + w / 2, y + h + 2) >> 24 > 60);
        assert!(b.pixel(x - 2, y + h / 2) >> 24 > 20);
        assert_eq!(b.pixel(x + w / 2, b.h - 1), 0);
    }
}
