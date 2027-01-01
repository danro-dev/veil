//! `--check-version --aislado <carpeta>`: VEIL busca, baja y pide instalar una versión a un servidor de
//! este equipo. El instalador no se abre: queda anotado con qué se lo habría abierto.
use super::*;
use crate::{
    net::mock,
    paths,
    update::{Do, TICK},
};
use std::{sync::mpsc::Receiver, time::Duration};

const NEXT: &str = "99.0.1";

fn list(version: &str, data: &str) -> String {
    let sum = crate::seal::sha256(data.as_bytes()).unwrap();
    let sum: String = sum.iter().map(|b| format!("{b:02x}")).collect();
    mock::reply(200, "text/plain", &format!("{sum}  VEIL-{version}.exe\n"))
}
fn exe(data: &str) -> String {
    mock::reply(200, "application/octet-stream", data)
}

impl Ui {
    /// Una copia instalada de mentira que pregunta a un servidor con esas respuestas.
    fn server(&mut self, replies: Vec<String>) -> Receiver<String> {
        let (url, asked) = mock::serve(replies);
        self.update_sample(&url, &paths::root().join("programa"));
        asked
    }
    fn button(&self) -> Option<Do> {
        self.panel.update.button.map(|b| b.1)
    }
    fn says(&self, text: &str) {
        let seen = &self.panel.update.text;
        assert!(seen.contains(text), "«{seen}» no dice «{text}»")
    }
    /// El reloj propio, por el mismo camino que lo manda Windows.
    fn beat(&mut self) {
        assert!(self.send(self.dock, WM_TIMER, TICK))
    }
    pub fn check_version(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        let start = std::time::Instant::now();
        let before = self.c.clone();
        assert!(self.c.updates, "de fábrica va encendido");
        self.update_start();
        // Una copia de prueba no busca nada, ni aunque se lo pidan.
        self.update_do(Do::Look);
        assert!(self.button().is_none() && self.update.ran.is_none());

        self.asks_and_installs();
        self.waits_for_what_matters();
        self.stays_off();
        self.tells_what_failed();

        self.save(before.clone());
        assert!(self.c == before);
        POINTER.set(None);
        FRONT.set(None);
        println!("Versión: {} ms", start.elapsed().as_millis());
    }
    fn asks_and_installs(&mut self) {
        let asked = self.server(vec![list(NEXT, "nueva"), exe("nueva")]);
        self.panel.section = section::ADVANCED;
        self.open(Page::Settings);
        self.says(env!("CARGO_PKG_VERSION"));
        assert_eq!(self.button(), Some(Do::Look));
        self.action(Action::Update(Do::Look));
        assert_eq!(self.button(), None, "no se pide dos veces");
        self.wait("Bajarla", 10, |ui| ui.button() == Some(Do::Install));
        assert_eq!(asked.try_iter().count(), 2);
        self.says(NEXT);
        self.action(Action::Update(Do::Install));
        let name = format!("VEIL-{NEXT}.exe");
        let file = paths::root().join("cache").join(name);
        let home = paths::root().join("programa");
        let wanted = [&file, std::path::Path::new("--actualizar"), &home];
        let wanted = wanted.map(|p| p.display().to_string());
        assert_eq!(self.update.ran.take().as_deref(), Some(&wanted[..]));
        // Ya en camino: ni se vuelve a abrir ni ofrece nada.
        self.update_do(Do::Install);
        assert!(self.update.ran.is_none() && self.button().is_none());
    }
    fn waits_for_what_matters(&mut self) {
        let asked = self.server(vec![list(NEXT, "nueva")]);
        self.shut();
        // Con la pantalla apagada los demás relojes se detienen; este no.
        self.sleep_mask = 2;
        self.short.awake = Some(None);
        self.beat();
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while self.button() != Some(Do::Install) {
            assert!(std::time::Instant::now() < end, "no la buscó sola");
            std::thread::sleep(Duration::from_millis(20));
            self.beat();
        }
        // Ya estaba bajada: alcanzó con preguntar.
        assert_eq!(asked.try_iter().count(), 1);
        self.beat();
        assert!(self.update.ran.is_none(), "cortó un «mantener despierto»");
        self.short.awake = None;
        self.mind.chat.push(Default::default());
        self.beat();
        assert!(self.update.ran.is_none(), "perdió una conversación");
        self.mind.chat.clear();
        self.sleep_mask = 0;
        self.open(Page::Settings);
        self.sleep_mask = 2;
        self.beat();
        assert!(self.update.ran.is_none(), "cerró la ventana abierta");
        self.sleep_mask = 0;
        self.shut();
        self.sleep_mask = 2;
        self.beat();
        self.sleep_mask = 0;
        assert!(self.update.ran.is_some(), "nadie lo usa y no se instaló");
    }
    fn stays_off(&mut self) {
        // Apagada, no pregunta nada por su cuenta; pedida, sí.
        let asked = self.server(vec![list("0.1.0", "vieja"), list("0.1.0", "vieja")]);
        self.action(Action::Toggle(crate::catalog::Toggle::Updates));
        assert!(!self.c.updates);
        self.sleep_mask = 2;
        for _ in 0..3 {
            self.beat()
        }
        self.sleep_mask = 0;
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(asked.try_iter().count(), 0);
        self.action(Action::Update(Do::Look));
        self.wait("Pedida a mano", 10, |ui| ui.button() == Some(Do::Look));
        self.says(env!("CARGO_PKG_VERSION"));
        assert_eq!(asked.try_iter().count(), 1);
        // Apagarla mientras busca sola la corta.
        self.action(Action::Toggle(crate::catalog::Toggle::Updates));
        let slow = vec![b"HTTP/1.1 200 OK\r\n\r\n".to_vec(); 40];
        let (url, asked) = mock::drip(slow, Duration::from_millis(100));
        self.update_sample(&url, &paths::root().join("programa"));
        self.beat();
        assert!(asked.recv_timeout(Duration::from_secs(5)).is_ok());
        assert_eq!(self.button(), None);
        self.action(Action::Toggle(crate::catalog::Toggle::Updates));
        assert_eq!(self.button(), Some(Do::Look));
        self.action(Action::Toggle(crate::catalog::Toggle::Updates));
    }
    fn tells_what_failed(&mut self) {
        let _asked = self.server(vec![exe("cualquier cosa"), exe("otra")]);
        // Sola, un tropiezo no se cuenta.
        self.beat();
        self.wait("Falla sola", 10, |ui| ui.button() == Some(Do::Look));
        self.says(env!("CARGO_PKG_VERSION"));
        self.action(Action::Update(Do::Look));
        self.wait("Falla pedida", 10, |ui| ui.button() == Some(Do::Look));
        self.says("GitHub");
        for section in [section::ADVANCED, section::PRIVACY] {
            self.panel.section = section;
            self.open(Page::Settings)
        }
        self.action(Action::About);
        self.shut()
    }
}
