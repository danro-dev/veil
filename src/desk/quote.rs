//! Una frase por día. Las de fábrica son nuestras; las tuyas salen de una nota, una por renglón.
use super::{art::office, craft::rgb, kept::*, *};
use crate::draw::Ink;

#[derive(Default)]
pub struct Quote {
    sheet: Kept,
    words: Stamp,
    /// Cuántas se pasaron a mano desde la de hoy.
    ahead: usize,
    day: i32,
    /// La nota elegida y lo que dice.
    own: (String, Vec<String>),
    known: bool,
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[("card", tr!("Tarjeta")), ("flat", tr!("Plano"))],
        ),
        notes::paper(),
        toggle("hand", tr!("Letra de a mano"), true),
        option("file", tr!("Tu lista, en una nota"), "note", "".into()),
    ]
}
/// Escritas para VEIL: no son citas de nadie.
fn ours() -> [String; 24] {
    [
        say!(
            "Lo de hoy, hoy. Lo otro puede esperar.",
            "Today’s things today. The rest can wait."
        ),
        say!(
            "Un paso chico también cambia el paisaje.",
            "A small step changes the view too."
        ),
        say!(
            "Hacelo simple y después hacelo lindo.",
            "Make it simple, then make it lovely."
        ),
        say!(
            "Descansar es parte del trabajo.",
            "Resting is part of the work."
        ),
        say!(
            "Lo que se empieza ya pesa la mitad.",
            "Once started, it weighs half as much."
        ),
        say!("Preguntar ahorra caminos.", "Asking saves you a few roads."),
        say!(
            "Nadie ve el borrador: escribilo igual.",
            "Nobody sees the draft: write it anyway."
        ),
        say!(
            "La calma también es una herramienta.",
            "Calm is a tool too."
        ),
        say!(
            "Dejá lugar para lo que todavía no sabés.",
            "Leave room for what you don’t know yet."
        ),
        say!(
            "Una cosa bien vale por tres a medias.",
            "One thing done well beats three halves."
        ),
        say!(
            "Lo difícil se vuelve costumbre de a poco.",
            "Hard things turn into habits, slowly."
        ),
        say!(
            "Abrí la ventana. Después seguí.",
            "Open the window. Then carry on."
        ),
        say!(
            "Cuidá el tiempo de los demás como el tuyo.",
            "Treat other people’s time like your own."
        ),
        say!(
            "Si no sale, cambiá de silla.",
            "If it won’t come out, change chairs."
        ),
        say!(
            "Decir que no a tiempo es un regalo.",
            "A timely no is a gift."
        ),
        say!(
            "Guardá algo de energía para lo que te gusta.",
            "Save some energy for what you love."
        ),
        say!(
            "Terminar también es una habilidad.",
            "Finishing is a skill too."
        ),
        say!(
            "El orden de la mesa ordena la cabeza.",
            "A tidy desk tidies the mind."
        ),
        say!(
            "Mirá lejos un rato: los ojos piensan mejor.",
            "Look far away for a bit: eyes think better."
        ),
        say!(
            "Lo hecho con ganas se nota.",
            "You can tell when it was made with care."
        ),
        say!(
            "Aprender algo nuevo rejuvenece el día.",
            "Learning something new makes the day younger."
        ),
        say!("Tomá agua. En serio.", "Drink some water. Really."),
        say!(
            "Mañana vas a agradecer lo que ordenes hoy.",
            "Tomorrow you’ll thank today’s tidying."
        ),
        say!(
            "Festejá lo chiquito: lo grande está hecho de eso.",
            "Celebrate small things: big ones are made of them."
        ),
    ]
}
/// Los renglones con algo escrito. Los que empiezan con # son comentarios.
fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.chars().take(240).collect())
        .take(500)
        .collect()
}
impl Quote {
    fn pick(&mut self, d: &Data) -> String {
        let day = days_to(d.now.wYear.into(), d.now.wMonth.into(), d.now.wDay.into());
        if self.day != day {
            (self.day, self.ahead) = (day, 0)
        }
        let file = d.text("file");
        if self.own.0 != file || !self.known {
            let text = if file.is_empty() {
                String::new()
            } else {
                read_note(file)
            };
            self.own = (file.into(), lines(&text));
            self.known = true
        }
        let n = day as usize + self.ahead;
        if self.own.1.is_empty() {
            let all = ours();
            // Un paso que no divide a la cantidad: dos días seguidos no son vecinas en la lista.
            return all[n * 7 % all.len()].clone();
        }
        self.own.1[n % self.own.1.len()].clone()
    }
}
/// La letra más grande con la que entra, y sus renglones.
fn set(
    b: &Canvas,
    text: &str,
    [w, h]: [f32; 2],
    sizes: &[f32],
    color: u32,
) -> (Ink<'static>, Vec<String>) {
    let mut out = None;
    for size in sizes {
        let one = ink(*size, color);
        let most = (h / (size * 1.42)) as usize;
        let list = b.broken(text, w, most + 1, &one);
        let fits = list.len() <= most;
        out = Some((one, list));
        if fits {
            break;
        }
    }
    let (one, mut list) = out.unwrap_or_default();
    let most = (h / (one.size * 1.42)) as usize;
    if list.len() > most.max(1) {
        list = b.broken(text, w, most.max(1), &one)
    }
    (one, list)
}
impl Widget for Quote {
    fn every(&self, _: &Data) -> Option<Duration> {
        Some(Duration::from_secs(86_400))
    }
    fn settle(&mut self) -> bool {
        self.sheet.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let text = self.pick(d);
        let name = say!(
            "{text} Tocá para ver otra.",
            "{text} Click for another one."
        );
        let sizes = [21., 19., 17., 15.5, 14., 12.5, 11.];
        if p.design(d) != "card" {
            p.target([6, 6, p.w - 12, p.h - 12], p.t.inner, &name, Act::Own(0));
            let room = [18., 12., p.w as f32 - 36., p.h as f32 - 24.];
            let (one, list) = set(p.b, &text, [room[2], room[3]], &sizes, p.t.fg);
            lay(p.b, room, &one, &list);
            return Ok(());
        }
        let color = d.text("color").to_owned();
        let col = if color == "yellow" {
            rgb(0xfdf3cf)
        } else {
            office::note(&color)
        };
        let deep = office::cover(&color);
        let ready = self.sheet.ready(p, color, move |b| {
            let [w, h] = b.size.map(|v| v as f32);
            vec![b.film(|s| {
                let area = [11., 10., w - 22., h - 21.];
                s.turned([w / 2., h / 2.], -0.0035, |s| {
                    office::card(s, area, 4., col);
                    // Un filete impreso, como en una tarjeta de visita.
                    let [x, y, w, h] = area;
                    let line = Form::Box([x + 6., y + 6., w - 12., h - 12.], 2.);
                    s.bevel(line, 0.9, thin(deep, 0.5), thin(deep, 0.5));
                });
                let at = [w / 2., 10.5];
                office::tape(s, at, 52., 15., 0.006, craft::lit(deep, 1.25), false)
            })]
        });
        if !ready {
            return Ok(());
        }
        p.put(&self.sheet.films[0]);
        let own = printed(p.t, col);
        let hand = if d.on("hand") { "Segoe Print" } else { "" };
        let area = [11, 10, p.w - 22, p.h - 21];
        if p.spot(area, &name, Act::Own(0)) {
            p.b.stroke(area, 4, 1.6, own.accent)
        }
        let [w, h] = [p.w as f32, p.h as f32];
        let room = [26., 22., w - 52., h - 44.];
        p.put(self.words.get(p, (&text, hand, own.fg), |b| {
            b.hand(hand);
            let (one, list) = set(b, &text, [room[2], room[3]], &sizes, own.fg);
            lay(b, room, &one, &list)
        }));
        Ok(())
    }
    fn press(&mut self, _: u32, _: &Data) -> Reply {
        self.ahead += 1;
        Reply::Redraw
    }
    fn reread(&mut self) {
        self.known = false
    }
}
use craft::{thin, Form};
/// Los renglones, centrados en su lugar.
fn lay(b: &Canvas, [x, y, w, h]: [f32; 4], one: &Ink, list: &[String]) {
    let step = one.size * 1.42;
    let top = y + (h - step * list.len() as f32) / 2.;
    for (i, line) in list.iter().enumerate() {
        b.print(line, [x, top + i as f32 * step, w, step], one)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_list_of_your_own() {
        assert_eq!(lines("\n# mías\n uno \n\ndos"), ["uno", "dos"]);
        assert_eq!(lines(&"a".repeat(900))[0].len(), 240);
    }
    #[test]
    fn a_month_without_repeating() {
        let mut q = Quote::default();
        let mut d = super::super::tests::data();
        let mut seen = std::collections::HashSet::new();
        for day in 1..=24 {
            (d.now.wYear, d.now.wMonth, d.now.wDay) = (2027, 1, day);
            assert!(seen.insert(q.pick(&d)), "{day}")
        }
        let first = q.pick(&d);
        q.press(0, &d);
        assert_ne!(q.pick(&d), first);
        d.now.wDay = 25;
        q.pick(&d);
        assert_eq!(q.ahead, 0)
    }
}
