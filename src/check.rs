//! Local interactive smoke check. Dispatch only to VEIL; no simulated system input.
mod agenda;
mod chat;
mod control;
mod desk;
mod hands;
mod island;
mod last;
mod links;
mod long;
mod mono;
mod pet;
mod web;
pub use mono::refuses;
mod side;
mod update;
mod voice;
mod walls;
mod window;
use crate::{
    active, display, dock::Hit, menus, modules, modules::Module, overview::Target, panel::section,
    theme::Config, visible, Action, Knob, Page, Pick, Ui, View, WindowId,
};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::{
        Dwm::DwmFlush,
        Gdi::{GetDC, GetPixel, ReleaseDC, CLR_INVALID},
    },
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

thread_local! {
    static POINTER: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static FRONT: Cell<Option<isize>> = const { Cell::new(None) };
    static HELD: Cell<Option<Option<&'static str>>> = const { Cell::new(None) };
}
/// La tecla que la prueba finge tener apretada, o que no hay ninguna.
pub fn held() -> Option<Option<&'static str>> {
    HELD.get()
}
/// La ventana que la prueba finge tener al frente.
pub fn front() -> Option<isize> {
    FRONT.get()
}
/// Puntero ficticio: la prueba recorre los controles sin mover el ratón de nadie.
pub fn pointer() -> Option<POINT> {
    POINTER.get().map(|(x, y)| POINT { x, y })
}
/// El cristal solo se muestra si el hilo atiende mensajes. Los de VEIL los envía la prueba.
fn pump() {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
    }
}
/// Llevar solo una parte del lienzo deja en la ventana lo mismo que llevarlo todo. Se mira en una
/// ventana propia y opaca: nada de lo que hay debajo entra en la lectura.
fn parts_reach_the_window() {
    let (hwnd, b) = (crate::overlay("VEIL · Partes"), crate::Canvas::new(400, 90));
    let at = [60, 200];
    b.rect(0, 0, 400, 90, 0, 0xff30_60a0);
    b.present(hwnd, at[0], at[1], 255);
    crate::visible(hwnd, true);
    let seen = || {
        for _ in 0..6 {
            pump();
            unsafe {
                DwmFlush();
            }
        }
        [30, 200, 320].map(|x| unsafe {
            let dc = GetDC(std::ptr::null_mut());
            let color = GetPixel(dc, at[0] + x, at[1] + 30);
            ReleaseDC(std::ptr::null_mut(), dc);
            color
        })
    };
    let (base, left, right) = (0xa0_6030, 0x30_80e0, 0x60_d020);
    if seen() == [CLR_INVALID; 3] {
        // Un escritorio que no está a la vista no se dibuja: no hay píxeles que leer.
        println!("Píxeles: sin mirar, el escritorio de la prueba no se muestra");
        unsafe {
            DestroyWindow(hwnd);
        }
        return;
    }
    assert_eq!(seen(), [base; 3]);
    b.rect(20, 10, 60, 50, 8, 0xffe0_8030);
    b.rect(300, 10, 60, 50, 8, 0xff20_d060);
    b.present_part(hwnd, at, [10, 0, 80, 90], 255);
    assert_eq!(seen(), [left, base, base]);
    b.present_part(hwnd, at, [290, 0, 80, 90], 255);
    assert_eq!(seen(), [left, base, right]);
    unsafe {
        DestroyWindow(hwnd);
    }
}
fn middle([x, y, w, h]: [i32; 4]) -> (i32, i32) {
    (x + w / 2, y + h / 2)
}
impl Ui {
    /// Deja todo cerrado, también la ventana de Personalización.
    fn shut(&mut self) {
        if self.window_up() {
            self.shut_window()
        }
        self.dismiss(false)
    }
    fn send(&mut self, hwnd: HWND, message: u32, key: usize) -> bool {
        self.handle(&MSG {
            hwnd,
            message,
            wParam: key,
            ..Default::default()
        })
    }
    fn press(&mut self, hwnd: HWND, at: (i32, i32)) {
        POINTER.set(Some(at));
        self.send(hwnd, WM_MOUSEMOVE, 0);
        self.send(hwnd, WM_LBUTTONDOWN, 1);
        self.send(hwnd, WM_LBUTTONUP, 0);
    }
    fn right(&mut self, hwnd: HWND, at: (i32, i32)) {
        POINTER.set(Some(at));
        self.send(hwnd, WM_MOUSEMOVE, 0);
        self.send(hwnd, WM_RBUTTONDOWN, 2);
        self.send(hwnd, WM_RBUTTONUP, 0);
    }
    fn menu_row(&mut self, name: &str) -> [i32; 4] {
        let rows = self.menu.places();
        let row = rows.iter().find(|r| r.0 == name);
        row.unwrap_or_else(|| panic!("falta «{name}» en {rows:?}"))
            .1
    }
    /// Pulsa el control del panel que hace `action`.
    fn press_panel(&mut self, action: &Action) {
        // No entra todo: hay que bajar hasta el botón, como con la rueda.
        if self.panel.page == Page::Settings {
            let hit = self.panel.hits.iter().find(|h| h.1 == *action);
            let below = hit.map_or(0, |h| h.0[1] + h.0[3] - self.panel.height);
            if below > 0 {
                self.panel.scroll_by(below);
                self.panel()
            }
        }
        let i = self.panel.hits.iter().position(|h| h.1 == *action);
        let i = i.unwrap_or_else(|| panic!("falta {action:?} en {:?}", self.panel.hits));
        let k = self.panel_scale;
        let (x, y) = middle(self.panel.hits[i].0);
        let at = |v: i32, from: i32| from + (v as f32 * k) as i32;
        self.press(self.popup, (at(x, self.pos.x), at(y, self.pos.y)));
    }
    fn undo_to(&mut self, before: &Config) {
        self.action(Action::Undo);
        assert!(self.c == *before, "deshacer no volvió al estado anterior");
        assert!(Config::load().as_ref() == Ok(before));
    }
    /// Menús, barra, Personalización y edición, con las ventanas de verdad y sin tocar el ratón.
    /// Guarda en `config.toml`: solo en la copia aislada.
    pub fn check_controls(&mut self) {
        assert!(crate::paths::isolated(), "hace falta --aislado");
        let start = std::time::Instant::now();
        let factory = self.c.clone();
        self.dock_in.set(true, false);
        self.render();
        self.topbar();
        visible(self.dock, true);
        let bars = [self.top, self.fold];
        crate::show_bar(&self.metrics(self.scale), bars, true);
        self.check_menus();
        self.check_bar();
        // Antes que los clics: esa prueba termina sin dejar salir nada de VEIL.
        self.check_quick_ones();
        self.check_clicks();
        self.check_settings();
        self.check_zone();
        self.check_editor();
        self.check_edges();
        self.check_shadow();
        self.check_themes();
        self.check_language();
        assert!(self.c == factory);
        POINTER.set(None);
        crate::show_bar(&self.metrics(self.scale), bars, false);
        visible(self.dock, false);
        println!("Controles: {} ms", start.elapsed().as_millis());
    }
    /// El idioma cambia con el programa andando, desde su propio control, y queda guardado.
    fn check_language(&mut self) {
        let before = self.c.clone();
        let logo = self.l.slot(&self.m, Hit::Logo).unwrap();
        for (id, quit) in [("en", "Quit VEIL"), ("es", "Salir de VEIL")] {
            self.open(Page::Settings);
            self.action(Action::Section(crate::panel::section::HOME));
            self.press_panel(&Action::Set("language", id));
            assert_eq!(self.c.language, id);
            assert_eq!(Config::load().unwrap().language, id);
            assert_eq!(crate::lang::spanish(), id == "es");
            self.shut();
            let (o, [x, y, w, h]) = (self.dock_origin, logo);
            self.right(self.dock, middle([o.x + x, o.y + y, w, h]));
            self.menu_row(quit);
            self.menu.hide(false);
        }
        assert!(self.c == before);
        println!("Idioma: a inglés y de vuelta, sin reiniciar");
    }
    fn check_menus(&mut self) {
        let before = self.c.clone();
        let rest = self.dock_rest();
        let level = (rest.top + rest.bottom) / 2;
        let o = self.dock_origin;
        for hit in [Hit::Logo, Hit::App(0), Hit::Clock] {
            let Some([x, y, w, h]) = self.l.slot(&self.m, hit) else {
                continue;
            };
            self.right(self.dock, middle([o.x + x, o.y + y, w, h]));
            assert!(self.menu.opened());
            let rows = self.menu.places();
            // Queda por encima del dock y dentro de la pantalla.
            for (name, [x, y, w, h]) in &rows {
                assert!(*y >= self.work.top && y + h <= rest.top, "{name}");
                assert!(*x >= self.work.left && x + w <= self.work.right, "{name}");
            }
            println!("Menú del dock: {} filas", rows.len());
            let menu = self.menu.hwnd;
            self.send(menu, WM_KEYDOWN, VK_DOWN as usize);
            self.send(menu, WM_KEYDOWN, VK_ESCAPE as usize);
            assert!(!self.menu.opened());
        }
        // Los extremos no son ningún control: abren el menú del fondo.
        self.right(self.dock, (rest.left + 2, level));
        let [x, y, w, h] = self.menu_row("Tamaño de iconos");
        let menu = self.menu.hwnd;
        let k = self.scale;
        let track = |v: f32| x + w + ((v * 104. - 158.) * k) as i32;
        POINTER.set(Some((track(0.2), y + h / 2)));
        self.send(menu, WM_LBUTTONDOWN, 1);
        POINTER.set(Some((track(0.9), y + h / 2)));
        self.send(menu, WM_MOUSEMOVE, 1);
        assert!(self.c == before, "arrastrar no guarda hasta soltar");
        self.send(menu, WM_LBUTTONUP, 0);
        assert!(self.c.size > before.size);
        println!("Deslizador del menú: {} → {}", before.size, self.c.size);
        self.menu.hide(false);
        self.undo_to(&before);
    }
    /// Con cada borde: el dock se apoya en él, el menú y el calendario se abren hacia adentro.
    fn check_edges(&mut self) {
        let before = self.c.clone();
        for edge in ["left", "right", "top", "bottom"] {
            let mut c = before.clone();
            (c.dock_edge, c.bar, c.clock) = (edge.into(), false, true);
            self.apply(c);
            pump();
            let rest = self.dock_rest();
            let (own, work) = (
                self.l.edge.flat_rect(rest),
                self.l.edge.flat_rect(self.work),
            );
            let margin = (self.c.margin as f32 * self.scale) as i32;
            assert_eq!(own.bottom, work.bottom - margin, "{edge}");
            assert!(own.left >= work.left && own.right <= work.right, "{edge}");
            let o = self.dock_origin;
            let apart = |[x, y, w, h]: [i32; 4]| {
                x >= rest.right || x + w <= rest.left || y >= rest.bottom || y + h <= rest.top
            };
            for hit in [Hit::Logo, Hit::App(0), Hit::Clock] {
                let [x, y, w, h] = self.l.slot(&self.m, hit).unwrap();
                self.right(self.dock, middle([o.x + x, o.y + y, w, h]));
                for (name, area) in self.menu.places() {
                    let [x, y, w, h] = area;
                    assert!(apart(area), "{edge} {hit:?}: {name} sobre el dock");
                    assert!(
                        x >= self.work.left && x + w <= self.work.right,
                        "{edge} {name}"
                    );
                    assert!(
                        y >= self.work.top && y + h <= self.work.bottom,
                        "{edge} {name}"
                    );
                }
                self.menu.hide(false);
            }
            let [x, y, w, h] = self.l.slot(&self.m, Hit::Clock).unwrap();
            self.press(self.dock, middle([o.x + x, o.y + y, w, h]));
            assert!(self.panel.page == Page::Calendar && self.opened(), "{edge}");
            let area = [self.pos.x, self.pos.y, self.card.w, self.card.h];
            assert!(apart(area), "{edge}: el calendario tapa el dock");
            self.play();
            self.shut();
            // Sale por su borde y vuelve al mismo lugar.
            for shown in [false, true] {
                self.dock_in.set(shown, true);
                self.animate();
                self.play();
            }
            assert_eq!((self.dock_in.offset(100), self.dock_in.alpha()), (0, 255));
            println!("Dock en «{edge}»: menús, calendario y recorrido correctos");
        }
        self.apply(before);
    }
    /// Con la sombra al máximo, los clics al lado del dock son de la ventana de abajo y el centro
    /// se ve igual que sin ella.
    fn check_shadow(&mut self) {
        let before = self.c.clone();
        let mut seen = vec![];
        for shadow in [0., 1.] {
            let mut c = before.clone();
            c.shadow = shadow;
            self.apply(c);
            for _ in 0..6 {
                pump();
                unsafe {
                    DwmFlush();
                }
            }
            let r = self.dock_rest();
            let level = (r.top + r.bottom) / 2;
            for (x, y) in [
                ((r.left + r.right) / 2, r.top - 6),
                (r.left - 6, level),
                (r.right + 6, level),
            ] {
                let (mut pid, mut name) = (0, [0u16; 64]);
                unsafe {
                    let under = WindowFromPoint(POINT { x, y });
                    GetWindowThreadProcessId(under, &mut pid);
                    GetClassNameW(under, name.as_mut_ptr(), name.len() as i32);
                }
                let name = String::from_utf16_lossy(&name);
                let name = name.trim_end_matches('\0');
                // El idioma del teclado: Windows lo pone en el programa si el escritorio no tiene barra.
                let own = pid == std::process::id() && name != "UAC_InputIndicatorOverlayWnd";
                assert!(
                    !own,
                    "con sombra {shadow}, «{name}» recibe los clics de {x}, {y}"
                );
            }
            // El relleno entre el logo y los iconos: solo cristal.
            let [x, _, w, _] = self.l.slot(&self.m, Hit::Logo).unwrap();
            let x = self.dock_origin.x + x + w + 3;
            seen.push(unsafe {
                let dc = GetDC(std::ptr::null_mut());
                let color = GetPixel(dc, x, level);
                ReleaseDC(std::ptr::null_mut(), dc);
                color
            });
        }
        let far = (0..3).map(|i| {
            let part = |c: u32| ((c >> (i * 8)) & 255) as i32;
            (part(seen[0]) - part(seen[1])).abs()
        });
        assert!(
            far.max() <= Some(2),
            "la sombra ensucia el cristal: {seen:x?}"
        );
        self.apply(before);
        parts_reach_the_window();
        println!("Sombra: deja pasar los clics, no cambia el centro del dock y se lleva por partes")
    }
    /// Temas, perfiles, medidas rápidas y proporción, con deshacer.
    fn check_themes(&mut self) {
        let before = self.c.clone();
        self.panel.section = section::LOOK;
        self.open(Page::Settings);
        self.play();
        self.press_panel(&Action::Theme("brasa".into()));
        assert!(self.c.theme == "brasa" && self.c.radius != before.radius);
        self.play();
        self.undo_to(&before);
        // Mirar un tema no guarda nada, y salir de la tarjeta lo devuelve.
        self.panel();
        self.action(Action::Theme("papel".into()));
        self.play();
        self.undo_to(&before);
        self.press_panel(&Action::Section(section::DOCK));
        self.press_panel(&Action::Preset(52));
        assert!(self.c.size == 52 && self.c.gap > before.gap);
        self.undo_to(&before);
        self.press_panel(&Action::Section(section::HOME));
        self.press_panel(&Action::Profile("concentracion".into()));
        assert!(self.c.profile == "concentracion" && self.c.pinned == before.pinned);
        self.play();
        self.undo_to(&before);
        self.shut();
        println!("Temas, medidas rápidas y perfiles: aplicar y deshacer correctos");
    }
    fn check_bar(&mut self) {
        let before = self.c.clone();
        let (at, _) = self.bar_place(self.top).unwrap();
        let y = at.y + self.metrics(self.scale).face() / 2;
        let spot = |ui: &Ui, m: modules::Module| {
            let t = ui.targets.list.iter().find(|t| t.module == m).unwrap();
            (at.x + t.x + t.w / 2, y)
        };
        self.press(self.top, spot(self, modules::Module::Settings));
        self.play();
        let rect = |ui: &Ui| (ui.pos.x, ui.pos.y, ui.card.w, ui.card.h);
        let centered = rect(self);
        assert!(self.on_page(Page::Settings) && self.framed);
        assert_eq!(
            self.window_spot().0,
            self.screen.0,
            "se abrió en otra pantalla"
        );
        self.press_panel(&Action::Page(Page::Backgrounds));
        assert!(self.on_page(Page::Backgrounds));
        assert_eq!(
            rect(self),
            centered,
            "Fondos se movió al anclaje de la barra"
        );
        self.press_panel(&Action::Page(Page::Settings));
        assert_eq!(rect(self), centered);
        self.shut();
        self.play();
        println!("Personalización y Fondos: {centered:?}");
        if let Some(t) = self
            .targets
            .list
            .iter()
            .find(|t| t.module == modules::Module::Usb)
        {
            assert_eq!(t.left, Action::Page(Page::Eject));
            assert_eq!(t.right, Action::Launch("ms-settings:usb".into()));
        }
        if self
            .targets
            .list
            .iter()
            .any(|t| t.module == modules::Module::Processes)
        {
            let target = self
                .targets
                .list
                .iter()
                .find(|t| t.module == modules::Module::Processes)
                .unwrap();
            assert_eq!(target.left, Action::TrayIcons);
            self.right(self.top, spot(self, modules::Module::Processes));
            assert!(self.on_page(Page::Processes));
            self.until("Procesos de la sesión", 10, |ui| {
                !ui.panel.processes.is_empty()
            });
            self.press_panel(&Action::Page(Page::Processes));
            self.until("Actualizar procesos", 10, |ui| {
                !ui.panel.processes.is_empty()
            });
            self.shut();
            self.play();
            assert!(self.panel.processes.is_empty());
        }
        POINTER.set(Some(spot(self, modules::Module::Search)));
        self.send(self.top, WM_MOUSEMOVE, 0);
        std::thread::sleep(std::time::Duration::from_millis(330));
        self.send(self.dock, WM_TIMER, 7);
        assert_ne!(unsafe { IsWindowVisible(self.hint) }, 0, "falta la ayuda");
        self.play();
        let clock = spot(self, modules::Module::Clock);
        self.right(self.top, clock);
        assert_eq!(unsafe { IsWindowVisible(self.hint) }, 0);
        let row = self.menu_row("Segundos");
        assert!(row[1] >= at.y + self.metrics(self.scale).face());
        self.press(self.menu.hwnd, middle(row));
        assert!(self.c.seconds != before.seconds);
        self.undo_to(&before);
        self.menu.hide(false);
        // Entre módulos no hay control: menú de la barra, y su submenú con el teclado.
        let last = self.targets.list.iter().filter(|t| t.x < self.bar.w / 3);
        let free = last.map(|t| t.x + t.w).max().unwrap_or(0) + 40;
        self.right(self.top, (at.x + free, y));
        let (menu, row) = (self.menu.hwnd, self.menu_row("Módulos"));
        POINTER.set(Some(middle(row)));
        self.send(menu, WM_MOUSEMOVE, 0);
        self.send(menu, WM_KEYDOWN, VK_RIGHT as usize);
        let rows = self.menu.places();
        assert!(rows.iter().any(|r| r.0 == "Reloj"), "{rows:?}");
        println!("Menú de la barra: {} módulos en el submenú", rows.len());
        self.send(menu, WM_KEYDOWN, VK_ESCAPE as usize);
        self.menu.hide(false);
        assert!(self.c == before);
    }
    /// El mismo botón cierra lo que abrió, un clic en un lugar vacío también, y con una tecla
    /// apretada los atajos de Windows esperan sin abrir ningún cartel.
    fn check_clicks(&mut self) {
        let before = self.c.clone();
        let (at, _) = self.bar_place(self.top).unwrap();
        let y = at.y + self.metrics(self.scale).face() / 2;
        let t = self.targets.list.iter();
        let clock = t.clone().find(|t| t.module == modules::Module::Clock);
        let clock = clock.map(|t| (at.x + t.x + t.w / 2, y)).unwrap();
        let free = t.filter(|t| t.x < self.bar.w / 3).map(|t| t.x + t.w).max();
        let free = (at.x + free.unwrap_or(0) + 40, y);
        for _ in 0..3 {
            self.press(self.top, clock);
            self.play();
            assert!(self.opened() && self.panel.page == Page::Calendar);
            self.press(self.top, clock);
            self.play();
            assert!(!self.opened(), "el reloj no cierra su calendario");
        }
        self.action(Action::Page(Page::Controls));
        self.play();
        assert!(self.opened());
        self.press(self.top, free);
        self.play();
        assert!(
            !self.opened(),
            "un clic en la barra vacía no cierra el panel"
        );
        // El logo y Buscar abren el lanzador y el buscador, y el segundo clic los cierra.
        let (x, y) = middle(self.l.slot(&self.m, Hit::Logo).unwrap());
        let logo = (self.dock_origin.x + x, self.dock_origin.y + y);
        let find = self.targets.list.iter();
        let find = find.clone().find(|t| t.module == modules::Module::Search);
        let find = find.map(|t| (at.x + t.x + t.w / 2, at.y + 12)).unwrap();
        for (hwnd, at) in [(self.dock, logo), (self.top, find)] {
            for _ in 0..3 {
                self.press(hwnd, at);
                self.play();
                assert!(self.opened(), "{at:?} no abre nada");
                self.press(hwnd, at);
                self.play();
                assert!(!self.opened(), "{at:?} no cierra lo que abrió")
            }
        }
        HELD.set(Some(Some("Alt")));
        self.action(Action::System(crate::system::Command::Tasks));
        assert!(self.waiting.is_some());
        self.send(self.dock, WM_TIMER, crate::system::HELD);
        assert!(self.waiting.is_some(), "tiene que esperar a que se suelte");
        crate::paths::calm();
        HELD.set(Some(None));
        self.send(self.dock, WM_TIMER, crate::system::HELD);
        assert!(self.waiting.is_none());
        HELD.set(None);
        assert!(self.c == before);
        println!("Clics: abrir y cerrar con el mismo botón, afuera, y espera de la tecla");
    }
    /// El volumen abre Controles sin silenciar, la batería su menú, y expulsar es una lista con
    /// botones. Los dispositivos son inventados: no se saca nada de verdad.
    fn check_quick_ones(&mut self) {
        let before = self.c.clone();
        let mut c = before.clone();
        c.bar_right = ["usb", "sonido", "bateria", "reloj"]
            .map(String::from)
            .into();
        self.apply(c);
        pump();
        let (at, _) = self.bar_place(self.top).unwrap();
        let y = at.y + self.metrics(self.scale).face() / 2;
        let spot = |ui: &Ui, m: modules::Module| {
            let t = ui.targets.list.iter().find(|t| t.module == m);
            t.map(|t| (at.x + t.x + t.w / 2, y))
        };
        let sound = spot(self, modules::Module::Sound).expect("falta el volumen");
        for _ in 0..2 {
            self.press(self.top, sound);
            self.play();
            assert!(self.on_page(Page::Controls), "el volumen abre Controles");
            self.press(self.top, sound);
            self.play();
            assert!(!self.opened(), "y los cierra");
        }
        // Un equipo de escritorio no la tiene.
        if let Some(battery) = spot(self, modules::Module::Battery) {
            for _ in 0..2 {
                self.press(self.top, battery);
                assert!(
                    self.menu.opened() && !self.opened(),
                    "la batería abre su menú"
                );
                self.menu_row(tr!("Mantener despierto"));
                self.press(self.top, battery);
                assert!(!self.menu.opened(), "y lo cierra");
            }
            self.press(self.top, battery);
            self.press(self.top, sound);
            assert!(!self.menu.opened() && self.on_page(Page::Controls));
            self.press(self.top, battery);
            assert!(self.menu.opened(), "cerrar otra cosa no le saca el clic");
            self.menu.hide(false);
            self.shut();
            self.play();
        }
        let usb = spot(self, modules::Module::Usb).expect("falta expulsar");
        self.press(self.top, usb);
        self.play();
        assert!(self.on_page(Page::Eject));
        let all = crate::drives::sample().drives;
        assert_eq!(
            self.panel.drives.drives, all,
            "la lista está desde que se abre"
        );
        // El segundo está en uso: dice quién, y al reintentar sale.
        self.press_panel(&Action::Eject(all[1].id.clone()));
        assert!(self.panel.drives.busy.is_some());
        self.until("En uso", 5, |ui| ui.panel.drives.held.is_some());
        assert_eq!(self.panel.drives.held.as_ref().unwrap().by, ["Word"]);
        for (i, d) in [&all[1], &all[0]].into_iter().enumerate() {
            self.press_panel(&Action::Eject(d.id.clone()));
            self.until("Afuera", 5, |ui| ui.panel.drives.out.len() > i);
            assert!(!self.panel.drives.drives.iter().any(|o| o.id == d.id));
        }
        assert_eq!(self.panel.drives.out[1].title, all[0].title());
        // Cerrar la página mientras saca uno no lo corta: avisa al terminar.
        self.press_panel(&Action::Eject(all[2].id.clone()));
        self.press(self.top, usb);
        self.play();
        assert!(!self.opened() && self.panel.drives.busy.is_some());
        self.until("Aviso", 5, |ui| ui.panel.drives == Default::default());
        self.apply(before.clone());
        assert!(self.c == before);
        println!("Volumen, batería y expulsar: cada clic abre lo suyo")
    }
    /// Del menú del reloj a la hora de Lima, escribiendo el país y eligiendo con Enter.
    fn check_zone(&mut self) {
        let before = self.c.clone();
        self.shut();
        let rows = menus::clock(&self.c);
        let row = rows.into_iter().find(|r| r.id == "reloj.zona").unwrap();
        self.run_menu(row.command, None, display(0).id);
        assert!(self.on_page(Page::Settings) && self.panel.view == View::Pick(Pick::Zone));
        let all = self.panel.hits.len();
        self.type_here("perú");
        assert!(self.panel.hits.len() < all, "no filtró");
        self.key_here(VK_RETURN);
        assert_eq!(self.c.second_zone, "SA Pacific Standard Time|Lima");
        let lists = modules::lists(&self.c, "");
        assert!(lists.iter().flatten().any(|id| id == Module::Zone.id()));
        assert_eq!(crate::zones::label(&self.c.second_zone), "Lima");
        // Y «Ninguna» la saca de la barra.
        self.action(Action::Pick(Pick::Zone));
        self.type_here("ninguna");
        self.key_here(VK_RETURN);
        assert!(self.c.second_zone.is_empty());
        let lists = modules::lists(&self.c, "");
        assert!(!lists.iter().flatten().any(|id| id == Module::Zone.id()));
        self.shut();
        self.save(before);
        println!("Segunda zona: buscada por país desde el menú del reloj")
    }
    fn check_settings(&mut self) {
        let before = self.c.clone();
        self.panel.section = section::DOCK;
        self.open(Page::Settings);
        self.play();
        for n in (0..section::NAMES.len()).rev() {
            self.press_panel(&Action::Section(n));
            assert_eq!(self.panel.section, n);
            assert!(self.panel.hits.len() > section::NAMES.len());
        }
        self.press_panel(&Action::Section(section::DOCK));
        self.press_panel(&Action::Preset(28));
        assert!(self.c.size == 28);
        self.press_panel(&Action::Undo);
        assert!(self.c == before);
        self.press_panel(&Action::Redo);
        assert!(self.c.size == 28);
        self.undo_to(&before);
        self.press_panel(&Action::Find);
        for ch in "ampliación".chars() {
            self.send(self.popup, WM_CHAR, ch as usize);
        }
        self.send(self.popup, WM_KEYDOWN, VK_RETURN as usize);
        assert_eq!(self.panel.section, section::DOCK);
        assert!(self.panel.find.is_empty());
        self.shut();
        println!("Personalización: secciones, deshacer, rehacer y buscador correctos");
    }
    fn check_editor(&mut self) {
        let before = self.c.clone();
        let own = |ui: &Ui| modules::lists(&ui.c, &ui.screen.1);
        let id = "reloj".to_owned();
        assert!(own(self)[1].contains(&id));
        let (at, _) = self.bar_place(self.top).unwrap();
        let y = at.y + self.metrics(self.scale).face() / 2;
        for save in [false, true] {
            self.edit_bar(self.screen.0);
            self.play();
            let e = self.editor.as_ref().unwrap();
            let (window, spans) = (e.hwnd, e.spans());
            let chip = spans.iter().find(|s| s.0 == id).unwrap();
            let from = (at.x + chip.1 + chip.2 / 2, y);
            POINTER.set(Some(from));
            self.send(self.top, WM_LBUTTONDOWN, 1);
            for step in 1..=6 {
                let to = at.x + self.bar.w - 4;
                POINTER.set(Some((from.0 + (to - from.0) * step / 6, y)));
                self.send(self.top, WM_MOUSEMOVE, 1);
                self.play();
            }
            self.send(self.top, WM_LBUTTONUP, 0);
            self.play();
            let key = if save { VK_RETURN } else { VK_ESCAPE };
            self.send(window, WM_KEYDOWN, key as usize);
            assert!(self.editor.is_none());
            assert_eq!(own(self)[2].last() == Some(&id), save);
        }
        assert!(!own(self)[1].contains(&id));
        self.undo_to(&before);
        println!("Editar barra: arrastrar, guardar, cancelar y deshacer correctos");
    }
    /// Avanza la animación como lo haría el temporizador y devuelve sus cuadros.
    fn play(&mut self) -> usize {
        let mut frames = 0;
        while self.animating {
            std::thread::sleep(std::time::Duration::from_millis(10));
            pump();
            self.frame();
            frames += 1;
            assert!(frames < 200, "la animación no termina");
        }
        frames
    }
    fn check_motion(&mut self) {
        self.play();
        let start = std::time::Instant::now();
        self.open(Page::Controls);
        let first = self.panel_in.alpha();
        let frames = self.play();
        println!(
            "Panel: opacidad inicial {first}, {frames} cuadros en {} ms",
            start.elapsed().as_millis()
        );
        assert_eq!(self.panel_in.alpha(), 255);
        // Cambiar de pestaña no repite la entrada.
        self.action(Action::Page(Page::System));
        assert_eq!(self.panel_in.alpha(), 255);
        self.dock_in.set(true, true);
        self.animate();
        self.play();
        assert_eq!((self.dock_in.offset(100), self.dock_in.alpha()), (0, 255));
        self.dock_in.set(false, true);
        self.animate();
        let frames = self.play();
        println!("Dock: se oculta en {frames} cuadros");
        assert!(self.dock_in.gone());
        self.shut();
    }
    /// Arrastra la distancia al borde y cancela: no debe quedar nada cambiado.
    fn check_slider(&mut self) {
        self.panel.section = section::DOCK;
        self.open(Page::Settings);
        let (saved, origin) = (self.c.clone(), self.dock_origin.y);
        self.sliding = Some((crate::panel::Slider::Size(Knob::Margin), saved.clone()));
        for edge in [self.pos.x, self.pos.x + self.card.w] {
            self.slide(POINT {
                x: edge,
                y: self.pos.y,
            });
            println!(
                "Distancia al borde {}: el dock empieza en y={}",
                self.c.margin, self.dock_origin.y
            );
        }
        assert!(self.dock_origin.y < origin);
        self.end_slide(false);
        assert!(self.c == saved && self.dock_origin.y == origin);
        self.shut();
    }
    /// Mensaje de ratón sobre la vista, en unidades lógicas.
    fn at_view(&mut self, message: u32, key: usize, target: &Target) {
        let [x, y, w, h] = self.view.place(target).unwrap();
        let (x, y) = middle([x, y, w, h]);
        POINTER.set(Some((x, y)));
        let o = self.view.origin;
        let point = ((y - o.y) << 16) | ((x - o.x) & 0xffff);
        self.handle(&MSG {
            hwnd: self.view.hwnd,
            message,
            wParam: key,
            lParam: point as isize,
            ..Default::default()
        });
    }
    /// Lanzador de punta a punta. No abre ninguna aplicación ni toca el portapapeles.
    fn check_launcher(&mut self) {
        let before = self.c.clone();
        let hw = self.view.hwnd;
        let apps: Vec<_> = (0..220)
            .map(|i| crate::apps::App {
                name: format!("{} prueba {i}", (b'A' + (i * 26 / 220) as u8) as char),
                path: format!("veil:{i}"),
                key: format!("veil:{i}"),
                folder: String::new(),
            })
            .collect();
        self.view.search.set_apps(&apps);
        self.sources.apps.list = apps;
        // La lista de prueba no se reemplaza por la del equipo.
        self.sources.apps.fresh();
        self.click(Hit::Logo, false);
        assert!(self.showing(Page::Launcher) && self.view.search.tiles());
        self.play();
        let tile = |ui: &Ui, i: usize| Target::Tile(i, ui.view.board.tiles[i].kind.clone());
        let all = self.view.board.tiles.len();
        let base = all - 220;
        for key in [VK_DOWN, VK_RIGHT, VK_UP, VK_LEFT] {
            self.send(hw, WM_KEYDOWN, key as usize);
        }
        self.send(hw, WM_KEYDOWN, VK_END as usize);
        self.play();
        assert_eq!(self.view.board.selected, Some(all - 1));
        assert!(self.view.place(&tile(self, all - 1)).is_some());
        self.send(hw, WM_KEYDOWN, VK_HOME as usize);
        self.play();
        assert_eq!(self.view.board.selected, Some(0));
        self.send(hw, WM_SYSKEYDOWN, b'M' as usize);
        self.play();
        let chosen = self.view.board.current().unwrap().name.clone();
        assert!(chosen.starts_with('M'), "{chosen}");
        // Buscar y borrar vuelve a la misma ficha.
        for c in "prueba 7".chars() {
            self.send(hw, WM_CHAR, c as usize);
        }
        assert!(!self.view.search.tiles() && !self.view.search.rows.is_empty());
        for _ in 0..8 {
            self.send(hw, WM_CHAR, 8);
        }
        assert_eq!(self.view.board.current().unwrap().name, chosen);
        // Menú de la ficha sin perder la vista.
        self.send(hw, WM_KEYDOWN, VK_APPS as usize);
        assert!(self.menu.opened() && self.in_view());
        let menu = self.menu.hwnd;
        self.send(menu, WM_KEYDOWN, VK_ESCAPE as usize);
        assert!(!self.menu.opened() && self.in_view());
        // Arrastrar una sobre otra hace una carpeta y pide el nombre.
        let i = self.view.board.selected.unwrap();
        let (from, onto) = (tile(self, i), tile(self, i + 1));
        self.at_view(WM_LBUTTONDOWN, 1, &from);
        self.at_view(WM_MOUSEMOVE, 1, &onto);
        self.at_view(WM_MOUSEMOVE, 1, &onto);
        self.at_view(WM_LBUTTONUP, 0, &onto);
        assert_eq!(self.c.launcher.groups.len(), 1);
        assert_eq!(self.view.board.naming.as_deref(), Some(""));
        for c in "Trabajo".chars() {
            self.send(hw, WM_CHAR, c as usize);
        }
        self.send(hw, WM_KEYDOWN, VK_RETURN as usize);
        assert_eq!(self.c.launcher.groups[0].name, "Trabajo");
        assert_eq!(self.view.board.tiles.len(), 2);
        self.send(hw, WM_KEYDOWN, VK_ESCAPE as usize);
        assert!(self.in_view() && self.view.board.folder.is_none());
        let folder = self.view.board.current().unwrap();
        assert_eq!((folder.name.as_str(), folder.inside.len()), ("Trabajo", 2));
        // Apagar pide una segunda pulsación. En la prueba no se da.
        self.at_view(WM_LBUTTONDOWN, 1, &Target::Power(3));
        self.at_view(WM_LBUTTONUP, 0, &Target::Power(3));
        assert!(self.in_view() && self.view.confirm.is_some());
        self.click(Hit::Logo, false);
        assert!(!self.in_view());
        self.c.launcher.style = "full".into();
        self.open(Page::Launcher);
        self.play();
        assert!(self.view.full);
        self.send(hw, WM_KEYDOWN, VK_ESCAPE as usize);
        assert!(!self.in_view());
        self.c.launcher.style = "card".into();
        self.action(Action::Undo);
        self.undo_to(&before);
        // El cambiador empieza en la ventana anterior. Se cancela: no cambia el foco de nadie.
        self.switch_windows();
        let count = self.view.search.rows.len();
        assert_eq!(
            self.view.search.selected,
            (count > 0).then_some(1.min(count.max(1) - 1))
        );
        self.send(hw, WM_SYSKEYDOWN, VK_ESCAPE as usize);
        assert!(!self.in_view());
        POINTER.set(None);
        println!("Lanzador: {base} fichas propias y 220 de prueba; teclado, letras, menú, carpeta y cierre correctos");
    }
    pub fn check_overview(&mut self) {
        self.bind();
        println!("Registro: {}", self.binding.label());
        assert!(!self.binding.conflict);
        let previous = active();
        self.open(Page::Overview);
        assert!(self.in_view());
        assert_eq!(self.origin, WindowId::get(previous));
        let hw = self.view.hwnd;
        let event = |message, key| MSG {
            hwnd: hw,
            message,
            wParam: key,
            ..Default::default()
        };
        self.play();
        assert_eq!(self.view_in.alpha(), 255);
        unsafe {
            DwmFlush();
        }
        let granted = active() == hw as isize;
        println!(
            "Foco concedido por Windows: {granted}; miniaturas activas: {}",
            self.view.live_count()
        );
        let before = self.view.search.current();
        for c in "ajustes".chars() {
            self.handle(&event(WM_CHAR, c as usize));
        }
        assert!(self
            .view
            .search
            .rows
            .iter()
            .any(|r| r.action == Action::Page(Page::Settings)));
        assert_eq!(self.view.live_count(), 0);
        for _ in 0..7 {
            self.handle(&event(WM_CHAR, 8));
        }
        assert_eq!(before, self.view.search.current());
        self.handle(&event(WM_KEYDOWN, VK_ESCAPE as usize));
        assert!(!self.opened());
        assert_eq!(self.view.live_count(), 0);
        println!(
            "Foco original conservado o restaurado: {}",
            active() == previous
        );
        self.check_launcher();
        self.topbar();
        crate::show_bar(&self.metrics(self.scale), [self.top, self.fold], true);
        let corner = POINT {
            x: self.work.left,
            y: self.work.top + self.metrics(self.scale).face() + 1,
        };
        unsafe {
            DwmFlush();
            assert_ne!(IsWindowVisible(self.fold), 0);
            assert!(![self.top, self.fold].contains(&WindowFromPoint(corner)));
        }
        println!("Curva visible; los clics llegan a la ventana de debajo");
        crate::show_bar(&self.metrics(self.scale), [self.top, self.fold], false);
        let _registration = self.drag.register(self.dock).unwrap();
        self.open(Page::System);
        let panel = self.popup;
        let key = |vk: u16| MSG {
            hwnd: panel,
            message: WM_KEYDOWN,
            wParam: vk as usize,
            ..Default::default()
        };
        assert!(self.handle(&key(VK_TAB)));
        assert_eq!(self.panel.keyboard, Some(0));
        self.handle(&key(VK_RIGHT));
        self.handle(&key(VK_RETURN));
        // Personalización tiene su ventana, y el panel del que salió se cierra.
        assert!(self.framed && self.panel.page == Page::Settings && !self.float_on());
        self.shut();
        self.action(Action::Page(Page::Calendar));
        self.action(Action::Month(-1));
        assert_eq!(self.panel.month, -1);
        self.action(Action::Month(0));
        assert_eq!(self.panel.month, 0);
        self.handle(&key(VK_ESCAPE));
        assert!(!self.opened());
        self.media.sessions.push(crate::media::sample());
        self.open(Page::Media);
        assert_eq!(self.panel.song().unwrap().id, "demo#0");
        for i in 0..self.panel.hits.len() {
            assert!(self.handle(&key(VK_TAB)));
            assert_eq!(self.panel.keyboard, Some(i));
        }
        self.handle(&key(VK_ESCAPE));
        self.media.sessions.clear();
        self.check_motion();
        self.check_slider();
        println!("Paneles: navegación, calendario y cierre correctos; registro de arrastre activo");
    }
}
