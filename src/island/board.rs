//! La isla abierta: las solapas arriba y lo que tiene cada una.
use super::{
    facts::{until, Group, Item, ORANGE},
    joint::{self, Link},
    paint::{solid, Fill, Hero, Pen},
    Do, Hold, Tab,
};
use crate::{
    draw::Lean,
    notices::ago,
    panel::section,
    short,
    theme::{alpha, mix},
    uia::{Kind, State},
    voice::{Do as Voice, Phase, Show, HUSH, MIC, SPEAKER},
    Action, Page,
};

/// Lo de abajo de las solapas: izquierda, arriba, ancho y alto.
pub const BODY: [i32; 4] = [20, 56, 600, 288];
const GAP: i32 = 12;
/// Radio de los recuadros: el de la isla menos el margen.
const ROUND: i32 = 16;
/// Alto de cada renglón de la bandeja, y del nombre de quien los mandó.
const ROW: i32 = 54;
const HEAD: i32 = 36;

/// Franja que se desplaza: su lugar y cuánto se corrió.
#[derive(Clone, Copy)]
struct Strip {
    area: [i32; 4],
    shift: i32,
}
/// El evento abierto en el calendario, o el calendario si ya no se sabe cuál era.
fn event_page(id: &str) -> Action {
    use crate::agenda::{store::Key, Do};
    Action::Agenda(Key::read(id).map_or(Do::Open(None), Do::Show))
}
impl Strip {
    /// Dónde cae una zona, o nada si no se ve entera la parte que se toca.
    fn place(&self, [x, y, w, h]: [i32; 4]) -> ([i32; 4], bool) {
        let top = y - self.shift;
        let seen = top + h > self.area[1] && top < self.area[1] + self.area[3];
        ([x, top, w, h], seen)
    }
}
impl Pen<'_> {
    pub fn open(&mut self, tab: Tab) {
        self.tabs(tab);
        match tab {
            Tab::Now => self.now(),
            Tab::Tray => self.tray(),
            Tab::Agenda => self.agenda(),
            Tab::Mind => self.mind(),
            Tab::Links => self.links(),
            Tab::Shelf => self.shelf(),
        }
    }
    fn tabs(&mut self, on: Tab) {
        let (b, t) = (self.b, self.t);
        let (mut x, y) = (BODY[0], 12);
        for tab in Tab::ALL {
            let chosen = tab == on;
            let name = tab.name();
            let wide = if chosen {
                36 + b.breadth(name, 12, false) + 12
            } else {
                38
            };
            let area = [x, y, wide, 32];
            let act = Action::Island(Do::Show(tab));
            let glow = self.control(area, name, act, Kind::Tab, State::Chosen(chosen));
            if chosen || glow > 0 {
                b.rect(x, y, wide, 32, 16, t.soft(if chosen { 0.15 } else { 0.08 }))
            }
            let ink = if chosen || glow > 0 { t.fg } else { t.muted };
            let side = if chosen { 36 } else { wide };
            b.glyph(tab.icon(), [x, y, side, 32], 14, ink);
            if chosen {
                self.semi(name, [x + 34, y, wide - 40, 32], 12, t.fg)
            } else if tab == Tab::Tray && self.own.fresh > 0 {
                b.rect(x + side / 2 + 5, y + 6, 7, 7, 3, solid(t.accent))
            }
            self.ring(area, 16);
            x += wide + 4
        }
        let right = BODY[0] + BODY[2];
        let gear = Action::Settings(section::ISLAND);
        let icon = ("\u{e713}", 14);
        self.round(
            [right - 32, y, 32, 32],
            icon,
            tr!("Opciones de la isla"),
            gear,
            Fill::None,
        );
        let quiet = self.f.silent;
        // Tachada siempre: la campana sola ya es la solapa de los avisos.
        let icon = ("\u{e7ed}", 14);
        let fill = if quiet { Fill::On } else { Fill::None };
        let area = [right - 68, y, 32, 32];
        self.round(
            area,
            icon,
            tr!("No molestar"),
            Action::Island(Do::Silent),
            fill,
        )
    }
    /// Un recuadro de «Ahora».
    fn tile(&self, [x, y, w, h]: [i32; 4]) {
        let t = self.t;
        self.b.rect(x, y, w, h, ROUND, t.soft(0.075));
        if t.contrast {
            self.b.outline([x, y, w, h], ROUND, t.edge)
        }
    }
    fn now(&mut self) {
        let on = |key: &str| self.c.board.iter().any(|v| v == key);
        let split = |keys: &[&'static str]| -> Vec<&'static str> {
            keys.iter().copied().filter(|k| on(k)).collect()
        };
        let sides = [
            split(&["music", "actions"]),
            split(&["timer", "agenda", "weather"]),
        ];
        let [x, y, w, h] = BODY;
        let widths = match (sides[0].is_empty(), sides[1].is_empty()) {
            (true, true) => {
                let act = (tr!("Elegir bloques"), Action::Settings(section::ISLAND));
                let text = tr!("Elegí qué querés ver acá");
                return self.nothing("\u{e80f}", tr!("Nada para mostrar"), text, Some(act));
            }
            (true, _) => [0, w],
            (_, true) => [w, 0],
            _ => [300, w - 300 - GAP],
        };
        let mut left = x;
        for (keys, wide) in sides.iter().zip(widths) {
            let n = keys.len() as i32;
            let mut top = y;
            for key in keys {
                // La música se queda con lo que le sobra a las acciones.
                let tall = match (*key, n) {
                    (_, 1) => h,
                    ("music", _) => h - 84 - GAP,
                    ("actions", _) => 84,
                    _ => (h - GAP * (n - 1)) / n,
                };
                let area = [left, top, wide, tall];
                match *key {
                    "music" => self.music(area),
                    "actions" => self.actions(area),
                    "timer" => self.timer(area),
                    "agenda" => self.event(area),
                    _ => self.weather(area),
                }
                top += tall + GAP
            }
            if wide > 0 {
                left += wide + GAP
            }
        }
    }
    fn music(&mut self, [x, y, w, h]: [i32; 4]) {
        let (b, t) = (self.b, self.t);
        self.tile([x, y, w, h]);
        let Some(s) = self.f.song.clone() else {
            b.glyph("\u{e8d6}", [x, y + h / 2 - 44, w, 44], 30, t.soft(0.45));
            let area = [x, y + h / 2 + 6, w, 20];
            return b.fine(tr!("Nada sonando"), area, 13, t.muted, false, Lean::Middle);
        };
        let wide = w > 400;
        // Sola en la solapa le sobra lugar: la tapa crece y el resto va al costado.
        let side = if h > 220 {
            if wide {
                h - 36
            } else {
                148
            }
        } else {
            72
        };
        let pad = if h > 220 { 18 } else { 14 };
        match &s.cover {
            Some(cover) => {
                self.out.hero = Some(Hero {
                    area: [x + pad, y + pad, side, side],
                    r: if side > 100 { 14 } else { 10 },
                    cover: cover.clone(),
                })
            }
            None => self.badge([x + pad, y + pad, side], 12, "\u{e8d6}", t.accent),
        }
        let left = x + pad + side + 14;
        let room = x + w - pad - left;
        // Con una canción abierta se va a su aplicación.
        let area = [left, y + pad, room, 72.min(side)];
        let act = Action::Page(Page::Media);
        self.hit(area, &format!("{}. {}", s.title, s.artist), act);
        self.ring(area, 8);
        let top = if side > 100 && wide {
            y + h / 2 - 66
        } else {
            y + pad + 15
        };
        self.semi(&s.title, [left, top, room, 22], 15, t.fg);
        self.note(&s.artist, [left, top + 22, room, 18], 13);
        let (left, room) = if side > 100 && wide {
            (left, room)
        } else {
            (x + pad, w - 2 * pad)
        };
        let line = if side > 100 && wide {
            top + 66
        } else {
            y + h - 87
        };
        let mid = if side > 100 && wide {
            top + 118
        } else {
            y + h - 37
        };
        if s.length > 0. {
            let at = s.at(std::time::Instant::now()).clamp(0., s.length);
            let clock = |v: f64| format!("{}:{:02}", v as u64 / 60, v as u64 % 60);
            let track = [left, line, room, 4];
            if s.can.seek {
                let area = [left, line - 14, room, 32];
                let range = State::Range([at.round(), 0., s.length, 10.]);
                let what = Action::Island(Do::Seek);
                self.control(area, tr!("Posición en segundos"), what, Kind::Slider, range);
                self.ring([left, line - 4, room, 12], 6);
            }
            self.out.track = Some(track);
            b.rect(left, line, room, 4, 2, t.soft(0.18));
            let full = (room as f64 * at / s.length) as i32;
            b.rect(left, line, full.max(4), 4, 2, t.fg);
            let size = 10;
            self.note(&clock(at), [left, line + 8, 60, 14], size);
            let end = format!("-{}", clock(s.length - at));
            let own = b.measure(&end, size, false);
            self.note(&end, [left + room - own + 3, line + 8, own, 14], size)
        }
        // Centrados bajo la línea.
        let n = [s.can.previous, s.can.next].iter().filter(|v| **v).count() as i32;
        let big = 44 + n * (36 + 14);
        self.transport([left + (room + big) / 2, mid], &s, 36, true);
    }
    fn actions(&mut self, [x, y, w, h]: [i32; 4]) {
        let (b, t) = (self.b, self.t);
        self.tile([x, y, w, h]);
        let off = self.f.sound.is_some_and(|s| s.muted);
        let awake = self.f.awake.is_some();
        let stay = if awake {
            short::Do::Sleep
        } else {
            short::Do::Awake(None)
        };
        let all = [
            (
                if off { "\u{e74f}" } else { "\u{e767}" },
                tr!("Silenciar"),
                tr!("Silenciar"),
                Some(off),
                Action::Volume(0),
            ),
            (
                "\u{e708}",
                tr!("Calma"),
                tr!("No molestar"),
                Some(self.f.silent),
                Action::Island(Do::Silent),
            ),
            (
                "\u{ec32}",
                tr!("Despierto"),
                tr!("Mantener despierto"),
                Some(awake),
                Action::Short(stay),
            ),
            (
                "\u{ef3c}",
                tr!("Color"),
                tr!("Tomar un color de la pantalla"),
                None,
                Action::Short(short::Do::Dropper),
            ),
            (
                "\u{e70b}",
                tr!("Nota"),
                tr!("Nota rápida"),
                None,
                Action::Short(short::Do::Note),
            ),
        ];
        let cell = (w - 16) / all.len() as i32;
        let side = 40;
        let top = y + (h - side - 20) / 2;
        for (i, (icon, label, name, on, what)) in all.into_iter().enumerate() {
            let left = x + 8 + i as i32 * cell;
            let area = [left + (cell - side) / 2, top, side, side];
            let fill = if on == Some(true) {
                Fill::On
            } else {
                Fill::Soft
            };
            self.round(area, (icon, 16), name, what, fill);
            if let (Some(on), Some(h)) = (on, self.out.hits.last_mut()) {
                h.state = State::Toggle(on)
            }
            b.text(
                label,
                [left, top + side + 4, cell, 16],
                10,
                t.muted,
                false,
                true,
            )
        }
    }
    fn timer(&mut self, [x, y, w, h]: [i32; 4]) {
        let (b, t) = (self.b, self.t);
        self.tile([x, y, w, h]);
        let mid = y + h / 2;
        let Some(d) = self.f.dial.clone() else {
            self.semi(
                tr!("Temporizador"),
                [x + 16, mid - 32, w - 32, 18],
                12,
                t.muted,
            );
            let room = w - 28 - 3 * 6;
            let names = [5, 15, 25].map(|m| (format!("{m} min"), short::Do::Timer(m)));
            let last = [(tr!("Pomodoro").to_owned(), short::Do::Pomodoro)];
            let long = self.chip_width(tr!("Pomodoro")).min(room / 3);
            let own = (room - long) / 3;
            let mut left = x + 14;
            for (i, (name, what)) in names.into_iter().chain(last).enumerate() {
                let wide = if i == 3 { long } else { own };
                self.chip(
                    [left, mid - 6, wide, 32],
                    &name,
                    &name,
                    Action::Short(what),
                    Fill::Soft,
                );
                left += wide + 6
            }
            return;
        };
        let color = self.tint(Some(ORANGE));
        let ring = [x as f32 + 16., mid as f32 - 27., 54.];
        b.arc(ring, 5., [0., 360.], alpha(color, 0.22));
        if d.part > 0.004 {
            b.arc(ring, 5., [0., 360. * d.part.min(1.)], color)
        }
        b.glyph("\u{e916}", [x + 16, mid - 27, 54, 54], 16, color);
        let left = x + 84;
        let room = x + w - 14 - 78 - left;
        b.fine(
            &d.text,
            [left, mid - 26, room, 34],
            28,
            t.fg,
            true,
            Lean::Left,
        );
        self.note(&d.name, [left, mid + 9, room, 16], 11);
        let icon = if d.running { "\u{e769}" } else { "\u{e768}" };
        let name = if d.running {
            tr!("Pausar")
        } else {
            tr!("Seguir")
        };
        let right = x + w - 14;
        let go = Action::Short(short::Do::Go);
        self.round(
            [right - 74, mid - 17, 34, 34],
            (icon, 14),
            name,
            go,
            Fill::Soft,
        );
        let stop = Action::Short(short::Do::Stop);
        self.round(
            [right - 34, mid - 17, 34, 34],
            ("\u{e711}", 11),
            tr!("Quitar"),
            stop,
            Fill::Soft,
        )
    }
    fn event(&mut self, [x, y, w, h]: [i32; 4]) {
        let t = self.t;
        self.tile([x, y, w, h]);
        let mid = y + h / 2;
        let next = self.f.next.iter().find(|e| !e.whole && e.end > self.f.now);
        let act = Action::Island(Do::Show(Tab::Agenda));
        let area = [x, y, w, h];
        let Some(e) = next.or(self.f.next.first()).cloned() else {
            self.hit(area, tr!("Agenda"), act);
            self.badge([x + 16, mid - 20, 40], 12, "\u{e787}", t.accent);
            self.semi(
                tr!("Nada por delante"),
                [x + 70, mid - 19, w - 84, 20],
                13,
                t.fg,
            );
            self.note(&self.f.day.clone(), [x + 70, mid + 1, w - 84, 17], 12);
            return self.ring(area, ROUND);
        };
        self.hit(area, &format!("{}. {}", e.title, self.when(&e)), act);
        self.ring(area, ROUND);
        let color = self.tint(Some(e.color));
        self.b.rect(x + 16, mid - 21, 4, 42, 2, color);
        let mut right = x + w - 14;
        if !e.link.is_empty() {
            let wide = self.chip_width(tr!("Unirse"));
            right -= wide;
            let what = Action::Island(Do::Join(e.link.clone()));
            let name = say!("Unirse a {}", "Join {}", e.title);
            self.chip(
                [right, mid - 16, wide, 32],
                tr!("Unirse"),
                &name,
                what,
                Fill::Full,
            );
            right -= 8
        }
        let (left, room) = (x + 32, right - x - 32);
        self.semi(&e.title, [left, mid - 20, room, 20], 14, t.fg);
        self.note(&self.when(&e), [left, mid + 2, room, 17], 12)
    }
    /// «16:00 · en 12 min», «ahora, hasta las 17:00».
    fn when(&self, e: &crate::agenda::Happening) -> String {
        if e.whole {
            return tr!("Todo el día").into();
        }
        if e.start <= self.f.now {
            let end = self.f.hour(e.end);
            return say!("Ahora, hasta las {end}", "Now, until {end}");
        }
        format!("{} · {}", self.f.hour(e.start), until(e.start - self.f.now))
    }
    fn weather(&mut self, [x, y, w, h]: [i32; 4]) {
        let (b, t) = (self.b, self.t);
        self.tile([x, y, w, h]);
        let (mid, area) = (y + h / 2, [x, y, w, h]);
        let Some(r) = self.f.sky.clone() else {
            self.hit(area, tr!("Clima"), Action::Settings(section::AGENDA));
            self.badge([x + 16, mid - 20, 40], 12, "\u{e753}", t.accent);
            self.semi(tr!("Clima"), [x + 70, mid - 19, w - 84, 20], 13, t.fg);
            self.note(
                tr!("Elegí un lugar para verlo"),
                [x + 70, mid + 1, w - 84, 17],
                12,
            );
            return self.ring(area, ROUND);
        };
        let temp = self.f.degrees(r.now.temp);
        self.hit(
            area,
            &format!("{}. {temp}", r.place),
            Action::Page(Page::Weather),
        );
        self.ring(area, ROUND);
        joint::sky(b, [x + 12, mid - 26, 52], &r.now, t);
        let wide = b.breadth(&temp, 34, true);
        b.fine(
            &temp,
            [x + 74, mid - 26, wide + 4, 52],
            34,
            t.fg,
            true,
            Lean::Left,
        );
        let left = x + 74 + wide + 14;
        let room = x + w - 14 - left;
        self.semi(&r.place, [left, mid - 19, room, 20], 13, t.fg);
        let today = r.days.first().map(|d| d.range);
        let more = match today {
            Some((low, high)) => {
                let (low, high) = (self.f.degrees(low), self.f.degrees(high));
                say!("Máx. {high} · mín. {low}", "High {high} · low {low}")
            }
            None => say!("Lluvia {} %", "Rain {}%", r.now.rain),
        };
        self.note(&more, [left, mid + 1, room, 17], 12)
    }
    /// Una solapa sin nada: qué pasa y qué se puede hacer.
    fn nothing(&mut self, icon: &str, title: &str, text: &str, act: Option<(&str, Action)>) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = BODY;
        let tall = 60 + 22 + 20 + if act.is_some() { 48 } else { 0 };
        let mut top = y + (h - tall) / 2 - 6;
        b.rect(x + w / 2 - 26, top, 52, 52, 26, t.soft(0.08));
        b.glyph(icon, [x + w / 2 - 26, top, 52, 52], 21, t.muted);
        top += 62;
        b.fine(title, [x, top, w, 22], 15, t.fg, false, Lean::Middle);
        top += 24;
        b.text(text, [x + 20, top, w - 40, 18], 12, t.muted, false, true);
        if let Some((name, what)) = act {
            let wide = self.chip_width(name) + 12;
            self.chip(
                [x + (w - wide) / 2, top + 32, wide, 34],
                name,
                name,
                what,
                Fill::Soft,
            )
        }
    }
    /// Dibuja lo que se desplaza dentro de su franja, con lo que se pierde apenas esfumado.
    fn strip(&mut self, area: [i32; 4], long: i32, f: impl FnOnce(&mut Self, Strip)) {
        let [x, y, w, h] = area;
        let most = (long - h).max(0);
        let shift = self.scroll.clamp(0, most);
        (self.out.long, self.out.room) = (long, h);
        let first = self.out.hits.len();
        self.b.clip([x - 4, y, w + 8, h]);
        f(self, Strip { area, shift });
        self.b.unclip();
        // Lo que asoma a medias se toca solo donde se ve.
        for hit in &mut self.out.hits[first..] {
            let [_, t, _, tall] = &mut hit.area;
            let end = (*t + *tall).min(y + h);
            *t = (*t).max(y);
            *tall = (end - *t).max(0)
        }
        if most > 0 {
            let tall = (h * h / long).max(28);
            let top = y + (h - tall) * shift / most;
            self.b.rect(x + w + 8, top, 3, tall, 1, self.t.soft(0.3))
        }
    }
    /// Un campo para escribir. `hint` se ve mientras está vacío.
    fn field(&mut self, area: [i32; 4], hint: &str, icon: &str) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = area;
        let text = self.own.text.map_or("", |v| v.get());
        let state = State::Text(text.into());
        let glow = self.control(area, hint, Action::Island(Do::Write), Kind::Edit, state);
        b.rect(
            x,
            y,
            w,
            h,
            h / 2,
            t.soft(if glow > 0 { 0.12 } else { 0.09 }),
        );
        if self.own.typing {
            b.stroke(area, h / 2, 1.5, solid(t.accent))
        } else {
            self.ring(area, h / 2)
        }
        b.glyph(icon, [x + 6, y, 32, h], 13, t.muted);
        let inner = [x + 40, y, w - 40 - 14, h];
        self.out.field = Some(inner);
        if text.is_empty() {
            b.text(hint, inner, 13, t.muted, false, false);
        }
        if let Some(own) = self
            .own
            .text
            .filter(|_| self.own.typing || !text.is_empty())
        {
            self.line(own, inner)
        }
    }
    fn line(&self, text: &crate::desk::Text, area: [i32; 4]) {
        text.show_line(self.b, self.t, area, 13, self.own.typing);
    }
    fn tray(&mut self) {
        let [x, y, w, h] = BODY;
        let find = self.own.text.is_some_and(|t| !t.get().is_empty());
        let groups = self.f.tray.clone();
        if groups.is_empty() && !find {
            let act = (!self.f.reading)
                .then(|| (tr!("Sumar los de Windows"), Action::Page(Page::Notices)));
            let text = tr!("Lo que llegue queda acá hasta que lo saques");
            return self.nothing("\u{ea8f}", tr!("Sin avisos"), text, act);
        }
        let clear = tr!("Limpiar");
        let wide = self.chip_width(clear);
        self.field(
            [x, y, w - wide - 8, 34],
            tr!("Buscar en los avisos"),
            "\u{e721}",
        );
        let area = [x + w - wide, y, wide, 34];
        self.chip(
            area,
            clear,
            tr!("Sacar todos los avisos"),
            Action::Island(Do::Clear),
            Fill::Soft,
        );
        if groups.is_empty() {
            let area = [x, y + 120, w, 22];
            let text = tr!("Ningún aviso coincide");
            return self
                .b
                .fine(text, area, 14, self.t.muted, false, Lean::Middle);
        }
        let long = groups
            .iter()
            .map(|g| HEAD + ROW * g.items.len() as i32 + 8)
            .sum();
        self.strip([x, y + 42, w, h - 42], long, |p, s| {
            let mut top = s.area[1];
            for g in &groups {
                p.origin(g, &s, top);
                top += HEAD;
                for i in &g.items {
                    p.item(i, &s, top);
                    top += ROW
                }
                top += 8
            }
        })
    }
    fn origin(&mut self, g: &Group, s: &Strip, top: i32) {
        let [x, _, w, _] = s.area;
        let ([_, y, ..], seen) = s.place([x, top, w, HEAD]);
        if !seen {
            return;
        }
        let t = self.t;
        let from = if g.from.is_empty() { "VEIL" } else { &g.from };
        self.semi(from, [x + 4, y, w - 90, HEAD], 13, t.fg);
        let own = self.b.breadth(from, 13, false).min(w - 120);
        self.note(&g.items.len().to_string(), [x + own + 14, y, 40, HEAD], 12);
        let area = [x + w - 32, y + 2, 32, 32];
        let name = say!("Sacar los de {from}", "Clear {from}");
        let drop = Action::Island(Do::DropFrom(g.from.clone()));
        self.round(area, ("\u{e74d}", 12), &name, drop, Fill::None);
        if g.from.is_empty() {
            return;
        }
        let off = self.c.muted(&g.from);
        let (icon, name) = match off {
            true => (
                "\u{e7ed}",
                say!("Volver a avisar de {from}", "Unmute {from}"),
            ),
            false => ("\u{ea8f}", say!("Silenciar {from}", "Mute {from}")),
        };
        let mute = Action::Island(Do::Mute(g.from.clone()));
        let area = [x + w - 68, y + 2, 32, 32];
        self.round(
            area,
            (icon, 13),
            &name,
            mute,
            if off { Fill::Soft } else { Fill::None },
        )
    }
    fn item(&mut self, i: &Item, s: &Strip, top: i32) {
        let [x, _, w, _] = s.area;
        let (area, seen) = s.place([x, top, w, ROW - 4]);
        if !seen {
            return;
        }
        let (b, t, y) = (self.b, self.t, area[1]);
        let name = format!("{}. {}", i.title, i.text);
        let glow = match &i.open {
            Some(what) => self.hit(area, &name, what.clone()),
            None => 0,
        };
        b.rect(
            x,
            y,
            w,
            ROW - 4,
            13,
            t.soft(if glow > 0 { 0.12 } else { 0.065 }),
        );
        if i.open.is_some() {
            self.ring(area, 13)
        }
        match &i.icon {
            Some(path) => b.icon(self.cache, path, &i.title, x + 12, y + 9, 32),
            None => self.badge([x + 12, y + 9, 32], 10, i.glyph, self.tint(i.color)),
        }
        let when = ago(self.f.now - i.at);
        let own = b.measure(&when, 11, false);
        let right = x + w - 44;
        self.note(&when, [right - own, y, own + 2, ROW - 4], 11);
        let (left, room) = (x + 56, right - own - 12 - x - 56);
        if i.text.is_empty() {
            self.semi(&i.title, [left, y, room, ROW - 4], 13, t.fg)
        } else {
            self.semi(&i.title, [left, y + 7, room, 18], 13, t.fg);
            self.note(&i.text, [left, y + 26, room, 17], 12)
        }
        let area = [x + w - 40, y + 9, 32, 32];
        let name = say!("Sacar {}", "Dismiss {}", i.title);
        self.round(area, ("\u{e711}", 10), &name, i.drop.clone(), Fill::None)
    }
    fn agenda(&mut self) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = BODY;
        let left = 164;
        let color = solid(t.accent);
        if let Some(d) = self.f.local {
            let number = d.wDay.to_string();
            let day = crate::desk::day_name(&d);
            self.semi(day, [x + 4, y + 8, left - 8, 20], 14, color);
            b.fine(&number, [x, y + 26, left, 96], 84, t.fg, true, Lean::Left);
            self.note(
                crate::desk::month_name(&d),
                [x + 4, y + 124, left - 8, 20],
                14,
            )
        }
        let new = Action::Agenda(crate::agenda::Do::New);
        let name = tr!("Nuevo evento");
        self.chip([x, y + h - 36, left - 20, 34], name, name, new, Fill::Soft);
        let list = self.f.next.clone();
        let (left, w) = (x + left + 8, w - left - 8);
        if list.is_empty() {
            let area = [left, y + h / 2 - 24, w, 22];
            b.fine(tr!("Nada por delante"), area, 15, t.fg, false, Lean::Middle);
            let text = tr!("Los próximos eventos aparecen acá");
            return b.text(text, [left, y + h / 2, w, 18], 12, t.muted, false, true);
        }
        // Un título por día.
        let day = |at: i64| {
            let d = super::facts::local(at);
            (d.wYear, d.wMonth, d.wDay)
        };
        let mut rows: Vec<(Option<i64>, usize)> = vec![];
        let mut last = None;
        for (i, e) in list.iter().enumerate() {
            let at = e.start.max(self.f.now);
            if last != Some(day(at)) {
                last = Some(day(at));
                rows.push((Some(at), i))
            }
            rows.push((None, i))
        }
        let tall = |r: &(Option<i64>, usize)| if r.0.is_some() { 30 } else { ROW };
        let long = rows.iter().map(tall).sum();
        self.strip([left, y, w, h], long, |p, s| {
            let mut top = s.area[1];
            for r in &rows {
                match r.0 {
                    Some(at) => p.date(at, &s, top),
                    None => p.happening(&list[r.1], &s, top),
                }
                top += tall(r)
            }
        })
    }
    fn date(&self, at: i64, s: &Strip, top: i32) {
        let ([x, y, w, h], seen) = s.place([s.area[0] + 4, top, s.area[2] - 8, 28]);
        if !seen {
            return;
        }
        let day = super::facts::local(at);
        let same = |at: i64| {
            let d = super::facts::local(at);
            (d.wYear, d.wMonth, d.wDay) == (day.wYear, day.wMonth, day.wDay)
        };
        let name = match () {
            _ if same(self.f.now) => tr!("Hoy").into(),
            _ if same(self.f.now + 86_400) => tr!("Mañana").into(),
            _ => crate::desk::long_date(&day),
        };
        self.semi(&name, [x, y, w, h], 12, self.t.muted)
    }
    fn happening(&mut self, e: &crate::agenda::Happening, s: &Strip, top: i32) {
        let [x, _, w, _] = s.area;
        let (area, seen) = s.place([x, top, w, ROW - 4]);
        if !seen {
            return;
        }
        let (b, t, y) = (self.b, self.t, area[1]);
        let glow = self.hit(
            area,
            &format!("{}. {}", e.title, self.when(e)),
            event_page(&e.id),
        );
        b.rect(
            x,
            y,
            w,
            ROW - 4,
            13,
            t.soft(if glow > 0 { 0.12 } else { 0.065 }),
        );
        self.ring(area, 13);
        b.rect(x + 12, y + 10, 4, 30, 2, self.tint(Some(e.color)));
        let mut right = x + w - 9;
        let soon = e.start - self.f.now <= 3600;
        if !e.link.is_empty() && !e.whole {
            let wide = self.chip_width(tr!("Unirse"));
            right -= wide;
            let what = Action::Island(Do::Join(e.link.clone()));
            let name = say!("Unirse a {}", "Join {}", e.title);
            let fill = if soon { Fill::Full } else { Fill::Soft };
            self.chip([right, y + 9, wide, 32], tr!("Unirse"), &name, what, fill);
            right -= 8
        }
        let (left, room) = (x + 28, right - x - 28);
        self.semi(&e.title, [left, y + 7, room, 18], 13, t.fg);
        let hours = match e.whole {
            true => tr!("Todo el día").into(),
            false => format!("{} – {}", self.f.hour(e.start), self.f.hour(e.end)),
        };
        let more = if e.place.is_empty() {
            hours
        } else {
            format!("{hours} · {}", e.place)
        };
        self.note(&more, [left, y + 26, room, 17], 12)
    }
    fn mind(&mut self) {
        let [x, y, w, h] = BODY;
        let big = Action::Page(Page::Mind);
        if !self.f.mind {
            let text = tr!("Con tu plan de ChatGPT, tu propia clave o un modelo en este equipo");
            let act = (tr!("Configurar el asistente"), big);
            return self.nothing(
                "\u{e8bd}",
                tr!("El asistente está apagado"),
                text,
                Some(act),
            );
        }
        let tall = 40;
        let send = [x + w - tall, y + h - tall, tall, tall];
        let mic = [send[0] - tall - 8, send[1], tall, tall];
        let row = [x, y + h - tall, mic[0] - 8 - x, tall];
        let voice = self.f.voice.clone();
        if voice.big() {
            self.voiced(&voice, row, mic, send);
            return self.said(h - tall - 12);
        }
        self.field(
            row,
            if self.f.plan {
                tr!("Preguntá con tu plan de ChatGPT")
            } else {
                tr!("Preguntá lo que quieras")
            },
            "\u{e8bd}",
        );
        let on = voice.phase == Phase::Saying;
        let (glyph, name, what) = if on {
            (HUSH, tr!("Callar"), Voice::Hush)
        } else {
            (MIC, tr!("Hablarle"), Voice::Talk)
        };
        let act = Action::Mind(crate::mind::Do::Voice(what));
        self.round(mic, (glyph, 15), name, act, Fill::Soft);
        let ready = self.own.text.is_some_and(|t| !t.get().trim().is_empty()) && !self.f.busy;
        let fill = if ready { Fill::Full } else { Fill::Soft };
        self.round(
            send,
            ("\u{e74a}", 15),
            tr!("Preguntar"),
            Action::Island(Do::Ask),
            fill,
        );
        self.said(h - tall - 12)
    }
    /// Mientras se habla: lo que se va entendiendo en el lugar donde se escribe.
    fn voiced(&mut self, v: &Show, row: [i32; 4], left: [i32; 4], right: [i32; 4]) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = row;
        b.rect(x, y, w, h, h / 2, t.soft(0.12));
        let act = |what| Action::Mind(crate::mind::Do::Voice(what));
        let (mut text, mut ink) = (v.fault.clone().unwrap_or_default(), t.fg);
        if v.hearing() {
            b.stroke(row, h / 2, 1.5, solid(t.accent));
            // El anillo crece con la voz: así se ve que oye.
            let more = (v.level * 9.) as i32;
            let (cx, cy) = (x + 22, y + h / 2);
            let r = 10 + more;
            b.rect(cx - r, cy - r, r * 2, r * 2, r, alpha(t.accent, 0.25));
            b.glyph(MIC, [x + 6, y, 32, h], 14, solid(t.accent));
            text = v.last(w as usize / 8);
            if text.is_empty() {
                (text, ink) = (tr!("Te escucho…").into(), t.muted)
            }
            self.round(
                left,
                ("\u{e711}", 13),
                tr!("Cancelar"),
                act(Voice::Hush),
                Fill::Soft,
            );
            self.round(
                right,
                ("\u{e74a}", 15),
                tr!("Mandar lo que dije"),
                act(Voice::Talk),
                Fill::Full,
            )
        } else {
            b.glyph("\u{e783}", [x + 6, y, 32, h], 14, t.alert);
            let again = match v.fix {
                Some(what) => ("\u{e713}", tr!("Abrir en Windows"), what),
                None => (MIC, tr!("Probar de nuevo"), Voice::Talk),
            };
            self.round(left, (again.0, 14), again.1, act(again.2), Fill::Soft);
            self.round(
                right,
                ("\u{e711}", 13),
                tr!("Entendido"),
                act(Voice::Hush),
                Fill::Soft,
            )
        }
        b.text(&text, [x + 40, y, w - 54, h], 13, ink, false, false)
    }
    /// Lo último que se preguntó y su respuesta: la charla entera está en la ventana grande.
    fn said(&mut self, room: i32) {
        let ([x, y, w, _], b, t) = (BODY, self.b, self.t);
        let big = Action::Page(Page::Mind);
        let chat = self.f.chat.clone();
        let Some(turn) = chat.last() else {
            let mid = y + room / 2;
            b.glyph("\u{e8bd}", [x, mid - 46, w, 40], 26, t.soft(0.4));
            let text = tr!("¿En qué te ayudo?");
            return b.fine(text, [x, mid + 2, w, 24], 17, t.fg, false, Lean::Middle);
        };
        self.semi(&turn.ask, [x + 2, y, w - 126, 32], 14, t.fg);
        let right = x + w;
        self.round(
            [right - 32, y, 32, 32],
            ("\u{e740}", 13),
            tr!("Abrir en grande"),
            big,
            Fill::None,
        );
        if !turn.answer.is_empty() {
            let copy = Action::Copy(turn.whole());
            let area = [right - 68, y, 32, 32];
            self.round(
                area,
                ("\u{e8c8}", 13),
                tr!("Copiar la respuesta"),
                copy,
                Fill::None,
            );
            if !self.f.busy {
                let read = crate::mind::Do::Voice(Voice::Read(chat.len() - 1));
                let area = [right - 104, y, 32, 32];
                let name = tr!("Escuchar la respuesta");
                self.round(area, (SPEAKER, 14), name, Action::Mind(read), Fill::None)
            }
        }
        let top = y + 40;
        let room = room - 40;
        let (text, ink) = match &turn.error {
            Some(e) => (e.clone(), t.alert),
            None => (turn.shown(), mix(t.muted, t.fg, 0.75)),
        };
        if text.is_empty() {
            for i in 0..3 {
                let fade = [0.75, 0.5, 0.3][i as usize];
                b.rect(x + 3 + i * 13, top + 8, 8, 8, 4, t.soft(fade))
            }
            return;
        }
        let long = b.tall(&text, w - 16, 14) + 4;
        // Mientras llega se sigue el final.
        if self.f.busy {
            self.scroll = i32::MAX / 2
        }
        self.strip([x, top, w, room], long, |p, s| {
            let area = [x, s.area[1] - s.shift, w - 16, long + 20];
            p.b.paragraph(&text, area, long / 18 + 2, 14, ink)
        })
    }
    fn links(&mut self) {
        let [x, y, w, h] = BODY;
        let open = Action::Settings(section::LINKS);
        let text = tr!("Escenas, scripts y servicios a un clic de distancia");
        let Some(all) = self.f.links.clone() else {
            let act = (tr!("Prender las conexiones"), open);
            return self.nothing(
                "\u{e945}",
                tr!("Las conexiones están apagadas"),
                text,
                Some(act),
            );
        };
        if all.is_empty() {
            let act = (tr!("Crear una automatización"), open);
            return self.nothing(
                "\u{e945}",
                tr!("Todavía no hay automatizaciones"),
                text,
                Some(act),
            );
        }
        let (own, tall) = ((w - GAP) / 2, 72);
        let long = (all.len() as i32 + 1) / 2 * (tall + GAP) - GAP;
        self.strip([x, y, w, h], long, |p, s| {
            for (i, l) in all.iter().enumerate() {
                let i = i as i32;
                let at = [x + i % 2 * (own + GAP), y + i / 2 * (tall + GAP), own, tall];
                p.link(l, &s, at)
            }
        })
    }
    fn link(&mut self, l: &Link, s: &Strip, at: [i32; 4]) {
        let ([x, y, w, h], seen) = s.place(at);
        if !seen {
            return;
        }
        let t = self.t;
        self.tile([x, y, w, h]);
        let bad = l.last.as_ref().is_some_and(|v| !v.0);
        let color = if bad { t.alert } else { solid(t.accent) };
        self.badge([x + 14, y + 16, 40], 12, l.glyph, color);
        let (left, room) = (x + 66, w - 66 - 56);
        self.semi(&l.name, [left, y + 17, room, 20], 13, t.fg);
        let more = match &l.last {
            _ if l.busy => tr!("Corriendo…").into(),
            None => tr!("Todavía no corrió").into(),
            Some((ok, said, at)) => {
                let when = ago(self.f.now - at);
                match (ok, said.is_empty()) {
                    (true, true) => say!("Listo · {when}", "Done · {when}"),
                    (false, true) => say!("Falló · {when}", "Failed · {when}"),
                    _ => format!("{said} · {when}"),
                }
            }
        };
        let ink = if bad && !l.busy { t.alert } else { t.muted };
        self.b.text(
            &more,
            [left - 2, y + 38, room + 4, 17],
            12,
            ink,
            false,
            false,
        );
        let area = [x + w - 48, y + 18, 36, 36];
        let name = say!("Correr {}", "Run {}", l.name);
        if l.busy {
            let ring = [area[0] as f32 + 8., area[1] as f32 + 8., 20.];
            self.b.arc(ring, 2.5, [0., 360.], t.soft(0.16));
            self.b.arc(ring, 2.5, [30., 110.], solid(t.accent));
            return;
        }
        self.round(area, ("\u{e768}", 13), &name, l.run.clone(), Fill::Soft)
    }
    fn shelf(&mut self) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, h] = BODY;
        let files = self.f.shelf.clone();
        if files.is_empty() || self.own.drop {
            let col = if self.own.drop {
                solid(t.accent)
            } else {
                t.soft(0.25)
            };
            if self.own.drop {
                b.rect(x, y, w, h, ROUND, alpha(t.accent, 0.12))
            }
            b.dashed([x, y, w, h], ROUND, 1.5, col);
            let (title, text) = match self.own.drop {
                true => (
                    tr!("Soltalos acá"),
                    tr!("Quedan a mano hasta que los saques"),
                ),
                false => (
                    tr!("Arrastrá archivos hasta acá"),
                    tr!("Los tenés a mano para soltarlos después en otro lado"),
                ),
            };
            return self.nothing("\u{e7b8}", title, text, None);
        }
        let clear = tr!("Limpiar");
        let wide = self.chip_width(clear);
        let n = files.len();
        let said = match n {
            1 => tr!("1 archivo, en su lugar de siempre").into(),
            n => say!(
                "{n} archivos, en su lugar de siempre",
                "{n} files, still where they were"
            ),
        };
        self.note(&said, [x + 4, y, w - 160, 32], 12);
        let area = [x + w - wide, y, wide, 32];
        let what = Action::Island(Do::Hold(Hold::Clear));
        self.chip(area, clear, tr!("Vaciar el estante"), what, Fill::Soft);
        let (own, tall) = ((w - GAP) / 2, 60);
        let long = (n as i32 + 1) / 2 * (tall + 8) - 8;
        let top = y + 42;
        self.strip([x, top, w, h - 42], long, |p, s| {
            for (i, (path, here)) in files.iter().enumerate() {
                let i = i as i32;
                let at = [x + i % 2 * (own + GAP), top + i / 2 * (tall + 8), own, tall];
                p.file(path, *here, i as usize, &s, at)
            }
        })
    }
    fn file(&mut self, path: &str, here: bool, i: usize, s: &Strip, at: [i32; 4]) {
        let (area, seen) = s.place(at);
        if !seen {
            return;
        }
        let ([x, y, w, h], t) = (area, self.t);
        let file = std::path::Path::new(path);
        let name = file
            .file_name()
            .map_or(path.into(), |n| n.to_string_lossy());
        let hold = |what: Hold| Action::Island(Do::Hold(what));
        let glow = self.hit(area, &name, hold(Hold::Open(i)));
        self.b
            .rect(x, y, w, h, 14, t.soft(if glow > 0 { 0.12 } else { 0.065 }));
        self.ring(area, 14);
        self.b.icon(self.cache, path, &name, x + 12, y + 12, 36);
        let (left, room) = (x + 58, w - 58 - 106);
        self.semi(
            &name,
            [left, y + 11, room, 19],
            13,
            if here { t.fg } else { t.muted },
        );
        let from = file
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy());
        let more = match here {
            true => from.unwrap_or_default().into_owned(),
            false => tr!("Ya no está").into(),
        };
        self.note(&more, [left, y + 31, room, 17], 12);
        let row = [
            (
                "\u{e8c8}",
                say!("Copiar {name}", "Copy {name}"),
                Hold::Copy(i),
            ),
            (
                "\u{ec50}",
                say!("Mostrar {name} en su carpeta", "Show {name} in its folder"),
                Hold::Show(i),
            ),
            (
                "\u{e711}",
                say!("Sacar {name} del estante", "Remove {name} from the shelf"),
                Hold::Drop(i),
            ),
        ];
        let mut left = x + w - 102;
        for (icon, name, what) in row {
            let size = if icon == "\u{e711}" { 10 } else { 13 };
            self.round(
                [left, y + 14, 32, 32],
                (icon, size),
                &name,
                hold(what),
                Fill::None,
            );
            left += 32
        }
    }
}
