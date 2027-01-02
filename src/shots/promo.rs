//! Piezas sueltas y sin fondo para el video de presentación:
//! `--preview --aislado <carpeta> --capturas --promo [--pieza temas,isla,…]`. Quedan en `<carpeta>\capturas`.
//! El texto va en inglés, la hora es siempre la misma y las aplicaciones llevan dibujos propios.
use super::*;
use crate::{
    mascot::{cast, stage, Mood, Puppet, Who},
    panel::{self, Pick},
    plates,
};
use std::io::Write;

/// Escritorio entero y su escala.
const DESK: ([i32; 2], f32) = ([3840, 2160], 2.);
/// Las piezas sueltas salen más grandes: en el video se ven de cerca.
const CLOSE: ([i32; 2], f32) = ([5760, 3240], 3.);
/// Cielo de arriba y de abajo, sol, cerro lejano y cerro cercano.
type Dusk = [u32; 5];
/// Tema, si va oscuro, y el paisaje que le queda bien.
const THEMES: [(&str, bool, Dusk); 8] = [
    (
        "horizonte",
        true,
        [
            0xff1a_2145,
            0xffe0_8a6b,
            0xffff_d9a0,
            0xff80_567a,
            0xff12_152b,
        ],
    ),
    (
        "rosa",
        false,
        [
            0xffff_c9de,
            0xffff_f1ee,
            0xffff_ffff,
            0xfff6_b3cc,
            0xffa9_4f7c,
        ],
    ),
    (
        "liquido",
        true,
        [
            0xff08_1230,
            0xff3f_78b4,
            0xffdf_f1ff,
            0xff2d_5688,
            0xff05_0a1a,
        ],
    ),
    (
        "coquette",
        false,
        [
            0xfff7_d6d6,
            0xfffd_f3ea,
            0xfff7_b1bd,
            0xfff0_bfc4,
            0xff97_5560,
        ],
    ),
    (
        "neon",
        true,
        [
            0xff0b_0320,
            0xffb4_197f,
            0xffff_6ab4,
            0xff4c_1174,
            0xff07_021a,
        ],
    ),
    (
        "algodon",
        false,
        [
            0xffb4_d2ff,
            0xffff_d8ef,
            0xffff_f3c9,
            0xffcc_c0f5,
            0xff78_78c0,
        ],
    ),
    (
        "onix",
        true,
        [
            0xff09_090b,
            0xff45_454c,
            0xfff4_f4f4,
            0xff2c_2c31,
            0xff04_0405,
        ],
    ),
    (
        "matcha",
        false,
        [
            0xffd9_e5c0,
            0xfffa_f4df,
            0xffff_fbe6,
            0xffb3_c489,
            0xff3b_5730,
        ],
    ),
];
/// Nombre, dibujo y si está abierta.
const APPS: [(&str, &str, bool); 10] = [
    ("Files", "carpeta", true),
    ("Browser", "navegador", true),
    ("Mail", "correo", false),
    ("Notes", "notas", true),
    ("Code", "codigo", true),
    ("Chat", "chat", false),
    ("Music", "musica", true),
    ("Photos", "fotos", false),
    ("Studio", "diseno", false),
    ("Settings", "ajustes", false),
];

fn asked(name: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != name);
    args.nth(1)
}
/// Sin el borde vacío: el recorte va justo a lo que se ve.
fn trim(b: &Canvas) -> Canvas {
    let data = b.snapshot();
    let (w, h) = (b.w as usize, b.h as usize);
    let seen = |x: usize, y: usize| data[(y * w + x) * 4 + 3] > 2;
    let row = |y: &usize| (0..w).any(|x| seen(x, *y));
    let column = |x: &usize| (0..h).any(|y| seen(*x, y));
    let (Some(top), Some(left)) = ((0..h).find(row), (0..w).find(column)) else {
        return Canvas::new(1, 1);
    };
    let bottom = (0..h).rev().find(row).unwrap_or(top) + 1;
    let right = (0..w).rev().find(column).unwrap_or(left) + 1;
    part(
        b,
        [
            left as i32,
            top as i32,
            (right - left) as i32,
            (bottom - top) as i32,
        ],
    )
}
fn part(b: &Canvas, [x, y, w, h]: [i32; 4]) -> Canvas {
    let out = Canvas::new(w, h);
    out.clear();
    out.place(b, [-x, -y, b.w, b.h]);
    out
}
fn keep(b: &Canvas, name: &str) {
    let file = paths::root().join("capturas").join(format!("{name}.png"));
    b.export(&file).unwrap();
    println!("Pieza: {name} {}×{}", b.w, b.h)
}

impl Ui {
    fn stage(&mut self, ([w, h], scale): ([i32; 2], f32)) {
        let all = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let screen = crate::Display {
            id: 0,
            work: all,
            free: all,
            bounds: all,
            scale,
        };
        *crate::STAGE.lock().unwrap() = Some(screen);
        self.layout()
    }
    /// Configuración de fábrica con un tema, y el fondo que lo acompaña.
    fn promo_theme(&mut self, id: &str, dark: bool, dusk: Dusk) -> [Canvas; 2] {
        let base = Config::parse(include_str!("../../config.example.toml")).unwrap();
        self.c = panel::dressed(&base, id, true);
        self.c.mode = if dark { "dark" } else { "light" }.into();
        self.c.language = crate::lang::pick("es", "en").into();
        if self.c.icon_style == "original" {
            self.c.icon_style = "gradient".into()
        }
        self.cache = Cache::default();
        let clear = landscape_in(size(), dusk);
        self.soften(clear)
    }
    pub fn take_promo(&mut self) {
        let own = crate::lang::pick("es", "en");
        self.panel.factory.language = own.into();
        crate::ambient::hold(10, 8, 0);
        let what = asked("--pieza").unwrap_or("todo".into());
        let see = |name: &str| what == "todo" || what.split(',').any(|v| v == name);
        self.apps = APPS
            .iter()
            .enumerate()
            .map(|(i, (name, sign, open))| Entry {
                name: (*name).into(),
                path: format!("{}{sign}", plates::SAMPLE),
                key: name.to_lowercase(),
                windows: open
                    .then(|| Window {
                        id: WindowId {
                            hwnd: i as isize + 1,
                            pid: 0,
                            thread: 0,
                        },
                        title: (*name).into(),
                        monitor: 0,
                        minimized: false,
                    })
                    .into_iter()
                    .collect(),
                pinned: true,
            })
            .collect();
        self.active = 4;
        if see("temas") {
            self.promo_desks()
        }
        let (id, dark, dusk) = THEMES[0];
        self.stage(CLOSE);
        let _ = self.promo_theme(id, dark, dusk);
        self.layout();
        if see("dock") {
            self.promo_dock()
        }
        let _ = self.promo_theme(id, dark, dusk);
        self.stage(CLOSE);
        if see("widgets") {
            self.promo_widgets()
        }
        if see("isla") {
            self.promo_island(&|b, n| keep(&trim(b), n))
        }
        if see("paginas") {
            self.promo_pages()
        }
        if see("charla") {
            self.promo_chat()
        }
        if see("barra") {
            // La barra de cerca, con la mascota en su lugar.
            self.stage(([7680, 4320], 6.));
            stage::pick("robot", false);
            stage::pose(Mood::Joy);
            self.topbar();
            keep(&part(&self.bar, [0, 0, 2400, self.bar.h]), "barra-vel");
            self.stage(CLOSE)
        }
        if see("mascotas") {
            self.promo_pets()
        }
        if what == "actuar" {
            self.promo_act()
        }
    }
    /// El mismo escritorio con ocho temas: cambia la piel y nada se mueve.
    fn promo_desks(&mut self) {
        const WIDGETS: [(&str, [i32; 2], &str); 5] = [
            ("clock", [0, 0], "large"),
            ("weather", [-1, 0], "medium"),
            ("calendar", [-1, 2], "medium"),
            ("music:vinyl", [0, 3], "medium"),
            ("system:rings", [-1, 4], "medium"),
        ];
        self.stage(DESK);
        for (i, (id, dark, dusk)) in THEMES.into_iter().enumerate() {
            let [clear, soft] = self.promo_theme(id, dark, dusk);
            self.shot_sky();
            self.layout();
            let sheet = Sheet::new(&clear, &soft);
            self.shot_widgets(&sheet, &WIDGETS);
            self.shot_frame(&sheet, None);
            keep(&sheet.all, &format!("tema-{}", i + 1))
        }
    }
    fn promo_dock(&mut self) {
        self.targets = Default::default();
        self.media_in.set(true, false);
        self.m.hover = None;
        self.l.tick(&mut self.m, &self.c, 1.);
        for (i, style) in ["gradient", "glass", "neon", "clay"]
            .into_iter()
            .enumerate()
        {
            self.c.icon_style = style.into();
            self.cache = Cache::default();
            self.layout();
            self.render();
            let b = trim(&self.canvas);
            keep(&b, &format!("iconos-{}", i + 1));
            if i == 0 {
                keep(&b, "dock")
            }
        }
        // La barra y la ola del puntero, a la escala del escritorio.
        self.c.icon_style = "gradient".into();
        self.cache = Cache::default();
        self.stage(DESK);
        self.topbar();
        keep(&trim(&self.bar), "barra");
        const FRAMES: i32 = 90;
        for i in 0..FRAMES {
            self.m.hover = wave(i as f32 / FRAMES as f32);
            self.l.tick(&mut self.m, &self.c, 1. / 30.);
            self.render();
            let o = self.dock_origin;
            let b = Canvas::new(2160, 480);
            b.clear();
            b.place(
                &self.canvas,
                [o.x - 840, o.y - 1680, self.canvas.w, self.canvas.h],
            );
            let file = paths::root()
                .join("capturas")
                .join(format!("dock-{i:03}.png"));
            b.export(&file).unwrap()
        }
        self.m.hover = None;
        println!("Dock: {FRAMES} cuadros")
    }
    fn promo_card(&mut self, name: &str) {
        self.card_layout();
        self.panel();
        while self.panel.thumbs.pending {
            self.panel()
        }
        // Los iconos de muestra se leen en otro hilo.
        for _ in 0..8 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if self.panel.icons.settle() {
                self.panel()
            }
        }
        keep(&trim(&self.card), name)
    }
}
impl Ui {
    /// Cada widget como objeto, sin el escritorio detrás.
    fn promo_widgets(&mut self) {
        type Piece = (
            &'static str,
            &'static str,
            &'static str,
            &'static [(&'static str, &'static str)],
        );
        const LIST: [Piece; 16] = [
            ("reloj", "clock", "large", &[("design", "dial")]),
            ("reloj-digital", "clock", "large", &[("design", "flat")]),
            ("paletas", "clock", "large", &[("design", "flap")]),
            ("reloj-valvulas", "clock", "large", &[("design", "nixie")]),
            ("clima", "weather", "large", &[("design", "window")]),
            ("calendario", "calendar", "medium", &[]),
            ("musica", "music", "medium", &[("design", "vinyl")]),
            ("casete", "music", "medium", &[("design", "tape")]),
            ("anillos", "system", "large", &[("design", "rings")]),
            ("fotos", "photos", "medium", &[("design", "polaroid")]),
            ("luna", "moon", "medium", &[("design", "sky")]),
            ("mascota", "pet", "medium", &[]),
            ("notas", "notes", "small", &[("design", "sticky")]),
            ("tareas", "tasks", "small", &[("design", "pad")]),
            ("perilla", "volume", "medium", &[("design", "knob")]),
            ("foco", "pomodoro", "small", &[("design", "cooker")]),
        ];
        self.shot_sky();
        let behind = self.t.bg | 0xff00_0000;
        for (name, kind, size, options) in LIST {
            let mut spot = Spot {
                size: size.into(),
                ..desk::sample(kind)
            };
            for (key, value) in options {
                spot.options
                    .insert((*key).into(), toml::Value::from(*value));
            }
            let picture = if kind == "photos" {
                self.desk_sample(&spot, CLOSE.1)
            } else {
                self.desk_picture(&spot, CLOSE.1, behind)
            };
            keep(&trim(&picture), &format!("widget-{name}"))
        }
    }
    /// Paneles, menús y páginas, una por vez.
    fn promo_pages(&mut self) {
        self.panel.status.clear();
        self.panel.binding.clear();
        self.dress_icons();
        // El calendario lleno y el mismo sin nada: de la diferencia salen los eventos que caen.
        for (busy, name) in [(true, "calendario"), (false, "calendario-vacio")] {
            self.panel.open(Page::Agenda);
            self.panel.board = crate::agenda::sample::promo(busy);
            self.promo_card(name)
        }
        crate::agenda::sample::promo(true);
        self.panel.open(Page::Controls);
        self.promo_card("controles");
        self.panel.open(Page::Media);
        self.promo_card("musica");
        self.panel.open(Page::Weather);
        self.shot_sky();
        self.promo_card("clima");
        self.promo_talk();
        self.panel.open(Page::Settings);
        self.fill_settings();
        self.panel.view = View::Rows;
        for (name, at, tab) in [
            ("personalizacion", section::LOOK, 0),
            ("iconos-galeria", section::LOOK, 3),
            ("conexiones", section::LINKS, 0),
            ("inicio", section::HOME, 0),
        ] {
            self.panel.section = at;
            if at == section::LINKS {
                self.panel.show_links(&mut self.c, false)
            }
            (self.panel.tab, self.panel.scroll) = (tab, 0);
            self.promo_card(name)
        }
        self.panel.open(Page::Backgrounds);
        self.fill_screens();
        self.sample_walls();
        self.panel.back.now.state = Default::default();
        self.panel.back.tab = 1;
        self.c.scenes.active = "sakura".into();
        self.promo_card("fondos");
        for (i, kind) in ["dock", "bar_back", "flower"].into_iter().enumerate() {
            let b = crate::menu::picture(kind, &self.c, &self.t, CLOSE.1, &mut self.cache);
            keep(&trim(&b), &format!("menu-{}", i + 1))
        }
        self.promo_finder()
    }
    fn promo_finder(&mut self) {
        let list: Vec<_> = APPS
            .iter()
            .map(|(name, sign, _)| App {
                name: (*name).into(),
                path: format!("{}{sign}", plates::SAMPLE),
                key: name.to_lowercase(),
                folder: String::new(),
            })
            .collect();
        self.view.search.set_apps(&list);
        self.view.search.finder.files = false;
        self.show_page(Page::Launcher);
        self.view.user = "VEIL".into();
        for (name, text) in [("lanzador", ""), ("buscador", "set")] {
            self.view.search.write(text, &self.apps);
            self.view.fill(&self.c, &self.apps, false);
            self.view.render(&mut self.cache, &self.t, &self.c, false);
            keep(&trim(&self.view.canvas), name)
        }
        self.view.close()
    }
    /// Lo nuevo de la conversación: vacía, con una tabla, con una página hecha y eligiendo el modelo.
    fn promo_chat(&mut self) {
        for (pet, mood, case, name) in [
            ("robot", Mood::Hello, 28, "charla-hola"),
            ("cat", Mood::Hello, 28, "charla-hola-gato"),
            ("robot", Mood::Glad, 21, "charla-tabla"),
            ("robot", Mood::Joy, 30, "charla-pagina"),
            ("robot", Mood::Write, 22, "charla-escribe"),
            ("robot", Mood::Hello, 0, "charla-empezar"),
            ("robot", Mood::Glad, 10, "charla-agenda"),
            ("robot", Mood::Idle, 11, "charla-permiso"),
            ("robot", Mood::Glad, 27, "charla-27"),
        ] {
            stage::pick(pet, false);
            stage::pose(mood);
            self.panel.talk.pet.away();
            self.panel.open(Page::Mind);
            self.panel.sample_mind(case);
            self.panel.talk.who = "OpenRouter";
            self.panel.talk.place = "openrouter.ai".into();
            self.panel.talk.model = "openrouter/free".into();
            for card in &mut self.panel.talk.cards {
                card.text = card.text.replace("api.anthropic.com", "openrouter.ai")
            }
            self.promo_card(name)
        }
        stage::pick("robot", false);
        self.panel.open(Page::Settings);
        self.panel.section = section::LINKS;
        self.panel.view = View::Pick(Pick::Model);
        self.panel.show_links(&mut self.c, false);
        self.panel.show_models(&mut self.c, 4);
        self.promo_card("modelos");
        self.panel.view = View::Rows
    }
    /// La mascota actuando un guion: `actuacion.txt` trae, por cuadro, quién es, su estado, cuánto
    /// abre la boca y hacia dónde mira. Deja los cuadros crudos en `actuacion.raw`.
    fn promo_act(&mut self) {
        let root = paths::root().join("capturas");
        let text = std::fs::read_to_string(root.join("actuacion.txt")).unwrap();
        let raw = std::fs::File::create(root.join("actuacion.raw")).unwrap();
        let mut raw = std::io::BufWriter::new(raw);
        let mut cast = [Puppet::new(Who::Robot), Puppet::new(Who::Cat)];
        let b = Canvas::new(720, 1000);
        for line in text.lines() {
            let v: Vec<_> = line.split(' ').collect();
            let n: usize = v[0].parse().unwrap();
            let mood = crate::mascot::MOODS
                .into_iter()
                .find(|m| format!("{m:?}") == v[1])
                .expect("estado desconocido");
            let p = &mut cast[n];
            if p.mood != mood {
                p.set(mood)
            }
            p.level = v[2].parse().unwrap();
            let [x, y] = [v[3], v[4]].map(|x| x.parse::<f32>().unwrap());
            p.pointer = (x != 0. || y != 0.).then_some([x, y]);
            p.step(1. / 60.);
            b.clear();
            cast::paint(&b, p, &self.t, [360., 940.], 620.);
            raw.write_all(&b.snapshot()).unwrap()
        }
        println!("Actuación: {} cuadros", text.lines().count())
    }
    /// Cada mascota en marcha y sin fondo, un cuadro cada sesentavo de segundo.
    fn promo_pets(&mut self) {
        const ACT: [(Mood, u32); 9] = [
            (Mood::Idle, 40),
            (Mood::Hello, 110),
            (Mood::Idle, 40),
            (Mood::Listen, 70),
            (Mood::Think, 100),
            (Mood::Write, 70),
            (Mood::Talk, 110),
            (Mood::Joy, 110),
            (Mood::Glad, 60),
        ];
        let folder = paths::root().join("capturas").join("mascotas");
        std::fs::create_dir_all(&folder).unwrap();
        for (who, name) in [(Who::Robot, "vel"), (Who::Cat, "tul")] {
            let mut p = Puppet::new(who);
            let mut raw = std::fs::File::create(folder.join(format!("{name}.raw"))).unwrap();
            let (mut n, mut list) = (0, String::new());
            for (mood, frames) in ACT {
                p.set(mood);
                list += &format!("{n} {mood:?}\n");
                for i in 0..frames {
                    // Una voz que sube y baja, como al hablar de verdad.
                    let t = i as f32 / 60.;
                    p.level = if mood == Mood::Talk {
                        (0.5 + 0.5 * (t * 19.).sin()) * (0.6 + 0.4 * (t * 5.3).sin())
                    } else {
                        0.
                    };
                    p.step(1. / 60.);
                    let b = Canvas::new(720, 1000);
                    b.clear();
                    cast::paint(&b, &p, &self.t, [360., 940.], 620.);
                    // Crudo: pasarlos a PNG de a uno tarda más que dibujarlos.
                    raw.write_all(&b.snapshot()).unwrap();
                    n += 1
                }
            }
            std::fs::write(folder.join(format!("{name}.txt")), list).unwrap();
            println!("Mascota: {name}, {n} cuadros")
        }
    }
    /// La conversación que se ve en el video: son tres cosas que VEIL hace de verdad.
    fn promo_talk(&mut self) {
        self.panel.open(Page::Mind);
        self.panel.sample_mind(1);
        self.panel.promo_mind(crate::island::talk());
        self.promo_card("asistente")
    }
}
/// Entra por la izquierda, recorre los iconos, vuelve hasta la mitad y se va.
fn wave(at: f32) -> Option<f32> {
    let ease = |t: f32| (1. - (t * std::f32::consts::PI).cos()) / 2.;
    match at {
        t if t < 0.55 => Some(9.4 * ease(t / 0.55) + 0.6),
        t if t < 0.8 => Some(10. - 5.6 * ease((t - 0.55) / 0.25)),
        _ => None,
    }
}
