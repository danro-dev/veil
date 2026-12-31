//! Control, avisos, espacios, reglas y silencio con Windows de verdad. Nada de lo que hay en el
//! equipo cambia: se vuelve a poner el valor leído, se leen avisos sin tocarlos y las ventanas que
//! se mueven son de la prueba.
use super::*;
use crate::{
    corners, desk, events, extras, measure, notices::Access, osd::Show, paths, rules::Rule, shell,
    short, spaces, wide,
};
use std::time::{Duration, Instant};

const PIECE: [i32; 2] = [520, 340];
/// Una ventana común de esta prueba, que VEIL ve como si fuera de otra aplicación.
pub(super) struct Own(pub(super) HWND);
impl Own {
    pub(super) fn new(name: &str, [x, y, w, h]: [i32; 4], shown: bool) -> Self {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                wide("STATIC").as_ptr(),
                wide(&format!("VEIL · Prueba {name}")).as_ptr(),
                WS_OVERLAPPEDWINDOW,
                x,
                y,
                w,
                h,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            if shown {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            Self(hwnd)
        }
    }
    pub(super) fn entry(&self, name: &str) -> shell::Entry {
        let mut e = shell::pinned(&format!(r"C:\VEIL de prueba\{name}.exe"));
        let id = WindowId::get(self.0 as isize).unwrap();
        e.windows = vec![shell::Window {
            id,
            title: name.into(),
            monitor: id.monitor(),
            minimized: false,
        }];
        e
    }
    fn area(&self) -> [i32; 4] {
        let r = shell::frame(WindowId::get(self.0 as isize).unwrap()).unwrap();
        [r.left, r.top, r.right, r.bottom]
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
impl Ui {
    /// El bucle de mensajes de siempre durante un rato. Devuelve cuántos pulsos hubo.
    pub(super) fn turn(
        &mut self,
        time: Duration,
        mut done: impl FnMut(&mut Self) -> bool,
    ) -> usize {
        let start = Instant::now();
        let mut ticks = 0;
        while start.elapsed() < time && !done(self) {
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    ticks += usize::from(msg.message == WM_TIMER && msg.hwnd == self.dock);
                    if !self.handle(&msg) {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5))
        }
        ticks
    }
    pub(super) fn wait(&mut self, what: &str, seconds: u64, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        self.turn(Duration::from_secs(seconds), |ui| {
            ui.results();
            done(ui)
        });
        assert!(done(self), "{what}: pasaron {seconds} s");
        println!("{what}: {} ms", start.elapsed().as_millis())
    }
    pub fn check_control(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        // Con la isla, el volumen y los avisos salen ahí: eso lo mira `--check-isla`.
        let mut c = self.c.clone();
        c.island.on = false;
        self.save(c);
        let factory = self.c.clone();
        POINTER.set(Some((900, 500)));
        // Ninguna ventana de la persona entra en la prueba.
        self.apps.clear();
        self.dock_in.set(true, false);
        self.layout();
        self.render();
        visible(self.dock, true);
        self.start_control();
        self.check_levels();
        self.check_notices();
        self.check_osd();
        self.check_spaces();
        self.check_rules();
        self.check_dock();
        self.check_short();
        self.check_dropper();
        self.save(factory.clone());
        self.check_quiet();
        self.stop_control();
        POINTER.set(None);
        assert!(self.c == factory)
    }
    /// Volumen y brillo: se escribe exactamente lo que se leyó.
    fn check_levels(&mut self) {
        let sound = |ui: &Self| ui.control.audio.as_ref().and_then(|a| a.now());
        self.wait("Volumen leído", 5, |ui| sound(ui).is_some());
        let before = sound(self);
        let audio = self.control.audio.as_ref().unwrap();
        audio.send(crate::audio::Order::Step(0));
        self.turn(Duration::from_millis(400), |_| false);
        assert_eq!(sound(self), before, "el volumen no tenía que cambiar");
        self.open(Page::Controls);
        self.wait("Radios y pantallas leídas", 8, |ui| {
            ui.panel.quick.reading.wifi.is_some() || !ui.panel.quick.reading.lights.is_empty()
        });
        let lights = self.panel.quick.reading.lights.clone();
        if let Some(l) = lights.first() {
            let worker = self.control.worker.as_ref().unwrap();
            worker.send(crate::quick::Order::Light(l.id.clone(), l.value));
            self.turn(Duration::from_millis(800), |_| false);
            assert_eq!(self.panel.quick.reading.lights.first(), Some(l))
        }
        println!("Pantallas con brillo: {}", lights.len());
        self.dismiss(false)
    }
    /// Se leen y se cuentan. Nunca se quita uno ni se muestra lo que dice.
    fn check_notices(&mut self) {
        let mut c = self.c.clone();
        c.notices.on = true;
        self.save(c);
        self.wait("Avisos leídos", 8, |ui| {
            ui.panel.notices.access != Access::Unknown
        });
        let feed = &self.panel.notices;
        println!("Avisos: {:?}, {} a la vista", feed.access, feed.list.len());
        let mut c = self.c.clone();
        c.notices.on = false;
        self.save(c);
        assert!(self.panel.notices.list.is_empty() && self.m.counts.is_empty())
    }
    /// La píldora se ve por encima de todo y los clics la atraviesan.
    fn check_osd(&mut self) {
        let sound = crate::audio::Sound {
            value: 40,
            muted: false,
        };
        for place in ["bottom", "top", "corner"] {
            self.c.osd.place = place.into();
            self.osd(Show::Volume(sound), true);
            let (hwnd, [x, y, w, h]) = self.pill.place();
            assert!(unsafe { IsWindowVisible(hwnd) } != 0);
            let under = unsafe {
                WindowFromPoint(POINT {
                    x: x + w / 2,
                    y: y + h / 2,
                })
            };
            assert_ne!(under, hwnd, "{place}: el clic tiene que pasar de largo");
            let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
            let quiet = WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            assert_eq!(style & quiet, quiet)
        }
        self.c.osd.place = "bottom".into();
        self.turn(Duration::from_secs(4), |ui| ui.pill.what.is_none());
        assert!(self.pill.what.is_none(), "se va sola");
        println!("Indicador: tres lugares, sin tomar clics")
    }
    /// Tres ventanas propias: se guarda, se desordenan, vuelven y se deshace.
    fn check_spaces(&mut self) {
        let work = crate::displays()
            .into_iter()
            .find(|d| d.id == self.screen.0)
            .unwrap()
            .work;
        let [w, h] = PIECE;
        let (l, t) = (work.left, work.top);
        let own = [
            Own::new("uno", [l + 40, t + 60, w, h], true),
            Own::new("dos", [l + 220, t + 160, w, h], true),
            Own::new("tres", [l + 400, t + 260, w, h], true),
        ];
        let names = ["uno", "dos", "tres"];
        self.apps = own.iter().zip(names).map(|(o, n)| o.entry(n)).collect();
        let areas = || own.iter().map(Own::area).collect::<Vec<_>>();
        self.turn(Duration::from_millis(150), |_| false);
        let saved = areas();
        self.space(spaces::Do::Keep);
        assert_eq!(self.c.spaces.len(), 1);
        assert_eq!(self.c.spaces[0].windows.len(), 3);
        // Mitades y cuartos sobre la que se está usando.
        self.active = own[1].0 as isize;
        let gap = (self.c.tiling.gap as f32 * self.scale).round() as i32;
        self.space(spaces::Do::Zone([0., 0., 0.5, 1.]));
        let half = spaces::place([0., 0., 0.5, 1.], work, gap);
        let half = [half.left, half.top, half.right, half.bottom];
        self.wait("Media pantalla", 3, |_| close(&own[1].area(), &half));
        // Quien la mueve enseguida gana solo cuando VEIL terminó de acomodarla.
        self.turn(Duration::from_millis(600), |_| false);
        for (i, o) in own.iter().enumerate() {
            let at = [l + 30 * i as i32, t + 30 * i as i32];
            unsafe {
                SetWindowPos(
                    o.0,
                    std::ptr::null_mut(),
                    at[0],
                    at[1],
                    400,
                    300,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        let moved = areas();
        self.space(spaces::Do::Open(0));
        self.wait("Espacio abierto", 10, |ui| {
            !ui.panel.spaces.running && ui.panel.spaces.undo
        });
        let back = areas();
        assert!(
            back.iter().zip(&saved).all(|(a, b)| close(a, b)),
            "{back:?} no es {saved:?}: {}",
            self.panel.spaces.text
        );
        self.space(spaces::Do::Undo);
        self.wait("Espacio deshecho", 3, |_| {
            areas().iter().zip(&moved).all(|(a, b)| close(a, b))
        });
        self.space(spaces::Do::Drop(0));
        self.active = 0;
        self.apps.clear();
        self.layout()
    }
    /// Una regla cambia la barra; al terminar vuelve lo de antes y el archivo nunca lo supo.
    fn check_rules(&mut self) {
        let mut c = self.c.clone();
        c.bar = true;
        c.rules = vec![Rule {
            name: "Prueba".into(),
            on: true,
            when: "hours".into(),
            value: "00:00-23:59".into(),
            then: "bar".into(),
            ..Default::default()
        }];
        self.save(c.clone());
        self.rules_tick();
        assert!(!self.c.bar && self.panel.rules.len() == 1);
        assert!(Config::load().unwrap() == c, "el archivo es de la persona");
        // Lo que se cambia mientras tanto se guarda sin lo que puso la regla.
        self.action(Action::Toggle(crate::catalog::Toggle::Seconds));
        let file = Config::load().unwrap();
        assert!(file.bar && file.seconds != c.seconds);
        self.rule(crate::rules::Do::Pause(0));
        assert!(self.c == file && self.panel.rules.is_empty());
        println!("Reglas: empieza, se guarda aparte y se frena");
        let mut c = file;
        c.rules.clear();
        self.save(c)
    }
    fn press_dock(&mut self, i: usize, right: bool) {
        let at = self.l.slot(&self.m, Hit::App(i)).unwrap();
        let (x, y) = middle(at);
        let at = (self.dock_origin.x + x, self.dock_origin.y + y);
        if right {
            self.right(self.dock, at)
        } else {
            self.press(self.dock, at)
        }
    }
    /// Una carpeta de prueba, un separador, una acción y la Papelera, que solo se lee.
    fn check_dock(&mut self) {
        let folder = paths::root().join("carpeta");
        std::fs::create_dir_all(&folder).unwrap();
        for (i, name) in ["vieja.txt", "media.txt", "nueva.txt"].iter().enumerate() {
            let f = std::fs::File::create(folder.join(name)).unwrap();
            let when = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + i as u64 * 60);
            f.set_modified(when).unwrap()
        }
        let mut c = self.c.clone();
        c.pinned.clear();
        self.save(c);
        self.pin_folder(&folder);
        self.extra(extras::Do::Gap);
        self.pin_action("temporizador.abrir");
        self.extra(extras::Do::Bin);
        self.refresh();
        let own = |ui: &Self| {
            let list = ui.apps.iter().filter(|a| extras::is(&a.path));
            list.map(|a| a.path.clone()).collect::<Vec<_>>()
        };
        assert_eq!(own(self), self.c.pinned, "en el orden en que se agregaron");
        self.wait("Papelera leída", 8, |ui| ui.m.bin.is_some());
        let i = |ui: &Self, path: &str| ui.apps.iter().position(|a| a.path == path).unwrap();
        let list = own(self);
        self.press_dock(i(self, &list[0]), false);
        assert!(self.on_page(Page::Folder));
        self.wait("Carpeta leída", 5, |ui| ui.panel.folder.files.is_some());
        let files = self.panel.folder.files.clone().unwrap().unwrap();
        let names: Vec<_> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["nueva.txt", "media.txt", "vieja.txt"]);
        self.press_dock(i(self, &list[0]), false);
        assert!(!self.opened(), "el segundo clic la cierra");
        self.press_dock(i(self, &list[2]), false);
        assert!(self.on_page(Page::Timer));
        self.dismiss(false);
        // Un separador no abre nada, pero se puede quitar.
        self.press_dock(i(self, &list[1]), false);
        assert!(!self.opened());
        self.press_dock(i(self, &list[1]), true);
        let row = self.menu_row("Quitar del dock");
        self.press(self.menu.hwnd, middle(row));
        assert!(!self.c.pinned.contains(&list[1]));
        for path in [&list[0], &list[2], &list[3]] {
            self.extra(extras::Do::Drop(path.clone()))
        }
        assert!(own(self).is_empty());
        self.menu.hide(false);
        self.apps.clear();
        self.layout()
    }
    /// Temporizador, mantener despierto, esquinas y una nota.
    fn check_short(&mut self) {
        self.short(short::Do::Timer(5));
        assert_eq!(self.m.under.as_ref().unwrap().1, "05:00");
        self.wait("El segundero corre", 3, |ui| {
            ui.m.under.as_ref().unwrap().1 != "05:00"
        });
        // Uno que termina enseguida.
        let near = Instant::now() - Duration::from_millis(59_600);
        self.short.count = Some(desk::Count::begin(1, false, near));
        self.tempo_wait();
        self.wait("Temporizador terminado", 3, |ui| ui.short.count.is_none());
        assert!(matches!(self.pill.what, Some(Show::Said(..))) && self.m.under.is_none());
        let mut c = self.c.clone();
        c.corners.put(0, "despierto.activar".into());
        self.save(c);
        let d = crate::displays()[0].bounds;
        POINTER.set(Some((d.left, d.top)));
        self.wait("Esquina activa", 3, |ui| ui.short.awake.is_some());
        POINTER.set(Some((900, 500)));
        self.short(short::Do::Sleep);
        assert!(self.short.awake.is_none() && self.m.under.is_none());
        let mut c = self.c.clone();
        c.corners.put(0, String::new());
        c.desk = vec![desk::sample("notes")];
        c.show_desk = true;
        self.save(c);
        self.short(short::Do::Note);
        assert!(self.on_page(Page::Note));
        let id = self.panel.sheet.as_ref().unwrap().id.clone();
        for unit in "Desde el panel ✓".encode_utf16() {
            self.send(self.popup, WM_CHAR, unit.into());
        }
        self.short(short::Do::Note);
        assert!(!self.opened() && self.panel.sheet.is_none());
        let file = paths::root().join("notas").join(format!("{id}.txt"));
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(text.contains("Desde el panel ✓"), "{file:?}: {text:?}");
        let mut c = self.c.clone();
        c.desk.clear();
        c.show_desk = false;
        self.save(c);
        self.short(short::Do::Commands);
        assert!(self.showing(Page::Overview) && self.view.search.query == ">");
        self.dismiss(false);
        println!("Notas y comandos listos")
    }
    /// La lupa se abre, lee un color de una ventana propia y se va. No copia nada.
    fn check_dropper(&mut self) {
        let (patch, b) = (crate::overlay("VEIL · Color"), crate::Canvas::new(120, 120));
        b.rect(0, 0, 120, 120, 0, 0xff30_60a0);
        b.present(patch, 200, 300, 255);
        visible(patch, true);
        POINTER.set(Some((260, 360)));
        self.short(short::Do::Dropper);
        let cover = self.dropper.as_ref().expect("se abre la lupa").cover;
        assert!(crate::picker::covers(cover));
        self.turn(Duration::from_millis(200), |_| false);
        // Otra ventana pudo quedar al frente: entonces la lupa ya se cerró sola.
        if self.dropper.is_some() {
            let color = self.dropper_pick(POINT { x: 260, y: 360 });
            if color.is_none() && !on_screen() {
                println!("Cuentagotas: en un escritorio oculto no hay pantalla que leer")
            } else {
                assert_eq!(color, Some(0xff30_60a0));
                println!("Cuentagotas: #3060a0")
            }
        } else {
            println!("Cuentagotas: se cerró al perder el foco")
        }
        assert!(self.dropper.is_none() && unsafe { IsWindow(cover) } == 0);
        unsafe {
            DestroyWindow(patch);
        }
        POINTER.set(Some((900, 500)))
    }
    /// Con una ventana a pantalla completa VEIL no dibuja ni despierta. La ventana es propia y
    /// queda oculta: para VEIL ocupa toda la pantalla, para la persona no pasa nada.
    fn check_quiet(&mut self) {
        let _events = events::Hooks::new(self.dock);
        let r = self.bounds;
        let size = [r.left, r.top, r.right - r.left, r.bottom - r.top];
        let game = Own::new("juego", size, false);
        unsafe {
            SetWindowLongW(game.0, GWL_STYLE, WS_POPUP as i32);
            SetWindowPos(
                game.0,
                std::ptr::null_mut(),
                size[0],
                size[1],
                size[2],
                size[3],
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        let mut c = self.c.clone();
        c.corners.put(0, "despierto.activar".into());
        self.save(c.clone());
        self.wake();
        self.apps = vec![game.entry("juego")];
        FRONT.set(Some(game.0 as isize));
        let start = Instant::now();
        while !self.quiet.on() {
            assert!(start.elapsed().as_secs() < 5, "no se calló");
            self.full = self.filled();
            self.quiet_look();
            std::thread::sleep(Duration::from_millis(50))
        }
        let waited = start.elapsed().as_millis();
        assert!(waited >= 1000, "una pasada breve no alcanza: {waited} ms");
        assert!(events::paused() && self.sampler.is_none() && self.player.is_none());
        for h in [self.dock, self.top, self.fold, self.pill.place().0] {
            assert_eq!(unsafe { IsWindowVisible(h) }, 0)
        }
        // Lo que ya estaba en camino se atiende antes de contar.
        self.turn(Duration::from_millis(300), |_| false);
        measure::begin();
        let ticks = self.turn(Duration::from_secs(4), |_| false);
        let paints = measure::paints();
        println!("En silencio, 4 s: {paints} repintados y {ticks} pulsos");
        assert_eq!((paints, ticks), (0, 0));
        // Un temporizador que termina espera a que se lo pueda mostrar.
        let near = Instant::now() - Duration::from_millis(59_700);
        self.short.count = Some(desk::Count::begin(1, false, near));
        self.tempo_wait();
        self.wait("Alarma en silencio", 3, |ui| ui.short.late.is_some());
        assert_eq!(measure::paints(), 0);
        FRONT.set(Some(0));
        unsafe {
            PostMessageW(self.dock, events::CHANGE, 0, 0);
        }
        self.turn(Duration::from_secs(3), |ui| !ui.quiet.on());
        assert!(!self.quiet.on() && !events::paused() && self.sampler.is_some());
        assert!(unsafe { IsWindowVisible(self.dock) } != 0 && measure::paints() > 0);
        assert!(matches!(self.pill.what, Some(Show::Said(..))) && self.short.late.is_none());
        assert_eq!(unsafe { IsWindowVisible(self.top) } != 0, self.c.bar);
        println!("Entra a {waited} ms y vuelve solo");
        measure::cancel();
        // Elegir una aplicación alcanza, aunque esté en ventana.
        let entry = game.entry("juego");
        self.quiet_picked(entry.key.clone());
        self.apps = vec![entry];
        FRONT.set(Some(game.0 as isize));
        unsafe {
            SetWindowPos(
                game.0,
                std::ptr::null_mut(),
                size[0],
                size[1],
                800,
                600,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        let start = Instant::now();
        while !self.quiet.on() && start.elapsed().as_secs() < 3 {
            self.full = self.filled();
            self.quiet_look();
            std::thread::sleep(Duration::from_millis(50))
        }
        assert!(self.quiet.on() && !self.full);
        // Un atajo la interrumpe: quien lo pulsa quiere ver algo.
        self.send(self.dock, events::SHELL, 0);
        assert!(!self.quiet.on());
        FRONT.set(None);
        self.halt("");
        unsafe {
            KillTimer(self.dock, corners::TICK);
        }
        c.corners.put(0, String::new());
        self.save(c);
        self.apps.clear()
    }
}
/// Una ventana puede redondear su tamaño.
fn close(a: &[i32; 4], b: &[i32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 3)
}
/// Si este escritorio es el que se ve. `oculto.py` corre las pruebas en uno que no.
fn on_screen() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetThreadDesktop(thread: u32) -> HWND;
        fn GetUserObjectInformationW(
            object: HWND,
            what: i32,
            out: *mut i32,
            size: u32,
            needed: *mut u32,
        ) -> i32;
    }
    const UOI_IO: i32 = 6;
    let mut io = 0;
    unsafe {
        let desktop = GetThreadDesktop(windows_sys::Win32::System::Threading::GetCurrentThreadId());
        GetUserObjectInformationW(desktop, UOI_IO, &mut io, 4, std::ptr::null_mut());
    }
    io != 0
}
