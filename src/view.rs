//! Vista general, lanzador, copias y cambiador: qué hace cada tecla, cada clic y cada fila.
use crate::{
    active, ambient,
    apps::{Apps, Watch},
    clips, cursor,
    dock::Edge,
    files, launcher,
    launcher::{Dragged, Kind, Step},
    measure, menu, menus, motion,
    overview::{Overview, Target},
    panel::{section, Action, Page},
    paths,
    rank::Usage,
    recovery, search,
    search::{Home, Mode, Scope, SCOPES},
    shell, system, visible, Display, Ui, WindowId,
};
use std::time::Instant;
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Temporizador del dock: revisa si ya se soltó Alt.
pub const HELD: usize = 13;
/// Temporizador del dock: una búsqueda de archivos está tardando.
pub const LATE: usize = 14;
/// Atajo del cambiador. Los demás empiezan en 1.
pub const SWITCH: usize = 900;
pub const CLIPBOARD: u32 = 0x031d;

/// De dónde salen las aplicaciones y qué se registró en Windows para el buscador.
#[derive(Default)]
pub struct Sources {
    pub apps: Apps,
    watch: Option<Watch>,
    alt: bool,
    used: bool,
}
fn uses() -> std::path::PathBuf {
    paths::root().join("uso.toml")
}
fn home_of(page: Page) -> Home {
    match page {
        Page::Launcher => Home::Launcher,
        Page::Clips => Home::Clips,
        _ => Home::Windows,
    }
}
fn held(key: u16) -> bool {
    unsafe { GetKeyState(key as i32) < 0 }
}
impl Ui {
    /// Empieza a leer aplicaciones y a escuchar cambios. No se usa en la vista previa.
    pub fn start_sources(&mut self) {
        let dock = self.dock as isize;
        self.cache.lazy(dock);
        self.panel.icons.lazy(dock);
        self.sources.apps = Apps::saved();
        self.view.search.set_apps(&self.sources.apps.list);
        self.watch_apps();
        self.sync_finder();
        // Deja lista la tabla de zonas: así la primera consulta no detiene la ventana.
        std::thread::spawn(system::zones);
    }
    pub fn watch_apps(&mut self) {
        self.sources.watch = None;
        self.sources.watch = Some(Watch::new(self.dock as isize));
        self.sources.apps.load(self.dock as isize)
    }
    /// Lleva la configuración al buscador, al portapapeles y al atajo del cambiador.
    pub fn sync_finder(&mut self) {
        self.view.search.finder = self.c.search.clone();
        self.view.search.twelve = self.c.clock12;
        self.view.search.spaces = self.c.spaces.iter().map(|s| s.name.clone()).collect();
        self.view.search.mind = self.c.mind.on.then(|| self.c.mind.place());
        self.view.search.dock = self.dock as isize;
        let live = self.sources.watch.is_some() && !paths::isolated();
        let on = self.c.search.clipboard && live;
        self.view.search.clips.listen(on, self.dock as isize);
        let used = self.c.search.history;
        if used != self.sources.used {
            // Apagado no se lee ni se tiene en memoria; el archivo queda hasta que se borre.
            let text = used.then(|| std::fs::read_to_string(uses()).unwrap_or_default());
            self.view.search.usage = text.map(|t| Usage::parse(&t)).unwrap_or_default();
            self.sources.used = used
        }
        let on = self.c.search.switcher && live;
        if on != self.sources.alt {
            let id = SWITCH as i32;
            unsafe {
                if on {
                    let keys = MOD_ALT | MOD_NOREPEAT;
                    self.sources.alt = RegisterHotKey(self.dock, id, keys, u32::from(VK_SPACE)) != 0
                } else {
                    UnregisterHotKey(self.dock, id);
                    self.sources.alt = false
                }
            }
        }
        self.panel.alt_taken = on && !self.sources.alt
    }
    /// Lo que terminaron los otros hilos. Devuelve si hay que rehacer la vista.
    pub fn sources_ready(&mut self) -> bool {
        if self.dock_icons.settle() {
            self.render()
        }
        if self.cache.settle() {
            if self.in_view() {
                self.draw_view()
            }
            self.topbar()
        }
        let mut dirty = false;
        if self.sources.apps.settle() {
            self.view.search.set_apps(&self.sources.apps.list);
            dirty = true
        }
        dirty |= self.view.search.files.settle();
        let copied = self.view.search.clips.settle(&self.c.search.skip_apps);
        dirty |= copied && self.view.search.home == Home::Clips;
        let loading = self.sources.apps.loading() && !self.sources.apps.list.is_empty();
        if self.view.loading != loading {
            self.view.loading = loading;
            dirty = true
        }
        dirty && self.in_view()
    }
    /// `Ctrl + K` busca en los menús desde cualquier panel.
    pub fn commands_key(&mut self, msg: &MSG) -> bool {
        let own = [self.popup, self.view.hwnd].contains(&msg.hwnd);
        let plain = held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT);
        if !own || msg.wParam != usize::from(VK_K) || !plain || self.panel.recording.is_some() {
            return false;
        }
        self.short(crate::short::Do::Commands);
        true
    }
    /// Lo de ahora está a la vista: la ventana de Personalización o, si no es ella, un panel.
    pub fn opened(&self) -> bool {
        if self.framed {
            self.window_on()
        } else {
            self.floating()
        }
    }
    pub fn in_view(&self) -> bool {
        !self.framed && self.view_on()
    }
    pub fn view_on(&self) -> bool {
        unsafe { IsWindowVisible(self.view.hwnd) != 0 }
    }
    /// Una ventana de VEIL que puede tener el foco mientras hay algo abierto.
    pub fn own_window(&self, h: isize) -> bool {
        let desk = self.desk.edit.as_ref().map(|e| e.hwnd);
        [self.float, self.view.hwnd, self.menu.hwnd]
            .iter()
            .chain(&desk)
            .any(|w| *w as isize == h)
            || self.reach.is_some_and(|r| r.0 == h)
            || self.island_window() == Some(h)
    }
    /// Lo que queda libre en una pantalla sin el dock ni una barra que flote.
    pub fn free(&self, screen: &Display) -> RECT {
        let mut r = screen.work;
        if self.c.bar && !self.c.reserve_bar && (self.c.all_displays || screen.id == self.screen.0)
        {
            r.top += self.metrics(screen.scale).reserve()
        }
        if screen.id == self.screen.0 {
            let (dock, gap) = (self.dock_rest(), (10. * screen.scale) as i32);
            match self.l.edge {
                Edge::Bottom => r.bottom = r.bottom.min(dock.top - gap),
                Edge::Top => r.top = r.top.max(dock.bottom + gap),
                Edge::Left => r.left = r.left.max(dock.right + gap),
                Edge::Right => r.right = r.right.min(dock.left - gap),
            }
        }
        // Un dock muy separado del borde no puede dejar la vista sin lugar.
        let w = screen.work;
        if r.bottom - r.top < (w.bottom - w.top) / 2 || r.right - r.left < (w.right - w.left) / 2 {
            return w;
        }
        r
    }
    pub fn place_view(&mut self) {
        let monitors = crate::displays();
        let home = self.view.search.home;
        let launcher = home == Home::Launcher;
        let style = &self.c.launcher;
        let id = if launcher && style.position == "dock" && style.style != "full" {
            Some(self.screen.0)
        } else if launcher {
            Some(crate::monitor_at(cursor()))
        } else {
            self.origin.map(WindowId::monitor)
        };
        let screen = monitors
            .iter()
            .find(|d| Some(d.id) == id)
            .unwrap_or(&monitors[0]);
        let dpi = screen.scale * self.c.view_scale * self.c.text();
        let free = self.free(screen);
        let size = Overview::wanted(home, &self.c);
        let work = if launcher && size.is_some() {
            free
        } else {
            screen.work
        };
        self.view.layout(work, free, dpi, size);
        if launcher && size.is_some() {
            let gap = (12. * screen.scale) as i32;
            let (w, h) = (self.view.canvas.w, self.view.canvas.h);
            let rest = self.dock_rest();
            let (left, right) = (free.left + gap, free.right - w - gap);
            let (top, bottom) = (free.top + gap, free.bottom - h - gap);
            let middle = |a: i32, b: i32, long: i32| (a + b - long) / 2;
            let edge = self.l.edge;
            let at = match (style.position.as_str(), edge) {
                ("dock", Edge::Bottom) => Some((middle(rest.left, rest.right, w), free.bottom - h)),
                ("dock", Edge::Top) => Some((middle(rest.left, rest.right, w), free.top)),
                ("dock", Edge::Left) => Some((free.left, middle(rest.top, rest.bottom, h))),
                ("dock", Edge::Right) => Some((free.right - w, middle(rest.top, rest.bottom, h))),
                ("corner", Edge::Top) => Some((left, top)),
                ("corner", Edge::Right) => Some((right, bottom)),
                ("corner", _) => Some((left, bottom)),
                _ => None,
            };
            if let Some((x, y)) = at {
                self.view.origin = POINT {
                    x: x.clamp(free.left, (free.right - w).max(free.left)),
                    y: y.clamp(free.top, (free.bottom - h).max(free.top)),
                }
            }
        }
        self.view.search.monitors = monitors.iter().map(|d| d.id).collect();
    }
    pub fn draw_view(&mut self) {
        let _timing = measure::scope(3);
        self.view
            .render(&mut self.cache, &self.t, &self.c, self.c.live_previews);
        self.present_view();
    }
    pub fn present_view(&self) {
        // A pantalla completa, moverla dejaría ver una franja del escritorio.
        let long = if self.view.full { 0. } else { 14. };
        let travel = self.view_in.offset((long * self.scale) as i32);
        self.view.present(travel, self.view_in.alpha())
    }
    /// Rehace el contenido y lo dibuja. `reset` empieza la lista desde arriba.
    pub fn refill(&mut self, reset: bool) {
        self.view.fill(&self.c, &self.apps, reset);
        if self.view.search.files.waiting() {
            unsafe {
                SetTimer(self.dock, LATE, files::SLOW.as_millis() as u32 + 10, None);
            }
        }
        self.draw_view()
    }
    pub fn late(&mut self) {
        unsafe {
            KillTimer(self.dock, LATE);
        }
        if self.in_view() && self.view.search.files.slow() {
            self.draw_view()
        }
    }
    /// `fresh` si no había nada abierto.
    pub fn open_view(&mut self, page: Page, fresh: bool) {
        let scope = if page == Page::Apps {
            Scope::Apps
        } else {
            Scope::All
        };
        self.enter(home_of(page), scope, fresh)
    }
    /// Esa vista ya está abierta.
    pub fn showing(&self, page: Page) -> bool {
        let view = matches!(page, Page::Launcher | Page::Clips | Page::Overview);
        view && self.in_view() && self.view.search.home == home_of(page)
    }
    fn enter(&mut self, home: Home, scope: Scope, fresh: bool) {
        self.sources.apps.renew(self.dock as isize);
        self.view.loading = self.sources.apps.loading() && !self.sources.apps.list.is_empty();
        self.view.calm();
        self.view.board.open();
        self.view.search.open(home, self.origin, &self.apps, scope);
        self.place_view();
        self.view.fill(&self.c, &self.apps, false);
        // El cambiador tiene que estar listo antes de que se suelte la tecla.
        let animate = motion::allowed(&self.c) && home != Home::Switch;
        if fresh && animate {
            self.view_in.restart(animate);
            self.animate();
        } else {
            self.view_in.set(true, false)
        }
        // Dibuja antes de mostrar: si no, se vería un instante la consulta anterior.
        self.draw_view();
        visible(self.view.hwnd, true);
        if self.view.full {
            // El dock y la barra siguen a la vista y se pueden usar.
            for h in [self.dock, self.top, self.fold] {
                crate::raise(h)
            }
        }
        self.focus_view();
        visible(self.float, false);
        if active() != self.view.hwnd as isize {
            self.view.pending_focus = Some(Instant::now());
            self.draw_view()
        }
    }
    pub fn focus_view(&self) {
        unsafe {
            SetForegroundWindow(self.view.hwnd);
            SetFocus(self.view.hwnd);
        }
    }
    /// Clic en el logo. Con la configuración rota lleva a donde se arregla.
    pub fn flower(&mut self) {
        if !self.invalid && self.marked() {
            return self.action(Action::Settings(section::ADVANCED));
        }
        let page = match self.c.launcher.flower.as_str() {
            _ if self.invalid => Page::Settings,
            "settings" => Page::Settings,
            "overview" => Page::Overview,
            _ => Page::Launcher,
        };
        self.toggle_view(page)
    }
    /// Abrir de nuevo lo que ya está a la vista lo cierra.
    pub fn toggle_view(&mut self, page: Page) {
        if page.rows() {
            return self.toggle_window(page);
        }
        // Fijado y sin el teclado, el atajo lo trae adelante en vez de cerrarlo.
        let mind = page == Page::Mind && self.on_page(page) && active() == self.float as isize;
        if self.showing(page) || mind {
            self.close()
        } else {
            self.open(page)
        }
    }
    /// Alt + Espacio: abre el cambiador o pasa a la ventana siguiente.
    pub fn switch_windows(&mut self) {
        if self.in_view() && self.view.search.home == Home::Switch {
            self.view.search.turn(1);
            return self.draw_view();
        }
        self.dismiss(false);
        self.peek.hide();
        self.origin = WindowId::get(active());
        self.view.search.recent = search::stacking();
        self.enter(Home::Switch, Scope::Windows, false);
        unsafe {
            SetTimer(self.dock, HELD, 15, None);
        }
    }
    /// Al soltar Alt se va a la ventana elegida.
    pub fn alt_tick(&mut self) {
        let open = self.in_view() && self.view.search.home == Home::Switch;
        let down = unsafe { GetAsyncKeyState(VK_MENU as i32) } < 0;
        if open && down {
            return;
        }
        unsafe {
            KillTimer(self.dock, HELD);
        }
        if open {
            match self.view.search.current() {
                Some(a) => self.action(a),
                None => self.dismiss(true),
            }
        }
    }
    /// Anota que se abrió algo. Solo aplicaciones y acciones, nunca lo escrito.
    pub fn remember(&mut self, action: &Action) {
        if !self.c.search.history {
            return;
        }
        let s = &mut self.view.search;
        let Some(id) = s.identity(action, &self.apps) else {
            return;
        };
        let query = s.mode().1.to_owned();
        s.usage.record(&id, &query, ambient::unix());
        let _ = std::fs::write(uses(), s.usage.text());
    }
    fn run_row(&mut self, action: Action) {
        let target = Target::Run(action.clone());
        if search::asks(&action) && !self.view.confirmed(&target) {
            self.view.note =
                tr!("Es un programa que estaba entre tus archivos. Enter otra vez para abrirlo.")
                    .into();
            return self.draw_view();
        }
        self.remember(&action);
        self.action(action)
    }
    pub fn tap(&mut self, target: Target) {
        match target {
            Target::Filter(scope) => {
                self.view.search.filter(scope, &self.apps);
                self.view.calm();
                self.refill(false)
            }
            Target::Run(a) => self.run_row(a),
            Target::Tile(_, Kind::App(path)) => self.run_row(Action::Launch(path)),
            Target::Tile(_, Kind::Folder(i)) => self.action(Action::Folder(i)),
            Target::Letters => {}
            Target::Prefix(sign) => self.action(Action::Query(sign.into())),
            Target::Rename => {
                if let Some(i) = self.view.board.folder {
                    self.action(Action::RenameFolder(i))
                }
            }
            Target::Up => self.leave_folder(),
            Target::Power(n) => {
                if self.view.confirmed(&Target::Power(n)) {
                    self.dismiss(false);
                    if !paths::isolated() {
                        system::power(n)
                    }
                } else {
                    self.draw_view()
                }
            }
        }
    }
    fn leave_folder(&mut self) {
        self.commit_name();
        let board = &mut self.view.board;
        let from = board.folder.take();
        self.view.fill(&self.c, &self.apps, false);
        let board = &mut self.view.board;
        let spot = |t: &launcher::Tile| Some(&t.kind) == from.map(Kind::Folder).as_ref();
        let at = board.tiles.iter().position(spot).unwrap_or(0);
        let height = self.view.frame().height();
        self.view.board.select(at, height);
        self.view.board.tick(0., false);
        self.draw_view()
    }
    /// Guarda el nombre de la carpeta si cambió.
    pub fn commit_name(&mut self) {
        let board = &mut self.view.board;
        let (Some(name), Some(i)) = (board.naming.take(), board.folder) else {
            return;
        };
        self.view.calm();
        let mut c = self.c.clone();
        c.launcher.rename(i, &name);
        if c != self.c {
            self.save(c)
        } else {
            self.draw_view()
        }
    }
    /// Acciones propias de la vista. Devuelve la que no le corresponde.
    pub fn seek(&mut self, act: Action) -> Option<Action> {
        match act {
            Action::Copy(text) => self.copy(&text),
            Action::Paste(id) => {
                let list = &self.view.search.clips.list;
                if let Some(text) = list.iter().find(|c| c.id == id).map(|c| c.text.clone()) {
                    self.copy(&text)
                }
            }
            Action::Web(text) => {
                let address = self.c.search.address(&text);
                self.dismiss(false);
                shell::launch(&address)
            }
            Action::Query(text) => {
                if self.in_view() {
                    self.view.calm();
                    self.view.search.write(&text, &self.apps);
                    self.refill(false)
                }
            }
            Action::File(path) => {
                self.dismiss(false);
                shell::launch(&path)
            }
            Action::Reveal(path) => {
                self.dismiss(false);
                files::reveal(&path)
            }
            Action::Clip(what) => {
                self.view.search.clips.run(what);
                if self.in_view() {
                    self.refill(false)
                }
            }
            Action::Folder(i) => {
                let board = &mut self.view.board;
                board.open();
                board.folder = Some(i);
                self.refill(false)
            }
            Action::RenameFolder(i) => {
                let g = self.c.launcher.groups.get(i)?;
                let board = &mut self.view.board;
                if board.folder != Some(i) {
                    board.open();
                    board.folder = Some(i)
                }
                board.naming = Some(g.name.clone());
                self.view.note = tr!("Escribí el nombre de la carpeta y pulsá Enter").into();
                self.refill(false)
            }
            Action::LeaveFolder(i, path) => {
                let mut c = self.c.clone();
                c.launcher.leave(i, &path);
                self.save(c)
            }
            Action::Unfold(i) => {
                if i < self.c.launcher.groups.len() {
                    let mut c = self.c.clone();
                    c.launcher.groups.remove(i);
                    self.view.board.folder = None;
                    self.view.calm();
                    self.save(c)
                }
            }
            Action::ForgetUse => {
                self.view.search.usage = Usage::default();
                let gone = std::fs::remove_file(uses()).is_ok() || !uses().exists();
                self.panel.status = if gone {
                    tr!("Historial borrado")
                } else {
                    tr!("No se pudo borrar el historial")
                }
                .into();
                self.panel()
            }
            a => return Some(a),
        }
        None
    }
    fn copy(&mut self, text: &str) {
        if recovery::copy(self.view.hwnd, text) {
            self.dismiss(true)
        } else {
            self.view.note =
                tr!("Otra aplicación está usando el portapapeles. Probá otra vez.").into();
            self.draw_view()
        }
    }
    /// Menú de una aplicación con lo que suma el buscador.
    fn app_rows(
        &self,
        action: &Action,
    ) -> Option<(shell::Entry, Vec<menus::Item>, Vec<menus::Item>)> {
        let e = search::entry(&self.view.search, &self.apps, action)?;
        let mut more = vec![];
        if std::path::Path::new(&e.path).is_absolute() {
            more.push(menus::copy_path(&e.path))
        }
        if let Some(i) = self.view.board.folder {
            more.push(menus::leave_folder(i, &e.path))
        }
        let rows = menus::with(self.application_menu(&e), &more);
        Some((e, rows, more))
    }
    fn view_menu(&mut self, target: Option<Target>) {
        let v = &self.view;
        let chosen = || {
            if v.search.tiles() {
                let i = v.board.selected?;
                return Some(Target::Tile(i, v.board.tiles.get(i)?.kind.clone()));
            }
            v.search.current().map(Target::Run)
        };
        let Some(target) = target.or_else(chosen) else {
            return;
        };
        let Some([x, y, w, h]) = v.place(&target) else {
            return;
        };
        let mut extra = vec![];
        let (kind, rows, app) = match &target {
            Target::Tile(_, Kind::Folder(i)) => ("", menus::folder(*i), None),
            Target::Tile(_, Kind::App(path)) => {
                let Some((e, rows, more)) = self.app_rows(&Action::Launch(path.clone())) else {
                    return;
                };
                extra = more;
                ("dock", rows, Some(e))
            }
            Target::Run(Action::Paste(id)) => {
                let clips = &self.view.search.clips;
                let Some(clip) = clips.list.iter().find(|c| c.id == *id) else {
                    return;
                };
                ("", menus::clip(clip, clips.paused()), None)
            }
            Target::Run(a) => match self.app_rows(a) {
                Some((e, rows, more)) => {
                    extra = more;
                    ("dock", rows, Some(e))
                }
                None => ("", menus::result(a, &self.c.search), None),
            },
            _ => return,
        };
        if rows.is_empty() {
            return;
        }
        let from = menu::Origin {
            anchor: if w > 300 {
                [x + w / 2, y, 0, h]
            } else {
                [x, y, w, h]
            },
            side: menu::Side::Right,
            monitor: crate::monitor_at(self.view.origin),
            over: true,
        };
        self.open_menu(kind, rows, app, from);
        self.menu.extra = extra
    }
    /// Supr: pide cerrar la ventana, borra lo copiado o saca de la carpeta.
    fn erase(&mut self) {
        if self.view.search.tiles() {
            let folder = self.view.board.folder;
            match (folder, self.view.board.current().map(|t| t.kind.clone())) {
                (Some(i), Some(Kind::App(path))) => self.action(Action::LeaveFolder(i, path)),
                (None, Some(Kind::Folder(i))) => {
                    let at = self.view.board.selected.unwrap_or(0);
                    if self.view.confirmed(&Target::Tile(at, Kind::Folder(i))) {
                        self.action(Action::Unfold(i))
                    } else {
                        self.view.note =
                            tr!("Supr otra vez deshace la carpeta. Las aplicaciones quedan.")
                                .into();
                        self.draw_view()
                    }
                }
                _ => {}
            }
            return;
        }
        match self.view.search.current() {
            // Cierre normal: la aplicación puede preguntar si guardar.
            Some(Action::Focus(id)) if id.valid() => shell::control(id, 8),
            Some(Action::Paste(id)) => self.action(Action::Clip(clips::Do::Drop(id))),
            _ => {}
        }
    }
    /// Después de mover la grilla: acompaña con movimiento o salta.
    fn moved(&mut self) {
        self.view.calm();
        if motion::allowed(&self.c) {
            self.animate()
        } else {
            self.view.board.tick(0., false);
        }
        self.draw_view()
    }
    /// Un cuadro del desplazamiento. Devuelve si sigue moviéndose.
    pub fn scroll_view(&mut self, dt: f32) -> bool {
        if !self.in_view() || !self.view.board.moving() {
            return false;
        }
        self.view.board.tick(dt, motion::allowed(&self.c));
        self.draw_view();
        self.view.board.moving()
    }
    fn drop_tile(&mut self) {
        let Some(d) = self.view.board.drag.take() else {
            return;
        };
        self.view.note.clear();
        let Some(Kind::App(path)) = self.view.board.tiles.get(d.tile).map(|t| t.kind.clone())
        else {
            return;
        };
        if self.over_dock() {
            let action = Action::Launch(path);
            let entry = search::entry(&self.view.search, &self.apps, &action);
            match entry {
                Some(e) if !e.pinned => self.app_command(e, 2),
                _ => self.draw_view(),
            }
            return;
        }
        let onto = d.onto.and_then(|i| self.view.board.tiles.get(i));
        let Some(onto) = onto.map(|t| t.kind.clone()) else {
            return self.draw_view();
        };
        let mut c = self.c.clone();
        let made = matches!(onto, Kind::App(_));
        if let Some(i) = c.launcher.join(&path, &onto) {
            self.save(c);
            if made {
                self.action(Action::RenameFolder(i));
                self.view.board.naming = Some(String::new());
                self.draw_view()
            }
        }
    }
    fn over_dock(&self) -> bool {
        let (p, r) = (cursor(), self.dock_rest());
        !self.dodge.hidden() && (r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y)
    }
    fn drag_tile(&mut self, at: [i32; 2]) {
        let over_dock = self.over_dock();
        let f = self.view.frame();
        let hit = self.view.hit(at);
        let in_folder = self.view.board.folder.is_some();
        let Some(d) = &mut self.view.board.drag else {
            return;
        };
        d.follow(at);
        if !d.moving {
            return;
        }
        d.onto = match hit {
            Some(Target::Tile(i, _)) if i != d.tile && !in_folder => Some(i),
            _ => None,
        };
        // Cerca de un extremo la lista acompaña.
        let push = if at[1] < f.top + 24 {
            -24
        } else if at[1] > f.bottom - 24 {
            24
        } else {
            0
        };
        self.view.note = if over_dock {
            tr!("Soltala para fijarla en el dock")
        } else {
            tr!("Soltala sobre otra para juntarlas, o sobre el dock para fijarla")
        }
        .into();
        if push != 0 && !over_dock {
            self.view.board.roll(push, f.height());
            self.animate()
        }
        self.draw_view()
    }
    fn hover_view(&mut self, at: Option<[i32; 2]>) {
        let new = at.and_then(|at| self.view.hit(at));
        if new != self.view.hover {
            self.view.hover = new;
            self.draw_view()
        }
    }
    fn view_mouse(&mut self, msg: &MSG) -> bool {
        let at = self.view.local(msg.lParam);
        let height = self.view.frame().height();
        match msg.message {
            WM_LBUTTONDOWN => {
                let hit = self.view.hit(at);
                if hit != Some(Target::Rename) {
                    self.commit_name()
                }
                self.view.down = true;
                if let Some(Target::Tile(i, Kind::App(_))) = &hit {
                    self.view.board.drag = Some(Dragged::new(*i, at));
                }
                if let Some(letter) = self
                    .view
                    .letter(at[1])
                    .filter(|_| hit == Some(Target::Letters))
                {
                    self.view.board.jump(letter, height);
                    self.moved()
                }
                self.view.pressed = hit;
                unsafe {
                    SetCapture(self.view.hwnd);
                }
                if self.view.pending_focus.take().is_some() {
                    self.draw_view()
                }
            }
            WM_MOUSEMOVE => {
                let down = msg.wParam & 1 != 0;
                if self.view.board.drag.is_some() {
                    if down {
                        self.drag_tile(at)
                    } else {
                        // Se soltó fuera sin aviso: no se mueve nada.
                        self.view.board.drag = None;
                        self.view.calm();
                        self.draw_view()
                    }
                } else if down && self.view.pressed == Some(Target::Letters) {
                    if let Some(letter) = self.view.letter(at[1]) {
                        self.view.board.jump(letter, height);
                        self.moved()
                    }
                } else {
                    crate::track_leave(self.view.hwnd);
                    self.hover_view(Some(at))
                }
            }
            0x02a3 => self.hover_view(None),
            WM_LBUTTONUP => {
                let drag = self.view.board.drag.as_ref().is_some_and(|d| d.moving);
                let (down, pressed) = (
                    std::mem::take(&mut self.view.down),
                    self.view.pressed.take(),
                );
                if drag {
                    self.drop_tile();
                    unsafe {
                        ReleaseCapture();
                    }
                    return true;
                }
                self.view.board.drag = None;
                unsafe {
                    ReleaseCapture();
                }
                let hit = self.view.hit(at);
                match hit {
                    Some(hit) if Some(&hit) == pressed.as_ref() => {
                        if let Target::Tile(i, _) = hit {
                            self.view.board.selected = Some(i)
                        }
                        self.tap(hit)
                    }
                    // A pantalla completa, el fondo es la salida.
                    None if down && pressed.is_none() && self.view.full => self.dismiss(true),
                    _ => {}
                }
            }
            WM_RBUTTONUP => {
                let Some(hit) = self.view.hit(at) else {
                    return true;
                };
                match &hit {
                    Target::Tile(i, _) => self.view.board.selected = Some(*i),
                    Target::Run(a) => {
                        let rows = &self.view.search.rows;
                        if let Some(i) = rows.iter().position(|r| r.action == *a) {
                            self.view.search.select(i)
                        }
                    }
                    _ => return true,
                }
                self.draw_view();
                self.view_menu(Some(hit))
            }
            WM_MOUSEWHEEL => {
                let turn = i32::from((msg.wParam >> 16) as i16);
                if self.view.search.tiles() {
                    // Los paneles táctiles mandan pasos chicos: se respeta su tamaño.
                    self.view.board.roll(-turn * 100 / 120, height);
                    self.view.hover = None;
                    self.moved()
                } else {
                    let step = if self.view.search.grid() { 6 } else { 1 };
                    self.view.calm();
                    self.view.search.step(-turn.signum() * step);
                    self.draw_view()
                }
            }
            _ => return false,
        }
        true
    }
    fn move_tiles(&mut self, key: u16) {
        let height = self.view.frame().height();
        let rows = (height / self.view.board.grid.place(0)[3].max(1)).max(1);
        let last = self.view.board.tiles.len().saturating_sub(1);
        let mut go = |step, times| (0..times).for_each(|_| self.view.board.step(step, height));
        match key {
            VK_UP => go(Step::Up, 1),
            VK_DOWN => go(Step::Down, 1),
            VK_LEFT => go(Step::Left, 1),
            VK_RIGHT => go(Step::Right, 1),
            VK_PRIOR => go(Step::Up, rows),
            VK_NEXT => go(Step::Down, rows),
            VK_HOME => self.view.board.select(0, height),
            _ => self.view.board.select(last, height),
        }
        self.moved()
    }
    fn view_key(&mut self, key: u16, again: bool) -> bool {
        let ctrl = held(VK_CONTROL);
        let tiles = self.view.search.tiles();
        let home = self.view.search.home;
        if self.view.board.naming.is_some() {
            match key {
                VK_RETURN => self.commit_name(),
                VK_ESCAPE => {
                    self.view.board.naming = None;
                    self.view.calm();
                    self.draw_view()
                }
                _ => return false,
            }
            return true;
        }
        match key {
            VK_ESCAPE if tiles && self.view.board.folder.is_some() => self.leave_folder(),
            VK_ESCAPE => self.dismiss(true),
            VK_RETURN if ctrl => self.view_menu(None),
            VK_APPS => self.view_menu(None),
            // Mantener Enter no vuelve a abrir.
            VK_RETURN if again => {}
            VK_RETURN if tiles => {
                let i = self.view.board.selected;
                if let Some(kind) = self.view.board.current().map(|t| t.kind.clone()) {
                    self.tap(Target::Tile(i.unwrap_or(0), kind))
                }
            }
            VK_RETURN => {
                if let Some(action) = self.view.search.current() {
                    self.run_row(action)
                }
            }
            VK_DELETE => self.erase(),
            VK_F2 if tiles => {
                let own = self.view.board.current().map(|t| t.kind.clone());
                let chosen = match own {
                    Some(Kind::Folder(i)) => Some(i),
                    _ => self.view.board.folder,
                };
                if let Some(i) = chosen {
                    self.action(Action::RenameFolder(i))
                }
            }
            VK_TAB if tiles => {
                // Pasa a la primera de la sección siguiente.
                let height = self.view.frame().height();
                self.view
                    .board
                    .section(if held(VK_SHIFT) { -1 } else { 1 }, height);
                self.moved()
            }
            VK_TAB if home == Home::Switch => {
                self.view.search.turn(if held(VK_SHIFT) { -1 } else { 1 });
                self.draw_view()
            }
            VK_TAB if home != Home::Clips && self.view.search.mode().0 == Mode::All => {
                let now = self.view.search.scope;
                let i = SCOPES.iter().position(|v| v.0 == now).unwrap_or(0);
                let add = if held(VK_SHIFT) { SCOPES.len() - 1 } else { 1 };
                self.tap(Target::Filter(SCOPES[(i + add) % SCOPES.len()].0))
            }
            VK_TAB => {}
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_PRIOR | VK_NEXT | VK_HOME | VK_END
                if tiles =>
            {
                self.move_tiles(key)
            }
            VK_RIGHT if !self.view.search.grid() && home != Home::Switch => self.view_menu(None),
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_PRIOR | VK_NEXT | VK_HOME | VK_END => {
                self.view.calm();
                let s = &mut self.view.search;
                let count = if s.grid() { 3 } else { 1 };
                match key {
                    VK_HOME => s.select(0),
                    VK_END => s.select(usize::MAX),
                    VK_UP => s.step(-count),
                    VK_DOWN => s.step(count),
                    VK_LEFT => s.step(-1),
                    VK_RIGHT => s.step(1),
                    VK_PRIOR => s.step(-6),
                    _ => s.step(6),
                }
                self.draw_view();
            }
            _ => return false,
        }
        true
    }
    fn view_char(&mut self, ch: char) {
        if let Some(name) = &mut self.view.board.naming {
            if ch == '\u{8}' {
                name.pop();
            } else if !ch.is_control() && name.chars().count() < launcher::NAME {
                name.push(ch)
            }
            return self.draw_view();
        }
        let s = &self.view.search;
        if s.home == Home::Switch || ch == ' ' && s.query.is_empty() {
            return;
        }
        if ch == '\u{8}' && s.tiles() {
            if self.view.board.folder.is_some() {
                self.leave_folder()
            }
            return;
        }
        self.view.calm();
        self.view.search.edit(ch, &self.apps);
        self.refill(false)
    }
    pub fn view_input(&mut self, msg: &MSG) -> bool {
        if !self.in_view() {
            return false;
        }
        let switch = self.view.search.home == Home::Switch;
        match msg.message {
            WM_KEYDOWN => return self.view_key(msg.wParam as u16, msg.lParam & (1 << 30) != 0),
            WM_SYSKEYDOWN => {
                let key = msg.wParam as u16;
                if switch {
                    match key {
                        VK_SPACE => {
                            self.view.search.turn(if held(VK_SHIFT) { -1 } else { 1 });
                            self.draw_view()
                        }
                        VK_ESCAPE | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_DELETE => {
                            self.view_key(key, false);
                        }
                        VK_F4 => return false,
                        _ => {}
                    }
                    return true;
                }
                // Alt y una letra saltan en la grilla: la letra sola es para buscar.
                let letter = (b'A'..=b'Z').find(|c| u16::from(*c) == key);
                match letter.filter(|_| self.view.search.tiles()) {
                    Some(c) => {
                        let height = self.view.frame().height();
                        self.view.board.jump(c as char, height);
                        self.moved()
                    }
                    None => return false,
                }
            }
            // Soltar Alt no tiene que activar el menú de la ventana.
            WM_SYSKEYUP | WM_KEYUP | WM_SYSCHAR if switch => {}
            WM_CHAR => {
                if let Some(ch) = char::from_u32(msg.wParam as u32) {
                    self.view_char(ch)
                }
            }
            WM_CLOSE => self.dismiss(true),
            _ => return self.view_mouse(msg),
        }
        true
    }
    /// Filas de la vista para el menú nativo de F6.
    pub fn view_items(&self) -> Vec<(String, Action)> {
        if self.view.search.tiles() {
            let tiles = self.view.board.tiles.iter();
            return tiles
                .map(|t| {
                    let action = match &t.kind {
                        Kind::App(path) => Action::Launch(path.clone()),
                        Kind::Folder(i) => Action::Folder(*i),
                    };
                    (t.name.clone(), action)
                })
                .collect();
        }
        let rows = self.view.search.rows.iter();
        rows.map(|r| {
            let name = format!("{} · {} · {}", r.verb(), r.title, r.detail);
            (name, r.action.clone())
        })
        .collect()
    }
    pub fn show_page(&mut self, page: Page) {
        self.view.board.open();
        self.view
            .search
            .open(home_of(page), None, &self.apps, Scope::All);
        self.place_view();
        self.view.fill(&self.c, &self.apps, false)
    }
    pub fn shoot(&mut self, name: &str) {
        self.view.render(&mut self.cache, &self.t, &self.c, false);
        self.view.canvas.save(&format!("{name}.preview.png"))
    }
    /// Capturas de la vista. Las ventanas y lo copiado son de ejemplo; las aplicaciones, las del equipo.
    pub fn preview_views(&mut self) {
        let saved = self.c.clone();
        self.show_page(Page::Overview);
        for (i, row) in self.view.search.rows.iter_mut().enumerate() {
            row.title = say!("Ventana {}", "Window {}", i + 1)
        }
        self.shoot("overview");
        let first = self.view.search.rows.iter().take(6);
        let requested = first.filter(|r| !r.minimized).count();
        if self.c.live_previews {
            self.draw_view();
            println!(
                "DWM: {} de {requested} miniaturas registradas en destino oculto",
                self.view.live_count()
            );
        }
        self.view.close();
        assert_eq!(self.view.live_count(), 0);
        self.view.search.write("veil-no-match-9a7b", &self.apps);
        assert!(self.view.search.nothing && !self.view.search.rows.is_empty());
        self.shoot("view-nada");

        self.sources.apps.load(0);
        let start = Instant::now();
        while !self.sources.apps.settle() && start.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(5))
        }
        println!(
            "Aplicaciones instaladas: {} en {} ms",
            self.sources.apps.list.len(),
            start.elapsed().as_millis()
        );
        self.view.search.set_apps(&self.sources.apps.list);
        let paths: Vec<_> = self
            .sources
            .apps
            .list
            .iter()
            .map(|a| a.path.clone())
            .collect();
        for path in paths.iter().step_by(9).take(5) {
            self.view.search.usage.record(path, "", ambient::unix())
        }
        self.c.launcher.groups = vec![launcher::Group {
            name: tr!("Trabajo").into(),
            apps: paths.iter().step_by(7).take(5).cloned().collect(),
        }];
        for style in ["card", "full", "list"] {
            self.c.launcher.style = style.into();
            self.show_page(Page::Launcher);
            let height = self.view.frame().height();
            self.view.board.select(1, height);
            self.shoot(&format!("view-lanzador-{style}"));
            let start = Instant::now();
            for _ in 0..40 {
                self.view.render(&mut self.cache, &self.t, &self.c, false)
            }
            println!(
                "Lanzador {style}: {:.2} ms por cuadro",
                start.elapsed().as_secs_f32() * 25.
            )
        }
        self.c.launcher.style = "card".into();
        self.show_page(Page::Launcher);
        let height = self.view.frame().height();
        self.view.board.jump('M', height);
        self.view.board.tick(0., false);
        self.shoot("view-lanzador-letra");
        self.view.board.open();
        self.view.board.folder = Some(0);
        self.view.board.naming = Some(tr!("Trabajo").into());
        self.view.fill(&self.c, &self.apps, false);
        self.shoot("view-carpeta");
        self.c = saved;

        self.show_page(Page::Launcher);
        for (name, text) in [
            ("texto", "config"),
            ("cuenta", "=200 + 10 %"),
            ("acciones", ">oscuro"),
            ("archivos", "/"),
            ("ventanas", "@"),
            ("emojis", ":fuego"),
            ("web", tr!("?receta de pan")),
        ] {
            self.view.search.write(text, &self.apps);
            for (i, row) in self.view.search.rows.iter_mut().enumerate() {
                if matches!(row.action, Action::Focus(_)) {
                    row.title = say!("Ventana {}", "Window {}", i + 1);
                    row.marks.clear()
                }
            }
            self.shoot(&format!("view-{name}"))
        }
        let example = |id, text: &str, fixed| clips::Clip {
            id,
            text: text.into(),
            fixed,
        };
        self.view.search.clips.list = vec![
            example(3, tr!("Una línea de ejemplo"), false),
            example(2, tr!("Dos líneas:\n    la segunda con sangría"), false),
            example(1, tr!("Texto fijado"), true),
        ];
        self.view.search.finder.clipboard = true;
        self.show_page(Page::Clips);
        self.shoot("view-portapapeles");
        self.view.search.finder.clipboard = false;
        self.view.search.clips.forget();
        self.view
            .search
            .open(Home::Switch, None, &self.apps, Scope::Windows);
        self.place_view();
        for (i, row) in self.view.search.rows.iter_mut().enumerate() {
            row.title = say!("Ventana {}", "Window {}", i + 1)
        }
        self.shoot("view-cambiador");
        self.view.close()
    }
}
