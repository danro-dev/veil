//! El calendario chico que sale de la hora de la barra: el mes, el día elegido y la puerta a la
//! página grande. Y la parte del calendario en Personalización.
use super::{
    agenda::{act, day_label, lower, on_accent, side::color_name, tone, Look, Tones},
    settings::{Kind, Row, TOP},
    *,
};
use crate::{
    agenda::{
        self as engine,
        board::Do,
        own::Own,
        say,
        time::{day, week, week_start, weekday, Day},
    },
    catalog::Toggle,
    desk::Values,
};
use toml::Value;

const ROW: i32 = 40;

/// Lo elegido para el widget vale también acá.
struct Style(Values);
impl Style {
    fn on(&self, key: &str) -> bool {
        self.0.get(key).and_then(Value::as_bool).unwrap_or(true)
    }
    fn text(&self, key: &str) -> &str {
        self.0.get(key).and_then(Value::as_str).unwrap_or("")
    }
}
impl Panel {
    pub(super) fn agenda_rows(&self, c: &Config) -> Vec<Row> {
        let choice = |label: &str, key, items| Row::new(label, key, Kind::Choice(items));
        let set = |key: &'static str, now: &str, items: &[(&'static str, &'static str)]| {
            let items = items.iter();
            items
                .map(|(l, v)| (*l, Action::Set(key, v), now == *v))
                .collect::<Vec<_>>()
        };
        let mut rows = vec![Row::title(tr!("Calendarios"))];
        engine::with(|b| {
            for cal in &b.list {
                let (now, bad) = condition(cal, b);
                let kind = Kind::Calendar {
                    id: cal.def.id.clone(),
                    color: cal.color,
                    on: cal.def.on,
                    now,
                    bad,
                };
                rows.push(Row::new(cal.name(), "", kind))
            }
        });
        rows.push(
            Row::pair(
                tr!("Sumar un calendario"),
                (tr!("Importar .ics…"), own(Own::Import)),
                (tr!("Nuevo"), own(Own::Create)),
            )
            .words(tr!("agregar crear traer archivo")),
        );
        rows.push(
            Row::new(tr!("Suscribirse a uno"), "", Kind::Input(Field::Feed))
                .words(tr!("google outlook icloud feriados dirección secreta ical")),
        );
        rows.push(Row::note(
            tr!("Sirve la dirección secreta de Google, Outlook o iCloud, o la de feriados. Es de solo lectura y se actualiza cada 15 minutos. La dirección queda en las credenciales de Windows y no se vuelve a mostrar."),
            2,
        ));
        rows.push(
            Row::button(tr!("Mis eventos"), tr!("Exportar .ics…"), own(Own::Export))
                .words(tr!("guardar copia archivo calendario")),
        );
        rows.push(Row::title(tr!("Recordatorios")));
        rows.push(Row::toggle(Toggle::AgendaAlerts, c).words(tr!("notificación alarma agenda")));
        let minutes = [
            (tr!("Ninguno"), -1),
            (tr!("A su hora"), 0),
            ("10 min", 10),
            ("30 min", 30),
            ("1 h", 60),
        ];
        let minutes = minutes.map(|(l, n)| (l, own(Own::Remind(n)), c.agenda.remind == n));
        rows.push(
            choice(
                tr!("En un evento nuevo"),
                "agenda.remind",
                minutes.into_iter().collect(),
            )
            .unless(!c.agenda.alerts, tr!("Con los recordatorios encendidos"))
            .words(tr!("aviso minutos antes")),
        );
        rows.push(Row::title(tr!("Cómo se ve")));
        rows.push(choice(
            tr!("Al abrir"),
            "agenda.view",
            set(
                "agenda.view",
                &c.agenda.view,
                &[
                    (tr!("Mes"), "month"),
                    (tr!("Semana"), "week"),
                    (tr!("Agenda"), "agenda"),
                ],
            ),
        ));
        rows.push(choice(
            tr!("La semana empieza"),
            "agenda.first",
            set(
                "agenda.first",
                &c.agenda.first,
                &[
                    ("Windows", "auto"),
                    (tr!("Lunes"), "monday"),
                    (tr!("Sábado"), "saturday"),
                    (tr!("Domingo"), "sunday"),
                ],
            ),
        ));
        rows.push(Row::toggle(Toggle::AgendaWeeks, c));
        rows
    }
    /// En Privacidad: los eventos son de la persona, así que se preguntan aparte.
    pub(super) fn erase_rows(&self) -> Vec<Row> {
        let n = engine::with(|b| b.owned().map(|c| c.events.len()).sum::<usize>());
        let row = if self.board.erasing {
            Row::pair(
                tr!("¿Borrar todos los eventos?"),
                (tr!("Sí, borrar todo"), own(Own::Erase)),
                (tr!("No"), own(Own::Keep)),
            )
        } else {
            Row::button(
                tr!("Calendarios y eventos"),
                tr!("Borrar eventos…"),
                own(Own::Ask),
            )
        };
        let text = say!(
            "Tus {n} eventos, lo que trajeron las suscripciones y sus direcciones. No va con lo de arriba, y no se puede deshacer: exportalos antes si los querés.",
            "Your {n} events, whatever the subscriptions brought and their addresses. It’s separate from the above and can’t be undone, so export them first if you want them."
        );
        vec![
            row.words(tr!("privacidad eliminar limpiar agenda")),
            Row::note(&text, 2),
        ]
    }
    fn calendar_rows(&self, i: usize) -> Vec<Row> {
        engine::with(|b| {
            let Some(cal) = b.list.get(i) else {
                return vec![];
            };
            let id = &cal.def.id;
            let (now, _) = condition(cal, b);
            let mut rows = vec![
                Row::new(
                    tr!("Mostrar sus eventos"),
                    "",
                    Kind::Switch(own(Own::Show(id.clone())), cal.def.on),
                ),
                Row::new(
                    tr!("Avisar de sus eventos"),
                    "",
                    Kind::Switch(own(Own::Alerts(id.clone())), cal.def.alerts),
                ),
                Row::new(tr!("Nombre"), "", Kind::Input(Field::Calendar(id.clone()))),
            ];
            let colors = engine::store::COLORS.into_iter().enumerate();
            let colors = colors.map(|(n, color)| {
                let go = own(Own::Color(id.clone(), color));
                (color, color_name(n), go, cal.color == color)
            });
            rows.push(Row::new(tr!("Color"), "", Kind::Paints(colors.collect())));
            if cal.def.feed {
                let go = own(Own::Fetch(id.clone()));
                rows.push(Row::button(&now, tr!("Actualizar ahora"), go));
                if !cal.feed.fault.is_empty() {
                    rows.push(Row::note(&cal.feed.fault, 1))
                }
                rows.push(Row::note(
                    tr!("Es una suscripción: se puede mirar y copiar, pero los cambios se hacen donde la creaste."),
                    1,
                ))
            } else if let Some(why) = cal.fault {
                rows.push(Row::note(why, 1))
            }
            rows.push(if self.board.leaving {
                Row::pair(
                    if cal.def.feed {
                        tr!("¿Quitar la suscripción?")
                    } else {
                        tr!("¿Quitar el calendario?")
                    },
                    (tr!("Sí, quitar"), own(Own::Drop(id.clone()))),
                    (tr!("No"), own(Own::Keep)),
                )
            } else {
                Row::button(
                    tr!("Ya no lo quiero"),
                    tr!("Quitar…"),
                    own(Own::Leave(id.clone())),
                )
            });
            if self.board.leaving && !cal.def.feed {
                rows.push(Row::note(
                    tr!("Sus eventos dejan de verse. El archivo se guarda en la carpeta de datos, en agenda/quitados."),
                    1,
                ))
            }
            rows
        })
    }
}
/// Cómo está un calendario, en pocas palabras, y si hay algo que mirar.
fn condition(c: &engine::store::Calendar, b: &engine::store::Book) -> (String, bool) {
    if c.def.feed {
        if c.feed.busy {
            return (tr!("Actualizando…").into(), false);
        }
        if c.feed.updated == 0 {
            let bad = !c.feed.fault.is_empty();
            let text = if bad {
                tr!("No se pudo actualizar")
            } else {
                tr!("Sin datos")
            };
            return (text.into(), bad);
        }
        let today = engine::here().0;
        let on = engine::time::day_of(b.home.wall(c.feed.updated));
        let ago = say::ago(c.feed.updated, engine::now(), today, on);
        let bad = c.feed.fails > 1;
        return (
            if bad {
                say!("Sin actualizar desde: {ago}", "Not updated since: {ago}")
            } else {
                say!("Actualizado: {ago}", "Updated: {ago}")
            },
            bad,
        );
    }
    match (c.fault, c.events.len()) {
        (Some(_), _) => (tr!("No se pudo leer el archivo").into(), true),
        (_, 1) => (tr!("1 evento").into(), false),
        (_, n) => (say!("{n} eventos", "{n} events"), false),
    }
}
fn own(what: Own) -> Action {
    Action::Agenda(engine::Do::Own(what))
}
impl Painter<'_> {
    /// Un renglón de la lista de calendarios: se enciende tocándolo y se cambia con «Editar».
    #[allow(clippy::too_many_arguments)]
    pub(super) fn calendar_line(
        &mut self,
        y: i32,
        h: i32,
        label: &str,
        id: String,
        color: u32,
        on: bool,
        now: &str,
        bad: bool,
        show: bool,
    ) {
        let (b, t) = (self.b, self.t);
        let edit = tr!("Editar");
        let small = b.measure(edit, 13, false) + 32;
        let right = self.l.edge - small - 8;
        let area = [self.l.left + 24, y, right - self.l.left - 24, h];
        self.glow(area, t.inner);
        let state = if on { tr!("sí") } else { "no" };
        let name = format!("{label}: {state}. {now}");
        self.push(area, &name, own(Own::Show(id.clone())));
        self.toggles(on, label, now);
        if show {
            let tint = tone(t, color).bar;
            let dot = [self.l.text, y + h / 2 - 6, 12, 12];
            if on {
                b.rect(dot[0], dot[1], 12, 12, 6, tint)
            } else {
                b.stroke(dot, 6, 1.5, tint)
            }
            let area = [self.l.text + 22, y, self.l.control - self.l.text - 30, h];
            b.text(
                label,
                area,
                13,
                if on { t.fg } else { t.muted },
                false,
                false,
            );
            let area = [self.l.control, y, right - self.l.control - 54, h];
            let col = if bad { t.alert } else { t.muted };
            b.text(now, area, 13, col, false, false);
            settings::pill(b, t, right - 46, y + (h - 20) / 2, on)
        }
        let area = [self.l.edge - small, y + 1, small, h - 2];
        let name = format!("{label}: {edit}");
        self.named(area, edit, &name, own(Own::Edit(id)), false)
    }
    /// Muestras de color con nombre. Con contraste alto se lee el nombre.
    pub(super) fn paints(
        &mut self,
        y: i32,
        h: i32,
        items: Vec<(u32, &'static str, Action, bool)>,
        show: bool,
    ) {
        let (b, t) = (self.b, self.t);
        let n = items.len() as i32;
        for (i, (color, name, action, on)) in items.into_iter().enumerate() {
            let area = [self.l.edge - 44 * (n - i as i32), y + 1, 42, h - 2];
            self.glow(area, 12);
            self.push(area, name, action);
            self.option(true, on);
            if !show {
                continue;
            }
            if t.contrast {
                b.text(name, area, 10, t.fg, on, true)
            } else {
                b.rect(area[0] + 9, y + h / 2 - 12, 24, 24, 12, color)
            }
            if on {
                b.stroke([area[0] + 5, y + h / 2 - 16, 32, 32], 16, 2., t.fg)
            }
        }
    }
    pub(super) fn own_calendar(&mut self, i: usize, unit: i32, c: &Config) {
        let title = engine::with(|b| b.list.get(i).map(|c| c.name().to_owned()));
        self.heading(&title.unwrap_or(tr!("Ese calendario ya no está.").into()));
        let rows = self.p.calendar_rows(i);
        self.rows_list(rows, TOP + 42, unit, c)
    }
    pub(super) fn calendar(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let mut k = Look::new(c);
        let widget = c.desk.iter().find(|s| s.kind == "calendar");
        let style = Style(widget.map(|s| s.all()).unwrap_or_default());
        if c.agenda.first == "auto" {
            k.first = match style.text("first") {
                "monday" => 0,
                "saturday" => 5,
                "sunday" => 6,
                _ => k.first,
            }
        }
        if self.p.board.day == 0 {
            (self.p.board.day, self.p.board.page) = (k.today, k.today)
        }
        let size = style.0.get("font").and_then(Value::as_float);
        let size = size.unwrap_or(12.) as i32 + 2;
        let now = engine::time::date(k.today);
        let (year, m, days, _) = system::month(now.0, now.1, self.p.month);
        let title = say::day(k.today, k.today);
        b.text(&title, [19, 10, 240, 34], 15, t.accent, true, false);
        let grow = act(Do::Grow(Some(self.p.board.day)));
        let area = [272, 9, 32, 32];
        self.icon(area, "\u{e740}", tr!("Agrandar"), grow, false);
        let name = tr!(system::MONTHS[m]);
        let name = if style.on("year") || self.p.month != 0 {
            format!("{name}  {year}")
        } else {
            name.to_owned()
        };
        b.text(&name, [19, 51, 180, 36], 20, t.fg, true, false);
        let (back, next) = (tr!("Anterior"), tr!("Siguiente"));
        self.icon(
            [204, 53, 34, 32],
            "\u{e76b}",
            back,
            Action::Month(-1),
            false,
        );
        self.button([241, 53, 56, 32], tr!("Hoy"), Action::Month(0), true);
        self.icon([302, 53, 34, 32], "\u{e76c}", next, Action::Month(1), false);
        let month = day(year, m as i32 + 1, 1);
        let from = week_start(month, k.first);
        let list = engine::with(|b| b.days(from, 42));
        let mut names = [
            tr!("Lu"),
            tr!("Ma"),
            tr!("Mi"),
            tr!("Ju"),
            tr!("Vi"),
            tr!("Sá"),
            tr!("Do"),
        ];
        names.rotate_left(k.first as usize);
        let left = if k.weeks { 24 } else { 17 };
        let step = if k.weeks { 45 } else { 46 };
        if style.on("headers") {
            for (i, name) in names.iter().enumerate() {
                let area = [left + i as i32 * step, 95, step, 26];
                b.text(name, area, 12, t.muted, true, true)
            }
        }
        let top = if style.on("headers") { 124 } else { 108 };
        let mut tones = Tones::default();
        for i in 0..42 {
            let on = from + i;
            let (x, y) = (left + i % 7 * step, top + i / 7 * 36);
            let own = (month..month + days).contains(&on);
            if k.weeks && i % 7 == 0 && (own || (month..month + days).contains(&(on + 6))) {
                let n = week(on, k.first).1.to_string();
                b.text(&n, [4, y, 20, 36], 9, t.muted, false, true)
            }
            if !own && !style.on("neighbors") {
                continue;
            }
            let has = |i: &&engine::store::Item| (i.days().0..=i.days().1).contains(&on);
            let marks: Vec<u32> = list.iter().filter(has).map(|i| i.color).collect();
            let chosen = on == self.p.board.day;
            let today = on == k.today;
            let area = [x + 1, y, step - 2, 36];
            let name = day_label(on, k.today, marks.len());
            self.target(area, &name, act(Do::Pick(on)));
            self.says(Role::Item, State::Chosen(chosen), "", "");
            let mid = x + step / 2;
            let filled = today && matches!(style.text("today"), "" | "circle");
            if filled {
                b.rect(mid - 14, y + 1, 28, 28, 14, t.accent)
            } else if today && style.text("today") == "line" {
                b.rect(mid - 10, y + 26, 20, 2, 1, t.accent)
            }
            if chosen {
                b.stroke([mid - 16, y - 1, 32, 32], 16, 1.5, t.accent)
            }
            let ink = if filled {
                on_accent(t)
            } else if !own {
                t.faint()
            } else if today || style.on("weekends") && weekday(on) >= 5 {
                t.accent
            } else {
                t.fg
            };
            let number = engine::time::date(on).2.to_string();
            b.text(&number, [x, y + 1, step, 28], size, ink, today, true);
            // Hasta tres puntos, de los calendarios de ese día.
            let mut dots: Vec<u32> = vec![];
            for color in marks {
                if !dots.contains(&color) && dots.len() < 3 {
                    dots.push(color)
                }
            }
            let start = mid - dots.len() as i32 * 3 + 1;
            for (n, color) in dots.into_iter().enumerate() {
                let ink = tones.of(t, color).bar;
                b.rect(start + n as i32 * 6, y + 31, 4, 4, 2, ink)
            }
        }
        b.rect(20, 346, 316, 1, 0, self.surface);
        self.near_day(&k, &mut tones);
        b.rect(20, 512, 316, 1, 0, self.surface);
        let own = widget.map_or(Action::Settings(section::DESK), |s| {
            Action::Desk(super::Do::Options(s.id.clone()))
        });
        for (x, glyph, name, go) in [
            (16, "\u{e823}", tr!("Fecha y hora"), settings("dateandtime")),
            (56, "\u{e713}", tr!("Personalización"), own),
            (
                267,
                "\u{e708}",
                tr!("Concentración"),
                settings("quiethours"),
            ),
            (
                304,
                "\u{e7f4}",
                tr!("Notificaciones"),
                settings("notifications"),
            ),
        ] {
            self.icon([x, 518, 34, 34], glyph, name, go, false)
        }
    }
    /// Los eventos del día elegido.
    fn near_day(&mut self, k: &Look, tones: &mut Tones) {
        let (b, t) = (self.b, self.t);
        let on: Day = self.p.board.day;
        let near = say::near(on, k.today);
        b.text(&near, [19, 351, 220, 30], 14, t.fg, true, false);
        if (on - k.today).abs() <= 1 {
            let x = 19 + b.measure(&near, 14, true) + 8;
            let text = lower(&say::brief(on, k.today));
            b.text(&text, [x, 352, 180, 30], 12, t.muted, false, false)
        }
        let area = [304, 350, 32, 32];
        self.icon(area, "\u{e710}", tr!("Evento nuevo"), act(Do::New), false);
        let list = engine::with(|b| b.days(on, 1));
        if list.is_empty() {
            let text = tr!("Nada agendado");
            b.text(text, [19, 386, 310, 30], 13, t.muted, false, false);
            // Un día libre deja lugar para lo que viene.
            let next = engine::with(|b| b.days(on + 1, 30).into_iter().find(|i| i.days().0 > on));
            if let Some(i) = next {
                let area = [19, 424, 310, 24];
                b.text(tr!("Lo próximo"), area, 12, t.muted, true, false);
                let day = say::near(i.days().0, k.today);
                let text = format!("{day} · {}", i.hours(i.days().0, k.twelve));
                self.near_row(tones, &i, &text, 450)
            }
            return;
        }
        let shown = if list.len() > 3 { 2 } else { list.len() };
        let mut y = 384;
        for i in list.iter().take(shown) {
            let mut text = i.hours(on, k.twelve);
            if !i.place.is_empty() {
                text = format!("{text} · {}", i.place)
            }
            self.near_row(tones, i, &text, y);
            y += ROW + 2
        }
        if list.len() > shown {
            let text = say!("Ver los {} eventos", "See all {} events", list.len());
            let go = act(Do::Grow(Some(on)));
            self.button([19, y + 2, 317, 34], &text, go, false)
        }
    }
    fn near_row(&mut self, tones: &mut Tones, i: &engine::store::Item, under: &str, y: i32) {
        let (b, t) = (self.b, self.t);
        let name = format!("{}, {under}", i.title());
        self.target([16, y, 320, ROW], &name, act(Do::Show(i.key.clone())));
        b.rect(21, y + 5, 4, ROW - 10, 2, tones.of(t, i.color).bar);
        b.text(i.title(), [33, y + 3, 298, 19], 13, t.fg, true, false);
        b.text(under, [33, y + 20, 298, 17], 11, t.muted, false, false)
    }
}
