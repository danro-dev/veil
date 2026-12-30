use super::*;
impl Painter<'_> {
    pub(super) fn calendar(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let widget = c.desk.iter().find(|s| s.kind == "calendar");
        let options = widget.map(|s| s.all()).unwrap_or_default();
        let on = |key: &str| {
            options
                .get(key)
                .and_then(toml::Value::as_bool)
                .unwrap_or(true)
        };
        let text = |key: &str| options.get(key).and_then(toml::Value::as_str).unwrap_or("");
        let shift = match text("first") {
            "sunday" => 1,
            "saturday" => 2,
            _ => 0,
        };
        let size = options
            .get("font")
            .and_then(toml::Value::as_float)
            .unwrap_or(12.) as i32
            + 2;
        let d = system::now();
        let (year, m, days, first) = system::month(d.wYear.into(), d.wMonth.into(), self.p.month);
        b.text(
            &crate::desk::long_date(&d),
            [19, 10, 270, 34],
            15,
            t.accent,
            true,
            false,
        );
        b.text(
            &if on("year") || self.p.month != 0 {
                format!("{}  {year}", tr!(system::MONTHS[m]))
            } else {
                tr!(system::MONTHS[m]).to_owned()
            },
            [19, 51, 180, 36],
            20,
            t.fg,
            true,
            false,
        );
        self.icon(
            [204, 53, 34, 32],
            "\u{e76b}",
            tr!("Anterior"),
            Action::Month(-1),
            false,
        );
        self.button([241, 53, 56, 32], tr!("Hoy"), Action::Month(0), true);
        self.icon(
            [302, 53, 34, 32],
            "\u{e76c}",
            tr!("Siguiente"),
            Action::Month(1),
            false,
        );
        let mut names = [
            tr!("Lu"),
            tr!("Ma"),
            tr!("Mi"),
            tr!("Ju"),
            tr!("Vi"),
            tr!("Sá"),
            tr!("Do"),
        ];
        names.rotate_right(shift as usize);
        for (i, name) in names.iter().enumerate().filter(|_| on("headers")) {
            b.text(
                name,
                [17 + i as i32 * 46, 95, 46, 26],
                12,
                t.muted,
                true,
                true,
            )
        }
        let (_, _, prev, _) = system::month(year, m as i32 + 1, -1);
        let first = (first + shift) % 7;
        for (i, [x, y, _, _]) in Flow::new(17, if on("headers") { 124 } else { 108 }, 322, 0)
            .grid(7, 36, 42)
            .into_iter()
            .enumerate()
        {
            let i = i as i32;
            let n = i - first + 1;
            let today = self.p.month == 0 && n == d.wDay as i32;
            let dim = !(1..=days).contains(&n);
            if dim && !on("neighbors") {
                continue;
            }
            let value = if n < 1 {
                prev + n
            } else if n > days {
                n - days
            } else {
                n
            };
            let filled = today && matches!(text("today"), "" | "circle");
            if filled {
                b.rect(x + 7, y + 2, 32, 32, 16, t.accent)
            } else if today && text("today") == "line" {
                b.rect(x + 13, y + 30, 20, 2, 1, t.accent)
            }
            b.text(
                &value.to_string(),
                [x, y, 46, 36],
                size,
                if filled {
                    t.bg
                } else if dim {
                    t.faint()
                } else if today || (on("weekends") && (i + 7 - shift) % 7 >= 5) {
                    t.accent
                } else {
                    t.fg
                },
                today,
                true,
            );
        }
        b.rect(20, 347, 316, 1, 0, self.surface);
        self.icon(
            [56, 352, 36, 34],
            "\u{e713}",
            tr!("Personalización"),
            widget.map_or(Action::Settings(section::DESK), |s| {
                Action::Desk(Do::Options(s.id.clone()))
            }),
            false,
        );
        self.icon(
            [16, 352, 36, 34],
            "\u{e823}",
            tr!("Fecha y hora"),
            settings("dateandtime"),
            false,
        );
        self.icon(
            [267, 352, 34, 34],
            "\u{e708}",
            tr!("Concentración"),
            settings("quiethours"),
            false,
        );
        self.icon(
            [304, 352, 34, 34],
            "\u{e7f4}",
            tr!("Notificaciones"),
            settings("notifications"),
            false,
        );
    }
}
