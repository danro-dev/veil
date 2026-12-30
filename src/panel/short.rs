//! Páginas de las herramientas cortas: una carpeta, el temporizador y una nota.
use super::*;
use crate::{
    extras,
    short::{Do, PRESETS},
};

const HEAD: i32 = 58;
const LEFT: i32 = 18;
const WIDE: i32 = 376;
/// Un archivo de la carpeta: cuatro por fila.
const CELL: [i32; 2] = [94, 100];
const ROWS: i32 = 4;
impl Panel {
    pub(super) fn folder_height(&self) -> i32 {
        let n = match &self.folder.files {
            Some(Ok(list)) => list.len() as i32,
            _ => 0,
        };
        HEAD + ((n + 3) / 4).clamp(1, ROWS) * CELL[1] + 58
    }
    pub(super) fn timer_height(&self) -> i32 {
        HEAD + if self.tempo.is_some() { 118 } else { 0 } + 276
    }
}
impl Painter<'_> {
    pub(super) fn folder(&mut self) {
        let (b, t) = (self.b, self.t);
        let foot = self.p.size().1 - 50;
        let middle = [LEFT, HEAD, WIDE, foot - HEAD - 8];
        let list = match self.p.folder.files.clone() {
            None => {
                b.text(tr!("Buscando…"), middle, 14, t.muted, false, true);
                vec![]
            }
            Some(Err(e)) => {
                b.text(&e, middle, 14, t.muted, false, true);
                vec![]
            }
            Some(Ok(list)) if list.is_empty() => {
                b.text(
                    tr!("La carpeta está vacía"),
                    middle,
                    14,
                    t.muted,
                    false,
                    true,
                );
                list
            }
            Some(Ok(list)) => list,
        };
        let [w, h] = CELL;
        let rows = (list.len() as i32 + 3) / 4;
        self.begin_list(HEAD, foot - HEAD - 8, rows * h);
        let from = HEAD - self.p.scroll;
        let end = foot;
        for (i, f) in list.iter().enumerate() {
            let (x, y) = (LEFT + i as i32 % 4 * w, from + i as i32 / 4 * h);
            let area = [x + 2, y + 2, w - 4, h - 4];
            self.target(area, &f.name, Action::Launch(f.path.clone()));
            // Lo que no se ve no pide su icono.
            if y + h < HEAD || y > end {
                continue;
            }
            b.icon(
                &mut self.p.icons,
                &f.path,
                &f.name,
                x + w / 2 - 22,
                y + 10,
                44,
            );
            b.paragraph(&f.name, [x + 6, y + 58, w - 12, 34], 2, 11, t.fg)
        }
        self.end_list();
        let own = self.p.folder.own.clone();
        self.button(
            [LEFT, foot, WIDE, 38],
            tr!("Abrir en el Explorador"),
            Action::Extra(extras::Do::Explore(own)),
            false,
        )
    }
    pub(super) fn timer(&mut self) {
        let (b, t) = (self.b, self.t);
        let mut y = HEAD;
        if let Some(face) = self.p.tempo.clone() {
            b.text(
                &face.name,
                [LEFT + 4, y, 180, 24],
                13,
                t.muted,
                false,
                false,
            );
            b.text(
                &face.text,
                [LEFT + 2, y + 24, 140, 48],
                38,
                t.fg,
                true,
                false,
            );
            let go = if face.running {
                tr!("Pausar")
            } else {
                tr!("Seguir")
            };
            let mut x = LEFT + WIDE;
            let mut put = |ui: &mut Self, w: i32, label: &str, what, on| {
                x -= w;
                ui.button([x, y + 28, w, 40], label, Action::Short(what), on);
                x -= 6
            };
            put(self, 68, tr!("Quitar"), Do::Stop, false);
            if face.pomodoro {
                put(self, 64, tr!("Pasar"), Do::Skip, false)
            } else {
                put(self, 78, tr!("Reiniciar"), Do::Again, false)
            }
            put(self, 72, go, Do::Go, true);
            let full = WIDE - 8;
            let done = (full as f32 * face.part.clamp(0., 1.)).round() as i32;
            b.rect(LEFT + 4, y + 90, full, 4, 2, t.soft(0.16));
            b.rect(LEFT + 4, y + 90, done, 4, 2, t.accent);
            y += 118
        }
        let title = |b: &Canvas, text: &str, y: i32| {
            b.text(text, [LEFT + 4, y, WIDE, 28], 13, t.accent, true, false)
        };
        title(b, tr!("Temporizador"), y);
        let mut flow = Flow::new(LEFT, y + 32, WIDE, 8);
        let mut list: Vec<_> = PRESETS
            .iter()
            .map(|m| (format!("{m} min"), Do::Timer(*m)))
            .collect();
        list.push(("Pomodoro".into(), Do::Pomodoro));
        for (area, (label, what)) in flow.grid(3, 38, 6).into_iter().zip(list) {
            self.button(area, &label, Action::Short(what), false)
        }
        y += 32 + 92 + 10;
        title(b, tr!("Mantener despierto"), y);
        let note = self.p.quick.notes.get(&crate::quick::Tile::Awake).cloned();
        let on = note.is_some();
        let text = note.unwrap_or_else(|| tr!("Apagado").into());
        let long = b.measure(&text, 12, false) + 6;
        let area = [LEFT + WIDE - 4 - long, y, long, 28];
        b.text(&text, area, 12, t.muted, false, false);
        let mut flow = Flow::new(LEFT, y + 32, WIDE, 8);
        let last = if on {
            (crate::lang::pick("Apagar", "Turn off"), Do::Sleep)
        } else {
            (tr!("Hasta apagarlo"), Do::Awake(None))
        };
        let list = [
            ("30 min", Do::Awake(Some(30))),
            (tr!("1 hora"), Do::Awake(Some(60))),
            last,
        ];
        for (area, (label, what)) in flow.grid(3, 38, 3).into_iter().zip(list) {
            self.button(area, label, Action::Short(what), on && what == Do::Sleep)
        }
        b.paragraph(
            tr!("La pantalla no se apaga y el equipo no se suspende solo. Cerrar la tapa o suspenderlo a mano sigue funcionando."),
            [LEFT + 4, y + 80, WIDE - 8, 50],
            3,
            12,
            t.muted,
        )
    }
    pub(super) fn note(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let (w, h) = self.p.size();
        let name = self.p.sheet.as_ref().map(|s| s.id.clone());
        let name = name.unwrap_or_default();
        let step = |by| Action::Short(Do::Turn(by));
        self.icon(
            [LEFT, 49, 34, 34],
            "\u{e76b}",
            tr!("Nota anterior"),
            step(-1),
            false,
        );
        b.text(&name, [LEFT + 40, 49, 160, 34], 13, t.accent, true, true);
        self.icon(
            [LEFT + 206, 49, 34, 34],
            "\u{e76c}",
            tr!("Nota siguiente"),
            step(1),
            false,
        );
        self.button(
            [LEFT + WIDE - 118, 49, 118, 34],
            tr!("Nota nueva"),
            Action::Short(Do::NewNote),
            false,
        );
        let area = [LEFT, 92, w - 2 * LEFT, h - 92 - 18];
        b.rect(area[0], area[1], area[2], area[3], t.inner, self.surface);
        let typing = self.p.keyboard.is_none();
        if let Some(s) = &mut self.p.sheet {
            s.paint(b, t, c, area, typing)
        }
    }
}
#[cfg(test)]
impl Panel {
    /// Lo que pueden mostrar la carpeta y el temporizador.
    pub(super) fn sample_short(&mut self, case: usize) {
        use crate::{desk::Count, quick::Tile};
        self.folder = extras::sample();
        match case {
            1 => self.folder.files = None,
            2 => self.folder.files = Some(Err(tr!("No se pudo abrir la carpeta").into())),
            3 => {
                if let Some(Ok(list)) = &mut self.folder.files {
                    *list = (0..40).map(|i| list[i % list.len()].clone()).collect()
                }
            }
            _ => {}
        }
        let now = std::time::Instant::now();
        self.tempo = (case > 0).then(|| Count::begin(25, true, now).face(now));
        if case > 0 {
            self.quick
                .notes
                .insert(Tile::Awake, say!("Faltan {}", "{} left", "1 h 20 min"));
        } else {
            self.quick.notes.remove(&Tile::Awake);
        }
    }
}
