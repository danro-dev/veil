//! Procesador, memoria, disco y red, con la curva del último minuto.
use super::{gauges::Gauges, load::size, *};

#[derive(Default)]
pub struct Load(Gauges);
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[
                ("flat", tr!("Plano")),
                ("gauges", tr!("Agujas")),
                ("rings", tr!("Anillos")),
            ],
        ),
        stuff(),
    ]
}
impl Load {
    /// Curva del último minuto, de derecha a izquierda.
    fn curve(p: &Paper, d: &Data, [x, y, w, h]: Area) {
        let (b, t) = (p.b, p.t);
        let base = (y + h) as f32;
        let step = w as f32 / 30.;
        let at: Vec<[f32; 2]> = d
            .load
            .iter()
            .rev()
            .take(31)
            .enumerate()
            .map(|(i, s)| {
                let far = (x + w) as f32 - i as f32 * step;
                [far, base - f32::from(s.cpu) / 100. * h as f32]
            })
            .collect();
        b.rect(x, y + h - 1, w, 1, 0, t.soft(0.16));
        let (Some(first), Some(last)) = (at.first(), at.last()) else {
            return;
        };
        if at.len() > 1 {
            let mut fill = at.clone();
            fill.extend([[last[0], base], [first[0], base]]);
            b.shape(&fill, crate::theme::alpha(t.accent, 0.22));
            b.trail(&at, 2., t.accent)
        }
    }
    /// En el tamaño grande, la curva a lo ancho y cuatro columnas debajo.
    fn wide(&self, p: &Paper, d: &Data, s: &load::Sample, known: bool) {
        let (b, t, w) = (p.b, p.t, p.w);
        let percent = |v: u8| if known { format!("{v}%") } else { "–".into() };
        Self::curve(p, d, [16, 18, w - 32, 84]);
        let step = (w - 32) / 4;
        let net = if known {
            format!("{}/s", size(s.down + s.up))
        } else {
            "–".into()
        };
        for (i, (name, value, part)) in [
            ("CPU", percent(s.cpu), s.cpu),
            (tr!("Memoria"), percent(s.memory), s.memory),
            (tr!("Disco"), percent(s.disk), s.disk),
            (tr!("Red"), net, 0),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 16 + step * i as i32;
            b.text(name, [x, 114, step - 12, 18], 12, t.muted, false, false);
            let big = clock::fit(b, &value, step - 14, 20, true);
            b.text(&value, [x, 131, step - 10, 28], big, t.fg, true, false);
            if i < 3 {
                let tone = if part >= 90 { t.alert } else { t.accent };
                Self::bar(p, [x, 164, step - 16], part, tone)
            }
        }
    }
    fn bar(p: &Paper, [x, y, w]: [i32; 3], part: u8, color: u32) {
        p.b.rect(x, y, w, 5, 2, p.t.soft(0.16));
        p.b.rect(x, y, w * i32::from(part.min(100)) / 100, 5, 2, color)
    }
}
impl Widget for Load {
    fn settle(&mut self) -> bool {
        self.0.settle()
    }
    fn every(&self, d: &Data) -> Option<Duration> {
        let object = matches!(d.text("design"), "gauges" | "rings");
        if object && self.0.moving() && d.moves() {
            return Some(Duration::from_millis(45));
        }
        Some(Duration::from_secs(if d.calm { 60 } else { 2 }))
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let design = p.design(d);
        if matches!(design, "gauges" | "rings") {
            self.0.paint(p, d, design);
            return Ok(());
        }
        let (b, t, w) = (p.b, p.t, p.w);
        let s = d.load.back().copied().unwrap_or_default();
        let known = !d.load.is_empty();
        let percent = |v: u8| if known { format!("{v}%") } else { "–".into() };
        let tone = |v: u8| if v >= 90 { t.alert } else { t.accent };
        let label = |x: i32, y: i32, wide: i32, name: &str, value: &str| {
            b.text(name, [x, y, wide, 18], 12, t.muted, false, false);
            let own = b.measure(value, 12, true);
            b.text(
                value,
                [x + wide - own, y, own + 4, 18],
                12,
                t.fg,
                true,
                false,
            )
        };
        if d.cells[1] == 1 {
            let half = (w - 36) / 2;
            for (x, name, v) in [(12, "CPU", s.cpu), (24 + half, tr!("Memoria"), s.memory)] {
                b.text(name, [x, 10, half, 18], 12, t.muted, false, false);
                b.figures(&percent(v), [x - 4, 26, half, 30], 21, t.fg, true);
                Self::bar(p, [x, 66, half], v, tone(v))
            }
            return Ok(());
        }
        if d.cells[0] == 4 {
            self.wide(p, d, &s, known);
            return Ok(());
        }
        b.text("CPU", [12, 10, 60, 20], 13, t.muted, false, false);
        let value = percent(s.cpu);
        let own = b.measure(&value, 20, true);
        b.text(
            &value,
            [w - 12 - own, 6, own + 4, 28],
            20,
            t.fg,
            true,
            false,
        );
        Self::curve(p, d, [12, 38, w - 24, 38]);
        label(12, 82, w - 24, tr!("Memoria"), &percent(s.memory));
        Self::bar(p, [12, 102, w - 24], s.memory, tone(s.memory));
        let free = if known {
            say!("{} libres", "{} free", size(s.free))
        } else {
            "–".into()
        };
        label(12, 112, w - 24, tr!("Disco"), &free);
        Self::bar(p, [12, 132, w - 24], s.disk, tone(s.disk));
        for (x, icon, v) in [(12, "\u{e74b}", s.down), (w / 2 + 4, "\u{e74a}", s.up)] {
            b.glyph(icon, [x, 150, 14, 22], 11, t.accent);
            let text = format!("{}/s", size(v));
            b.text(&text, [x + 18, 150, w / 2 - 30, 22], 12, t.fg, false, false)
        }
        Ok(())
    }
}
