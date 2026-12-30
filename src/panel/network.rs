use super::*;
impl Painter<'_> {
    pub(super) fn network(&mut self, unit: i32) {
        let (b, t) = (self.b, self.t);
        b.text("\u{e701}", [17, 54, 38, 40], 20, t.accent, false, true);
        b.text(self.p.system.net, [60, 54, 250, 40], 17, t.fg, true, false);
        self.icon(
            [344, 57, 36, 34],
            "\u{e72c}",
            tr!("Actualizar"),
            Action::Page(Page::Network),
            true,
        );
        if !self.p.status.is_empty() {
            b.text(&self.p.status, [19, 97, 365, 30], 13, t.muted, false, false)
        }
        self.begin_list(128, 230, self.p.networks.len() as i32 * unit - 5);
        for i in 0..self.p.networks.len() {
            let n = &self.p.networks[i];
            let y = 128 + i as i32 * unit - self.p.scroll;
            let h = unit - 5;
            let label = n.ssid.clone();
            b.rect(
                17,
                y,
                366,
                h,
                t.inner,
                if n.connected { t.tile } else { self.surface },
            );
            b.text(&label, [29, y, 191, h], 14, t.fg, n.connected, false);
            b.figures(
                &format!("{}%", n.quality),
                [218, y, 52, h],
                12,
                t.muted,
                false,
            );
            let detail = if n.connected {
                tr!("Conectada")
            } else if n.saved {
                tr!("Conectar")
            } else {
                tr!("Configurar")
            };
            b.text(detail, [270, y, 110, h], 13, t.accent, true, true);
            self.target(
                [17, y, 366, h],
                &format!("{label}: {detail}"),
                if n.saved && !n.connected {
                    Action::Connect(i)
                } else {
                    settings("network-wifi")
                },
            );
        }
        self.end_list();
        // Mientras consulta todavía no se sabe si hay redes.
        if self.p.networks.is_empty() && !self.p.status.starts_with(tr!("Consultando")) {
            b.text(
                tr!("No hay redes Wi-Fi a la vista"),
                [17, 190, 366, 34],
                15,
                t.fg,
                true,
                true,
            );
            self.button(
                [90, 232, 220, 38],
                tr!("Encender Wi-Fi en Windows"),
                settings("network-wifi"),
                true,
            )
        }
        for (i, (name, path)) in [
            ("Wi-Fi", "network-wifi"),
            ("VPN", "network-vpn"),
            ("Ethernet", "network-ethernet"),
            (tr!("Avión"), "network-airplanemode"),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                [17 + 93 * i as i32, 400, 87, 36],
                name,
                settings(path),
                false,
            )
        }
        self.icon(
            [16, 362, 35, 34],
            "\u{e76b}",
            tr!("Anterior"),
            Action::Scroll(-5),
            false,
        );
        self.icon(
            [348, 362, 35, 34],
            "\u{e76c}",
            tr!("Siguiente"),
            Action::Scroll(5),
            false,
        );
        self.button(
            [68, 362, 264, 34],
            tr!("Permisos de ubicación"),
            settings("privacy-location"),
            false,
        );
    }
}
