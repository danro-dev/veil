//! Página Fondos: imágenes, videos, escenas y presentación. Usa las mismas filas que Personalización.
use super::{settings::*, *};
use crate::{
    backdrop, films,
    library::{self, About, Library},
    scene::{self, Grant, Miss, Opt, Reach},
    stage::{self, Scenes, VIDEO},
    wallpaper,
};
use std::{collections::HashMap, path::Path};
use toml::Value;

/// Alto de una tarjeta de 200 de ancho, y lo que lleva abajo.
const CARD: i32 = 112;
const UNDER: i32 = 34;
/// Un video lleva debajo su nombre y otra línea con sus datos.
const FILM: i32 = 56;
const SHOT: [i32; 2] = [320, 180];
/// Cuadros de tarjetas que se guardan dibujados.
const KEPT: usize = 60;
pub const TABS: [(&str, &str); 4] = [
    ("Imágenes", "\u{eb9f}"),
    ("Escenas", "\u{e8b2}"),
    ("Presentación", "\u{e786}"),
    ("Videos", "\u{e714}"),
];
pub const FILMS: usize = 3;
/// En qué orden se ven. El número de cada una queda fijo.
const ORDER: [usize; 4] = [0, FILMS, 1, 2];

/// Lo que se puede pedir desde Fondos.
#[derive(Clone, Debug, PartialEq)]
pub enum Wall {
    Tab(usize),
    /// Prueba una imagen: VEIL toma sus colores y el escritorio no cambia.
    Open(usize),
    Screen(Option<usize>),
    Fit(i32),
    Apply,
    Restore,
    AddFolder,
    AddImages,
    DropFolder(usize),
    DropImages,
    SlidesFolder,
    Slides,
    Freeze,
    AddMoment,
    MomentFile(usize),
    DropMoment(usize),
    Scene(usize),
    On(String),
    Off,
    /// Respuesta a la prueba debajo de los iconos.
    Keep,
    Reject,
    Place(&'static str),
    Battery(&'static str),
    /// Prende o apaga la escena en un monitor.
    Show(usize),
    Window,
    Edit,
    Reveal,
    Delete,
    /// Agrega una página: una carpeta o, con `false`, un archivo suelto.
    AddHtml(bool),
    /// Cuánto del ratón le llega a la que se está mirando, y si también sobre las ventanas.
    Reach(Reach),
    Beyond,
    /// Prende o apaga los clics en la que está de fondo.
    Clicks,
    Create,
    Option(String, Value),
    Nudge(String, i32),
    File(String),
    Browser,
    /// Deja este video de fondo.
    Film(usize),
    /// Pasa todos, de a uno, o se queda con el que se ve.
    Reel(bool),
    Next,
    /// Muestra u oculta los ajustes de los videos.
    Tune,
    /// Suma una carpeta de videos o, con `false`, uno solo.
    AddFilms(bool),
    DropFilms(usize),
    DropLoose,
}
/// Estado de la página. Las miniaturas se sueltan al cerrarla.
pub struct Back {
    pub tab: usize,
    pub library: Option<Library>,
    pub now: wallpaper::Answer,
    /// Imagen que se está probando.
    pub tried: Option<String>,
    /// Color de esa imagen con el que se pinta VEIL mientras tanto.
    pub tint: Option<u32>,
    pub screen: Option<usize>,
    pub fit: i32,
    pub scenes: Vec<stage::Known>,
    pub scene: Option<usize>,
    pub browser: bool,
    /// Qué está haciendo la escena y consumo de cada una.
    pub why: String,
    pub used: std::collections::BTreeMap<String, stage::Use>,
    /// Segundos que faltan de la prueba. Cero es «ya terminó, falta contestar».
    pub trial: Option<u64>,
    /// Cuál se está probando.
    pub asked: Option<String>,
    /// Los videos encontrados y de qué carpetas salieron.
    pub films: Option<Library>,
    pub films_from: Vec<String>,
    /// El que se ve ahora y los que no se pudieron ver, con el motivo.
    pub clip: Option<stage::Clip>,
    pub last: Option<String>,
    pub skips: std::collections::BTreeMap<String, String>,
    /// Lo que le falta a cada escena.
    pub missing: std::collections::BTreeMap<String, Vec<Miss>>,
    /// Ningún video se pudo ver y VEIL dejó de intentar.
    pub stuck: bool,
    pub tune: bool,
    cards: HashMap<String, Canvas>,
    wide: i32,
    soft: Option<(String, i32, i32, Canvas)>,
    /// Imágenes a la vista en el último dibujo.
    pub seen: Vec<String>,
}
impl Default for Back {
    fn default() -> Self {
        Self {
            tab: 0,
            library: None,
            now: Default::default(),
            tried: None,
            tint: None,
            screen: None,
            fit: 4,
            scenes: vec![],
            scene: None,
            browser: true,
            why: String::new(),
            used: Default::default(),
            trial: None,
            asked: None,
            films: None,
            films_from: vec![],
            clip: None,
            last: None,
            skips: Default::default(),
            missing: Default::default(),
            stuck: false,
            tune: false,
            cards: HashMap::new(),
            wide: 0,
            soft: None,
            seen: vec![],
        }
    }
}
impl Back {
    /// Suelta lo pesado y vuelve a la lista. Conserva la pestaña y lo que se sabe del equipo.
    pub fn rest(&mut self) {
        self.library = None;
        self.films = None;
        self.tune = false;
        self.tried = None;
        self.scene = None;
        self.soft = None;
        self.cards.clear();
        self.seen.clear()
    }
    /// La escena que se está mirando. En Videos es siempre la que los reproduce.
    pub fn known(&self) -> Option<&stage::Known> {
        if self.tab == FILMS {
            return self.film();
        }
        self.scenes.get(self.scene?)
    }
    fn film(&self) -> Option<&stage::Known> {
        self.scenes.iter().find(|k| k.scene.id == VIDEO)
    }
    pub fn is_film(&self, i: usize) -> bool {
        self.scenes.get(i).is_some_and(|k| k.scene.id == VIDEO)
    }
    pub fn option(&self, id: &str) -> Option<(&scene::Scene, &scene::Opt)> {
        let s = &self.known()?.scene;
        Some((s, s.options.iter().find(|o| o.id == id)?))
    }
}
fn file_name(path: &str) -> String {
    films::name(path)
}
/// Por qué no se vio un video, en lo que entra sobre su tarjeta.
fn fault(code: &str) -> &'static str {
    match code {
        "falta" => tr!("No está"),
        "permiso" => tr!("Sin permiso"),
        "codec" => tr!("Falta el códec"),
        "mudo" => tr!("Sin imagen"),
        _ => tr!("Dañado"),
    }
}
fn stem(path: &str) -> String {
    let name = Path::new(path).file_stem().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
/// Lo que recibe: lo que pide su ficha y, del ratón, lo que eligió la persona.
fn receives(s: &scene::Scene, c: &Config) -> String {
    let reach = c.scenes.reach(s);
    let mouse = [(Grant::Mouse, Reach::Mouse), (Grant::Clicks, Reach::Clicks)];
    let given = mouse.iter().filter(|m| reach >= m.1).map(|m| m.0);
    let rest = s.permissions.iter().copied();
    let list: Vec<_> = given
        .chain(rest.filter(|g| mouse.iter().all(|m| m.0 != *g)))
        .map(Grant::label)
        .collect();
    if list.is_empty() {
        tr!("nada").into()
    } else {
        list.join(", ")
    }
}
impl Panel {
    /// Por qué una escena no se puede abrir.
    fn blocked(&self) -> Option<String> {
        if !self.back.browser {
            return Some(
                tr!("Las escenas necesitan WebView2, el navegador de Windows, y en este equipo no está. VEIL no lo descarga: se consigue en la página de Microsoft.")
                    .into(),
            );
        }
        self.rival()
    }
    /// Quién más dibuja sobre el escritorio.
    fn rival(&self) -> Option<String> {
        let other = self.back.now.other.as_ref()?;
        Some(say!(
            "«{other}» ya dibuja el escritorio. VEIL no compite con otro programa: cerralo para ver acá una imagen o una escena.", "“{other}” is already drawing the desktop. VEIL doesn’t fight another program: close it to see an image or a scene here."
        ))
    }
    fn image_rows(&self, c: &Config) -> Vec<Row> {
        let mut rows = vec![];
        if let Some(why) = self.rival() {
            rows.push(Row::note(&why, 2))
        }
        rows.extend(self.offer(c));
        rows.push(Row::new(
            tr!("Agregar"),
            "",
            Kind::Pair(
                tr!("Una carpeta…").into(),
                Action::Wall(Wall::AddFolder),
                tr!("Imágenes…").into(),
                Action::Wall(Wall::AddImages),
            ),
        ));
        rows.extend(c.wallpapers.folders.iter().enumerate().map(|(i, f)| {
            Row::button(
                &file_name(f),
                tr!("Quitar"),
                Action::Wall(Wall::DropFolder(i)),
            )
        }));
        if !c.wallpapers.files.is_empty() {
            let n = c.wallpapers.files.len();
            let label = say!(
                "{n} agregada{} a mano",
                "{n} image{} added by hand",
                if n == 1 { "" } else { "s" }
            );
            rows.push(Row::button(
                &label,
                tr!("Quitar"),
                Action::Wall(Wall::DropImages),
            ))
        }
        let lib = self.back.library.as_ref();
        let n = lib.map_or(0, |l| l.files.len());
        if lib.is_some_and(Library::looking) {
            rows.push(Row::note(tr!("Buscando imágenes…"), 1))
        } else if n == 0 {
            rows.push(Row::note(
                tr!("No hay imágenes. Agregá una carpeta: VEIL solo las lee."),
                1,
            ))
        }
        rows.push(Row::new("", "", Kind::Images(n)));
        rows
    }
    /// Lo que se ajusta antes de aplicar una imagen.
    fn try_rows(&self, c: &Config) -> Vec<Row> {
        let b = &self.back;
        let mut rows = vec![Row::new("", "", Kind::Shot)];
        let screens = &b.now.state.screens;
        if screens.len() > 1 {
            let mut items = vec![(
                tr!("Todas").to_owned(),
                Action::Wall(Wall::Screen(None)),
                b.screen.is_none(),
            )];
            items.extend((0..screens.len()).map(|i| {
                (
                    say!("Pantalla {}", "Display {}", i + 1),
                    Action::Wall(Wall::Screen(Some(i))),
                    b.screen == Some(i),
                )
            }));
            rows.push(Row::new(tr!("Dónde"), "", Kind::Names(items)))
        }
        let fits = wallpaper::FITS
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let i = i as i32;
                (tr!(name).to_owned(), Action::Wall(Wall::Fit(i)), b.fit == i)
            })
            .collect();
        rows.push(Row::new(tr!("Ajuste"), "", Kind::Names(fits)));
        rows.push(Row::knob(Knob::WallBlur));
        rows.push(Row::knob(Knob::WallDim));
        rows.push(
            Row::toggle(Toggle::WallColors, c)
                .unless(crate::Theme::contrast(), tr!("Windows usa contraste alto")),
        );
        rows.push(Row::note(
            tr!("Con retoques se usa una copia. Tu imagen no se modifica."),
            1,
        ));
        rows
    }
    /// Videos de la carpeta de la presentación.
    fn slide_films(&self, c: &Config) -> usize {
        let files = self.back.films.iter().flat_map(|l| &l.files);
        files
            .filter(|f| films::inside(f, &c.wallpapers.slides))
            .count()
    }
    /// Hay videos esperando y nada los muestra: se ofrecen con un botón.
    fn offer(&self, c: &Config) -> Option<Row> {
        let n = self.slide_films(c);
        (n > 0 && c.scenes.active.is_empty()).then(|| {
            let name = file_name(&c.wallpapers.slides);
            Row::pair(
                &say!("Videos en «{name}»: {n}", "Videos in “{name}”: {n}"),
                (tr!("Pasarlos de fondo"), Action::Wall(Wall::Reel(true))),
                (tr!("Verlos"), Action::Wall(Wall::Tab(FILMS))),
            )
        })
    }
    /// Una opción de una escena, con el control que le toca.
    fn option_row(&self, c: &Config, s: &scene::Scene, i: usize, o: &Opt) -> Row {
        let now = c.scenes.value(&s.id, o);
        let set = |v: Value| Action::Wall(Wall::Option(o.id.clone(), v));
        let text = now.as_str().unwrap_or_default().to_owned();
        let kind = match o.kind.as_str() {
            "range" => {
                let v = now.as_float().unwrap_or(o.min);
                Kind::Range(i, Box::new(o.clone()), v)
            }
            "toggle" => {
                let on = now.as_bool().unwrap_or(false);
                Kind::Switch(set(Value::Boolean(!on)), on)
            }
            "choice" => Kind::Names(
                o.items
                    .iter()
                    .map(|v| {
                        let value = Value::String(v.value.clone());
                        (v.label.clone(), set(value), v.value == text)
                    })
                    .collect(),
            ),
            "image" | "video" => {
                let pick = Action::Wall(Wall::File(o.id.clone()));
                if text.is_empty() {
                    Kind::Button(tr!("Elegir…").into(), pick)
                } else {
                    let none = set(Value::String(String::new()));
                    Kind::Pair(file_name(&text), pick, tr!("Quitar").into(), none)
                }
            }
            kind => Kind::Input(Field::Option {
                scene: s.id.clone(),
                id: o.id.clone(),
                usual: o.value.as_str().unwrap_or_default().into(),
                color: kind == "color",
            }),
        };
        Row::new(&o.label, "", kind)
    }
    /// Los monitores donde se ven, si hay más de uno.
    fn screen_rows(&self, c: &Config) -> Vec<Row> {
        if self.screens.len() < 2 {
            return vec![];
        }
        let screens = self.screens.iter().enumerate();
        screens
            .map(|(i, (id, name))| {
                let on = c.scenes.screens.is_empty() || c.scenes.screens.contains(id);
                Row::new(name, "", Kind::Switch(Action::Wall(Wall::Show(i)), on))
            })
            .collect()
    }
    fn film_rows(&self, c: &Config) -> Vec<Row> {
        let b = &self.back;
        let mut rows = vec![];
        if let Some(why) = self.rival() {
            rows.push(Row::note(&why, 2))
        }
        rows.push(Row::new("", "", Kind::Reel));
        let lib = b.films.as_ref();
        let n = lib.map_or(0, |l| l.files.len());
        let on = c.scenes.film();
        let all = on && !c.scenes.playlist.is_empty();
        let options = |ids: &[&str]| -> Vec<Row> {
            let Some(k) = b.film() else { return vec![] };
            let list = k.scene.options.iter().enumerate();
            list.filter(|(_, o)| ids.contains(&o.id.as_str()))
                .map(|(i, o)| self.option_row(c, &k.scene, i, o))
                .collect()
        };
        if on && n > 0 {
            rows.push(Row::new(
                tr!("Pasar todos, de a uno"),
                "",
                Kind::Switch(Action::Wall(Wall::Reel(!all)), all),
            ))
        }
        if all {
            let own = c.scenes.options.get(VIDEO).and_then(|m| m.get("cambio"));
            rows.extend(if own.and_then(Value::as_str) == Some("fin") {
                options(&["cambio", "azar"])
            } else {
                options(&["cambio", "minutos", "azar"])
            })
        }
        if n > 0 {
            rows.push(Row::button(
                tr!("Cómo se ven y se oyen"),
                if b.tune { tr!("Listo") } else { tr!("Ajustar") },
                Action::Wall(Wall::Tune),
            ))
        }
        if b.tune && n > 0 {
            rows.extend(options(&["ajuste", "sombra", "desenfoque", "volumen"]));
            let rest = c.scenes.battery == "pause";
            let set = |v| Action::Wall(Wall::Battery(v));
            rows.push(Row::new(
                tr!("Con batería"),
                "scenes.battery",
                Kind::Choice(vec![
                    (tr!("Pausar"), set("pause"), rest),
                    (
                        crate::lang::pick("Seguir", "Keep running"),
                        set("run"),
                        !rest,
                    ),
                ]),
            ));
            rows.extend(self.screen_rows(c))
        }
        rows.push(Row::title(tr!("Tus videos")));
        if n > 0 || lib.is_some_and(Library::looking) {
            rows.push(Row::pair(
                tr!("Agregar"),
                (tr!("Una carpeta…"), Action::Wall(Wall::AddFilms(true))),
                (tr!("Un video…"), Action::Wall(Wall::AddFilms(false))),
            ))
        }
        let gone = |f: &String| lib.is_some_and(|l| l.gone.contains(f));
        let name = |f: &String| {
            if gone(f) {
                say!("{} · no se encuentra", "{} · not found", file_name(f))
            } else {
                file_name(f)
            }
        };
        let own = &c.scenes.videos;
        let folders = own.iter().enumerate();
        rows.extend(
            folders
                .filter(|(_, f)| !films::video(Path::new(f)))
                .map(|(i, f)| {
                    Row::button(&name(f), tr!("Quitar"), Action::Wall(Wall::DropFilms(i)))
                }),
        );
        let slides = &c.wallpapers.slides;
        if !own.contains(slides) && (self.slide_films(c) > 0 || gone(slides)) {
            rows.push(Row::button(
                &say!(
                    "{} · la de Presentación",
                    "{} · from Slideshow",
                    name(slides)
                ),
                tr!("Cambiar…"),
                Action::Wall(Wall::SlidesFolder),
            ))
        }
        let loose = own.iter().filter(|f| films::video(Path::new(f))).count();
        if loose > 0 {
            rows.push(Row::button(
                &say!("Agregados de a uno: {loose}", "Added one by one: {loose}"),
                tr!("Quitar"),
                Action::Wall(Wall::DropLoose),
            ))
        }
        if b.skips.values().any(|w| w == "codec") {
            rows.push(Row::note(
                tr!("A los marcados con «Falta el códec» Windows no los sabe abrir todavía. En Microsoft Store están «Extensiones de vídeo HEVC» y «AV1 Video Extension»."),
                2,
            ))
        }
        rows.push(Row::new("", "", Kind::Films(n)));
        rows
    }
    fn slide_rows(&self, c: &Config) -> Vec<Row> {
        let w = &c.wallpapers;
        let on = self.back.now.state.slides.is_some();
        let folder = if w.slides.is_empty() {
            tr!("Elegir…").to_owned()
        } else {
            file_name(&w.slides)
        };
        let mut rows = vec![
            Row::title(tr!("Presentación de fotos")),
            Row::button(tr!("Carpeta"), &folder, Action::Wall(Wall::SlidesFolder)),
            Row::knob(Knob::WallMinutes),
            Row::toggle(Toggle::Shuffle, c),
        ];
        let start = if on {
            tr!("Aplicar cambios")
        } else {
            tr!("Empezar")
        };
        let go = Row::new(
            if on {
                tr!("En marcha")
            } else {
                tr!("Detenida")
            },
            "",
            if on {
                Kind::Pair(
                    start.into(),
                    Action::Wall(Wall::Slides),
                    tr!("Parar").into(),
                    Action::Wall(Wall::Freeze),
                )
            } else {
                Kind::Button(start.into(), Action::Wall(Wall::Slides))
            },
        );
        rows.push(go.unless(w.slides.is_empty() && !on, tr!("Elegí una carpeta")));
        rows.push(Row::note(
            tr!("Windows alterna las fotos de la carpeta. Los videos se pasan desde su pestaña."),
            1,
        ));
        rows.extend(self.offer(c));
        rows.push(Row::title(tr!("Según la hora")));
        rows.push(
            Row::toggle(Toggle::Schedule, c)
                .unless(w.times.is_empty() && !w.schedule, tr!("Agregá un momento")),
        );
        rows.extend(
            w.times
                .iter()
                .enumerate()
                .map(|(i, m)| Row::new(&stem(&m.file), "", Kind::Moment(i))),
        );
        if w.times.len() < library::MOMENTS {
            rows.push(Row::button(
                tr!("Otro momento"),
                tr!("Elegir imagen…"),
                Action::Wall(Wall::AddMoment),
            ))
        }
        rows.push(Row::note(
            tr!("Hasta cuatro. Esto lo hace VEIL: cerrado, queda la última imagen."),
            1,
        ));
        rows
    }
    fn trial_rows(&self) -> Vec<Row> {
        let Some(left) = self.back.trial else {
            return vec![];
        };
        let answer = Kind::Pair(
            tr!("Sí, dejarla").into(),
            Action::Wall(Wall::Keep),
            tr!("No").into(),
            Action::Wall(Wall::Reject),
        );
        if left == 0 {
            let name = self.back.asked.as_ref().and_then(|id| {
                let k = self.back.scenes.iter().find(|k| k.scene.id == *id)?;
                Some(k.scene.name.clone())
            });
            let name = name.unwrap_or_default();
            let again = self.back.asked.clone().unwrap_or_default();
            return vec![
                Row::note(
                    &say!(
                        "Pasaron 15 segundos sin respuesta y quité «{name}»: se ve tu fondo de siempre. Si se veía bien, encendela.", "15 seconds went by without an answer, so I took “{name}” off: your usual wallpaper is showing. If it looked right, turn it on."
                    ),
                    2,
                ),
                Row::pair(
                    tr!("¿Se vio bien?"),
                    (tr!("Sí, encenderla"), Action::Wall(Wall::Keep)),
                    (tr!("Probar otra vez"), Action::Wall(Wall::On(again))),
                ),
            ];
        }
        let label = say!("¿Se ve bien? · {left} s", "Does it look right? · {left} s");
        vec![
            Row::note(
                tr!("La escena está detrás de los iconos. Fijate que se vean, que se puedan mover y que respondan. Si no contestás, se quita sola."),
                2,
            ),
            Row::new(&label, "", answer),
        ]
    }
    fn scene_rows(&self, c: &Config) -> Vec<Row> {
        let b = &self.back;
        let mut rows = vec![];
        if let Some(why) = self.blocked() {
            rows.push(Row::note(&why, 2));
            if !b.browser {
                rows.push(Row::button(
                    "WebView2",
                    tr!("Abrir la página de Microsoft"),
                    Action::Wall(Wall::Browser),
                ))
            }
        }
        rows.extend(self.trial_rows());
        if !c.scenes.active.is_empty() {
            let known = b.scenes.iter().position(|k| k.scene.id == c.scenes.active);
            let name = known.map_or(&c.scenes.active, |i| &b.scenes[i].scene.name);
            let off = Action::Wall(Wall::Off);
            rows.push(Row::new(
                name,
                "",
                match known {
                    Some(i) => Kind::Pair(
                        crate::lang::pick("Apagar", "Turn off").into(),
                        off,
                        tr!("Opciones").into(),
                        Action::Wall(Wall::Scene(i)),
                    ),
                    None => Kind::Button(crate::lang::pick("Apagar", "Turn off").into(), off),
                },
            ));
            let used = b.used.get(&c.scenes.active).map(stage::describe);
            let lines = [Some(b.why.clone()).filter(|w| !w.is_empty()), used];
            let text: Vec<_> = lines.into_iter().flatten().collect();
            if !text.is_empty() {
                rows.push(Row::note(&text.join(" · "), 1))
            }
            if let Some(list) = b.missing.get(&c.scenes.active) {
                let text = match list.len() {
                    1 => tr!("Le falta un archivo: en Opciones dice cuál.").to_owned(),
                    n => say!(
                        "Le faltan {n} archivos: en Opciones dice cuáles.",
                        "It’s missing {n} files: Options says which."
                    ),
                };
                rows.push(Row::note(&text, 1))
            }
        }
        rows.push(Row::pair(
            tr!("Agregar un HTML"),
            (tr!("Un archivo…"), Action::Wall(Wall::AddHtml(false))),
            (tr!("Una carpeta…"), Action::Wall(Wall::AddHtml(true))),
        ));
        rows.push(Row::new("", "", Kind::Scenes));
        rows.push(Row::button(
            tr!("Escribir una propia"),
            tr!("Crear una"),
            Action::Wall(Wall::Create),
        ));
        rows.push(Row::title(tr!("Cómo se muestran")));
        let place = |v| c.scenes.place == v;
        rows.push(Row::new(
            tr!("Lugar"),
            "scenes.place",
            Kind::Choice(vec![
                (
                    tr!("Tras los iconos"),
                    Action::Wall(Wall::Place("icons")),
                    place("icons") || place("ask"),
                ),
                (
                    tr!("Escritorio limpio"),
                    Action::Wall(Wall::Place("bottom")),
                    place("bottom"),
                ),
            ]),
        ));
        if place("bottom") {
            rows.push(Row::note(
                tr!("La escena tapa los iconos del escritorio mientras está encendida, y ahí el clic derecho no abre el menú de Windows."),
                2,
            ))
        }
        let power = [
            (tr!("Pausar"), "pause"),
            (tr!("15 cuadros"), "slow"),
            (crate::lang::pick("Seguir", "Keep running"), "run"),
        ];
        rows.push(Row::new(
            tr!("Con batería"),
            "scenes.battery",
            Kind::Choice(
                power
                    .map(|(l, v)| (l, Action::Wall(Wall::Battery(v)), c.scenes.battery == v))
                    .to_vec(),
            ),
        ));
        rows.extend(self.screen_rows(c));
        rows.push(Row::toggle(Toggle::Spectrum, c));
        rows.push(Row::note(
            tr!("Para el ritmo se mide el sonido que sale por los parlantes en 32 barras y se descarta: no se guarda ni sale del equipo."),
            2,
        ));
        rows
    }
    /// Qué archivos pidió la página y no tiene, con qué hacer.
    fn missing_rows(&self, s: &scene::Scene) -> Vec<Row> {
        let Some(list) = self.back.missing.get(&s.id) else {
            return vec![];
        };
        let all: Vec<_> = list.iter().map(Miss::label).collect();
        let text = all.join(" · ");
        let lines = (text.chars().count() as i32 / 90 + 1).min(5);
        let mut rows = vec![Row::title(tr!("Lo que le falta")), Row::note(&text, lines)];
        if list.iter().any(|m| !m.site.is_empty()) {
            rows.push(Row::note(
                tr!("Las escenas no tienen internet. Bajá ese archivo, guardalo en la carpeta de la escena y cambiá en la página la dirección por su nombre."),
                2,
            ))
        }
        if list.iter().any(|m| m.site.is_empty()) {
            rows.push(Row::note(
                tr!("Lo que no dice de qué sitio es tendría que estar en su carpeta. Si agregaste solo la página, agregá la carpeta entera."),
                2,
            ))
        }
        rows
    }
    /// Cuánto del ratón le llega, y qué quiere decir.
    fn reach_rows(&self, c: &Config, s: &scene::Scene) -> Vec<Row> {
        let (now, most) = (c.scenes.reach(s), Scenes::most(s));
        if most == Reach::Still {
            return vec![];
        }
        let names = [
            tr!("Quieto"),
            tr!("Sigue al ratón"),
            tr!("Con clics y rueda"),
        ];
        let all = Reach::ALL.into_iter().zip(names);
        let items = all
            .filter(|r| r.0 <= most)
            .map(|(r, name)| (name, Action::Wall(Wall::Reach(r)), r == now));
        let mut rows = vec![
            Row::new(tr!("Interactivo"), "", Kind::Choice(items.collect())).unless(
                !crate::motion::allowed(c),
                tr!("Con las animaciones apagadas se muestra una foto quieta"),
            ),
        ];
        if now > Reach::Still {
            rows.push(Row::new(
                tr!("Mirar también sobre las ventanas"),
                "",
                Kind::Switch(Action::Wall(Wall::Beyond), c.scenes.far(s)),
            ))
        }
        rows.push(match now {
            Reach::Still => Row::note(tr!("La página no se entera del ratón."), 1),
            Reach::Mouse => Row::note(
                tr!("La página sabe por dónde va el puntero sobre el escritorio. Los clics, la rueda y el menú de Windows siguen igual."),
                2,
            ),
            Reach::Clicks => Row::note(
                tr!("Recibe los clics y la rueda que hagas en el escritorio vacío; los iconos, los widgets y las ventanas siguen igual. El clic derecho le llega y también abre el menú de Windows."),
                2,
            ),
        });
        if now > Reach::Still {
            rows.push(Row::note(
                tr!("Sobre una ventana sabe dónde está el puntero y nada más: ni qué hay debajo ni tus clics."),
                1,
            ))
        }
        rows
    }
    fn detail_rows(&self, c: &Config) -> Vec<Row> {
        let Some(k) = self.back.known() else {
            return vec![];
        };
        let s = &k.scene;
        let mut rows = self.trial_rows();
        rows.push(Row::new("", "", Kind::Poster));
        rows.extend(self.reach_rows(c, s));
        rows.extend(self.missing_rows(s));
        let window = Action::Wall(Wall::Window);
        rows.push(Row::button(
            tr!("Mirarla sin tocar el escritorio"),
            tr!("En una ventana"),
            window,
        ));
        if !stage::factory(&s.id) {
            rows.push(Row::new(
                tr!("Tu escena"),
                "",
                Kind::Pair(
                    tr!("Editar").into(),
                    Action::Wall(Wall::Edit),
                    tr!("Borrar").into(),
                    Action::Wall(Wall::Delete),
                ),
            ));
            rows.push(Row::button(
                tr!("Para compartirla, pasá su carpeta"),
                tr!("Abrir carpeta"),
                Action::Wall(Wall::Reveal),
            ))
        }
        if !s.options.is_empty() {
            rows.push(Row::title(tr!("Opciones")))
        }
        let options = s.options.iter().enumerate();
        rows.extend(options.map(|(i, o)| self.option_row(c, s, i, o)));
        rows
    }
    /// Filas de lo que se está mirando.
    fn back_rows(&self, c: &Config) -> Vec<Row> {
        match self.back.tab {
            0 if self.back.tried.is_some() => self.try_rows(c),
            0 => self.image_rows(c),
            1 if self.back.scene.is_some() => self.detail_rows(c),
            1 => self.scene_rows(c),
            FILMS => self.film_rows(c),
            _ => self.slide_rows(c),
        }
    }
    /// Todas las filas de la página, para comprobar que cada ajuste tenga su lugar.
    #[cfg(test)]
    pub(super) fn every_back_row(&self, c: &Config) -> Vec<Row> {
        let mut out = self.image_rows(c);
        out.extend(self.try_rows(c));
        out.extend(self.scene_rows(c));
        out.extend(self.slide_rows(c));
        out.extend(self.film_rows(c));
        out
    }
}
/// Alto de una galería de tarjetas.
pub(super) fn cards_height(n: usize, l: Lay) -> i32 {
    l.rows(n as i32) * (l.card(CARD)[1] + UNDER) + 8
}
pub(super) fn films_height(n: usize, l: Lay) -> i32 {
    l.rows(n as i32) * (l.card(CARD)[1] + FILM) + 8
}
pub(super) const SHOT_HEIGHT: i32 = SHOT[1] + 14;
impl Painter<'_> {
    fn scale(&self) -> f32 {
        self.b.w as f32 / self.b_w() as f32
    }
    /// Lienzo del tamaño justo en píxeles, con las esquinas redondeadas.
    fn picture(&self, size: [i32; 2], draw: impl FnOnce(&Canvas)) -> Canvas {
        let k = self.scale();
        let [w, h] = size.map(|v| (v as f32 * k).round() as i32);
        let card = Canvas::new(w, h);
        card.clear();
        draw(&card);
        card.round_off((10. * k).round() as i32);
        card
    }
    fn fresh(&mut self) {
        let back = &mut self.p.back;
        if back.wide != self.b.w && !self.p.pulled {
            back.wide = self.b.w;
            back.cards.clear();
            back.soft = None
        }
    }
    /// Tarjeta de una galería. Devuelve si está a la vista.
    fn card(&mut self, i: usize, y: i32, key: &str, name: &str, on: bool) -> (Area, bool) {
        let tall = self.l.card(CARD)[1];
        self.framed(i, y, [tall + UNDER, tall + 26], key, name, on)
    }
    /// `tall` es lo que baja cada fila y el alto de la zona que se toca.
    fn framed(
        &mut self,
        i: usize,
        y: i32,
        tall: [i32; 2],
        key: &str,
        name: &str,
        on: bool,
    ) -> (Area, bool) {
        let card = self.l.card(CARD);
        let [col, row] = self.l.spot(i as i32);
        let (x, y) = (self.l.text + col, y + 4 + row * tall[0]);
        let area = [x, y, card[0], tall[1]];
        let shown = self.shown(y, area[3]);
        if shown {
            let (b, t) = (self.b, self.t);
            match self.p.back.cards.get(key) {
                Some(shot) => b.place(shot, [x, y, card[0], card[1]]),
                None => b.rect(x, y, card[0], card[1], 10, self.surface),
            }
            let around = [x - 3, y - 3, card[0] + 6, card[1] + 6];
            if on {
                b.stroke(around, 13, 2., t.accent)
            } else if self.p.over.is_some_and(|o| o.0 == area) {
                b.stroke(around, 13, 1., t.soft(0.5))
            }
            if !name.is_empty() {
                b.text(name, [x, y + card[1] + 3, card[0], 24], 13, t.fg, on, true)
            }
        }
        (area, shown)
    }
    pub(super) fn images(&mut self, y: i32) {
        self.fresh();
        let Some(lib) = self.p.back.library.take() else {
            return;
        };
        let used: Vec<_> = self
            .p
            .back
            .now
            .state
            .screens
            .iter()
            .map(|s| s.file.to_lowercase())
            .collect();
        self.p.back.seen.clear();
        if self.p.back.cards.len() > KEPT {
            self.p.back.cards.clear()
        }
        let size = self.l.card(CARD);
        let step = size[1] + UNDER;
        for (i, path) in lib.files.iter().enumerate() {
            let shot = lib.shots.get(path).cloned().flatten();
            let on = used.contains(&path.to_lowercase());
            let row = y + 4 + self.l.spot(i as i32)[1] * step;
            let visible = self.shown(row, step);
            if visible {
                self.p.back.seen.push(path.clone());
                if let Some(shot) = shot
                    .as_ref()
                    .filter(|_| !self.p.back.cards.contains_key(path))
                {
                    let card =
                        self.picture(size, |c| c.pixels(&shot.pixels, SHOT, [0, 0, c.w, c.h]));
                    self.p.back.cards.insert(path.clone(), card);
                }
            }
            let (area, _) = self.card(i, y, path, "", on);
            let [x, top, ..] = area;
            if visible {
                match &shot {
                    Some(s) => self.dots(x, top + size[1] + 14, size[0], &s.colors),
                    // Ya se intentó y Windows no la pudo abrir.
                    None if lib.shots.contains_key(path) => {
                        let area = [x, top, size[0], size[1]];
                        self.b.text(
                            tr!("No se puede abrir"),
                            area,
                            12,
                            self.t.muted,
                            false,
                            true,
                        )
                    }
                    None => {}
                }
            }
            self.push(
                area,
                &say!("Imagen {}", "Image {}", stem(path)),
                Action::Wall(Wall::Open(i)),
            );
        }
        self.p.back.library = Some(lib)
    }
    /// Una etiqueta sobre una imagen. Lleva fondo propio: la imagen puede ser de cualquier color.
    fn badge(&self, text: &str, at: [i32; 2], right: bool, on: bool) {
        let (b, t) = (self.b, self.t);
        let w = b.measure(text, 12, on) + 14;
        let x = if right { at[0] - w } else { at[0] };
        b.rect(x, at[1], w, 20, 6, t.panel | 0xff000000);
        if on {
            b.stroke([x, at[1], w, 20], 6, 1., t.accent)
        }
        b.text(text, [x, at[1], w, 20], 12, t.fg, on, true)
    }
    /// La imagen de un video, si ya se leyó. Con `size` se guarda dibujada una sola vez.
    fn frame(&mut self, path: &str, size: [i32; 2]) -> Option<String> {
        let key = format!("video {} {path}", size[0]);
        if !self.p.back.cards.contains_key(&key) {
            let lib = self.p.back.films.as_ref()?;
            let shot = lib.shots.get(path).cloned().flatten()?;
            if shot.pixels.is_empty() {
                return None;
            }
            let card = self.picture(size, |c| c.pixels(&shot.pixels, SHOT, [0, 0, c.w, c.h]));
            self.p.back.cards.insert(key.clone(), card);
        }
        Some(key)
    }
    fn facts(&self, path: &str) -> About {
        let lib = self.p.back.films.as_ref();
        let shot = lib.and_then(|l| l.shots.get(path)?.clone());
        shot.and_then(|s| s.about.clone()).unwrap_or_default()
    }
    /// El video que se ve o, si no hay ninguno, el que se vería.
    fn starring(&self, c: &Config) -> Option<String> {
        let b = &self.p.back;
        let clip = b.clip.as_ref().map(|c| c.file.clone());
        let own = Some(backdrop::chosen(c).to_owned()).filter(|f| !f.is_empty());
        let own = own.filter(|_| c.scenes.playlist.is_empty());
        let first = || b.films.as_ref()?.files.first().cloned();
        // En pausa sigue siendo el que estaba.
        clip.or(own).or_else(|| b.last.clone()).or_else(first)
    }
    /// Arriba de todo en Videos: qué se está viendo, o qué se puede hacer.
    pub(super) fn reel(&mut self, y: i32, c: &Config) {
        self.fresh();
        let star = self.starring(c);
        // Su miniatura se pide aunque la tarjeta esté más abajo.
        self.p.back.seen = star.iter().cloned().collect();
        if !self.shown(y, SHOT_HEIGHT) {
            return;
        }
        let (b, t) = (self.b, self.t);
        let [w, h] = SHOT;
        let area = [self.l.text, y + 4, w, h];
        let key = star.as_ref().and_then(|p| self.frame(p, SHOT));
        match key.and_then(|k| self.p.back.cards.get(&k)) {
            Some(card) => b.place(card, area),
            None => {
                b.rect(self.l.text, y + 4, w, h, 10, self.surface);
                b.glyph("\u{e714}", area, 34, t.muted)
            }
        }
        let back = &self.p.back;
        let n = back.films.as_ref().map_or(0, |l| l.files.len());
        let looking = back.films.as_ref().is_some_and(Library::looking);
        let on = c.scenes.film();
        let all = !c.scenes.playlist.is_empty();
        let act = |name: &'static str, w: Wall| (name, Action::Wall(w));
        let (lines, main, other) = if let (true, Some(file)) = (on, &star) {
            let about = self.facts(file);
            let facts = [about.quality(), about.length()];
            let facts: Vec<_> = facts.into_iter().filter(|f| !f.is_empty()).collect();
            let state = match &back.clip {
                Some(c) if c.of > 1 => {
                    say!("En marcha · {} de {}", "Playing · {} of {}", c.place, c.of)
                }
                Some(_) => tr!("En marcha").into(),
                None => back.why.clone(),
            };
            let used = back.used.get(VIDEO).filter(|_| back.clip.is_some());
            let lines = vec![
                (stem(file), true),
                (facts.join(" · "), false),
                (state, false),
                (used.map(stage::describe).unwrap_or_default(), false),
            ];
            let off = act(crate::lang::pick("Apagar", "Turn off"), Wall::Off);
            let main = if back.stuck {
                Some(act(tr!("Probar de nuevo"), Wall::On(VIDEO.into())))
            } else {
                (all && back.clip.is_some()).then(|| act(tr!("Siguiente"), Wall::Next))
            };
            (lines, main, Some(off))
        } else if n > 0 {
            let last = all || !backdrop::chosen(c).is_empty();
            let title = if n == 1 {
                tr!("Un video para tu fondo").to_owned()
            } else {
                say!("{n} videos para tu fondo", "{n} videos for your wallpaper")
            };
            let lines = vec![
                (title, true),
                (
                    tr!("Tocá uno y queda puesto, o pasalos todos: cambian con un fundido.").into(),
                    false,
                ),
                (
                    tr!("Los reproduce Windows y se detienen solos cuando no se ven.").into(),
                    false,
                ),
            ];
            let main = act(tr!("Pasar todos"), Wall::Reel(true));
            let again = last.then(|| act(tr!("El último"), Wall::On(VIDEO.into())));
            (lines, Some(main), again)
        } else if looking {
            let text = tr!("Buscando videos…").to_owned();
            (vec![(text, true)], None, None)
        } else {
            let lines = vec![
                (tr!("Todavía no hay videos").to_owned(), true),
                (
                    tr!("Agregá una carpeta o un archivo MP4, M4V, MOV, MKV o WebM. VEIL solo los lee: no los copia ni los mueve.").into(),
                    false,
                ),
            ];
            let main = act(tr!("Una carpeta…"), Wall::AddFilms(true));
            let other = act(tr!("Un video…"), Wall::AddFilms(false));
            (lines, Some(main), Some(other))
        };
        let lines: Vec<_> = lines.into_iter().filter(|l| !l.0.is_empty()).collect();
        self.beside(y, &lines);
        let (left, top) = (self.l.text + w + 16, y + 4 + h - 36);
        let half = (self.l.edge - left - 8) / 2;
        let main = main.map(|m| (m, true));
        for (i, ((name, a), strong)) in main
            .into_iter()
            .chain(other.map(|o| (o, false)))
            .enumerate()
        {
            let x = left + i as i32 * (half + 8);
            self.button([x, top, half, 36], name, a, strong)
        }
    }
    pub(super) fn films(&mut self, y: i32, c: &Config) {
        self.fresh();
        let files = match &self.p.back.films {
            Some(l) => l.files.clone(),
            None => return,
        };
        if self.p.back.cards.len() > KEPT {
            self.p.back.cards.clear()
        }
        let (b, t) = (self.b, self.t);
        let playing = c.scenes.film().then(|| self.starring(c)).flatten();
        let size = self.l.card(CARD);
        let step = size[1] + FILM;
        for (i, path) in files.iter().enumerate() {
            let on = playing
                .as_ref()
                .is_some_and(|p| p.eq_ignore_ascii_case(path));
            let row = y + 4 + self.l.spot(i as i32)[1] * step;
            let visible = self.shown(row, step);
            let key = visible.then(|| self.frame(path, size)).flatten();
            let tall = [step, size[1] + 44];
            let (area, _) = self.framed(i, y, tall, key.as_deref().unwrap_or(""), "", on);
            let about = self.facts(path);
            let why = self.p.back.skips.get(path).cloned();
            let name = stem(path);
            let quality = about.quality();
            if visible {
                self.p.back.seen.push(path.clone());
                let [x, top, w, _] = area;
                let tried = self.p.back.films.as_ref();
                let tried = tried.is_some_and(|l| l.shots.contains_key(path));
                // Mientras se lee, solo el recuadro. Si Windows no supo sacarle un cuadro, el signo.
                if key.is_none() && tried {
                    b.glyph("\u{e714}", [x, top, w, size[1]], 24, t.muted)
                }
                let length = about.length();
                if !length.is_empty() {
                    self.badge(&length, [x + w - 6, top + size[1] - 26], true, false)
                }
                if on && self.p.back.clip.is_some() {
                    self.badge(tr!("En marcha"), [x + 6, top + 6], false, true)
                } else if let Some(why) = &why {
                    self.badge(fault(why), [x + 6, top + 6], false, false)
                }
                b.text(&name, [x, top + size[1] + 4, w, 20], 13, t.fg, on, false);
                let line = [x, top + size[1] + 24, w, 18];
                b.text(&quality, line, 12, t.muted, false, false)
            }
            let mut said = vec![name, quality, about.length()];
            if on {
                said.push(tr!("En marcha").into())
            }
            if let Some(why) = &why {
                said.push(stage::reason(why).into())
            }
            said.retain(|s| !s.is_empty());
            let said = said.join(", ");
            let play = Action::Wall(Wall::Film(i));
            self.tip(area, &said, play.clone());
            self.push(area, &said, play);
            self.option(true, on)
        }
    }
    /// Los colores de una imagen, centrados.
    fn dots(&self, x: i32, y: i32, w: i32, colors: &[u32]) {
        let n = colors.len().min(5) as i32;
        let left = x + (w - (n * 18 - 6)) / 2;
        for (i, col) in colors.iter().take(5).enumerate() {
            let x = left + 18 * i as i32;
            self.b.rect(x, y - 6, 12, 12, 6, *col);
            self.b.outline([x, y - 6, 12, 12], 6, self.t.soft(0.25))
        }
    }
    pub(super) fn scenes(&mut self, y: i32, c: &Config) {
        self.fresh();
        let size = self.l.card(CARD);
        let step = size[1] + UNDER;
        for i in 0..self.p.back.scenes.len() {
            let k = self.p.back.scenes[i].clone();
            let key = say!("escena {}", "scene {}", k.scene.id);
            let row = y + 4 + self.l.spot(i as i32)[1] * step;
            if self.shown(row, step) && !self.p.back.cards.contains_key(&key) {
                let file = k.dir.join(scene::PICTURE);
                let card = self.picture(size, |c| {
                    c.picture(&file.to_string_lossy(), [0, 0, c.w, c.h]);
                });
                self.p.back.cards.insert(key.clone(), card);
            }
            let on = c.scenes.active == k.scene.id;
            let label = if k.scene.id == VIDEO {
                tr!("Videos").to_owned()
            } else {
                k.scene.name.clone()
            };
            let (area, _) = self.card(i, y, &key, &label, on);
            let name = say!(
                "Escena {}. Recibe {}",
                "Scene {}. Receives {}",
                k.scene.name,
                receives(&k.scene, c)
            );
            self.push(area, &name, Action::Wall(Wall::Scene(i)));
            self.option(true, on)
        }
    }
    /// Imagen grande a la izquierda y texto a la derecha.
    fn beside(&mut self, y: i32, lines: &[(String, bool)]) {
        let (b, t) = (self.b, self.t);
        let (x, mut y) = (self.l.text + SHOT[0] + 16, y + 4);
        for (text, strong) in lines {
            let lines = if *strong { 1 } else { 3 };
            let col = if *strong { t.fg } else { t.muted };
            let wide = b.measure(text, 13, false);
            let used = (wide / (self.l.edge - x - 8) + 1).min(lines);
            b.paragraph(text, [x, y, self.l.edge - x, used * 19 + 2], used, 13, col);
            y += used * 19 + 8
        }
    }
    pub(super) fn shot(&mut self, y: i32, c: &Config) {
        self.fresh();
        let Some(path) = self.p.back.tried.clone() else {
            return;
        };
        let w = &c.wallpapers;
        let lib = self.p.back.library.as_ref();
        let shot = lib.and_then(|l| l.shots.get(&path).cloned().flatten());
        let same = |s: &(String, i32, i32, Canvas)| s.0 == path && (s.1, s.2) == (w.blur, w.dim);
        if !self.p.back.soft.as_ref().is_some_and(same) {
            self.p.back.soft = shot.as_ref().map(|s| {
                let data = library::soften(s, w.blur, w.dim);
                let card = self.picture(SHOT, |c| c.pixels(&data, SHOT, [0, 0, c.w, c.h]));
                (path.clone(), w.blur, w.dim, card)
            })
        }
        if !self.shown(y, SHOT_HEIGHT) {
            return;
        }
        let area = [self.l.text, y + 4, SHOT[0], SHOT[1]];
        match &self.p.back.soft {
            Some(s) => self.b.place(&s.3, area),
            None => self
                .b
                .rect(self.l.text, y + 4, SHOT[0], SHOT[1], 10, self.surface),
        }
        let gray = shot.as_ref().is_some_and(|s| s.colors.is_empty());
        let note = match (w.colors, gray) {
            (true, true) => tr!("Es casi gris: VEIL conserva su acento."),
            (true, false) => tr!("VEIL ya muestra sus colores."),
            _ => tr!("VEIL conserva sus colores."),
        };
        let note = say!(
            "{note} El fondo del escritorio no cambia hasta que apliques.",
            "{note} The desktop wallpaper doesn’t change until you apply it."
        );
        self.beside(y, &[(file_name(&path), true), (note, false)]);
        if let Some(s) = shot {
            let x = self.l.text + SHOT[0] + 16;
            let n = s.colors.len().min(5) as i32;
            self.dots(x, y + 4 + SHOT[1] - 12, n * 18 - 6, &s.colors)
        }
    }
    pub(super) fn poster(&mut self, y: i32, c: &Config) {
        self.fresh();
        let Some(k) = self.p.back.known().cloned() else {
            return;
        };
        if !self.shown(y, SHOT_HEIGHT) {
            return;
        }
        let key = say!("grande {}", "large {}", k.scene.id);
        if !self.p.back.cards.contains_key(&key) {
            let file = k.dir.join(scene::PICTURE);
            let card = self.picture(SHOT, |c| {
                c.picture(&file.to_string_lossy(), [0, 0, c.w, c.h]);
            });
            self.p.back.cards.insert(key.clone(), card);
        }
        if let Some(card) = self.p.back.cards.get(&key) {
            self.b.place(card, [self.l.text, y + 4, SHOT[0], SHOT[1]])
        }
        let s = &k.scene;
        let author = match (s.author.as_str(), s.version.as_str()) {
            ("", "") => tr!("La agregaste vos").into(),
            ("", v) => say!("Versión {v}", "Version {v}"),
            (a, "") => say!("De {a}", "By {a}"),
            (a, v) => say!("De {a} · {v}", "By {a} · {v}"),
        };
        let used = self.p.back.used.get(&s.id);
        let used = used.map_or(
            tr!("Consumo: se mide mientras está encendida").into(),
            stage::describe,
        );
        self.beside(
            y,
            &[
                (author, true),
                (
                    say!(
                        "Recibe: {}. Nunca el teclado ni la red.",
                        "Receives: {}. Never the keyboard or the network.",
                        receives(s, c)
                    ),
                    false,
                ),
                (
                    say!(
                        "Hasta {} cuadros por segundo",
                        "Up to {} frames per second",
                        s.fps
                    ),
                    false,
                ),
                (used, false),
            ],
        )
    }
    /// Deslizador de una opción de una escena o de un widget.
    pub(super) fn range(&mut self, y: i32, h: i32, i: usize, o: &Opt, v: f64) {
        let widget = self.p.page == Page::Settings;
        let text = if o.step.fract() == 0. {
            format!("{v:.0}")
        } else {
            format!("{v:.2}")
                .trim_end_matches('0')
                .trim_end_matches(',')
                .replace('.', ",")
        };
        let part = ((v - o.min) / (o.max - o.min)) as f32;
        self.slider(
            y,
            h,
            Slider::Option(i),
            part,
            &o.label.to_lowercase(),
            &text,
            |d| match widget {
                true => Action::Desk(Do::Nudge(o.id.clone(), d)),
                false => Action::Wall(Wall::Nudge(o.id.clone(), d)),
            },
        );
        self.b
            .figures(&text, [self.l.edge - 54, y, 54, h], 13, self.t.fg, true)
    }
    pub(super) fn moment(&mut self, i: usize, y: i32, h: i32, c: &Config, show: bool) {
        let field = Field::Hour(i);
        self.input([self.l.control, y + 1, 70, h - 2], "hora", field, c, show);
        let area = [
            self.l.control + 76,
            y + 1,
            self.l.edge - self.l.control - 76 - 44,
            h - 2,
        ];
        self.button(
            area,
            tr!("Cambiar imagen…"),
            Action::Wall(Wall::MomentFile(i)),
            false,
        );
        self.icon(
            [self.l.edge - 38, y + 1, 38, h - 2],
            "\u{e74d}",
            tr!("Quitar este momento"),
            Action::Wall(Wall::DropMoment(i)),
            false,
        )
    }
    pub(super) fn backgrounds(&mut self, c: &Config) {
        let (b, t, l) = (self.b, self.t, self.l);
        let unit = c.unit();
        let tall = self.p.tall;
        let side = if l.slim { 40 } else { 184 };
        for (at, i) in ORDER.into_iter().enumerate() {
            let (name, icon) = TABS[i];
            let name = tr!(name);
            let [x, y, w, h] = [12, TOP + at as i32 * (unit + 4), side, unit + 2];
            let on = self.p.back.tab == i;
            if on {
                b.rect(x, y, w, h, t.inner, t.tile);
                b.rect(x, y + h / 2 - 8, 3, 16, 1, t.accent)
            }
            self.glow([x, y, w, h], t.inner);
            b.glyph(
                icon,
                [x + 6, y, 30, h],
                14,
                if on { t.accent } else { t.fg },
            );
            let act = Action::Wall(Wall::Tab(i));
            if l.slim {
                self.tip([x, y, w, h], name, act.clone())
            } else {
                b.text(name, [x + 40, y, w - 44, h], 13, t.fg, on, false)
            }
            self.push([x, y, w, h], name, act);
            self.tab(on)
        }
        let state = &self.p.back.now.state;
        let now = match (&state.slides, state.screens.first()) {
            (Some(_), _) => tr!("una presentación").to_owned(),
            (_, Some(s)) if s.file.is_empty() => tr!("un color liso").into(),
            (_, Some(s)) => stem(&s.file),
            _ => String::new(),
        };
        if !now.is_empty() && !l.slim {
            let y = TOP + ORDER.len() as i32 * (unit + 4) + 14;
            b.text(
                tr!("En Windows ahora"),
                [18, y, 178, 20],
                12,
                t.muted,
                false,
                false,
            );
            b.paragraph(&now, [18, y + 20, 178, 44], 2, 13, t.fg)
        }
        let (name, act) = (tr!("Volver al que tenía"), Action::Wall(Wall::Restore));
        if l.slim {
            self.icon([12, tall - 46, 40, 34], "\u{e7a7}", name, act, false)
        } else {
            self.button([12, tall - 46, 184, 34], name, act, false)
        }
        b.rect(side + 18, TOP, 1, tall - TOP - 12, 0, t.soft(0.12));
        let title = match self.p.back.tab {
            0 => self.p.back.tried.as_deref().map(stem),
            1 => self.p.back.known().map(|k| k.scene.name.clone()),
            _ => None,
        };
        let top = if let Some(title) = &title {
            self.heading(title);
            TOP + 42
        } else {
            TOP
        };
        self.rows_list(self.p.back_rows(c), top, unit, c);
        // Lo principal queda siempre a la vista, sin desplazar.
        let main = match (self.p.back.tab, self.p.back.known()) {
            (0, _) if title.is_some() => Some((tr!("Aplicar"), Action::Wall(Wall::Apply))),
            // Lo que se enciende en Videos se elige tocándolo.
            (1, Some(k)) if self.p.back.trial.is_none() => Some(if c.scenes.active == k.scene.id {
                (
                    crate::lang::pick("Apagar", "Turn off"),
                    Action::Wall(Wall::Off),
                )
            } else {
                (tr!("Encender"), Action::Wall(Wall::On(k.scene.id.clone())))
            }),
            _ => None,
        };
        let wide = l.edge - l.text - if main.is_some() { 144 } else { 10 };
        b.text(
            &self.p.status,
            [self.l.text - 6, tall - 47, wide, 34],
            13,
            t.muted,
            false,
            false,
        );
        if let Some((name, a)) = main {
            self.button([self.l.edge - 130, tall - 47, 130, 34], name, a, true)
        }
    }
}
