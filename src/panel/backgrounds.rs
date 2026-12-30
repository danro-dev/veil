//! Página Fondos: imágenes, escenas y presentación. Usa las mismas filas que Personalización.
use super::{settings::*, *};
use crate::{
    library::{self, Library},
    scene::{self, Opt},
    stage, wallpaper,
};
use std::{collections::HashMap, path::Path};
use toml::Value;

const CARD: [i32; 2] = [160, 90];
const STEP: [i32; 2] = [175, 124];
const SHOT: [i32; 2] = [320, 180];
/// Cuadros de tarjetas que se guardan dibujados.
const KEPT: usize = 60;
pub const TABS: [(&str, &str); 3] = [
    ("Imágenes", "\u{eb9f}"),
    ("Escenas", "\u{e8b2}"),
    ("Presentación", "\u{e786}"),
];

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
    Import,
    Create,
    Option(String, Value),
    Nudge(String, i32),
    File(String),
    Browser,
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
        self.tried = None;
        self.scene = None;
        self.soft = None;
        self.cards.clear();
        self.seen.clear()
    }
    pub fn known(&self) -> Option<&stage::Known> {
        self.scenes.get(self.scene?)
    }
    pub fn option(&self, id: &str) -> Option<(&scene::Scene, &scene::Opt)> {
        let s = &self.known()?.scene;
        Some((s, s.options.iter().find(|o| o.id == id)?))
    }
}
fn file_name(path: &str) -> String {
    let name = Path::new(path).file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
fn stem(path: &str) -> String {
    let name = Path::new(path).file_stem().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
fn permissions(s: &scene::Scene) -> String {
    let list: Vec<_> = s.permissions.iter().map(|g| g.label()).collect();
    if list.is_empty() {
        "nada".into()
    } else {
        list.join(", ")
    }
}
impl Panel {
    /// Quién más dibuja sobre el escritorio, o por qué una escena no se puede abrir.
    fn blocked(&self) -> Option<String> {
        if !self.back.browser {
            return Some(
                tr!("Las escenas necesitan WebView2, el navegador de Windows, y en este equipo no está. VEIL no lo descarga: se consigue en la página de Microsoft.")
                    .into(),
            );
        }
        let other = self.back.now.other.as_ref()?;
        Some(say!(
            "«{other}» ya dibuja el escritorio. VEIL no compite con otro programa: cerralo para ver acá una imagen o una escena.", "“{other}” is already drawing the desktop. VEIL doesn’t fight another program: close it to see an image or a scene here."
        ))
    }
    fn image_rows(&self, c: &Config) -> Vec<Row> {
        let mut rows = vec![];
        if let Some(why) = self.blocked().filter(|_| self.back.now.other.is_some()) {
            rows.push(Row::note(&why, 2))
        }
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
    fn slide_rows(&self, c: &Config) -> Vec<Row> {
        let w = &c.wallpapers;
        let video = c.scenes.active == "video" && !c.scenes.playlist.is_empty();
        let on = video || self.back.now.state.slides.is_some();
        let folder = if w.slides.is_empty() {
            tr!("Elegir…").to_owned()
        } else {
            file_name(&w.slides)
        };
        let mut rows = vec![
            Row::title(tr!("Presentación")),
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
            tr!("Videos MP4, M4V o WebM: VEIL los reproduce en orden o al azar. Si no hay videos, Windows alterna las fotos."),
            2,
        ));
        if video && !self.back.why.is_empty() {
            rows.push(Row::note(&self.back.why, 2));
        }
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
        let label = if left > 0 {
            say!("¿Se ve bien? · {left} s", "Does it look right? · {left} s")
        } else {
            tr!("¿Se vio bien?").into()
        };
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
        }
        rows.push(Row::new("", "", Kind::Scenes));
        rows.push(Row::new(
            tr!("Tus escenas"),
            "",
            Kind::Pair(
                tr!("Traer una carpeta…").into(),
                Action::Wall(Wall::Import),
                tr!("Crear una").into(),
                Action::Wall(Wall::Create),
            ),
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
                tr!("La escena tapa los iconos del escritorio mientras está encendida."),
                1,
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
        if self.screens.len() > 1 {
            rows.extend(self.screens.iter().enumerate().map(|(i, (id, name))| {
                let on = c.scenes.screens.is_empty() || c.scenes.screens.contains(id);
                Row::new(name, "", Kind::Switch(Action::Wall(Wall::Show(i)), on))
            }))
        }
        rows.push(Row::toggle(Toggle::SceneClicks, c));
        rows.push(Row::toggle(Toggle::Spectrum, c));
        rows.push(Row::note(
            tr!("Los clics también los reciben los iconos. Para el ritmo se mide el sonido que sale por los parlantes en 32 barras y se descarta: no se guarda ni sale del equipo."),
            2,
        ));
        rows
    }
    fn detail_rows(&self, c: &Config) -> Vec<Row> {
        let Some(k) = self.back.known() else {
            return vec![];
        };
        let s = &k.scene;
        let mut rows = self.trial_rows();
        rows.push(Row::new("", "", Kind::Poster));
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
        rows.extend(s.options.iter().enumerate().map(|(i, o)| {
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
        }));
        rows
    }
    /// Filas de lo que se está mirando.
    fn back_rows(&self, c: &Config) -> Vec<Row> {
        match self.back.tab {
            0 if self.back.tried.is_some() => self.try_rows(c),
            0 => self.image_rows(c),
            1 if self.back.scene.is_some() => self.detail_rows(c),
            1 => self.scene_rows(c),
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
        out
    }
}
/// Alto de una galería de tarjetas, tres por fila.
pub(super) fn cards_height(n: usize) -> i32 {
    (n as i32 + 2) / 3 * STEP[1] + 8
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
        if back.wide != self.b.w {
            back.wide = self.b.w;
            back.cards.clear();
            back.soft = None
        }
    }
    /// Tarjeta de una galería. Devuelve si está a la vista.
    fn card(&mut self, i: usize, y: i32, key: &str, name: &str, on: bool) -> (Area, bool) {
        let i = i as i32;
        let (x, y) = (TEXT + i % 3 * STEP[0], y + 4 + i / 3 * STEP[1]);
        let area = [x, y, CARD[0], CARD[1] + 26];
        let shown = self.shown(y, area[3]);
        if shown {
            let (b, t) = (self.b, self.t);
            match self.p.back.cards.get(key) {
                Some(card) => b.place(card, [x, y, CARD[0], CARD[1]]),
                None => b.rect(x, y, CARD[0], CARD[1], 10, self.surface),
            }
            let around = [x - 3, y - 3, CARD[0] + 6, CARD[1] + 6];
            if on {
                b.stroke(around, 13, 2., t.accent)
            } else if self.p.over.is_some_and(|o| o.0 == area) {
                b.stroke(around, 13, 1., t.soft(0.5))
            }
            if !name.is_empty() {
                b.text(name, [x, y + CARD[1] + 3, CARD[0], 24], 13, t.fg, on, true)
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
        for (i, path) in lib.files.iter().enumerate() {
            let shot = lib.shots.get(path).cloned().flatten();
            let on = used.contains(&path.to_lowercase());
            let row = y + 4 + i as i32 / 3 * STEP[1];
            let visible = self.shown(row, STEP[1]);
            if visible {
                self.p.back.seen.push(path.clone());
                if let Some(shot) = shot
                    .as_ref()
                    .filter(|_| !self.p.back.cards.contains_key(path))
                {
                    let card =
                        self.picture(CARD, |c| c.pixels(&shot.pixels, SHOT, [0, 0, c.w, c.h]));
                    self.p.back.cards.insert(path.clone(), card);
                }
            }
            let (area, _) = self.card(i, y, path, "", on);
            let [x, top, ..] = area;
            if visible {
                match &shot {
                    Some(s) => self.dots(x, top + CARD[1] + 14, CARD[0], &s.colors),
                    // Ya se intentó y Windows no la pudo abrir.
                    None if lib.shots.contains_key(path) => {
                        let area = [x, top, CARD[0], CARD[1]];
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
        for i in 0..self.p.back.scenes.len() {
            let k = self.p.back.scenes[i].clone();
            let key = say!("escena {}", "scene {}", k.scene.id);
            let row = y + 4 + i as i32 / 3 * STEP[1];
            if self.shown(row, STEP[1]) && !self.p.back.cards.contains_key(&key) {
                let file = k.dir.join(scene::PICTURE);
                let card = self.picture(CARD, |c| {
                    c.picture(&file.to_string_lossy(), [0, 0, c.w, c.h]);
                });
                self.p.back.cards.insert(key.clone(), card);
            }
            let on = c.scenes.active == k.scene.id;
            let (area, _) = self.card(i, y, &key, &k.scene.name, on);
            let name = say!(
                "Escena {}. Recibe {}",
                "Scene {}. Receives {}",
                k.scene.name,
                permissions(&k.scene)
            );
            self.push(area, &name, Action::Wall(Wall::Scene(i)));
            self.option(true, on)
        }
    }
    /// Imagen grande a la izquierda y texto a la derecha.
    fn beside(&mut self, y: i32, lines: &[(String, bool)]) {
        let (b, t) = (self.b, self.t);
        let (x, mut y) = (TEXT + SHOT[0] + 16, y + 4);
        for (text, strong) in lines {
            let lines = if *strong { 1 } else { 3 };
            let col = if *strong { t.fg } else { t.muted };
            let wide = b.measure(text, 13, false);
            let used = (wide / (EDGE - x - 8) + 1).min(lines);
            b.paragraph(text, [x, y, EDGE - x, used * 19 + 2], used, 13, col);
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
        let area = [TEXT, y + 4, SHOT[0], SHOT[1]];
        match &self.p.back.soft {
            Some(s) => self.b.place(&s.3, area),
            None => self.b.rect(TEXT, y + 4, SHOT[0], SHOT[1], 10, self.surface),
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
            let x = TEXT + SHOT[0] + 16;
            let n = s.colors.len().min(5) as i32;
            self.dots(x, y + 4 + SHOT[1] - 12, n * 18 - 6, &s.colors)
        }
    }
    pub(super) fn poster(&mut self, y: i32) {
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
            self.b.place(card, [TEXT, y + 4, SHOT[0], SHOT[1]])
        }
        let s = &k.scene;
        let author = match (s.author.as_str(), s.version.as_str()) {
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
                        permissions(s)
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
            .figures(&text, [EDGE - 54, y, 54, h], 13, self.t.fg, true)
    }
    pub(super) fn moment(&mut self, i: usize, y: i32, h: i32, c: &Config, show: bool) {
        let field = Field::Hour(i);
        self.input([CONTROL, y + 1, 70, h - 2], "hora", field, c, show);
        let area = [CONTROL + 76, y + 1, EDGE - CONTROL - 76 - 44, h - 2];
        self.button(
            area,
            tr!("Cambiar imagen…"),
            Action::Wall(Wall::MomentFile(i)),
            false,
        );
        self.icon(
            [EDGE - 38, y + 1, 38, h - 2],
            "\u{e74d}",
            tr!("Quitar este momento"),
            Action::Wall(Wall::DropMoment(i)),
            false,
        )
    }
    pub(super) fn backgrounds(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let unit = c.unit();
        let tall = self.p.tall;
        for (i, (name, icon)) in TABS.into_iter().enumerate() {
            let name = tr!(name);
            let [x, y, w, h] = [12, TOP + i as i32 * (unit + 4), 184, unit + 2];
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
            b.text(name, [x + 40, y, w - 44, h], 13, t.fg, on, false);
            self.push([x, y, w, h], name, Action::Wall(Wall::Tab(i)));
            self.tab(on)
        }
        let state = &self.p.back.now.state;
        let now = match (&state.slides, state.screens.first()) {
            (Some(_), _) => tr!("una presentación").to_owned(),
            (_, Some(s)) if s.file.is_empty() => tr!("un color liso").into(),
            (_, Some(s)) => stem(&s.file),
            _ => String::new(),
        };
        if !now.is_empty() {
            let y = TOP + 3 * (unit + 4) + 14;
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
        self.button(
            [12, tall - 46, 184, 34],
            tr!("Volver al que tenía"),
            Action::Wall(Wall::Restore),
            false,
        );
        b.rect(202, TOP, 1, tall - TOP - 12, 0, t.soft(0.12));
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
        let wide = if main.is_some() { 360 } else { 500 };
        b.text(
            &self.p.status,
            [TEXT - 6, tall - 47, wide, 34],
            13,
            t.muted,
            false,
            false,
        );
        if let Some((name, a)) = main {
            self.button([EDGE - 130, tall - 47, 130, 34], name, a, true)
        }
    }
}
