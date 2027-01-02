//! La conversación de punta a punta, contra un servicio inventado: cambiar una pregunta, volver a
//! preguntar con otro modelo, mandar una imagen y volver a una conversación guardada.
use super::{
    links::{holding, said},
    *,
};
use crate::{
    mind::{self, Do},
    net::mock,
    panel::Over,
    paths,
};
use serde_json::json;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

impl Ui {
    fn strike(&mut self, code: u16) {
        // Quien usa el equipo puede tener Mayúsculas apretada.
        unsafe { SetKeyboardState([0u8; 256].as_ptr()) };
        self.send(self.popup, WM_KEYDOWN, code as usize);
    }
    fn answered(&mut self, what: &str) {
        self.wait(what, 30, |ui| !ui.mind.busy);
        let turn = self.mind.chat.last().unwrap();
        assert_eq!(turn.error, None, "{what}")
    }
    pub(super) fn check_chat(&mut self) {
        let word = |t: &str| said(&[json!({ "content": t })], "stop");
        let list = json!({"data": [{"id": "modelo-de-prueba"}, {"id": "otro-modelo"}]});
        let (url, seen) = mock::serve(vec![
            mock::reply(200, "application/json", &list.to_string()),
            word("Uno"),
            word("| a | b |\n|---|--:|\n| x | 2 |"),
            word("Uno cambiado"),
            word("Con el otro"),
            word("Es un cuadrado azul"),
            word("Sigo"),
        ]);
        let mut c = self.c.clone();
        c.mind.on = true;
        c.mind.provider = "compatible".into();
        c.mind.address = url;
        c.mind.compatible = "modelo-de-prueba".into();
        c.mind.keep = false;
        self.save(c);
        // Las de las pruebas de antes también están en la lista.
        self.mind.past = Default::default();
        self.think(Do::Models);
        self.wait("Trajo los modelos", 30, |ui| ui.mind.models.len() == 2);
        seen.recv().unwrap();
        self.open(Page::Mind);
        for ask in ["Primera", "Segunda"] {
            self.write_in(ask);
            self.strike(VK_RETURN);
            self.answered(ask);
            seen.recv().unwrap();
        }
        // Cambiar la primera: lo que seguía se va, y no viaja.
        self.think(Do::Edit(0));
        assert_eq!(self.panel.talk.field.get(), "Primera");
        self.strike(VK_ESCAPE);
        assert!(self.panel.talk.editing.is_none() && self.panel.talk.field.get().is_empty());
        assert!(self.on_page(Page::Mind), "Escape cerró la página");
        self.think(Do::Edit(0));
        self.write_in(" cambiada");
        self.strike(VK_RETURN);
        self.answered("Cambió una pregunta");
        let sent = seen.recv().unwrap();
        assert_eq!(self.mind.chat.len(), 1);
        assert!(
            sent.contains("Primera cambiada") && !sent.contains("Segunda"),
            "{sent}"
        );
        // Otra vez, con otro modelo elegido ahí mismo.
        self.think(Do::Choose(true));
        assert_eq!(self.panel.talk.over, Some(Over::Models(true)));
        self.write_in("otro");
        self.keep_shot("elegir");
        self.strike(VK_RETURN);
        self.answered("Preguntó con otro modelo");
        let sent = seen.recv().unwrap();
        assert!(sent.contains("\"otro-modelo\""), "{sent}");
        assert_eq!(self.c.mind.compatible, "otro-modelo");
        assert_eq!(self.mind.chat.len(), 1);
        // Una imagen: viaja achicada, y con ella a la vista no se le da nada para hacer.
        let blue: Vec<u8> = [200, 80, 30, 255].repeat(900 * 600);
        let b = crate::Canvas::new(900, 600);
        b.pixels(&blue, [900, 600], [0, 0, 900, 600]);
        let file = paths::root().join("cuadrado.png");
        b.export(&file).unwrap();
        self.mind_file(&file);
        self.wait("Leyó la imagen", 30, |ui| ui.panel.talk.pics.len() == 1);
        self.strike(VK_RETURN);
        assert!(!self.mind.busy, "mandó una imagen sin pregunta");
        self.write_in("¿Qué es?");
        self.keep_shot("imagen");
        self.strike(VK_RETURN);
        self.answered("Vio la imagen");
        let sent = seen.recv().unwrap();
        assert!(sent.contains("data:image/jpeg;base64,/9j/"), "no viajó");
        assert!(!sent.contains("set_timer"), "le dio herramientas");
        // Otra conversación, y volver a la de antes. Nada de esto tocó el disco.
        self.think(Do::New);
        assert!(self.mind.chat.is_empty());
        let here = || {
            let all = std::fs::read_dir(paths::root().join("charlas"));
            all.into_iter().flatten().count()
        };
        assert_eq!(here(), 0);
        self.think(Do::Past);
        self.write_in("cuadrado");
        assert_eq!(self.panel.talk.past.len(), 1);
        self.keep_shot("anteriores");
        self.strike(VK_RETURN);
        assert_eq!((self.mind.chat.len(), self.panel.talk.over), (2, None));
        // Guardarlas las cifra; seguirla actualiza la misma.
        let mut c = self.c.clone();
        c.mind.keep = true;
        self.save(c);
        assert_eq!(here(), 1);
        self.write_in("Seguí");
        self.strike(VK_RETURN);
        self.answered("Siguió una anterior");
        seen.recv().unwrap();
        assert_eq!((here(), self.mind.chat.len()), (1, 3));
        let mut found = vec![];
        holding(&paths::root().join("charlas"), "cambiada", &mut found);
        assert!(found.is_empty(), "quedó a la vista en {found:?}");
        // Como al abrir VEIL de nuevo.
        self.think(Do::New);
        self.mind.past = Default::default();
        self.think(Do::Past);
        let id = self.panel.talk.past[0].id;
        assert!(self.panel.talk.past[0].title.contains("Primera cambiada"));
        self.think(Do::Erase(id));
        assert!(here() == 0 && self.panel.talk.past.is_empty());
        self.strike(VK_ESCAPE);
        assert!(self.panel.talk.over.is_none() && self.on_page(Page::Mind));
        let mut c = self.c.clone();
        c.mind.keep = false;
        self.save(c);
        self.think(mind::Do::New);
        println!("Conversación comprobada")
    }
    /// Una página que escribió el modelo: se abre en su ventana con el teclado, y pasa a ser un fondo.
    pub(super) fn check_live(&mut self) {
        let page = "<!doctype html><title>Hola &amp; chau</title><body><canvas></canvas><script>\
            setInterval(()=>chrome.webview.postMessage('foco '+document.hasFocus()),300)</script>";
        self.mind.chat.push(mind::Turn {
            ask: "Una página".into(),
            answer: format!("Acá va:\n\n```html\n{page}\n```"),
            ..Default::default()
        });
        self.stage.probe = true;
        self.stage.heard.clear();
        self.think(Do::See(0, 0));
        self.wait("Abrió la página", 30, |ui| ui.stage.looking());
        assert!(self.stage.open().contains(&"pagina"));
        self.wait("La página tiene el teclado", 10, |ui| {
            ui.stage.heard.iter().any(|t| t.contains("foco true"))
        });
        self.stage.stop_looking();
        self.stage.probe = false;
        self.think(Do::Wear(0, 0));
        self.wait("La página es un fondo", 40, |ui| {
            let trial = ui.stage.trial.as_ref().map(|t| &t.0);
            trial.unwrap_or(&ui.c.scenes.active) == "hola-chau"
        });
        let own = crate::stage::own_folder().join("hola-chau");
        assert!(own.join("vista.jpg").is_file());
        let off = crate::panel::Wall::Off;
        self.wall(off);
        self.stage.close("");
        self.think(Do::New)
    }
}
