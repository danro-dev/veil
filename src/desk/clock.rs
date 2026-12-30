//! Reloj: diseños planos y, en `watch`, los que son un objeto. Con otra zona horaria si se pide.
use super::watch::{Time, Watch};
use super::*;
use crate::{
    draw::Ink,
    system::{self, MONTHS},
};

pub const DAYS: [&str; 7] = [
    "Domingo",
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
];
#[derive(Default)]
pub struct Clock(Watch);
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "design",
            tr!("Diseño"),
            &[
                ("digits", tr!("Cifras")),
                ("hands", tr!("Agujas")),
                ("stack", tr!("Apilado")),
                ("words", tr!("Palabras")),
                ("huge", tr!("Enorme")),
                ("dial", tr!("De pared")),
                ("flap", tr!("De fichas")),
                ("lcd", tr!("Digital")),
                ("nixie", tr!("Válvulas")),
            ],
        ),
        stuff(),
        choice(
            "face",
            tr!("Cuadrante"),
            &[
                ("auto", tr!("Del tema")),
                ("light", tr!("Claro")),
                ("dark", tr!("Oscuro")),
            ],
        ),
        toggle("date", tr!("Mostrar la fecha"), true),
        toggle("seconds", tr!("Mostrar los segundos"), false),
        toggle("sweep", tr!("Segundero continuo"), false),
        option("zone", tr!("Otra zona horaria"), "zone", "".into()),
    ]
}
/// Hora en palabras, como se dice: «las diez y cuarto», «quarter past ten».
pub fn words(h: u16, m: u16) -> String {
    const HOURS: [[&str; 2]; 12] = [
        ["las doce", "twelve"],
        ["la una", "one"],
        ["las dos", "two"],
        ["las tres", "three"],
        ["las cuatro", "four"],
        ["las cinco", "five"],
        ["las seis", "six"],
        ["las siete", "seven"],
        ["las ocho", "eight"],
        ["las nueve", "nine"],
        ["las diez", "ten"],
        ["las once", "eleven"],
    ];
    let spanish = crate::lang::spanish();
    // Al múltiplo de cinco más cercano: nadie dice «y diecisiete».
    let five = (h * 60 + m + 2) / 5 * 5;
    let (h, m) = (five / 60, five % 60);
    let past = m <= 30;
    let base = HOURS[usize::from((h + u16::from(!past)) % 12)][usize::from(!spanish)];
    let rest = match if past { m } else { 60 - m } {
        0 if spanish => return format!("{base} en punto"),
        0 => return format!("{base} o’clock"),
        5 => ["cinco", "five"],
        10 => ["diez", "ten"],
        15 => ["cuarto", "quarter"],
        20 => ["veinte", "twenty"],
        25 => ["veinticinco", "twenty-five"],
        _ => ["media", "half"],
    };
    if spanish {
        format!("{base} {} {}", if past { "y" } else { "menos" }, rest[0])
    } else {
        format!("{} {} {base}", rest[1], if past { "past" } else { "to" })
    }
}
/// Nombre del día y del mes, en el idioma de VEIL.
fn names(d: &SYSTEMTIME) -> (&'static str, &'static str) {
    let day = DAYS[usize::from(d.wDayOfWeek) % 7];
    let month = MONTHS[usize::from(d.wMonth).clamp(1, 12) - 1];
    (tr!(day), tr!(month))
}
pub fn day_name(d: &SYSTEMTIME) -> &'static str {
    names(d).0
}
pub fn month_name(d: &SYSTEMTIME) -> &'static str {
    names(d).1
}
/// «Martes 29 de diciembre», «Tuesday, December 29».
pub fn long_date(d: &SYSTEMTIME) -> String {
    let (day, month) = names(d);
    if crate::lang::spanish() {
        format!("{day} {} de {}", d.wDay, month.to_lowercase())
    } else {
        format!("{day}, {month} {}", d.wDay)
    }
}
/// «mar 29 dic», «Tue, Dec 29».
pub fn short_date(d: &SYSTEMTIME) -> String {
    let short = |s: &str| s.chars().take(3).collect::<String>();
    let (day, month) = names(d);
    let (day, month) = (short(day), short(month));
    if crate::lang::spanish() {
        format!("{day} {} {month}", d.wDay).to_lowercase()
    } else {
        format!("{day}, {month} {}", d.wDay)
    }
}
/// Tamaño de letra más grande con el que un texto entra en un ancho.
pub fn fit(b: &Canvas, text: &str, wide: i32, most: i32, bold: bool) -> i32 {
    let own = b.measure(&crate::draw::steady(text), most, bold).max(1);
    (most * wide / own).clamp(9, most)
}
impl Clock {
    /// Hora que se muestra: la de acá o la de la zona elegida.
    fn time(d: &Data) -> (u16, u16, Option<String>) {
        let zone = d.text("zone");
        match system::zone_time(zone) {
            Some((h, m)) => {
                let name = system::zones().into_iter().find(|z| z.0 == zone);
                (
                    h,
                    m,
                    Some(name.map_or_else(|| zone.into(), |z| short(&z.1))),
                )
            }
            None => (d.now.wHour, d.now.wMinute, None),
        }
    }
    fn hands(p: &Paper, area: [i32; 4], (h, m, s): (u16, u16, Option<u16>)) {
        let (b, t) = (p.b, p.t);
        let [x, y, side, _] = area.map(|v| v as f32);
        let (cx, cy, r) = (x + side / 2., y + side / 2., side / 2.);
        let at = |turn: f32, far: f32| {
            let a = turn * std::f32::consts::TAU;
            [cx + a.sin() * far, cy - a.cos() * far]
        };
        for i in 0..12 {
            let turn = i as f32 / 12.;
            let big = i % 3 == 0;
            let from = r * if big { 0.8 } else { 0.87 };
            let color = if big { t.fg } else { t.muted };
            b.trail(&[at(turn, from), at(turn, r * 0.95)], r / 32., color)
        }
        let minutes = f32::from(m) / 60.;
        let hours = (f32::from(h % 12) + minutes) / 12.;
        b.trail(&[at(hours, 0.), at(hours, r * 0.48)], r / 11., t.fg);
        b.trail(&[at(minutes, 0.), at(minutes, r * 0.72)], r / 16., t.fg);
        if let Some(s) = s {
            let turn = f32::from(s) / 60.;
            b.trail(
                &[at(turn, r * -0.14), at(turn, r * 0.78)],
                r / 40.,
                t.accent,
            )
        }
        let dot = (r / 7.).max(5.) as i32;
        b.rect(
            cx as i32 - dot / 2,
            cy as i32 - dot / 2,
            dot,
            dot,
            dot / 2,
            t.accent,
        )
    }
}
/// «Tokio · UTC+9» queda en «Tokio».
pub fn short(name: &str) -> String {
    name.split(" · ").next().unwrap_or(name).into()
}
impl Widget for Clock {
    fn every(&self, d: &Data) -> Option<Duration> {
        if self.0.falling() {
            return Some(Duration::from_millis(33));
        }
        let design = d.text("design");
        let plain = matches!(design, "words" | "stack" | "nixie" | "huge")
            || design == "flap" && d.cells == [1, 1];
        let seconds = d.on("seconds") && !plain && !d.calm;
        if seconds && design == "dial" && d.on("sweep") && d.moves() {
            // Ocho saltos por segundo: como el paso de un reloj mecánico.
            return Some(Duration::from_millis(125));
        }
        Some(Duration::from_secs(if seconds { 1 } else { 60 }))
    }
    fn settle(&mut self) -> bool {
        self.0.settle()
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        let (h, m, place) = Self::time(d);
        let seconds = (d.on("seconds") && !d.calm).then_some(d.now.wSecond);
        let (b, t, w, tall) = (p.b, p.t, p.w, p.h);
        let small = d.cells == [1, 1];
        let below = match place {
            Some(name) => name,
            None if !d.on("date") => String::new(),
            None if d.cells[0] < 4 => short_date(&d.now),
            None => long_date(&d.now),
        };
        let shown = if d.c.clock12 { (h + 11) % 12 + 1 } else { h };
        let half = if h >= 12 { "PM" } else { "AM" };
        match p.design(d) {
            design @ ("dial" | "flap" | "lcd" | "nixie") => {
                let zone = d.text("zone");
                let time = Time {
                    h,
                    m,
                    s: seconds,
                    half: d.c.clock12.then_some(half),
                    place: (!zone.is_empty()).then(|| below.clone()),
                    date: d.on("date"),
                };
                self.0.paint(p, d, design, &time)
            }
            "huge" => {
                let ink = Ink {
                    face: "Segoe UI Light",
                    color: t.fg,
                    size: if small { 47. } else { tall as f32 * 1.02 },
                    ..Default::default()
                };
                let (w, tall) = (w as f32, tall as f32);
                if small {
                    b.print(&format!("{shown:02}"), [4., 3., w - 8., 42.], &ink);
                    let low = Ink {
                        color: t.accent,
                        ..ink
                    };
                    b.print(&format!("{m:02}"), [4., 43., w - 8., 42.], &low)
                } else {
                    let text = format!("{shown}:{m:02}");
                    b.print(&text, [8., 0., w - 16., tall], &ink)
                }
            }
            "hands" => {
                let side = tall - 16;
                if small {
                    Self::hands(p, [8, 8, side, side], (h, m, seconds));
                    return Ok(());
                }
                Self::hands(p, [12, 8, side, side], (h, m, seconds));
                let area = [side + 24, 0, w - side - 34, tall];
                let text = crate::bar::hour(d.c, h, m, None);
                let size = fit(b, &text, area[2], tall / 3, true);
                let split = if below.is_empty() { 0 } else { size / 2 + 4 };
                b.figures(&text, [area[0], -split, area[2], tall], size, t.fg, true);
                let note = fit(b, &below, area[2], (size / 2).max(11), false);
                b.text(
                    &below,
                    [area[0], split, area[2], tall],
                    note,
                    t.muted,
                    false,
                    true,
                );
            }
            "stack" => {
                // Las horas arriba y los minutos abajo; a lo ancho, uno al lado del otro.
                let (hours, minutes) = (format!("{shown:02}"), format!("{m:02}"));
                let side = if small { w } else { w / 2 };
                let size = fit(b, "00", side - 16, tall * 45 / 100, true);
                if small {
                    b.figures(&hours, [0, 4, w, tall / 2], size, t.fg, true);
                    b.figures(
                        &minutes,
                        [0, tall / 2 - 4, w, tall / 2],
                        size,
                        t.accent,
                        true,
                    );
                } else {
                    let size = fit(b, "00", w / 2 - 20, tall * 72 / 100, true);
                    let room = if below.is_empty() { tall } else { tall - 18 };
                    b.figures(&hours, [6, 0, w / 2 - 6, room], size, t.fg, true);
                    b.figures(&minutes, [w / 2, 0, w / 2 - 6, room], size, t.accent, true);
                    let line = [8, tall - 26, w - 16, 20];
                    b.text(
                        &below,
                        line,
                        if tall > 100 { 15 } else { 12 },
                        t.muted,
                        false,
                        true,
                    )
                }
            }
            "words" => {
                let text = words(h, m);
                let mut parts = text.splitn(3, ' ');
                let first = format!(
                    "{} {}",
                    parts.next().unwrap_or(""),
                    parts.next().unwrap_or("")
                );
                let first = first[..1].to_uppercase() + &first[1..];
                let rest = parts.next().unwrap_or("").to_owned();
                let lines = if small || below.is_empty() { 2 } else { 3 };
                let top = tall / 2 - lines * tall / 8;
                let size = |s: &str, most| fit(b, s, w - 20, most, false);
                let row = tall / 4 + 2;
                b.text(
                    &first,
                    [8, top, w - 16, row],
                    size(&first, tall / 4),
                    t.fg,
                    true,
                    true,
                );
                let soft = size(&rest, tall / 5);
                b.text(
                    &rest,
                    [8, top + row, w - 16, row],
                    soft,
                    t.accent,
                    false,
                    true,
                );
                if lines == 3 {
                    let note = size(&below, (tall / 7).max(11));
                    let line = [8, top + 2 * row, w - 16, row];
                    b.text(&below, line, note, t.muted, false, true)
                }
            }
            _ => {
                let mut text = format!("{shown:02}:{m:02}");
                if let (Some(s), false) = (seconds, small) {
                    text += &format!(":{s:02}")
                }
                let most = if small { 30 } else { tall * 62 / 100 };
                let size = fit(b, &text, w - 18, most, true);
                let note = if tall > 100 { 17 } else { 12 };
                let lines = i32::from(!below.is_empty());
                let shift = lines * (note / 2 + 3);
                b.figures(&text, [4, -shift, w - 8, tall], size, t.fg, true);
                let mut low = below;
                if d.c.clock12 {
                    let gap = if low.is_empty() { "" } else { " · " };
                    low = format!("{half}{gap}{low}")
                }
                let y = tall / 2 - shift + size / 2 + 2;
                let own = fit(b, &low, w - 12, note, false);
                b.text(&low, [6, y, w - 12, note + 8], own, t.muted, false, true);
            }
        }
        Ok(())
    }
}
#[test]
fn hour_in_words() {
    for (h, m, text) in [
        (0, 0, "las doce en punto"),
        (13, 14, "la una y cuarto"),
        (10, 28, "las diez y media"),
        (10, 33, "las once menos veinticinco"),
        (12, 47, "la una menos cuarto"),
        (23, 58, "las doce en punto"),
        (7, 57, "las ocho menos cinco"),
    ] {
        assert_eq!(words(h, m), text, "{h}:{m}");
    }
}
