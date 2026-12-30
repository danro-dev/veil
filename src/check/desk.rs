//! Widgets y vista de reposo de punta a punta, con sus ventanas de verdad y sin tocar el ratón.
use super::*;
use crate::{
    desk,
    panel::{Do, View},
    paths,
};
use std::time::Instant;
use toml::Value;

/// La ventana visible que sigue por debajo de `h`. El cristal va pegado a cada una: no cuenta.
fn below(mut h: HWND) -> HWND {
    let glass = crate::wide("VEIL · Cristal");
    let mut text = [0u16; 32];
    unsafe {
        loop {
            h = GetWindow(h, GW_HWNDNEXT);
            let n = GetWindowTextW(h, text.as_mut_ptr(), 32) as usize;
            if h.is_null() || IsWindowVisible(h) != 0 && text[..=n] != glass[..] {
                return h;
            }
        }
    }
}
impl Ui {
    pub(super) fn put_desk(&mut self, kinds: &[&str]) {
        let mut c = self.c.clone();
        // Todos piden la primera celda: cada uno termina en la libre más cercana.
        c.desk = kinds.iter().map(|k| desk::sample(k)).collect();
        // Con todos a la vez, en una pantalla chica no entran medianos.
        for spot in c.desk.iter_mut().skip(11) {
            spot.size = "small".into()
        }
        c.show_desk = true;
        self.save(c);
        assert_eq!(self.desk.tiles.len(), kinds.len(), "un widget por ventana")
    }
    /// Pulsa la parte de un widget que se llama así.
    fn press_tile(&mut self, id: &str, name: &str) {
        let i = self.desk.index(id).unwrap();
        let (hwnd, hits) = (self.desk.tiles[i].hwnd, self.desk.tiles[i].face.names());
        let hit = hits.iter().find(|h| h.1 == name);
        let hit = hit.unwrap_or_else(|| panic!("falta «{name}» en {hits:?}"));
        let at = self.desk.part(hwnd, hit.0).unwrap().0;
        self.press(hwnd, middle(at))
    }
    fn write_tile(&mut self, id: &str, text: &str) {
        let hwnd = self.desk.tiles[self.desk.index(id).unwrap()].hwnd;
        for unit in text.encode_utf16() {
            self.send(hwnd, WM_CHAR, unit.into());
        }
    }
    pub fn check_desk(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        let start = Instant::now();
        let factory = self.c.clone();
        // Como si no hubiera ninguna ventana: los widgets tapados no se dibujan.
        self.apps.clear();
        self.check_widgets();
        self.check_desk_editor();
        self.check_desk_settings();
        self.check_rest();
        self.check_boxes();
        let mut c = self.c.clone();
        (c.desk, c.rest, c.show_desk) = (
            factory.desk.clone(),
            factory.rest.clone(),
            factory.show_desk,
        );
        self.save(c);
        assert!(self.c == factory && self.desk.tiles.is_empty());
        POINTER.set(None);
        println!("Escritorio: {} ms", start.elapsed().as_millis())
    }
    fn check_widgets(&mut self) {
        let kinds: Vec<_> = desk::KINDS.iter().map(|k| k.id).collect();
        self.put_desk(&kinds);
        for t in &self.desk.tiles {
            assert!(t.face.fine(), "{}", t.face.spot.kind);
            let style = unsafe { GetWindowLongW(t.hwnd, GWL_EXSTYLE) } as u32;
            // No toman el foco ni aparecen en Alt + Tab.
            assert_eq!(style & WS_EX_NOACTIVATE, WS_EX_NOACTIVATE);
            assert_eq!(style & WS_EX_TOOLWINDOW, WS_EX_TOOLWINDOW);
            assert_eq!(style & WS_EX_TOPMOST, 0)
        }

        let start = Instant::now();
        (0..20).for_each(|_| self.desk_repaint());
        let each = start.elapsed().as_secs_f32() * 50. / kinds.len() as f32;
        println!("Widgets: {each:.2} ms por dibujo");

        // Una tarea nueva se escribe y queda en el disco.
        self.press_tile("tasks", "Agregar una tarea");
        self.write_tile("tasks", "Regar el jazmín 🌱\r");
        self.stop_typing(false);
        self.desk_save();
        let file = paths::root().join("notas").join("tasks.txt");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("[ ] Regar el jazmín 🌱"), "{text}");

        // La cuenta atrás corre, y su aviso llega aunque nadie mire.
        self.press_tile("count", "Empezar");
        let i = self.desk.index("count").unwrap();
        assert!(self.desk.tiles[i].face.waits());
        self.press_tile("count", "Pausar");
        let i = self.desk.index("count").unwrap();
        assert!(!self.desk.tiles[i].face.waits());

        // El menú de cada uno, y Personalización con sus opciones.
        let clock = self.desk.tiles[self.desk.index("clock").unwrap()].hwnd;
        let at = self.desk.part(clock, [10, 10, 10, 10]).unwrap().0;
        self.right(clock, middle(at));
        self.menu_row("Quitar");
        self.menu.hide(false);
        self.press_tile("links", "Agregar accesos");
        assert!(self.opened() && self.panel.view == View::Widget);
        self.dismiss(false)
    }
    fn check_desk_editor(&mut self) {
        self.put_desk(&["clock"]);
        let own = self.c.clone();
        let screen = self.screen.0;
        let drag = |ui: &mut Self, name: &str, to: (i32, i32)| {
            let e = ui.desk.edit.as_ref().unwrap();
            let (hwnd, from) = (e.hwnd, middle(e.place(name).unwrap()));
            POINTER.set(Some(from));
            ui.send(hwnd, WM_LBUTTONDOWN, 1);
            for step in 1..=4 {
                let part = |a: i32, b: i32| a + (b - a) * step / 4;
                POINTER.set(Some((part(from.0, to.0), part(from.1, to.1))));
                ui.send(hwnd, WM_MOUSEMOVE, 1);
            }
            ui.send(hwnd, WM_LBUTTONUP, 0)
        };
        // Se arrastra uno de la bandeja, y cancelar no deja nada.
        for name in ["Cancelar", "Guardar"] {
            self.begin_desk_edit(screen, None);
            let work = self.desk.edit.as_ref().unwrap().work;
            let to = ((work.left + work.right) / 2, work.top + 200);
            drag(self, "Calendario", to);
            let e = self.desk.edit.as_ref().unwrap();
            let (hwnd, at) = (e.hwnd, middle(e.place(name).unwrap()));
            self.press(hwnd, at);
            assert!(self.desk.edit.is_none());
            assert_eq!(self.c.desk.len(), 1 + usize::from(name == "Guardar"))
        }
        assert_eq!(self.desk.tiles.len(), 2);
        assert_ne!(self.c.desk[1].cell, own.desk[0].cell);
        self.undo_to(&own);
        assert_eq!(self.desk.tiles.len(), 1)
    }
    fn check_desk_settings(&mut self) {
        let own = self.c.clone();
        self.action(Action::Desk(Do::Options("clock".into())));
        assert!(self.opened() && self.panel.section == section::DESK);
        self.press_panel(&Action::Desk(Do::Set("design".into(), "hands".into())));
        assert_eq!(self.c.desk[0].options["design"], Value::from("hands"));
        self.undo_to(&own);
        self.dismiss(false);
        self.action(Action::Desk(Do::Remove("clock".into())));
        assert!(self.c.desk.is_empty() && self.desk.tiles.is_empty());
        self.undo_to(&own)
    }
    fn check_rest(&mut self) {
        let mut c = self.c.clone();
        c.rest.lock = "never".into();
        self.save(c);
        self.put_desk(&["clock", "tasks"]);
        self.rest_open();
        assert!(self.rest.open());
        let list = self.rest.windows();
        assert!(!list.is_empty());
        for (hwnd, at) in &list {
            assert!(at[0] < -4000, "una prueba no tapa la pantalla: {at:?}");
            assert!(unsafe { IsWindowVisible(*hwnd) } != 0)
        }
        // Los widgets descansan mientras tanto.
        // Sin optimizar, desenfocar una foto grande tarda.
        self.until("Imagen de reposo", 40, |ui| ui.rest.settled());
        self.rest_tick();
        assert!(self.rest.open(), "quedarse quieto no la cierra");
        self.send(list[0].0, WM_KEYDOWN, VK_SPACE.into());
        assert!(!self.rest.open() && self.rest.windows().is_empty());
        for (hwnd, _) in list {
            assert_eq!(unsafe { IsWindow(hwnd) }, 0)
        }
    }
    /// Una escena en un recuadro y otra en la vista de reposo, cada una justo debajo de lo suyo.
    fn check_boxes(&mut self) {
        if crate::stage::browser().is_none() {
            return println!("Sin WebView2: no se abre ninguna escena");
        }
        self.put_desk(&["scene"]);
        self.action(Action::Desk(Do::Options("scene".into())));
        self.until("Escenas", 10, |ui| ui.panel.back.scenes.len() >= 8);
        self.press_panel(&Action::Desk(Do::Pick("scene".into())));
        self.press_panel(&Action::Picked("aurora".into()));
        self.dismiss(false);
        let live = |ui: &Self| ui.desk.stages.get("scene").is_some_and(|s| s.ready());
        self.until("Escena en un recuadro", 20, live);
        let own = self.desk.tiles[0].hwnd;
        let under = below(own);
        assert_eq!(crate::shell::class(under), "VeilScene");
        let (mut a, mut b) = Default::default();
        unsafe {
            GetWindowRect(own, &mut a);
            GetWindowRect(under, &mut b);
        }
        assert_eq!(
            (a.left, a.top, a.right, a.bottom),
            (b.left, b.top, b.right, b.bottom)
        );
        self.put_desk(&["clock"]);
        assert!(self.desk.stages.is_empty());

        let mut c = self.c.clone();
        (c.rest.background, c.rest.scene) = ("scene".into(), "aurora".into());
        self.save(c);
        self.rest_open();
        self.until("Escena de reposo", 20, |ui| ui.rest.stage.ready());
        let own = self.rest.windows()[0].0;
        assert_eq!(crate::shell::class(below(own)), "VeilScene");
        self.send(own, WM_KEYDOWN, VK_SPACE.into());
        assert!(!self.rest.open());
        self.rest.stage.wait()
    }
}
