//! Une la página Fondos con el fondo de Windows, la biblioteca de imágenes y la escena.
use crate::{
    active, adopt, ambient,
    compat::Part,
    dialogs::Purpose,
    displays, draw, files, films,
    library::{self, Library, Moment, Shot},
    monitor_key, motion,
    panel::{Page, Wall, FILMS},
    paths,
    scene::{self, Grant, Miss, Reach},
    shell,
    stage::{self, Known, Scenes, Situation, Spec, VIDEO},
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
    desk: Option<wallpaper::Desk>,
    scenes: Option<std::sync::mpsc::Receiver<Vec<Known>>>,
    /// Una escena que se copia o se borra.
    moving: Option<std::sync::mpsc::Receiver<Moved>>,
    /// La que se acaba de agregar: se muestra en cuanto aparezca en la lista.
    added: Option<String>,
    /// Y se pone de fondo apenas está.
    wear: bool,
    /// La persona pidió este cambio. Con `true`, VEIL pasa a usar los colores de la imagen.
    asked: Option<bool>,
    /// Lo que se está aplicando se tiene que ver: la escena o el video que lo tapa se apaga.
    over: bool,
    /// Momento del día ya aplicado.
    moment: Option<String>,
}
/// Cómo terminó: qué decirle a la persona y, si es una nueva, cuál es y qué le falta.
struct Moved {
    text: String,
    added: Option<(String, Vec<Miss>)>,
}
/// Para qué se mira qué trae una carpeta.
#[derive(Clone, Copy, PartialEq)]
enum Intent {
    /// Recién elegida para la presentación.
    Inspect,
    Start,
    /// Recién agregada a las imágenes.
    Images,
}
struct Scan {
    folder: String,
    intent: Intent,
    photos: bool,
    videos: usize,
}
/// De dónde salen los videos: lo que agregó la persona, la carpeta de la presentación y lo que ya
/// se está pasando.
pub fn sources(c: &Config) -> Vec<String> {
    let mut out: Vec<String> = c.scenes.videos.clone();
    out.push(c.wallpapers.slides.clone());
    out.extend(
        films::folders(&c.scenes.playlist)
            .iter()
            .map(|f| f.to_string()),
    );
    // Uno elegido de otro lado también tiene que verse en la lista.
    if !out.iter().any(|f| films::inside(chosen(c), f)) {
        out.push(chosen(c).into())
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| !f.is_empty() && seen.insert(f.to_lowercase()));
    out
}
/// El video elegido, aunque ahora se estén pasando todos.
pub fn chosen(c: &Config) -> &str {
    let own = c.scenes.options.get(VIDEO).and_then(|m| m.get("archivo"));
    own.and_then(Value::as_str).unwrap_or("")
}
#[test]
fn where_videos_come_from() {
    let mut c = Config::factory();
    assert!(sources(&c).is_empty());
    c.scenes.videos = vec![r"C:\Clips".into()];
    c.wallpapers.slides = r"D:\Fondos".into();
    // La tanda guarda carpetas que ya estaban, y un video suelto se suma una vez.
    c.scenes.playlist = films::tape(&[r"c:\clips".into(), r"D:\Fondos".into()]);
    let one = [("archivo".to_string(), Value::String(r"E:\uno.mp4".into()))];
    c.scenes.options.insert(VIDEO.into(), one.into());
    assert_eq!(sources(&c), [r"C:\Clips", r"D:\Fondos", r"E:\uno.mp4"]);
    assert_eq!(chosen(&c), r"E:\uno.mp4");
}
fn put(c: &mut Config, scene: &str, o: &scene::Opt, v: &Value) {
    let Some(v) = o.accept(v) else { return };
    if scene == VIDEO && o.id == "archivo" {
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
        self.on_page(Page::Backgrounds)
    }
    pub fn enter_walls(&mut self) {
        self.panel.back.rest();
        self.fill_screens();
        self.ask_desk(Order::Read);
        self.panel.back.browser = stage::browser().is_some();
        self.find_scenes();
        self.open_library();
        self.open_films()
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
    /// La lista de videos. Se arma al entrar aunque se mire otra pestaña: es la que permite ofrecerlos.
    fn open_films(&mut self) {
        let from = sources(&self.c);
        let back = &mut self.panel.back;
        if back.films.is_some() && back.films_from == from {
            return;
        }
        let mut films = Library::films(from.clone(), self.dock as isize);
        // Mientras se vuelve a mirar queda lo que ya se veía.
        if let Some(old) = back.films.take() {
            (films.files, films.shots) = (old.files, old.shots)
        }
        (back.films, back.films_from) = (Some(films), from)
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
        let on = self.page_at(true) == Page::Backgrounds && self.c.wallpapers.colors;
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
        if self.panel.page != Page::Backgrounds {
            return;
        }
        if back.tab == FILMS {
            let seen = std::mem::take(&mut back.seen);
            if let Some(films) = back.films.as_mut().filter(|_| !seen.is_empty()) {
                films.want(seen)
            }
            return;
        }
        if back.tab != 0 {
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
            self.on(true, |ui| {
                ui.panel.status = text;
                ui.panel()
            })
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
                (self.work_on.asked, self.work_on.over) = (Some(c.wallpapers.colors), true);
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
                        tr!("Listo: se ve tu fondo de siempre")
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
            Wall::Film(_)
            | Wall::Reel(_)
            | Wall::Next
            | Wall::Tune
            | Wall::AddFilms(_)
            | Wall::DropFilms(_)
            | Wall::DropLoose => self.film_order(w, c),
            other => self.scene_order(other, c),
        }
    }
    /// Enciende lo que quedó elegido en `c`. Un video se comporta como una imagen: queda puesto.
    fn film_on(&mut self, mut c: Config, text: String) {
        if let Some(other) = wallpaper::other().filter(|_| !paths::isolated()) {
            self.panel.back.now.other = Some(other.clone());
            return self.say(say!(
                "«{other}» ya dibuja el escritorio: cerralo primero",
                "“{other}” is already drawing the desktop: close it first"
            ));
        }
        self.stage.forgive();
        self.stage.trial = None;
        c.scenes.active = VIDEO.into();
        c.scenes.desktop = true;
        c.wallpapers.schedule = false;
        if c == self.c {
            self.stage_now()
        } else {
            self.save(c)
        }
        if !text.is_empty() {
            self.say(text)
        }
    }
    fn film_order(&mut self, w: Wall, mut c: Config) {
        match w {
            Wall::Film(i) => {
                let films = self.panel.back.films.as_ref();
                let Some(file) = films.and_then(|l| l.files.get(i)).cloned() else {
                    return;
                };
                let name = films::name(&file);
                self.set_film(&mut c, "archivo", Value::String(file));
                c.scenes.playlist.clear();
                self.film_on(
                    c,
                    say!("«{name}» quedó de fondo", "“{name}” is now your wallpaper"),
                )
            }
            Wall::Reel(true) => {
                let folders = sources(&c);
                if folders.is_empty() {
                    return self.wall(Wall::AddFilms(true));
                }
                // La primera vez toma los minutos y el orden que ya tenía la presentación.
                let own = c.scenes.options.get(VIDEO);
                let new = |id: &str| own.is_none_or(|m| !m.contains_key(id));
                if !c.wallpapers.slides.is_empty() && new("minutos") && new("azar") {
                    let (n, mixed) = (c.wallpapers.minutes, c.wallpapers.shuffle);
                    self.set_film(&mut c, "minutos", Value::Float(f64::from(n)));
                    self.set_film(&mut c, "azar", Value::Boolean(mixed))
                }
                c.scenes.playlist = films::tape(&folders);
                self.film_on(c, tr!("Se pasan todos, de a uno").into())
            }
            Wall::Reel(false) => {
                // Se queda con el que se está viendo.
                let file = self.stage.clip.as_ref().map(|c| c.file.clone());
                if let Some(file) = file {
                    self.set_film(&mut c, "archivo", Value::String(file))
                }
                c.scenes.playlist.clear();
                self.save(c)
            }
            Wall::Next => self.stage.next(),
            Wall::Tune => {
                self.panel.back.tune = !self.panel.back.tune;
                self.panel()
            }
            Wall::AddFilms(folder) => self.ask_file(Purpose::Videos(folder)),
            Wall::DropFilms(i) => {
                if i < c.scenes.videos.len() {
                    c.scenes.videos.remove(i);
                    self.drop_films(c, tr!("Dejé de mirar esa carpeta. Tus videos siguen ahí."))
                }
            }
            Wall::DropLoose => {
                c.scenes.videos.retain(|f| !films::video(Path::new(f)));
                self.drop_films(
                    c,
                    tr!("Los saqué de la lista. Tus videos siguen donde estaban."),
                )
            }
            _ => {}
        }
    }
    fn set_film(&self, c: &mut Config, id: &str, v: Value) {
        let list = &self.panel.back.scenes;
        let k = list.iter().find(|k| k.scene.id == VIDEO);
        if let Some(o) = k.and_then(|k| k.scene.options.iter().find(|o| o.id == id)) {
            put(c, VIDEO, o, &v)
        }
    }
    /// Una carpeta sale también de la tanda que se está pasando.
    fn drop_films(&mut self, mut c: Config, text: &str) {
        if !c.scenes.playlist.is_empty() {
            let mut left = c.scenes.videos.clone();
            left.push(c.wallpapers.slides.clone());
            left.retain(|f| !f.is_empty());
            c.scenes.playlist = films::tape(&left);
            if left.is_empty() && c.scenes.film() && chosen(&c).is_empty() {
                c.scenes.active.clear()
            }
        }
        self.save(c);
        self.open_films();
        self.say(text)
    }
    fn scene_order(&mut self, w: Wall, mut c: Config) {
        match w {
            // Los videos tienen su propia pestaña.
            Wall::Scene(i) if self.panel.back.is_film(i) => self.wall(Wall::Tab(FILMS)),
            Wall::Scene(i) => {
                self.panel.back.scene = Some(i);
                self.top_of();
                self.panel()
            }
            Wall::On(id) if id == VIDEO => {
                if c.scenes.playlist.is_empty() && chosen(&c).is_empty() {
                    return self.wall(Wall::Tab(FILMS));
                }
                self.film_on(c, String::new())
            }
            Wall::On(id) => {
                if !self.panel.back.browser {
                    return self.say(tr!("Falta WebView2 para abrir escenas"));
                }
                self.stage.forgive();
                // Las de VEIL ya están probadas. Una ajena puede tapar los iconos o trabarse.
                if c.scenes.place == "ask" && !stage::factory(&id) {
                    return self.try_scene(id);
                }
                self.stage.trial = None;
                c.scenes.active = id;
                c.scenes.desktop = true;
                self.save(c)
            }
            Wall::Off => {
                self.stage.trial = None;
                let film = c.scenes.film();
                c.scenes.active.clear();
                if c == self.c {
                    return self.stage_now();
                }
                self.save(c);
                self.say(if film {
                    tr!("Video apagado: se ve tu fondo de siempre")
                } else {
                    tr!("Escena apagada")
                })
            }
            Wall::Keep => {
                if let Some((id, _)) = self.stage.trial.take() {
                    c.scenes.active = id;
                    c.scenes.place = "icons".into();
                    self.save(c)
                }
            }
            Wall::Reject => {
                self.stage.trial = None;
                self.stage_now();
                self.say(tr!(
                    "La quité. En «Escritorio limpio» se ve sin los iconos."
                ))
            }
            Wall::Place(place) => {
                let own = c.scenes.active.is_empty() || stage::factory(&c.scenes.active);
                if place == "icons" && c.scenes.place != "icons" && !own {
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
                c.scenes.forget(&k.scene.id);
                self.stage.missing.remove(&k.scene.id);
                if c != self.c {
                    self.save(c)
                }
                self.stage_now();
                self.back_to_list();
                self.move_scene(move || Moved {
                    text: if files::recycle(&k.dir) {
                        tr!("La mandé a la Papelera").into()
                    } else {
                        tr!("Windows no la pudo mandar a la Papelera").into()
                    },
                    added: None,
                })
            }
            Wall::AddHtml(folder) => self.ask_file(Purpose::SceneHtml(folder)),
            Wall::Reach(r) => {
                if let Some(k) = self.panel.back.known() {
                    c.scenes.set_reach(&k.scene, r);
                    self.save(c)
                }
            }
            Wall::Beyond => {
                if let Some(k) = self.panel.back.known() {
                    c.scenes.flip_far(&k.scene.id);
                    self.save(c)
                }
            }
            Wall::Clicks => {
                let mut list = self.panel.back.scenes.iter();
                let on = list.find(|k| k.scene.id == c.scenes.active);
                let Some(k) = on.filter(|k| Scenes::most(&k.scene) == Reach::Clicks) else {
                    return self.say(tr!("El fondo de ahora no usa los clics"));
                };
                let clicks = c.scenes.reach(&k.scene) != Reach::Clicks;
                let to = if clicks { Reach::Clicks } else { Reach::Mouse };
                c.scenes.set_reach(&k.scene, to);
                self.save(c);
                self.say(if clicks {
                    tr!("La escena recibe los clics")
                } else {
                    tr!("La escena ya no recibe los clics")
                })
            }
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
            let (id, s, now) = (&k.scene.id, &k.scene, &self.c.scenes);
            if (now.reach(s), now.far(s)) != (before.reach(s), before.far(s)) {
                self.stage.reach(id, now, s)
            }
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
            if before.scenes.playlist != self.c.scenes.playlist {
                self.stage.tape(&self.c.scenes)
            }
            self.tell_options(&before.scenes);
            self.stage_now()
        }
        if self.in_walls() && sources(before) != sources(&self.c) {
            self.open_films()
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
        let mut spec = self.spec(&k, "window");
        spec.zones = vec![(self.stall(), self.scale)];
        spec.develop = edit || !stage::factory(&k.scene.id);
        self.feed();
        let options = stage::options(&self.c.scenes, &k.scene);
        self.stage.look(spec, options)
    }
    /// Dónde se abre una ventana suelta.
    fn stall(&self) -> [i32; 4] {
        let work = self.work;
        let (w, h) = (work.right - work.left, work.bottom - work.top);
        let size = [w * 3 / 5, w * 3 / 5 * 9 / 16];
        let at = if paths::isolated() {
            [-4000, 0]
        } else {
            [work.left + (w - size[0]) / 2, work.top + (h - size[1]) / 2]
        };
        [at[0], at[1], size[0], size[1]]
    }
    /// Una página que escribió el asistente, en su ventana: sin internet, pero con teclado.
    pub fn see_page(&mut self, html: &str) {
        self.need_scenes();
        if !self.panel.back.browser {
            return self.say(tr!("Falta WebView2 para abrir escenas"));
        }
        let dir = paths::root().join("cache").join("pagina");
        let scene = match adopt::draft(html, &dir) {
            Ok(s) => s,
            Err(text) => return self.say(text),
        };
        let k = Known { scene, dir };
        let mut spec = self.spec(&k, "window");
        spec.zones = vec![(self.stall(), self.scale)];
        (spec.keys, spec.quiet, spec.rhythm) = (true, false, false);
        self.stage.missing.remove(&k.scene.id);
        self.stage
            .look(spec, vec![stage::reached(Reach::Clicks, false)])
    }
    /// La misma página, entre las escenas de la persona y puesta de fondo.
    pub fn wear_page(&mut self, html: &str) {
        self.need_scenes();
        if !self.panel.back.browser {
            return self.say(tr!("Falta WebView2 para abrir escenas"));
        }
        if self.work_on.moving.is_some() {
            return self.say(tr!("Esperá a que termine la anterior"));
        }
        // El nombre del archivo es el de la escena si la página no dice otro.
        let name = crate::lang::pick("Página del asistente", "Page from the assistant");
        let dir = paths::root().join("cache").join("fondo");
        let page = dir.join(format!("{name}.html"));
        let wrote = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&page, html));
        if let Err(e) = wrote {
            return self.say(scene::uncopied(e));
        }
        self.work_on.wear = true;
        self.say(tr!("Copiando la página y sacándole una foto…"));
        self.bring(&page)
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
        // La pregunta queda a la vista aunque la persona haya cerrado la ventana para mirar.
        if left == Some(0) && !(self.in_walls() && self.window_on()) {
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
            rhythm: c.spectrum && k.scene.may(Grant::Spectrum),
            quiet: !motion::allowed(&self.c),
            english: !crate::lang::spanish(),
            develop: self.stage.probe,
            keys: false,
        }
    }
    /// La escena que tendría que estar abierta y dónde.
    fn wanted(&mut self) -> Option<Spec> {
        self.need_scenes();
        let trial = self.stage.trial.as_ref();
        let trying = trial.filter(|_| self.stage.left() != Some(0));
        let id = trying.map_or(&self.c.scenes.active, |t| &t.0).clone();
        if id.is_empty() {
            return None;
        }
        // Encendido sin nada elegido: abrir una ventana negra sería peor que dejar el fondo.
        if id == VIDEO && self.c.scenes.playlist.is_empty() && chosen(&self.c).is_empty() {
            return None;
        }
        let k = self.panel.back.scenes.iter().find(|k| k.scene.id == id)?;
        if !self.c.scenes.desktop && trying.is_none() {
            return None;
        }
        let place = match self.c.scenes.place.as_str() {
            // Una prueba aislada la abre fuera de la pantalla.
            _ if paths::isolated() && !crate::measure::on_screen() => "over",
            _ if trying.is_some() => "icons",
            "icons" => "icons",
            "ask" if stage::factory(&id) => "icons",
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
        if icons
            && !self.stage.running()
            && !paths::isolated()
            && self.stage.early(crate::compat::desk().1)
        {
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
            Some((s, stage::options(&self.c.scenes, &k.scene)))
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
        let same = back.why == self.stage.why
            && back.used == self.stage.used
            && back.clip == self.stage.clip
            && back.skips == self.stage.skips
            && back.missing == self.stage.missing;
        if same && back.trial == left {
            return;
        }
        back.why.clone_from(&self.stage.why);
        back.used.clone_from(&self.stage.used);
        back.clip.clone_from(&self.stage.clip);
        if let Some(clip) = &back.clip {
            back.last = Some(clip.file.clone())
        }
        back.skips.clone_from(&self.stage.skips);
        back.missing.clone_from(&self.stage.missing);
        back.stuck = self.stage.broken(VIDEO);
        back.asked = self.stage.trial.as_ref().map(|t| t.0.clone());
        back.trial = left;
        let shown = [1, FILMS].contains(&self.panel.back.tab);
        if self.in_walls() && shown && self.sliding.is_none() {
            self.panel()
        }
    }
    fn scan_folder(&mut self, folder: String, intent: Intent) {
        let (tx, rx) = channel();
        self.work_on.scan = Some(rx);
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let videos = films::videos(&[&folder]).len();
            let photos = !library::album(Path::new(&folder)).is_empty();
            let found = Scan {
                folder,
                intent,
                photos,
                videos,
            };
            if tx.send(found).is_ok() {
                crate::events::ready(dock)
            }
        });
    }
    /// Una carpeta se usa para lo que trae: las fotos las alterna Windows y los videos, VEIL.
    fn scanned(&mut self, scan: Scan) {
        let Scan {
            folder,
            intent,
            photos,
            videos: n,
        } = scan;
        let mut c = self.c.clone();
        if intent == Intent::Images {
            if photos || n == 0 || !c.wallpapers.folders.contains(&folder) {
                return;
            }
            c.wallpapers.folders.retain(|f| *f != folder);
            if !c.scenes.videos.contains(&folder) {
                c.scenes.videos.push(folder)
            }
            self.save(c);
            self.panel.back.library = None;
            self.wall(Wall::Tab(FILMS));
            return self.say(tr!("Esa carpeta trae videos: la sumé acá"));
        }
        if folder != c.wallpapers.slides {
            return;
        }
        match (photos, n) {
            (false, 0) => self.say(tr!("En esa carpeta no hay fotos ni videos")),
            (false, _) => {
                self.wall(Wall::Tab(FILMS));
                if intent == Intent::Start {
                    return self.wall(Wall::Reel(true));
                }
                self.say(tr!("Esa carpeta trae videos: elegí uno o pasalos todos"))
            }
            (true, _) if intent == Intent::Start => {
                (self.work_on.asked, self.work_on.over) = (Some(false), true);
                self.ask_desk(Order::Slides {
                    folder,
                    minutes: c.wallpapers.minutes,
                    shuffle: c.wallpapers.shuffle,
                })
            }
            (true, 0) => {}
            (true, _) => self.say(tr!("Trae fotos y videos: los videos están en su pestaña")),
        }
    }
    /// Con el horario encendido, pone la imagen que corresponde a esta hora.
    pub fn moment_tick(&mut self) {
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
            self.show_added();
            dirty = true
        }
        if let Some(done) = self.work_on.moving.as_ref().and_then(|r| r.try_recv().ok()) {
            self.work_on.moving = None;
            self.work_on.wear &= done.added.is_some();
            if let Some((id, lost)) = done.added {
                self.work_on.added = Some(id.clone());
                if !lost.is_empty() {
                    self.stage.missing.insert(id, lost);
                }
            }
            // Una lista pedida antes no la tiene.
            self.work_on.scenes = None;
            self.find_scenes();
            self.panel.status = done.text;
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
        let films = self.panel.back.films.as_mut();
        if films.is_some_and(Library::settle) {
            // Encontrar videos cambia lo que ofrecen las otras pestañas.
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
        let over = std::mem::take(&mut self.work_on.over);
        match done {
            Ok(mut text) => {
                let mut c = self.c.clone();
                if asked == Some(true) {
                    if c.theme.is_empty() {
                        c.wallpaper = true
                    } else {
                        c.accent_from = "wallpaper".into()
                    }
                }
                if asked.is_some() {
                    if over && c.scenes.desktop && !c.scenes.active.is_empty() {
                        text += tr!(". Apagué la escena que lo tapaba");
                        c.scenes.active.clear()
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
            Purpose::WallFolder if !w.folders.contains(&text) => {
                self.scan_folder(text.clone(), Intent::Images);
                w.folders.push(text)
            }
            Purpose::Videos(folder) => {
                tab = FILMS;
                let list = &mut c.scenes.videos;
                if !folder && !films::video(path) {
                    status = tr!("Ese archivo no es un video que Windows sepa abrir").into()
                } else if list.contains(&text) {
                    status = tr!("Ya estaba en la lista").into()
                } else if list.len() < 40 {
                    list.push(text.clone());
                    // Con la tanda en marcha, lo nuevo entra en ella.
                    if !c.scenes.playlist.is_empty() {
                        c.scenes.playlist = films::tape(&sources(&c))
                    }
                } else {
                    status = tr!("Ya hay cuarenta: quitá alguna primero").into()
                }
            }
            Purpose::WallImage => {
                if !library::image(path) {
                    status = tr!("Ese archivo no es una imagen").into()
                } else if !w.files.contains(&text) {
                    w.files.insert(0, text)
                }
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
            Purpose::SceneHtml(_) => {
                tab = 1;
                status = if self.work_on.moving.is_some() {
                    tr!("Esperá a que termine la anterior").into()
                } else {
                    self.bring(path);
                    tr!("Copiando la página y sacándole una foto…").into()
                }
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
    fn move_scene(&mut self, work: impl FnOnce() -> Moved + Send + 'static) {
        let (tx, rx) = channel();
        self.work_on.moving = Some(rx);
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let _ = tx.send(work());
            crate::events::ready(dock)
        });
    }
    /// Agrega una escena a las de la persona: una ya armada, o cualquier página.
    fn bring(&mut self, from: &Path) {
        let from = from.to_owned();
        self.move_scene(move || {
            let (into, taken) = (stage::own_folder(), stage::reserved());
            let done = if from.join(scene::FILE).is_file() {
                // La que tenía el mismo identificador puede ser trabajo de la persona: a la Papelera.
                let done = scene::import(&from, &into, &taken, files::recycle);
                done.map(|s| adopt::Done {
                    id: s.id,
                    name: s.name,
                    lost: vec![],
                    seen: true,
                })
            } else {
                adopt::adopt(&from, &into, &taken, stage::shoot)
            };
            let s = match done {
                Ok(s) => s,
                Err(text) => return Moved { text, added: None },
            };
            let name = &s.name;
            let text = if !s.lost.is_empty() {
                say!(
                    "«{name}» ya está entre tus escenas, pero le faltan archivos",
                    "“{name}” is now one of your scenes, but it’s missing files"
                )
            } else if !s.seen {
                say!(
                    "«{name}» ya está entre tus escenas. No pude sacarle una foto",
                    "“{name}” is now one of your scenes. I couldn’t take its picture"
                )
            } else {
                say!(
                    "«{name}» ya está entre tus escenas",
                    "“{name}” is already one of your scenes"
                )
            };
            Moved {
                text,
                added: Some((s.id, s.lost)),
            }
        })
    }
    /// Abre la ficha de la que se acaba de agregar, si la persona sigue en la lista.
    fn show_added(&mut self) {
        let Some(id) = self.work_on.added.take() else {
            return;
        };
        let mut all = self.panel.back.scenes.iter();
        let Some(i) = all.position(|k| k.scene.id == id) else {
            return;
        };
        // Con el interruptor viejo encendido recibiría los clics sin que nadie lo haya elegido.
        if self.c.scenes.interactive.contains_key(stage::EVERY) {
            let mut c = self.c.clone();
            c.scenes
                .set_reach(&self.panel.back.scenes[i].scene, Reach::Mouse);
            if c != self.c {
                self.save(c)
            }
        }
        if std::mem::take(&mut self.work_on.wear) {
            return self.wall(Wall::On(id));
        }
        self.show_stage();
        let back = &mut self.panel.back;
        if back.tab == 1 && back.scene.is_none() {
            back.scene = Some(i);
            self.panel.scroll = 0;
            self.panel.keyboard = None
        }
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
        let clips = [
            ("Bosque con niebla", [3840, 2160], 60, "HEVC", 32),
            ("Ciudad de noche", [3840, 2160], 30, "H.264", 14),
            ("Olas lentas", [4096, 2304], 60, "HEVC", 60),
            ("Lluvia en el vidrio", [1920, 1080], 30, "AV1", 125),
            ("Nubes", [2560, 1440], 24, "VP9", 48),
        ];
        let films = clips.iter().zip(shades).map(|(clip, [a, b])| {
            let (name, size, rate, codec, seconds) = *clip;
            let mut shot = Shot::sample(0xff000000 | b, 0xff000000 | a, 60.);
            shot.about = Some(library::About {
                seconds,
                size,
                rate,
                codec,
            });
            (format!(r"C:\Videos\Fondos\{name}.mp4"), shot)
        });
        let back = &mut self.panel.back;
        back.films = Some(Library::sample(films.collect()));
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
