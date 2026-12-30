//! Accesos: aplicaciones, archivos y carpetas a un clic.
use super::*;

/// Más no entran ni en el tamaño grande.
pub const MOST: usize = 10;
pub struct Links;
pub fn options() -> Vec<Opt> {
    vec![
        option("links", tr!("Accesos"), "links", Value::Array(vec![])),
        toggle("names", tr!("Mostrar los nombres"), true),
    ]
}
/// Nombre visible de un acceso.
pub fn name(path: &str) -> String {
    let entry = crate::shell::pinned(path);
    if entry.name.is_empty() {
        path.into()
    } else {
        entry.name
    }
}
impl Widget for Links {
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let list = d.options.get("links").and_then(Value::as_array);
        let list: Vec<&str> = list
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if list.is_empty() {
            p.target(
                [8, 8, p.w - 16, p.h - 16],
                12,
                tr!("Agregar accesos"),
                Act::Options,
            );
            p.note(tr!("Agregar accesos…"), "\u{e71b}");
            return Ok(());
        }
        let (b, t) = (p.b, p.t);
        let fits = if d.cells[0] > 2 { MOST } else { 4 } as i32;
        let n = (list.len() as i32).min(fits);
        let names = d.on("names");
        let step = (p.w - 12) / n.max(if d.cells[0] > 2 { 5 } else { 3 });
        let left = (p.w - step * n) / 2;
        let size = if names { 34 } else { 42 }.min(step - 8);
        for (i, path) in list.into_iter().take(n as usize).enumerate() {
            let x = left + i as i32 * step;
            let name = name(path);
            let area = [x + 2, 8, step - 4, p.h - 16];
            let act = Act::Run(Action::Launch(path.into()));
            p.target(area, t.inner, &name, act);
            let y = if names { 14 } else { (p.h - size) / 2 };
            b.icon(p.icons, path, &name, x + (step - size) / 2, y, size);
            if names {
                b.text(&name, [x + 2, 53, step - 4, 20], 11, t.fg, false, true)
            }
        }
        Ok(())
    }
}
