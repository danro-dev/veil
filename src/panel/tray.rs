use super::*;
impl Painter<'_> {
    pub(super) fn tray(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let changed = self.p.compat.trouble[1];
        let (label, action) = match c.replace_taskbar {
            true => (tr!("Mostrar barra de Windows"), Action::ShowTaskbar),
            // A la vista: alcanza con llevar el teclado a su bandeja.
            false => (
                tr!("Abrir la bandeja de Windows"),
                Action::System(Cmd::Tray),
            ),
        };
        self.button([18, 94, 232, 36], label, action, false);
        self.button(
            [256, 94, 190, 36],
            tr!("Personalizar"),
            settings("taskbar"),
            false,
        );
        self.icon(
            [453, 94, 44, 36],
            "\u{e72c}",
            tr!("Actualizar"),
            Action::Page(Page::Tray),
            true,
        );
        if self.p.rows.is_empty() {
            b.text(
                tr!("Accesos de VEIL"),
                [20, 154, 478, 38],
                15,
                t.muted,
                false,
                true,
            );
            for (i, (label, a)) in [
                (tr!("Red e Internet"), Action::Page(Page::Network)),
                (tr!("Volumen y energía"), Action::Page(Page::Controls)),
                ("Bluetooth", settings("bluetooth")),
                ("USB", settings("usb")),
                (tr!("Seguridad"), settings("windowsdefender")),
                (tr!("Notificaciones"), settings("notifications")),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(
                    [18 + i as i32 % 2 * 244, 204 + i as i32 / 2 * 52, 237, 44],
                    label,
                    a,
                    false,
                )
            }
            let why = if changed {
                tr!("Windows cambió su bandeja y VEIL ya no puede leerla.")
            } else if !c.tray {
                tr!("Leer la bandeja está apagado en Avanzado.")
            } else {
                tr!("Los iconos de terceros requieren la barra de Windows.")
            };
            b.text(why, [20, 374, 478, 44], 13, t.muted, false, true);
            return;
        }
        self.begin_list(142, 294, self.p.rows.len().div_ceil(2) as i32 * 50 - 6);
        for i in 0..self.p.rows.len() {
            let j = i as i32;
            self.button(
                [18 + j % 2 * 244, 142 + j / 2 * 50 - self.p.scroll, 237, 44],
                &self.p.rows[i].clone(),
                Action::Tray(i, false),
                false,
            )
        }
        self.end_list();
        self.icon(
            [18, 449, 44, 38],
            "\u{e76b}",
            tr!("Anterior"),
            Action::Scroll(-12),
            true,
        );
        self.icon(
            [453, 449, 44, 38],
            "\u{e76c}",
            tr!("Siguiente"),
            Action::Scroll(12),
            true,
        );
        b.text(
            &format!(
                "{} / {}",
                (self.p.scroll + 299) / 300 + 1,
                self.p.rows.len().div_ceil(12).max(1)
            ),
            [80, 449, 358, 38],
            14,
            t.fg,
            true,
            true,
        );
    }
}
