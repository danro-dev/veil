//! Une la página Fondos con el fondo de Windows, la biblioteca de imágenes y la escena.
use crate::{
    active, ambient,
    compat::Part,
    dialogs::Purpose,
    displays, draw, files,
    library::{self, Library, Moment, Shot},
    monitor_key, motion,
    panel::{Page, Wall},
    paths,
    scene::{self, Grant},
    shell,
    stage::{self, Known, Situation, Spec},
    themes, wallpaper,
    wallpaper::Order,
    Config, Ui,
};
use std::{path::Path, sync::mpsc::channel, time::Instant};
use toml::Value;
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

/// Temporizadores del dock: cuenta de la prueba y fin de un aviso.
pub const TICK: usize = 15;
pub const SAID: usize = 16;
const WEBVIEW: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Lo que se está haciendo en segundo plano para Fondos.
#[derive(Default)]
pub struct Work {
    scan: Option<std::sync::mpsc::Receiver<Scan>>,
    videos: Option<Playlist>,
    retry_video: Option<Instant>,
    desk: Option<wallpaper::Desk>,
    scenes: Option<std::sync::mpsc::Receiver<Vec<Known>>>,
    /// Una escena que se copia o se borra: qué decirle a la persona al terminar.
    moving: Option<std::sync::mpsc::Receiver<String>>,
    /// La persona pidió este cambio. Con `true`, VEIL pasa a usar los colores de la imagen.
    asked: Option<bool>,
    /// Momento del día ya aplicado.
    moment: Option<String>,
}
#[derive(Clone, Copy, PartialEq)]
enum Intent {
    Inspect,
    Start,
    Resume,
}
struct Scan {
    photos: bool,
    folder: String,
    intent: Intent,
    files: Vec<String>,
}
struct Playlist {
    folder: String,
    files: Vec<String>,
    index: usize,
    since: Instant,
}
impl Playlist {
    fn advance(&mut self, minutes: i32) -> Option<&str> {
        if self.files.len() < 2 || self.since.elapsed().as_secs() < minutes.max(1) as u64 * 60 {
            return None;
        }
        self.index = (self.index + 1) % self.files.len();
        self.since = Instant::now();
        Some(&self.files[self.index])
    }
}
#[test]
fn videos_rotate_without_reloading_a_single_clip() {
    let mut v = Playlist {
        folder: "clips".into(),
        files: vec!["a.mp4".into(), "b.webm".into()],
        index: 0,
        since: Instant::now(),
    };
    let minute = std::time::Duration::from_secs(60);
    assert_eq!(v.advance(1), None);
    v.since -= minute;
    assert_eq!(v.advance(1), Some("b.webm"));
    v.since -= minute;
    assert_eq!(v.advance(1), Some("a.mp4"));
    v.files.pop();
    v.since -= minute;
    assert_eq!(v.advance(1), None);
}
fn put(c: &mut Config, scene: &str, o: &scene::Opt, v: &Value) {
    let Some(v) = o.accept(v) else { return };
    if scene == "video" && o.id == "archivo" {
        c.scenes.playlist.clear();
    }
    let own = c.scenes.options.entry(scene.into()).or_default();
    // Lo que queda como viene de fábrica no se guarda.
    if o.accept(&o.value).as_ref() == Some(&v) {
        own.remove(&o.id);
    } else {
        own.insert(o.id.clone(), v);
    }
    c.scenes.options.retain(|_, m| !m.is_empty())
}
impl Ui {
    pub fn in_walls(&self) -> bool {
        self.panel.page == Page::Backgrounds && unsafe { IsWindowVisible(self.popup) } != 0
    }
    pub fn enter_walls(&mut self) {
        self.panel.back.rest();
        self.fill_screens();
        self.ask_desk(Order::Read);
        self.panel.back.browser = stage::browser().is_some();
        self.find_scenes();
        self.open_library()
    }
    /// Al cerrar la página se sueltan las miniaturas y vuelve el aspecto guardado.
    pub fn leave_walls(&mut self) {
        if self.panel.page != Page::Backgrounds {
            return;
        }
        self.panel.back.rest();
        if self.stage.left() == Some(0) {
            self.stage.trial = None
        }
        self.tint_again()
    }
    fn open_library(&mut self) {
        let back = &mut self.panel.back;
        if back.tab == 0 && back.library.is_none() {
            let dock = self.dock as isize;
            back.library = Some(Library::open(
                &self.c.wallpapers,
                vec![self.wall.clone()],
                dock,
            ))
        }
    }
    fn ask_desk(&mut self, order: Order) {
        let dock = self.dock as isize;
        let desk = &mut self.work_on.desk;
        desk.get_or_insert_with(|| wallpaper::Desk::start(dock))
            .ask(order)
    }
    /// Otra imagen mientras se cumpla una regla. Sin imagen, vuelve la anterior.
    pub fn lend_wall(&mut self, file: Option<String>) {
        self.ask_desk(crate::rules::wall_order(file))
    }
    /// Al salir, espera un momento a que el fondo haya vuelto.
    pub fn finish_walls(&mut self) {
        if let Some(desk) = self.work_on.desk.take() {
            desk.finish()
        }
    }
    /// Pide la lista de escenas si todavía no se leyó.
    pub fn need_scenes(&mut self) {
        if self.panel.back.scenes.is_empty() {
            self.find_scenes()
        }
    }
    pub fn find_scenes(&mut self) {
        if self.work_on.scenes.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.work_on.scenes = Some(rx);
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let _ = tx.send(stage::all());
            crate::events::ready(dock)
        });
    }
    /// Pinta VEIL con la imagen que se está probando, sin guardar nada.
    pub fn tint_again(&mut self) {
        let back = &self.panel.back;
        let on = self.panel.page == Page::Backgrounds && self.c.wallpapers.colors;
        let tried = back.tried.as_ref().filter(|_| on);
        let tint = tried.and_then(|p| back.library.as_ref()?.color(p));
        if tint != back.tint {
            self.panel.back.tint = tint;
            self.recolor();
            self.repaint()
        }
    }
    /// La configuración con la que se calculan los colores.
    pub fn painted(&self) -> Option<Config> {
        let tint = self.panel.back.tint?;
        let mut c = self.c.clone();
        c.seed = themes::text(tint);
        c.wallpaper = false;
        c.accent_from = "manual".into();
        Some(c)
    }
    /// Después de dibujar se sabe qué imágenes hacen falta.
    pub fn more_images(&mut self) {
        let back = &mut self.panel.back;
        if self.panel.page != Page::Backgrounds || back.tab != 0 {
            return;
        }
        let mut seen = std::mem::take(&mut back.seen);
        if let Some(tried) = &back.tried {
            seen = vec![tried.clone()]
        }
        if let Some(lib) = back.library.as_mut().filter(|_| !seen.is_empty()) {
            lib.want(seen)
        }
    }
    fn say(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.in_walls() {
            self.panel.status = text;
            self.panel()
        } else {
            self.announce(&text)
        }
    }
    fn top_of(&mut self) {
        self.panel.scroll = 0;
        self.panel.keyboard = None;
        self.panel.status.clear()
    }
    /// Vuelve de una imagen o de una escena a la lista.
    pub fn back_to_list(&mut self) -> bool {
        let back = &mut self.panel.back;
        if back.tried.take().is_none() && back.scene.take().is_none() {
            return false;
        }
        self.top_of();
        self.tint_again();
        self.panel();
        true
    }
    pub fn wall(&mut self, w: Wall) {
        let mut c = self.c.clone();
        if matches!(
            w,
            Wall::Restore | Wall::Apply | Wall::Off | Wall::On(_) | Wall::Freeze
        ) {
            self.work_on.scan = None;
        }
        match w {
            Wall::Tab(i) => {
                let back = &mut self.panel.back;
                back.tab = i;
                back.tried = None;
                back.scene = None;
                self.top_of();
                self.open_library();
                self.tint_again();
                self.panel()
            }
            Wall::Open(i) => {
                let back = &mut self.panel.back;
                let Some(path) = back.library.as_ref().and_then(|l| l.files.get(i)) else {
                    return;
                };
                back.tried = Some(path.clone());
                back.fit = back.now.state.fit;
                self.top_of();
                self.tint_again();
                self.panel()
            }
            Wall::Screen(i) => {
                self.panel.back.screen = i;
                self.panel()
            }
            Wall::Fit(i) => {
                self.panel.back.fit = i;
                self.panel()
            }
            Wall::Apply => {
                let back = &self.panel.back;
                let Some(file) = back.tried.clone() else {
                    return;
                };
                let screens = &back.now.state.screens;
                let screen = back
                    .screen
                    .and_then(|i| screens.get(i))
                    .map(|s| s.id.clone());
                let fit = Some(back.fit);
                let (blur, dim) = (c.wallpapers.blur, c.wallpapers.dim);
                self.work_on.asked = Some(c.wallpapers.colors);
                self.ask_desk(Order::Set {
                    screen,
                    file,
                    blur,
                    dim,
                    fit,
                });
                self.say(tr!("Aplicando…"))
            }
            Wall::Restore => {
                c.scenes.playlist.clear();
                self.stage.trial = None;
                let scene = !c.scenes.active.is_empty();
                c.scenes.active.clear();
                c.wallpapers.schedule = false;
                if c != self.c {
                    self.save(c)
                }
                if self.panel.back.now.kept || !self.in_walls() {
                    self.ask_desk(Order::Restore)
                } else {
                    self.say(if scene {
                        tr!("Escena apagada")
                    } else {
                        tr!("Todavía no cambiaste el fondo desde VEIL")
                    })
                }
            }
            Wall::AddFolder => self.ask_file(Purpose::WallFolder),
            Wall::AddImages => self.ask_file(Purpose::WallImage),
            Wall::DropFolder(i) => {
                if i < c.wallpapers.folders.len() {
                    c.wallpapers.folders.remove(i);
                    self.save(c);
                    self.panel.back.library = None;
                    self.open_library();
                    self.say(tr!("Dejé de mirar esa carpeta. Tus imágenes siguen ahí."))
                }
            }
            Wall::DropImages => {
                c.wallpapers.files.clear();
                self.save(c);
                self.panel.back.library = None;
                self.open_library();
                self.say(tr!(
                    "Las saqué de la lista. Tus imágenes siguen donde estaban."
                ))
            }
            Wall::SlidesFolder => self.ask_file(Purpose::SlidesFolder),
            Wall::Slides => {
                self.scan_folder(c.wallpapers.slides, Intent::Start);
                self.say(tr!("Aplicando…"))
            }
            Wall::Freeze if c.scenes.active == "video" && !c.scenes.playlist.is_empty() => {
                self.wall(Wall::Off)
            }
            Wall::Freeze => {
                self.work_on.asked = Some(false);
                self.ask_desk(Order::Freeze)
            }
            Wall::AddMoment => self.ask_file(Purpose::Moment(None)),
            Wall::MomentFile(i) => self.ask_file(Purpose::Moment(Some(i))),
            Wall::DropMoment(i) => {
                if i < c.wallpapers.times.len() {
                    c.wallpapers.times.remove(i);
                    c.wallpapers.schedule &= !c.wallpapers.times.is_empty();
                    self.save(c)
                }
            }
            Wall::Browser => shell::launch(WEBVIEW),
            other => self.scene_order(other, c),
        }
    }
    fn scene_order(&mut self, w: Wall, mut c: Config) {
        match w {
            Wall::Scene(i) => {
                self.panel.back.scene = Some(i);
                self.top_of();
                self.panel()
            }
            Wall::On(id) => {
                if !self.panel.back.browser {
                    return self.say(tr!("Falta WebView2 para abrir escenas"));
                }
                self.stage.forgive();
                if c.scenes.place == "ask" {
                    return self.try_scene(id);
                }
                self.stage.trial = None;
                c.scenes.playlist.clear();
                c.scenes.active = id;
                self.save(c)
            }
            Wall::Off => {
                self.stage.trial = None;
                self.work_on.videos = None;
                c.scenes.playlist.clear();
                c.scenes.active.clear();
                if c == self.c {
                    return self.stage_now();
                }
                self.save(c);
                self.say(tr!("Escena apagada"))
            }
            Wall::Keep => {
                if let Some((id, _)) = self.stage.trial.take() {
                    if id == "video" {
                        if let Some(v) = &self.work_on.videos {
                            c.scenes.playlist.clone_from(&v.folder);
                            c.scenes.desktop = true;
                            c.wallpapers.schedule = false;
                        }
                    }
                    c.scenes.active = id;
                    c.scenes.place = "icons".into();
                    self.save(c)
                }
            }
            Wall::Reject => {
                self.stage.trial = None;
                self.work_on.videos = None;
                self.stage_now();
                self.say(tr!(
                    "La quité. En «Escritorio limpio» se ve sin los iconos."
                ))
            }
            Wall::Place(place) => {
                if place == "icons" && c.scenes.place != "icons" {
                    // Cada equipo es distinto: se vuelve a probar antes de dejarla ahí.
                    let id = std::mem::take(&mut c.scenes.active);
                    c.scenes.place = "ask".into();
                    self.save(c);
                    if !id.is_empty() {
                        self.try_scene(id)
                    }
                } else {
                    c.scenes.place = place.into();
                    self.save(c)
                }
            }
            Wall::Battery(v) => {
                c.scenes.battery = v.into();
                self.save(c)
            }
            Wall::Show(i) => {
                let all: Vec<_> = self.panel.screens.iter().map(|s| s.0.clone()).collect();
                let Some(id) = all.get(i) else { return };
                let on = &mut c.scenes.screens;
                if on.is_empty() {
                    on.clone_from(&all)
                }
                match on.iter().position(|s| s == id) {
                    Some(at) => {
                        on.remove(at);
                    }
                    None => on.push(id.clone()),
                }
                if !all.iter().any(|s| on.contains(s)) {
                    return self.say(tr!("Tiene que quedar en alguna pantalla"));
                }
                if all.iter().all(|s| on.contains(s)) {
                    on.clear()
                }
                self.save(c)
            }
            Wall::Window => self.look_at(false),
            Wall::Edit => self.look_at(true),
            Wall::Reveal => {
                if let Some(k) = self.panel.back.known() {
                    files::reveal(&k.dir.to_string_lossy())
                }
            }
            Wall::Delete => {
                let Some(k) = self.panel.back.known().cloned() else {
                    return;
                };
                if stage::factory(&k.scene.id) {
                    return;
                }
                self.stage.stop_looking();
                if c.scenes.active == k.scene.id {
                    c.scenes.active.clear()
                }
                c.scenes.options.remove(&k.scene.id);
                if c != self.c {
                    self.save(c)
                }
                self.stage_now();
                self.back_to_list();
                self.move_scene(move || {
                    if files::recycle(&k.dir) {
                        tr!("La mandé a la Papelera").into()
                    } else {
                        tr!("Windows no la pudo mandar a la Papelera").into()
                    }
                })
            }
            Wall::Import => self.ask_file(Purpose::SceneFolder),
            Wall::Create => match stage::create(&stage::own_folder()) {
                Ok(k) => {
                    let back = &mut self.panel.back;
                    back.scenes.push(k);
                    back.scene = Some(back.scenes.len() - 1);
                    self.top_of();
                    self.look_at(true);
                    self.say(tr!("Al guardar en el editor, la ventana se actualiza"))
                }
                Err(e) => self.say(e),
            },
            Wall::Option(id, v) => {
                let Some((s, o)) = self.panel.back.option(&id) else {
                    return;
                };
                let scene = s.id.clone();
                put(&mut c, &scene, o, &v);
                self.save(c)
            }
            Wall::Nudge(id, delta) => {
                if let Some((s, o)) = self.panel.back.option(&id) {
                    let now = c.scenes.value(&s.id, o).as_float().unwrap_or(o.min);
                    let v = Value::Float(now + o.stride() * f64::from(delta));
                    self.wall(Wall::Option(id, v))
                }
            }
            Wall::File(id) => {
                if let Some((s, o)) = self.panel.back.option(&id) {
                    let purpose = Purpose::SceneFile(s.id.clone(), id, o.kind == "video");
                    self.ask_file(purpose)
                }
            }
            _ => {}
        }
    }
    /// Arrastrar el deslizador de una opción: se ve en vivo y se guarda al soltar.
    pub fn slide_option(&mut self, i: usize, part: f32) {
        if self.panel.page == Page::Settings {
            return self.slide_widget(i, part);
        }
        let Some((id, o)) = self.panel.back.known().and_then(|k| {
            let o = k.scene.options.get(i)?;
            Some((k.scene.id.clone(), o.clone()))
        }) else {
            return;
        };
        let v = Value::Float(o.min + (o.max - o.min) * f64::from(part));
        let before = self.c.scenes.clone();
        put(&mut self.c, &id, &o, &v);
        self.tell_options(&before)
    }
    /// Le cuenta a las escenas abiertas las opciones que cambiaron.
    pub fn tell_options(&self, before: &stage::Scenes) {
        let open = self.stage.open();
        for k in &self.panel.back.scenes {
            let id = &k.scene.id;
            for o in k
                .scene
                .options
                .iter()
                .filter(|_| open.contains(&id.as_str()))
            {
                let now = self.c.scenes.value(id, o);
                if now != before.value(id, o) {
                    self.stage.option(id, &o.id, &now)
                }
            }
        }
    }
    /// La configuración cambió, por la persona, por deshacer o por fuera.
    pub fn walls_changed(&mut self, before: &Config) {
        if before.scenes != self.c.scenes {
            if self.c.scenes.active != "video"
                || self.c.scenes.playlist.is_empty()
                || self
                    .work_on
                    .videos
                    .as_ref()
                    .is_some_and(|v| v.folder != self.c.scenes.playlist)
            {
                self.work_on.videos = None;
            }
            if before.scenes.playlist != self.c.scenes.playlist {
                self.work_on.retry_video = None;
                if self.c.scenes.active == "video" && self.work_on.videos.is_none() {
                    self.stage.close("");
                }
            }
            self.tell_options(&before.scenes);
            self.stage_now()
        }
        if before.wallpapers.colors != self.c.wallpapers.colors {
            self.tint_again()
        }
    }
    /// Abre la escena en una ventana común y, si se la va a escribir, también su página.
    fn look_at(&mut self, edit: bool) {
        let Some(k) = self.panel.back.known().cloned() else {
            return;
        };
        if edit && !paths::tame() {
            let page = k.dir.join(&k.scene.entry);
            let _ = std::process::Command::new("notepad.exe").arg(page).spawn();
        }
        if !self.panel.back.browser {
            return self.say(tr!("Falta WebView2 para abrir escenas"));
        }
        let work = self.work;
        let (w, h) = (work.right - work.left, work.bottom - work.top);
        let size = [w * 3 / 5, w * 3 / 5 * 9 / 16];
        let at = if paths::isolated() {
            [-4000, 0]
        } else {
            [work.left + (w - size[0]) / 2, work.top + (h - size[1]) / 2]
        };
        let mut spec = self.spec(&k, "window");
        spec.zones = vec![([at[0], at[1], size[0], size[1]], self.scale)];
        spec.develop = edit || !stage::factory(&k.scene.id);
        self.feed();
        let options = stage::options(&self.c.scenes, &k.scene);
        self.stage.look(spec, options)
    }
    /// Quince segundos detrás de los iconos, y se saca sola si nadie dice que está bien.
    fn try_scene(&mut self, id: String) {
        // Una prueba aislada abre la escena fuera de la pantalla: no compite con nadie.
        if let Some(other) = wallpaper::other().filter(|_| !paths::isolated()) {
            self.panel.back.now.other = Some(other.clone());
            return self.say(say!(
                "«{other}» ya dibuja el escritorio: cerralo primero",
                "“{other}” is already drawing the desktop: close it first"
            ));
        }
        self.stage.trial = Some((id, Instant::now()));
        unsafe {
            SetTimer(self.dock, TICK, 1000, None);
        }
        self.stage_now()
    }
    pub fn trial_tick(&mut self) {
        let left = self.stage.left();
        if left.is_none_or(|l| l == 0) {
            unsafe {
                KillTimer(self.dock, TICK);
            }
        }
        self.stage_now();
        // La pregunta queda a la vista aunque la persona haya cerrado el panel para mirar.
        if left == Some(0) && !self.in_walls() {
            self.panel.back.tab = 1;
            self.open(Page::Backgrounds)
        }
    }
    fn spec(&self, k: &Known, place: &'static str) -> Spec {
        let c = &self.c.scenes;
        Spec {
            id: k.scene.id.clone(),
            name: k.scene.name.clone(),
            dir: k.dir.clone(),
            place,
            under: 0,
            folder: place.into(),
            zones: vec![],
            clicks: c.clicks && k.scene.may(Grant::Clicks),
            rhythm: c.spectrum && k.scene.may(Grant::Spectrum),
            quiet: !motion::allowed(&self.c),
            english: !crate::lang::spanish(),
            develop: false,
        }
    }
    /// La escena que tendría que estar abierta y dónde.
    fn wanted(&mut self) -> Option<Spec> {
        self.need_scenes();
        let trial = self.stage.trial.as_ref();
        let trying = trial.filter(|_| self.stage.left() != Some(0));
        let id = trying.map_or(&self.c.scenes.active, |t| &t.0).clone();
        if id == "video" && !self.c.scenes.playlist.is_empty() && self.work_on.videos.is_none() {
            return None;
        }
        if id.is_empty() {
            return None;
        }
        let k = self.panel.back.scenes.iter().find(|k| k.scene.id == id)?;
        if !self.c.scenes.desktop && trying.is_none() {
            return None;
        }
        let place = match self.c.scenes.place.as_str() {
            // Una prueba aislada la abre fuera de la pantalla.
            _ if paths::isolated() => "over",
            _ if trying.is_some() => "icons",
            "icons" => "icons",
            "bottom" => "bottom",
            _ => return None,
        };
        let mut spec = self.spec(k, place);
        let chosen = &self.c.scenes.screens;
        let mut screens = displays();
        let on = |id| chosen.contains(&monitor_key(id));
        if !chosen.is_empty() && screens.iter().any(|d| on(d.id)) {
            screens.retain(|d| on(d.id))
        }
        spec.zones = screens
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let r = d.bounds;
                let area = [r.left, r.top, r.right - r.left, r.bottom - r.top];
                // Del mismo tamaño, para que lo que se mide sirva.
                let away = [-12000, 9000 * i as i32, area[2], area[3]];
                (if place == "over" { away } else { area }, d.scale)
            })
            .collect();
        Some(spec)
    }
    fn situation(&self, spec: &Spec) -> Situation {
        let mut s = stage::power();
        let windows: Vec<_> = self
            .apps
            .iter()
            .flat_map(|a| &a.windows)
            .filter_map(|w| Some((w.id.hwnd, shell::frame(w.id)?)))
            .collect();
        let frames: Vec<_> = windows.iter().map(|w| w.1).collect();
        let screens = displays();
        // El área útil: la barra de Windows y la de VEIL ya tapan el resto.
        let work = |area: &[i32; 4]| {
            let inside = |r: &RECT| (r.left, r.top) == (area[0], area[1]);
            let d = screens.iter().find(|d| inside(&d.bounds));
            d.map_or(*area, |d| {
                let r = d.work;
                [r.left, r.top, r.right - r.left, r.bottom - r.top]
            })
        };
        s.covered = spec
            .zones
            .iter()
            .map(|z| self.rest.open() || stage::cover(work(&z.0), &frames) > 0.95)
            .collect();
        let front = active();
        s.full |= windows.iter().any(|(h, r)| {
            let same =
                |b: &RECT| (b.left, b.top, b.right, b.bottom) == (r.left, r.top, r.right, r.bottom);
            *h == front && screens.iter().any(|d| same(&d.bounds))
        });
        s
    }
    /// Alguna escena abierta puede recibir esto.
    pub fn stage_may(&self, g: Grant) -> bool {
        let open = self.stage.open();
        let list = self.panel.back.scenes.iter();
        list.filter(|k| open.contains(&k.scene.id.as_str()))
            .any(|k| k.scene.may(g))
    }
    /// Tema, música y sistema. Lo que no cambió no se vuelve a mandar.
    fn feed(&mut self) {
        let dark = self.c.dark();
        self.stage.theme(&self.t, dark);
        if self.stage_may(Grant::Media) {
            self.stage.music(self.media.select(&self.c))
        }
        if self.stage_may(Grant::System) {
            let s = &self.panel.system;
            self.stage.system(s.cpu, s.memory, stage::battery())
        }
    }
    pub fn stage_tick(&mut self) {
        if self.stage.due() {
            self.stage_now()
        }
    }
    /// Abre, detiene o cierra la escena según lo que se ve ahora.
    pub fn stage_now(&mut self) {
        // Con la sesión bloqueada o la pantalla apagada no hay nada que mostrar.
        if self.sleep_mask != 0 {
            return;
        }
        let spec = self.wanted();
        if spec.is_none() && !self.stage.running() {
            return self.show_stage();
        }
        let icons = spec.as_ref().is_some_and(|s| s.place == "icons");
        if icons && !self.compat.good(Part::Scenes) {
            self.stage
                .close(tr!("Windows cambió el escritorio: queda el fondo fijo"));
            return self.show_stage();
        }
        let blocked = spec
            .as_ref()
            .filter(|_| icons && !self.stage.running())
            .and_then(|_| wallpaper::other());
        if let Some(other) = blocked {
            self.stage.close(&say!(
                "«{other}» ya dibuja el escritorio",
                "“{other}” is already drawing the desktop"
            ));
            return self.show_stage();
        }
        let situation = spec.as_ref().map(|s| self.situation(s)).unwrap_or_default();
        let wanted = spec.and_then(|s| {
            let k = self.panel.back.scenes.iter().find(|k| k.scene.id == s.id)?;
            let mut options = stage::options(&self.c.scenes, &k.scene);
            if s.id == "video" {
                if let Some(v) = &self.work_on.videos {
                    if let Some(i) = k.scene.options.iter().position(|o| o.id == "archivo") {
                        options[i] =
                            stage::option("archivo", &Value::String(v.files[v.index].clone()));
                    }
                }
            }
            Some((s, options))
        });
        self.stage
            .settle(wanted, &situation, &self.c.scenes.battery);
        self.feed();
        self.show_stage()
    }
    /// Pasa a la página lo que hay que mostrar de la escena.
    fn show_stage(&mut self) {
        let back = &mut self.panel.back;
        let left = self.stage.left();
        if back.why == self.stage.why && back.used == self.stage.used && back.trial == left {
            return;
        }
        back.why.clone_from(&self.stage.why);
        back.used.clone_from(&self.stage.used);
        back.trial = left;
        if self.in_walls() && self.panel.back.tab == 1 && self.sliding.is_none() {
            self.panel()
        }
    }
    fn scan_folder(&mut self, folder: String, intent: Intent) {
        let (tx, rx) = channel();
        self.work_on.scan = Some(rx);
        let dock = self.dock as isize;
        let shuffled = self.c.wallpapers.shuffle;
        std::thread::spawn(move || {
            let files = library::videos(Path::new(&folder), shuffled);
            let photos = files.is_empty()
                && intent != Intent::Resume
                && !library::album(Path::new(&folder)).is_empty();
            if tx
                .send(Scan {
                    photos,
                    folder,
                    intent,
                    files,
                })
                .is_ok()
            {
                crate::events::ready(dock)
            }
        });
    }
    fn scanned(&mut self, scan: Scan) {
        let Scan {
            photos,
            folder,
            files,
            intent,
        } = scan;
        let mut c = self.c.clone();
        if intent == Intent::Resume {
            if c.scenes.active != "video" || c.scenes.playlist != folder {
                return;
            }
        } else if folder != c.wallpapers.slides {
            return;
        }
        let n = files.len();
        if files.is_empty() && !photos {
            if intent == Intent::Resume {
                self.work_on.retry_video = Some(Instant::now());
            }
            return self.say(tr!("No hay fotos ni videos MP4, M4V o WebM"));
        }
        if intent == Intent::Inspect {
            if n > 0 {
                self.say(say!(
                    "Videos: {n} · Elegí Empezar",
                    "Videos: {n} · Choose Start"
                ))
            }
            return;
        }
        if files.is_empty() {
            self.work_on.asked = Some(false);
            self.ask_desk(Order::Slides {
                folder,
                minutes: c.wallpapers.minutes,
                shuffle: c.wallpapers.shuffle,
            });
            return;
        }
        if !self.panel.back.browser {
            return self.say(tr!("Falta WebView2 para abrir escenas"));
        }
        self.stage.forgive();
        self.stage.video(&files[0]);
        self.work_on.videos = Some(Playlist {
            folder: folder.clone(),
            files,
            index: 0,
            since: Instant::now(),
        });
        if c.scenes.place == "ask" && intent == Intent::Start {
            self.panel.back.tab = 1;
            self.panel.back.scene = None;
            self.top_of();
            self.try_scene("video".into());
            if self.stage.trial.is_none() {
                self.work_on.videos = None;
            }
            return;
        }
        c.scenes.active = "video".into();
        c.scenes.playlist = folder;
        c.scenes.desktop = true;
        c.wallpapers.schedule = false;
        if c != self.c {
            self.save(c)
        } else {
            self.stage_now()
        }
        if intent == Intent::Start {
            self.say(say!(
                "Videos en la presentación: {n}",
                "Videos in slideshow: {n}"
            ))
        }
    }
    /// Con el horario encendido, pone la imagen que corresponde a esta hora.
    pub fn moment_tick(&mut self) {
        let s = &self.c.scenes;
        if s.desktop && s.active == "video" && !s.playlist.is_empty() && self.stage.trial.is_none()
        {
            if let Some(v) = &mut self.work_on.videos {
                if let Some(next) = v.advance(self.c.wallpapers.minutes) {
                    self.stage.video(next)
                }
            } else if self.work_on.scan.is_none()
                && self.panel.back.browser
                && self
                    .work_on
                    .retry_video
                    .is_none_or(|t| t.elapsed().as_secs() >= 60)
            {
                self.scan_folder(s.playlist.clone(), Intent::Resume)
            }
        }
        let w = &self.c.wallpapers;
        let due = w.due(ambient::now()).filter(|_| w.schedule);
        let key = due.map(|m| format!("{}|{}|{}|{}", m.at, m.file, w.blur, w.dim));
        if key == self.work_on.moment {
            return;
        }
        let order = due.map(|m| Order::Set {
            screen: None,
            file: m.file.clone(),
            blur: w.blur,
            dim: w.dim,
            fit: None,
        });
        self.work_on.moment = key;
        if let Some(order) = order {
            self.ask_desk(order)
        }
    }
    /// Lo que llegó de los hilos. Devuelve si hay que volver a dibujar el panel.
    pub fn walls_ready(&mut self) -> bool {
        let mut dirty = false;
        if let Some(scan) = self.work_on.scan.as_ref().and_then(|r| r.try_recv().ok()) {
            self.work_on.scan = None;
            self.scanned(scan);
            dirty = true;
        }
        if let Some(list) = self.work_on.scenes.as_ref().and_then(|r| r.try_recv().ok()) {
            self.work_on.scenes = None;
            // La que se está mirando sigue siendo la misma aunque cambie de lugar.
            let id = self.panel.back.known().map(|k| k.scene.id.clone());
            let back = &mut self.panel.back;
            back.scene = id.and_then(|id| list.iter().position(|k| k.scene.id == id));
            let lost = !self.c.scenes.active.is_empty()
                && !list.iter().any(|k| k.scene.id == self.c.scenes.active);
            back.scenes = list;
            if lost {
                self.stage.close(tr!("Falta la carpeta de esta escena"))
            } else {
                self.stage_now()
            }
            dirty = true
        }
        if let Some(done) = self.work_on.moving.as_ref().and_then(|r| r.try_recv().ok()) {
            self.work_on.moving = None;
            self.find_scenes();
            self.panel.status = done;
            dirty = true
        }
        if let Some(answer) = self.work_on.desk.as_ref().and_then(|d| d.answer()) {
            self.wall_answer(answer);
            dirty = true
        }
        let library = self.panel.back.library.as_mut();
        if library.is_some_and(Library::settle) {
            self.tint_again();
            dirty = true
        }
        let (changed, notice) = self.stage.listen();
        if changed {
            self.show_stage()
        }
        if let Some(text) = notice {
            self.say(text)
        }
        dirty && self.in_walls()
    }
    fn wall_answer(&mut self, answer: wallpaper::Answer) {
        let done = answer.done.clone();
        self.panel.back.now = answer;
        let Some(done) = done else { return };
        let asked = self.work_on.asked.take();
        match done {
            Ok(text) => {
                let mut c = self.c.clone();
                if asked == Some(true) {
                    if c.theme.is_empty() {
                        c.wallpaper = true
                    } else {
                        c.accent_from = "wallpaper".into()
                    }
                }
                if asked.is_some() {
                    if !c.scenes.playlist.is_empty() {
                        c.scenes.playlist.clear();
                        c.scenes.active.clear();
                    }
                    // Elegir a mano le gana al horario.
                    c.wallpapers.schedule = false;
                    self.panel.back.tried = None
                }
                if c != self.c {
                    self.save(c)
                }
                // Lee el fondo nuevo antes de soltar el color de prueba: así no hay un salto.
                self.wall = draw::wallpaper();
                if asked.is_some() {
                    self.panel.back.tint = None
                }
                self.recolor();
                self.repaint();
                if self.in_walls() {
                    if asked.is_some() {
                        self.panel.scroll = 0
                    }
                    self.panel.status = text
                }
            }
            Err(e) => self.say(e),
        }
    }
    /// Lo elegido en un diálogo que se abrió desde Fondos.
    pub fn wall_file(&mut self, purpose: Purpose, path: &Path) {
        let text = path.to_string_lossy().into_owned();
        let mut c = self.c.clone();
        let w = &mut c.wallpapers;
        let mut status = String::new();
        let (mut tab, mut scene) = (0, None);
        match purpose {
            Purpose::WallFolder if !w.folders.contains(&text) => w.folders.push(text),
            Purpose::WallImage => {
                if !library::image(path) {
                    status = tr!("Ese archivo no es una imagen").into()
                } else if !w.files.contains(&text) {
                    w.files.insert(0, text)
                }
            }
            Purpose::SceneFolder if !path.join("escena.toml").is_file() => {
                tab = 2;
                self.scan_folder(text.clone(), Intent::Inspect);
                w.slides = text
            }
            Purpose::SlidesFolder => {
                tab = 2;
                self.scan_folder(text.clone(), Intent::Inspect);
                w.slides = text
            }
            Purpose::Moment(at) => {
                tab = 2;
                let free = w.times.len() < library::MOMENTS;
                let next = stage::next_hour(&w.times);
                if let Some(m) = at.and_then(|i| w.times.get_mut(i)) {
                    m.file = text
                } else if at.is_none() && free {
                    w.times.push(Moment {
                        at: next,
                        file: text,
                    });
                    w.schedule = true
                }
            }
            Purpose::SceneFolder => {
                tab = 1;
                status = tr!("Copiando la escena…").into();
                self.bring(path)
            }
            Purpose::SceneFile(id, option, _) => {
                tab = 1;
                let list = &self.panel.back.scenes;
                scene = list.iter().position(|k| k.scene.id == id);
                if let Some(o) = scene.and_then(|i| {
                    let mut all = list[i].scene.options.iter();
                    all.find(|o| o.id == option)
                }) {
                    put(&mut c, &id, o, &Value::String(text))
                }
            }
            _ => {}
        }
        if c != self.c {
            self.save(c)
        }
        self.panel.back.tab = tab;
        self.open(Page::Backgrounds);
        self.panel.back.scene = scene;
        self.panel.status = status;
        self.panel()
    }
    /// Copiar o borrar una carpeta puede tardar: va en otro hilo.
    fn move_scene(&mut self, work: impl FnOnce() -> String + Send + 'static) {
        let (tx, rx) = channel();
        self.work_on.moving = Some(rx);
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let _ = tx.send(work());
            crate::events::ready(dock)
        });
    }
    fn bring(&mut self, from: &Path) {
        let from = from.to_owned();
        self.move_scene(move || {
            // La que tenía el mismo identificador puede ser trabajo de la persona: a la Papelera.
            let done = scene::import(
                &from,
                &stage::own_folder(),
                &stage::reserved(),
                files::recycle,
            );
            match done {
                Ok(s) => say!(
                    "«{}» ya está entre tus escenas",
                    "“{}” is already one of your scenes",
                    s.name
                ),
                Err(e) => e,
            }
        })
    }
    /// Datos inventados para dibujar la página sin mirar el equipo.
    pub fn sample_walls(&mut self) {
        let shades = [
            [0x2b3a67, 0xf2a65a],
            [0x1b4332, 0x95d5b2],
            [0x5f0f40, 0xfb8b24],
            [0x22223b, 0x9a8c98],
            [0x003049, 0xd62828],
            [0x264653, 0xe9c46a],
            [0x10002b, 0xc77dff],
        ];
        let shots = shades.iter().enumerate().map(|(i, [a, b])| {
            let shot = Shot::sample(0xff000000 | a, 0xff000000 | b, i as f32 * 37.);
            (format!(r"C:\Imágenes\Paisaje {}.jpg", i + 1), shot)
        });
        let back = &mut self.panel.back;
        back.library = Some(Library::sample(shots.collect()));
        back.scenes = stage::all();
        back.now.state = wallpaper::State {
            fit: 4,
            screens: (1..=2)
                .map(|i| wallpaper::Screen {
                    id: i.to_string(),
                    file: r"C:\Imágenes\Paisaje 2.jpg".into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        back.now.kept = true
    }
}
#[test]
fn options_keep_only_changes() {
    let s = scene::Scene::parse(include_str!("../assets/escenas/lluvia/escena.toml")).unwrap();
    let o = s.options.iter().find(|o| o.id == "fuerza").unwrap();
    let mut c = Config::factory();
    put(&mut c, &s.id, o, &Value::Integer(500));
    assert_eq!(c.scenes.value(&s.id, o).as_float(), Some(o.max));
    let back = Config::parse(&toml::to_string(&c).unwrap()).unwrap();
    assert_eq!(back, c);
    // Un valor que la escena no admite no llega a la configuración.
    put(&mut c, &s.id, o, &Value::String("mucho".into()));
    assert_eq!(back, c);
    put(&mut c, &s.id, o, &o.value);
    assert_eq!(c, Config::factory());
}
