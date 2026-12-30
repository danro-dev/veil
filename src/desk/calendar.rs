//! El mes, con hoy marcado. La semana empieza en lunes o en domingo.
use super::*;
use crate::system::{self, MONTHS};

#[derive(Default)]
pub struct Calendar {
    /// Meses de diferencia con el actual.
    away: i32,
}
pub fn options() -> Vec<Opt> {
    vec![choice(
        "first",
        tr!("La semana empieza"),
        &[("monday", tr!("Lunes")), ("sunday", tr!("Domingo"))],
    )]
}
/// Día que cae en cada casilla; fuera del mes, negativo o de más.
fn cells(first: i32, sunday: bool) -> i32 {
    // `first` cuenta desde el lunes.
    if sunday {
        (first + 1) % 7
    } else {
        first
    }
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
        let sunday = d.text("first") == "sunday";
        let blank = cells(first, sunday);
        let name = if self.away == 0 {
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
        if sunday {
            names.rotate_right(1)
        }
        let step = (w - 16) / 7;
        let left = (w - step * 7) / 2;
        let area = |i: i32, y: i32| [left + i * step, y, step, 21];
        for (i, name) in names.iter().enumerate() {
            b.text(name, area(i as i32, 35), 11, t.muted, true, true)
        }
        for n in 1..=days {
            let i = blank + n - 1;
            let at = area(i % 7, 55 + i / 7 * 21);
            let today = self.away == 0 && n == i32::from(d.now.wDay);
            if today {
                let [x, y, cw, _] = at;
                b.rect(x + (cw - 21) / 2, y, 21, 21, 10, t.accent)
            }
            let color = if today { t.bg | 0xff00_0000 } else { t.fg };
            b.text(&n.to_string(), at, 11, color, today, true)
        }
        Ok(())
    }
}
#[test]
fn weeks() {
    // El 1 de agosto de 2027 es domingo.
    let (_, _, _, first) = system::month(2027, 8, 0);
    assert_eq!((cells(first, false), cells(first, true)), (6, 0));
    let (_, _, _, first) = system::month(2027, 2, 0);
    assert_eq!((cells(first, false), cells(first, true)), (0, 1));
    // Con seis semanas todo entra en las dos celdas de alto.
    assert!((6 + 31 - 1) / 7 * 21 + 55 + 21 <= grid::Grid::size([2, 2])[1]);
}
