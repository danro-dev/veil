//! Páginas de Bluetooth, de salida y micrófono, y de lo que se puede expulsar.
use super::*;
use crate::{
    blue::{Kind, Thing, Work},
    drives::{Drive, Out},
    output::End,
    quick::{Shown, Tile},
};

/// Lo que se puede pedir en la página de Bluetooth.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Search(bool),
    /// Olvidar pregunta la primera vez.
    Ask(String, Work),
    /// No olvidar.
    Keep,
    /// Si los números coinciden.
    Match(bool),
}
const HEAD: i32 = 58;
const LEFT: i32 = 18;
const WIDE: i32 = 376;
/// El interruptor de arriba.
const SWITCH: i32 = 60;
const QUESTION: i32 = 98;
const ROW: i32 = 56;
const FOOT: i32 = 76;
/// Filas a la vista antes de desplazar.
const SHOWN: usize = 6;
const END: i32 = 46;
const TITLE: i32 = 30;
const TALLEST: i32 = 400;
/// Una pregunta con sus dos respuestas.
struct Question {
    text: String,
    yes: (&'static str, Action),
    /// Sin segunda respuesta solo se avisa.
    no: Option<(&'static str, Action)>,
}
impl Panel {
    fn blue_question(&self) -> Option<Question> {
        let ask = |what| Action::Blue(what);
        if let Some(pin) = &self.blue.pin {
            return Some(if pin.compare {
                Question {
                    text: say!(
                        "¿«{}» muestra el número {}?",
                        "Does “{}” show the number {}?",
                        pin.name,
                        pin.digits
                    ),
                    yes: (tr!("Sí, es el mismo"), ask(Do::Match(true))),
                    no: Some((tr!("No"), ask(Do::Match(false)))),
                }
            } else {
                Question {
                    text: say!(
                        "Escribí {} en «{}» y Enter",
                        "Type {} on “{}” and press Enter",
                        pin.digits,
                        pin.name
                    ),
                    yes: (tr!("Entendido"), ask(Do::Match(false))),
                    no: None,
                }
            });
        }
        if let Some(id) = &self.forget {
            let t = self.blue.things.iter().find(|t| t.id() == id)?;
            return Some(Question {
                text: say!(
                    "«{}» se borra de Windows. Para volver a usarlo hay que vincularlo de nuevo.",
                    "“{}” is removed from Windows. To use it again you’ll have to pair it again.",
                    t.name
                ),
                yes: (tr!("Olvidar"), ask(Do::Ask(id.clone(), Work::Forget))),
                no: Some((tr!("Cancelar"), ask(Do::Keep))),
            });
        }
        let own = self.quick.ask.as_ref()?;
        Some(Question {
            text: own.text.clone(),
            yes: (own.yes, Action::Quick(Tap::Yes)),
            no: Some((tr!("Cancelar"), Action::Quick(Tap::No))),
        })
    }
    pub(super) fn bluetooth_height(&self) -> i32 {
        let ask = if self.blue_question().is_some() {
            QUESTION
        } else {
            0
        };
        let rows = self.blue.things.len().clamp(1, SHOWN) as i32;
        HEAD + SWITCH + ask + rows * ROW + FOOT + 8
    }
    fn ends_height(&self) -> i32 {
        let part = |list: &[End]| TITLE + list.len().max(1) as i32 * END;
        part(&self.outputs.outputs) + part(&self.outputs.inputs)
    }
    pub(super) fn outputs_height(&self) -> i32 {
        HEAD + self.ends_height().min(TALLEST) + FOOT
    }
    pub(super) fn drives_height(&self) -> i32 {
        let n = self.drives.drives.len() + self.drives.out.len();
        HEAD + n.clamp(1, SHOWN) as i32 * ROW + self.drives_foot()
    }
    /// La aclaración solo ocupa lugar cuando la hay.
    fn drives_foot(&self) -> i32 {
        FOOT - if self.drives.held.is_some() { 0 } else { 22 }
    }
}
impl Painter<'_> {
    fn question(&mut self, y: i32, q: Question) {
        let (b, t) = (self.b, self.t);
        b.rect(LEFT, y, WIDE, 90, t.inner * 3 / 2, t.soft(0.1));
        b.paragraph(&q.text, [LEFT + 14, y + 8, WIDE - 28, 40], 2, 13, t.fg);
        let half = if q.no.is_some() { 168 } else { WIDE - 28 };
        self.button([LEFT + 14, y + 50, half, 34], q.yes.0, q.yes.1, true);
        if let Some((text, a)) = q.no {
            self.button([LEFT + 194, y + 50, 168, 34], text, a, false)
        }
    }
    /// Aclaración y dos botones al pie.
    fn foot(&mut self, said: &str, left: (&str, Action, bool), right: (&str, Action)) {
        let y = self.p.size().1 - FOOT;
        let half = (WIDE - 8) / 2;
        self.b
            .text(said, [LEFT, y, WIDE, 24], 12, self.t.muted, false, true);
        self.button([LEFT, y + 26, half, 38], left.0, left.1, left.2);
        self.button([LEFT + half + 8, y + 26, half, 38], right.0, right.1, false)
    }
    pub(super) fn bluetooth(&mut self) {
        let (b, t) = (self.b, self.t);
        let shown = self.p.quick.shown(Tile::Bluetooth);
        let on = shown == Some(Shown::On);
        let state = match shown {
            Some(Shown::On) => tr!("Encendido"),
            Some(Shown::Off) => tr!("Apagado"),
            Some(Shown::Working) => tr!("En curso…"),
            None if self.p.quick.fresh => tr!("Consultando…"),
            None => tr!("Este equipo no tiene, o Windows lo desactivó"),
        };
        b.rect(LEFT, HEAD, WIDE, SWITCH - 8, t.inner, self.surface);
        let col = if on { t.accent } else { t.muted };
        b.glyph("\u{e702}", [LEFT + 4, HEAD, 38, SWITCH - 8], 18, col);
        let area = [LEFT + 46, HEAD, 210, SWITCH - 8];
        b.text(state, area, 14, t.fg, on, false);
        if shown.is_some() {
            let area = [LEFT + WIDE - 112, HEAD + 9, 104, 34];
            let text = if on {
                crate::lang::pick("Apagar", "Turn off")
            } else {
                tr!("Encender")
            };
            let flip = Action::Quick(Tap::Flip(Tile::Bluetooth));
            self.named(area, text, "Bluetooth", flip, !on);
            self.toggles(on, "Bluetooth", state)
        }
        let mut y = HEAD + SWITCH;
        if let Some(q) = self.p.blue_question() {
            self.question(y, q);
            y += QUESTION
        }
        let list = self.p.blue.things.clone();
        let tall = self.p.size().1 - FOOT - y;
        if list.is_empty() {
            let text = match (on, self.p.blue.known) {
                (false, _) => tr!("Encendelo para ver tus dispositivos"),
                (_, false) => tr!("Buscando tus dispositivos…"),
                _ => tr!("Todavía no vinculaste ninguno"),
            };
            b.text(text, [LEFT, y, WIDE, ROW - 6], 14, t.muted, false, true)
        }
        self.begin_list(y, tall - 6, list.len() as i32 * ROW);
        for (i, one) in list.iter().enumerate() {
            self.thing(one, y + i as i32 * ROW - self.p.scroll)
        }
        self.end_list();
        let said = match (&self.p.blue, &self.p.status) {
            (b, _) if !b.said.is_empty() => b.said.clone(),
            (_, s) if !s.is_empty() => s.clone(),
            (b, _) if b.searching => tr!("Poné el aparato en modo de vinculación").into(),
            _ => String::new(),
        };
        let more = (tr!("Más en Windows  \u{2197}"), settings("bluetooth"));
        let search = Do::Search(!self.p.blue.searching);
        let (text, light) = match (on, self.p.blue.searching) {
            (false, _) => {
                return self.foot(
                    &said,
                    (
                        tr!("Buscar nuevos"),
                        Action::Disabled(tr!("Encendé el Bluetooth")),
                        false,
                    ),
                    more,
                )
            }
            (_, true) => (tr!("Dejar de buscar"), false),
            _ => (tr!("Buscar nuevos"), true),
        };
        self.foot(&said, (text, Action::Blue(search), light), more)
    }
    fn thing(&mut self, one: &Thing, y: i32) {
        let (b, t) = (self.b, self.t);
        let h = ROW - 6;
        let fill = if one.connected { t.tile } else { self.surface };
        b.rect(LEFT, y, WIDE, h, t.inner, fill);
        let col = if one.connected { t.accent } else { t.fg };
        b.glyph(one.kind.icon(), [LEFT + 4, y, 38, h], 17, col);
        let busy = self.p.blue.busy.clone();
        let own = busy.as_ref().filter(|w| one.ids.contains(&w.0));
        let alone = one.kind != Kind::Audio;
        let state = match (own, one.paired, one.connected) {
            (Some((_, work)), ..) => work.text().into(),
            (_, _, true) => one.battery.map_or(tr!("Conectado").into(), |n| {
                say!("Conectado · {n} %", "Connected · {n}%")
            }),
            // Un teclado o un ratón llaman ellos: Windows no tiene cómo llamarlos.
            (_, true, _) if alone => tr!("Se conecta solo al encenderlo").into(),
            (_, true, _) => tr!("Vinculado").into(),
            _ => tr!("Cerca, sin vincular").to_owned(),
        };
        let what = match (busy.is_some(), one.paired, one.connected) {
            (true, ..) => None,
            (_, false, _) => Some((tr!("Vincular"), Work::Pair)),
            (_, _, true) if !alone => Some((tr!("Desconectar"), Work::Leave)),
            (_, _, false) if !alone => Some((tr!("Conectar"), Work::Join)),
            _ => None,
        };
        let forget = one.paired && busy.is_none();
        let taken = if what.is_some() { 108 } else { 0 } + if forget { 38 } else { 0 };
        let room = WIDE - 46 - taken - 8;
        let area = [LEFT + 46, y + 5, room, 22];
        b.text(&one.name, area, 13, t.fg, one.connected, false);
        let area = [LEFT + 46, y + 25, room, 18];
        b.text(&state, area, 12, t.muted, false, false);
        let mut x = LEFT + WIDE - 8;
        if forget {
            x -= 34;
            let ask = Action::Blue(Do::Ask(one.id().into(), Work::Forget));
            let name = say!("Olvidar {}", "Remove {}", one.name);
            self.icon([x, y + 8, 34, 34], "\u{e74d}", &name, ask, false);
            x -= 4
        }
        if let Some((text, work)) = what {
            let ask = Action::Blue(Do::Ask(one.id().into(), work));
            let name = format!("{text} {}", one.name);
            self.named([x - 100, y + 8, 100, 34], text, &name, ask, !one.connected)
        }
    }
    pub(super) fn drives(&mut self) {
        let (b, t) = (self.b, self.t);
        let now = self.p.drives.clone();
        let n = now.drives.len() + now.out.len();
        if n == 0 {
            let (text, more) = if now.known {
                (
                    tr!("No hay nada para expulsar"),
                    tr!("Conectá un pendrive, un disco o una tarjeta y aparece acá"),
                )
            } else {
                (tr!("Buscando tus dispositivos…"), "")
            };
            b.text(text, [LEFT, HEAD, WIDE, 26], 14, t.fg, false, true);
            b.text(more, [LEFT, HEAD + 25, WIDE, 22], 12, t.muted, false, true)
        }
        let foot = self.p.size().1 - self.p.drives_foot();
        self.begin_list(HEAD, foot - HEAD - 2, n as i32 * ROW);
        let mut y = HEAD - self.p.scroll;
        for o in &now.out {
            self.taken(o, y);
            y += ROW
        }
        for d in &now.drives {
            self.drive(d, y);
            y += ROW
        }
        self.end_list();
        let said = match &now.held {
            Some(h) if h.refused => tr!("Hace falta una cuenta de administrador"),
            Some(_) => tr!("Guardá, cerrá lo que tengas abierto de ahí y probá de nuevo"),
            None => "",
        };
        b.text(said, [LEFT, foot, WIDE, 24], 12, t.muted, false, true);
        self.button(
            [LEFT, self.p.size().1 - FOOT + 26, WIDE, 38],
            tr!("Dispositivos en Windows  \u{2197}"),
            settings("connecteddevices"),
            false,
        )
    }
    /// Uno que ya se puede sacar.
    fn taken(&mut self, o: &Out, y: i32) {
        let (b, t) = (self.b, self.t);
        let h = ROW - 6;
        b.rect(LEFT, y, WIDE, h, t.inner, t.tile);
        b.glyph("\u{e73e}", [LEFT + 4, y, 38, h], 17, t.accent);
        let room = WIDE - 54;
        b.text(
            &o.title,
            [LEFT + 46, y + 5, room, 22],
            13,
            t.fg,
            true,
            false,
        );
        let area = [LEFT + 46, y + 25, room, 18];
        b.text(tr!("Ya lo podés sacar"), area, 12, t.muted, false, false)
    }
    fn drive(&mut self, d: &Drive, y: i32) {
        let (b, t) = (self.b, self.t);
        let h = ROW - 6;
        b.rect(LEFT, y, WIDE, h, t.inner, self.surface);
        b.glyph(d.kind.icon(), [LEFT + 4, y, 38, h], 17, t.fg);
        let busy = self.p.drives.busy.is_some();
        let own = self.p.drives.busy.as_ref() == Some(&d.id);
        let held = self.p.drives.held.clone().filter(|h| h.id == d.id);
        let (state, col) = match &held {
            _ if own => (tr!("Expulsando…").into(), t.muted),
            Some(h) => (h.text(), t.alert),
            None => (d.detail(), t.muted),
        };
        let taken = if busy { 0 } else { 108 };
        let room = WIDE - 46 - taken - 8;
        let title = d.title();
        b.text(&title, [LEFT + 46, y + 5, room, 22], 13, t.fg, false, false);
        b.text(&state, [LEFT + 46, y + 25, room, 18], 12, col, false, false);
        if busy {
            return;
        }
        let text = if held.is_some() {
            tr!("Reintentar")
        } else {
            tr!("Expulsar")
        };
        let area = [LEFT + WIDE - 108, y + 8, 100, 34];
        let name = say!("Expulsar {title}", "Eject {title}");
        self.named(area, text, &name, Action::Eject(d.id.clone()), false)
    }
    pub(super) fn outputs(&mut self) {
        let (b, t) = (self.b, self.t);
        let now = self.p.outputs.clone();
        let total = self.p.ends_height();
        self.begin_list(HEAD, total.min(TALLEST) - 4, total);
        let mut y = HEAD - self.p.scroll;
        for (title, icon, none, list) in [
            (
                tr!("Escuchás por"),
                "\u{e767}",
                tr!("No hay ninguna salida"),
                &now.outputs,
            ),
            (
                tr!("Hablás por"),
                "\u{e720}",
                tr!("No hay ningún micrófono"),
                &now.inputs,
            ),
        ] {
            let area = [LEFT + 4, y, WIDE, TITLE - 4];
            b.text(title, area, 13, t.accent, true, false);
            y += TITLE;
            if list.is_empty() {
                let area = [LEFT + 4, y, WIDE, END - 6];
                b.text(none, area, 13, t.muted, false, false);
                y += END
            }
            for e in list {
                let h = END - 6;
                let fill = if e.chosen { t.tile } else { self.surface };
                b.rect(LEFT, y, WIDE, h, t.inner, fill);
                let col = if e.chosen { t.accent } else { t.muted };
                let icon = if e.chosen { "\u{e73e}" } else { icon };
                b.glyph(icon, [LEFT + 4, y, 38, h], 15, col);
                let area = [LEFT + 46, y, WIDE - 56, h];
                b.text(&e.name, area, 13, t.fg, e.chosen, false);
                let name = format!("{title}: {}", e.name);
                self.target([LEFT, y, WIDE, h], &name, Action::Output(e.id.clone()));
                self.option(true, e.chosen);
                y += END
            }
        }
        self.end_list();
        let said = now.refused.map_or(String::new(), |name| {
            say!(
                "Windows no dejó elegir «{name}»",
                "Windows didn’t allow choosing “{name}”"
            )
        });
        self.foot(
            &said,
            (tr!("Mezclador"), Action::Page(Page::Mixer), false),
            (tr!("Más en Windows  \u{2197}"), settings("sound")),
        )
    }
}
impl Panel {
    /// Con tres, sin ninguno, expulsando, y con uno afuera y otro en uso.
    pub fn sample_drives(&mut self, case: usize) {
        use crate::drives::{self, Held, State};
        let mut s = drives::sample();
        let id = |s: &State, i: usize| s.drives[i].id.clone();
        match case {
            1 => s.drives.clear(),
            2 => s.busy = Some(id(&s, 0)),
            3 => {
                let gone = s.drives.remove(0);
                s.out = vec![gone.taken(false)];
                s.held = Some(Held {
                    id: id(&s, 0),
                    by: vec!["Word".into()],
                    refused: false,
                })
            }
            _ => {}
        }
        self.drives = s
    }
}
#[cfg(test)]
impl Panel {
    /// Con todo, vacío y encendido, con un número para comparar, y por olvidar uno.
    pub(super) fn sample_devices(&mut self, case: usize) {
        use crate::{blue, output, quick::Reading};
        self.blue = blue::sample();
        self.outputs = output::sample();
        self.forget = None;
        self.quick = Default::default();
        self.quick.learn(Reading {
            bluetooth: Some(case != 1),
            ..Default::default()
        });
        match case {
            1 => {
                self.blue = Default::default();
                self.outputs = Default::default()
            }
            2 => {
                self.blue.pin = Some(blue::Pin {
                    name: "Teléfono".into(),
                    digits: "482913".into(),
                    compare: true,
                });
                self.blue.busy = Some((self.blue.things[3].id().into(), Work::Pair))
            }
            3 => self.forget = Some(self.blue.things[1].id().into()),
            _ => {}
        }
    }
}
