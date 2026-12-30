//! Los dos puntos donde la isla toca partes que hacen otros módulos. Todo lo demás de la isla usa
//! lo que devuelven estas funciones.
use crate::{ambient, hooks::Mood, panel::Action, weather::Moment, Canvas, Theme, Ui};

/// Una automatización de la persona, como la muestra la solapa «Conexiones».
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub name: String,
    pub glyph: &'static str,
    /// Si salió bien la última vez, qué contestó y cuándo, en segundos desde 1970.
    pub last: Option<(bool, String, i64)>,
    pub busy: bool,
    pub run: Action,
}
/// Las automatizaciones, o nada si no hay ninguna y la función está apagada.
pub fn links(ui: &Ui) -> Option<Vec<Link>> {
    const DAY: u32 = 24 * 60;
    let (now, minute) = (ambient::unix(), ambient::now());
    let one = |a: crate::hooks::Shown| Link {
        name: a.name,
        glyph: a.glyph,
        busy: a.running,
        // Guardan la hora del día: si es más tarde que ahora, fue ayer.
        last: a.last.at.map(|at| {
            let ago = (minute + DAY - at % DAY) % DAY;
            let good = a.last.mood == Mood::Good;
            (good, a.last.text, now - i64::from(ago) * 60)
        }),
        run: a.act,
    };
    let list: Vec<_> = ui.automations().into_iter().map(one).collect();
    (ui.c.hooks.on || !list.is_empty()).then_some(list)
}
/// El cielo de un momento en un cuadrado.
pub fn sky(b: &Canvas, [x, y, side]: [i32; 3], m: &Moment, t: &Theme) {
    crate::weather::paint(b, [x, y, side, side], m, t)
}
