//! El asistente con las notas, las tareas y el calendario, de punta a punta: un servicio de este mismo
//! proceso pide cosas y se mira qué quedó en los archivos, qué se le mandó y qué esperó permiso.
use super::*;
use crate::{
    agenda::{self, time},
    mind::{self, tools::Want},
    net::mock,
};
use serde_json::{json, Value};
use std::sync::mpsc::Receiver;

/// El servicio pide una sola cosa.
pub(super) fn asks(name: &str, input: Value) -> String {
    let call = json!({"tool_calls": [{"index": 0, "id": "c1", "type": "function",
        "function": {"name": name, "arguments": input.to_string()}}]});
    links::said(&[call], "tool_calls")
}
pub(super) fn ends(text: &str) -> String {
    links::said(&[json!({ "content": text })], "stop")
}
fn wanted(want: &Want) -> &'static str {
    match want {
        Want::Change(_) => "cambiar",
        Want::Cancel(..) => "sacar",
        Want::Search { .. } => "buscar",
        Want::Agenda { .. } => "calendario",
        Want::Find(_) => "internet",
        Want::Machine(_) => "equipo",
        Want::Pages => "notas",
        _ => "otra cosa",
    }
}
impl Ui {
    /// Pregunta algo y contesta los permisos en orden. Devuelve lo que recibió el servicio.
    pub(super) fn said_to(
        &mut self,
        seen: &Receiver<String>,
        yes: &[(&str, bool)],
        asks: usize,
    ) -> String {
        self.think(mind::Do::Suggest("Dale".into()));
        for (what, ok) in yes {
            self.wait(&format!("Pide permiso: {what}"), 30, |ui| {
                !ui.mind.cards.is_empty() || !ui.mind.busy
            });
            let card = self.mind.cards.first();
            let card = card.unwrap_or_else(|| panic!("no pidió: {:?}", self.mind.chat.last()));
            assert_eq!(wanted(&card.want), *what);
            self.keep_shot(&format!("mano-{what}"));
            let id = self.mind.cards[0].wish.id;
            self.think(if *ok {
                mind::Do::Yes(id)
            } else {
                mind::Do::No(id)
            })
        }
        self.wait("Terminó", 30, |ui| !ui.mind.busy);
        assert_eq!(self.mind.chat.last().unwrap().error, None);
        let all: Vec<_> = (0..asks).map(|_| seen.recv().unwrap()).collect();
        all.last().cloned().unwrap_or_default()
    }
    pub(super) fn undone(&mut self) {
        let turn = self.mind.chat.len() - 1;
        let n = self.mind.chat[turn]
            .undo
            .last()
            .expect("no se puede deshacer")
            .0;
        self.think(mind::Do::Undo(turn, n));
        assert!(self.mind.chat[turn].undo.is_empty(), "no se deshizo")
    }
    pub(super) fn check_hands(&mut self) {
        let day = agenda::here().0 + 1;
        let start = time::wall(day, 15 * 3600);
        let own = self.agenda_create_event("Dentista", "Centro", start, Some(30), None, None);
        own.unwrap();
        let (y, m, d) = time::date(day);
        let day = format!("{y:04}-{m:02}-{d:02}");
        let (url, seen) = mock::serve(vec![
            asks("add_tasks", json!({"tasks": ["Pan", "Café"]})),
            ends("Anotado."),
            asks("add_widget", json!({"widget": "tasks"})),
            ends("Ya está."),
            asks(
                "write_note",
                json!({"text": "Clave del wifi: preguntar", "how": "new"}),
            ),
            ends("Guardado."),
            asks("list_notes", json!({})),
            ends("Sin permiso no puedo."),
            asks("read_calendar", json!({"from": day, "days": 1})),
            asks("change_event", json!({"id": "e1", "time": "17:00"})),
            ends("Lo pasé a las cinco."),
            asks("search", json!({"text": "Dentista Centro", "where": "web"})),
            ends("No busco nada."),
            asks("cancel_event", json!({"id": "e1"})),
            ends("Cancelado."),
        ]);
        let mut c = self.c.clone();
        c.mind.on = true;
        c.mind.provider = "compatible".into();
        c.mind.address = url;
        c.mind.compatible = "modelo-de-prueba".into();
        c.desk.retain(|s| s.kind != "tasks");
        self.save(c);
        assert!(
            !self.c.mind.notes && !self.c.mind.agenda,
            "nace sin permiso"
        );
        self.think(mind::Do::New);
        let list = || {
            let bare = Config {
                desk: vec![],
                ..Config::factory()
            };
            let all = crate::desk::pages::all(&bare);
            all.into_iter().find(|p| p.tasks).map(|p| p.text)
        };
        assert_eq!(list(), None);
        // Sumar no pide permiso: no le cuenta al servicio nada de lo que ya había.
        let told = self.said_to(&seen, &[], 2);
        assert_eq!(list().as_deref(), Some("[ ] Pan\n[ ] Café\n"));
        assert!(told.contains("add_widget") && !told.contains("<document>\\n"));
        self.keep_shot("mano-tareas");
        // El widget nuevo muestra la lista que ya se escribió.
        self.said_to(&seen, &[], 2);
        let spot = self.c.desk.iter().find(|s| s.kind == "tasks").cloned();
        let file = spot.expect("no hay widget").options["file"].clone();
        let id = crate::desk::pages::all(&self.c)
            .into_iter()
            .find(|p| p.tasks && p.shown);
        assert_eq!(id.map(|p| p.id).as_deref(), file.as_str());
        self.undone();
        assert!(!self.c.desk.iter().any(|s| s.kind == "tasks"));
        self.said_to(&seen, &[], 2);
        let kept = crate::desk::pages::all(&self.c);
        assert!(kept.iter().any(|p| p.text == "Clave del wifi: preguntar"));
        self.undone();
        // Leer pide permiso. Con un no, no se lee ni queda permitido.
        let told = self.said_to(&seen, &[("notas", false)], 2);
        assert!(told.contains("said no") && !told.contains("Pan"));
        assert!(!self.c.mind.notes);
        // Con un sí se lee el calendario; moverlo es otro sí.
        let at = |ui: &Ui| {
            let all = agenda::with(|b| b.search("Dentista", agenda::now(), 9));
            let _ = ui;
            all.first().map(|i| time::clock_of(i.from) / 3600)
        };
        let told = self.said_to(&seen, &[("calendario", true), ("cambiar", true)], 3);
        assert!(told.contains("Dentista") && told.contains("<document>"));
        assert!(self.c.mind.agenda && !self.c.mind.notes);
        assert_eq!(at(self), Some(17));
        self.undone();
        assert_eq!(at(self), Some(15));
        // Después de leer lo de la persona, buscar en internet también se pregunta.
        self.said_to(&seen, &[("buscar", false)], 2);
        assert!(self.mind.chat.last().unwrap().did.is_empty());
        self.said_to(&seen, &[("sacar", true)], 2);
        assert_eq!(at(self), None);
        self.undone();
        assert_eq!(at(self), Some(15));
        // El permiso era para un modelo de este equipo: con uno de internet se pide de nuevo.
        let mut c = self.c.clone();
        c.mind.provider = "claude".into();
        self.save(c);
        assert!(!self.c.mind.agenda, "el permiso pasó a otro servicio");
        self.think(mind::Do::New);
        println!("Notas, tareas y calendario comprobados")
    }
}
