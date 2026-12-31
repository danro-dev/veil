//! El asistente al costado con las ventanas de verdad: el icono de la barra lo abre y lo cierra,
//! fijado convive con lo demás, y lo que cambia del aspecto se deshace.
use super::{
    control::Own,
    hands::{asks, ends},
    *,
};
use crate::{catalog::Toggle, island::Tab, mind, modules::Module, net::mock, paths};
use serde_json::json;
use windows_sys::Win32::Foundation::RECT;

impl Ui {
    fn bar_press(&mut self, m: Module, right: bool) {
        let (at, _) = self.bar_place(self.top).unwrap();
        let t = self.targets.list.iter().find(|t| t.module == m).unwrap();
        let spot = (
            at.x + t.x + t.w / 2,
            at.y + self.metrics(self.scale).face() / 2,
        );
        if right {
            self.right(self.top, spot)
        } else {
            self.press(self.top, spot)
        }
        POINTER.set(Some((900, 500)))
    }
    fn on_side(&self) -> RECT {
        RECT {
            left: self.pos.x,
            top: self.pos.y,
            right: self.pos.x + self.card.w,
            bottom: self.pos.y + self.card.h,
        }
    }
    /// Entra entero y no toca ni la barra ni el dock.
    fn well_placed(&self) {
        let (r, w, dock) = (self.on_side(), self.work, self.dock_rest());
        let inside = r.left > w.left && r.right < w.right && r.bottom < w.bottom;
        let bar = self.bar_place(self.top).unwrap().0.y + self.metrics(self.scale).reserve();
        assert!(
            inside && r.top >= bar,
            "{:?} se sale",
            [r.left, r.top, r.right, r.bottom]
        );
        let apart = r.right <= dock.left
            || r.left >= dock.right
            || r.bottom <= dock.top
            || r.top >= dock.bottom;
        assert!(apart, "se pisa con el dock");
        assert!(
            r.bottom - r.top > (w.bottom - w.top) / 2,
            "no usa el alto de la pantalla"
        )
    }
    fn tweak(&mut self, change: impl FnOnce(&mut Config)) {
        let mut c = self.c.clone();
        change(&mut c);
        self.save(c)
    }
    pub fn check_side(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        // Otra vuelta en la misma carpeta empieza igual que la primera.
        self.tweak(|c| *c = Config::factory());
        POINTER.set(Some((900, 500)));
        self.apps.clear();
        self.dock_in.set(true, false);
        self.update_bars(crate::display(self.c.monitor));
        self.layout();
        self.render();
        visible(self.dock, true);
        self.topbar();
        let near = Own::new("vecina", [700, 200, 400, 300], true);
        let far = Own::new("otra", [900, 300, 400, 300], true);
        let (near, far) = (near.0 as isize, far.0 as isize);
        FRONT.set(Some(near));
        self.refresh();
        assert_eq!(self.active, near);
        self.check_icon(far);
        FRONT.set(Some(near));
        self.refresh();
        self.check_pinned(far);
        self.check_moves(far);
        self.check_style();
        FRONT.set(None);
        POINTER.set(None);
        println!("El asistente al costado, comprobado")
    }
    fn check_icon(&mut self, far: isize) {
        assert!(!self.mind.side.lit && self.c.mind.side == "left" && !self.c.mind.pin);
        self.bar_press(Module::Mind, false);
        assert!(self.mind_docked() && self.mind.side.lit && !self.pinned());
        self.well_placed();
        assert!(
            self.on_side().left < self.work.left + 40,
            "no quedó al costado"
        );
        self.play();
        self.keep_shot("costado-apagado");
        self.bar_press(Module::Mind, false);
        assert!(
            !self.opened() && !self.mind.side.lit,
            "el icono no lo cierra"
        );
        // Sin fijar se cierra al pasar a otra ventana, como los demás paneles.
        self.bar_press(Module::Mind, false);
        FRONT.set(Some(far));
        self.refresh();
        assert!(!self.opened());
        self.refresh();
        assert!(!self.opened(), "volvió sin que lo llamen");
        // El derecho lleva a sus ajustes, sin abrir el micrófono.
        self.bar_press(Module::Mind, true);
        assert!(self.on_page(Page::Settings) && self.panel.section == section::LINKS);
        self.dismiss(false);
        println!("El icono de la barra abre y cierra el asistente")
    }
    fn check_pinned(&mut self, far: isize) {
        let near = self.active;
        self.bar_press(Module::Mind, false);
        FRONT.set(Some(self.popup as isize));
        self.press_panel(&Action::Toggle(Toggle::MindPin));
        assert!(self.pinned() && Config::load().unwrap().mind.pin);
        self.refresh();
        assert!(self.taken() && self.active == near && !self.panel.talk.idle);
        // Otra ventana al frente: sigue ahí, y para lo demás es como si no estuviera.
        FRONT.set(Some(far));
        self.refresh();
        assert!(self.pinned() && !self.taken() && !self.over());
        assert_eq!((self.active, self.panel.talk.idle), (far, true));
        assert_eq!(self.origin.map(|o| o.hwnd), Some(far));
        self.keep_shot("costado-fijo");
        self.click_away();
        self.give_way(false);
        self.send(self.popup, WM_KEYDOWN, VK_ESCAPE as usize);
        assert!(self.pinned(), "se cerró solo");
        // Otra página ocupa su lugar; al cerrarla, vuelve al mismo sitio sin llevarse el teclado.
        let before = self.on_side();
        self.bar_press(Module::Clock, false);
        assert!(self.on_page(Page::Calendar) && self.mind.side.away);
        self.bar_press(Module::Clock, false);
        assert!(self.pinned() && self.panel.talk.idle);
        let after = self.on_side();
        assert_eq!((before.left, before.top), (after.left, after.top));
        self.open(Page::Launcher);
        assert!(self.in_view());
        self.close();
        assert!(self.pinned(), "no volvió después del lanzador");
        self.island_open(Some(Tab::Now), false);
        assert!(self.pinned(), "la isla lo cerró");
        self.island_close();
        // Un video a pantalla completa no se tapa.
        let b = self.bounds;
        let movie = Own::new(
            "video",
            [b.left, b.top, b.right - b.left, b.bottom - b.top],
            true,
        );
        self.apps = vec![movie.entry("video")];
        FRONT.set(Some(movie.0 as isize));
        self.mind_tick();
        assert!(
            !self.opened() && self.mind.side.away,
            "quedó sobre el video"
        );
        self.mind_tick();
        assert!(!self.opened());
        self.apps.clear();
        FRONT.set(Some(far));
        self.mind_tick();
        assert!(self.pinned(), "no volvió después del video");
        drop(movie);
        // La cruz lo cierra de verdad.
        self.press_panel(&Action::Close);
        for _ in 0..3 {
            self.refresh()
        }
        assert!(
            !self.opened() && !self.mind.side.away,
            "volvió después de cerrarlo"
        );
        println!("Fijado convive con lo demás")
    }
    fn check_moves(&mut self, far: isize) {
        self.bar_press(Module::Mind, false);
        assert!(self.pinned(), "el fijado no se recordó");
        // Sigue al dock y a la barra, abierto como está.
        for edge in ["left", "right", "bottom"] {
            self.tweak(|c| c.dock_edge = edge.into());
            self.refresh();
            assert!(self.pinned());
            self.well_placed()
        }
        self.tweak(|c| c.size = 72);
        self.refresh();
        self.well_placed();
        self.tweak(|c| {
            (c.size, c.bar_height) = (39, 40);
            c.mind.side = "right".into()
        });
        self.refresh();
        self.well_placed();
        assert!(self.on_side().right > self.work.right - 40);
        self.keep_shot("costado-derecha");
        // En el medio no se puede fijar: taparía lo que se está haciendo.
        self.tweak(|c| {
            c.bar_height = 22;
            c.mind.side = "center".into()
        });
        assert!(!self.pinned() && !self.mind_docked() && self.on_page(Page::Mind));
        let middle = (self.work.left + self.work.right) / 2;
        assert!((self.on_side().left + self.card.w / 2 - middle).abs() < 4);
        FRONT.set(Some(self.popup as isize));
        self.refresh();
        FRONT.set(Some(far));
        self.refresh();
        self.refresh();
        assert!(!self.opened());
        self.tweak(|c| c.mind.side = "left".into());
        println!("Izquierda, derecha y en el medio")
    }
    fn check_style(&mut self) {
        let many = json!({"accent": "#ff7a00", "icon_style": "glass", "dock_icon_size": 60,
            "bar_shape": "float", "island_color": "glass", "animations": false});
        let (url, seen) = mock::serve(vec![
            asks("set_appearance", many),
            ends("Listo."),
            asks("set_appearance", json!({"dock_icon_size": 900})),
            ends("No va tan grande."),
            asks(
                "set_appearance",
                json!({"material": "liquid", "text_size": 110}),
            ),
            ends("Ya está."),
            asks("undo_last", json!({})),
            ends("Volvió."),
        ]);
        self.tweak(|c| {
            c.mind.on = true;
            c.mind.provider = "compatible".into();
            c.mind.address = url;
            c.mind.compatible = "modelo-de-prueba".into()
        });
        self.bar_press(Module::Mind, false);
        let before = self.c.clone();
        let told = self.said_to(&seen, &[], 2);
        assert!(told.contains("Now 39") && !told.contains("replace_taskbar"));
        let c = &self.c;
        assert!((c.size, c.motion) == (60, false) && c.seed == "#ff7a00");
        assert!(c.icon_style == "glass" && c.bar_shape == "float" && c.island.color == "glass");
        assert_eq!(Config::load().as_ref(), Ok(c));
        assert!(self.mind_docked(), "cambiar el aspecto lo cerró");
        self.refresh();
        self.well_placed();
        self.keep_shot("costado-estilo");
        self.undone();
        assert!(self.c == before, "no volvió como estaba");
        // Fuera de rango no cambia nada, y el modelo se entera de por qué.
        let told = self.said_to(&seen, &[], 2);
        assert!(told.contains("goes from 18 to 72") && self.c == before);
        self.said_to(&seen, &[], 2);
        assert!(self.c.material == "liquid" && self.c.text_scale > 1.05);
        self.said_to(&seen, &[], 2);
        assert!(self.c == before, "«deshacé eso» no volvió");
        let last = self.mind.chat.last().unwrap();
        assert!(last.did.len() == 1 && last.undo.is_empty());
        self.think(mind::Do::New);
        self.close();
        println!("El aspecto cambia y se deshace")
    }
}
