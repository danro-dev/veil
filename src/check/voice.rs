//! Hablarle al asistente de punta a punta, sin micrófono y sin que suene nada: VEIL dice las frases en
//! un archivo, se las hace oír al reconocedor y contesta en otro. `VOZ_MODELO` es la
//! carpeta con el reconocedor, o «bajar».
use super::*;
use crate::{
    island::Tab,
    mind,
    net::mock,
    paths,
    voice::{pack, Do as Voice, Phase},
};
use serde_json::json;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn at(n: usize) -> PathBuf {
    paths::root().join(format!("dicho-{n}.wav"))
}
impl Ui {
    /// Dice una frase en un archivo, para que después la oiga.
    fn say_to(&mut self, text: &str) -> PathBuf {
        self.voice_say(text, false);
        // La primera vez, Windows revisa el programa recién compilado.
        self.wait(&format!("Dijo «{text}»"), 45, |ui| {
            ui.voice.show.phase == Phase::Off
        });
        assert_eq!(self.voice.show.fault, None);
        self.said_all(self.voice.count);
        at(self.voice.count)
    }
    /// Se dijeron esas cosas, y no quedaron en silencio.
    fn said_all(&self, count: usize) {
        assert_eq!((self.voice.count, &self.voice.show.fault), (count, &None));
        let long = std::fs::metadata(at(count)).map_or(0, |m| m.len());
        assert!(long > 10_000, "{count}: quedó vacío")
    }
    fn hears(&mut self, what: &std::path::Path) {
        self.voice.play = Some(what.into());
        self.speech(Voice::Talk);
        self.wait("Escucha", 20, |ui| ui.voice.show.phase == Phase::Hearing)
    }
    pub fn check_voice(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        crate::lang::set("es");
        POINTER.set(Some((900, 500)));
        self.apps.clear();
        self.dock_in.set(true, false);
        self.layout();
        self.render();
        visible(self.dock, true);
        assert!(
            !self.c.mind.speak && !self.c.mind.talk,
            "de fábrica no habla"
        );
        // Apagado, el botón lleva a la página, que explica cómo encenderlo.
        self.speech(Voice::Talk);
        assert!(self.on_page(Page::Mind) && self.voice.show.phase == Phase::Off);
        let calendar = json!({"tool_calls": [{"index": 0, "id": "c1", "type": "function",
            "function": {"name": "read_calendar", "arguments": "{\"from\":\"2027-01-05\",\"days\":1}"}}]});
        let ends = |text: &str| links::said(&[json!({ "content": text })], "stop");
        let (url, seen) = mock::serve(vec![
            links::said(&[calendar], "tool_calls"),
            ends("El martes no tenés **nada** en el calendario."),
            ends("De nada."),
        ]);
        let mut c = self.c.clone();
        c.mind.on = true;
        c.mind.provider = "compatible".into();
        c.mind.address = url;
        c.mind.compatible = "modelo-de-prueba".into();
        c.mind.hear = "es".into();
        c.mind.speak = true;
        self.save(c);
        self.think(mind::Do::New);
        // Sin el reconocedor no se abre el micrófono ni se baja nada solo.
        assert!(!pack::ready());
        self.speech(Voice::Talk);
        assert!(self.voice.show.offer && self.voice.show.phase == Phase::Off);
        self.keep_shot("voz-oferta");
        self.speech(Voice::Hush);
        assert!(!self.voice.show.big());
        self.voice.record = Some(paths::root().into());
        let question = self.say_to("¿Qué tengo el martes en el calendario?");
        let yes = self.say_to("Sí, dale.");
        let thanks = self.say_to("Muchas gracias por la ayuda.");
        let from = std::env::var_os("VOZ_MODELO").map(PathBuf::from);
        if from.as_ref().is_some_and(|p| p.as_os_str() == "bajar") {
            // La bajada de verdad: son 34 MB, solo cuando se pide.
            self.speech(Voice::Get);
            self.wait("Empezó a bajar", 30, |ui| {
                ui.voice.show.getting.is_some_and(|v| v > 0.05)
            });
            self.keep_shot("voz-baja");
            self.wait("Bajó", 420, |ui| ui.voice.show.getting.is_none());
            assert_eq!(self.voice.show.fault, None);
            assert_eq!(self.voice.show.phase, Phase::Off, "abrió el micrófono sola")
        } else if let Some(from) = from {
            std::fs::create_dir_all(pack::folder()).unwrap();
            for f in pack::files() {
                std::fs::copy(from.join(f.file_name().unwrap()), f).unwrap();
            }
        } else {
            println!("Sin VOZ_MODELO: se comprobó hablar, no escuchar");
            return;
        }
        assert!(pack::ready());
        // Cancelar, apagar y cerrar la página sueltan el micrófono, y nada de lo dicho se manda.
        self.hears(&question);
        self.speech(Voice::Hush);
        assert_eq!(self.voice.show.phase, Phase::Off);
        // Apagar el asistente también, aunque la página siga a la vista.
        self.hears(&question);
        let on = self.c.clone();
        let mut off = on.clone();
        off.mind.on = false;
        self.save(off);
        self.wait("Se apagó", 1, |ui| ui.voice.show.phase == Phase::Off);
        self.save(on);
        self.hears(&question);
        self.dismiss(false);
        assert_eq!(self.voice.show.phase, Phase::Off);
        assert!(self.mind.chat.is_empty() && seen.try_recv().is_err());
        // Una pregunta entera: se entiende, pide permiso en voz alta y un «sí» dicho alcanza.
        self.open(Page::Mind);
        // En un escritorio que no se ve, Windows no la deja adelante.
        FRONT.set(Some(self.popup as isize));
        self.hears(&question);
        self.wait("Muestra lo que oye", 20, |ui| {
            ui.voice.show.text.split_whitespace().count() > 3
        });
        self.keep_shot("voz-escucha");
        self.wait("Preguntó", 20, |ui| ui.mind.chat.len() == 1);
        self.voice.play = Some(yes);
        let ask = self.mind.chat[0].ask.to_lowercase();
        println!("Entendió: {ask}");
        assert!(
            ask.contains("martes") && ask.contains("calendario"),
            "{ask}"
        );
        let sent = seen.recv().unwrap();
        assert!(sent.contains("read aloud"), "no sabe que va a leerse");
        self.wait("Espera permiso", 20, |ui| !ui.mind.cards.is_empty());
        assert!(!self.c.mind.agenda);
        // En un archivo se habla en un momento: se mira qué quedó escrito.
        self.wait("Contestó en voz", 40, |ui| {
            ui.c.mind.agenda && !ui.mind.busy && ui.voice.show.phase == Phase::Off
        });
        // El permiso y la respuesta.
        self.said_all(5);
        assert_eq!(self.mind.chat[0].error, None);
        // Lo escrito no se contesta en voz.
        assert!(!self.voice.asked);
        // Desde la isla, sin abrir la página.
        FRONT.set(None);
        self.dismiss(false);
        if self.island_free() {
            self.hears(&thanks);
            assert!(self.island.open && self.island.tab == Tab::Mind);
            self.wait("Preguntó desde la isla", 20, |ui| ui.mind.chat.len() == 2);
            self.wait("Contestó en la isla", 20, |ui| {
                !ui.mind.busy && ui.voice.show.phase == Phase::Off
            });
            self.said_all(6);
            let ask = &self.mind.chat[1].ask;
            assert!(ask.to_lowercase().contains("gracias"), "{ask}");
            self.island_close()
        } else {
            println!("Sin isla en este escritorio")
        }
        // Al sacar el reconocedor no queda nada suyo.
        let start = Instant::now();
        self.speech(Voice::Forget);
        assert!(!pack::ready() && !pack::folder().exists(), "quedó algo");
        assert!(start.elapsed() < Duration::from_secs(5));
        self.voice_end();
        self.dismiss(false);
        POINTER.set(None);
        println!("Voz comprobada")
    }
}
