//! Una nota abierta en un panel, fuera del escritorio: el mismo archivo y el mismo editor.
use super::*;

pub struct Sheet {
    pub id: String,
    /// Dónde se dibujó, en unidades del panel.
    area: Area,
    note: notes::Notes,
    held: bool,
}
impl Sheet {
    pub fn open(id: &str) -> Self {
        Self {
            id: id.into(),
            area: [0; 4],
            note: notes::Notes::open(notes::folder().join(format!("{id}.txt"))),
            held: false,
        }
    }
    pub fn paint(&mut self, b: &Canvas, t: &Theme, c: &Config, area: Area, typing: bool) {
        self.area = area;
        let (options, load, out) = Default::default();
        let data = Data {
            c,
            now: crate::system::now(),
            cells: [2, 2],
            options: &options,
            song: None,
            load: &load,
            charge: Default::default(),
            typing,
            calm: false,
            live: false,
            out: &out,
        };
        let mut paper = Paper {
            b,
            t,
            w: area[2],
            h: area[3],
            dock: 0,
            icons: &mut Default::default(),
            hits: &mut vec![],
            over: None,
        };
        let note = &mut self.note;
        b.moved([area[0], area[1]], || {
            if let Err(e) = note.paint(&mut paper, &data) {
                paper.note(&e, "\u{e783}")
            }
        })
    }
    /// El puntero en el panel. Nada si no le toca a la nota.
    pub fn touch(&mut self, what: Touch, (x, y): (i32, i32)) -> Option<Reply> {
        let [l, t, w, h] = self.area;
        let inside = (l..l + w).contains(&x) && (t..t + h).contains(&y);
        match what {
            Touch::Down if inside => self.held = true,
            _ if !self.held => return None,
            Touch::Up | Touch::Lost => self.held = false,
            _ => {}
        }
        Some(self.note.touch(what, [x - l, y - t]))
    }
    pub fn editor(&mut self) -> &mut dyn Widget {
        &mut self.note
    }
}
/// La nota que se abre con el atajo: la del widget, la última que se escribió o una nueva.
pub fn usual(c: &Config) -> String {
    let own = c.desk.iter().find(|s| s.kind == "notes");
    if let Some(id) = own.and_then(|s| {
        let path = notes::path(s);
        Some(path.file_stem()?.to_str()?.to_owned())
    }) {
        return id;
    }
    let when = |id: &String| {
        let file = notes::folder().join(format!("{id}.txt"));
        std::fs::metadata(file).and_then(|m| m.modified()).ok()
    };
    notes::list()
        .into_iter()
        .max_by_key(when)
        .unwrap_or_else(|| "nota".into())
}
/// Un nombre libre para una nota nueva.
pub fn fresh() -> String {
    fresh_id(&[], "nota", notes::taken)
}
