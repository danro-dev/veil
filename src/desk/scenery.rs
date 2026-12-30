//! Una escena de Fondos en un recuadro. La dibuja otro proceso justo debajo de esta ventana.
use super::*;

pub struct Scenery;
pub fn options() -> Vec<Opt> {
    vec![option("scene", tr!("Escena"), "scene", "".into())]
}
impl Widget for Scenery {
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let id = d.text("scene");
        if id.is_empty() {
            p.target(
                [8, 8, p.w - 16, p.h - 16],
                12,
                tr!("Elegir una escena"),
                Act::Options,
            );
            p.note(tr!("Elegir una escena…"), "\u{e8b2}");
            return Ok(());
        }
        if d.live {
            return Ok(());
        }
        // Mientras arranca, sin batería o si no hay WebView2.
        p.note(
            tr!("La escena se muestra cuando está en marcha"),
            "\u{e8b2}",
        );
        Ok(())
    }
}
