//! Una botonera como las de estudio: teclas con luz que hacen lo que elijas del catálogo.
use super::{
    art::{trinket, *},
    craft::*,
    kept::*,
    *,
};
use crate::catalog;

const SLOTS: [&str; 9] = ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9"];
const USUAL: [&str; 9] = [
    "sistema.silenciar",
    "windows.desktop",
    "apariencia.oscuro",
    "vista.general",
    "portapapeles.abrir",
    "reposo.abrir",
    "windows.taskmanager",
    "veil.fondos",
    "sistema.clima",
];
const LAMPS: [u32; 9] = [
    0xe5484d, 0x3f8ef0, 0x8a63e8, 0x2fa86a, 0xf0932b, 0x3a4fb0, 0x16a0a8, 0xd9508f, 0x4aa3ea,
];

#[derive(Default)]
pub struct Buttons {
    body: Kept,
    words: Stamp,
}
pub fn options() -> Vec<Opt> {
    let names = [
        tr!("Primer botón"),
        tr!("Segundo botón"),
        tr!("Tercer botón"),
        tr!("Cuarto botón"),
        tr!("Quinto botón"),
        tr!("Sexto botón"),
        tr!("Séptimo botón"),
        tr!("Octavo botón"),
        tr!("Noveno botón"),
    ];
    let mut out = vec![
        choice(
            "design",
            tr!("Diseño"),
            &[("pad", tr!("Consola")), ("flat", tr!("Plano"))],
        ),
        choice(
            "lights",
            tr!("Luces"),
            &[
                ("many", tr!("De colores")),
                ("accent", tr!("Acento")),
                ("dark", tr!("Apagadas")),
            ],
        ),
    ];
    out.extend((0..9).map(|i| option(SLOTS[i], names[i], "action", USUAL[i].into())));
    out
}
/// El catálogo da un signo por tema; en una tecla sin nombre hace falta uno propio.
fn sign(a: &catalog::Item) -> &'static str {
    match a.id {
        "sistema.silenciar" => "\u{e74f}",
        "windows.desktop" => "\u{e7f4}",
        "windows.taskmanager" => "\u{e9d9}",
        _ => a.icon,
    }
}
/// Lugares de las teclas según el tamaño, y si llevan el nombre abajo.
fn plan(cells: [i32; 2]) -> (Vec<Area>, bool) {
    match cells {
        [2, 1] => ((0..3).map(|i| [14 + i * 55, 13, 50, 52]).collect(), false),
        [2, 2] => {
            let at = |i: i32| [14 + i % 3 * 55, 13 + i / 3 * 55, 50, 50];
            ((0..9).map(at).collect(), false)
        }
        _ => ((0..6).map(|i| [14 + i * 61, 11, 55, 38]).collect(), true),
    }
}
impl Widget for Buttons {
    fn settle(&mut self) -> bool {
        self.body.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let (places, names) = plan(d.cells);
        let all = catalog::all();
        let found: Vec<_> = (places.iter().zip(SLOTS))
            .map(|(area, slot)| (*area, all.iter().find(|a| a.id == d.text(slot))))
            .collect();
        let skin = p.skin();
        let object = p.design(d) == "pad";
        let lights = d.text("lights").to_owned();
        let lamp = move |i: usize, on: bool| match lights.as_str() {
            _ if !on => rgb(0x2b2d33),
            "accent" => super::deck::deep(skin.accent),
            "dark" => rgb(0x33363e),
            _ => rgb(LAMPS[i]),
        };
        if object {
            let tiles: Vec<_> = (found.iter().enumerate())
                .map(|(i, (area, a))| (area.map(|v| v as f32), lamp(i, a.is_some())))
                .collect();
            let line: Vec<_> = tiles.iter().map(|t| t.1.map(f32::to_bits)).collect();
            let large = d.cells[1] == 2;
            let ready = self.body.ready(p, (skin, line), move |b| {
                vec![b.film(|s| {
                    case(
                        s,
                        body(b.size),
                        if large { 20. } else { 16. },
                        Stuff::Matte,
                        &skin,
                    );
                    for (area, lamp) in &tiles {
                        trinket::tile(s, *area, 11., *lamp, false)
                    }
                })]
            });
            if !ready {
                return Ok(());
            }
            p.put(&self.body.films[0])
        }
        for (area, item) in &found {
            let [x, y, w, h] = *area;
            let (name, act) = match item {
                Some(a) => (a.title, Act::Run(a.action.clone())),
                None => (tr!("Elegir qué hace"), Act::Options),
            };
            // El nombre también se toca.
            let whole = if names { [x, y, w, h + 25] } else { *area };
            if !object {
                p.target(whole, p.t.inner.min(12), name, act);
                p.b.rect(x, y, w, h, p.t.inner.min(12), p.t.soft(0.08));
                let icon = item.map_or("\u{e710}", sign);
                p.b.glyph(icon, *area, 19, p.t.fg);
                continue;
            }
            if p.spot(whole, name, act) {
                // La luz sube bajo el puntero, como si se encendiera.
                p.b.rect(x + 4, y + 4, w - 8, h - 8, 8, 0x38ff_ffff);
                p.b.stroke([x, y, w, h], 11, 1.6, 0xb0ff_ffff)
            }
        }
        let ids: Vec<_> = found
            .iter()
            .map(|f| f.1.map(|a| (sign(a), a.title)))
            .collect();
        let soft = if object {
            inks(Stuff::Matte, &skin)[0]
        } else {
            p.t.muted
        };
        p.put(self.words.get(p, (&ids, names, object, soft), |b| {
            for ((area, _), id) in found.iter().zip(&ids) {
                let [x, y, w, h] = *area;
                let (icon, name) = id.unwrap_or(("\u{e710}", ""));
                if object {
                    b.glyph(
                        icon,
                        [x, y + 1, w, h],
                        if names { 19 } else { 22 },
                        0xffff_ffff,
                    )
                }
                if names {
                    // Dos renglones cortos debajo de la tecla.
                    let own = ink(9.5, soft);
                    let wide = w as f32 + 5.;
                    for (i, line) in b.broken(name, wide, 2, &own).iter().enumerate() {
                        let top = (y + h + 2) as f32 + i as f32 * 11.5;
                        b.print(line, [x as f32 - 2.5, top, wide, 12.], &own)
                    }
                }
            }
        }));
        Ok(())
    }
}
#[test]
fn usual_actions_exist() {
    for id in USUAL {
        assert!(catalog::action(id).is_some(), "{id}")
    }
}
