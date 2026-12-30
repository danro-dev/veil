//! Un hábito: un casillero por día y la racha. Las fechas van en un archivo de texto, una por línea.
use super::{
    art::{office, trinket},
    craft::*,
    kept::*,
    notes::Paged,
    *,
};
use crate::draw::Ink;
use std::{collections::BTreeSet, path::PathBuf};

const TODAY: u32 = 0;
/// Los casilleros se numeran desde hoy hacia atrás.
const PEG: u32 = 1;
/// Diez años de fechas alcanzan para cualquier racha.
const MOST: usize = 3660;
const LETTERS: [&str; 7] = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];
const COLORS: [(&str, &str, u32); 6] = [
    ("green", "Verde", 0x43b86b),
    ("blue", "Celeste", 0x3fa0ee),
    ("pink", "Rosa", 0xf0688f),
    ("amber", "Ámbar", 0xf2a531),
    ("lilac", "Lila", 0x9a72e8),
    ("red", "Rojo", 0xe5503f),
];

pub fn path(s: &Spot) -> PathBuf {
    notes::folder().join(format!("{}.habitos", s.id))
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[("board", tr!("Tablero")), ("flat", tr!("Plano"))],
        ),
        option(
            "title",
            tr!("Qué hacés cada día"),
            "text",
            tr!("Mi hábito").into(),
        ),
        choice("color", tr!("Color"), &COLORS.map(|c| (c.0, tr!(c.1)))),
    ]
}
pub struct Habits {
    file: Paged,
    days: BTreeSet<i32>,
    board: Kept,
    pegs: Stamp,
    words: Stamp,
}
/// «2027-01-31» de un día contado desde el año 0.
fn written(mut n: i32) -> String {
    // Se busca hacia abajo desde un año aproximado: son pocas vueltas y no hay cuentas nuevas.
    let mut y = n / 365 + 1;
    while days_to(y, 1, 1) > n {
        y -= 1
    }
    n -= days_to(y, 1, 1);
    let mut m = 1;
    loop {
        let (_, _, long, _) = crate::system::month(y, m, 0);
        if n < long {
            return format!("{y:04}-{m:02}-{:02}", n + 1);
        }
        n -= long;
        m += 1
    }
}
fn parse(text: &str) -> BTreeSet<i32> {
    let mut all: BTreeSet<i32> = text.lines().filter_map(day).collect();
    while all.len() > MOST {
        all.pop_first();
    }
    all
}
/// Días seguidos hasta hoy. Si hoy todavía falta, la de ayer sigue en pie.
fn streak(days: &BTreeSet<i32>, today: i32) -> i32 {
    let end = if days.contains(&today) {
        today
    } else {
        today - 1
    };
    (0..).take_while(|n| days.contains(&(end - n))).count() as i32
}
/// Cómo se reparten los casilleros: el primero, el paso, y cuántos a lo ancho y a lo alto.
struct Plan {
    at: [i32; 2],
    step: i32,
    across: i32,
    down: i32,
    /// Cada columna es una semana, en vez de cada fila.
    weeks: bool,
}
impl Plan {
    fn new(cells: [i32; 2]) -> Self {
        match cells {
            [2, 1] => Self {
                at: [11, 49],
                step: 24,
                across: 7,
                down: 1,
                weeks: false,
            },
            [2, 2] => Self {
                at: [11, 55],
                step: 24,
                across: 7,
                down: 5,
                weeks: false,
            },
            _ => Self {
                at: [18, 44],
                step: 19,
                across: 18,
                down: 7,
                weeks: true,
            },
        }
    }
    fn many(&self) -> i32 {
        self.across * self.down
    }
    /// Casillero de hace `ago` días.
    fn place(&self, ago: i32) -> [i32; 4] {
        let n = self.many() - 1 - ago;
        let (x, y) = if self.weeks {
            (n / self.down, n % self.down)
        } else {
            (n % self.across, n / self.across)
        };
        let [left, top] = self.at;
        [
            left + x * self.step,
            top + y * self.step,
            self.step,
            self.step,
        ]
    }
}
impl Habits {
    pub fn open(path: PathBuf) -> Self {
        let (file, text) = Paged::open(path);
        Self {
            file,
            days: parse(&text),
            board: Kept::default(),
            pegs: Stamp::default(),
            words: Stamp::default(),
        }
    }
    fn flip(&mut self, day: i32) {
        if !self.days.remove(&day) {
            self.days.insert(day);
        }
    }
    fn said(streak: i32) -> String {
        match streak {
            0 => tr!("Empezá hoy").into(),
            1 => tr!("1 día seguido").into(),
            n => say!("{n} días seguidos", "{n} days in a row"),
        }
    }
}
fn today(d: &Data) -> i32 {
    days_to(d.now.wYear.into(), d.now.wMonth.into(), d.now.wDay.into())
}
impl Widget for Habits {
    fn every(&self, _: &Data) -> Option<Duration> {
        Some(Duration::from_secs(86_400))
    }
    fn settle(&mut self) -> bool {
        self.board.settle()
    }
    fn dress(&mut self) {
        let t = crate::system::now();
        let now = days_to(t.wYear.into(), t.wMonth.into(), t.wDay.into());
        // Una racha de doce días y, antes, un mes con altibajos.
        let old = (12..130).filter(|n| craft::hash(*n, 5) > 0.35);
        self.days = (0..12).chain(old).map(|n| now - n).collect()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        if let Some(e) = &self.file.error {
            return Err(e.clone());
        }
        let now = today(d);
        let (plan, skin) = (Plan::new(d.cells), p.skin());
        let col = COLORS.iter().find(|c| c.0 == d.text("color"));
        let col = rgb(col.unwrap_or(&COLORS[0]).2);
        let object = p.design(d) == "board";
        let title = d.text("title");
        let run = Self::said(streak(&self.days, now));
        let done = self.days.contains(&now);
        let marks: Vec<bool> = (0..plan.many())
            .map(|n| self.days.contains(&(now - n)))
            .collect();
        let head = if d.cells[1] == 1 { 8 } else { 14 };
        let letters = !plan.weeks;
        let weekday = |ago: i32| (i32::from(d.now.wDayOfWeek) - ago).rem_euclid(7) as usize;
        if object {
            let inset = 1.5;
            let pegs: Vec<[f32; 4]> = (0..plan.many())
                .map(|n| {
                    let [x, y, w, h] = plan.place(n).map(|v| v as f32);
                    [x + inset, y + inset, w - inset * 2., h - inset * 2.]
                })
                .collect();
            let holes = pegs.clone();
            let large = d.cells[1] == 2;
            let ready = self.board.ready(p, (skin, d.cells), move |b| {
                vec![b.film(|s| {
                    let stuff = if skin.dark {
                        art::Stuff::Walnut
                    } else {
                        art::Stuff::Oak
                    };
                    art::case(s, body(b.size), if large { 18. } else { 15. }, stuff, &skin);
                    for area in &holes {
                        trinket::peg(s, *area, 0., WHITE, &skin)
                    }
                })]
            });
            if !ready {
                return Ok(());
            }
            p.put(&self.board.films[0]);
            let gems = self
                .pegs
                .drawn(p, (&marks, col.map(f32::to_bits), skin), |s| {
                    for (area, on) in pegs.iter().zip(&marks) {
                        if *on {
                            trinket::peg(s, *area, 1., col, &skin)
                        }
                    }
                });
            p.put(gems);
            let key = (title, &run, skin, weekday(0), done);
            let words = self.words.get(p, key, |b| {
                let stuff = if skin.dark {
                    art::Stuff::Walnut
                } else {
                    art::Stuff::Oak
                };
                let [strong, soft] = inks(stuff, &skin);
                let left = Ink {
                    side: 0.,
                    bold: true,
                    ..ink(14., strong)
                };
                let y = head as f32;
                let room = b_width(d.cells) - 32.;
                engrave(b, title, [16., y, room - 36., 18.], &left, stuff, &skin);
                let two = Ink {
                    side: 0.,
                    ..ink(12., soft)
                };
                let below = if d.cells[1] == 1 { 23. } else { 31. };
                if plan.weeks {
                    let end = Ink { side: 1., ..two };
                    engrave(b, &run, [180., y, 158., 18.], &end, stuff, &skin)
                } else if d.cells[1] == 1 {
                    // En una sola fila la racha va al lado del título.
                    engrave(b, &run, [16., below, 130., 14.], &two, stuff, &skin)
                } else {
                    engrave(b, &run, [16., below, 130., 14.], &two, stuff, &skin);
                }
            });
            p.put(words);
            let area = [p.w - 48, head - 4, 36, 32];
            let over = p.spot(
                area,
                if done {
                    tr!("Hoy, hecho: desmarcar")
                } else {
                    tr!("Marcar hoy")
                },
                Act::Own(TODAY),
            );
            let size = [36, 32];
            let mut s = p.slab(size);
            let tone = if done {
                lit(col, 0.9)
            } else {
                rgb(if skin.dark { 0x34373e } else { 0xfaf7f0 })
            };
            art::key(
                &mut s,
                [4., 3., 28., 25.],
                9.,
                if over { lit(tone, 1.12) } else { tone },
                done,
            );
            p.put_at(&s.film(), [area[0] as f32, area[1] as f32], 1.);
            let sign = if done || skin.dark {
                0xffff_ffff
            } else {
                0xff2a_2c31
            };
            p.b.glyph("\u{e73e}", [area[0], area[1] - 1, 36, 32], 13, sign)
        } else {
            let (b, t) = (p.b, p.t);
            b.text(title, [16, head, p.w - 70, 18], 14, t.fg, true, false);
            let below = if d.cells[1] == 1 { 23 } else { 31 };
            if plan.weeks {
                let end = Ink {
                    side: 1.,
                    ..ink(12., t.muted)
                };
                b.print(&run, [180., head as f32, 158., 18.], &end)
            } else {
                b.text(&run, [16, below, 130, 15], 12, t.muted, false, false)
            }
            for (n, on) in marks.iter().enumerate() {
                let [x, y, w, h] = plan.place(n as i32);
                let area = [x + 2, y + 2, w - 4, h - 4];
                if *on {
                    b.rect(area[0], area[1], area[2], area[3], 5, t.accent)
                } else {
                    b.rect(area[0], area[1], area[2], area[3], 5, t.soft(0.12));
                    if t.contrast {
                        b.stroke(area, 5, 1., t.muted)
                    }
                }
            }
            let area = [p.w - 46, head - 6, 32, 32];
            let name = if done {
                tr!("Hoy, hecho: desmarcar")
            } else {
                tr!("Marcar hoy")
            };
            p.button(area, "\u{e73e}", 15, name, Act::Own(TODAY))
        }
        if letters {
            for ago in 1..plan.many() {
                let area = plan.place(ago);
                let name = if self.days.contains(&(now - ago)) {
                    say!(
                        "Hace {ago} días ({}): hecho",
                        "{ago} days ago ({}): done",
                        tr!(LETTERS[weekday(ago)])
                    )
                } else {
                    say!(
                        "Hace {ago} días ({}): sin hacer",
                        "{ago} days ago ({}): not done",
                        tr!(LETTERS[weekday(ago)])
                    )
                };
                if p.spot(area, &name, Act::Own(PEG + ago as u32)) {
                    let [x, y, w, h] = area;
                    p.b.stroke(
                        [x + 1, y + 1, w - 2, h - 2],
                        7,
                        1.5,
                        office_edge(object, &skin, p.t),
                    )
                }
            }
        }
        Ok(())
    }
    fn press(&mut self, what: u32, d: &Data) -> Reply {
        let ago = if what == TODAY {
            0
        } else {
            (what - PEG) as i32
        };
        self.flip(today(d) - ago);
        Reply::Changed
    }
    fn reread(&mut self) {
        if let Some(text) = self.file.fresh() {
            self.days = parse(&text)
        }
    }
    fn flush(&mut self) {
        let text: String = self.days.iter().map(|d| written(*d) + "\n").collect();
        if parse(&text) != self.days || text.is_empty() && self.file.holds("") {
            return;
        }
        self.file.write(&text);
    }
}
/// Con qué se marca el casillero bajo el puntero.
fn office_edge(object: bool, skin: &art::Skin, t: &Theme) -> u32 {
    match (object, skin.dark) {
        (false, _) => t.accent,
        (_, true) => 0xffff_ffff,
        _ => hex(office::cover("white")) | 0xff00_0000,
    }
}
fn b_width(cells: [i32; 2]) -> f32 {
    (cells[0] * 100 - 12) as f32
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates_go_out_and_back() {
        for text in ["2026-12-30", "2028-02-29", "2027-01-01", "1999-03-01"] {
            assert_eq!(written(day(text).unwrap()), text)
        }
        assert_eq!(parse("2027-01-01\nbasura\n2027-01-01\n").len(), 1);
    }
    #[test]
    fn streaks() {
        let at = |list: &[i32]| list.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(streak(&at(&[8, 9, 10]), 10), 3);
        // Hoy falta, pero el día no terminó.
        assert_eq!(streak(&at(&[8, 9]), 10), 2);
        assert_eq!(streak(&at(&[7, 8]), 10), 0);
        assert_eq!(streak(&at(&[]), 10), 0);
    }
    #[test]
    fn today_is_the_last_one() {
        for cells in [[2, 1], [2, 2], [4, 2]] {
            let plan = Plan::new(cells);
            let [w, h] = cells.map(|v| v * 100 - 12);
            let last = plan.place(0);
            for ago in 0..plan.many() {
                let [x, y, pw, ph] = plan.place(ago);
                assert!(
                    x >= 6 && y >= 40 && x + pw <= w - 6 && y + ph <= h - 7,
                    "{cells:?} {ago}"
                );
                assert!(x <= last[0] && y <= last[1])
            }
        }
    }
    #[test]
    fn marking_saves_a_readable_file() {
        let path = std::env::temp_dir().join(format!("veil-habito-{}.habitos", std::process::id()));
        let mut h = Habits::open(path.clone());
        let d = super::super::tests::data();
        assert_eq!(h.press(TODAY, &d), Reply::Changed);
        h.press(PEG + 1, &d);
        h.flush();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert_eq!(Habits::open(path.clone()).days, h.days);
        // Desmarcar todo también se guarda.
        h.press(TODAY, &d);
        h.press(PEG + 1, &d);
        h.flush();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
        let _ = std::fs::remove_file(path);
    }
}
