//! Imágenes de las conexiones, con datos inventados: no se le pregunta nada a nadie.
use crate::{
    mascot::{self, stage, Mood},
    panel::{section, Page, Pick, View},
    themes, Theme, Ui,
};

impl Ui {
    fn shoot_card(&mut self, name: &str) {
        self.card_layout();
        self.panel();
        assert_eq!(self.panel.labels.len(), self.panel.hits.len());
        self.card.save(&format!("conexiones-{name}.preview.png"))
    }
    /// La página del asistente en cada momento.
    fn shoot_mind(&mut self, tail: &str, cases: &[usize]) {
        for case in cases {
            stage::pick(&self.c.mind.pet, false);
            stage::pose(match case {
                0..=1 | 28 => Mood::Hello,
                22 => Mood::Write,
                2 | 21 => Mood::Glad,
                _ => Mood::Idle,
            });
            self.panel.talk.pet.away();
            self.panel.open(Page::Mind);
            self.panel.sample_mind(*case);
            self.shoot_card(&format!("asistente-{case}{tail}"))
        }
    }
    /// Personalización → Conexiones, de a una pantalla.
    fn shoot_links(&mut self, tail: &str, bad: bool, parts: usize) {
        self.panel.section = section::LINKS;
        self.panel.open(Page::Settings);
        self.panel.view = View::Rows;
        self.panel.show_links(&mut self.c, bad);
        for part in 0..parts {
            self.shoot_card(&format!("ajustes-{part}{tail}"));
            self.panel.scroll_by(self.panel.height - 40)
        }
    }
    /// La cuenta de ChatGPT en Conexiones: sin conectar, entrando y conectada.
    fn shoot_plan(&mut self, tail: &str, case: usize) {
        self.panel.section = section::LINKS;
        self.panel.open(Page::Settings);
        self.panel.view = View::Rows;
        self.panel.show_links(&mut self.c, false);
        self.panel.show_plan(&mut self.c, case);
        self.shoot_card(&format!("chatgpt-{case}{tail}"))
    }
    /// Los servicios con modelos gratis y cómo se elige uno.
    fn shoot_models(&mut self, tail: &str, cases: &[usize]) {
        for case in cases {
            self.panel.section = section::LINKS;
            self.panel.open(Page::Settings);
            self.panel.view = if *case > 3 {
                View::Pick(Pick::Model)
            } else {
                View::Rows
            };
            self.panel.show_links(&mut self.c, false);
            self.panel.show_models(&mut self.c, *case);
            self.panel.find = match case {
                6 => "gratis".into(),
                7 => "acme/otro-modelo".into(),
                _ => String::new(),
            };
            self.shoot_card(&format!("modelos-{case}{tail}"));
            self.panel.find.clear()
        }
    }
    /// Solo elegir el modelo, con los temas y la letra que más lo aprietan.
    pub fn preview_models(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_models("", &[0, 1, 2, 3, 4, 5, 6, 7]);
        self.shoot_mind("", &[0]);
        self.c.mode = "light".into();
        self.t = Theme::with(&self.c, "", true);
        self.shoot_models("-claro", &[4]);
        self.t = Theme::plain();
        self.shoot_models("-contraste", &[3, 4]);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_models("-grande", &[2, 3, 4]);
        self.shoot_mind("-grande", &[0]);
        self.c = own
    }
    /// Solo lo de ChatGPT, con los temas y la letra que más lo aprietan.
    pub fn preview_plan(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_plan("", 2);
        self.c.mode = "light".into();
        self.t = Theme::with(&self.c, "", true);
        self.shoot_plan("-claro", 0);
        self.shoot_mind("-claro", &[9]);
        self.c = own.clone();
        self.t = Theme::plain();
        self.shoot_mind("-contraste", &[8]);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_plan("-grande", 2);
        self.shoot_mind("-grande", &[0, 9]);
        self.c = own
    }
    /// Las dos mascotas en cada estado, de cuerpo entero y en los lugares chicos, con cada tema.
    pub fn preview_mascots(&mut self) {
        let own = self.t.clone();
        let light = {
            let mut c = self.c.clone();
            c.mode = "light".into();
            Theme::with(&c, "", true)
        };
        for (name, t) in [
            ("oscuro", own),
            ("claro", light),
            ("contraste", Theme::plain()),
        ] {
            let moods = mascot::MOODS;
            let (w, h) = (moods.len() as i32 * 128, 560);
            let b = crate::Canvas::new(w, h);
            b.rect(0, 0, w, h, 0, t.bg | 0xff00_0000);
            for (row, id) in ["robot", "cat"].into_iter().enumerate() {
                for (i, mood) in moods.into_iter().enumerate() {
                    stage::pick(id, false);
                    stage::pose(mood);
                    let (x, y) = (i as i32 * 128, row as i32 * 280);
                    let seat = stage::Seat::whole(x as f32 + 64., y as f32 + 168., 120.);
                    stage::Place::default().put(&b, &t, seat, false);
                    let face = stage::Seat::ring([x + 8, y + 196, 44]);
                    stage::Place::default().put(&b, &t, face, false);
                    for (n, side) in [(0, 28.), (1, 20.)] {
                        let at = [(x + 64 + n * 32) as f32, y as f32 + 204., side];
                        stage::mark(&b, &t, at, 16, t.fg, 1.)
                    }
                    b.text(
                        &format!("{mood:?}"),
                        [x, y + 246, 128, 22],
                        12,
                        t.muted,
                        false,
                        true,
                    )
                }
            }
            b.save(&format!("conexiones-mascotas-{name}.preview.png"))
        }
        // La conversación y los ajustes con cada una.
        for id in ["cat", "logo", "icon"] {
            self.c.mind.pet = id.into();
            self.shoot_mind(&format!("-{id}"), &[0, 1, 21, 28])
        }
        self.c.mind.pet = "robot".into();
        self.shoot_mind("", &[0, 1, 21, 22, 28]);
        self.c.text_scale = 1.5;
        self.shoot_mind("-grande", &[0, 21, 28]);
        self.c.text_scale = 1.;
        self.shoot_links("", false, 3)
    }
    /// Solo el asistente con lo de la persona, para mirarlo rápido.
    pub fn preview_hands(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_mind("", &[1, 10, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30]);
        self.shoot_links("", false, 2);
        self.c.mode = "light".into();
        self.t = Theme::with(&self.c, "", true);
        self.shoot_mind("-claro", &[21, 25]);
        self.c.mode = own.mode.clone();
        self.t = Theme::plain();
        self.shoot_mind("-contraste", &[10, 21, 26]);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_mind("-grande", &[1, 10, 21, 25]);
        self.c.text_scale = own.text_scale;
        self.c.mind.wide = 400;
        self.shoot_mind("-angosto", &[21, 26, 30]);
        self.c.mind.wide = 680;
        self.shoot_mind("-ancho", &[21, 23]);
        self.c = own
    }
    /// Solo el panel del costado, de los dos lados, y su botón en la barra.
    pub fn preview_side(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_mind("", &[0, 1, 2, 7, 10]);
        self.c.mind.pin = true;
        self.shoot_mind("-fijo", &[2]);
        self.c.mind = own.mind.clone();
        self.c.mind.side = "center".into();
        self.shoot_mind("-centro", &[0, 1]);
        self.c.mind = own.mind.clone();
        self.shoot_links("", false, 2);
        self.mind.side.lit = true;
        self.topbar();
        self.bar.save("conexiones-asistente-barra.preview.png");
        self.mind.side.lit = false;
        self.c.mode = "light".into();
        self.t = Theme::with(&self.c, "", true);
        self.shoot_mind("-claro", &[1]);
        self.t = Theme::plain();
        self.shoot_mind("-contraste", &[2]);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_mind("-grande", &[0, 1]);
        self.c = own;
        self.topbar()
    }
    /// Solo lo que busca en internet y lo que mira del equipo.
    pub fn preview_web(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_mind("", &[1, 17, 18, 19, 20]);
        self.shoot_links("", false, 2);
        self.c.mode = "light".into();
        self.t = Theme::with(&self.c, "", true);
        self.shoot_mind("-claro", &[17]);
        self.t = Theme::plain();
        self.shoot_mind("-contraste", &[17, 19]);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_mind("-grande", &[17, 19, 20]);
        self.shoot_links("-grande", false, 1);
        self.c = own
    }
    /// Quién contesta, en cada momento de las voces que se bajan.
    fn shoot_voices(&mut self, tail: &str, cases: &[usize], parts: usize) {
        for case in cases {
            self.panel.section = section::LINKS;
            self.panel.open(Page::Settings);
            self.panel.view = View::Rows;
            self.panel.show_voices(&mut self.c, *case);
            self.panel.scroll_by(-(1 << 21));
            for part in 0..parts {
                self.shoot_card(&format!("voces-{case}-{part}{tail}"));
                self.panel.scroll_by(self.panel.height - 40)
            }
        }
    }
    /// Solo hablarle: en la página, en la isla y en Conexiones.
    pub fn preview_voice(&mut self) {
        self.preview_tones();
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.c.mind.speak = true;
        self.shoot_mind("", &[1, 12, 13, 14, 15, 16]);
        self.shoot_links("", false, 3);
        self.preview_said();
        self.c.mode = "light".into();
        self.t = Theme::with(&self.c, "", true);
        self.shoot_mind("-claro", &[12, 13]);
        self.t = Theme::plain();
        self.shoot_mind("-contraste", &[13, 14]);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_mind("-grande", &[12, 13, 15]);
        self.c = own
    }
    fn preview_tones(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_voices("", &[0, 1, 2, 3, 4, 5, 6, 7], 4);
        self.c = own.clone();
        self.c.mode = "light".into();
        self.t = Theme::with(&self.c, "", true);
        self.shoot_voices("-claro", &[3], 4);
        self.t = Theme::plain();
        self.shoot_voices("-contraste", &[3], 4);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_voices("-grande", &[0, 3], 6);
        self.c = own
    }
    pub fn preview_links(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_mind(
            "",
            &[
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
            ],
        );
        // En el medio de la pantalla, con el alto de siempre.
        self.c.mind.side = "center".into();
        self.shoot_mind("-centro", &[0, 1, 7, 9]);
        self.c.mind = own.mind.clone();
        self.shoot_links("", false, 4);
        self.shoot_links("-mal", true, 3);
        for case in 0..3 {
            self.shoot_plan("", case)
        }
        for (name, view) in [
            ("automatizacion", View::Flow(0)),
            ("modelos", View::Pick(Pick::Model)),
        ] {
            self.panel.show_links(&mut self.c, false);
            self.panel.view = view;
            self.panel.scroll = 0;
            self.shoot_card(name)
        }
        for (name, id, mode) in [
            ("-claro", "", "light"),
            ("-papel", "papel", "light"),
            ("-neon", "neon", "dark"),
        ] {
            self.c = own.clone();
            if let Some(file) = themes::find(id) {
                self.c.theme = id.into();
                file.dress(&mut self.c)
            }
            self.c.mode = mode.into();
            self.t = Theme::with(&self.c, "", true);
            self.shoot_mind(name, &[1, 2, 6, 10]);
            self.shoot_links(name, false, 1)
        }
        self.c = own.clone();
        self.t = Theme::plain();
        self.shoot_mind("-contraste", &[2, 5, 6, 17]);
        self.shoot_links("-contraste", true, 2);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_mind("-grande", &[1, 2, 6, 10, 11, 12, 13, 17, 19]);
        self.shoot_links("-grande", false, 1);
        self.c = own;
        self.shoot_reply();
        self.panel.section = section::HOME;
        self.panel.view = View::Rows;
        self.panel.talk = Default::default();
        self.panel.web = Default::default();
        self.card_layout()
    }
    /// El buscador con una pregunta, su respuesta y la que no se pudo contestar.
    fn shoot_reply(&mut self) {
        let turn = crate::panel::talked().remove(1);
        self.show_page(Page::Overview);
        let s = &mut self.view.search;
        s.mind = Some("api.anthropic.com".into());
        s.write(&format!("{}{}", crate::search::ASK, turn.ask), &self.apps);
        self.shoot("conexiones-buscador-0");
        self.view.search.answer = Some(crate::search::Reply {
            ask: turn.ask.clone(),
            text: turn.answer,
            ..Default::default()
        });
        self.view.fill(&self.c, &self.apps, false);
        self.shoot("conexiones-buscador-1");
        self.view.search.answer = Some(crate::search::Reply {
            ask: turn.ask,
            error: Some(super::Fault::Key.text(super::Who::Claude)),
            fix: true,
            ..Default::default()
        });
        self.view.fill(&self.c, &self.apps, false);
        self.shoot("conexiones-buscador-2");
        self.view.search.answer = None;
        self.view.close()
    }
}
