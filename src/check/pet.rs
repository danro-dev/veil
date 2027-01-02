//! La mascota en marcha: qué hace en cada momento, que se mueva donde se la ve y que con nada que
//! contar se quede quieta.
use super::*;
use crate::{
    mascot::{stage, Mood, Who},
    mind::Do,
    paths,
    voice::Phase,
};
use std::time::{Duration, Instant};

impl Ui {
    /// Deja pasar el tiempo y cuenta los cuadros y lo que llevó dibujarlos.
    fn pet_watch(&mut self, ms: u64) -> (u32, f64) {
        let before = self.pet.drawn;
        self.turn(Duration::from_millis(ms), |_| false);
        let after = self.pet.drawn;
        let n = after.0 - before.0;
        let cost = (after.1 - before.1).as_secs_f64() * 1000. / f64::from(n.max(1));
        (n, cost)
    }
    pub fn check_pet(&mut self) {
        let mut c = self.c.clone();
        (c.mind.on, c.mind.pet, c.motion, c.bar) = (true, "robot".into(), true, true);
        c.mind.provider = "ollama".into();
        c.mind.ollama = "modelo-de-prueba".into();
        // Nada escucha ahí: cualquier pregunta falla enseguida.
        c.mind.ollama_at = "http://127.0.0.1:9".into();
        c.island.silent = false;
        self.save(c);
        assert_eq!(stage::who(), Some(Who::Robot));
        assert!(self.targets.pet.is_some(), "no está en la barra");
        // Llega de la barra, saluda y se queda mirando.
        self.open(Page::Mind);
        assert_eq!(stage::mood(), Mood::Idle);
        let start = Instant::now();
        let (n, cost) = self.pet_watch(900);
        println!("Saludo: {n} cuadros de {cost:.2} ms");
        assert_eq!(stage::mood(), Mood::Hello);
        assert!(n > 20, "se ve a los saltos: {n}");
        self.card
            .export(&paths::root().join("vivo-saludo.png"))
            .unwrap();
        // Lo que tiene atrás es lo del panel sin ella: dibujarla cien veces no deja rastro.
        let whole = self.card.snapshot();
        self.paint_panel();
        let again = self.card.snapshot();
        let apart = whole
            .iter()
            .zip(&again)
            .filter(|(a, b)| a.abs_diff(**b) > 12);
        println!(
            "Distinto al dibujar todo: {} de {}",
            apart.count(),
            whole.len()
        );
        self.think(Do::Poke);
        self.pet_watch(300);
        assert_eq!(stage::mood(), Mood::Poke);
        self.pet_watch(1400);
        // Pensando, y después sin poder llegar.
        self.think(Do::Suggest("Hola".into()));
        assert!(self.mind.busy);
        self.pet_frame();
        assert_eq!(stage::mood(), Mood::Think);
        self.wait("No pudo llegar", 30, |ui| !ui.mind.busy);
        self.pet_watch(400);
        assert_eq!(stage::mood(), Mood::Fail);
        self.card
            .export(&paths::root().join("vivo-falla.png"))
            .unwrap();
        // Hablando mueve la boca aunque la voz no diga su volumen.
        self.voice.show.phase = Phase::Saying;
        self.pet_wake();
        self.pet_watch(300);
        assert_eq!(stage::mood(), Mood::Talk);
        self.voice.show.phase = Phase::Off;
        // Cerrado el panel queda en la barra, casi quieta.
        self.dismiss(false);
        self.pet_watch(3000);
        let (n, cost) = self.pet_watch(8000);
        println!("En la barra, 8 s: {n} cuadros de {cost:.2} ms");
        assert!(n < 50, "no se queda quieta: {n}");
        // Sin movimiento no hay cuadros.
        let mut c = self.c.clone();
        c.motion = false;
        self.save(c);
        self.pet_watch(600);
        let (n, _) = self.pet_watch(2500);
        assert_eq!(n, 0);
        // Dormida tampoco, que es como está de noche o con «No molestar».
        let mut c = self.c.clone();
        c.island.silent = true;
        self.save(c);
        self.pet_wake();
        self.pet_watch(600);
        assert_eq!(stage::mood(), Mood::Sleep);
        assert_eq!(self.pet_watch(2500).0, 0);
        // Con el logo no hay nadie a quien mover.
        for id in ["logo", "icon"] {
            let mut c = self.c.clone();
            (c.mind.pet, c.motion) = (id.into(), true);
            self.save(c);
            assert!(stage::who().is_none() && self.targets.pet.is_none());
            assert_eq!(self.pet_watch(300).0, 0)
        }
        println!("Mascota comprobada en {} s", start.elapsed().as_secs())
    }
}
