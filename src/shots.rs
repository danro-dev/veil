//! Las seis capturas del README, con fondo, tapa, notas y aplicaciones inventados o de Windows.
//! Se rehacen con `build.cmd run --locked -- --preview --aislado <carpeta> --capturas`, que las deja
//! en `<carpeta>\capturas`; las que se publican van en `docs/capturas`. Con `--movimiento` salen los
//! cuadros de las animadas, que arma `docs/desarrollo/plan/recetas/portada.py`.
mod promo;
mod themes;
use crate::lang::pick;
use crate::{
    apps::App,
    desk::{self, under, Spot},
    draw::{Cache, Canvas},
    glass::Shape,
    library, media,
    panel::{section, Page, View},
    paths, rest,
    shell::{Entry, Window, WindowId},
    system, theme, Config, Theme, Ui,
};
use windows_sys::Win32::Foundation::RECT;

const SIZE: [i32; 2] = [1920, 1080];
const ALL: RECT = RECT {
    left: 0,
    top: 0,
    right: SIZE[0],
    bottom: SIZE[1],
};
/// Medida de la captura: la de la pantalla inventada, si hay una.
fn size() -> [i32; 2] {
    let stage = *crate::STAGE.lock().unwrap();
    stage.map_or(SIZE, |d| [d.bounds.right, d.bounds.bottom])
}
fn all() -> RECT {
    let [right, bottom] = size();
    RECT {
        right,
        bottom,
        ..ALL
    }
}
/// Cómo se llaman en inglés las que Windows traduce.
fn called(name: &'static str) -> String {
    let english = match name {
        "Explorador de archivos" => "File Explorer",
        "Bloc de notas" => "Notepad",
        "Calculadora" => "Calculator",
        "Reproductor multimedia" => "Media Player",
        "Reloj" => "Clock",
        "Configuración" => "Settings",
        name => name,
    };
    pick(name, english).into()
}
/// Aplicaciones que trae Windows: nombre, identificador y si está abierta.
const APPS: [(&str, &str, bool); 9] = [
    ("Explorador de archivos", "Microsoft.Windows.Explorer", true),
    ("Microsoft Edge", "MSEdge", true),
    (
        "Terminal",
        "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
        false,
    ),
    (
        "Bloc de notas",
        "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
        true,
    ),
    (
        "Calculadora",
        "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
        false,
    ),
    ("Paint", "Microsoft.Paint_8wekyb3d8bbwe!App", false),
    (
        "Reproductor multimedia",
        "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
        true,
    ),
    ("Reloj", "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App", false),
    (
        "Configuración",
        "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
        false,
    ),
];

/// Cerros al atardecer o a la mañana, dibujados acá: nadie más tiene derechos sobre la imagen.
fn landscape(size: [i32; 2], day: bool) -> Canvas {
    let tones = if day {
        [
            0xff9c_c4e4,
            0xfff6_e3cf,
            0xffff_f6e0,
            0xffb7_cbdc,
            0xff3f_6a78,
        ]
    } else {
        [
            0xff1a_2145,
            0xffe0_8a6b,
            0xffff_d9a0,
            0xff80_567a,
            0xff12_152b,
        ]
    };
    landscape_in(size, tones)
}
/// Cielo de arriba y de abajo, sol, cerro lejano y cerro cercano.
fn landscape_in([w, h]: [i32; 2], [high, low, sun, far_hill, near_hill]: [u32; 5]) -> Canvas {
    let b = Canvas::new(w, h);
    let (sky, hills) = ([high, low], [far_hill, near_hill]);
    b.gradient([0, 0, w, h * 7 / 10], 0, sky[0], sky[1], 90.);
    b.rect(0, h * 7 / 10 - 1, w, h, 0, sky[1]);
    let (d, [x, y]) = (h / 7, [w * 72 / 100, h * 33 / 100]);
    for i in (1..=12).rev() {
        let r = d + i * h / 40;
        b.rect(x - r / 2, y - r / 2, r, r, r, theme::alpha(sun, 0.035))
    }
    b.rect(x - d / 2, y - d / 2, d, d, d, sun);
    const LAYERS: i32 = 6;
    for i in 0..LAYERS {
        let far = i as f32 / (LAYERS - 1) as f32;
        let base = h as f32 * (0.56 + 0.075 * i as f32);
        let tall = h as f32 * (0.10 - 0.035 * far);
        let wave = |x: f32| {
            let at = x / w as f32 * std::f32::consts::TAU + i as f32 * 1.9;
            (at * (1.1 + far)).sin() * 0.6 + (at * 2.7 + 1.).sin() * 0.28 + (at * 6.3).sin() * 0.08
        };
        let mut line = vec![[0., h as f32]];
        line.extend(
            (0..=w / 6)
                .map(|x| (x * 6) as f32)
                .map(|x| [x, base - tall * wave(x)]),
        );
        line.push([w as f32, h as f32]);
        b.shape(&line, theme::mix(hills[0], hills[1], far) | 0xff00_0000)
    }
    b
}
fn cover() -> media::Cover {
    const SIDE: i32 = 256;
    let b = landscape([SIDE, SIDE], false);
    let pixels = b.snapshot();
    media::Cover {
        key: 7,
        pixels,
        color: Some(0xffe0_8a6b),
    }
}

/// El escritorio y lo mismo desenfocado, que es lo que se ve detrás del cristal.
struct Sheet {
    all: Canvas,
    soft: Canvas,
}
impl Sheet {
    fn new(clear: &Canvas, soft: &Canvas) -> Self {
        let copy = |from: &Canvas| {
            let b = Canvas::new(from.w, from.h);
            b.place(from, [0, 0, from.w, from.h]);
            b
        };
        Self {
            all: copy(clear),
            soft: copy(soft),
        }
    }
    /// En la aplicación lo hace la composición de Windows, que acá no hay.
    fn frost(&self, [x, y, w, h]: [i32; 4], r: i32) {
        let part = Canvas::new(w, h);
        part.place(&self.soft, [-x, -y, self.soft.w, self.soft.h]);
        self.all.photo(&part.snapshot(), [w, h], [x, y, w, h], r)
    }
    fn put(&self, from: &Canvas, [x, y]: [i32; 2]) {
        self.all.place(from, [x, y, from.w, from.h])
    }
    fn pane(&self, from: &Canvas, [x, y]: [i32; 2], r: i32) {
        self.all.shadow([x, y, from.w, from.h], r, 28, 0x5000_0000);
        self.frost([x, y, from.w, from.h], r);
        self.put(from, [x, y])
    }
    /// Solo una parte, para los cuadros de una animación.
    fn save_part(&self, name: &str, [x, y, w, h]: [i32; 4]) {
        let part = Canvas::new(w, h);
        part.place(&self.all, [-x, -y, self.all.w, self.all.h]);
        let file = paths::root().join("capturas").join(format!("{name}.png"));
        part.export(&file).unwrap()
    }
    fn save(&self, name: &str) {
        let file = paths::root().join("capturas").join(format!("{name}.png"));
        self.all.export(&file).unwrap();
        println!("Captura: {name}")
    }
}

impl Ui {
    fn shot_ground(&mut self, day: bool) -> [Canvas; 2] {
        self.soften(landscape(size(), day))
    }
    /// Pone ese fondo y saca lo que se ve detrás del cristal.
    fn soften(&mut self, clear: Canvas) -> [Canvas; 2] {
        let file = paths::root().join("fondo-captura.png");
        clear.export(&file).unwrap();
        self.t = Theme::with(&self.c, &file.display().to_string(), true);
        crate::draw::font(&self.t.font);
        let [w, h] = size();
        let (own, data) = library::softened(&file, w as u32, 30 * w / SIZE[0], 0).unwrap();
        let soft = Canvas::new(w, h);
        soft.pixels(&data, own, [0, 0, w, h]);
        [clear, soft]
    }
    /// Un clima inventado: en las capturas no se le pregunta nada a nadie.
    fn shot_sky(&mut self) {
        let now = crate::ambient::unix();
        let mut r = crate::weather::Report::sample(now);
        (r.sunrise, r.sunset) = (now - 5 * 3600, now + 8 * 3600);
        (r.now.sky, r.now.night) = (crate::weather::Sky::Few, false);
        self.c.weather.on = true;
        self.c.weather.place.clone_from(&r.place);
        self.desk.out.weather = Some(r.clone());
        self.panel.sky.report = Some(r)
    }
    fn shot_widgets(&mut self, sheet: &Sheet, list: &[(&str, [i32; 2], &str)]) {
        let photo = (size(), sheet.all.snapshot());
        let top = self.metrics(self.scale).reserve();
        let work = RECT {
            bottom: self.dock_rest().top + size()[1] - self.work.bottom,
            ..all()
        };
        let grid = desk::grid::Grid::new(work, top, self.scale, (work.left + work.right) / 2);
        for (kind, cell, size) in list {
            // «music:vinyl» es el widget de música con ese diseño.
            let (kind, design) = kind.split_once(':').unwrap_or((kind, ""));
            let mut spot = Spot {
                size: (*size).into(),
                ..desk::sample(kind)
            };
            if !design.is_empty() {
                spot.options
                    .insert("design".into(), toml::Value::from(design));
            }
            // Las columnas negativas se cuentan desde la derecha.
            let [w, _] = spot.cells();
            let x = if cell[0] < 0 {
                grid.columns + cell[0] + 1 - w
            } else {
                cell[0]
            };
            let area = grid.area([x, cell[1]], spot.cells());
            let picture = self.desk_picture(&spot, self.scale, under(&photo, area, all()));
            sheet.put(&picture, [area[0], area[1]])
        }
    }
    fn shot_frame(&mut self, sheet: &Sheet, hover: Option<f32>) {
        self.layout();
        self.targets = Default::default();
        self.media_in.set(true, false);
        self.topbar();
        let ([x, y, w, h], shape) = self.metrics(self.scale).outline(self.bar.w);
        match shape {
            Shape::Round(r) => sheet.frost([x, y, w, h], r),
            _ => sheet.frost([0, 0, w, self.metrics(self.scale).face()], 0),
        }
        sheet.put(&self.bar, [0, 0]);
        self.m.hover = hover;
        self.l.tick(&mut self.m, &self.c, 1.);
        self.shot_dock(sheet)
    }
    fn shot_dock(&mut self, sheet: &Sheet) {
        self.render();
        let mut o = self.dock_origin;
        o.y += size()[1] - self.work.bottom;
        let ([x, y, w, h], r) = self.l.back(&self.m, &self.c);
        sheet.frost([o.x + x, o.y + y, w, h], r);
        sheet.put(&self.canvas, [o.x, o.y])
    }
    fn shot_card(&mut self, sheet: &Sheet, right: bool) {
        self.card_layout();
        self.panel();
        while self.panel.thumbs.pending {
            self.panel()
        }
        let (w, h) = (self.card.w, self.card.h);
        let gap = (12. * self.scale) as i32;
        let top = self.metrics(self.scale).reserve() + gap;
        let [x, y] = if right {
            [size()[0] - w - gap, top]
        } else {
            [(size()[0] - w) / 2, (size()[1] - h) / 2]
        };
        let r = (self.t.radius as f32 * self.panel_scale) as i32;
        sheet.pane(&self.card, [x, y], r)
    }
    /// Todo lo que se ve es de muestra; la configuración es la de fábrica.
    pub fn take_shots(&mut self) {
        assert!(paths::isolated(), "las capturas se hacen con --aislado");
        std::fs::create_dir_all(paths::root().join("capturas")).unwrap();
        self.sample_world();
        if std::env::args().any(|a| a == "--promo") {
            return self.take_promo();
        }
        if std::env::args().any(|a| a == "--movimiento") {
            return self.take_motion();
        }
        self.take_all()
    }
    /// Aplicaciones, música, notas y sistema de muestra.
    fn sample_world(&mut self) {
        let folder = desk::notes_folder();
        std::fs::create_dir_all(&folder).unwrap();
        for (id, text) in [
            ("notes", pick("Ideas para el fin de semana\n\nProbar la escena nueva y ordenar las fotos del viaje.", "Weekend ideas\n\nTry the new scene and sort the photos from the trip.")),
            ("tasks", pick("- [x] Llamar al taller\n- [ ] Comprar pan y café\n- [ ] Regar las plantas\n- [ ] Terminar el libro\n", "- [x] Call the garage\n- [ ] Buy bread and coffee\n- [ ] Water the plants\n- [ ] Finish the book\n")),
        ] {
            std::fs::write(folder.join(format!("{id}.txt")), text).unwrap()
        }
        self.c = Config::parse(include_str!("../config.example.toml")).unwrap();
        self.c.language = pick("es", "en").into();
        self.cache = Cache::default();
        let path = |id: &str| format!(r"shell:AppsFolder\{id}");
        self.apps = APPS
            .iter()
            .enumerate()
            .map(|(i, (name, id, open))| Entry {
                name: called(name),
                path: path(id),
                key: id.to_lowercase(),
                windows: open
                    .then(|| Window {
                        id: WindowId {
                            hwnd: i as isize + 1,
                            pid: 0,
                            thread: 0,
                        },
                        title: (*name).into(),
                        monitor: self.screen.0,
                        minimized: false,
                    })
                    .into_iter()
                    .collect(),
                pinned: true,
            })
            .collect();
        self.active = 2;
        self.panel.system = system::Status {
            sound: "64%".into(),
            network: pick("Casa", "Home").into(),
            power: "82%".into(),
            language: pick("ES", "EN").into(),
            layouts: 1,
            cpu: 14,
            memory: 46,
            ..self.panel.system.clone()
        };
        let mut song = media::sample();
        song.title = pick("Cerros a la tarde", "Hills at Dusk").into();
        song.cover = Some(std::sync::Arc::new(cover()));
        self.panel.song_id = Some(song.id.clone());
        let level = crate::mixer::Level {
            value: 64,
            muted: false,
        };
        self.media.volume = Some((song.app.clone(), level));
        self.media.sessions = vec![song];
        self.sync_music();
        self.sample_control();
        self.desk.pretend()
    }
    fn take_all(&mut self) {
        crate::ambient::hold(10, 8, 0);
        let path = |id: &str| format!(r"shell:AppsFolder\{id}");
        let night = self.shot_ground(false);
        let ground = || Sheet::new(&night[0], &night[1]);
        self.layout();
        let sheet = ground();
        self.shot_sky();
        self.shot_widgets(
            &sheet,
            &[
                ("clock:dial", [0, 0], "large"),
                ("tasks:pad", [0, 2], "small"),
                ("pet", [2, 2], "medium"),
                ("weather:window", [-1, 0], "large"),
                ("music:vinyl", [-3, 2], "medium"),
                ("calendar", [-1, 2], "medium"),
            ],
        );
        self.shot_frame(&sheet, Some(4.));
        sheet.save("escritorio");

        let sheet = ground();
        self.shot_frame(&sheet, None);
        let list: Vec<_> = APPS
            .iter()
            .map(|(name, id, _)| App {
                name: called(name),
                path: path(id),
                key: id.to_lowercase(),
                folder: String::new(),
            })
            .collect();
        self.view.search.set_apps(&list);
        self.view.search.finder.files = false;
        self.show_page(Page::Launcher);
        self.view.search.write(pick("con", "set"), &self.apps);
        self.view.fill(&self.c, &self.apps, false);
        self.view.render(&mut self.cache, &self.t, &self.c, false);
        let (v, mut o) = (&self.view.canvas, self.view.origin);
        o.y += (SIZE[1] - self.work.bottom) / 2;
        let r = (self.t.radius as f32 * self.scale) as i32;
        sheet.pane(v, [o.x, o.y], r);
        self.view.close();
        sheet.save("buscador");

        let sheet = ground();
        self.shot_widgets(&sheet, &[("music", [0, 0], "large")]);
        self.shot_frame(&sheet, None);
        self.panel.open(Page::Media);
        self.shot_card(&sheet, true);
        sheet.save("musica");

        let sheet = ground();
        self.shot_frame(&sheet, None);
        self.panel.section = section::LOOK;
        self.panel.open(Page::Settings);
        self.panel.view = View::Rows;
        self.panel.binding = pick("Buscar · Ctrl + Alt + O", "Search · Ctrl + Alt + O").into();
        self.fill_settings();
        self.shot_card(&sheet, false);
        sheet.save("personalizacion");

        let sheet = ground();
        self.shot_frame(&sheet, None);
        let song = self.media.sessions[0].clone();
        let island = self.island_shot(&song, self.scale);
        sheet.put(&island, [(SIZE[0] - island.w) / 2, 0]);
        sheet.save("isla");

        // El asistente al costado, con la mascota en su panel y en la barra.
        let sheet = ground();
        crate::mascot::stage::pick("robot", false);
        crate::mascot::stage::pose(crate::mascot::Mood::Joy);
        self.shot_widgets(
            &sheet,
            &[
                ("weather:window", [-1, 0], "large"),
                ("music:vinyl", [-1, 2], "medium"),
            ],
        );
        self.shot_frame(&sheet, None);
        self.panel.open(Page::Mind);
        self.panel.sample_mind(21);
        self.card_layout();
        self.panel();
        let top = self.metrics(self.scale).reserve() + (12. * self.scale) as i32;
        let r = (self.t.radius as f32 * self.scale) as i32;
        sheet.pane(&self.card, [(12. * self.scale) as i32, top], r);
        sheet.save("asistente");

        // El 13 de enero de 2027, que es «hoy» en el calendario de muestra.
        crate::ambient::hold_day(20_831);
        let sheet = ground();
        self.shot_frame(&sheet, None);
        self.panel.open(Page::Agenda);
        self.panel.board = crate::agenda::sample::board(0, &self.c);
        self.shot_card(&sheet, false);
        sheet.save("calendario");
        crate::ambient::hold(10, 8, 0);

        let sheet = ground();
        let picture = (SIZE, night[1].snapshot());
        self.c.rest.blocks = ["hora", "fecha", "musica"].map(String::from).into();
        rest::shot(self, &sheet.all, &picture);
        sheet.save("reposo");

        self.c.mode = "light".into();
        let day = self.shot_ground(true);
        let sheet = Sheet::new(&day[0], &day[1]);
        self.shot_widgets(
            &sheet,
            &[("clock", [0, 0], "medium"), ("notes", [0, 1], "medium")],
        );
        self.shot_frame(&sheet, Some(2.));
        self.panel.open(Page::Controls);
        self.shot_card(&sheet, true);
        sheet.save("claro")
    }
    /// El mismo escritorio con cada tema de fábrica, y el puntero recorriendo el dock.
    fn take_motion(&mut self) {
        const WIDGETS: [(&str, [i32; 2], &str); 6] = [
            ("clock", [0, 0], "large"),
            ("tasks", [0, 2], "small"),
            ("pet", [2, 2], "medium"),
            ("weather", [-1, 0], "large"),
            ("music", [-3, 2], "medium"),
            ("calendar", [-1, 2], "medium"),
        ];
        crate::ambient::hold(10, 8, 0);
        self.shot_sky();
        let base = self.c.clone();
        for (id, file) in crate::themes::list() {
            self.c = crate::panel::dressed(&base, &id, true);
            self.c.mode = if file.dark.is_some() { "dark" } else { "light" }.into();
            let [clear, soft] = self.shot_ground(!self.c.dark());
            self.layout();
            let sheet = Sheet::new(&clear, &soft);
            self.shot_widgets(&sheet, &WIDGETS);
            self.shot_frame(&sheet, None);
            sheet.save(&format!("tema-{id}"))
        }
        self.c = base;
        let [clear, soft] = self.shot_ground(false);
        self.layout();
        // Entra por la izquierda, recorre los iconos, vuelve hasta la mitad y se va.
        let path = |at: f32| match at {
            t if t < 0.55 => Some(8.6 * (1. - (t / 0.55 * std::f32::consts::PI).cos()) / 2. + 0.6),
            t if t < 0.8 => {
                let back = (1. - ((t - 0.55) / 0.25 * std::f32::consts::PI).cos()) / 2.;
                Some(9.2 - 5.2 * back)
            }
            _ => None,
        };
        const FRAMES: i32 = 90;
        for i in 0..FRAMES {
            self.m.hover = path(i as f32 / FRAMES as f32);
            self.l.tick(&mut self.m, &self.c, 1. / 30.);
            let sheet = Sheet::new(&clear, &soft);
            self.shot_dock(&sheet);
            sheet.save_part(&format!("dock-{i:03}"), [420, 840, 1080, 240])
        }
        println!("Dock: {FRAMES} cuadros")
    }
}
