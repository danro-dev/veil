//! Batería: cuánto queda y por cuánto tiempo.
use super::*;

pub struct Battery;
/// «2 h 05 min». Windows contesta tiempos absurdos justo después de desenchufar.
pub fn span(seconds: u32) -> Option<String> {
    let minutes = seconds / 60;
    match minutes {
        0 | 2881.. => None,
        m if m < 60 => Some(format!("{m} min")),
        m => Some(format!("{} h {:02} min", m / 60, m % 60)),
    }
}
impl Widget for Battery {
    fn every(&self, _: &Data) -> Option<Duration> {
        Some(Duration::from_secs(60))
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let (b, t, w, h) = (p.b, p.t, p.w, p.h);
        let Some(percent) = d.charge.percent else {
            p.note(
                if w > 100 {
                    tr!("Este equipo no tiene batería")
                } else {
                    tr!("Sin batería")
                },
                "\u{e83f}",
            );
            return Ok(());
        };
        let low = percent <= 20 && !d.charge.plugged;
        let color = if low { t.alert } else { t.accent };
        let side = h - 20;
        let ring = [10., 10., side as f32];
        b.arc(ring, 7., [0., 359.9], t.soft(0.16));
        b.arc(ring, 7., [0., 3.6 * f32::from(percent)], color);
        let area = [10, 10, side, side];
        if d.charge.plugged {
            b.glyph("\u{e945}", [10, 20, side, 16], 12, color);
            b.figures(
                &format!("{percent}"),
                [10, 18, side, side - 4],
                18,
                t.fg,
                true,
            )
        } else {
            b.figures(&format!("{percent}"), area, 21, t.fg, true)
        }
        if w > 100 {
            let (left, wide) = (side + 24, w - side - 32);
            let state = if d.charge.plugged {
                if percent >= 100 {
                    tr!("Carga completa").into()
                } else {
                    tr!("Cargando").into()
                }
            } else {
                d.charge
                    .left
                    .and_then(span)
                    .unwrap_or_else(|| tr!("En uso").into())
            };
            let size = clock::fit(b, &state, wide, 14, true);
            b.text(&state, [left, 22, wide, 22], size, t.fg, true, false);
            let note = if low {
                tr!("Queda poca batería")
            } else if d.charge.plugged {
                tr!("Enchufado")
            } else if d.charge.left.and_then(span).is_some() {
                "restantes"
            } else {
                tr!("Con batería")
            };
            let size = clock::fit(b, note, wide, 12, false);
            b.text(note, [left, 44, wide, 20], size, t.muted, false, false)
        }
        Ok(())
    }
}
#[test]
fn time_left() {
    assert_eq!(span(3900).as_deref(), Some("1 h 05 min"));
    assert_eq!(span(1700).as_deref(), Some("28 min"));
    assert!(span(0).is_none() && span(20).is_none() && span(u32::MAX).is_none());
}
