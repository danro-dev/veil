//! Cada estado de la isla en una imagen, con datos inventados que solo existen acá.
use super::{
    facts::{Facts, Group, Item},
    joint::Link,
    motion::{Spring, GROW},
    paint::{self, Face, Now, Own},
    window::{compose, Layer, Look, Scene},
    Do, Island, Live, News, Tab, Toast,
};
use crate::lang::pick;
use crate::{
    agenda::Happening,
    ambient,
    audio::Sound,
    desk::{Dial, Text},
    draw::Cache,
    media,
    mind::Turn,
    system,
    weather::{Moment, Report, Sky},
    Action, Canvas, Theme, Ui,
};

fn song() -> media::Session {
    let mut s = media::sample();
    s.title = tr!("Una canción de prueba").into();
    s.artist = tr!("Un artista cualquiera").into();
    s.cover = Some(std::sync::Arc::new(media::Cover {
        pixels: crate::draw::sample_photo([256, 256]),
        color: Some(0xffe8_9a6b),
        key: 77,
    }));
    s
}
fn happening(title: &str, from: i64, long: i64, color: u32) -> Happening {
    Happening {
        id: title.into(),
        title: title.into(),
        start: from,
        end: from + long * 60,
        color,
        ..Default::default()
    }
}
fn item(title: &str, text: &str, at: i64, glyph: &'static str, color: u32) -> Item {
    Item {
        title: title.into(),
        text: text.into(),
        at,
        glyph,
        color: Some(color),
        icon: None,
        open: Some(Action::Close),
        drop: Action::Island(Do::Drop(0)),
    }
}
impl Facts {
    /// Un día cualquiera con de todo.
    pub fn sample() -> Self {
        let now = ambient::unix() / 60 * 60;
        let mut call = happening(tr!("Llamada con el equipo"), now + 12 * 60, 45, 0x5b8def);
        call.link = "https://ejemplo.com/reunion".into();
        let mut lunch = happening(tr!("Almuerzo con Ana"), now + 3 * 3600, 60, 0xf2a65a);
        lunch.place = tr!("Café de la esquina").into();
        let day = now + 86_400;
        let next = vec![
            call,
            lunch,
            happening(tr!("Entregar el informe"), day, 30, 0xe5737f),
            happening(tr!("Turno con el dentista"), day + 7200, 30, 0x63c08c),
        ];
        let moment = |sky, temp, night| Moment {
            at: now,
            sky,
            night,
            temp,
            range: (14., 24.),
            rain: 20,
            ..Default::default()
        };
        let sky = Report {
            place: "Bariloche".into(),
            now: moment(Sky::Few, 24., false),
            days: vec![moment(Sky::Few, 24., false)],
            ..Default::default()
        };
        let run = |name: &str, glyph, last, busy| Link {
            name: name.into(),
            glyph,
            last,
            busy,
            run: Action::Close,
        };
        let links = vec![
            run(
                tr!("Modo trabajo"),
                "\u{e7f8}",
                Some((true, String::new(), now - 240)),
                false,
            ),
            run(tr!("Respaldar notas"), "\u{e74e}", None, true),
            run(
                tr!("Luces del escritorio"),
                "\u{ea80}",
                Some((true, tr!("Encendidas").into(), now - 5400)),
                false,
            ),
            run(
                tr!("Resumen del día"),
                "\u{e8a5}",
                Some((false, String::new(), now - 7200)),
                false,
            ),
        ];
        let mail = Group {
            from: tr!("Correo").into(),
            items: vec![
                item(
                    tr!("Lucía"),
                    tr!("¿Llegás a la reunión de las cuatro?"),
                    now - 180,
                    "\u{e715}",
                    0x5b8def,
                ),
                item(
                    tr!("Biblioteca"),
                    tr!("Tu reserva está lista para retirar"),
                    now - 2400,
                    "\u{e715}",
                    0x5b8def,
                ),
            ],
        };
        let own = Group {
            from: "n8n".into(),
            items: vec![item(
                tr!("Respaldo terminado"),
                tr!("214 archivos en 38 segundos"),
                now - 900,
                "\u{e945}",
                0xea4b71,
            )],
        };
        let answer = tr!("Un arcoíris aparece cuando la luz del sol entra en las gotas de lluvia, se refleja adentro y sale separada en colores. Por eso siempre queda del lado contrario al sol: hay que darle la espalda para verlo.");
        let at = system::now();
        Self {
            now,
            clock: "10:24".into(),
            day: crate::desk::long_date(&at),
            local: Some(at),
            song: Some(song()),
            dial: Some(Dial {
                name: tr!("Concentración").into(),
                text: "18:42".into(),
                running: true,
                pomodoro: true,
                part: 0.72,
            }),
            next,
            sky: Some(sky),
            chat: vec![Turn {
                ask: tr!("¿Por qué se ven los arcoíris?").into(),
                answer: answer.into(),
                ..Default::default()
            }],
            mind: true,
            plan: false,
            links: Some(links),
            tray: vec![mail, own],
            reading: true,
            sound: Some(Sound {
                value: 60,
                muted: false,
            }),
            ..Default::default()
        }
    }
}
/// Una imagen: la isla sobre un pedazo de escritorio, con la barra detrás si hace falta.
struct Shot<'a> {
    t: &'a Theme,
    c: &'a Island,
    f: &'a Facts,
    k: f32,
    now: Now<'a>,
    own: Own<'a>,
    over: Option<usize>,
    focus: Option<usize>,
    scroll: i32,
}
impl<'a> Shot<'a> {
    fn new(t: &'a Theme, c: &'a Island, f: &'a Facts) -> Self {
        Self {
            t,
            c,
            f,
            k: 2.,
            now: Now::default(),
            own: Own::default(),
            over: None,
            focus: None,
            scroll: 0,
        }
    }
    fn layer(&self, face: Face, icons: &mut Cache) -> Layer {
        let look = Look {
            t: self.t,
            f: self.f,
            c: self.c,
            now: self.now,
            own: self.own,
            k: [self.k, self.k],
            over: self.over,
            held: false,
            focus: self.focus,
            scroll: self.scroll,
        };
        Layer::new(face, &look, icons)
    }
    /// Un fondo con algo para que se note la silueta: nada de esto va en la ventana.
    fn ground(&self, w: i32, h: i32, theme: &Theme) -> Canvas {
        let b = Canvas::new(w, h);
        b.gradient([0, 0, w, h], 0, 0xff6f_86b8, 0xffc7_9bb0, 60.);
        let bar = (paint::TALL as f32 * self.k) as i32;
        if self.t.glass {
            // Detrás de un cristal hay de lo más claro a lo más oscuro: ahí se ve si se lee.
            b.gradient([0, 0, w / 2, h], 0, 0xfff6_f1e6, 0xffe8_a06c, 20.);
            b.gradient([w / 2, 0, w - w / 2, h], 0, 0xff2c_6f9e, 0xff10_1420, 20.);
        }
        if self.c.glued() {
            let solid = if self.t.glass { 0 } else { 0xff00_0000 };
            b.rect(0, 0, w, bar, 0, theme.bar | solid)
        }
        b
    }
    fn glass(&self, h: f32) -> Option<f32> {
        self.t.glass.then(|| super::window::depth(h, self.k))
    }
    fn put(&self, b: &Canvas, s: &Scene, top: i32) {
        let (w, h) = (b.w, b.h - top);
        let stage = Canvas::new(w, h);
        let body = compose(&stage, w / 2, s);
        if s.shape[1] > 60. * self.k {
            let blur = (22. * self.k) as i32;
            let r = s.shape[2] as i32;
            let up = if self.c.glued() { 60 } else { 0 };
            b.shadow(
                [body[0], top - up + 10, body[2], body[3] + up],
                r,
                blur,
                0x2600_0000,
            )
        }
        b.drape(&stage, [0, top], 255, [0, 0, w, b.h], 0)
    }
    fn save(&self, name: &str, face: Face, theme: &Theme, icons: &mut Cache) {
        let layer = self.layer(face, icons);
        let shape = layer.target();
        let open = matches!(face, Face::Open(_));
        let px = |v: i32| (v as f32 * self.k) as i32;
        let wide = if open { 740 } else { 480 };
        let top = if self.c.glued() { 0 } else { px(10) };
        let b = self.ground(
            px(wide),
            top + shape[1] as i32 + px(if open { 44 } else { 34 }),
            theme,
        );
        let scene = Scene {
            t: self.t,
            c: self.c,
            shape,
            new: &layer,
            old: None,
            at: 1.,
            turn: 0,
            beats: Some([0.45, 0.9, 0.62, 1., 0.38]),
            glass: self.glass(shape[1]),
        };
        self.put(&b, &scene, top);
        b.save(&format!("isla-{name}.preview.png"))
    }
    /// Una tira con el cambio de un estado a otro, cuadro por cuadro.
    fn film(&self, name: &str, faces: [Face; 2], other: &Shot, theme: &Theme, icons: &mut Cache) {
        let (old, mut new) = (self.layer(faces[0], icons), other.layer(faces[1], icons));
        new.melt();
        let (from, to) = (old.target(), new.target());
        let steps = [0.03, 0.08, 0.13, 0.19, 0.27, 0.45];
        let (w, h) = (
            from[0].max(to[0]) as i32 + 120,
            from[1].max(to[1]) as i32 + 60,
        );
        let sheet = Canvas::new(w * 3, h * 2);
        for (i, at) in steps.into_iter().enumerate() {
            let feel = if to[0] * to[1] > from[0] * from[1] {
                GROW
            } else {
                super::motion::SHRINK
            };
            let shape = [0, 1, 2].map(|i| {
                let mut s = Spring::still(from[i]);
                s.go(to[i], feel);
                s.tick(at);
                s.at
            });
            let b = self.ground(w, h, theme);
            let scene = Scene {
                t: self.t,
                c: self.c,
                shape,
                new: &new,
                old: Some((&old, 1.)),
                at: at / 0.34,
                turn: 1,
                beats: Some([0.45, 0.9, 0.62, 1., 0.38]),
                glass: None,
            };
            self.put(&b, &scene, 0);
            let i = i as i32;
            sheet.place(&b, [i % 3 * w, i / 3 * h, w, h])
        }
        sheet.save(&format!("isla-{name}.preview.png"))
    }
}
fn toast(from: &str, title: &str, text: &str) -> Toast {
    Toast::new(News {
        from: from.into(),
        glyph: "\u{e715}",
        title: title.into(),
        text: text.into(),
        color: Some(0xff5b_8def),
        ..Default::default()
    })
}
impl Ui {
    /// Su página en Personalización, con la opacidad libre y siguiendo a la barra.
    pub fn preview_island_page(&mut self) {
        let before = self.c.island.clone();
        self.panel.open(crate::Page::Settings);
        self.fill_settings();
        self.c.island.hours = true;
        self.c.island.mute = vec![tr!("Biblioteca").into()];
        for (name, row, color) in [
            ("1", 0, "glass"),
            ("1-barra", 0, "bar"),
            ("2", 14, "black"),
            ("3", 28, "black"),
        ] {
            self.c.island.color = color.into();
            self.c.island.clear_up();
            self.panel.jump(crate::panel::section::ISLAND, row);
            self.card_layout();
            self.panel();
            self.card.save(&format!("isla-ajustes-{name}.preview.png"))
        }
        self.c.island = before
    }
    /// Con lo de atrás a la vista, en las tres formas de color. El desenfoque lo pone Windows y acá
    /// no está.
    pub fn preview_clear(&self) {
        let mut icons = Cache::default();
        let mut day = self.c.clone();
        (day.mode, day.theme) = ("light".into(), String::new());
        let (c, full) = (Island::default(), Facts::sample());
        let dark = Theme::with(&self.c, "", true);
        let light = Theme::with(&day, "", true);
        for (name, base, style, color, tint) in [
            ("negra-55", &dark, "notch", "black", 0.55),
            ("negra-80", &dark, "notch", "black", 0.8),
            ("barra", &dark, "notch", "bar", 1.),
            ("barra-clara", &light, "notch", "bar", 1.),
            ("cristal", &dark, "notch", "glass", 0.55),
            ("cristal-claro", &light, "notch", "glass", 0.55),
            ("pildora-negra", &dark, "pill", "black", 0.55),
            ("pildora-barra", &dark, "pill", "bar", 1.),
        ] {
            let c = Island {
                style: style.into(),
                color: color.into(),
                tint,
                ..c.clone()
            };
            let t = paint::dress(base, &c);
            let s = Shot::new(&t, &c, &full);
            s.save(&format!("clara-{name}"), Face::Rest, base, &mut icons);
            s.save(
                &format!("clara-{name}-abierta"),
                Face::Open(Tab::Now),
                base,
                &mut icons,
            )
        }
    }
    /// La solapa del asistente mientras se le habla, cuando contesta y si algo falla.
    pub fn preview_said(&mut self) {
        use crate::voice::{Do as Voice, Phase, Show};
        let (mut icons, c) = (Cache::default(), Island::default());
        let theme = self.t.clone();
        let t = paint::dress(&theme, &c);
        let own = Text::new("");
        let text =
            "Agendame una reunión con Laura el viernes a las diez y avisame media hora antes";
        let hearing = Show {
            phase: Phase::Hearing,
            text: text.into(),
            level: 0.7,
            ..Default::default()
        };
        let saying = Show {
            phase: Phase::Saying,
            ..Default::default()
        };
        let bad = Show {
            fault: Some(tr!("Windows no deja que los programas usen el micrófono").into()),
            fix: Some(Voice::Mic),
            ..Default::default()
        };
        for (name, voice) in [
            ("nada", Show::default()),
            ("escucha", hearing),
            ("contesta", saying),
            ("falla", bad),
        ] {
            let f = Facts {
                voice,
                ..Facts::sample()
            };
            let mut s = Shot::new(&t, &c, &f);
            s.own.text = Some(&own);
            let to = format!("voz-{name}");
            s.save(&to, Face::Open(Tab::Mind), &theme, &mut icons)
        }
    }
    pub fn preview_island(&mut self) {
        let mut icons = Cache::default();
        let theme = self.t.clone();
        let c = Island::default();
        let t = paint::dress(&theme, &c);
        let full = Facts::sample();
        let calm = Facts {
            song: None,
            dial: None,
            next: vec![],
            tray: vec![],
            chat: vec![],
            links: None,
            ..Facts::sample()
        };
        let only = |f: fn(&mut Facts)| {
            let mut out = calm.clone();
            f(&mut out);
            out
        };
        let music = only(|f| f.song = Some(song()));
        let count = only(|f| f.dial = Facts::sample().dial);
        let plan = only(|f| f.next = Facts::sample().next);
        let awake = only(|f| f.awake = Some("45 min".into()));
        let lamps = only(|f| (f.ears, f.eyes) = (true, true));
        let work = only(|f| {
            let live = Live {
                glyph: "\u{e945}",
                title: tr!("Respaldar notas").into(),
                detail: "3/5".into(),
                part: Some(0.6),
                color: Some(0xffea_4b71),
                act: None,
            };
            f.live = vec![("prueba", live)]
        });
        let two = only(|f| (f.song, f.dial) = (Some(song()), Facts::sample().dial));
        // El reposo con cada cosa, todo en una hoja.
        let sizes = ["small", "normal", "large"];
        let rows = [
            &calm, &music, &count, &plan, &awake, &lamps, &work, &two, &full,
        ];
        for style in ["notch", "pill"] {
            let (w, h) = (520, 88);
            let sheet = Canvas::new(w * 3, h * rows.len() as i32);
            for (x, size) in sizes.iter().enumerate() {
                let c = Island {
                    style: style.into(),
                    size: (*size).into(),
                    ..c.clone()
                };
                for (y, f) in rows.iter().enumerate() {
                    let s = Shot::new(&t, &c, f);
                    let layer = s.layer(Face::Rest, &mut icons);
                    let b = s.ground(w, h, &theme);
                    let scene = Scene {
                        t: &t,
                        c: &c,
                        shape: layer.target(),
                        new: &layer,
                        old: None,
                        at: 1.,
                        turn: 0,
                        beats: Some([0.45, 0.9, 0.62, 1., 0.38]),
                        glass: None,
                    };
                    s.put(&b, &scene, if c.glued() { 0 } else { 10 });
                    sheet.place(&b, [x as i32 * w, y as i32 * h, w, h])
                }
            }
            sheet.save(&format!("isla-reposo-{style}.preview.png"))
        }
        for (name, f) in [
            ("hora", &calm),
            ("musica", &music),
            ("cuenta", &count),
            ("evento", &plan),
        ] {
            Shot::new(&t, &c, f).save(&format!("asomada-{name}"), Face::Peek, &theme, &mut icons)
        }
        let mail = toast(
            tr!("Correo"),
            tr!("Lucía"),
            tr!("¿Llegás a la reunión de las cuatro?"),
        );
        let mut many = mail.clone();
        many.count = 3;
        let mut meet = toast(
            tr!("Calendario"),
            tr!("Llamada con el equipo"),
            tr!("Empieza en cinco minutos"),
        );
        meet.news.glyph = "\u{e787}";
        meet.news.acts = [tr!("Unirse"), tr!("Posponer"), tr!("Abrir")]
            .map(|s| (s.to_owned(), Action::Close))
            .into();
        let mut short = toast("", tr!("Copiado"), "");
        short.news.glyph = "\u{e8c8}";
        let mut tone = toast("", "#8fd6a8", "");
        (tone.news.glyph, tone.news.color) = ("", Some(0xff8f_d6a8));
        for (name, n) in [
            ("", &mail),
            ("-varios", &many),
            ("-botones", &meet),
            ("-corto", &short),
            ("-color", &tone),
        ] {
            let mut s = Shot::new(&t, &c, &calm);
            s.now.toast = Some(n);
            s.save(&format!("aviso{name}"), Face::Toast, &theme, &mut icons)
        }
        let mut s = Shot::new(&t, &c, &calm);
        s.now.level = Some(paint::Level {
            glyph: "\u{e994}",
            value: 64,
            off: false,
        });
        s.save("nivel", Face::Level, &theme, &mut icons);
        // Las solapas, llenas y vacías.
        let (find, ask) = (Text::new(""), Text::new(""));
        let field = |tab| match tab {
            Tab::Tray => Some(&find),
            Tab::Mind => Some(&ask),
            _ => None,
        };
        let shelf = |f: &Facts| {
            let own = std::env::current_exe().unwrap_or_default();
            let own = own.to_string_lossy().into_owned();
            let mut f = f.clone();
            f.shelf = vec![
                (own.clone(), true),
                (r"C:\Windows\notepad.exe".into(), true),
                (r"C:\Ejemplo\Presupuesto 2027.xlsx".into(), false),
            ];
            f
        };
        let full = shelf(&full);
        for (i, tab) in Tab::ALL.into_iter().enumerate() {
            let mut s = Shot::new(&t, &c, &full);
            s.own.text = field(tab);
            s.own.fresh = 3;
            s.save(
                &format!("abierta-{}", i + 1),
                Face::Open(tab),
                &theme,
                &mut icons,
            );
            let mut bare = calm.clone();
            (bare.links, bare.mind, bare.reading) = (None, false, false);
            (bare.sky, bare.shelf) = (None, vec![]);
            let mut s = Shot::new(&t, &c, &bare);
            s.own.text = field(tab);
            s.save(
                &format!("abierta-{}-vacia", i + 1),
                Face::Open(tab),
                &theme,
                &mut icons,
            )
        }
        // Con el puntero, con el teclado y con archivos por soltar.
        let mut s = Shot::new(&t, &c, &full);
        (s.over, s.focus) = (Some(9), Some(2));
        s.save("abierta-foco", Face::Open(Tab::Now), &theme, &mut icons);
        let mut s = Shot::new(&t, &c, &full);
        s.own.drop = true;
        s.save("abierta-soltar", Face::Open(Tab::Shelf), &theme, &mut icons);
        for (name, board) in [
            ("musica", vec!["music"]),
            ("tres", vec!["actions", "timer", "weather"]),
        ] {
            let own = Island {
                board: board.iter().map(|s| (*s).into()).collect(),
                ..c.clone()
            };
            let s = Shot::new(&t, &own, &full);
            s.save(
                &format!("bloques-{name}"),
                Face::Open(Tab::Now),
                &theme,
                &mut icons,
            )
        }
        // Los otros estilos, los otros temas y el texto grande.
        let mut day = self.c.clone();
        (day.mode, day.theme) = ("light".into(), String::new());
        let light = Theme::with(&day, "", false);
        let mut pink = self.c.clone();
        if let Some(file) = crate::themes::find("sakura") {
            file.dress(&mut pink)
        }
        let pink = Theme::with(&pink, "", false);
        let plain = Theme::plain();
        let glass = Island {
            style: "pill".into(),
            color: "bar".into(),
            ..c.clone()
        };
        let pill = Island {
            style: "pill".into(),
            ..c.clone()
        };
        for (name, base, c) in [
            ("pildora", &theme, &pill),
            ("cristal", &theme, &glass),
            ("cristal-claro", &light, &glass),
            ("claro", &light, &c),
            ("sakura", &pink, &c),
            ("cristal-sakura", &pink, &glass),
            ("contraste", &plain, &c),
        ] {
            let t = paint::dress(base, c);
            let mut s = Shot::new(&t, c, &full);
            s.save(
                &format!("estilo-{name}"),
                Face::Open(Tab::Now),
                base,
                &mut icons,
            );
            s.own.text = Some(&find);
            s.save(
                &format!("estilo-{name}-avisos"),
                Face::Open(Tab::Tray),
                base,
                &mut icons,
            );
            s.now.toast = Some(&meet);
            s.save(
                &format!("estilo-{name}-aviso"),
                Face::Toast,
                base,
                &mut icons,
            )
        }
        let mut s = Shot::new(&t, &c, &full);
        s.k = 1.5;
        s.save("texto-150", Face::Open(Tab::Now), &theme, &mut icons);
        s.k = 1.;
        s.save("escala-100", Face::Open(Tab::Now), &theme, &mut icons);
        // El movimiento.
        let mut s = Shot::new(&t, &c, &music);
        s.k = 1.;
        let mut o = Shot::new(&t, &c, &full);
        o.k = 1.;
        s.film(
            "pasos-abrir",
            [Face::Rest, Face::Open(Tab::Now)],
            &o,
            &theme,
            &mut icons,
        );
        s.film(
            "pasos-asomar",
            [Face::Rest, Face::Peek],
            &s,
            &theme,
            &mut icons,
        );
        o.film(
            "pasos-cerrar",
            [Face::Open(Tab::Now), Face::Rest],
            &s,
            &theme,
            &mut icons,
        );
        let mut n = Shot::new(&t, &c, &music);
        n.k = 1.;
        n.now.toast = Some(&mail);
        s.film(
            "pasos-aviso",
            [Face::Rest, Face::Toast],
            &n,
            &theme,
            &mut icons,
        );
        o.film(
            "pasos-solapa",
            [Face::Open(Tab::Now), Face::Open(Tab::Links)],
            &o,
            &theme,
            &mut icons,
        );
        self.preview_island_page()
    }
}
#[cfg(debug_assertions)]
impl Ui {
    /// La isla abierta en «Ahora» con cosas de muestra, para la captura de la guía.
    pub fn island_shot(&mut self, song: &media::Session, k: f32) -> Canvas {
        let c = Island::default();
        let t = paint::dress(&self.t, &c);
        let f = Facts {
            song: Some(song.clone()),
            ..Facts::sample()
        };
        let mut s = Shot::new(&t, &c, &f);
        s.k = k;
        let layer = s.layer(Face::Open(Tab::Now), &mut Cache::default());
        let shape = layer.target();
        let b = Canvas::new(shape[0] as i32 + 240, shape[1] as i32 + 60);
        let scene = Scene {
            t: &t,
            c: &c,
            shape,
            new: &layer,
            old: None,
            at: 1.,
            turn: 0,
            beats: None,
            glass: None,
        };
        compose(&b, b.w / 2, &scene);
        b
    }
}
/// Lo que se le pide a la IA en el video.
#[cfg(debug_assertions)]
pub fn talk() -> Vec<Turn> {
    vec![Turn {
        ask: "Plan my afternoon".into(),
        answer:
            "Done. Design review at 3:00, focus timer for 25 minutes, and Do not disturb until 5."
                .into(),
        ..Default::default()
    }]
}
#[cfg(debug_assertions)]
impl Ui {
    /// Cada estado solo, sin fondo ni sombra, para el video de presentación.
    pub fn promo_island(&mut self, keep: &dyn Fn(&Canvas, &str)) {
        let mut icons = Cache::default();
        let theme = self.t.clone();
        let c = Island {
            style: "notch".into(),
            size: "large".into(),
            ..Island::default()
        };
        let t = paint::dress(&theme, &c);
        let now = ambient::unix() / 60 * 60;
        let mut song = song();
        song.title = pick("Cerros a la tarde", "Hills at Dusk").into();
        song.artist = "VEIL".into();
        let dial = Dial {
            name: pick("Foco", "Focus").into(),
            text: "24:59".into(),
            running: true,
            pomodoro: true,
            part: 0.99,
        };
        let mut review = happening(
            pick("Revisión de diseño", "Design review"),
            now + 5 * 60,
            45,
            0x5b8def,
        );
        review.link = "https://example.com/review".into();
        let next = vec![
            review,
            happening(
                pick("Almuerzo del equipo", "Team lunch"),
                now + 2 * 3600,
                60,
                0xf2a65a,
            ),
            happening(pick("Gimnasio", "Gym"), now + 8 * 3600, 60, 0x63c08c),
            happening(
                pick("Día de estreno", "Launch day"),
                now + 86_400,
                30,
                0xe5737f,
            ),
        ];
        let calm = Facts {
            clock: "10:08".into(),
            song: None,
            dial: None,
            next: vec![],
            tray: vec![],
            chat: vec![],
            ..Facts::sample()
        };
        let music = Facts {
            song: Some(song.clone()),
            ..calm.clone()
        };
        let full = Facts {
            song: Some(song),
            dial: Some(dial.clone()),
            next,
            chat: talk(),
            ..calm.clone()
        };
        let shot = |f: &Facts,
                    toast: Option<&Toast>,
                    own: Option<&Text>,
                    face: Face,
                    icons: &mut Cache| {
            let mut s = Shot::new(&t, &c, f);
            s.k = 3.;
            s.now.toast = toast;
            s.own.text = own;
            let layer = s.layer(face, icons);
            let shape = layer.target();
            let b = Canvas::new(shape[0] as i32 + 240, shape[1] as i32 + 8);
            let scene = Scene {
                t: &t,
                c: &c,
                shape,
                new: &layer,
                old: None,
                at: 1.,
                turn: 0,
                beats: Some([0.45, 0.9, 0.62, 1., 0.38]),
                glass: None,
            };
            compose(&b, b.w / 2, &scene);
            b
        };
        keep(
            &shot(&calm, None, None, Face::Rest, &mut icons),
            "isla-hora",
        );
        keep(
            &shot(&music, None, None, Face::Rest, &mut icons),
            "isla-reposo",
        );
        keep(
            &shot(&music, None, None, Face::Peek, &mut icons),
            "isla-musica",
        );
        let count = Facts {
            dial: Some(dial),
            ..calm.clone()
        };
        keep(
            &shot(&count, None, None, Face::Peek, &mut icons),
            "isla-temporizador",
        );
        let mut flow = toast(
            "n8n",
            pick("Flujo terminado", "Workflow finished"),
            pick("Informe semanal enviado", "Weekly report sent"),
        );
        (flow.news.glyph, flow.news.color) = ("\u{e945}", Some(0xffea_4b71));
        keep(
            &shot(&calm, Some(&flow), None, Face::Toast, &mut icons),
            "isla-n8n",
        );
        let mut meet = toast(
            pick("Calendario", "Calendar"),
            pick("Revisión de diseño", "Design review"),
            pick("en 5 min", "in 5 min"),
        );
        meet.news.glyph = "\u{e787}";
        meet.news.acts = vec![
            (pick("Entrar", "Join").into(), Action::Close),
            (pick("Posponer", "Snooze").into(), Action::Close),
        ];
        keep(
            &shot(&calm, Some(&meet), None, Face::Toast, &mut icons),
            "isla-reunion",
        );
        let ask = Text::new("");
        keep(
            &shot(&full, None, Some(&ask), Face::Open(Tab::Mind), &mut icons),
            "isla-ia",
        );
        let mut bare = full.clone();
        bare.chat[0].answer.clear();
        keep(
            &shot(&bare, None, Some(&ask), Face::Open(Tab::Mind), &mut icons),
            "isla-ia-vacia",
        );
        keep(
            &shot(&full, None, None, Face::Open(Tab::Now), &mut icons),
            "isla-ahora",
        )
    }
}
