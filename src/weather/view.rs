//! El clima sobre un lienzo de VEIL.
use super::{draw, Moment, Sky};
use crate::{
    desk::craft::{Film, Slab},
    draw::Canvas,
    Theme,
};
use std::{cell::RefCell, collections::HashMap};

pub use super::scene::Scene;

thread_local! {
    static ICONS: RefCell<HashMap<(Sky, bool, i32, bool), Film>> = RefCell::default();
}
/// La figura de un momento, tan grande como entre en su lugar y centrada. Sirve para la barra, los
/// widgets, la isla o la vista de reposo: se dibuja una vez por medida y se guarda.
#[allow(dead_code)] // Lo usan otras partes: la isla y la vista de reposo.
pub fn paint(b: &Canvas, area: [i32; 4], m: &Moment, t: &Theme) {
    icon(b, area, m.sky, m.night, t)
}
pub fn icon(b: &Canvas, [x, y, w, h]: [i32; 4], sky: Sky, night: bool, t: &Theme) {
    let side = w.min(h);
    let at = [x + (w - side) / 2, y + (h - side) / 2];
    if t.contrast {
        // Con contraste alto solo hay colores del sistema: un signo en vez de un dibujo.
        let glyph = match sky {
            Sky::Clear if night => "\u{e708}",
            Sky::Clear => "\u{e706}",
            Sky::Drizzle | Sky::Rain => "\u{eb42}",
            Sky::Snow => "\u{e9ca}",
            Sky::Storm => "\u{e945}",
            _ => "\u{e753}",
        };
        return b.glyph(glyph, [at[0], at[1], side, side], side * 4 / 5, t.fg);
    }
    let px = ((side as f32 * b.zoom()).round() as i32).max(1);
    let dark = crate::theme::ratio(t.fg, 0xff00_0000) > 6.;
    ICONS.with_borrow_mut(|all| {
        if all.len() > 96 {
            all.clear()
        }
        let film = all.entry((sky, night, px, dark)).or_insert_with(|| {
            let mut s = Slab::new([px, px], 1.);
            draw::icon(&mut s, [0., 0., px as f32], sky, night, dark);
            s.film()
        });
        b.lay(&film.data, film.size(), at.map(|v| v as f32), 1.)
    })
}
