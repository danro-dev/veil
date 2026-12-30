use super::*;
impl Painter<'_> {
    pub(super) fn music(&mut self, c: &Config) {
        use crate::media::Order::*;
        use crate::mixer::Change::*;
        use Action::Player;
        let (b, t) = (self.b, self.t);
        let Some(s) = self.p.song().cloned() else {
            let off = !c.privacy.music;
            b.text(
                if off {
                    tr!("Apagada en Privacidad")
                } else {
                    tr!("Nada en reproducción")
                },
                [18, 72, 368, 56],
                16,
                t.fg,
                true,
                true,
            );
            self.button(
                [92, 136, 220, 38],
                if off {
                    tr!("Cambiarlo")
                } else {
                    tr!("Ajustes de música")
                },
                Action::Settings(if off {
                    section::PRIVACY
                } else {
                    section::MEDIA
                }),
                false,
            );
            return;
        };
        let accent = s
            .cover
            .as_ref()
            .and_then(|a| a.color)
            .filter(|col| c.media_accent && !t.contrast && crate::theme::ratio(*col, t.panel) >= 3.)
            .unwrap_or(t.accent);
        if let Some(art) = &s.cover {
            b.cover(art, [18, 54, 112, 112], t.inner, t)
        } else {
            b.rect(18, 54, 112, 112, t.inner, t.tile);
            b.glyph("\u{e8d6}", [18, 54, 112, 112], 42, t.accent);
        }
        b.text(&s.title, [146, 54, 240, 28], 16, t.fg, true, false);
        b.text(&s.artist, [146, 82, 240, 24], 13, t.muted, false, false);
        b.glyph("\u{e8d6}", [146, 106, 18, 22], 13, t.muted);
        b.text(
            &crate::shell::stem(&s.app),
            [168, 106, 218, 22],
            12,
            t.muted,
            false,
            false,
        );
        let id = &s.id;
        let can = s.can;
        for (i, (enabled, g, name, order)) in [
            (
                can.shuffle,
                "\u{e8b1}",
                tr!("Aleatorio"),
                Shuffle(id.clone()),
            ),
            (
                can.previous,
                "\u{e892}",
                tr!("Anterior"),
                Previous(id.clone()),
            ),
            (
                if s.playing { can.pause } else { can.play },
                if s.playing { "\u{e769}" } else { "\u{e768}" },
                if s.playing {
                    tr!("Pausar")
                } else {
                    tr!("Reproducir")
                },
                Toggle(id.clone()),
            ),
            (can.next, "\u{e893}", tr!("Siguiente"), Next(id.clone())),
            (can.repeat, "\u{e8ee}", tr!("Repetir"), Repeat(id.clone())),
        ]
        .into_iter()
        .enumerate()
        {
            if enabled {
                let area = [146 + i as i32 * 48, 132, 44, 36];
                if i == 2 {
                    b.rect(area[0], 132, 44, 36, t.inner, t.tile)
                }
                b.glyph(g, area, 17, if i == 2 { accent } else { t.fg });
                self.target(area, name, Player(order));
            }
        }
        let time = |v: f64| format!("{}:{:02}", v as u64 / 60, v as u64 % 60);
        let at = self
            .p
            .destination
            .unwrap_or_else(|| s.at(std::time::Instant::now()));
        let track = |y, f: f64, color| {
            let n = (264. * f.clamp(0., 1.)) as i32;
            b.rect(70, y - 2, 264, 4, 2, t.soft(0.25));
            if n > 0 {
                b.rect(70, y - 2, n, 4, 2, color)
            }
            b.rect(64 + n, y - 6, 12, 12, 6, color);
        };
        if s.length > 0. {
            track(194, at / s.length, accent);
            for (x, label, delta) in [
                (18, time(at), -10.),
                (342, format!("-{}", time((s.length - at).max(0.))), 10.),
            ] {
                let area = [x, 178, 44, 32];
                b.figures(&label, area, 12, t.muted, false);
                if can.seek {
                    self.target(
                        area,
                        if delta < 0. {
                            tr!("Retroceder 10 segundos")
                        } else {
                            tr!("Adelantar 10 segundos")
                        },
                        Player(Seek(id.clone(), (at + delta).clamp(0., s.length))),
                    )
                }
            }
            if can.seek {
                self.p.tracks.push(([61, 178, 282, 32], Slider::Seek))
            }
        }
        if let Some((_, level)) = self
            .p
            .music
            .volume
            .as_ref()
            .filter(|(a, _)| a == &s.app)
            .cloned()
        {
            self.icon(
                [18, 211, 36, 32],
                if level.muted { "\u{e74f}" } else { "\u{e767}" },
                tr!("Silenciar o activar"),
                Player(Mix(s.app.clone(), Mute)),
                level.muted,
            );
            self.toggles(level.muted, tr!("Silenciar"), "");
            track(227, level.value as f64 / 100., t.accent);
            self.p.tracks.push(([61, 211, 282, 32], Slider::App));
            b.figures(
                &format!("{}%", level.value),
                [342, 211, 44, 32],
                12,
                t.muted,
                false,
            );
        } else {
            b.text(
                tr!("Volumen de la aplicación no disponible"),
                [18, 212, 368, 28],
                12,
                t.muted,
                false,
                true,
            )
        }
        if self.p.music.sessions.len() > 1 {
            for (i, other) in self
                .p
                .music
                .sessions
                .clone()
                .into_iter()
                .take(3)
                .enumerate()
            {
                self.button(
                    [18 + 124 * i as i32, 256, 118, 34],
                    &crate::shell::stem(&other.app),
                    Player(Choose(Some(other.id.clone()))),
                    other.id == *id,
                );
            }
        }
    }
}
