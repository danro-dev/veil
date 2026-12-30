//! La hora en otras ciudades: un reloj por zona, claro si allá es de día y oscuro si es de noche.
use super::{
    art::{time as art, *},
    kept::*,
    *,
};
use crate::{draw::Ink, system};

const SLOTS: [&str; 4] = ["zone", "zone2", "zone3", "zone4"];
const USUAL: [&str; 4] = [
    "Eastern Standard Time",
    "GMT Standard Time",
    "Tokyo Standard Time",
    "AUS Eastern Standard Time",
];
#[derive(Default)]
pub struct World {
    body: Kept,
    words: Stamp,
}
pub fn options() -> Vec<Opt> {
    let names = [
        tr!("Primera ciudad"),
        tr!("Segunda ciudad"),
        tr!("Tercera ciudad"),
        tr!("Cuarta ciudad"),
    ];
    let mut out = vec![choice(
        "design",
        tr!("Diseño"),
        &[("wall", tr!("Relojes de pared")), ("flat", tr!("Plano"))],
    )];
    out.extend((0..4).map(|i| option(SLOTS[i], names[i], "zone", USUAL[i].into())));
    out.push(stuff());
    out
}
/// Una ciudad por la que se conoce cada zona. Windows las llama «Hora estándar del este».
fn city(key: &str) -> Option<String> {
    Some(match key {
        "Eastern Standard Time" => say!("Nueva York", "New York"),
        "Central Standard Time" => "Chicago".into(),
        "Mountain Standard Time" => "Denver".into(),
        "Pacific Standard Time" => say!("Los Ángeles", "Los Angeles"),
        "Hawaiian Standard Time" => "Honolulu".into(),
        "Central Standard Time (Mexico)" => say!("Ciudad de México", "Mexico City"),
        "SA Pacific Standard Time" => "Bogotá".into(),
        "Venezuela Standard Time" => "Caracas".into(),
        "SA Western Standard Time" => "La Paz".into(),
        "Pacific SA Standard Time" => "Santiago".into(),
        "Argentina Standard Time" => "Buenos Aires".into(),
        "Montevideo Standard Time" => "Montevideo".into(),
        "Paraguay Standard Time" => "Asunción".into(),
        "E. South America Standard Time" => "São Paulo".into(),
        "GMT Standard Time" => say!("Londres", "London"),
        "Romance Standard Time" => say!("París", "Paris"),
        "W. Europe Standard Time" => say!("Berlín", "Berlin"),
        "Central Europe Standard Time" => say!("Praga", "Prague"),
        "GTB Standard Time" => say!("Atenas", "Athens"),
        "Turkey Standard Time" => say!("Estambul", "Istanbul"),
        "Israel Standard Time" => say!("Jerusalén", "Jerusalem"),
        "Egypt Standard Time" => say!("El Cairo", "Cairo"),
        "South Africa Standard Time" => say!("Johannesburgo", "Johannesburg"),
        "Russian Standard Time" => say!("Moscú", "Moscow"),
        "Arabian Standard Time" => say!("Dubái", "Dubai"),
        "India Standard Time" => say!("Nueva Delhi", "New Delhi"),
        "SE Asia Standard Time" => "Bangkok".into(),
        "China Standard Time" => say!("Pekín", "Beijing"),
        "Singapore Standard Time" => say!("Singapur", "Singapore"),
        "Tokyo Standard Time" => say!("Tokio", "Tokyo"),
        "Korea Standard Time" => say!("Seúl", "Seoul"),
        "AUS Eastern Standard Time" => say!("Sídney", "Sydney"),
        "New Zealand Standard Time" => "Auckland".into(),
        _ => return None,
    })
}
/// Un lugar con su hora y cuánto se aparta de la de acá.
#[derive(Clone, PartialEq, Hash)]
struct Spot {
    name: String,
    h: u16,
    m: u16,
    gap: String,
}
impl Spot {
    fn night(&self) -> bool {
        !(6..19).contains(&self.h)
    }
}
/// Minutos que una hora le lleva a la universal: de once atrás a trece adelante.
fn ahead([h, m]: [u16; 2], universal: i32) -> i32 {
    let v = (i32::from(h) * 60 + i32::from(m) - universal).rem_euclid(1440);
    // Las horas se leen una después de la otra: el minuto puede cambiar en el medio.
    let v = (v as f32 / 5.).round() as i32 * 5;
    if v > 780 {
        v - 1440
    } else {
        v
    }
}
/// La diferencia con la hora de acá. Tokio está trece horas adelante de Santiago, no once atrás.
fn gap(there: [u16; 2], here: [u16; 2], universal: i32) -> String {
    let v = ahead(there, universal) - ahead(here, universal);
    if v == 0 {
        return tr!("Igual que acá").into();
    }
    let sign = if v > 0 { '+' } else { '−' };
    let (h, m) = (v.abs() / 60, v.abs() % 60);
    match m {
        0 => format!("{sign}{h} h"),
        m => format!("{sign}{h}:{m:02} h"),
    }
}
fn places(d: &Data) -> Vec<Spot> {
    let most = if d.cells[0] == 2 { 2 } else { 4 };
    let now = [d.now.wHour, d.now.wMinute];
    let real = system::now();
    let universal = (crate::ambient::unix().rem_euclid(86_400) / 60) as i32;
    let mut all = None;
    SLOTS[..most]
        .iter()
        .map(|slot| {
            let key = d.text(slot);
            let Some((h, m)) = system::zone_time(key) else {
                return Spot {
                    name: tr!("Acá").into(),
                    h: now[0],
                    m: now[1],
                    gap: String::new(),
                };
            };
            let name = city(key).unwrap_or_else(|| {
                let all = all.get_or_insert_with(system::zones);
                let own = all.iter().find(|z| z.0 == key);
                own.map_or_else(|| key.into(), |z| clock::short(&z.1))
            });
            Spot {
                name,
                h,
                m,
                gap: gap([h, m], [real.wHour, real.wMinute], universal),
            }
        })
        .collect()
}
impl World {
    fn wall(&mut self, p: &mut Paper, d: &Data, list: &[Spot], time: impl Fn(&Spot) -> String) {
        let (skin, stuff) = (p.skin(), made(d, Stuff::Walnut));
        let large = d.cells[1] == 2;
        let step = (p.w - 12) as f32 / list.len() as f32;
        let (r, y) = if large { (41., 58.) } else { (25., 34.) };
        let at = move |i: usize| [6. + step * (i as f32 + 0.5), y];
        let night: Vec<bool> = list.iter().map(Spot::night).collect();
        let own = night.clone();
        let ready = self.body.ready(p, ("wall", skin, stuff, night), move |b| {
            let base = b.film(|s| {
                case(s, body(b.size), if large { 20. } else { 16. }, stuff, &skin);
                for (i, dark) in own.iter().enumerate() {
                    art::dial(s, at(i), r, *dark, skin.accent, large)
                }
            });
            let shine = b.film(|s| {
                for i in 0..own.len() {
                    dome(s, at(i), r * 0.9, 0.16)
                }
            });
            vec![base, shine]
        });
        if !ready {
            return;
        }
        p.put(&self.body.films[0]);
        let texts: Vec<_> = list.iter().map(|s| (s, time(s))).collect();
        let words = self.words.get(p, (&texts, stuff, skin), |b| {
            let [strong, soft] = inks(stuff, &skin);
            for (i, (spot, time)) in texts.iter().enumerate() {
                let x = 6. + step * i as f32 + 3.;
                let line = |text: &str, y: f32, size: f32, bold: bool, color: u32| {
                    let one = Ink {
                        bold,
                        ..ink(size, color)
                    };
                    engrave(b, text, [x, y, step - 6., size + 5.], &one, stuff, &skin)
                };
                if large {
                    line(&spot.name, 109., 13.5, true, strong);
                    line(time, 127., 17., false, strong);
                    line(&spot.gap, 150., 11.5, false, soft)
                } else {
                    line(&spot.name, 61., 11.5, true, strong)
                }
            }
        });
        p.put(words);
        let side = (r * 2.3) as i32;
        let mid = [side as f32 / 2.; 2];
        for (i, spot) in list.iter().enumerate() {
            let minute = f32::from(spot.m) / 60.;
            let hour = (f32::from(spot.h % 12) + minute) / 12.;
            let mut s = p.slab([side, side]);
            art::hands(
                &mut s,
                mid,
                r,
                [hour, minute],
                None,
                spot.night(),
                skin.accent,
            );
            let c = at(i);
            p.put_at(&s.film(), [c[0] - mid[0], c[1] - mid[1]], 1.)
        }
        p.put(&self.body.films[1])
    }
}
impl Widget for World {
    fn every(&self, _: &Data) -> Option<Duration> {
        Some(Duration::from_secs(60))
    }
    fn settle(&mut self) -> bool {
        self.body.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let list = places(d);
        let half = d.c.clock12;
        let time = move |s: &Spot| {
            if half {
                let h = (s.h + 11) % 12 + 1;
                format!("{h}:{:02} {}", s.m, if s.h < 12 { "AM" } else { "PM" })
            } else {
                format!("{}:{:02}", s.h, s.m)
            }
        };
        let names: Vec<_> = (list.iter())
            .map(|s| format!("{} {}", s.name, time(s)))
            .collect();
        let whole = [5, 4, p.w - 10, p.h - 11];
        if p.design(d) == "wall" {
            self.wall(p, d, &list, time);
            p.spot(whole, &names.join(", "), Act::Options);
            return Ok(());
        }
        p.target(whole, p.t.inner, &names.join(", "), Act::Options);
        let (b, t) = (p.b, p.t);
        let step = (p.w - 16) / list.len() as i32;
        let y = if d.cells[1] == 2 { 48 } else { 0 };
        for (i, s) in list.iter().enumerate() {
            let x = 8 + step * i as i32;
            b.text(
                &s.name,
                [x + 4, y + 10, step - 8, 18],
                12,
                t.muted,
                false,
                true,
            );
            let text = time(s);
            let size = fit(b, &text, step - 10, 23, true);
            b.figures(&text, [x, y + 28, step, 30], size, t.fg, true);
            let glyph = if s.night() { "\u{e708}" } else { "\u{e706}" };
            if s.gap.is_empty() {
                b.glyph(glyph, [x, y + 60, step, 16], 11, t.accent)
            } else {
                b.text(
                    &s.gap,
                    [x + 4, y + 60, step - 8, 16],
                    11,
                    t.accent,
                    false,
                    true,
                )
            }
        }
        Ok(())
    }
}
#[test]
fn the_short_way_around() {
    let utc = 7 * 60 + 25;
    assert_eq!(gap([12, 0], [12, 0], 0), "Igual que acá");
    assert_eq!(gap([1, 0], [22, 0], 60), "+3 h");
    assert_eq!(gap([22, 0], [1, 0], 60), "−3 h");
    assert_eq!(gap([17, 30], [12, 0], 720), "+5:30 h");
    // Tokio desde Santiago, y al revés, con el minuto cambiado entre una lectura y la otra.
    assert_eq!(gap([16, 25], [4, 26], utc), "+12 h");
    assert_eq!(gap([4, 25], [16, 25], utc), "−12 h");
    assert_eq!(gap([18, 25], [4, 25], utc), "+14 h");
}
#[test]
fn usual_zones_exist() {
    for key in USUAL {
        assert!(
            system::zone_time(key).is_some() && city(key).is_some(),
            "{key}"
        )
    }
}
