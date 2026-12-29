use super::*;
impl Painter<'_> {
    pub(super) fn calendar(&mut self) {
        let (b, t) = (self.b, self.t);
        let d = system::now();
        let (year, m, days, first) = system::month(d.wYear.into(), d.wMonth.into(), self.p.month);
        let day = [
            "Domingo",
            "Lunes",
            "Martes",
            "Miércoles",
            "Jueves",
            "Viernes",
            "Sábado",
        ][d.wDayOfWeek as usize];
        b.text(
            &format!(
                "{day} {} de {}",
                d.wDay,
                system::MONTHS[d.wMonth as usize - 1].to_lowercase()
            ),
            [19, 10, 270, 34],
            15,
            t.accent,
            true,
            false,
        );
        b.text(
            &format!("{}  {year}", system::MONTHS[m]),
            [19, 51, 180, 36],
            20,
            t.fg,
            true,
            false,
        );
        self.icon(
            [204, 53, 34, 32],
            "\u{e76b}",
            "Anterior",
            Action::Month(-1),
            false,
        );
        self.button([241, 53, 56, 32], "Hoy", Action::Month(0), true);
        self.icon(
            [302, 53, 34, 32],
            "\u{e76c}",
            "Siguiente",
            Action::Month(1),
            false,
        );
        for (i, name) in ["Lu", "Ma", "Mi", "Ju", "Vi", "Sá", "Do"]
            .iter()
            .enumerate()
        {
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
        for (i, [x, y, _, _]) in Flow::new(17, 124, 322, 0)
            .grid(7, 36, 42)
            .into_iter()
            .enumerate()
        {
            let i = i as i32;
            let n = i - first + 1;
            let today = self.p.month == 0 && n == d.wDay as i32;
            let dim = !(1..=days).contains(&n);
            let value = if n < 1 {
                prev + n
            } else if n > days {
                n - days
            } else {
                n
            };
            if today {
                b.rect(x + 7, y + 2, 32, 32, 16, t.accent)
            }
            b.text(
                &value.to_string(),
                [x, y, 46, 36],
                14,
                if today {
                    t.bg
                } else if dim {
                    t.faint()
                } else if i % 7 >= 5 {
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
            [16, 352, 36, 34],
            "\u{e823}",
            "Fecha y hora",
            settings("dateandtime"),
            false,
        );
        self.icon(
            [267, 352, 34, 34],
            "\u{e708}",
            "Concentración",
            settings("quiethours"),
            false,
        );
        self.icon(
            [304, 352, 34, 34],
            "\u{e7f4}",
            "Notificaciones",
            settings("notifications"),
            false,
        );
    }
}
