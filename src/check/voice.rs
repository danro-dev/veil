//! Hablarle al asistente de punta a punta, sin micrófono y sin que suene nada: VEIL dice las frases en
//! un archivo, se las hace oír al reconocedor y contesta en otro. `VOZ_MODELO` es la
//! carpeta con el reconocedor, o «bajar».
use super::*;
use crate::{
    island::Tab,
    mind,
    net::mock,
    paths,
    voice::{choose, natural, pack, Do as Voice, Phase},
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
    /// Si la última la dijo una natural, y cuánto dura. Las naturales escriben a 44,1 kHz; las de
    /// Windows, a 16, y no sueltan el archivo hasta la próxima.
    fn told_by(&self) -> (bool, f32) {
        let file = at(self.voice.count);
        let size = std::fs::metadata(&file).unwrap().len();
        let head = std::fs::read(&file).ok();
        let rate = head.map_or(16_000, |d| {
            u32::from_le_bytes(d[24..28].try_into().unwrap())
        });
        (rate == 44_100, (size - 44) as f32 / 2. / rate as f32)
    }
    /// Un botón de la lista de voces, en la ventana de ajustes.
    fn voices(&mut self, what: choose::Do) {
        self.in_voices(Voice::Natural(what))
    }
    fn in_voices(&mut self, what: Voice) {
        self.action(crate::Action::Settings(section::LINKS));
        self.on(true, |ui| ui.speech(what))
    }
    fn shot_voices(&mut self, name: &str) {
        self.on(true, |ui| {
            ui.panel.scroll_by(1 << 20);
            ui.panel();
            ui.panel.scroll_by(-ui.panel.height * 2);
            ui.keep_shot(name)
        })
    }
    /// Qué lugar ocupa una voz en la lista que se ve.
    fn voice_row(&mut self, key: &str) -> usize {
        self.action(crate::Action::Settings(section::LINKS));
        self.on(true, |ui| {
            let list = &ui.panel.web.voices.list;
            list.iter().position(|t| t.key == key).unwrap()
        })
    }
    /// Las voces naturales, con el modelo de la carpeta `VOZ_NATURAL`: no bajarlas, medir, elegir,
    /// hablar, callarse, que fallen y borrarlas. Todo a archivos.
    fn check_tones(&mut self) {
        use natural::pack as own;
        let gone = |ui: &Self| ui.voice_view().getting.is_none();
        assert!(!own::ready() && !self.voice_view().list.iter().any(|t| t.natural));
        // Un servidor que no anda, y cancelar mientras no contesta.
        let (url, _asked) = mock::host(|_| mock::reply(503, "text/plain", "no").into_bytes());
        self.voice.choice.source = own::Source::at(&url);
        self.voices(choose::Do::Get);
        self.wait("No se pudo bajar", 20, gone);
        let why = self.voice_view().fault.unwrap();
        assert!(why.contains("503"), "{why}");
        let (url, asked) = mock::host(|_| {
            std::thread::sleep(Duration::from_secs(4));
            mock::reply(404, "text/plain", "no").into_bytes()
        });
        self.voice.choice.source = own::Source::at(&url);
        self.voices(choose::Do::Get);
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        let start = Instant::now();
        self.voices(choose::Do::Quit);
        assert!(gone(self) && start.elapsed() < Duration::from_millis(300));
        assert_eq!(self.voice_view().fault, None);
        assert!(!own::ready());
        let Some(from) = std::env::var_os("VOZ_NATURAL").map(PathBuf::from) else {
            println!("Sin VOZ_NATURAL: las voces naturales no se abrieron");
            self.voices(choose::Do::Forget);
            return;
        };
        // Una copia: más abajo se rompe un archivo, y el original no se toca.
        std::fs::create_dir_all(own::folder()).unwrap();
        for f in std::fs::read_dir(&from).unwrap().flatten() {
            let name = f.file_name().into_string().unwrap();
            // Lo que usa la prueba que compara con el original no es de las voces.
            if name == "comparar.json" {
                continue;
            }
            if ["onnx", "json", "dll"].iter().any(|e| name.ends_with(e)) {
                std::fs::copy(f.path(), own::folder().join(name)).unwrap();
            }
        }
        assert!(own::ready(), "faltan archivos en {}", from.display());
        self.voices(choose::Do::Pace);
        assert!(self.voice_view().pacing);
        self.wait("Midió", 60, |ui| !ui.voice_view().pacing);
        let pace = self.voice_view().pace.expect("no quedó la medida");
        println!("Este equipo: {pace:?}");
        assert!(pace.good() && pace.memory < 900);
        // Elegir una voz la deja anotada, y las respuestas salen con ella.
        self.shot_voices("voces");
        let first = self.voice_row("natural:F1");
        self.in_voices(Voice::Pick(first));
        assert_eq!(self.c.mind.tone, "natural:F1");
        assert_eq!(self.voice_view().now, Some(first));
        // Las respuestas se leen en la página, que puede estar a la vez que los ajustes.
        self.open(Page::Mind);
        self.say_to("El martes a las cuatro tenés turno con el dentista. Después, nada más.");
        let (natural, long) = self.told_by();
        assert!(natural && (3. ..9.).contains(&long), "{long} s");
        // El ejemplo de otra no cambia la elegida, y suena aunque la página esté cerrada.
        self.dismiss(false);
        let other = self.voice_row("natural:M3");
        self.in_voices(Voice::Sample(other));
        assert_eq!(self.voice_view().trying, Some(other));
        self.wait("Ejemplo", 20, |ui| ui.voice.show.phase == Phase::Off);
        assert!(self.told_by().0 && self.c.mind.tone == "natural:F1");
        assert_eq!(self.voice_view().trying, None);
        // Cerrar los ajustes lo corta.
        self.in_voices(Voice::Sample(other));
        assert!(self.voice.show.phase == Phase::Saying);
        self.shut();
        assert!(self.voice.show.phase == Phase::Off);
        self.open(Page::Mind);
        // Callarla en medio de una larga, y que la próxima salga enseguida.
        let much = "Esta frase es larga para que haya tiempo de callarla mientras se prepara. ";
        self.voice_say(&much.repeat(12), false);
        self.turn(Duration::from_millis(1500), |_| false);
        assert!(self.voice.show.phase == Phase::Saying);
        self.speech(Voice::Hush);
        assert!(self.voice.show.phase == Phase::Off);
        let start = Instant::now();
        self.say_to("Listo, me callé.");
        println!("Después de callarla: {:?}", start.elapsed());
        assert!(self.told_by().0 && self.told_by().1 < 4.);
        // El otro proceso se cae: la misma frase la dice entera la de Windows, y se cuenta.
        self.voice_say(&much.repeat(4), false);
        self.turn(Duration::from_millis(800), |_| false);
        self.voice_crash();
        self.wait("La dijo Windows", 30, |ui| {
            ui.voice.show.phase == Phase::Off
        });
        let why = self.voice_view().fault.unwrap();
        assert!(why.contains("veil.exe") && self.panel.talk.status == why);
        assert!(!self.told_by().0 && self.told_by().1 > 8.);
        assert_eq!(self.c.mind.tone, "natural:F1", "perdió la elegida");
        // Mientras tanto contesta la de Windows, sin volver a avisar.
        self.panel.talk.status.clear();
        self.say_to("Sigo acá.");
        assert!(!self.told_by().0 && self.panel.talk.status.is_empty());
        // Con un archivo roto pasa lo mismo, después de elegirla de nuevo.
        let bad = own::folder().join(own::NETS[3]);
        let size = std::fs::metadata(&bad).unwrap().len();
        self.voice_end();
        std::fs::remove_file(&bad).unwrap();
        std::fs::write(&bad, vec![0; size as usize]).unwrap();
        self.in_voices(Voice::Pick(first));
        assert_eq!(self.voice_view().fault, None);
        self.open(Page::Mind);
        self.say_to("Con un archivo roto, contesta la de Windows.");
        assert!(!self.told_by().0 && self.told_by().1 > 1.5);
        println!("Contó: {}", self.voice_view().fault.unwrap());
        self.voice_row("natural:F1");
        self.shot_voices("voces-falla");
        // Borrarlas no deja nada, y habla la primera de Windows.
        self.voices(choose::Do::Forget);
        assert!(!own::ready() && !own::folder().exists(), "quedó algo");
        let view = self.voice_view();
        assert!(view.fault.is_none() && view.pace.is_none() && view.kept == 0);
        assert!(!view.list[view.now.unwrap()].natural);
        self.open(Page::Mind);
        self.say_to("Otra vez la de siempre.");
        assert!(!self.told_by().0);
        self.shut();
        println!("Voces naturales comprobadas")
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
        self.shut();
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
        self.shut();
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
        self.check_tones();
        // Al sacar el reconocedor no queda nada suyo.
        let start = Instant::now();
        self.speech(Voice::Forget);
        assert!(!pack::ready() && !pack::folder().exists(), "quedó algo");
        assert!(start.elapsed() < Duration::from_secs(5));
        self.voice_end();
        self.shut();
        POINTER.set(None);
        println!("Voz comprobada")
    }
}
