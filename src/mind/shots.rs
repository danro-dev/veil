//! Imágenes de las conexiones, con datos inventados: no se le pregunta nada a nadie.
use crate::{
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
    /// Solo el asistente con lo de la persona, para mirarlo rápido.
    pub fn preview_hands(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_mind("", &[1, 4, 10, 11]);
        self.shoot_links("", false, 2);
        self.t = Theme::plain();
        self.shoot_mind("-contraste", &[10]);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_mind("-grande", &[1, 10, 11]);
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
    /// Solo hablarle: en la página, en la isla y en Conexiones.
    pub fn preview_voice(&mut self) {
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
