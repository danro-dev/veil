//! Láminas para mirar los temas y los iconos mientras se los trabaja:
//! `--preview --aislado <carpeta> --solo-temas [--ver iconos|formas|marcas|temas|paginas|lanzador]
//! [--tema <id>,<id>] [--modo light] [--contraste] [--letra 1.5] [--ingles]`. Quedan en `<carpeta>\capturas`.
use super::*;
use crate::{
    draw::styled,
    panel::{self, tab},
    plates, signs, themes,
};

/// Lo que sigue a un argumento.
fn asked(name: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != name);
    args.nth(1)
}
/// Lo que hace el efecto de la composición con lo que hay detrás.
fn vivid(b: &Canvas, amount: f32) -> Canvas {
    let mut data = b.snapshot();
    for p in data.as_chunks_mut::<4>().0 {
        let [b, g, r] = [p[0], p[1], p[2]].map(f32::from);
        let gray = 0.213 * r + 0.715 * g + 0.072 * b;
        for (to, v) in p.iter_mut().zip([b, g, r]) {
            *to = (gray + (v - gray) * amount).clamp(0., 255.) as u8
        }
    }
    let out = Canvas::new(b.w, b.h);
    out.pixels(&data, [b.w, b.h], [0, 0, b.w, b.h]);
    out
}
/// Varias láminas en una, más chicas.
fn album(list: &[Canvas], cols: i32, [w, h]: [i32; 2], name: &str) {
    let rows = (list.len() as i32 + cols - 1) / cols;
    let all = Canvas::new(w * cols, h * rows);
    all.rect(0, 0, all.w, all.h, 0, 0xff80_8080);
    for (i, one) in list.iter().enumerate() {
        let i = i as i32;
        all.place(one, [i % cols * w, i / cols * h, w - 2, h - 2])
    }
    keep(&all, name)
}
fn keep(b: &Canvas, name: &str) {
    let file = paths::root().join("capturas").join(format!("{name}.png"));
    b.export(&file).unwrap();
    println!("Lámina: {name}")
}
/// Un fondo plano, claro u oscuro, con una ventana de texto detrás: lo peor para leer encima.
fn window([w, h]: [i32; 2], day: bool) -> Canvas {
    let b = Canvas::new(w, h);
    let (paper, ink) = if day {
        (0xfffa_fafa, 0xff20_2020)
    } else {
        (0xff10_1012, 0xffe8_e8e8)
    };
    b.rect(0, 0, w, h, 0, paper);
    for y in (30..h).step_by(22) {
        let wide = w - 80 - (y * 37) % 300;
        b.rect(40, y, wide, 7, 2, theme::alpha(ink, 0.8))
    }
    b
}
impl Ui {
    /// Estilos en filas: nuestros dibujos y los iconos de Windows, sobre tres fondos.
    fn show_icons(&mut self) {
        let real = [
            r"shell:AppsFolder\Microsoft.Windows.Explorer",
            r"shell:AppsFolder\MSEdge",
            r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
            r"shell:AppsFolder\Microsoft.Paint_8wekyb3d8bbwe!App",
            r"shell:AppsFolder\Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
            r"shell:AppsFolder\Microsoft.WindowsAlarms_8wekyb3d8bbwe!App",
            r"shell:AppsFolder\Microsoft.WindowsStore_8wekyb3d8bbwe!App",
        ];
        let ours = [
            "navegador",
            "musica",
            "carpeta",
            "correo",
            "chat",
            "notas",
            "ajustes",
        ];
        let (cell, side) = (92, 64);
        let wide = cell * (ours.len() + real.len()) as i32 + 20;
        for (name, mode, ground) in [
            ("oscuro", "dark", 0),
            ("claro", "light", 1),
            ("foto", "dark", 2),
        ] {
            self.c.mode = mode.into();
            self.t = Theme::with(&self.c, "", true);
            let b = Canvas::new(wide, cell * plates::STYLES.len() as i32);
            match ground {
                0 => b.rect(0, 0, b.w, b.h, 0, 0xff1b_1e26),
                1 => b.rect(0, 0, b.w, b.h, 0, 0xfff1_f2f6),
                _ => b.place(&landscape([b.w, b.h], false), [0, 0, b.w, b.h]),
            }
            for (y, (style, _)) in plates::STYLES.iter().enumerate() {
                let mut cache = Cache::default();
                let mut look = plates::IconLook::of(&self.c, &self.t);
                look.color = asked("--color").unwrap_or("icon".into());
                look.shape = asked("--forma").unwrap_or("squircle".into());
                // Los de Windows, sin cambiarlos por un dibujo.
                look.marks = real.map(|p| (p.to_owned(), "icono".to_owned())).into();
                look.signs = true;
                cache.dress(look);
                let list = ours.map(|id| format!("{}{id}", plates::SAMPLE)).to_vec();
                let list = list.into_iter().chain(real.map(String::from));
                for (x, path) in list.enumerate() {
                    let at = [10 + x as i32 * cell + 14, y as i32 * cell + 14];
                    b.icon(&mut cache, &styled(style, &path), "", at[0], at[1], side)
                }
            }
            keep(&b, &format!("iconos-{name}"))
        }
    }
    /// Las seis formas con cada estilo de placa.
    fn show_shapes(&mut self) {
        let ours = ["musica", "correo", "fotos", "codigo"];
        let cell = 84;
        let b = Canvas::new(cell * 24 + 20, cell * 8);
        for (half, ground) in [0xff1b_1e26, 0xfff1_f2f6].into_iter().enumerate() {
            let dark = half == 0;
            self.c.mode = if dark { "dark" } else { "light" }.into();
            self.t = Theme::with(&self.c, "", true);
            let from = half as i32 * b.w / 2;
            b.rect(from, 0, b.w / 2, b.h, 0, ground);
            for (y, (style, _)) in plates::STYLES.iter().skip(1).enumerate() {
                for (x, (shape, _)) in plates::SHAPES.iter().enumerate() {
                    let mut cache = Cache::default();
                    let mut look = plates::IconLook::of(&self.c, &self.t);
                    (look.shape, look.color) = ((*shape).into(), "icon".into());
                    look.signs = true;
                    cache.dress(look);
                    for n in 0..2 {
                        let id = ours[(n + x) % 4];
                        let path = styled(style, &format!("{}{id}", plates::SAMPLE));
                        let left = from + 10 + (x * 2 + n) as i32 * cell;
                        b.icon(&mut cache, &path, "", left + 8, y as i32 * cell + 8, 68)
                    }
                }
            }
        }
        keep(&b, "formas")
    }
    /// Todos los dibujos, con un estilo, y los adornos.
    fn show_signs(&mut self) {
        let b = Canvas::new(13 * 96, 4 * 96);
        b.rect(0, 0, b.w, b.h, 0, 0xffe9_ecf4);
        let mut cache = Cache::default();
        let mut look = plates::IconLook::of(&self.c, &self.t);
        look.shape = "squircle".into();
        look.color = "icon".into();
        look.style = asked("--estilo").unwrap_or("gradient".into());
        cache.dress(look);
        for (i, (id, ..)) in signs::SIGNS.iter().enumerate() {
            let (x, y) = (i as i32 % 13 * 96, i as i32 / 13 * 96);
            let path = format!("{}{id}", plates::SAMPLE);
            b.icon(&mut cache, &path, "", x + 12, y + 12, 72)
        }
        for (i, (id, _)) in crate::charm::NAMES.iter().enumerate() {
            let charm = crate::charm::of(id).unwrap();
            let x = i as f32 * 150. + 60.;
            for (n, side) in [96., 40., 20., 14.].into_iter().enumerate() {
                let at = [x + [0., 60., 60., 90.][n], 288. + [0., -30., 10., 10.][n]];
                charm.draw(&b, at, side, 0., &self.t)
            }
        }
        keep(&b, "marcas")
    }
    /// Un escritorio con ese tema: barra, dock y un panel.
    fn show_theme(&mut self, id: &str, mode: &str, ground: &str, page: Page) -> Canvas {
        let base = Config::parse(include_str!("../../config.example.toml")).unwrap();
        self.c = panel::dressed(&base, id, true);
        self.c.mode = mode.into();
        self.c.language = self.panel.factory.language.clone();
        let mut clear = match ground {
            "claro" => window(SIZE, true),
            "oscuro" => window(SIZE, false),
            _ => landscape(SIZE, mode == "light"),
        };
        if ground == "tema" {
            let t = Theme::with(&self.c, "", true);
            clear = Canvas::new(SIZE[0], SIZE[1]);
            panel::scenery(&clear, [0, 0, SIZE[0], SIZE[1]], &t)
        }
        let file = paths::root().join("fondo.png");
        clear.export(&file).unwrap();
        self.t = Theme::with(&self.c, &file.display().to_string(), true);
        crate::draw::font(&self.t.font);
        // La barra se dibuja antes que el dock, que es quien viste los iconos.
        self.dress_icons();
        let (size, data) = library::softened(&file, SIZE[0] as u32, 30, 0).unwrap();
        let soft = Canvas::new(SIZE[0], SIZE[1]);
        soft.pixels(&data, size, [0, 0, SIZE[0], SIZE[1]]);
        let soft = vivid(&soft, self.c.saturation);
        let sheet = Sheet::new(&clear, &soft);
        self.shot_frame(&sheet, None);
        self.panel.open(page);
        self.panel.status.clear();
        self.panel.binding.clear();
        self.shot_card(&sheet, true);
        if page != Page::Media {
            self.panel.open(Page::Media);
            self.card_layout();
            self.panel();
            let r = (self.t.radius as f32 * self.panel_scale) as i32;
            sheet.pane(&self.card, [40, 120], r)
        }
        sheet.all
    }
    fn show_all(&mut self) {
        let only = asked("--tema");
        let ground = asked("--fondo").unwrap_or("foto".into());
        let list: Vec<_> = themes::list()
            .into_iter()
            .filter(|(id, _)| only.as_ref().is_none_or(|o| o.split(',').any(|v| v == id)))
            .collect();
        let mut out = vec![];
        for (id, file) in &list {
            for (mode, there) in [
                ("dark", file.dark.is_some()),
                ("light", file.light.is_some()),
            ] {
                if there {
                    out.push((
                        format!("{id}-{mode}"),
                        self.show_theme(id, mode, &ground, Page::Calendar),
                    ))
                }
            }
        }
        if only.is_some() {
            for (name, one) in &out {
                keep(one, &format!("tema-{name}"))
            }
        }
        let small: Vec<_> = out.into_iter().map(|v| v.1).collect();
        for (i, part) in small.chunks(6).enumerate() {
            album(part, 2, [960, 540], &format!("temas-{i}"))
        }
    }
    /// El lanzador y la búsqueda: llevan los mismos iconos que el dock.
    fn show_launcher(&mut self) {
        let id = asked("--tema").unwrap_or("horizonte".into());
        let mode = asked("--modo").unwrap_or("dark".into());
        let _ = self.show_theme(&id, &mode, "foto", Page::Media);
        self.dress_icons();
        let list: Vec<_> = APPS
            .iter()
            .map(|(name, id, _)| App {
                name: called(name),
                path: format!(r"shell:AppsFolder\{id}"),
                key: id.to_lowercase(),
                folder: String::new(),
            })
            .collect();
        self.view.search.set_apps(&list);
        self.view.search.finder.files = false;
        for (name, words) in [("lanzador", ""), ("buscador", "c")] {
            self.show_page(Page::Launcher);
            if !words.is_empty() {
                self.view.search.write(words, &self.apps)
            }
            self.view.fill(&self.c, &self.apps, false);
            self.view.render(&mut self.cache, &self.t, &self.c, false);
            let v = &self.view.canvas;
            let b = Canvas::new(v.w, v.h);
            b.place(&landscape(SIZE, mode == "light"), [0, 0, v.w, v.h]);
            b.rect(0, 0, b.w, b.h, 0, theme::alpha(self.t.bg, 0.35));
            b.place(v, [0, 0, v.w, v.h]);
            keep(&b, name);
            self.view.close()
        }
    }
    /// Las pestañas de Apariencia, el editor de colores y el icono de una aplicación.
    fn show_pages(&mut self) {
        let id = asked("--tema").unwrap_or("horizonte".into());
        let mode = asked("--modo").unwrap_or("dark".into());
        let _ = self.show_theme(&id, &mode, "foto", Page::Settings);
        if std::env::args().any(|a| a == "--contraste") {
            self.t = Theme::plain();
            self.dress_icons()
        }
        if let Some(k) = asked("--letra").and_then(|v| v.parse().ok()) {
            self.c.text_scale = k
        }
        let after = asked("--nombre").unwrap_or_default();
        let clear = landscape(SIZE, mode == "light");
        let veil = theme::alpha(self.t.bg, 0.35);
        let part = |b: &Canvas| {
            let out = Canvas::new(b.w, b.h);
            out.place(&clear, [-300, -160, SIZE[0], SIZE[1]]);
            out.rect(0, 0, b.w, b.h, 0, veil);
            out.place(b, [0, 0, b.w, b.h]);
            out
        };
        let mut shots = vec![];
        self.panel.section = section::LOOK;
        self.panel.open(Page::Settings);
        self.fill_settings();
        let tall = asked("--bajar").and_then(|v| v.parse().ok()).unwrap_or(0);
        for i in 0..tab::NAMES.len() {
            (self.panel.tab, self.panel.scroll) = (i, 0);
            self.card_layout();
            self.panel();
            while self.panel.thumbs.pending {
                self.panel()
            }
            if tall > 0 {
                self.panel.scroll_by(tall);
                self.panel()
            }
            shots.push((
                format!("pagina-{i}"),
                self.card.snapshot(),
                [self.card.w, self.card.h],
            ))
        }
        self.panel.tint = panel::Tint {
            role: themes::Role::Accent,
            dark: mode == "dark",
            lch: crate::tone::split(self.t.accent),
        };
        self.panel.view = View::Palette;
        self.panel();
        shots.push((
            "pagina-editor".into(),
            self.card.snapshot(),
            [self.card.w, self.card.h],
        ));
        self.panel.view = View::App(0);
        if let Some(app) = self.panel.apps.first() {
            let mark = "musica #ee5a9c".to_owned();
            self.c.signs.insert(app.0.clone(), mark);
        }
        self.dress_icons();
        self.panel();
        shots.push((
            "pagina-icono".into(),
            self.card.snapshot(),
            [self.card.w, self.card.h],
        ));
        for (name, data, [w, h]) in shots {
            let b = Canvas::new(w, h);
            b.pixels(&data, [w, h], [0, 0, w, h]);
            keep(&part(&b), &format!("{name}{after}"))
        }
    }
    pub fn preview_themes(&mut self) {
        assert!(paths::isolated(), "las láminas se hacen con --aislado");
        std::fs::create_dir_all(paths::root().join("capturas")).unwrap();
        if std::env::args().any(|a| a == "--ingles") {
            crate::lang::set("en");
            self.panel.factory.language = "en".into()
        }
        self.sample_world();
        let what = asked("--ver").unwrap_or("todo".into());
        let see = |name: &str| what == "todo" || what.split(',').any(|v| v == name);
        if see("iconos") {
            self.show_icons()
        }
        if see("formas") {
            self.show_shapes()
        }
        if see("marcas") {
            self.show_signs()
        }
        if see("temas") {
            self.show_all()
        }
        if see("paginas") {
            self.show_pages()
        }
        if see("lanzador") {
            self.show_launcher()
        }
    }
}
