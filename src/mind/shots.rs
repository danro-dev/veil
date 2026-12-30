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
    pub fn preview_links(&mut self) {
        let (own, theme) = (self.c.clone(), self.t.clone());
        self.shoot_mind("", &[0, 1, 2, 3, 4, 5, 6]);
        self.shoot_links("", false, 4);
        self.shoot_links("-mal", true, 3);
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
            self.shoot_mind(name, &[1, 2, 6]);
            self.shoot_links(name, false, 1)
        }
        self.c = own.clone();
        self.t = Theme::plain();
        self.shoot_mind("-contraste", &[2, 5, 6]);
        self.shoot_links("-contraste", true, 2);
        self.t = theme;
        self.c.text_scale = 1.5;
        self.shoot_mind("-grande", &[1, 2, 6]);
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
