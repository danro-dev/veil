//! La agenda en el escritorio: lo próximo de tus calendarios, en una hoja. Lo junta `agenda.rs`.
use super::{art::office, craft::rgb, kept::*, *};
use crate::{agenda::Happening, ambient, draw::Ink, weather::local};

const PAGE: u32 = 0xfffbf2;
const ROW: i32 = 36;
const HEAD: i32 = 21;

#[derive(Default)]
pub struct Plans {
    sheet: Kept,
}
pub fn options() -> Vec<Opt> {
    vec![choice(
        "design",
        tr!("Diseño"),
        &[("paper", tr!("Hoja de agenda")), ("flat", tr!("Plano"))],
    )]
}
/// Días desde el año 0 de una fecha.
fn number(t: &SYSTEMTIME) -> i32 {
    days_to(t.wYear.into(), t.wMonth.into(), t.wDay.into())
}
/// El día en palabras: hoy, mañana o su nombre.
fn heading(t: &SYSTEMTIME, now: &SYSTEMTIME) -> String {
    match number(t) - number(now) {
        ..=0 => tr!("Hoy").into(),
        1 => tr!("Mañana").into(),
        _ => short_date(t),
    }
}
fn when(e: &Happening, now: i64) -> String {
    let clock = |unix: i64| {
        let t = local(unix);
        format!("{}:{:02}", t.wHour, t.wMinute)
    };
    if e.whole {
        return tr!("Todo el día").into();
    }
    if (e.start..e.end).contains(&now) {
        return say!("Ahora, hasta las {}", "Now, until {}", clock(e.end));
    }
    if e.end > e.start && e.end - e.start < 86_400 {
        format!("{}–{}", clock(e.start), clock(e.end))
    } else {
        clock(e.start)
    }
}
impl Plans {
    /// La lista, con el día cada vez que cambia. Entra lo que entra: nada queda cortado.
    fn list(p: &Paper, d: &Data, [x, y, w, h]: Area, today: bool) {
        let (b, t) = (p.b, p.t);
        let now = ambient::unix();
        let (mut top, mut day) = (y, i32::MIN);
        for e in &d.out.agenda {
            // Lo que empezó antes de hoy y sigue va con lo de hoy.
            let at = local(e.start.max(now.min(e.end)));
            let own = number(&at);
            let fresh = own != day && (today || own > number(&d.now));
            if top + ROW + if fresh { HEAD } else { 0 } > y + h {
                break;
            }
            if fresh {
                b.text(
                    &heading(&at, &d.now),
                    [x, top, w, HEAD - 3],
                    12,
                    t.accent,
                    true,
                    false,
                );
                top += HEAD
            }
            day = own;
            b.rect(x, top + 4, 4, ROW - 10, 2, e.color | 0xff00_0000);
            b.text(
                &e.title,
                [x + 12, top + 1, w - 12, 18],
                13,
                t.fg,
                true,
                false,
            );
            let mut below = when(e, now);
            if !e.place.is_empty() {
                below = format!("{below} · {}", e.place)
            }
            b.text(
                &below,
                [x + 12, top + 17, w - 12, 15],
                11,
                t.muted,
                false,
                false,
            );
            top += ROW
        }
    }
    fn write(p: &Paper, d: &Data, [x, y, w, h]: Area) {
        let (b, t) = (p.b, p.t);
        let empty = d.out.agenda.is_empty();
        let none = |[x, y, w, h]: Area| {
            let mid = y + h / 2;
            b.glyph("\u{e787}", [x, mid - 38, w, 32], 24, t.muted);
            b.text(
                tr!("Nada por ahora"),
                [x, mid + 2, w, 22],
                14,
                t.fg,
                true,
                true,
            );
            b.text(
                tr!("Tus próximos eventos van acá"),
                [x, mid + 22, w, 18],
                11,
                t.muted,
                false,
                true,
            )
        };
        if d.cells[0] < 4 {
            return if empty {
                none([x, y, w, h])
            } else {
                Self::list(p, d, [x, y, w, h], true)
            };
        }
        // Ancha: el día grande a un lado y lo que sigue al otro.
        let side = 118;
        let name = tr!(clock::DAYS[usize::from(d.now.wDayOfWeek) % 7]);
        b.text(name, [x, y + 8, side - 14, 20], 14, t.accent, true, true);
        let big = Ink {
            face: "Segoe UI Light",
            ..ink(66., t.fg)
        };
        let area = [x, y + 26, side - 14, 74].map(|v| v as f32);
        b.print(&d.now.wDay.to_string(), area, &big);
        let month = tr!(crate::system::MONTHS[usize::from(d.now.wMonth).clamp(1, 12) - 1]);
        b.text(month, [x, y + 100, side - 14, 20], 13, t.muted, false, true);
        b.rect(x + side - 6, y + 8, 1, h - 16, 0, t.edge);
        let rest = [x + side + 8, y, w - side - 8, h];
        if empty {
            none(rest)
        } else {
            Self::list(p, d, rest, true)
        }
    }
}
impl Widget for Plans {
    fn every(&self, _: &Data) -> Option<Duration> {
        Some(Duration::from_secs(60))
    }
    fn settle(&mut self) -> bool {
        self.sheet.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let name = match d.out.agenda.first() {
            Some(e) => {
                let day = heading(&local(e.start), &d.now);
                format!("{} · {day} · {}", e.title, when(e, ambient::unix()))
            }
            None => tr!("Abrir el calendario").into(),
        };
        let open = Act::Run(Action::Agenda(crate::agenda::Do::Open(None)));
        if p.design(d) != "paper" {
            p.target([6, 6, p.w - 12, p.h - 12], p.t.inner, &name, open);
            Self::write(p, d, [16, 12, p.w - 32, p.h - 24]);
            return Ok(());
        }
        let accent = p.skin().accent;
        let ready = self.sheet.ready(p, accent.map(f32::to_bits), move |b| {
            let [w, h] = b.size.map(|v| v as f32);
            vec![b.film(|s| {
                // Dos hojas y la de arriba con su marcapáginas.
                let area = [7., 6., w - 14., h - 14.];
                s.turned([w / 2., h / 2.], 0.004, |s| {
                    office::card(s, area, 5., rgb(0xece6d8))
                });
                office::card(s, area, 5., rgb(PAGE));
                office::ribbon(s, [w - 32., 4.], 13., 32., super::deck::deep(accent))
            })]
        });
        if ready {
            p.put(&self.sheet.films[0])
        }
        let own = printed(p.t, rgb(PAGE));
        let area = [7, 6, p.w - 14, p.h - 14];
        let over = p.spot(area, &name, open);
        if over {
            p.b.stroke(area, 5, 1.6, own.accent)
        }
        let room = [20, 15, p.w - 40, p.h - 32];
        p.on(&own, |p| Self::write(p, d, room));
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_for_times() {
        let event = Happening {
            start: 1000,
            end: 4600,
            ..Default::default()
        };
        assert!(when(&event, 2000).starts_with("Ahora, hasta las "));
        assert!(when(&event, 0).contains('–'));
        let whole = Happening {
            whole: true,
            ..event
        };
        assert_eq!(when(&whole, 2000), "Todo el día");
        let now = local(0);
        assert_eq!(heading(&local(0), &now), "Hoy");
        assert_eq!(heading(&local(86_400), &now), "Mañana");
    }
}
