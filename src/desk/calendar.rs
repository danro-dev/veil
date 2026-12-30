//! Calendario mensual con encabezado, inicio de semana y marcas configurables.
use super::*;
use crate::{
    agenda::{self, say, time::Day},
    panel::Action,
    system::{self, MONTHS},
};

#[derive(Default)]
pub struct Calendar {
    /// Meses de diferencia con el actual.
    away: i32,
    /// El día elegido: en vez del mes se ven sus eventos.
    day: Option<Day>,
}
/// Los números de los días van después de los botones.
const DAYS: u32 = 100;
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
        if what >= DAYS {
            self.day = (what > DAYS).then(|| {
                let now = system::now();
                let (y, m, ..) = system::month(now.wYear.into(), now.wMonth.into(), self.away);
                agenda::time::day(y, m as i32 + 1, (what - DAYS) as i32)
            });
            return Reply::Redraw;
        }
        self.away = match what {
            0 => self.away - 1,
            1 => 0,
            _ => self.away + 1,
        }
        .clamp(-1200, 1200);
        Reply::Redraw
    }
    fn wheel(&mut self, by: i32) -> Reply {
        match &mut self.day {
            Some(day) => *day += by,
            None => self.away = (self.away + by).clamp(-1200, 1200),
        }
        Reply::Redraw
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        if let Some(day) = self.day {
            list(p, d, day);
            return Ok(());
        }
        let (b, t, w) = (p.b, p.t, p.w);
        let now = (i32::from(d.now.wYear), i32::from(d.now.wMonth));
        let (year, month, days, first) = system::month(now.0, now.1, self.away);
        let shift = match d.text("first") {
            "sunday" => 1,
            "saturday" => 2,
            _ => 0,
        };
        let blank = cells(first, shift);
        let whole = tr!(MONTHS[month]);
        let name = if self.away == 0 && !d.on("year") {
            whole.to_owned()
        } else {
            let all = format!("{whole} {year}");
            // Un mes largo no entra con su año en el más angosto.
            if b.measure(&all, 14, true) <= w - 86 {
                all
            } else {
                let short: String = whole.chars().take(3).collect();
                format!("{short} {year}")
            }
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
        let top = if d.on("headers") { 55 } else { 39 };
        // Un mes que entra en menos semanas deja más lugar para tocar cada día.
        let rows = if d.on("neighbors") {
            6
        } else {
            (blank + days + 6) / 7
        };
        let pitch = ((p.h - top - 6) / rows).clamp(21, 27);
        let one = agenda::time::day(year, month as i32 + 1, 1);
        let events = agenda::with(|b| b.days(one, days));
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
            if !outside {
                let on = one + n - 1;
                let has = |i: &&agenda::store::Item| (i.days().0..=i.days().1).contains(&on);
                let own: Vec<u32> = events.iter().filter(has).map(|i| i.color).collect();
                let name = say::day(on, on);
                let name = match own.len() {
                    0 => name,
                    1 => say!("{name}, 1 evento", "{name}, 1 event"),
                    n => say!("{name}, {n} eventos", "{name}, {n} events"),
                };
                p.target([x, y, cw, pitch], 8, &name, Act::Own(DAYS + n as u32));
                if let Some(color) = own.first() {
                    let tint = if t.contrast { t.fg } else { *color };
                    b.rect(x + (cw - 4) / 2, y + pitch - 4, 4, 3, 1, tint)
                }
            }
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
/// Los eventos de un día, con la vuelta al mes.
fn list(p: &mut Paper, d: &Data, day: Day) {
    let (b, t, w) = (p.b, p.t, p.w);
    let today = agenda::here().0;
    p.button(
        [6, 8, 28, 26],
        "\u{e76b}",
        11,
        tr!("Volver al mes"),
        Act::Own(DAYS),
    );
    b.text(
        &say::near(day, today),
        [38, 8, w - 76, 26],
        14,
        t.fg,
        true,
        false,
    );
    let open = Act::Run(Action::Agenda(agenda::Do::Open(Some(day))));
    p.button(
        [w - 36, 8, 28, 26],
        "\u{e740}",
        11,
        tr!("Abrir el calendario"),
        open,
    );
    let items = agenda::with(|b| b.days(day, 1));
    if items.is_empty() {
        let area = [12, p.h / 2 - 14, w - 24, 28];
        b.text(tr!("Nada agendado"), area, 13, t.muted, false, true);
        return;
    }
    let fit = ((p.h - 46) / 36).max(1) as usize;
    let shown = if items.len() > fit { fit - 1 } else { fit };
    for (n, i) in items.iter().take(shown).enumerate() {
        let y = 42 + n as i32 * 36;
        let hours = i.hours(day, d.c.clock12);
        let go = Act::Run(Action::Agenda(agenda::Do::Show(i.key.clone())));
        p.target(
            [8, y, w - 16, 34],
            8,
            &format!("{}, {hours}", i.title()),
            go,
        );
        let tint = if t.contrast { t.fg } else { i.color };
        b.rect(12, y + 5, 3, 24, 1, tint);
        b.text(i.title(), [22, y + 1, w - 34, 17], 12, t.fg, true, false);
        b.text(&hours, [22, y + 17, w - 34, 15], 11, t.muted, false, false)
    }
    if items.len() > shown {
        let text = say!("y {} más", "and {} more", items.len() - shown);
        let area = [22, 42 + shown as i32 * 36, w - 34, 24];
        b.text(&text, area, 12, t.muted, false, false)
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
