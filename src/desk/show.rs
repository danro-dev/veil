//! Láminas para mirar los widgets y el clima mientras se los trabaja: `--preview --solo-widgets`.
//! Con `--tipos clock,pet` salen solo esos, y con `--temas claro` solo ese tema.
use super::{craft::Film, live::Face, *};
use crate::{draw::Canvas, panel::Page, Ui};
use std::sync::Mutex;

fn told(name: &str) -> Option<Vec<String>> {
    let mut args = std::env::args().skip_while(|a| a != name);
    let list = args.nth(1)?;
    Some(list.split(',').map(str::to_owned).collect())
}
fn picked(name: &str, id: &str) -> bool {
    told(name).is_none_or(|l| l.iter().any(|k| k == id))
}
/// Todos los diseños de un widget en todos sus tamaños.
fn every(kind: &Kind) -> Vec<Spot> {
    let design = options(kind.id).into_iter().find(|o| o.id == "design");
    let looks: Vec<String> = design.map_or(vec![String::new()], |o| {
        o.items.iter().map(|i| i.value.clone()).collect()
    });
    let mut out = vec![];
    for look in looks {
        for size in SIZES.iter().take(kind.sizes.len()) {
            let mut spot = Spot {
                size: (*size).into(),
                ..thumbs::sampled(kind.id)
            };
            if kind.id == "count" && look == "sheet" {
                spot.options.insert("mode".into(), "date".into());
                spot.options.insert("date".into(), "2027-02-14".into());
                spot.options
                    .insert("title".into(), tr!("Cumple de Leo").into());
            }
            if !look.is_empty() {
                spot.options.insert("design".into(), look.as_str().into());
            }
            out.push(spot)
        }
    }
    out
}
fn drawn(spots: &[Spot], c: &Config, t: &Theme, zoom: f32) -> Vec<Film> {
    let (next, done) = (Mutex::new(0), Mutex::new(vec![]));
    let out = Outside::sample();
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let i = {
                    let mut n = next.lock().unwrap();
                    *n += 1;
                    *n - 1
                };
                let Some(spot) = spots.get(i) else { return };
                let mut face = Face::new(spot.clone(), zoom).unwrap();
                face.portrait(c, t, &out, true);
                let b = &face.canvas;
                let film = Film {
                    w: b.w,
                    h: b.h,
                    data: b.kept(),
                };
                done.lock().unwrap().push((i, film))
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}
fn sheet(name: &str, films: &[Film], back: (u32, u32), wide: i32) {
    let mut places = vec![];
    let [mut x, mut y, mut tall] = [14, 14, 0];
    for f in films {
        if x + f.w > wide - 14 {
            (x, y, tall) = (14, y + tall + 10, 0)
        }
        places.push([x as f32, y as f32]);
        x += f.w + 10;
        tall = tall.max(f.h)
    }
    let b = Canvas::new(wide, y + tall + 14);
    b.gradient([0, 0, b.w, b.h], 0, back.0, back.1, 60.);
    for (f, at) in films.iter().zip(places) {
        b.lay(&f.data, f.size(), at, 1.)
    }
    b.save(&format!("{name}.preview.png"))
}
impl Ui {
    pub fn preview_objects(&mut self) {
        let start = std::time::Instant::now();
        let mut c = Config::factory();
        c.mode = "dark".into();
        c.clock12 = false;
        let mut light = c.clone();
        light.mode = "light".into();
        let mut color = c.clone();
        color.theme = "lavanda".into();
        let themes = [
            (
                "oscuro",
                Theme::solid(&c, ""),
                (0xff23_3b57, 0xff57_7a86),
                1.,
            ),
            (
                "claro",
                Theme::solid(&light, ""),
                (0xffd9_e6ee, 0xfff1_e3d3),
                1.,
            ),
            (
                "color",
                Theme::solid(&color, ""),
                (0xffc7_b8ea, 0xfff3_d3e4),
                1.,
            ),
            ("contraste", Theme::plain(), (0xff20_2020, 0xff50_5050), 1.),
            (
                "grande",
                Theme::solid(&c, ""),
                (0xff23_3b57, 0xff57_7a86),
                1.5,
            ),
        ];
        for (name, t, back, zoom) in themes {
            if !picked("--temas", name) {
                continue;
            }
            for (i, g) in Group::ALL.into_iter().enumerate() {
                let mut spots = vec![];
                for k in g.kinds() {
                    if k.id != "scene" && picked("--tipos", k.id) {
                        spots.extend(every(k))
                    }
                }
                // Fuera del oscuro alcanza con el tamaño del medio.
                if name != "oscuro" && told("--tipos").is_none() {
                    spots.retain(|s| {
                        s.size == "medium" || find(&s.kind).is_some_and(|k| k.sizes.len() == 1)
                    })
                }
                if !spots.is_empty() {
                    let films = drawn(&spots, &c, &t, zoom);
                    sheet(&format!("objetos-{name}-{}", i + 1), &films, back, 1640)
                }
            }
        }
        eprintln!("láminas: {:?}", start.elapsed())
    }
    /// La página del clima en varios momentos y en sus estados sin datos.
    pub fn preview_weather(&mut self) {
        use crate::weather::Sky;
        let now = crate::ambient::unix();
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.c.weather.on = true;
        self.c.weather.place = "Bariloche".into();
        let light = {
            let mut c = self.c.clone();
            c.mode = "light".into();
            Theme::solid(&c, "")
        };
        self.t = Theme::solid(&self.c, "");
        // Horas desde que salió el sol, y el cielo.
        for (i, (sky, hours)) in [
            (Sky::Few, 5.),
            (Sky::Clear, 13.4),
            (Sky::Rain, 8.),
            (Sky::Clear, 18.),
            (Sky::Snow, 4.),
            (Sky::Storm, 11.),
        ]
        .into_iter()
        .enumerate()
        {
            let mut r = crate::weather::Report::sample(now);
            r.sunrise = now - (hours * 3600.) as i64;
            r.sunset = r.sunrise + 14 * 3600;
            (r.now.sky, r.now.night) = (sky, hours > 14.);
            if i == 2 {
                self.t = light.clone()
            }
            self.panel.open(Page::Weather);
            self.panel.sky.report = Some(r);
            self.panel.sky.read = now;
            self.card_layout();
            self.panel();
            self.card.save(&format!("clima-{i}.preview.png"))
        }
        self.t = Theme::plain();
        self.panel();
        self.card.save("clima-contraste.preview.png");
        self.t = theme;
        self.panel.sky.report = None;
        self.panel.sky.error = Some(crate::net::Error::Offline.text());
        self.panel();
        self.card.save("clima-sin-red.preview.png");
        self.c.weather.place.clear();
        self.panel.editing = Some((crate::panel::Field::Place, "San".into()));
        self.panel.places.list = [
            ("San Rafael", "Mendoza, Argentina"),
            ("San José", "Costa Rica"),
        ]
        .map(|(name, region)| crate::weather::Found {
            name: name.into(),
            region: region.into(),
            ..Default::default()
        })
        .to_vec();
        self.card_layout();
        self.panel();
        self.card.save("clima-elegir.preview.png");
        self.panel.places.clear();
        self.panel.editing = None;
        self.panel.sky = Default::default();
        self.c = own
    }
    /// La galería y las opciones de algunos, en la ventana de Personalización.
    pub fn preview_shelf(&mut self) {
        use crate::panel::{section, Pick, View};
        let own = self.c.clone();
        self.panel.open(Page::Settings);
        self.fill_settings();
        self.panel.samples.dock = 0;
        self.panel.section = section::DESK;
        self.c.desk = KINDS
            .iter()
            .map(|k| Spot {
                id: k.id.into(),
                ..offered(k.id)
            })
            .collect();
        for (i, (view, widget, scroll)) in [
            (View::Rows, "", 0),
            (View::Rows, "", 560),
            (View::Rows, "", 1120),
            (View::Widget, "clock", 0),
            (View::Widget, "buttons", 0),
            (View::Widget, "world", 0),
            (View::Pick(Pick::Widget), "buttons", 0),
            (View::Widget, "weather", 0),
        ]
        .into_iter()
        .enumerate()
        {
            (self.panel.view, self.panel.widget) = (view, widget.into());
            self.panel.scroll = 0;
            self.card_layout();
            self.panel();
            self.panel.scroll_by(scroll);
            self.panel();
            self.card.save(&format!("galeria-{i}.preview.png"))
        }
        self.panel.view = View::Rows;
        self.c = own
    }
}
