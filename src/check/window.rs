//! `--check-ventana --aislado <carpeta>`: Personalización como ventana de Windows. Se mueve, cambia
//! de tamaño, se minimiza, se amplía y se cierra con los mismos mensajes que manda Windows.
use super::*;
use crate::{
    frame::{self, Do},
    panel::{Panel, HEAD},
    shell,
};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::ClientToScreen,
    UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
};

impl Ui {
    fn outside(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            GetWindowRect(self.window, &mut r);
        }
        r
    }
    fn inside(&self) -> [i32; 2] {
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.window, &mut r);
        }
        [r.right, r.bottom]
    }
    /// Qué parte es, como lo pregunta Windows.
    fn part(&self, x: i32, y: i32) -> u32 {
        let at = ((y as u32) << 16 | x as u32 & 0xffff) as isize;
        unsafe { SendMessageW(self.window, WM_NCHITTEST, 0, at) as u32 }
    }
    /// Lo mueve y estira como lo haría Windows, y atiende lo que eso manda.
    fn stretch_to(&mut self, [x, y, w, h]: [i32; 4]) {
        unsafe {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(self.window, std::ptr::null_mut(), x, y, w, h, flags);
        }
        self.served();
        // Mover sin cambiar de tamaño no manda nada; el próximo mensaje ya la encuentra ahí.
        self.swap_to(true);
    }
    /// Lo que quedó en la cola va a VEIL, como en la aplicación.
    fn served(&mut self) {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message != WM_TIMER && !self.handle(&msg) {
                    DispatchMessageW(&msg);
                }
            }
        }
    }
    /// El dibujo mide lo mismo que la ventana y nada que se toque queda afuera.
    fn fits_inside(&mut self, what: &str) {
        self.swap_to(true);
        let size = self.inside();
        assert_eq!([self.card.w, self.card.h], size, "{what}");
        let (w, h) = self.panel.size();
        let k = self.panel_scale;
        assert!(
            ((w as f32 * k) - size[0] as f32).abs() <= 1. + k,
            "{what}: {w} × {k}"
        );
        assert!(
            ((h as f32 * k) - size[1] as f32).abs() <= 1. + k,
            "{what}: {h} × {k}"
        );
        let (_, hits) = self.panel.spots();
        for [x, y, a, b] in hits {
            let inside = x >= 0 && y >= 0 && x + a <= w + 1 && y + b <= h + 1;
            assert!(inside, "{what}: {:?} en {w}×{h}", [x, y, a, b]);
        }
    }
    pub fn check_window(&mut self) {
        assert!(crate::paths::isolated(), "hace falta --aislado");
        let start = std::time::Instant::now();
        let before = self.c.clone();
        self.dock_in.set(true, false);
        self.render();
        self.topbar();
        visible(self.dock, true);
        let bars = [self.top, self.fold];
        crate::show_bar(&self.metrics(self.scale), bars, true);
        assert!(!self.window_up() && !self.opened());

        self.opens_as_a_program();
        self.moves_and_stretches();
        self.grows_and_hides();
        self.stays_beside_panels();
        self.keeps_going_while_held();
        self.comes_back_where_it_was();
        self.closes_from_anywhere();

        self.shut();
        assert!(!self.window_up() && !self.opened());
        assert!(self.c == before);
        POINTER.set(None);
        FRONT.set(None);
        crate::show_bar(&self.metrics(self.scale), bars, false);
        visible(self.dock, false);
        println!("Ventana: {} ms", start.elapsed().as_millis());
    }
    fn opens_as_a_program(&mut self) {
        self.panel.section = section::HOME;
        self.open(Page::Settings);
        self.served();
        assert!(self.window_on() && self.framed && self.on_page(Page::Settings));
        assert!(!self.float_on(), "abrió también un panel");
        let h = self.window;
        unsafe {
            let (style, more) = (
                GetWindowLongW(h, GWL_STYLE) as u32,
                GetWindowLongW(h, GWL_EXSTYLE) as u32,
            );
            for part in [
                WS_THICKFRAME,
                WS_MINIMIZEBOX,
                WS_MAXIMIZEBOX,
                WS_SYSMENU,
                WS_CAPTION,
            ] {
                assert_eq!(style & part, part, "falta {part:x}")
            }
            // Así figura en la barra de tareas y en Alt+Tab, y no queda encima de todo.
            assert!(more & WS_EX_APPWINDOW != 0 && more & (WS_EX_TOPMOST | WS_EX_TOOLWINDOW) == 0);
            assert!(GetWindow(h, GW_OWNER).is_null());
            for kind in [ICON_SMALL, ICON_BIG] {
                assert_ne!(
                    SendMessageW(h, WM_GETICON, kind as usize, 0),
                    0,
                    "sin icono"
                );
            }
        }
        let apps = shell::running(&[], true);
        let own = apps
            .iter()
            .find(|a| a.windows.iter().any(|w| w.id.hwnd == h as isize))
            .expect("el dock no la ve");
        assert!(own.name == "VEIL" && own.windows.len() == 1, "{own:?}");
        assert!(shell::own(&own.path));
        let rows = menus::application(own, None);
        for gone in ["app.nueva", "app.administrador"] {
            assert!(!rows.iter().any(|r| r.id == gone), "{gone}")
        }
        assert!(rows.iter().any(|r| r.id == "app.cerrar"));
        self.fits_inside("recién abierta");
        println!(
            "Ventana: con borde, botones e icono; el dock la llama «{}»",
            own.name
        );
    }
    fn moves_and_stretches(&mut self) {
        let d = display(self.c.monitor);
        let (a, r) = (d.work, self.outside());
        let k = self.panel_scale;
        let px = |v: i32| (v as f32 * k) as i32;
        // Cada parte responde lo que Windows espera de una ventana.
        let c = POINT {
            x: self.pos.x,
            y: self.pos.y,
        };
        let size = self.inside();
        assert_eq!(c.y, r.top, "quedó un título encima");
        let caption = self.panel.buttons();
        let centre = |i: usize| c.x + px((caption[i] + caption[i + 1]) / 2);
        let y = c.y + px(HEAD / 2);
        assert_eq!(self.part(c.x + px(120), y), HTCAPTION);
        let codes = [0, 1, 2].map(|i| self.part(centre(i), y));
        assert_eq!(codes, [HTMINBUTTON, HTMAXBUTTON, HTCLOSE]);
        assert_eq!(self.part(c.x + size[0] / 2, c.y + size[1] / 2), HTCLIENT);
        assert_eq!(self.part(c.x + size[0] / 2, r.top + 1), HTTOP);
        assert_eq!(self.part(r.left + 2, c.y + size[1] / 2), HTLEFT);
        assert_eq!(self.part(r.right - 2, r.bottom - 2), HTBOTTOMRIGHT);
        let (spots, _) = self.panel.spots();
        for [x, y, w, h] in spots {
            let at = (c.x + px(x + w / 2), c.y + px(y + h / 2));
            assert_eq!(self.part(at.0, at.1), HTCLIENT, "{:?}", [x, y, w, h]);
        }
        // Movida, todo sigue donde se lo ve.
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        self.stretch_to([a.left + 30, a.top + 20, w, h]);
        assert_eq!(self.pos.y, a.top + 20);
        for section in [section::BAR, section::LOOK, section::HOME] {
            self.press_panel(&Action::Section(section));
            assert_eq!(self.panel.section, section);
        }
        // De lo más chico a lo más grande: el texto no se achica mientras entre.
        let wanted = self.panel_scale;
        let [least, short] = Panel::least().map(|v| (v as f32 * wanted).ceil() as i32);
        let edge = unsafe {
            let dpi = GetDpiForWindow(self.window);
            GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        };
        let room = [a.right - a.left, a.bottom - a.top];
        for (w, h, same) in [
            (40, 40, false),
            (least + 2 * edge, short + edge, true),
            (least + 2 * edge, room[1], true),
            (room[0] * 3 / 4, short + edge, true),
            (room[0], room[1], true),
        ] {
            let (w, h) = (w.min(room[0]), h.min(room[1]));
            self.stretch_to([a.left, a.top, w, h]);
            for i in 0..section::NAMES.len() {
                self.action(Action::Section(i));
                self.fits_inside(&format!("{w}×{h}, {}", section::NAMES[i].0))
            }
            let now = self.panel_scale;
            assert!(now <= wanted + 0.01, "{w}×{h}: {now}");
            if same {
                assert!(
                    now >= wanted - 0.02,
                    "{w}×{h} achicó el texto: {now} de {wanted}"
                )
            }
            self.press_panel(&Action::Page(Page::Backgrounds));
            assert!(self.on_page(Page::Backgrounds));
            for tab in 0..3 {
                self.panel.back.tab = tab;
                self.panel();
                self.fits_inside(&format!("{w}×{h}, Fondos {tab}"))
            }
            self.press_panel(&Action::Page(Page::Settings));
            assert!(self.on_page(Page::Settings));
            // Cuánto tarda en seguir a la mano mientras se la estira.
            self.action(Action::Section(section::LOOK));
            // Las miniaturas se hacen después de soltar: mientras tanto se estiran las que hay.
            while self.panel.thumbs.pending {
                self.paint_panel()
            }
            let begin = std::time::Instant::now();
            self.panel.pulled = true;
            for _ in 0..5 {
                self.card_layout();
                self.paint_panel()
            }
            self.panel.pulled = false;
            let ms = begin.elapsed().as_millis() / 5;
            let size = self.inside();
            println!("Ventana de {size:?}: {now:.2} por unidad, {ms} ms por cuadro")
        }
        let small = self.inside();
        self.stretch_to([a.left, a.top, 10, 10]);
        let least = self.inside();
        assert!(
            least[0] > 200 && least[1] > 200 && least[0] < small[0],
            "{least:?}"
        );
        self.stretch_to([r.left, r.top, r.right - r.left, r.bottom - r.top])
    }
    fn grows_and_hides(&mut self) {
        let (r, d) = (self.outside(), display(self.c.monitor));
        for _ in 0..2 {
            self.press_panel(&Action::Window(Do::Maximize));
            self.served();
            let zoomed = unsafe { IsZoomed(self.window) } != 0;
            if !zoomed {
                break;
            }
            self.fits_inside("ampliada");
            assert!(self.panel.zoomed);
            let (now, [_, h]) = (self.outside(), self.inside());
            assert!(
                now.top <= d.work.top && self.pos.y == d.work.top,
                "{}",
                self.pos.y
            );
            assert!(h <= d.work.bottom - d.work.top, "se sale de la pantalla");
            // El borde de arriba ya no estira: se la agarra para bajarla.
            assert_eq!(self.part(self.pos.x + 200, d.work.top + 1), HTCAPTION);
        }
        let back = self.outside();
        assert_eq!(
            [back.left, back.top, back.right, back.bottom],
            [r.left, r.top, r.right, r.bottom],
            "no volvió a su lugar"
        );
        assert!(!self.panel.zoomed);

        // Minimizada sigue abierta, y el dock la trae de vuelta.
        self.press_panel(&Action::Window(Do::Minimize));
        self.served();
        assert!(self.window_up() && !self.window_on() && !self.opened());
        let id = WindowId::get(self.window as isize).unwrap();
        self.apps = shell::running(&[], true);
        let seen = self.apps.iter().flat_map(|a| &a.windows);
        assert!(seen.clone().any(|w| w.id == id && w.minimized));
        shell::focus(id, true);
        self.served();
        assert!(self.window_on(), "el dock no la trajo");
        self.fits_inside("de vuelta");
        // Con los mensajes que manda Windows cuando el botón cuenta como del marco.
        let edges = self.panel.buttons();
        let at = |ui: &Ui, i: usize| {
            let mid = (edges[i] + edges[i + 1]) as f32 / 2.;
            let k = ui.panel_scale;
            (ui.pos.x + (mid * k) as i32, ui.pos.y + (20. * k) as i32)
        };
        POINTER.set(Some(at(self, 0)));
        let code = HTMINBUTTON as usize;
        assert!(
            !self.send(self.window, WM_NCMOUSEMOVE, code),
            "Windows no se entera"
        );
        assert!(self.panel.over.is_some(), "no se enciende");
        assert!(
            self.send(self.window, WM_NCLBUTTONDOWN, code),
            "Windows lo atendería él"
        );
        assert!(self.send(self.window, WM_NCLBUTTONUP, code));
        self.served();
        assert!(!self.window_on());
        self.open(Page::Settings);
        self.served();
        assert!(self.window_on());
        println!("Ventana: amplía, restaura, minimiza y vuelve")
    }
    /// Con la ventana abierta se usan los demás paneles, y ninguno cierra al otro sin querer.
    fn stays_beside_panels(&mut self) {
        FRONT.set(Some(self.window as isize));
        let chosen = section::LOOK;
        self.press_panel(&Action::Section(chosen));
        self.panel.scroll_by(120);
        self.panel();
        let (scroll, size) = (self.panel.scroll, self.card.w);
        assert!(scroll > 0);
        self.open(Page::Mixer);
        self.served();
        assert!(self.float_on() && self.window_on() && !self.framed);
        assert!(self.on_page(Page::Mixer) && self.on_page(Page::Settings));
        assert!(self.card.w != size, "se pisaron los dibujos");
        // Algo que cambia el aspecto llega a los dos.
        let old = self.c.clone();
        self.action(Action::Theme("papel".into()));
        self.play();
        self.echoed();
        self.undo_to(&old);
        self.play();
        // Un clic en la ventana cierra el panel, no la ventana.
        FRONT.set(Some(self.window as isize));
        self.refresh();
        self.served();
        assert!(!self.float_on() && self.window_on(), "quedó el panel");
        self.swap_to(self.resting());
        assert!(self.framed && self.panel.section == chosen);
        assert_eq!(
            (self.panel.scroll, self.card.w),
            (scroll, size),
            "perdió su lugar"
        );
        // El botón de la barra la minimiza y la trae.
        let (at, _) = self.bar_place(self.top).unwrap();
        let y = at.y + self.metrics(self.scale).face() / 2;
        let t = self
            .targets
            .list
            .iter()
            .find(|t| t.module == Module::Settings);
        let gear = t.map(|t| (at.x + t.x + t.w / 2, y)).unwrap();
        FRONT.set(Some(self.window as isize));
        self.press(self.top, gear);
        self.served();
        assert!(
            !self.window_on() && self.window_up(),
            "el engranaje no la minimizó"
        );
        FRONT.set(Some(1));
        self.press(self.top, gear);
        self.served();
        assert!(self.window_on(), "el engranaje no la trajo");
        // Escape no cierra una ventana.
        self.send(self.window, WM_KEYDOWN, VK_ESCAPE as usize);
        assert!(self.window_on());
        // Abrir VEIL de nuevo la trae; que lo abra Windows al entrar, no.
        self.shut();
        self.send(self.dock, crate::HELLO, 0);
        assert!(!self.window_up());
        self.send(self.dock, crate::HELLO, crate::SHOW);
        self.served();
        assert!(self.window_on());
        println!("Ventana: convive con el volumen y responde al engranaje y a abrir VEIL otra vez")
    }
    /// Con la ventana agarrada, Windows reparte los mensajes por su cuenta: VEIL no se detiene.
    fn keeps_going_while_held(&mut self) {
        let h = self.window as isize;
        let (dock, at) = (self.dock, self.outside());
        self.queued = true;
        unsafe {
            SetTimer(dock, 10, 60, None);
        }
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(500));
            unsafe {
                PostMessageW(h as HWND, WM_CANCELMODE, 0, 0);
                PostMessageW(h as HWND, WM_LBUTTONUP, 0, 0);
            }
        });
        let mut p = POINT { x: 120, y: 12 };
        frame::lend(self);
        unsafe {
            ClientToScreen(h as HWND, &mut p);
            let spot = ((p.y as u32) << 16 | p.x as u32 & 0xffff) as isize;
            SendMessageW(h as HWND, WM_ENTERSIZEMOVE, 0, 0);
            let end = std::time::Instant::now();
            let mut msg = MSG::default();
            while end.elapsed().as_millis() < 500 {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            SendMessageW(h as HWND, WM_EXITSIZEMOVE, 0, spot);
        }
        frame::lend(std::ptr::null_mut());
        self.served();
        assert!(!self.queued, "el reloj se detuvo mientras se la movía");
        let now = self.outside();
        assert_eq!((now.left, now.top), (at.left, at.top));
        println!("Ventana: mientras se la mueve, VEIL sigue")
    }
    /// Atiende todo lo que llega, relojes incluidos, durante un rato.
    fn lived(&mut self, ms: u128) {
        let (start, mut msg) = (std::time::Instant::now(), MSG::default());
        while start.elapsed().as_millis() < ms {
            unsafe {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if !self.handle(&msg) {
                        DispatchMessageW(&msg);
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(2))
        }
    }
    /// Como lo hace la persona: aprieta y suelta sobre la cruz.
    fn click_close(&mut self) {
        self.swap_to(true);
        let close = |h: &&([i32; 4], Action)| h.1 == Action::Window(Do::Close);
        let [x, y, w, h] = self.panel.hits.iter().find(close).expect("no hay cruz").0;
        let k = self.panel_scale;
        let (x, y) = ((x + w / 2) as f32 * k, (y + h / 2) as f32 * k);
        let pt = POINT {
            x: self.pos.x + x as i32,
            y: self.pos.y + y as i32,
        };
        POINTER.set(Some((pt.x, pt.y)));
        let over = [WM_NCMOUSEMOVE, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP];
        for message in over.into_iter().chain([WM_NCMOUSELEAVE]) {
            self.handle(&MSG {
                hwnd: self.window,
                message,
                wParam: HTCLOSE as usize,
                pt,
                ..Default::default()
            });
        }
    }
    /// Cerrarla desde cualquier página, apenas abierta o con todo cargado, y con cosas que todavía
    /// están llegando: nada puede dibujarse en el lienzo que ya se soltó.
    fn closes_from_anywhere(&mut self) {
        let sections = section::NAMES.len();
        let pages = (0..sections)
            .map(|i| (Page::Settings, i))
            .chain((0..3).map(|i| (Page::Backgrounds, i)));
        let mut times = 0;
        for (page, i) in pages {
            for (way, wait) in [(0, 0), (1, 120), (2, 30), (3, 0)] {
                if page == Page::Settings {
                    self.panel.section = i
                } else {
                    self.panel.back.tab = i
                }
                self.open(page);
                self.lived(wait);
                match way {
                    0 => self.click_close(),
                    1 => unsafe {
                        SendMessageW(self.window, WM_CLOSE, 0, 0);
                    },
                    2 => {
                        self.press_panel(&Action::Window(Do::Minimize));
                        self.shut_window()
                    }
                    _ => {
                        // Con otro panel por encima, que queda abierto.
                        self.open(Page::Controls);
                        self.shut_window()
                    }
                }
                self.lived(60);
                assert!(!self.window_up(), "{page:?} {i}, forma {way}: no se cerró");
                // Lo que pide dibujar sin saber que ya no está.
                for window in [true, false] {
                    self.on(window, |ui| {
                        ui.panel();
                        ui.paint_panel()
                    })
                }
                self.repaint();
                self.lived(20);
                self.shut();
                times += 1
            }
        }
        println!(
            "Ventana: cerrada {times} veces desde {} páginas",
            sections + 3
        )
    }
    fn comes_back_where_it_was(&mut self) {
        let d = display(self.c.monitor).work;
        let wanted = [d.left + 60, d.top + 44, 700, 560];
        self.stretch_to(wanted);
        let r = self.outside();
        unsafe {
            SendMessageW(self.window, WM_CLOSE, 0, 0);
        }
        self.served();
        assert!(!self.window_up(), "no se cierra");
        assert_eq!(self.away.card().w, 1, "cerrada, ocupa memoria");
        let file = crate::paths::root().join("ventana.toml");
        let text = std::fs::read_to_string(&file).expect("no anotó su lugar");
        // Como si VEIL hubiera arrancado de nuevo.
        self.place = None;
        unsafe {
            SetWindowPos(
                self.window,
                std::ptr::null_mut(),
                0,
                0,
                300,
                300,
                SWP_NOZORDER,
            );
        }
        self.open(Page::Settings);
        self.served();
        let now = self.outside();
        assert_eq!(
            [now.left, now.top, now.right, now.bottom],
            [r.left, r.top, r.right, r.bottom],
            "{text}"
        );
        // Cerrada mientras estaba ampliada, vuelve ampliada.
        self.press_panel(&Action::Window(Do::Maximize));
        self.served();
        self.press_panel(&Action::Window(Do::Close));
        self.place = None;
        self.open(Page::Settings);
        self.served();
        assert!(unsafe { IsZoomed(self.window) } != 0);
        self.fits_inside("vuelta a abrir ampliada");
        self.press_panel(&Action::Window(Do::Maximize));
        self.served();
        let now = self.outside();
        assert_eq!((now.left, now.top), (r.left, r.top));
        println!("Ventana: vuelve a su lugar y a su tamaño")
    }
}
