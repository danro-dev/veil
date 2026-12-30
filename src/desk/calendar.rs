//! Calendario mensual con encabezado, inicio de semana y marcas configurables.
use super::*;
use crate::system::{self, MONTHS};

#[derive(Default)]
pub struct Calendar {
    /// Meses de diferencia con el actual.
    away: i32,
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "first",
            tr!("La semana empieza"),
            &[
                ("monday", tr!("Lunes")),
                ("sunday", tr!("Domingo")),
                ("saturday", tr!("Sábado")),
            ],
        ),
        toggle("year", tr!("Mostrar el año"), true),
        toggle("neighbors", tr!("Mostrar meses vecinos"), false),
        toggle("weekends", tr!("Fines de semana"), true),
        toggle("headers", tr!("Mostrar los nombres"), true),
        choice(
            "today",
            tr!("Hoy"),
            &[
                ("circle", tr!("Círculo")),
                ("line", tr!("Subrayado")),
                ("text", tr!("Solo texto")),
            ],
        ),
        range("font", tr!("Tamaño del texto"), [10., 15.], 12.),
    ]
}
/// Día que cae en cada casilla; fuera del mes, negativo o de más.
fn cells(first: i32, shift: i32) -> i32 {
    (first + shift) % 7
}
impl Widget for Calendar {
    fn every(&self, _: &Data) -> Option<Duration> {
        Some(Duration::from_secs(86_400))
    }
    fn press(&mut self, what: u32, _: &Data) -> Reply {
        self.away = match what {
            0 => self.away - 1,
            1 => 0,
            _ => self.away + 1,
        }
        .clamp(-1200, 1200);
        Reply::Redraw
    }
    fn wheel(&mut self, by: i32) -> Reply {
        self.away = (self.away + by).clamp(-1200, 1200);
        Reply::Redraw
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let (b, t, w) = (p.b, p.t, p.w);
        let now = (i32::from(d.now.wYear), i32::from(d.now.wMonth));
        let (year, month, days, first) = system::month(now.0, now.1, self.away);
        let shift = match d.text("first") {
            "sunday" => 1,
            "saturday" => 2,
            _ => 0,
        };
        let blank = cells(first, shift);
        let name = if self.away == 0 && !d.on("year") {
            tr!(MONTHS[month]).to_owned()
        } else {
            format!("{} {year}", tr!(MONTHS[month]))
        };
        p.target(
            [10, 8, w - 80, 26],
            8,
            tr!("Volver a este mes"),
            Act::Own(1),
        );
        b.text(&name, [12, 8, w - 84, 26], 14, t.fg, true, false);
        p.button(
            [w - 66, 8, 28, 26],
            "\u{e76b}",
            11,
            tr!("Mes anterior"),
            Act::Own(0),
        );
        p.button(
            [w - 36, 8, 28, 26],
            "\u{e76c}",
            11,
            tr!("Mes siguiente"),
            Act::Own(2),
        );
        let mut names: Vec<_> = crate::lang::pick("LMXJVSD", "MTWTFSS")
            .chars()
            .map(String::from)
            .collect();
        names.rotate_right(shift as usize);
        let step = (w - 16) / 7;
        let left = (w - step * 7) / 2;
        let area = |i: i32, y: i32| [left + i * step, y, step, 21];
        let weekend = |i: i32| d.on("weekends") && (i + 7 - shift) % 7 >= 5;
        if d.on("headers") {
            for (i, name) in names.iter().enumerate() {
                let col = if weekend(i as i32) { t.accent } else { t.muted };
                b.text(name, area(i as i32, 35), 11, col, true, true)
            }
        }
        let prev = system::month(year, month as i32 + 1, -1).2;
        let font = d.number("font").clamp(10., 15.) as i32;
        let (top, pitch) = if d.on("headers") { (55, 21) } else { (39, 24) };
        for i in 0..42 {
            let n = i - blank + 1;
            let outside = !(1..=days).contains(&n);
            if outside && !d.on("neighbors") {
                continue;
            }
            let value = if n < 1 {
                prev + n
            } else if n > days {
                n - days
            } else {
                n
            };
            let at = area(i % 7, top + i / 7 * pitch);
            let today = self.away == 0 && n == i32::from(d.now.wDay);
            let filled = today && d.text("today") == "circle";
            let [x, y, cw, _] = at;
            if filled {
                b.rect(x + (cw - 21) / 2, y, 21, 21, 10, t.accent)
            } else if today && d.text("today") == "line" {
                b.rect(x + (cw - 16) / 2, y + 19, 16, 2, 1, t.accent)
            }
            let color = if filled {
                t.bg | 0xff00_0000
            } else if outside {
                t.faint()
            } else if today || weekend(i) {
                t.accent
            } else {
                t.fg
            };
            b.text(&value.to_string(), at, font, color, today, true)
        }
        Ok(())
    }
}
#[test]
fn weeks() {
    // El 1 de agosto de 2027 es domingo.
    let (_, _, _, first) = system::month(2027, 8, 0);
    assert_eq!(
        (cells(first, 0), cells(first, 1), cells(first, 2)),
        (6, 0, 1)
    );
    let (_, _, _, first) = system::month(2027, 2, 0);
    assert_eq!((cells(first, 0), cells(first, 1)), (0, 1));
    // Con seis semanas todo entra en las dos celdas de alto.
    assert!((6 + 31 - 1) / 7 * 21 + 55 + 21 <= grid::Grid::size([2, 2])[1]);
}
