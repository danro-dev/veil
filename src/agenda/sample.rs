//! Calendarios inventados, para las pruebas y las vistas previas. Nunca se cargan en el uso real.
use super::{
    board::{Ask, Board, Change, Draft, Side, Slot, View},
    event::{Event, Scope},
    freeze, ics, sense,
    store::{Book, Feed, Key},
    time::{Wall, DAY},
    zone::Zone,
    Def,
};
use crate::{lang::pick, Config};

/// Miércoles 13 de enero de 2027, 10:40.
const TODAY: &str = "20270113";
fn at(text: &str) -> Wall {
    ics::moment(text).map_or(0, |m| m.at)
}
fn home() -> Zone {
    Zone::windows("Montevideo Standard Time").unwrap_or(Zone::Utc)
}
/// Qué es, cuándo, cuántos minutos y cada cuánto. Sin hora, son días enteros.
fn event(title: &str, start: &str, minutes: i64, rule: &str) -> Event {
    let whole = start.len() == 8;
    Event {
        uid: format!("{title}-{start}"),
        title: title.into(),
        whole,
        start: at(start),
        long: if whole { minutes * DAY } else { minutes * 60 },
        zone: if whole { Zone::Floating } else { home() },
        rule: super::rule::Rule::read(rule),
        alarms: if whole { vec![] } else { vec![10] },
        ..Default::default()
    }
}
fn def(id: &str, name: &str, color: &str) -> Def {
    Def {
        id: id.into(),
        name: name.into(),
        color: color.into(),
        ..Default::default()
    }
}
/// Llena los calendarios: un mes con bastante de todo, o nada.
pub fn fill(busy: bool) {
    freeze(home().utc(at(&format!("{TODAY}T104000"))));
    if !busy {
        return super::change(|b| {
            let rev = b.rev + 1;
            *b = Book::with(home(), vec![(def("personal", "", ""), vec![])]);
            b.rev = rev
        });
    }
    let own = vec![
        Event {
            place: pick("Consultorio Rambla, piso 3", "Riverside Clinic, 3rd floor").into(),
            notes: pick(
                "Llevar la radiografía y el carné.\nPreguntar por el turno de abril.",
                "Bring the X-ray and the ID card.\nAsk about the April slot.",
            )
            .into(),
            alarms: vec![60, 1440],
            ..event(pick("Dentista", "Dentist"), "20270113T153000", 60, "")
        },
        event("Gym", "20270104T073000", 60, "FREQ=WEEKLY;BYDAY=MO,WE,FR"),
        event(
            pick("Cena con los de siempre", "Dinner with the old crew"),
            "20270115T210000",
            150,
            "",
        ),
        event(
            pick("Escapada a la costa", "Trip to the coast"),
            "20270122",
            4,
            "",
        ),
        event(
            pick("Pagar el alquiler", "Pay the rent"),
            "20270105",
            1,
            "FREQ=MONTHLY",
        ),
        event(
            pick("Clase de cerámica", "Pottery class"),
            "20270107T183000",
            120,
            "FREQ=WEEKLY;INTERVAL=2",
        ),
        event(
            pick("Turno para el auto", "Car service"),
            "20270127T090000",
            45,
            "",
        ),
    ];
    let work = vec![
        Event {
            link: "https://meet.google.com/abc-defg-hij".into(),
            alarms: vec![5],
            ..event(
                pick("Reunión de equipo", "Team meeting"),
                "20270104T093000",
                30,
                "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
            )
        },
        event(
            pick(
                "Revisión de diseño con el cliente nuevo",
                "Design review with the new client",
            ),
            "20270113T110000",
            90,
            "",
        ),
        event(pick("Entrevista", "Interview"), "20270113T113000", 60, ""),
        event(
            pick("Entrega del informe trimestral", "Quarterly report due"),
            "20270119",
            1,
            "",
        ),
        event(
            pick("Taller de accesibilidad", "Accessibility workshop"),
            "20270114T140000",
            180,
            "",
        ),
        event(
            pick("Uno a uno", "One on one"),
            "20270106T160000",
            30,
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=WE",
        ),
        event(pick("Conferencia", "Conference"), "20270112", 3, ""),
    ];
    let family = vec![
        event(
            pick("Cumple de Ana", "Ana’s birthday"),
            "20270116",
            1,
            "FREQ=YEARLY",
        ),
        event(
            pick("Almuerzo en lo de los abuelos", "Lunch at grandma’s"),
            "20270117T123000",
            180,
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=SU",
        ),
        event(
            pick("Buscar a los chicos", "Pick up the kids"),
            "20270113T171500",
            30,
            "FREQ=WEEKLY;BYDAY=WE",
        ),
    ];
    let public = vec![
        event(
            pick("Año Nuevo", "New Year’s Day"),
            "20270101",
            1,
            "FREQ=YEARLY",
        ),
        event(
            pick("Día de Reyes", "Three Kings’ Day"),
            "20270106",
            1,
            "FREQ=YEARLY",
        ),
        event(pick("Feriado", "Public holiday"), "20270118", 1, ""),
    ];
    let feed = Def {
        feed: true,
        ..def("feriados", pick("Feriados", "Holidays"), "#12a5b0")
    };
    let list = vec![
        (def("personal", "", "#4c8dff"), own),
        (def("trabajo", pick("Trabajo", "Work"), "#f5a524"), work),
        (def("familia", pick("Familia", "Family"), "#e54892"), family),
        (feed, public),
    ];
    super::change(|b| {
        let rev = b.rev + 1;
        *b = Book::with(home(), list);
        b.rev = rev;
        if let Some(c) = b.list.last_mut() {
            c.feed = Feed {
                updated: super::now() - 300,
                ..Default::default()
            }
        }
    })
}
pub const CASES: [&str; 17] = [
    "mes",
    "semana",
    "lista",
    "evento",
    "ficha",
    "repeticion",
    "avisos",
    "color",
    "pregunta",
    "rapido",
    "mes-vacio",
    "suscrito",
    "por-semana",
    "borrado",
    "lista-vacia",
    "entero",
    "error",
];
/// La página en cada una de sus situaciones.
pub fn board(case: usize, c: &Config) -> Board {
    let name = CASES[case.min(CASES.len() - 1)];
    fill(!name.contains("-vaci"));
    let how = sense();
    let mut b = Board::on(how.today, "personal");
    let key = |cal: &str, title: &str| {
        super::with(|b| {
            let day = b.days(how.today - 12, 40);
            let mut own = day.into_iter().filter(|i| i.key.cal == cal);
            own.find(|i| i.title == title).map(|i| i.key)
        })
    };
    let edit = |b: &mut Board, key: Option<Key>| {
        let found = super::with(|book| {
            let key = key.clone()?;
            Some((book.event(&key)?.once(key.at), key, book.home.clone()))
        });
        if let Some((e, key, home)) = found {
            let mut d = Draft::new(key.cal.clone(), e, &home);
            d.key = Some(key.clone());
            b.key = Some(key);
            b.begin(d, &how, c.clock12)
        }
    };
    let dentist = key("personal", pick("Dentista", "Dentist"));
    let pottery = key("personal", pick("Clase de cerámica", "Pottery class"));
    match name {
        "semana" => b.look(View::Week),
        "lista" | "lista-vacia" => b.look(View::List),
        "evento" => (b.key, b.side) = (dentist, Side::Card),
        "ficha" => {
            b.look(View::Week);
            edit(&mut b, dentist)
        }
        "repeticion" => {
            edit(&mut b, dentist);
            b.freq(Some(super::rule::Freq::Monthly));
            b.monthly(super::board::Monthly::Nth);
            b.stop(super::board::Stop::Day);
            b.show_times(&how, c.clock12);
            (b.side, b.focus) = (Side::Repeat, None)
        }
        "por-semana" => {
            b.look(View::Week);
            edit(&mut b, pottery);
            b.weekday(0);
            b.stop(super::board::Stop::Count);
            b.show_times(&how, c.clock12);
            b.side = Side::Repeat;
            b.enter(Slot::Count)
        }
        "avisos" => {
            edit(&mut b, dentist);
            b.side = Side::Alarms
        }
        "color" => {
            edit(&mut b, dentist);
            b.side = Side::Calendar
        }
        "pregunta" => {
            b.key.clone_from(&pottery);
            b.ask = pottery.map(|key| Ask {
                key,
                what: Change::Drop,
                scopes: vec![Scope::One, Scope::Rest, Scope::All],
                back: Side::Card,
            });
            b.side = Side::Ask
        }
        "rapido" => {
            let text = pick(
                "Pintar el patio sábado 10 a 12:30 en casa",
                "Paint the patio Saturday 10 to 12:30 at home",
            );
            b.quick = crate::desk::Text::new(text);
            b.focus = Some(Slot::Quick);
            b.listen(&how)
        }
        "suscrito" => {
            b.key = key("feriados", pick("Feriado", "Public holiday"));
            b.side = Side::Card
        }
        "borrado" => {
            b.look(View::Week);
            b.note = Some((tr!("Evento borrado").into(), true))
        }
        "entero" => {
            edit(&mut b, dentist);
            b.whole();
            b.show_times(&how, c.clock12);
            b.focus = None
        }
        "error" => {
            edit(&mut b, dentist);
            b.enter(Slot::At);
            if let Some(t) = b.text_mut(Slot::At) {
                t.insert(pick("tardecita", "teatime"), std::time::Instant::now());
            }
            b.commit(&how, c.clock12);
        }
        _ => {}
    }
    b
}
#[cfg(debug_assertions)]
impl crate::Ui {
    /// Cada situación de la página, y después los temas, los idiomas y los tamaños difíciles.
    pub fn preview_agenda(&mut self) {
        use crate::{panel::Page, themes, Theme};
        let saved = (self.c.clone(), self.t.clone());
        let was = crate::lang::spanish();
        let shot = |ui: &mut Self, page: Page, case: usize, name: &str| {
            ui.panel.open(page);
            ui.panel.board = board(case, &ui.c);
            ui.card_layout();
            ui.panel();
            assert_eq!(ui.panel.labels.len(), ui.panel.hits.len());
            ui.card.save(&format!("agenda-{name}.preview.png"))
        };
        for (i, name) in CASES.into_iter().enumerate() {
            shot(self, Page::Agenda, i, name)
        }
        shot(self, Page::Calendar, 0, "chico");
        shot(self, Page::Calendar, 10, "chico-vacio");
        crate::lang::set(if was { "en" } else { "es" });
        for (i, name) in [(0, "mes"), (1, "semana"), (4, "ficha"), (9, "rapido")] {
            shot(self, Page::Agenda, i, &format!("otro-idioma-{name}"))
        }
        crate::lang::set(if was { "es" } else { "en" });
        self.c.agenda.weeks = true;
        self.c.clock12 = true;
        self.c.agenda.first = "sunday".into();
        shot(self, Page::Agenda, 0, "semanas-mes");
        shot(self, Page::Agenda, 1, "semanas-semana");
        shot(self, Page::Calendar, 0, "semanas-chico");
        self.c = saved.0.clone();
        for (id, mode) in [("papel", "light"), ("lavanda", "dark"), ("neon", "dark")] {
            if let Some(file) = themes::find(id) {
                self.c.theme = id.into();
                file.dress(&mut self.c);
                self.c.mode = mode.into();
                self.t = Theme::with(&self.c, "", true);
                shot(self, Page::Agenda, 0, &format!("tema-{id}-mes"));
                shot(self, Page::Agenda, 1, &format!("tema-{id}-semana"));
                shot(self, Page::Calendar, 0, &format!("tema-{id}-chico"))
            }
        }
        self.c = saved.0.clone();
        self.t = Theme::plain();
        self.t.retint(&self.c);
        for (i, name) in [(0, "mes"), (1, "semana"), (4, "ficha"), (7, "color")] {
            shot(self, Page::Agenda, i, &format!("contraste-{name}"))
        }
        self.t = saved.1.clone();
        self.c.text_scale = 1.5;
        shot(self, Page::Agenda, 4, "texto-ficha");
        shot(self, Page::Calendar, 0, "texto-chico");
        (self.c, self.t) = saved;
        self.panel.board = Board::default()
    }
}
/// Un diciembre con doce cosas, o el mismo mes sin nada, para el video de presentación.
#[cfg(debug_assertions)]
pub fn promo(busy: bool) -> Board {
    let own = [
        event(
            pick("Gimnasio", "Gym"),
            "20261202T070000",
            60,
            "FREQ=WEEKLY;BYDAY=WE;COUNT=5",
        ),
        event(
            pick("Cata de café", "Coffee tasting"),
            "20261205T110000",
            60,
            "",
        ),
        event(
            pick("Noche de cine", "Movie night"),
            "20261211T203000",
            120,
            "",
        ),
        event(
            pick("Viaje a la costa", "Trip to the coast"),
            "20261218",
            3,
            "",
        ),
        event(
            pick("Clase de cerámica", "Pottery class"),
            "20261215T183000",
            120,
            "",
        ),
        event(pick("Fin de año", "New Year’s Eve"), "20261231", 1, ""),
    ];
    let work = [
        event(
            pick("Almuerzo del equipo", "Team lunch"),
            "20261203T123000",
            60,
            "",
        ),
        event(
            pick("Plan de la semana", "Sprint planning"),
            "20261207T100000",
            60,
            "FREQ=WEEKLY;INTERVAL=2;COUNT=2",
        ),
        event(
            pick("Demo con el cliente", "Client demo"),
            "20261210T150000",
            45,
            "",
        ),
        event(
            pick("Presupuesto", "Budget review"),
            "20261214T110000",
            60,
            "",
        ),
        event(
            pick("Día de estreno", "Launch day"),
            "20261230T170000",
            30,
            "",
        ),
        event(
            pick("Revisión de diseño", "Design review"),
            "20261230T150000",
            45,
            "",
        ),
    ];
    freeze(home().utc(at("20261230T100800")));
    let (own, work) = if busy {
        (own.to_vec(), work.to_vec())
    } else {
        (vec![], vec![])
    };
    super::change(|b| {
        let rev = b.rev + 1;
        *b = Book::with(
            home(),
            vec![
                (def("personal", "Personal", "#f2a65a"), own),
                (def("work", "Work", "#5b8def"), work),
            ],
        );
        b.rev = rev
    });
    let how = sense();
    Board::on(how.today, "personal")
}
