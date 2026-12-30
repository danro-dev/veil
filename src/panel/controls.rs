use super::*;
impl Painter<'_> {
    pub(super) fn controls(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        match self.p.page {
            Page::System => {
                for (i, (label, key)) in crate::catalog::LINKS.into_iter().enumerate() {
                    let r = [17 + i as i32 % 3 * 163, 94 + i as i32 / 3 * 50, 157, 43];
                    if key == Cmd::Widgets && !c.widgets {
                        self.button(r, tr!("Calendario"), Action::Page(Page::Calendar), false)
                    } else {
                        self.button(r, tr!(label), Action::System(key), false)
                    }
                }
                self.button(
                    [343, 394, 157, 43],
                    tr!("Configuración"),
                    settings(""),
                    false,
                );
                for (i, (label, path)) in [
                    ("VPN", "network-vpn"),
                    (tr!("Concentración"), "quiethours"),
                    (tr!("Seguridad"), "windowsdefender"),
                ]
                .into_iter()
                .enumerate()
                {
                    self.button(
                        [17 + 163 * i as i32, 444, 157, 43],
                        label,
                        settings(path),
                        false,
                    )
                }
            }
            Page::Sidebar => {
                for (i, (name, icon, path)) in [
                    (tr!("Archivos"), "\u{e8b7}", "explorer.exe"),
                    (tr!("Notas"), "\u{e70f}", "notepad.exe"),
                    (tr!("Calculadora"), "\u{e8ef}", "calc.exe"),
                    (tr!("Captura"), "\u{e722}", "ms-screenclip:"),
                    (
                        tr!("Fondo"),
                        "\u{e790}",
                        "ms-settings:personalization-background",
                    ),
                    (tr!("Papelera"), "\u{e74d}", "shell:RecycleBinFolder"),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 18 + i as i32 % 3 * 128;
                    let y = 96 + i as i32 / 3 * 83;
                    b.rect(x, y, 120, 76, t.inner * 3 / 2, self.surface);
                    b.text(icon, [x, y + 8, 120, 32], 20, t.accent, false, true);
                    b.text(name, [x, y + 40, 120, 26], 13, t.fg, false, true);
                    self.target([x, y, 120, 76], name, Action::Launch(path.into()))
                }
                b.text(
                    &format!(
                        "{}    ·    {}    ·    {}",
                        self.p.system.net, self.p.system.sound, self.p.system.power
                    ),
                    [18, 267, 376, 40],
                    14,
                    t.fg,
                    true,
                    true,
                );
                self.button(
                    [18, 366, 376, 36],
                    tr!("Sistema y escritorio"),
                    Action::Page(Page::System),
                    false,
                );
            }
            _ => unreachable!(),
        }
    }
}
