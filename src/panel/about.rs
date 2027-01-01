//! «Acerca de VEIL»: versión, novedades, ayuda y licencias.
use super::{settings::*, *};
use crate::{brand, compat, setup, welcome};

/// Un texto que viene dentro del programa: se puede leer aunque falten los archivos de al lado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paper {
    Help,
    Licences,
}
impl Paper {
    pub fn file(self) -> &'static str {
        match self {
            Self::Help => tr!("Ayuda de VEIL.md"),
            Self::Licences => tr!("Licencias.txt"),
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Self::Help if crate::lang::spanish() => include_str!("../../docs/AYUDA.md"),
            Self::Help => include_str!("../../docs/HELP.md"),
            Self::Licences => include_str!("../../docs/LICENCIAS.txt"),
        }
    }
}

impl Painter<'_> {
    pub(super) fn about(&mut self, unit: i32, c: &Config) {
        let (b, t) = (self.b, self.t);
        self.heading(tr!("Acerca de VEIL"));
        let y = TOP + 50;
        brand::logo(b, [self.l.text, y, 72], t);
        let x = self.l.text + 92;
        let line = |y, h, size, col, bold, text: &str| {
            b.text(text, [x, y, self.l.edge - x, h], size, col, bold, false)
        };
        line(y, 30, 20, t.fg, true, "VEIL");
        let version = say!("Versión {}", "Version {}", env!("CARGO_PKG_VERSION"));
        line(y + 28, 22, 13, t.fg, false, &version);
        let windows = say!(
            "Windows 11, compilación {}",
            "Windows 11, build {}",
            compat::build()
        );
        line(y + 48, 22, 13, t.muted, false, &windows);
        let mut rows = self.p.update_rows();
        rows.extend([
            Row::pair(
                tr!("Hecho por Danro"),
                (tr!("★  Dar una estrella"), Action::Launch(setup::PROJECT.into())),
                (tr!("Ver su perfil"), Action::Launch(setup::PROFILE.into())),
            ),
            Row::note(
                tr!("Es gratis y de código abierto. Una estrella en GitHub ayuda a que más gente lo encuentre."),
                2,
            ),
            Row::button(tr!("Qué cambió"), tr!("Ver"), Action::Welcome(welcome::Do::News)),
            Row::button(tr!("Ayuda"), tr!("Leer la ayuda"), Action::Read(Paper::Help)),
            Row::button(tr!("Licencias"), tr!("Leer las licencias"), Action::Read(Paper::Licences)),
            Row::note(
                tr!("Hecho en Rust, con bibliotecas de código abierto. Los iconos y la letra son de Windows."),
                2,
            ),
            Row::note(
                tr!("Inspirado en illogical-impulse, de end-4, en Hyprland y en el dock de macOS. VEIL es independiente de esos proyectos y de Microsoft."),
                2,
            ),
        ]);
        self.rows_list(rows, y + 88, unit, c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Una biblioteca nueva sin su licencia, o una que ya no está.
    #[test]
    fn licences_match_what_is_linked() {
        let lock = include_str!("../../Cargo.lock").replace("\r\n", "\n");
        let packages: Vec<_> = lock
            .split("[[package]]\n")
            .skip(1)
            .filter_map(|p| {
                let mut value = p.lines().filter_map(|l| l.split_once(" = "));
                let name = value.next()?.1.trim_matches('"');
                Some(format!("{name} {}", value.next()?.1.trim_matches('"')))
            })
            .collect();
        let text = Paper::Licences.text();
        let told: Vec<_> = text
            .lines()
            .skip(2)
            .take_while(|l| !l.trim().is_empty())
            .filter_map(|l| l.split_once(" · "))
            .map(|(name, _)| name)
            .filter(|n| {
                n.split_once(' ')
                    .is_some_and(|(_, v)| v.starts_with(char::is_numeric))
            })
            .collect();
        for name in &told {
            assert!(packages.iter().any(|p| p == name), "sobra {name}")
        }
        // Lo que VEIL pide directamente tiene que estar sí o sí.
        for name in [
            "serde",
            "toml",
            "png",
            "windows",
            "windows-sys",
            "webview2-com",
        ] {
            assert!(
                told.iter().any(|t| t.split(' ').next() == Some(name)),
                "falta {name}"
            )
        }
        assert!(told.len() > 25, "{}", told.len())
    }
}
