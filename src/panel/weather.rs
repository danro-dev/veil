//! La página del clima: un cielo que se parece al de afuera, las horas que vienen y la semana.
use super::{settings::section, settings::Kind, settings::Row, *};
use crate::{
    ambient,
    desk::craft::{self, Film},
    draw::Ink,
    theme::mix,
    weather::{self, Do, Moment, Report, Scene},
};
use std::time::Instant;

const WIDE: i32 = 380;
const HERO: Area = [12, 46, WIDE, 222];
const HOURS: Area = [12, 276, WIDE, 124];
const WEEK: Area = [12, 408, WIDE, 7 * 27 + 10];
const FOOT: i32 = 612;
/// Lo que la página necesita saber, copiado de lo que tiene `Ui`.
#[derive(Default)]
pub struct Sky {
    pub report: Option<Report>,
    pub error: Option<String>,
    pub read: i64,
    pub asking: bool,
    pub scene: Scene,
    /// Lo que había debajo del cielo y lo que va escrito encima, para moverlo sin rehacer la página.
    under: Film,
    words: Film,
    born: Option<Instant>,
}
impl Sky {
    fn time(&self) -> f32 {
        self.born.map_or(0., |t| t.elapsed().as_secs_f32())
    }
    /// Mueve el cielo que ya está pintado. Devuelve cada cuánto hay que volver, si algo se mueve.
    pub fn step(&mut self, b: &Canvas, t: &Theme) -> Option<u32> {
        let r = self.report.as_ref().filter(|_| !t.contrast)?;
        if self.under.w == 0 {
            return None;
        }
        let air = r.air(ambient::unix());
        let time = self.born.get_or_insert_with(Instant::now).elapsed();
        b.uncut(HERO, &self.under);
        self.sky(b, t, &air, time.as_secs_f32());
        b.lay(
            &self.words.data,
            self.words.size(),
            [HERO[0], HERO[1]].map(|v| v as f32),
            1.,
        );
        match air.sky {
            weather::Sky::Clear => None,
            weather::Sky::Few | weather::Sky::Cloudy | weather::Sky::Fog => Some(90),
            _ => Some(33),
        }
    }
    fn sky(&mut self, b: &Canvas, t: &Theme, air: &weather::draw::Air, time: f32) {
        let [x, y, w, h] = HERO;
        match self.scene.frame([w, h], b.zoom(), t.inner + 4, air, time) {
            Some(film) => b.lay(&film.data, film.size(), [x as f32, y as f32], 1.),
            None => {
                // El dibujo llega enseguida: mientras tanto, los colores de ese cielo.
                let [up, _, low] = air.colors().map(|c| {
                    let v = |i: usize| (c[i].clamp(0., 1.) * 255.) as u32;
                    0xff00_0000 | v(0) << 16 | v(1) << 8 | v(2)
                });
                b.gradient(HERO, t.inner + 4, up, low, 90.)
            }
        }
    }
}
/// Color de una temperatura, para comparar los días de un vistazo.
pub fn warmth(celsius: f32) -> u32 {
    let c = craft::ramp(
        &[
            (-10., craft::rgb(0x5b7cff)),
            (4., craft::rgb(0x3fb4f5)),
            (15., craft::rgb(0x45cf9a)),
            (23., craft::rgb(0xffc93c)),
            (31., craft::rgb(0xff8a3c)),
            (39., craft::rgb(0xf5483f)),
        ],
        celsius,
    );
    let v = |i: usize| (c[i] * 255.) as u32;
    0xff00_0000 | v(0) << 16 | v(1) << 8 | v(2)
}
const DAYS: [&str; 7] = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];

impl Panel {
    pub(super) fn weather_rows(&self, c: &Config) -> Vec<Row> {
        let w = &c.weather;
        let none = w.place.is_empty();
        let first = tr!("Elegí primero un lugar");
        let mut rows = vec![
            Row::title(tr!("Clima")),
            Row::new(tr!("Lugar"), "", Kind::Input(Field::Place)).words("ciudad buscar ubicación"),
        ];
        rows.extend(self.places.list.iter().enumerate().map(|(i, p)| {
            Row::button(
                &format!("{} · {}", p.name, p.region),
                tr!("Elegir"),
                Action::Weather(Do::Place(i)),
            )
        }));
        if !self.places.note.is_empty() {
            rows.push(Row::note(&self.places.note, 1))
        }
        rows.push(Row::toggle(Toggle::Weather, c).unless(none, first));
        let units = [("auto", tr!("Según la región")), ("c", "°C"), ("f", "°F")];
        rows.push(
            Row::new(
                tr!("Temperatura en"),
                "weather.units",
                Kind::Choice(
                    units
                        .map(|(id, name)| (name, Action::Set("weather.units", id), w.units == id))
                        .into(),
                ),
            )
            .words("grados celsius fahrenheit"),
        );
        rows.push(Row::toggle(Toggle::Rain, c).unless(none || !w.on, first));
        rows.push(Row::button(
            tr!("Pronóstico"),
            tr!("Abrir"),
            Action::Page(Page::Weather),
        ));
        rows.push(Row::button(
            tr!("Ponerlo en la barra o en el escritorio"),
            tr!("Ver widgets"),
            Action::Settings(section::DESK),
        ));
        rows.push(Row::note(
            tr!("Los datos son de Open-Meteo.com. Se le mandan las coordenadas de la ciudad elegida, sin decir quién las pide, cada media hora y solo si algo muestra el clima."),
            2,
        ));
        rows
    }
}
impl Painter<'_> {
    pub(super) fn weather(&mut self, c: &Config) {
        let w = self.p.size().0;
        let picking = self.typed(&Field::Place).is_some() || self.p.places.shown();
        if !c.weather.place.is_empty() && !picking {
            self.icon(
                [w - 88, 9, 36, 32],
                "\u{e707}",
                tr!("Elegir otro lugar"),
                Action::Write(Field::Place),
                false,
            )
        }
        if picking || !c.weather.ready() {
            return self.pick_place(c);
        }
        match self.p.sky.report.take() {
            Some(r) => {
                self.forecast(&r, c);
                self.p.sky.report = Some(r)
            }
            None => self.no_weather(),
        }
        self.credit()
    }
    fn no_weather(&mut self) {
        let (b, t) = (self.b, self.t);
        let [x, y, w, _] = HERO;
        weather::icon(
            b,
            [x + w / 2 - 48, y + 90, 96, 96],
            weather::Sky::Few,
            false,
            t,
        );
        let error = self.p.sky.error.clone();
        let text = error
            .as_deref()
            .unwrap_or(tr!("Preguntando cómo está el cielo…"));
        b.text(text, [x, y + 200, w, 24], 14, t.fg, false, true);
        if error.is_some() {
            b.text(
                tr!("VEIL vuelve a probar solo en un rato."),
                [x, y + 224, w, 22],
                13,
                t.muted,
                false,
                true,
            );
            self.button(
                [x + w / 2 - 70, y + 258, 140, 34],
                tr!("Probar ahora"),
                Action::Weather(Do::Again),
                true,
            )
        }
    }
    /// El buscador de lugares, dentro de la página.
    fn pick_place(&mut self, c: &Config) {
        let (b, t) = (self.b, self.t);
        let [x, _, w, _] = HERO;
        weather::icon(b, [x + w / 2 - 44, 58, 88, 88], weather::Sky::Few, false, t);
        b.text(
            tr!("¿De dónde querés el clima?"),
            [x, 154, w, 28],
            18,
            t.fg,
            true,
            true,
        );
        b.paragraph(
            tr!("VEIL no averigua dónde estás: escribí una ciudad y elegila de la lista."),
            [x + 20, 184, w - 40, 40],
            2,
            13,
            t.muted,
        );
        self.input([x, 232, w, 38], tr!("Lugar"), Field::Place, c, true);
        let mut y = 280;
        for i in 0..self.p.places.list.len() {
            let p = self.p.places.list[i].clone();
            let area = [x, y, w, 44];
            b.rect(x, y, w, 44, t.inner, self.surface);
            self.target(
                area,
                &format!("{}, {}", p.name, p.region),
                Action::Weather(Do::Place(i)),
            );
            b.text("\u{e707}", [x + 8, y, 30, 44], 16, t.accent, false, true);
            b.text(&p.name, [x + 44, y + 4, w - 56, 20], 14, t.fg, true, false);
            b.text(
                &p.region,
                [x + 44, y + 22, w - 56, 18],
                12,
                t.muted,
                false,
                false,
            );
            y += 48
        }
        let note = self.p.places.note.clone();
        if !note.is_empty() {
            b.paragraph(&note, [x + 4, y + 2, w - 8, 40], 2, 13, t.muted)
        }
        if !c.weather.place.is_empty() {
            self.button(
                [x, FOOT - 8, 110, 32],
                tr!("Cancelar"),
                Action::Weather(Do::Leave),
                false,
            )
        }
    }
    fn forecast(&mut self, r: &Report, c: &Config) {
        let (b, t) = (self.b, self.t);
        let now = ambient::unix();
        let units = &c.weather.units;
        let air = r.air(now);
        let [x, y, w, h] = HERO;
        if t.contrast {
            b.stroke(HERO, t.inner, t.border, t.fg);
            hero(b, [x, y], r, now, units, Some(t))
        } else {
            self.p.sky.under = b.cut(HERO);
            let time = self.p.sky.time();
            self.p.sky.sky(b, t, &air, time);
            let k = b.zoom();
            let own = Canvas::new((w as f32 * k).round() as i32, (h as f32 * k).round() as i32);
            own.clear();
            own.scale(k);
            hero(&own, [0, 0], r, now, units, None);
            let words = Film {
                w: own.w,
                h: own.h,
                data: own.kept(),
            };
            // Un halo oscuro: las nubes de día son casi tan claras como las letras.
            let far = |v: f32| ((v * k).round() as i32).max(1);
            let dark = craft::thin(craft::BLACK, 0.3);
            let mut all = words.haze(far(5.), dark);
            all.lay(&words.haze(far(1.6), dark), 0, 0, 1.);
            all.lay(&words, 0, 0, 1.);
            b.lay(&all.data, all.size(), [x as f32, y as f32], 1.);
            self.p.sky.words = all
        }
        for [x, y, w, h] in [HOURS, WEEK] {
            b.rect(x, y, w, h, t.inner + 2, self.surface);
            if t.contrast {
                b.stroke([x, y, w, h], t.inner + 2, 1., t.fg)
            }
        }
        self.hours(r, now, units);
        self.week(r, now, units)
    }
    /// Las próximas veinticuatro horas: temperatura en una curva y la lluvia al pie.
    fn hours(&self, r: &Report, now: i64, units: &str) {
        let (b, t) = (self.b, self.t);
        let list = r.ahead(now);
        let list = &list[..list.len().min(25)];
        let [x, y, w, h] = HOURS;
        if list.len() < 6 {
            let text = tr!("El pronóstico por hora quedó viejo");
            return b.text(text, HOURS, 13, t.muted, false, true);
        }
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for m in list {
            (low, high) = (low.min(m.temp), high.max(m.temp))
        }
        let span = (high - low).max(4.);
        let step = (w - 32) as f32 / (list.len() - 1) as f32;
        let at = |i: usize| {
            let up = (list[i].temp - low) / span;
            [x as f32 + 16. + i as f32 * step, y as f32 + 88. - up * 20.]
        };
        let points: Vec<_> = (0..list.len()).map(at).collect();
        let line = curve(&points);
        let foot = (y + h - 22) as f32;
        let mut fill = line.clone();
        fill.push([line[line.len() - 1][0], foot]);
        fill.push([line[0][0], foot]);
        let rain = if t.contrast { t.fg } else { water(t) };
        if !t.contrast {
            b.shape(&fill, alpha(t.accent, 0.13))
        }
        b.trail(&line, 2.4, t.accent);
        for (i, m) in list.iter().enumerate() {
            let tall = (f32::from(m.rain) / 100. * 14.).round() as i32;
            if m.rain >= 10 {
                let left = (x as f32 + 16. + i as f32 * step) as i32;
                b.rect(left - 3, y + h - 22 - tall, 6, tall, 2, alpha(rain, 0.55))
            }
        }
        for i in (0..list.len()).step_by(3) {
            let m = &list[i];
            let [px, py] = points[i];
            let left = (px as i32 - 22).clamp(x + 2, x + w - 46);
            let (hour, _) = r.clock(m.at);
            let hour = if i == 0 {
                tr!("Ahora").to_owned()
            } else {
                format!("{hour:02}")
            };
            b.text(&hour, [left, y + 6, 44, 16], 12, t.muted, false, true);
            weather::icon(b, [left + 11, y + 23, 22, 22], m.sky, m.night, t);
            b.rect(px as i32 - 3, py as i32 - 3, 6, 6, 3, t.accent);
            let text = weather::show(m.temp, units);
            b.text(&text, [left, py as i32 - 22, 44, 16], 12, t.fg, true, true);
            if m.rain >= 20 {
                let text = crate::lang::percent(m.rain);
                b.text(&text, [left, y + h - 20, 44, 16], 11, rain, false, true)
            }
        }
    }
    fn week(&self, r: &Report, now: i64, units: &str) {
        let (b, t) = (self.b, self.t);
        let list = r.week(now);
        let list = &list[..list.len().min(7)];
        let [x, y, w, _] = WEEK;
        if list.is_empty() {
            let text = tr!("El pronóstico de la semana quedó viejo");
            return b.text(text, WEEK, 13, t.muted, false, true);
        }
        let low = list.iter().fold(f32::MAX, |v, m| v.min(m.range.0));
        let high = list.iter().fold(f32::MIN, |v, m| v.max(m.range.1));
        let span = (high - low).max(1.);
        for (i, m) in list.iter().enumerate() {
            let top = y + 5 + i as i32 * 27;
            let name = if i == 0 {
                tr!("Hoy")
            } else {
                tr!(DAYS[r.weekday(m.at)])
            };
            b.text(name, [x + 12, top, 54, 27], 13, t.fg, i == 0, false);
            weather::icon(b, [x + 66, top + 2, 23, 23], m.sky, false, t);
            if m.rain >= 20 {
                let col = if t.contrast { t.fg } else { water(t) };
                let text = crate::lang::percent(m.rain);
                b.text(&text, [x + 92, top, 44, 27], 12, col, false, true)
            }
            let (cold, hot) = m.range;
            b.text(
                &weather::show(cold, units),
                [x + 138, top, 40, 27],
                13,
                t.muted,
                false,
                true,
            );
            b.text(
                &weather::show(hot, units),
                [x + w - 48, top, 40, 27],
                13,
                t.fg,
                true,
                true,
            );
            let (left, room) = (x + 182, w - 182 - 52);
            let bar = [left, top + 11, room, 6];
            b.rect(bar[0], bar[1], bar[2], bar[3], 3, self.t.soft(0.12));
            let from = ((cold - low) / span * room as f32) as i32;
            let to = ((hot - low) / span * room as f32) as i32;
            let area = [left + from, top + 11, (to - from).max(8), 6];
            if t.contrast {
                b.rect(area[0], area[1], area[2], area[3], 3, t.accent)
            } else {
                b.gradient(area, 3, warmth(cold), warmth(hot), 0.)
            }
            if i == 0 {
                // Dónde está la temperatura de ahora dentro de la del día.
                let part = ((r.current(now).temp - low) / span).clamp(0., 1.);
                let at = left + (part * room as f32) as i32;
                b.rect(at - 5, top + 9, 10, 10, 5, t.bg | 0xff00_0000);
                b.rect(at - 3, top + 11, 6, 6, 3, t.fg)
            }
        }
    }
    /// De quién son los datos y de cuándo.
    fn credit(&mut self) {
        let (b, t) = (self.b, self.t);
        let [x, _, w, _] = HERO;
        let area = [x, FOOT, 204, 22];
        self.target(area, weather::CREDIT, Action::Launch(weather::SITE.into()));
        self.says(Role::Button, State::Plain, weather::CREDIT, "");
        b.text(
            weather::CREDIT,
            [x + 6, FOOT, 196, 22],
            12,
            t.muted,
            false,
            false,
        );
        let sky = &self.p.sky;
        if sky.report.is_none() {
            return;
        }
        let (h, m) = local(sky.read);
        let (text, col) = match &sky.error {
            _ if sky.asking => (tr!("Actualizando…").to_owned(), t.muted),
            // Un dato de hace un rato no preocupa; uno de ayer sí.
            Some(_) => (
                say!(
                    "Sin conexión · de las {h}:{m:02}",
                    "Offline · from {h}:{m:02}"
                ),
                t.alert,
            ),
            None => (say!("De las {h}:{m:02}", "From {h}:{m:02}"), t.muted),
        };
        b.text(
            &text,
            [x + 206, FOOT, w - 206 - 34, 22],
            12,
            col,
            false,
            false,
        );
        self.icon(
            [x + w - 32, FOOT - 5, 32, 32],
            "\u{e72c}",
            tr!("Actualizar"),
            Action::Weather(Do::Again),
            false,
        )
    }
}
/// Hora del reloj de este equipo.
fn local(unix: i64) -> (u16, u16) {
    let d = weather::local(unix);
    (d.wHour, d.wMinute)
}
/// Azul de la lluvia que se lee sobre el fondo del panel.
fn water(t: &Theme) -> u32 {
    let base = 0xff4a_a3f0;
    let mut c = base;
    for i in 0..12 {
        if crate::theme::ratio(c, t.panel | 0xff00_0000) >= 4.6 {
            break;
        }
        c = mix(base, t.fg, i as f32 / 11.)
    }
    c
}
/// Una curva suave por estos puntos.
pub fn curve(p: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = vec![];
    for i in 0..p.len().saturating_sub(1) {
        let at = |k: isize| p[(i as isize + k).clamp(0, p.len() as isize - 1) as usize];
        let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
        for s in 0..6 {
            let t = s as f32 / 6.;
            out.push(std::array::from_fn(|i| {
                0.5 * (2. * b[i]
                    + (c[i] - a[i]) * t
                    + (2. * a[i] - 5. * b[i] + 4. * c[i] - d[i]) * t * t
                    + (3. * b[i] - a[i] - 3. * c[i] + d[i]) * t * t * t)
            }))
        }
    }
    out.extend(p.last());
    out
}
/// Lo que va escrito sobre el cielo. Con contraste alto usa los colores del tema.
fn hero(b: &Canvas, [x, y]: [i32; 2], r: &Report, now: i64, units: &str, plain: Option<&Theme>) {
    let m: &Moment = r.current(now);
    let (fg, soft) = plain.map_or((0xffff_ffff, 0xffee_f3fb), |t| (t.fg, t.fg));
    let at = |v: i32| v as f32;
    b.text(
        &r.place,
        [x + 18, y + 12, WIDE - 120, 24],
        17,
        fg,
        true,
        false,
    );
    let big = weather::show(m.temp, units);
    let ink = Ink {
        face: "Segoe UI Light",
        size: 84.,
        color: fg,
        side: 0.,
        ..Default::default()
    };
    b.print(&big, [at(x + 14), at(y + 40), 190., 74.], &ink);
    b.text(
        m.sky.name(),
        [x + 18, y + 120, 190, 20],
        15,
        fg,
        true,
        false,
    );
    let (low, high) = (
        weather::show(m.range.0, units),
        weather::show(m.range.1, units),
    );
    let today = r.week(now).first().map(|d| {
        let (a, b) = (
            weather::show(d.range.0, units),
            weather::show(d.range.1, units),
        );
        say!("Mín. {a}  ·  Máx. {b}", "Low {a}  ·  High {b}")
    });
    let today = today.unwrap_or_else(|| format!("{low}  ·  {high}"));
    b.text(&today, [x + 18, y + 139, 200, 18], 13, soft, false, false);
    let rain = crate::lang::percent(m.rain);
    let wet = crate::lang::percent(m.humidity);
    let four = [
        (tr!("Sensación"), weather::show(m.feels, units)),
        (tr!("Viento"), weather::wind(m.wind, units)),
        (tr!("Humedad"), wet),
        (tr!("Lluvia"), rain),
    ];
    let step = (WIDE - 24) / 4;
    for (i, (name, value)) in four.iter().enumerate() {
        let left = x + 12 + i as i32 * step;
        b.text(value, [left, y + 174, step, 20], 15, fg, true, true);
        b.text(name, [left, y + 193, step, 16], 12, soft, false, true)
    }
}
