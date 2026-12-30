//! El clima en el escritorio: una ventana al cielo de tu ciudad. El pronóstico lo trae `weather.rs`.
use super::{craft::*, kept::*, *};
use crate::{
    ambient,
    draw::Ink,
    panel::{warmth, Page},
    theme::alpha,
    weather::{self, Moment, Report, Scene, Sky},
};

const WHITE_INK: u32 = 0xffff_ffff;
const SOFT_INK: u32 = 0xfff0_f5fc;
const DAYS: [&str; 7] = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];

#[derive(Default)]
pub struct Climate {
    body: Kept,
    words: Stamp,
}
pub fn options() -> Vec<Opt> {
    vec![choice(
        "design",
        tr!("Diseño"),
        &[("window", tr!("Ventana al cielo")), ("flat", tr!("Plano"))],
    )]
}
/// Hora de la ciudad, sin minutos.
fn hour(r: &Report, m: &Moment, first: bool) -> String {
    if first {
        return tr!("Ahora").into();
    }
    format!("{:02}", r.clock(m.at).0)
}
fn range(m: &Moment, units: &str) -> String {
    let (low, high) = (
        weather::show(m.range.0, units),
        weather::show(m.range.1, units),
    );
    say!("Mín. {low}  ·  Máx. {high}", "Low {low}  ·  High {high}")
}
/// Lo que se escribe, ya resuelto. También es la clave con la que se guarda.
#[derive(Hash)]
struct Said {
    place: String,
    temp: String,
    sky: String,
    range: String,
    /// Lo mismo, cuando no hay lugar para las palabras.
    short: String,
    hours: Vec<(String, Sky, bool, String)>,
    /// Día, cielo, lluvia, mínima y máxima escritas, y su lugar en la semana en milésimos.
    days: Vec<Ahead>,
}
type Ahead = (String, Sky, u8, [String; 2], [i32; 2], [u32; 2]);
impl Said {
    fn new(r: &Report, now: i64, stale: Option<i64>, units: &str) -> Self {
        let m = r.current(now);
        let week = r.week(now);
        let low = week.iter().fold(f32::MAX, |v, m| v.min(m.range.0));
        let high = week.iter().fold(f32::MIN, |v, m| v.max(m.range.1));
        let part = |v: f32| ((v - low) / (high - low).max(1.) * 1000.) as i32;
        let day = |(i, m): (usize, &Moment)| {
            let name = if i == 0 {
                tr!("Hoy")
            } else {
                tr!(DAYS[r.weekday(m.at)])
            };
            let (a, b) = m.range;
            (
                name.to_owned(),
                m.sky,
                m.rain,
                [weather::show(a, units), weather::show(b, units)],
                [part(a), part(b)],
                [warmth(a), warmth(b)],
            )
        };
        let today = week.first().unwrap_or(m);
        let since = stale.map(|t| {
            // Un dato viejo se muestra, pero diciendo de cuándo es.
            let t = weather::local(t);
            say!("De las {}:{:02}", "From {}:{:02}", t.wHour, t.wMinute)
        });
        Self {
            place: r.place.clone(),
            temp: weather::show(m.temp, units),
            sky: m.sky.name().into(),
            short: since.clone().unwrap_or_else(|| {
                let [low, high] = [today.range.0, today.range.1].map(|v| weather::show(v, units));
                format!("{low} / {high}")
            }),
            range: since.unwrap_or_else(|| range(today, units)),
            hours: (r.ahead(now).iter().step_by(3).take(4).enumerate())
                .map(|(i, m)| {
                    (
                        hour(r, m, i == 0),
                        m.sky,
                        m.night,
                        weather::show(m.temp, units),
                    )
                })
                .collect(),
            days: week.iter().take(5).enumerate().map(day).collect(),
        }
    }
}
impl Climate {
    /// El vidrio con el cielo detrás. Devuelve si ya está.
    fn window(&mut self, p: &Paper, air: weather::draw::Air) -> bool {
        // Un paso cada veinte minutos y cada día de luna: así no se rehace a cada rato.
        let key = (
            air.sky,
            (air.day * 40.) as i32,
            (air.phase * 30.) as i32,
            p.skin().dark,
        );
        let ready = self.body.ready(p, key, move |b| {
            let [w, h] = b.size;
            let area = [5., 4., (w - 10) as f32, (h - 11) as f32];
            let form = Form::Box(area, 20.);
            let mut front = b.film(|s| super::art::ground(s, form, 4.));
            let mut scene = Scene::default();
            let px = |v: f32| (v * b.zoom).round() as i32;
            if let Some(sky) = scene.frame([w - 10, h - 11], b.zoom, 20, &air, 2.6) {
                front.lay(sky, px(5.), px(4.), 1.)
            }
            let glass = b.film(|s| {
                let [x, y, w, h] = area;
                if h > 120. {
                    // Donde van las horas el cielo se oscurece apenas: se lee con cualquier clima.
                    s.fill(form, |p, _| {
                        thin(BLACK, 0.2 * part(y + h * 0.42, y + h, p[1]))
                    })
                }
                if w > 300. {
                    let side = Form::Box([x + 190., y + 9., w - 199., h - 18.], 13.);
                    s.flat(side, thin(BLACK, 0.24));
                    s.bevel(side, 0.8, thin(BLACK, 0.14), thin(WHITE, 0.2))
                }
                super::art::sheen(s, form, area, 0.09);
                s.bevel(form, 1.5, thin(WHITE, 0.6), thin(BLACK, 0.26))
            });
            front.lay(&glass, 0, 0, 1.);
            vec![front]
        });
        if ready {
            p.put(&self.body.films[0])
        }
        ready
    }
    fn show(&mut self, p: &mut Paper, d: &Data, r: &Report, flat: bool) {
        let now = ambient::unix();
        let t = p.t;
        if !flat && !self.window(p, r.air(now)) {
            return;
        }
        let said = Said::new(r, now, d.out.stale, &d.c.weather.units);
        let cells = d.cells;
        let sky = (r.current(now).sky, r.current(now).night);
        // Los dibujos van aparte de las letras: sobre el cielo, las letras llevan sombra.
        let mut icons: Vec<([i32; 4], Sky, bool)> = vec![];
        if cells[1] == 2 {
            for (i, h) in said.hours.iter().enumerate() {
                icons.push(([15 + i as i32 * 41, 128, 26, 26], h.1, h.2))
            }
        }
        if cells[0] == 4 {
            for (i, day) in said.days.iter().enumerate() {
                icons.push(([241, 17 + i as i32 * 30, 25, 25], day.1, false))
            }
        }
        if flat {
            icons.push(match cells[1] {
                1 => ([p.w - 66, 10, 50, 50], sky.0, sky.1),
                _ => ([118, 30, 54, 54], sky.0, sky.1),
            });
            words(p.b, &said, cells, Some(t))
        } else {
            let film = self
                .words
                .shaded(p, 0.34, (&said, cells), |b| words(b, &said, cells, None));
            p.put(film)
        }
        for (area, sky, night) in icons {
            weather::icon(p.b, area, sky, night, t)
        }
    }
}
/// Todo el texto. Con un tema, plano sobre la placa; sin él, blanco sobre el cielo.
fn words(b: &Canvas, s: &Said, cells: [i32; 2], t: Option<&Theme>) {
    let (fg, soft) = t.map_or((WHITE_INK, SOFT_INK), |t| (t.fg, t.muted));
    let left = |size: f32, bold: bool, color: u32| Ink {
        side: 0.,
        bold,
        ..ink(size, color)
    };
    let tall = cells[1] == 2;
    let big = Ink {
        face: "Segoe UI Light",
        ..left(if tall { 58. } else { 41. }, false, fg)
    };
    let wide = if t.is_some() && tall { 100. } else { 156. };
    b.print(&s.place, [16., 10., wide, 19.], &left(13.5, true, fg));
    if !tall {
        b.print(&s.temp, [14., 27., 92., 40.], &big);
        let right = |size, bold, color| Ink {
            side: 1.,
            ..left(size, bold, color)
        };
        if t.is_some() {
            b.print(&s.sky, [16., 65., 100., 16.], &left(12., false, soft));
            b.print(&s.short, [112., 65., 62., 16.], &right(12., false, soft))
        } else {
            b.print(&s.sky, [84., 44., 88., 16.], &right(12.5, true, fg));
            b.print(&s.range, [52., 60., 120., 16.], &right(11.5, false, soft))
        }
        return;
    }
    b.print(&s.temp, [13., 24., 140., 58.], &big);
    b.print(&s.sky, [16., 80., 164., 18.], &left(13.5, true, fg));
    b.print(&s.range, [16., 96., 164., 16.], &left(12., false, soft));
    for (i, (hour, _, _, temp)) in s.hours.iter().enumerate() {
        let x = 8. + i as f32 * 41.;
        b.print(hour, [x, 117., 40., 13.], &ink(10.5, soft));
        let one = Ink {
            bold: true,
            ..ink(12.5, fg)
        };
        b.print(temp, [x, 154., 40., 16.], &one)
    }
    if cells[0] < 4 {
        return;
    }
    for (i, (name, _, rain, range, at, tone)) in s.days.iter().enumerate() {
        let y = 14. + i as f32 * 30.;
        b.print(name, [205., y, 38., 30.], &left(12.5, i == 0, fg));
        if *rain >= 20 {
            // Solo si vale la pena mirarlo.
            let blue = if t.is_some_and(|t| t.contrast) || t.is_some() {
                soft
            } else {
                0xffbf_e1ff
            };
            b.print(
                &crate::lang::percent(*rain),
                [266., y, 32., 30.],
                &ink(10.5, blue),
            )
        }
        b.print(&range[0], [296., y, 27., 30.], &ink(12., soft));
        let one = Ink {
            bold: true,
            ..ink(12., fg)
        };
        b.print(&range[1], [349., y, 28., 30.], &one);
        let (x, room, y) = (324, 24, y as i32 + 13);
        b.rect(x, y, room, 5, 2, alpha(fg, 0.24));
        let from = at[0] * room / 1000;
        let long = ((at[1] - at[0]) * room / 1000).max(5);
        if t.is_some_and(|t| t.contrast) {
            b.rect(x + from, y, long, 5, 2, fg)
        } else {
            b.gradient([x + from, y, long, 5], 2, tone[0], tone[1], 0.)
        }
    }
}
impl Widget for Climate {
    fn every(&self, d: &Data) -> Option<Duration> {
        // El sol se mueve de a poco y las horas pasan aunque no llegue nada nuevo.
        d.out.weather.is_some().then(|| Duration::from_secs(600))
    }
    fn settle(&mut self) -> bool {
        self.body.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let flat = p.design(d) != "window";
        let area = [5, 4, p.w - 10, p.h - 11];
        let open = Act::Run(Action::Page(Page::Weather));
        let name = match &d.out.weather {
            Some(r) => {
                self.show(p, d, r, flat);
                let m = r.current(ambient::unix());
                let temp = weather::show(m.temp, &d.c.weather.units);
                say!(
                    "Clima en {}: {temp}, {}",
                    "Weather in {}: {temp}, {}",
                    r.place,
                    m.sky.name()
                )
            }
            None => {
                let ready = d.c.weather.ready();
                let text = if ready {
                    tr!("Preguntando cómo está el cielo…")
                } else {
                    tr!("Elegí tu ciudad")
                };
                if flat {
                    p.note(text, "\u{e706}")
                } else {
                    let air = weather::draw::Air {
                        sky: Sky::Few,
                        day: 0.4,
                        phase: 0.5,
                        south: weather::moon::south(),
                    };
                    if self.window(p, air) {
                        let h = p.h as f32;
                        let film = self.words.shaded(p, 0.4, text, |b| {
                            let one = Ink {
                                bold: true,
                                ..ink(14.5, WHITE_INK)
                            };
                            b.print(text, [14., h / 2. - 14., 160., 24.], &one)
                        });
                        p.put(film)
                    }
                }
                text.to_owned()
            }
        };
        if p.spot(area, &name, open) {
            p.b.stroke(
                area,
                20,
                2.,
                alpha(if flat { p.t.accent } else { WHITE_INK }, 0.8),
            )
        }
        Ok(())
    }
}
