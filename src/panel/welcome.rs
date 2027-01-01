//! La bienvenida en cuatro pasos y la tarjeta con lo nuevo o con una pregunta.
use super::*;
use crate::{
    brand, glass, profiles, rank,
    welcome::{Bar, Candidate, Do, Note, NEWS, STEPS, STYLES},
};

const LEFT: i32 = 28;
const WIDE: i32 = 704;
const HEAD: i32 = 96;
const FOOT: i32 = 500;
/// Miniatura de cada estilo.
const SHOT: [i32; 2] = [344, 150];
const APP: [i32; 2] = [232, 46];
const TITLES: [(&str, &str); STEPS] = [
    (
        "Elegí un estilo",
        "Se aplica al tocarlo y lo podés cambiar cuando quieras.",
    ),
    (
        "Traé tus aplicaciones",
        "Las de tu barra de Windows ya vienen marcadas. Sumá las que quieras.",
    ),
    (
        "La barra de Windows",
        "No cambia nada hasta que lo aceptes.",
    ),
    ("Listo", "Con estos tres gestos alcanza para empezar."),
];
fn fits(app: &Candidate, find: &str) -> bool {
    find.is_empty() || rank::fold(&app.name).contains(find)
}
impl Panel {
    pub(super) fn news_height(&self) -> i32 {
        match self.welcome.note {
            Note::News => 66 + NEWS.len() as i32 * 78 + 58,
            Note::Login | Note::Bar => 236,
        }
    }
}
impl Painter<'_> {
    pub(super) fn welcome(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let step = self.p.welcome.step.min(STEPS - 1);
        brand::logo(b, [LEFT, 24, 48], t);
        let (title, about) = TITLES[step];
        let room = if step == 0 { 388 } else { 600 };
        b.text(tr!(title), [92, 22, room, 32], 22, t.fg, true, false);
        b.text(tr!(about), [92, 52, room, 24], 13, t.muted, false, false);
        if step == 0 {
            // Cada idioma con su nombre, para encontrarlo sin entender el otro.
            for (i, (name, id)) in [("English", "en"), ("Español", "es")]
                .into_iter()
                .enumerate()
            {
                let area = [LEFT + WIDE - 224 + i as i32 * 94, 30, 90, 32];
                let on = c.language == id;
                self.button(area, name, Action::Set("language", id), on);
                self.option(true, on)
            }
        }
        match step {
            0 => self.styles(c),
            1 => self.candidates(),
            2 => self.taskbar(),
            _ => self.gestures(),
        }
        let last = step + 1 == STEPS;
        if !last {
            let skip = tr!("Saltar la bienvenida");
            self.button(
                [LEFT, FOOT, 168, 38],
                skip,
                Action::Welcome(Do::Skip),
                false,
            )
        }
        // En qué paso va, para quien mira; los lectores lo tienen en el título.
        for i in 0..STEPS as i32 {
            let on = i as usize == step;
            let color = if on { t.accent } else { t.soft(0.25) };
            b.rect(348 + i * 18, FOOT + 15, 8, 8, 4, color)
        }
        if step > 0 {
            let back = Action::Welcome(Do::Before);
            self.button([LEFT + WIDE - 252, FOOT, 96, 38], tr!("Atrás"), back, false)
        }
        let pending = step == 2 && self.p.welcome.bar != self.p.welcome.now;
        let text = match step {
            _ if last => tr!("Empezar"),
            2 if pending => tr!("Aceptar y seguir"),
            _ => crate::lang::pick("Seguir", "Next"),
        };
        let next = Action::Welcome(Do::Next);
        self.button([LEFT + WIDE - 148, FOOT, 148, 38], text, next, true);
        if !self.p.status.is_empty() {
            let status = self.p.status.clone();
            b.text(&status, [LEFT, 474, WIDE, 22], 12, t.fg, false, true)
        }
    }
    fn styles(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let k = b.w as f32 / self.b_w() as f32;
        // Las miniaturas no dependen de lo elegido: se dibujan una vez y de a una por cuadro.
        self.p.thumbs.pending = false;
        let mut room = 1;
        for (i, (id, about)) in STYLES.into_iter().enumerate() {
            let about = tr!(about);
            let (col, row) = (i as i32 % 2, i as i32 / 2);
            let [w, h] = SHOT;
            let (x, y) = (LEFT + col * (w + 16), HEAD + row * (h + 42));
            if !self.p.thumbs.done.contains_key(id) {
                if room == 0 {
                    self.p.thumbs.pending = true
                } else if let Some(own) = profiles::apply(c, id) {
                    room -= 1;
                    let own_t = Theme::with(&own, &self.p.wall, own.blur && glass::active());
                    let px = SHOT.map(|v| (v as f32 * k).round() as i32);
                    let photo = self.p.welcome.photo.as_ref();
                    let mut icons = crate::draw::Cache::default();
                    let k = k * w as f32 / 620.;
                    let shot = look::miniature(&own, &own_t, px, k, photo, &mut icons);
                    self.p.thumbs.done.insert(id.into(), shot);
                }
            }
            match self.p.thumbs.done.get(id) {
                Some(shot) => b.place(shot, [x, y, w, h]),
                None => b.rect(x, y, w, h, 11, self.surface),
            }
            let area = [x, y, w, h + 34];
            let around = [x - 3, y - 3, w + 6, h + 6];
            let on = c.profile == id;
            if on {
                b.stroke(around, 14, 2., t.accent)
            } else if self.p.over.is_some_and(|o| o.0 == area) {
                b.stroke(around, 14, 1., t.soft(0.5))
            }
            let name = profiles::find(id).map_or(id.into(), |f| f.name);
            let wide = b.measure(&name, 13, true) + 12;
            b.text(&name, [x + 4, y + h + 5, wide, 26], 13, t.fg, true, false);
            let rest = [x + 4 + wide, y + h + 5, w - wide - 8, 26];
            b.text(about, rest, 12, t.muted, false, false);
            let name = say!("Estilo {name}. {about}", "{name} style. {about}");
            self.push(area, &name, Action::Welcome(Do::Style(i)));
            self.option(true, on)
        }
    }
    fn candidates(&mut self) {
        let (b, t) = (self.b, self.t);
        let find = rank::fold(self.p.find.trim());
        let typed = if self.p.find.is_empty() {
            tr!("Escribí para filtrar").into()
        } else {
            self.p.find.clone()
        };
        let shown = self.p.find.is_empty();
        b.rect(LEFT, HEAD - 6, WIDE, 34, t.inner, self.surface);
        b.text(
            "\u{e721}",
            [LEFT + 6, HEAD - 6, 30, 34],
            14,
            t.muted,
            false,
            true,
        );
        let color = if shown { t.muted } else { t.fg };
        b.text(
            &typed,
            [LEFT + 40, HEAD - 6, WIDE - 60, 34],
            13,
            color,
            false,
            false,
        );
        let list: Vec<_> = self.p.welcome.apps.iter().cloned().enumerate().collect();
        let list: Vec<_> = list.into_iter().filter(|v| fits(&v.1, &find)).collect();
        let (top, height) = (HEAD + 36, 474 - HEAD - 36);
        let [w, h] = APP;
        let parts = [
            (tr!("En tu barra de Windows"), true),
            (tr!("Otras que tenés instaladas"), false),
        ];
        let rows = |n: usize| (n as i32 + 2) / 3;
        let count = |bar: bool| list.iter().filter(|v| v.1.taskbar == bar).count();
        let total = parts
            .iter()
            .map(|p| count(p.1))
            .filter(|n| *n > 0)
            .map(|n| 34 + rows(n) * h)
            .sum::<i32>();
        self.begin_list(top, height, total);
        let mut y = top - self.p.scroll;
        for (title, bar) in parts {
            if count(bar) == 0 {
                continue;
            }
            b.text(
                title,
                [LEFT + 4, y + 4, WIDE, 28],
                13,
                t.accent,
                true,
                false,
            );
            y += 34;
            for (n, (i, app)) in list.iter().filter(|v| v.1.taskbar == bar).enumerate() {
                let (x, y) = (LEFT + n as i32 % 3 * (w + 4), y + n as i32 / 3 * h);
                let area = [x, y, w, h - 6];
                let state = if app.on { "marcada" } else { tr!("sin marcar") };
                let name = format!("{}, {state}", app.name);
                if y + h > top && y < top + height {
                    if app.on {
                        b.rect(x, y, w, h - 6, t.inner, self.surface)
                    }
                    b.icon(&mut self.p.icons, &app.path, &app.name, x + 8, y + 8, 24);
                    let text = [x + 40, y, w - 74, h - 6];
                    b.text(&app.name, text, 13, t.fg, false, false);
                    let check = if app.on { "\u{e73d}" } else { "\u{e739}" };
                    let color = if app.on { t.accent } else { t.muted };
                    b.text(check, [x + w - 32, y, 24, h - 6], 16, color, false, true)
                }
                self.target(area, &name, Action::Welcome(Do::App(*i)));
                self.toggles(app.on, &app.name, "")
            }
            y += rows(count(bar)) * h
        }
        self.end_list();
        if list.is_empty() {
            let text = if self.p.welcome.reading {
                tr!("Buscando tus aplicaciones…")
            } else {
                tr!("Ninguna se llama así")
            };
            b.text(text, [LEFT, top, WIDE, 80], 14, t.muted, false, true)
        }
    }
    /// Una pantalla con cada una de las tres opciones.
    fn screen(&self, [x, y, w, h]: Area, bar: Bar) {
        let (b, t) = (self.b, self.t);
        b.rect(x, y, w, h, 8, t.soft(0.12));
        b.outline([x, y, w, h], 8, t.soft(0.25));
        // Lo de VEIL, igual en las tres: barra arriba y dock.
        b.rect(x + 1, y + 1, w - 2, 9, 4, t.soft(0.2));
        b.rect(x + w / 2 - 12, y + 4, 24, 3, 1, t.fg);
        let dock = if bar == Bar::Leave { h - 38 } else { h - 24 };
        b.rect(x + w / 2 - 44, y + dock, 88, 17, 8, t.accent);
        for i in 0..5 {
            b.rect(
                x + w / 2 - 36 + i * 15,
                y + dock + 4,
                9,
                9,
                3,
                t.panel | 0xff000000,
            )
        }
        match bar {
            // La de Windows: a la vista, asomada o ausente.
            Bar::Leave => {
                b.rect(x + 1, y + h - 14, w - 2, 13, 4, t.muted);
                for i in 0..4 {
                    b.rect(
                        x + w / 2 - 20 + i * 11,
                        y + h - 11,
                        7,
                        7,
                        2,
                        t.panel | 0xff000000,
                    )
                }
            }
            Bar::Hide => b.rect(x + w / 2 - 50, y + h - 4, 100, 3, 1, t.muted),
            Bar::Replace => {}
        }
    }
    fn taskbar(&mut self) {
        let (b, t) = (self.b, self.t);
        let told = [
            (
                tr!("Usar VEIL en su lugar"),
                tr!(
                    "VEIL ocupa su lugar mientras está abierto. Si se cierra o falla, vuelve sola."
                ),
                tr!("Para volver: Ctrl + Alt + Mayús + T, o clic derecho en el logo → Barra."),
            ),
            (
                tr!("Que se oculte sola"),
                tr!("Windows la esconde y aparece al llevar el puntero al borde."),
                tr!("Para volver: Personalización → Barra. Sigue así aunque cierres VEIL."),
            ),
            (
                tr!("Dejarla como está"),
                tr!("VEIL convive con ella y se acomoda encima."),
                tr!("Es lo que tenés ahora. Podés elegir otra cosa más adelante."),
            ),
        ];
        let (w, h) = (224, 356);
        for (i, (bar, (name, what, back))) in Bar::ALL.into_iter().zip(told).enumerate() {
            let x = LEFT + i as i32 * (w + 16);
            let area = [x, HEAD, w, h];
            let on = self.p.welcome.bar == bar;
            let off = bar == Bar::Replace && self.p.welcome.fixed;
            b.rect(x, HEAD, w, h, 14, self.surface);
            if on {
                b.stroke(area, 14, 2., t.accent)
            }
            self.screen([x + 16, HEAD + 16, w - 32, 118], bar);
            let best = bar == Bar::Replace && !off;
            if best {
                let text = tr!("Recomendado");
                let wide = b.measure(text, 11, true) + 20;
                let tag = [x + w - 24 - wide, HEAD + 34, wide, 22];
                b.rect(tag[0], tag[1], tag[2], tag[3], 11, t.accent);
                b.text(text, tag, 11, t.panel | 0xff000000, true, true)
            }
            let color = if off { t.muted } else { t.fg };
            b.text(
                name,
                [x + 16, HEAD + 146, w - 32, 28],
                15,
                color,
                true,
                false,
            );
            b.paragraph(what, [x + 16, HEAD + 178, w - 32, 80], 4, 13, color);
            let back = if off {
                tr!("Windows cambió su barra por dentro y VEIL no puede ocultarla. Lo ves en Personalización → Avanzado.")
            } else if bar == self.p.welcome.now && bar != Bar::Leave {
                tr!("Es lo que tenés ahora.")
            } else if bar == Bar::Leave && bar != self.p.welcome.now {
                tr!("Vuelve a estar siempre a la vista.")
            } else {
                back
            };
            b.paragraph(back, [x + 16, HEAD + 262, w - 32, 90], 5, 12, t.muted);
            let state = if on {
                tr!("elegida")
            } else {
                tr!("sin elegir")
            };
            let action = if off {
                Action::Disabled(tr!("No disponible con esta versión de Windows"))
            } else {
                Action::Welcome(Do::Bar(bar))
            };
            self.glow(area, 14);
            let best = if best { tr!("Recomendado") } else { "" };
            self.push(
                area,
                &format!("{name}, {state}. {best} {what} {back}"),
                action,
            );
            let help = format!("{best} {what} {back}").trim_start().to_owned();
            self.says(Role::Radio, State::Chosen(on), name, &help)
        }
    }
    fn gestures(&mut self) {
        let (b, t) = (self.b, self.t);
        let key = &self.p.welcome.key;
        let find = if key.is_empty() {
            tr!("Un clic en el logo abre todas tus aplicaciones. Escribí lo que buscás.").into()
        } else {
            say!(
                "{key}, o un clic en el logo. Después escribí lo que buscás.",
                "{key}, or a click on the logo. Then type what you’re looking for."
            )
        };
        let list = [
            ("\u{e721}", tr!("Buscar y abrir"), find),
            (
                "\u{e713}",
                tr!("Personalizar"),
                tr!("Clic derecho en el logo → Personalización. Todo se puede deshacer con Ctrl + Z.")
                    .into(),
            ),
            (
                "\u{e7e8}",
                tr!("Salir"),
                tr!("Clic derecho en el logo → Salir de VEIL. Tu barra de Windows vuelve sola.").into(),
            ),
        ];
        for (i, (icon, name, text)) in list.into_iter().enumerate() {
            let y = HEAD + 8 + i as i32 * 116;
            b.rect(LEFT, y, WIDE, 100, 14, self.surface);
            b.rect(LEFT + 20, y + 22, 56, 56, 16, t.accent);
            let on = t.panel | 0xff000000;
            b.text(icon, [LEFT + 20, y + 22, 56, 56], 24, on, false, true);
            b.text(name, [LEFT + 98, y + 20, 560, 28], 16, t.fg, true, false);
            b.paragraph(&text, [LEFT + 98, y + 50, 580, 44], 2, 14, t.muted)
        }
    }
    pub(super) fn news(&mut self) {
        let (b, t) = (self.b, self.t);
        let (w, h) = self.p.size();
        let y = h - 54;
        if self.p.welcome.note != Note::News {
            let (text, yes, no, what) = if self.p.welcome.note == Note::Login {
                (
                    tr!("Windows lo abre apenas entrás, con una tarea que es solo de tu usuario. Lo cambiás cuando quieras en Personalización → Avanzado."),
                    tr!("Sí, abrirlo solo"),
                    tr!("No, gracias"),
                    Do::Login(true),
                )
            } else {
                (
                    tr!("Ahora tenés dos: la de Windows y la de VEIL. VEIL puede ocupar su lugar mientras está abierto; si se cierra o falla, la de Windows vuelve sola."),
                    tr!("Sí, ocultarla"),
                    tr!("Dejar las dos"),
                    Do::Take,
                )
            };
            b.paragraph(text, [20, 62, w - 40, 90], 4, 14, t.fg);
            let status = self.p.status.clone();
            b.text(&status, [20, y - 30, w - 40, 24], 12, t.muted, false, false);
            let half = (w - 48) / 2;
            self.button([20, y, half, 38], yes, Action::Welcome(what), true);
            self.button([28 + half, y, half, 38], no, Action::Close, false);
            return;
        }
        for (i, (icon, name, text)) in NEWS.into_iter().enumerate() {
            let (name, text) = (tr!(name), tr!(text));
            let y = 62 + i as i32 * 78;
            b.text(icon, [18, y, 34, 34], 20, t.accent, false, true);
            b.text(name, [62, y - 2, w - 80, 26], 14, t.fg, true, false);
            b.paragraph(text, [62, y + 24, w - 82, 44], 2, 13, t.muted)
        }
        self.button([20, y, w - 40, 38], tr!("Entendido"), Action::Close, true)
    }
}

/// Datos inventados para dibujar los pasos y las tarjetas.
impl Panel {
    pub fn sample_welcome(&mut self, case: usize) {
        self.welcome.step = case;
        self.welcome.key = "Ctrl + Alt + O".into();
        self.welcome.note = [Note::News, Note::Login, Note::Bar][case % 3];
        self.welcome.apps = (0..31)
            .map(|i| Candidate {
                name: format!("Aplicación {i}"),
                path: format!("veil:{i}"),
                on: i < 5 || i == 9,
                taskbar: i < 7,
            })
            .collect()
    }
}
