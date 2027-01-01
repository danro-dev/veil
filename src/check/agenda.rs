//! El calendario con la ventana de verdad: escribir, elegir, arrastrar, borrar, deshacer, avisar y
//! suscribirse a un servidor de este mismo equipo.
use super::*;
use crate::agenda::{
    self,
    board::{Change, Do as Page_, Side, Slot, View},
    event::Scope,
    own::Own,
    rule::Freq,
    time::{day_of, wall, DAY},
    Do,
};
use std::{
    io::{Read, Write},
    time::{Duration, Instant},
};

const FEED: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//prueba//ES\r\nX-WR-CALNAME:De prueba\r\nBEGIN:VEVENT\r\nUID:uno\r\nDTSTART;VALUE=DATE:20270201\r\nSUMMARY:Suscrito\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

fn page(what: Page_) -> Action {
    Action::Agenda(Do::Page(what))
}
fn titles() -> Vec<String> {
    let mut all: Vec<_> = agenda::with(|b| {
        let own = b.owned().flat_map(|c| c.events.iter());
        own.map(|e| e.title.clone()).collect()
    });
    all.sort();
    all
}
fn find(title: &str) -> agenda::store::Item {
    let today = agenda::here().0;
    let list = agenda::with(|b| b.days(today - 40, 120));
    let found = list.into_iter().find(|i| i.title() == title);
    found.unwrap_or_else(|| panic!("no está «{title}»: {:?}", titles()))
}
impl Ui {
    pub(super) fn type_here(&mut self, text: &str) {
        for unit in text.encode_utf16() {
            self.send(self.popup, WM_CHAR, unit as usize);
        }
    }
    pub(super) fn key_here(&mut self, key: u16) {
        self.send(self.popup, WM_KEYDOWN, key as usize);
    }
    /// De un punto del panel a uno de la pantalla.
    fn on_panel(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let k = self.panel_scale;
        let at = |v: i32, from: i32| from + (v as f32 * k) as i32;
        (at(x, self.pos.x), at(y, self.pos.y))
    }
    fn drag_panel(&mut self, from: (i32, i32), to: (i32, i32)) {
        let (a, z) = (self.on_panel(from), self.on_panel(to));
        POINTER.set(Some(a));
        self.send(self.popup, WM_MOUSEMOVE, 0);
        self.send(self.popup, WM_LBUTTONDOWN, 1);
        for i in 1..=6 {
            let part = |a: i32, z: i32| a + (z - a) * i / 6;
            POINTER.set(Some((part(a.0, z.0), part(a.1, z.1))));
            self.send(self.popup, WM_MOUSEMOVE, 1);
        }
        self.send(self.popup, WM_LBUTTONUP, 0);
    }
    pub fn check_agenda(&mut self) {
        assert!(crate::paths::isolated(), "hace falta --aislado");
        self.agenda_wait();
        self.action(Action::Page(Page::Calendar));
        assert!(self.panel.page == Page::Calendar);
        self.press_panel(&page(Page_::Grow(Some(agenda::here().0))));
        assert!(self.panel.page == Page::Agenda, "no se agrandó");
        let today = agenda::here().0;
        // Una frase y Enter.
        self.press_panel(&page(Page_::Field(Slot::Quick)));
        self.type_here(crate::lang::pick(
            "Dentista mañana 15:30 una hora en Pocitos",
            "Dentist tomorrow 3:30pm for an hour at Downtown",
        ));
        assert!(self.panel.board.heard.is_some());
        self.key_here(VK_RETURN);
        let name = crate::lang::pick("Dentista", "Dentist");
        let i = find(name);
        assert_eq!(
            (i.from, i.to),
            (wall(today + 1, 55_800), wall(today + 1, 59_400))
        );
        assert!(!i.place.is_empty());
        println!("Frase rápida: agendada");
        // Editar: otro título, todas las semanas, dos recordatorios.
        self.agenda_do(Do::Show(i.key.clone()));
        assert!(self.panel.board.side == Side::Card);
        self.press_panel(&page(Page_::Edit));
        self.press_panel(&page(Page_::Field(Slot::Title)));
        self.key_here(VK_END);
        self.type_here(" 2");
        self.press_panel(&page(Page_::Side(Side::Repeat)));
        self.press_panel(&page(Page_::Freq(Some(Freq::Weekly))));
        self.press_panel(&page(Page_::Side(Side::Form)));
        self.press_panel(&page(Page_::Save));
        let named = format!("{name} 2");
        let i = find(&named);
        assert!(i.repeats && titles() == [named.clone()], "{:?}", titles());
        println!("Editar y repetir: guardado");
        // Una vez suelta se mueve sola; las demás quedan.
        self.press_panel(&page(Page_::View(View::Week)));
        self.agenda_do(Do::Open(Some(today + 8)));
        let from = self.block(&named, today + 8);
        let hour = self.panel.board.grid.hour;
        self.drag_panel(from, (from.0, from.1 - 2 * hour));
        assert!(self.panel.board.ask.is_some(), "tenía que preguntar cuáles");
        self.press_panel(&page(Page_::Scope(Scope::One)));
        let hours: Vec<_> = agenda::with(|b| b.days(today, 23))
            .iter()
            .map(|i| i.from % DAY)
            .collect();
        assert_eq!(hours, [55_800, 48_600, 55_800, 55_800][..hours.len()]);
        println!("Arrastrar una sola vez: movida");
        // Un hueco arrastrado abre la ficha con esas horas.
        self.agenda_do(Do::Open(Some(today)));
        let g = self.panel.board.grid;
        let col = today - g.first;
        let x = (g.x(col) + g.x(col + 1)) / 2;
        let top = g.area[1] + 40;
        self.drag_panel((x, top), (x, top + g.hour));
        let d = self
            .panel
            .board
            .draft
            .clone()
            .expect("no se abrió la ficha");
        assert_eq!(day_of(d.from), today);
        assert!((d.to - d.from - 3600).abs() <= 900, "{}", d.to - d.from);
        self.type_here("Gym");
        self.send(self.popup, WM_KEYDOWN, VK_RETURN as usize);
        assert_eq!(titles().len(), 2, "{:?}", titles());
        println!("Crear arrastrando: agendado");
        // Borrar y deshacer.
        let gym = find("Gym");
        self.agenda_do(Do::Show(gym.key));
        self.press_panel(&page(Page_::Delete));
        assert_eq!(titles(), std::slice::from_ref(&named));
        self.press_panel(&page(Page_::Undo));
        assert_eq!(titles().len(), 2);
        self.agenda_do(Do::Show(find(&named).key));
        self.press_panel(&page(Page_::Delete));
        let ask = self
            .panel
            .board
            .ask
            .clone()
            .expect("tenía que preguntar cuáles");
        assert!(matches!(ask.what, Change::Drop));
        self.press_panel(&page(Page_::Scope(Scope::All)));
        assert_eq!(titles(), ["Gym"]);
        self.press_panel(&page(Page_::Undo));
        assert_eq!(titles().len(), 2);
        println!("Borrar y deshacer: vuelve");
        // Lo guardado se vuelve a leer igual.
        let again = agenda::store::Book::open(
            crate::paths::root().join("agenda"),
            &self.c.agenda.defs(),
            agenda::zone::Zone::home(),
        );
        let count: usize = again.owned().map(|c| c.events.len()).sum();
        assert_eq!(count, 2);
        // Un evento dentro de poco: cuenta atrás, módulo de la barra y recordatorio.
        let now = agenda::now();
        let key = {
            let start = agenda::with(|b| b.home.wall(now + 15 * 60));
            self.agenda_create_event("Pronto", "", start, Some(30), None, None)
                .unwrap()
        };
        let live = self.island.live.iter().find(|l| l.0 == "agenda");
        assert!(
            live.is_some_and(|l| l.1.title == "Pronto"),
            "sin cuenta atrás"
        );
        assert!(self.agenda.next(1)[0].title == "Pronto");
        assert!(self.agenda.coming.as_ref().is_some_and(|c| c.key == key));
        let calls = self.agenda.calls;
        agenda::freeze(now + 4 * 60);
        self.agenda_tick();
        assert_eq!(self.agenda.calls, calls, "avisó antes de tiempo");
        agenda::freeze(now + 5 * 60 + 5);
        self.agenda_tick();
        assert_eq!(self.agenda.calls, calls + 1, "no avisó");
        self.agenda_tick();
        assert_eq!(self.agenda.calls, calls + 1, "avisó dos veces");
        self.agenda_do(Do::Snooze(key));
        agenda::freeze(now + 10 * 60 + 10);
        self.agenda_tick();
        assert_eq!(
            self.agenda.calls,
            calls + 2,
            "no volvió después de posponer"
        );
        println!("Recordatorio: una vez, y otra al posponer");
        self.check_feed();
        self.check_calendars();
        println!("Calendario andando")
    }
    /// El medio de un bloque dibujado en la semana.
    fn block(&mut self, title: &str, on: i32) -> (i32, i32) {
        self.panel();
        let blocks = &self.panel.board.blocks;
        let own = blocks
            .iter()
            .find(|b| b.1.title() == title && b.1.days().0 == on);
        let [x, y, w, h] = own.unwrap_or_else(|| panic!("sin bloque de «{title}»")).0;
        (x + w / 2, y + h / 2)
    }
    fn check_feed(&mut self) {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/secreto/basic.ics", door.local_addr().unwrap());
        std::thread::spawn(move || {
            for (n, s) in door.incoming().enumerate() {
                let Ok(mut s) = s else { return };
                let mut part = [0; 4096];
                let asked = s.read(&mut part).unwrap_or(0);
                let asked = String::from_utf8_lossy(&part[..asked]).into_owned();
                let reply = match n {
                    0 => format!(
                        "HTTP/1.1 200 OK\r\nETag: \"a\"\r\nContent-Type: text/calendar\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{FEED}",
                        FEED.len()
                    ),
                    _ if asked.contains("\"a\"") => {
                        "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".into()
                    }
                    _ => "HTTP/1.1 500 x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
                };
                let _ = s.write_all(reply.as_bytes());
            }
        });
        let fresh = |ui: &mut Self| {
            let until = Instant::now() + Duration::from_secs(20);
            loop {
                ui.agenda_ready();
                let busy = agenda::with(|b| b.list.iter().any(|c| c.feed.busy));
                if !busy {
                    break;
                }
                assert!(Instant::now() < until, "la suscripción no contestó");
                std::thread::sleep(Duration::from_millis(30))
            }
        };
        self.agenda_join(&url);
        fresh(self);
        let id = agenda::with(|b| {
            let c = b.list.iter().find(|c| c.def.feed).expect("sin suscripción");
            assert_eq!((c.name(), c.events.len()), ("De prueba", 1), "{:?}", c.feed);
            c.def.id.clone()
        });
        // La dirección es secreta: solo está en las credenciales.
        let config = std::fs::read_to_string(crate::paths::root().join("config.toml")).unwrap();
        assert!(config.contains("De prueba") && !config.contains("secreto"));
        assert!(crate::vault::has(&agenda::feed::secret(&id)));
        let own = Own::Fetch(id.clone());
        self.agenda_do(Do::Own(own));
        fresh(self);
        agenda::with(|b| {
            let c = b.calendar(&id).unwrap();
            assert!(c.events.len() == 1 && c.feed.fails == 0, "{:?}", c.feed)
        });
        self.agenda_do(Do::Own(Own::Edit(id.clone())));
        self.agenda_do(Do::Own(Own::Leave(id.clone())));
        self.agenda_do(Do::Own(Own::Drop(id.clone())));
        assert!(
            !crate::vault::has(&agenda::feed::secret(&id)),
            "quedó la dirección"
        );
        assert!(agenda::with(|b| b.calendar(&id).is_none()));
        println!("Suscripción: trae, sigue igual con 304 y se quita entera")
    }
    fn check_calendars(&mut self) {
        let root = crate::paths::root();
        let file = root.join("salida.ics");
        self.agenda_file(&crate::dialogs::Purpose::AgendaExport, &file);
        let before = titles().len();
        self.agenda_file(&crate::dialogs::Purpose::AgendaImport, &file);
        assert_eq!(titles().len(), 2 * before, "{}", self.panel.status);
        self.agenda_file(&crate::dialogs::Purpose::AgendaImport, &file);
        assert_eq!(titles().len(), 2 * before, "importar dos veces duplicó");
        self.agenda_do(Do::Own(Own::Ask));
        self.agenda_do(Do::Own(Own::Erase));
        assert!(titles().is_empty() && self.c.agenda.calendars.is_empty());
        println!("Exportar, importar y borrar todo: bien")
    }
}
