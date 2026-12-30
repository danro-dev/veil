//! Fondos y escenas de punta a punta, fuera de la pantalla y sin tocar el escritorio de nadie.
use super::*;
use crate::{
    dialogs::Purpose,
    draw,
    panel::{Wall, FILMS},
    paths, stage,
};
use std::time::{Duration, Instant};

impl Ui {
    /// Atiende a los hilos hasta que se cumpla `done`.
    pub(super) fn until(&mut self, what: &str, seconds: u64, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(
                start.elapsed().as_secs() < seconds,
                "{what}: pasaron {seconds} s. Escena: «{}». Panel: «{}»",
                self.stage.why,
                self.panel.status
            );
            std::thread::sleep(Duration::from_millis(20));
            pump();
            if self.walls_ready() {
                self.panel()
            }
            self.rest_ready();
            self.control_ready();
            self.desk_ready();
            self.stage_tick();
            self.desk_stages();
            self.rest_tick()
        }
        println!("{what}: {} ms", start.elapsed().as_millis())
    }
    fn wall_button(&mut self, w: Wall) {
        self.press_panel(&Action::Wall(w));
    }
    pub fn check_walls(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        let photos = paths::root().join("fotos");
        std::fs::create_dir_all(&photos).unwrap();
        for (i, [a, b]) in [
            [0xff5f0f40, 0xfffb8b24],
            [0xff1b4332, 0xff95d5b2],
            [0xff10002b, 0xffc77dff],
        ]
        .into_iter()
        .enumerate()
        {
            let p = draw::Canvas::new(640, 360);
            p.clear();
            p.gradient([0, 0, 640, 360], 0, a, b, 30.);
            p.export(&photos.join(format!("{i}.png"))).unwrap()
        }
        self.check_images(&photos);
        self.check_moments(&photos);
        self.check_scenes();
        self.check_films();
        POINTER.set(None);
        self.dismiss(false)
    }
    fn check_images(&mut self, photos: &std::path::Path) {
        self.open(Page::Backgrounds);
        self.wall_file(Purpose::WallFolder, photos);
        let shown = |ui: &Self| {
            let lib = ui.panel.back.library.as_ref();
            lib.is_some_and(|l| l.files.len() >= 3 && !l.looking())
        };
        self.until("Biblioteca", 10, shown);
        let find = |ui: &Self| {
            let lib = ui.panel.back.library.as_ref().unwrap();
            let i = lib.files.iter().position(|f| f.ends_with("0.png")).unwrap();
            (i, lib.files[i].clone())
        };
        let (i, path) = find(self);
        self.until("Miniaturas", 10, |ui| {
            let lib = ui.panel.back.library.as_ref();
            lib.is_some_and(|l| l.color(&path).is_some())
        });
        let (own, before) = (self.c.clone(), self.t.accent);
        self.wall_button(Wall::Open(i));
        assert_ne!(self.t.accent, before, "probar una imagen pinta VEIL");
        assert!(self.c == own, "probar no guarda");
        self.press_panel(&Action::Back);
        assert_eq!(self.t.accent, before);
        self.wall_button(Wall::Open(i));
        self.wall_button(Wall::Apply);
        self.until("Aplicar", 10, |ui| ui.panel.status.contains("prueba"));
        assert!(self.c == own, "un cambio que no se hizo no se guarda");
        self.dismiss(false);
        assert_eq!(self.t.accent, before, "cerrar vuelve a lo guardado")
    }
    /// Con `VEIL_VIDEOS`, videos de verdad: se eligen, se pasan, se detienen y vuelven.
    fn check_films(&mut self) {
        let Ok(folder) = std::env::var("VEIL_VIDEOS") else {
            return println!("Sin VEIL_VIDEOS: no se reproduce ningún video");
        };
        self.open(Page::Backgrounds);
        self.wall_file(Purpose::SlidesFolder, std::path::Path::new(&folder));
        // Como solo trae videos, lleva a su pestaña.
        self.until("Videos encontrados", 20, |ui| {
            let films = ui.panel.back.films.as_ref();
            ui.panel.back.tab == FILMS && films.is_some_and(|l| l.files.len() > 1 && !l.looking())
        });
        let first = self.panel.back.films.as_ref().unwrap().files[0].clone();
        self.until("Miniatura y datos", 20, |ui| {
            let films = ui.panel.back.films.as_ref().unwrap();
            let shot = films.shots.get(&first).cloned().flatten();
            shot.is_some_and(|s| s.about.is_some() && !s.pixels.is_empty())
        });
        let playing = |ui: &Self| ui.stage.ready() && ui.stage.clip.is_some();
        self.wall_button(Wall::Film(0));
        // Sin prueba de quince segundos: queda puesto.
        assert!(self.c.scenes.film() && self.stage.trial.is_none());
        assert!(self.c.scenes.playlist.is_empty());
        self.until("Un video de fondo", 20, playing);
        assert_eq!(self.stage.clip.as_ref().unwrap().file, first);
        self.wall_button(Wall::Reel(true));
        assert_eq!(self.c.scenes.playlist, folder);
        self.until("Todos, empezando por el que se veía", 20, |ui| {
            ui.stage
                .clip
                .as_ref()
                .is_some_and(|c| c.of > 1 && c.file == first)
        });
        self.wall_button(Wall::Next);
        self.until("Siguiente", 20, |ui| {
            ui.stage.clip.as_ref().is_some_and(|c| c.file != first)
        });
        let second = self.stage.clip.clone();
        // Al bloquear se cierra; al volver sigue con el mismo.
        self.stage.close("");
        assert!(!self.stage.running() && self.stage.clip.is_none());
        self.until("Vuelve con el mismo", 20, playing);
        assert_eq!(self.stage.clip, second);
        self.until("Consumo del video", 20, |ui| {
            ui.stage.used.contains_key("video")
        });
        println!("{}", stage::describe(&self.stage.used["video"]));
        self.wall_button(Wall::Reel(false));
        assert!(self.c.scenes.playlist.is_empty() && self.c.scenes.film());
        self.press_panel(&Action::Wall(Wall::Restore));
        assert!(!self.stage.running() && self.c.scenes.active.is_empty());
        self.stage.wait()
    }
    fn check_moments(&mut self, photos: &std::path::Path) {
        let own = self.c.clone();
        self.wall_file(Purpose::Moment(None), &photos.join("1.png"));
        let w = &self.c.wallpapers;
        assert!(w.schedule && w.times.len() == 1 && self.panel.back.tab == 2);
        self.wall_button(Wall::DropMoment(0));
        assert!(self.c == own)
    }
    fn check_scenes(&mut self) {
        self.open(Page::Backgrounds);
        self.wall_button(Wall::Tab(1));
        self.until("Escenas", 10, |ui| ui.panel.back.scenes.len() >= 8);
        let list = &self.panel.back.scenes;
        let at = list.iter().position(|k| k.scene.id == "reloj").unwrap();
        self.wall_button(Wall::Scene(at));
        if stage::browser().is_none() {
            return println!("Sin WebView2: no se abre ninguna escena");
        }
        let own = self.c.clone();
        let hits = self.panel.hits.iter().map(|h| h.1.clone());
        let choice = hits
            .filter(|a| matches!(a, Action::Wall(Wall::Option(id, _)) if id == "forma"))
            .nth(1);
        let choice = choice.expect("los tres diseños del reloj");
        self.press_panel(&choice);
        assert!(self.c != own);
        self.undo_to(&own);

        self.wall_button(Wall::Window);
        self.until("Escena en una ventana", 15, |ui| ui.stage.looking());
        self.stage.stop_looking();

        // Una de VEIL queda encendida sin preguntar.
        self.wall_button(Wall::On("reloj".into()));
        assert!(self.stage.left().is_none() && self.c.scenes.active == "reloj");
        self.until("Escena de VEIL", 15, |ui| {
            ui.stage.why.starts_with("En marcha")
        });
        self.wall_button(Wall::Off);
        // Una ajena se prueba: termina sola, lo cuenta, y con «Sí» queda encendida.
        let id = stage::create(&stage::own_folder()).unwrap().scene.id;
        self.find_scenes();
        let at = |ui: &Self| {
            let mut list = ui.panel.back.scenes.iter();
            list.position(|k| k.scene.id == id)
        };
        self.until("Escena propia", 10, |ui| at(ui).is_some());
        let i = at(self).unwrap();
        self.wall(Wall::Scene(i));
        self.wall_button(Wall::On(id.clone()));
        assert!(self.stage.left().is_some_and(|s| s > 10));
        self.until("Prueba de la escena", 15, |ui| {
            ui.stage.why.starts_with("En marcha")
        });
        assert!(self.c.scenes.active.is_empty());
        let past = Instant::now().checked_sub(Duration::from_secs(16)).unwrap();
        self.stage.trial = Some((id.clone(), past));
        self.trial_tick();
        assert!(!self.stage.running());
        self.wall_button(Wall::Keep);
        assert_eq!(
            (&*self.c.scenes.active, &*self.c.scenes.place),
            (&*id, "icons")
        );
        self.until("Escena encendida", 15, |ui| {
            ui.stage.why.starts_with("En marcha")
        });
        self.until("Consumo", 15, |ui| ui.stage.used.contains_key(&id));
        println!("{}", stage::describe(&self.stage.used[&id]));

        // Al bloquear se cierra; al volver se abre sola.
        self.stage.close("");
        assert!(!self.stage.running());
        self.until("Vuelve a abrirse", 15, |ui| {
            ui.stage.why.starts_with("En marcha")
        });
        self.wall_button(Wall::Off);
        assert!(!self.stage.running() && self.c.scenes.active.is_empty());
        self.stage.wait()
    }
}
