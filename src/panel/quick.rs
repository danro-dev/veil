//! Página de controles, su modo edición y el mezclador.
use super::*;
use crate::quick::{self, Shown, Tile, Way};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Flip(Tile),
    Detail(Tile),
    /// Respuesta a la pregunta del panel.
    Yes,
    No,
    Edit,
    Save,
    Cancel,
    Factory,
    Add(Tile),
    Remove(Tile),
    Size(Tile),
    /// Mosaico elegido con el teclado: las flechas lo mueven.
    Hold(Tile),
    Light(usize, i32),
    App(usize, i32),
    MuteApp(usize),
}
const TOP: i32 = 94;
use super::settings::{Kind, Row};
use crate::{catalog::Toggle, knob::Knob};
/// Lo mismo en las páginas sin pestañas.
const HEAD: i32 = 58;
const LEFT: i32 = 18;
const WIDE: i32 = 376;
const SLIDER: i32 = 40;
/// Dónde empieza cada parte de la página, de arriba abajo.
#[derive(Default)]
struct Plan {
    ask: i32,
    tiles: i32,
    sliders: i32,
    devices: i32,
    media: i32,
    foot: i32,
    tall: i32,
}
/// Una regla en curso.
const RULE: i32 = 44;
/// Fila del mezclador.
const APP: i32 = 58;
impl Panel {
    fn plan(&self, c: &Config) -> Plan {
        let q = &self.quick;
        let rules = if q.draft.is_none() {
            RULE * self.rules.len().min(2) as i32
        } else {
            0
        };
        let mut p = Plan {
            ask: TOP + rules,
            tiles: TOP + rules + if q.ask.is_some() { 98 } else { 0 },
            ..Default::default()
        };
        p.sliders = p.tiles + quick::place(&q.tiles(&c.quick)).1;
        if q.draft.is_some() {
            // Los disponibles y la nota ocupan el lugar de los deslizadores.
            let free = q.draft.as_ref().map_or(0, |d| d.free().len());
            p.foot = p.sliders + 34 + (free as i32 + 2) / 3 * 42 + 6;
            p.tall = p.foot + 52;
            return p;
        }
        let bars = q.sound.is_some() as i32 + q.reading.lights.len() as i32;
        p.devices = p.sliders + bars * SLIDER;
        p.media = p.devices + 22 * self.charges().len() as i32 + 4;
        p.foot = p.media + 50;
        p.tall = p.foot + 52 + if self.status.is_empty() { 0 } else { 24 };
        p
    }
    /// Alto de las páginas que cambian con su contenido. Hay que medirlo antes de ubicar el panel.
    pub fn settle(&mut self, c: &Config) {
        self.mind_wide = c.mind.wide;
        self.own_tall = match self.page {
            Page::Controls => Some(self.plan(c).tall),
            Page::Bluetooth => Some(self.bluetooth_height()),
            Page::Output => Some(self.outputs_height()),
            Page::Eject => Some(self.drives_height()),
            Page::Mixer => Some(HEAD + self.mix.len().clamp(1, 7) as i32 * APP + 70),
            Page::Notices => Some(self.notices_height()),
            Page::Spaces => Some(self.spaces_height()),
            Page::Folder => Some(self.folder_height()),
            Page::Timer => Some(self.timer_height()),
            Page::News => Some(self.news_height()),
            // Lo pone quien lo ubica.
            Page::Mind => self.own_tall,
            _ => None,
        }
    }
    fn charges(&self) -> Vec<(String, u8)> {
        let own = self.quick.reading.devices.iter();
        own.filter_map(|d| Some((d.name.clone(), d.battery?)))
            .collect()
    }
    /// Fila del mezclador a esta altura.
    pub fn voice_at(&self, y: i32) -> Option<usize> {
        if self.page != Page::Mixer || y < self.top || y >= self.top + self.height {
            return None;
        }
        let i = ((y - self.top + self.scroll) / APP) as usize;
        (i < self.mix.len()).then_some(i)
    }
    /// Sección de Personalización con los controles, el indicador y los avisos.
    pub(super) fn control_rows(&self, c: &Config) -> Vec<Row> {
        let o = &c.osd;
        let set = |key: &'static str, now: &str, items: &[(&'static str, &'static str)]| {
            let items = items.iter();
            let items = items.map(|(l, v)| (*l, Action::Set(key, v), now == *v));
            Row::new("", key, Kind::Choice(items.collect()))
        };
        let named = |label: &str, mut row: Row| {
            row.label = label.into();
            row
        };
        let mut rows = vec![
            Row::title(tr!("Centro de controles")),
            Row::button(
                tr!("Orden de los mosaicos"),
                tr!("Editar controles"),
                Action::Quick(Do::Edit),
            )
            .words(tr!("wifi bluetooth brillo volumen")),
            Row::title(tr!("Indicador en pantalla")),
            Row::toggle(Toggle::Osd, c).words(tr!("volumen brillo aviso píldora")),
            Row::toggle(Toggle::OsdAlways, c)
                .words(tr!("mayúsculas canción teclas"))
                .unless(!o.on, tr!("Activá el indicador")),
            Row::note(
                tr!("Windows sigue mostrando el suyo y no deja apagarlo. Con «siempre» vas a ver los dos."),
                2,
            ),
            named(
                tr!("Lugar"),
                set(
                    "osd.place",
                    &o.place,
                    &[(crate::lang::pick("Abajo", "Bottom"), "bottom"), (crate::lang::pick("Arriba", "Top"), "top"), (tr!("Esquina"), "corner")],
                ),
            ),
            named(
                tr!("Estilo"),
                set(
                    "osd.style",
                    &o.style,
                    &[(tr!("Barra"), "bar"), (tr!("Círculo"), "circle"), (tr!("Número"), "number")],
                ),
            ),
            Row::knob(Knob::OsdSize),
            Row::title(tr!("Espacios de trabajo")),
            Row::button(
                tr!("Guardar y abrir tus ventanas"),
                tr!("Ver espacios"),
                Action::Page(Page::Spaces),
            )
            .words(tr!("mosaico disposición mitades tercios cuartos escritorio")),
            Row::toggle(Toggle::Arrows, c).words(tr!("mosaico disposición teclas mitades")),
            Row::note(
                if self.arrows_taken {
                    tr!("Otro programa ya usa alguna de esas teclas.")
                } else {
                    tr!("Mientras esté activo, VS Code y los editores de JetBrains no reciben esas teclas.")
                },
                1,
            ),
            Row::knob(Knob::WindowGap),
            Row::title(tr!("Avisos")),
            Row::toggle(Toggle::Notices, c).words(tr!("notificaciones mensajes")),
            Row::toggle(Toggle::NoticeHide, c)
                .words(tr!("privacidad notificaciones"))
                .unless(!c.notices.on, tr!("Encendé los avisos")),
            Row::toggle(Toggle::NoticeCount, c)
                .words(tr!("insignia número notificaciones"))
                .unless(!c.notices.on, tr!("Encendé los avisos")),
            Row::note(
                tr!("Es la cantidad de avisos de Windows, no la insignia que dibuja cada aplicación."),
                1,
            ),
        ];
        rows.push(Row::title(tr!("Esquinas activas")));
        let keys = [
            "corners.top_left",
            "corners.top_right",
            "corners.bottom_left",
            "corners.bottom_right",
        ];
        for (i, (id, key)) in c.corners.all().into_iter().zip(keys).enumerate() {
            let now = crate::catalog::find(id).map_or(tr!("Nada").into(), |a| a.name());
            let pick = Action::Pick(Pick::Corner(i));
            let kind = Kind::Button(now, pick);
            rows.push(
                Row::new(tr!(crate::corners::NAMES[i]), key, kind)
                    .words(tr!("esquina puntero acción vista general reposo")),
            )
        }
        rows.push(Row::note(
            tr!("Llevá el puntero a la esquina y esperá un instante. No actúa al arrastrar ni en pantalla completa."),
            2,
        ));
        rows.push(Row::title(tr!("Juegos y presentaciones")));
        rows.push(
            Row::toggle(Toggle::Quiet, c).words(tr!("pantalla completa silencio pausa juego")),
        );
        let mut names: Vec<_> = c
            .quiet
            .apps
            .iter()
            .enumerate()
            .map(|(i, key)| (self.app_name(key), Action::Unquiet(i), true))
            .collect();
        names.push((tr!("Agregar…").into(), Action::Pick(Pick::Quiet), false));
        rows.push(
            Row::new(tr!("También con"), "quiet.apps", Kind::Names(names))
                .words(tr!("aplicación ventana juego"))
                .unless(!c.quiet.on, tr!("Encendé la pausa")),
        );
        rows.push(Row::note(
            tr!("Mientras dura, VEIL no dibuja, no muestra avisos y oculta el dock y la barra. Las aplicaciones elegidas lo activan aunque estén en ventana; un clic las quita."),
            2,
        ));
        rows.extend(self.rules_list(c));
        rows
    }
    /// Mosaico bajo un punto mientras se editan.
    pub fn tile_at(&self, x: i32, y: i32) -> Option<usize> {
        let near = |[l, t, w, h]: [i32; 4]| {
            let (dx, dy) = (x - l - w / 2, (y - t - h / 2) * 2);
            dx * dx + dy * dy
        };
        self.handles
            .iter()
            .min_by_key(|(area, _)| near(*area))
            .map(|v| v.1)
    }
}
impl Painter<'_> {
    pub(super) fn quick(&mut self, c: &Config) {
        self.p.handles.clear();
        let plan = self.p.plan(c);
        if let Some(ask) = self.p.quick.ask.clone() {
            let [x, y, w, h] = [LEFT, plan.ask, WIDE, 90];
            self.b
                .rect(x, y, w, h, self.t.inner * 3 / 2, self.t.soft(0.1));
            self.b
                .paragraph(&ask.text, [x + 14, y + 8, w - 28, 40], 2, 13, self.t.fg);
            let yes = Action::Quick(Do::Yes);
            self.button([x + 14, y + 50, 168, 34], ask.yes, yes, true);
            self.button(
                [x + 194, y + 50, 168, 34],
                tr!("Cancelar"),
                Action::Quick(Do::No),
                false,
            )
        }
        let most = if self.p.quick.draft.is_none() { 2 } else { 0 };
        let rules = self.p.rules.clone();
        for (n, (i, text)) in rules.into_iter().take(most).enumerate() {
            let y = TOP + RULE * n as i32;
            self.b
                .rect(LEFT, y, WIDE, RULE - 6, self.t.inner, self.t.soft(0.1));
            let area = [LEFT + 4, y, 34, RULE - 6];
            self.b.glyph("\u{e823}", area, 14, self.t.accent);
            let area = [LEFT + 42, y, WIDE - 140, RULE - 6];
            self.b.text(&text, area, 13, self.t.fg, false, false);
            self.named(
                [LEFT + WIDE - 92, y + 3, 88, RULE - 12],
                tr!("Pausar"),
                &say!("Pausar la regla {text}", "Pause the rule {text}"),
                Action::Rule(crate::rules::Do::Pause(i)),
                false,
            )
        }
        let mut list = self.p.quick.tiles(&c.quick);
        if let Some((from, to)) = self.p.moving.filter(|m| m.0.max(m.1) < list.len()) {
            let tile = list.remove(from);
            list.insert(to, tile)
        }
        let (areas, _) = quick::place(&list);
        let editing = self.p.quick.draft.is_some();
        for (i, ((tile, wide), [x, y, w, h])) in list.into_iter().zip(areas).enumerate() {
            let area = [x, y + plan.tiles, w, h];
            if editing {
                self.p.handles.push((area, i));
                self.loose(tile, wide, area)
            } else {
                self.tile(tile, wide, area, c)
            }
        }
        if editing {
            return self.shelf(&plan);
        }
        self.sliders(plan.sliders);
        for (i, (name, charge)) in self.p.charges().into_iter().enumerate() {
            let y = plan.devices + 22 * i as i32;
            self.b
                .glyph("\u{e83f}", [LEFT, y, 36, 22], 13, self.t.muted);
            let text = say!("{name} · {charge} %", "{name} · {charge}%");
            self.b.text(
                &text,
                [LEFT + 38, y, WIDE - 38, 22],
                12,
                self.t.muted,
                false,
                false,
            )
        }
        self.playing(plan.media, c);
        let half = (WIDE - 8) / 2;
        self.button(
            [LEFT, plan.foot, half, 38],
            tr!("Editar controles"),
            Action::Quick(Do::Edit),
            false,
        );
        self.button(
            [LEFT + half + 8, plan.foot, half, 38],
            tr!("Sistema y escritorio"),
            Action::Page(Page::System),
            false,
        );
        self.status(plan.foot + 42)
    }
    fn status(&self, y: i32) {
        self.b.text(
            &self.p.status,
            [LEFT, y, WIDE, 22],
            12,
            self.t.muted,
            false,
            true,
        )
    }
    fn shown_as(&self, t: Tile, c: &Config) -> (Shown, String) {
        let q = &self.p.quick;
        let on = |v| if v { Shown::On } else { Shown::Off };
        let shown = match t {
            Tile::Dark => on(c.dark()),
            Tile::Awake => on(q.notes.contains_key(&Tile::Awake)),
            Tile::Timer => on(q.notes.contains_key(&Tile::Timer)),
            Tile::Notices => on(q.notes.contains_key(&Tile::Notices)),
            _ => q.shown(t).unwrap_or(Shown::Off),
        };
        let word = match (shown, t.way()) {
            // No se pudo leer: el botón lleva a Windows y lo dice.
            _ if t == Tile::Night && q.shown(t).is_none() => tr!("En Windows"),
            (Shown::Working, _) => tr!("En curso…"),
            (Shown::On, _) => tr!("Encendido"),
            (_, Way::Switch) => tr!("Apagado"),
            (_, Way::Windows(_)) => tr!("En Windows"),
            _ => tr!("Abrir"),
        };
        let note = match t {
            Tile::Wifi if shown == Shown::On && self.p.system.net == "Wi-Fi" => {
                Some(tr!("Conectado").into())
            }
            Tile::Bluetooth => match q.reading.devices.as_slice() {
                [] => None,
                [one] => Some(one.name.clone()),
                all => Some(say!("{} conectados", "{} connected", all.len())),
            },
            Tile::Output => q.reading.output.clone(),
            _ => q.notes.get(&t).cloned(),
        };
        let note = note.filter(|_| shown != Shown::Working);
        (shown, note.unwrap_or_else(|| word.into()))
    }
    fn tile(&mut self, t: Tile, wide: bool, area: Area, c: &Config) {
        let [x, y, w, h] = area;
        let (shown, state) = self.shown_as(t, c);
        let r = self.t.inner * 3 / 2;
        let fill = if shown == Shown::On {
            self.t.tile
        } else {
            self.surface
        };
        self.b.rect(x, y, w, h, r, fill);
        if shown == Shown::Working || self.t.contrast && shown == Shown::On {
            self.b.stroke(area, r, self.t.border.max(1.), self.t.accent)
        }
        let on = shown != Shown::Off;
        let col = if on { self.t.accent } else { self.t.fg };
        // La flecha abre el detalle; el resto cambia el estado. Un enlace es todo flecha.
        let whole = t.way() != Way::Switch;
        let body = [x, y, if whole { w } else { w - 30 }, h];
        let name = format!("{}: {state}", t.name());
        self.glow(body, r);
        self.push(body, &name, Action::Quick(Do::Flip(t)));
        if whole {
            self.says(Role::Button, State::Plain, t.name(), &state)
        } else {
            self.toggles(shown == Shown::On, t.name(), &state)
        }
        if !whole {
            let side = [x + w - 28, y, 28, h];
            self.glow(side, r);
            self.push(
                side,
                &say!("Detalle de {}", "{} details", t.name()),
                Action::Quick(Do::Detail(t)),
            );
        }
        let arrow = if t.outside() { "\u{e8a7}" } else { "\u{e76c}" };
        let b = self.b;
        if wide {
            b.glyph(t.icon(), [x + 6, y, 38, h], 18, col);
            let room = w - 46 - 30;
            b.text(
                t.name(),
                [x + 46, y + 11, room, 22],
                13,
                self.t.fg,
                true,
                false,
            );
            b.text(
                &state,
                [x + 46, y + 32, room, 20],
                12,
                self.t.muted,
                false,
                false,
            );
            b.glyph(arrow, [x + w - 28, y, 24, h], 11, self.t.muted)
        } else {
            b.glyph(t.icon(), [x + 4, y + 6, 46, 30], 18, col);
            b.glyph(arrow, [x + w - 28, y + 6, 24, 30], 10, self.t.muted);
            b.text(
                t.name(),
                [x + 3, y + 37, w - 6, 20],
                11,
                self.t.fg,
                false,
                true,
            );
            self.tip(body, &name, Action::Quick(Do::Flip(t)))
        }
    }
    /// Mosaico despegado: se arrastra, se agranda y se quita.
    fn loose(&mut self, t: Tile, wide: bool, area: Area) {
        let [x, y, w, h] = area;
        let (b, r) = (self.b, self.t.inner * 3 / 2);
        b.rect(x, y, w, h, r, self.surface);
        b.outline(area, r, self.t.soft(0.35));
        b.glyph(t.icon(), [x + 2, y + 2, 34, 32], 17, self.t.accent);
        b.text(
            t.name(),
            [x + 3, y + 35, w - 6, 22],
            11,
            self.t.fg,
            false,
            true,
        );
        self.push(
            [x, y + 32, w, h - 32],
            &say!("{}: flechas para mover", "{}: arrows to move", t.name()),
            Action::Quick(Do::Hold(t)),
        );
        let size = if wide { "\u{e73f}" } else { "\u{e740}" };
        for (dx, g, name, what) in [
            (56, size, tr!("Cambiar tamaño de"), Do::Size(t)),
            (28, "\u{e711}", tr!("Quitar"), Do::Remove(t)),
        ] {
            let area = [x + w - dx, y, 26, 32];
            self.glow(area, self.t.inner);
            self.b.glyph(g, area, 10, self.t.muted);
            let name = format!("{name} {}", t.name());
            self.tip(area, &name, Action::Quick(what));
            self.push(area, &name, Action::Quick(what))
        }
    }
    fn shelf(&mut self, plan: &Plan) {
        let free = self.p.quick.draft.as_ref().map_or(vec![], |d| d.free());
        let note = if free.is_empty() {
            tr!("Están todos puestos. Arrastralos para ordenarlos.")
        } else {
            tr!("Arrastralos para ordenarlos. Disponibles:")
        };
        self.b.text(
            note,
            [LEFT, plan.sliders, WIDE, 28],
            12,
            self.t.muted,
            false,
            false,
        );
        let mut flow = Flow::new(LEFT, plan.sliders + 34, WIDE, 6);
        for (area, t) in flow.grid(3, 36, free.len()).into_iter().zip(free) {
            let [x, y, w, h] = area;
            self.b.rect(x, y, w, h, self.t.inner, self.surface);
            self.b.glyph(t.icon(), [x + 2, y, 32, h], 14, self.t.accent);
            self.b.text(
                t.name(),
                [x + 33, y, w - 36, h],
                12,
                self.t.fg,
                false,
                false,
            );
            self.target(
                area,
                &say!("Agregar {}", "Add {}", t.name()),
                Action::Quick(Do::Add(t)),
            )
        }
        let mut flow = Flow::new(LEFT, plan.foot, WIDE, 8);
        let steps = [
            (tr!("De fábrica"), Do::Factory),
            (tr!("Cancelar"), Do::Cancel),
            (tr!("Guardar"), Do::Save),
        ];
        for (area, (name, what)) in flow.grid(3, 38, 3).into_iter().zip(steps) {
            self.button(area, name, Action::Quick(what), what == Do::Save)
        }
    }
    fn sliders(&mut self, mut y: i32) {
        if let Some(s) = self.p.quick.sound {
            let (icon, text) = if s.muted {
                ("\u{e74f}", tr!("Mudo").into())
            } else {
                ("\u{e767}", crate::lang::percent(s.value))
            };
            let name = if s.muted {
                tr!("Activar")
            } else {
                tr!("Silenciar")
            };
            self.icon(
                [LEFT, y + 2, 36, 36],
                icon,
                name,
                Action::Volume(0),
                s.muted,
            );
            self.toggles(s.muted, tr!("Silenciar"), "");
            self.bar(
                [LEFT + 38, y, 268],
                Slider::Volume,
                "volumen",
                s.value as f32 / 100.,
                |d| Action::Volume(2 * d),
            );
            self.value(y, &text);
            let more = Action::Quick(Do::Detail(Tile::Mixer));
            self.icon(
                [LEFT + WIDE - 32, y + 2, 32, 36],
                "\u{e76c}",
                tr!("Mezclador"),
                more,
                false,
            );
            y += SLIDER
        }
        for (i, l) in self.p.quick.reading.lights.clone().iter().enumerate() {
            self.b
                .glyph("\u{e706}", [LEFT, y + 2, 36, 36], 16, self.t.fg);
            let label = say!("brillo de {}", "{} brightness", l.name);
            self.bar(
                [LEFT + 38, y, 268],
                Slider::Light(i),
                &label,
                l.value as f32 / 100.,
                |d| Action::Quick(Do::Light(i, 5 * d)),
            );
            self.value(y, &crate::lang::percent(l.value));
            y += SLIDER
        }
    }
    fn value(&self, y: i32, text: &str) {
        self.b.text(
            text,
            [LEFT + 304, y, 42, SLIDER],
            12,
            self.t.muted,
            false,
            true,
        )
    }
    /// Deslizador con sus botones. `x`, `y` y ancho total.
    fn bar(
        &mut self,
        [x, y, wide]: [i32; 3],
        slider: Slider,
        label: &str,
        part: f32,
        step: impl Fn(i32) -> Action,
    ) {
        let (b, t) = (self.b, self.t);
        let (left, w, mid) = (x + 40, wide - 80, y + SLIDER / 2);
        let at = (w as f32 * part.clamp(0., 1.)).round() as i32;
        b.rect(left, mid - 2, w, 4, 2, t.soft(0.2));
        b.rect(left, mid - 2, at, 4, 2, t.accent);
        let r = if self.p.held == Some(slider) { 9 } else { 7 };
        b.rect(left + at - r, mid - r, r * 2, r * 2, r, t.fg);
        self.p.tracks.push(([left - 9, y, w + 18, SLIDER], slider));
        for (x, g, name, delta) in [
            (x, "\u{e738}", tr!("Bajar"), -1),
            (x + wide - 28, "\u{e710}", tr!("Subir"), 1),
        ] {
            let area = [x, y + 2, 28, 36];
            self.glow(area, t.inner);
            b.glyph(g, area, 10, t.muted);
            let text = say!(
                "{name} {label}: {} %",
                "{name} {label}: {}%",
                (part * 100.).round()
            );
            self.push(area, &text, step(delta))
        }
    }
    fn playing(&mut self, y: i32, c: &Config) {
        let Some(song) = self.p.music.select(c).cloned() else {
            self.b.text(
                if c.privacy.music {
                    tr!("Sin reproducción")
                } else {
                    tr!("La música está apagada en Privacidad")
                },
                [LEFT, y, WIDE, 42],
                13,
                self.t.muted,
                false,
                true,
            );
            return;
        };
        let toggle = Action::Player(crate::media::Order::Toggle(song.id));
        let (icon, name) = if song.playing {
            ("\u{e769}", tr!("Pausar"))
        } else {
            ("\u{e768}", tr!("Reproducir"))
        };
        self.icon([LEFT, y, 44, 42], icon, name, toggle, true);
        let title = if song.title.is_empty() {
            tr!("Reproductor")
        } else {
            &song.title
        };
        self.button(
            [LEFT + 52, y, WIDE - 52, 42],
            title,
            Action::Page(Page::Media),
            false,
        )
    }
    pub(super) fn mixer(&mut self) {
        let rows = self.p.mix.clone();
        let foot = self.p.size().1 - 56;
        if rows.is_empty() {
            self.b.text(
                tr!("Ninguna aplicación tiene sonido abierto"),
                [LEFT, HEAD, WIDE, APP],
                14,
                self.t.muted,
                false,
                true,
            )
        }
        self.begin_list(HEAD - 6, foot - HEAD - 2, rows.len() as i32 * APP);
        for (i, (row, name)) in rows.iter().enumerate() {
            let y = HEAD - 6 + i as i32 * APP - self.p.scroll;
            let t = self.t;
            if row.path.is_empty() {
                self.b.glyph("\u{e7f4}", [LEFT, y + 9, 36, 36], 20, t.fg)
            } else {
                self.b
                    .icon(&mut self.p.icons, &row.path, name, LEFT + 2, y + 11, 32)
            }
            self.b
                .text(name, [LEFT + 46, y + 2, 236, 20], 13, t.fg, false, false);
            let l = row.level;
            // Lo que suena, bajo el nombre.
            let (x, w) = (LEFT + 86, 180);
            self.b.rect(x, y + 50, w, 3, 1, t.soft(0.1));
            let loud = if l.muted { 0 } else { row.peak as i32 };
            let at = w * loud / crate::mixer::STEPS as i32;
            self.b.rect(x, y + 50, at, 3, 1, t.accent);
            self.bar(
                [LEFT + 46, y + 14, 260],
                Slider::Mix(i),
                &say!("volumen de {name}", "{name} volume"),
                l.value as f32 / 100.,
                |d| Action::Quick(Do::App(i, 2 * d)),
            );
            self.value(y + 14, &crate::lang::percent(l.value));
            let (icon, verb) = if l.muted {
                ("\u{e74f}", tr!("Activar"))
            } else {
                ("\u{e767}", tr!("Silenciar"))
            };
            self.icon(
                [LEFT + WIDE - 34, y + 16, 34, 36],
                icon,
                &format!("{verb} {name}"),
                Action::Quick(Do::MuteApp(i)),
                l.muted,
            );
        }
        self.end_list();
        self.button(
            [LEFT, foot, WIDE, 38],
            tr!("Elegir salida y micrófono"),
            Action::Page(Page::Output),
            false,
        )
    }
}
#[cfg(test)]
impl Panel {
    pub(super) fn sample_pages(&mut self) {
        self.notices = crate::notices::sample();
        let row = |i: usize| crate::mixer::Row {
            key: i.to_string(),
            path: format!(r"C:\{i}.exe"),
            level: crate::mixer::Level {
                value: 40,
                muted: i.is_multiple_of(2),
            },
            peak: 12,
        };
        self.mix = (0..12)
            .map(|i| (row(i), format!("Una aplicación con nombre largo {i}")))
            .collect()
    }
    pub(super) fn sample_spaces(&mut self, case: usize, c: &mut Config) {
        self.space_apps.clear();
        self.spaces.undo = case > 0;
        for i in 0..case * 5 {
            c.spaces.push(crate::spaces::Space {
                name: format!("Un espacio con nombre largo número {i}"),
                ..Default::default()
            });
            self.space_apps.push("Aplicación, Otra".into())
        }
    }
    /// Vacío, completo con una pregunta, y en edición.
    pub(super) fn sample_controls(&mut self, case: usize, c: &Config) {
        use crate::{light::Light, quick::*};
        let device = |name: &str| Device {
            name: name.into(),
            battery: Some(70),
        };
        self.quick = Board::default();
        if case == 0 {
            return;
        }
        self.quick.sound = Some(crate::audio::Sound {
            value: 60,
            muted: false,
        });
        self.quick.learn(Reading {
            wifi: Some(true),
            bluetooth: Some(true),
            airplane: Some(false),
            night: Some(true),
            output: Some("Auriculares con un nombre bastante largo".into()),
            devices: vec![device("Auriculares"), device("Ratón")],
            lights: ["Panel", "Monitor"]
                .map(|name| Light {
                    id: name.into(),
                    name: name.into(),
                    value: 50,
                })
                .into(),
        });
        self.rules = vec![
            (0, tr!("Noche tranquila: perfil Concentración").into()),
            (1, tr!("Otra").into()),
        ];
        if case == 1 {
            self.quick
                .press(Tile::Bluetooth, true, std::time::Instant::now());
        } else {
            self.quick.draft = Some(Draft {
                list: c.quick.list(),
            })
        }
    }
}
