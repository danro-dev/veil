//! El clima de un lugar elegido a mano, con los datos de Open-Meteo. Apagado hasta que se elige uno.
//! Se pregunta cada media hora y solo si algo lo muestra. Al servicio le llegan las coordenadas de la
//! ciudad, con dos decimales, y nada más; al buscar, el nombre que se escribió.
use crate::{events, island::News, net, panel::Action, panel::Page, Ui};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    cell::RefCell,
    sync::mpsc::{channel, Receiver, TryRecvError},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

pub mod draw;
pub mod moon;
mod scene;
mod view;
/// `paint` es para otras partes: la isla y el reposo.
#[allow(unused_imports)]
pub use view::{icon, paint, Scene};

const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";
const SEARCH: &str = "https://geocoding-api.open-meteo.com/v1/search";
/// Las condiciones de uso piden este crédito con su enlace donde se vean los datos.
pub const CREDIT: &str = "Weather data by Open-Meteo.com";
pub const SITE: &str = "https://open-meteo.com/";
const EVERY: Duration = Duration::from_secs(30 * 60);
/// Mueve el cielo de la página, y espera a que la mano descanse para buscar un lugar.
pub const TICK: usize = 41;
pub const TYPED: usize = 42;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Weather {
    pub on: bool,
    pub place: String,
    pub latitude: f64,
    pub longitude: f64,
    /// auto, c o f.
    pub units: String,
    /// Avisar un rato antes de que llueva.
    pub rain: bool,
}
impl Default for Weather {
    fn default() -> Self {
        Self {
            on: false,
            place: String::new(),
            latitude: 0.,
            longitude: 0.,
            units: "auto".into(),
            rain: false,
        }
    }
}
impl Weather {
    pub fn valid(&self) -> bool {
        (-90. ..=90.).contains(&self.latitude)
            && (-180. ..=180.).contains(&self.longitude)
            && self.place.chars().count() <= 80
            && matches!(self.units.as_str(), "auto" | "c" | "f")
    }
    /// Hay de qué hablar: está prendido y se eligió un lugar.
    pub fn ready(&self) -> bool {
        self.on && !self.place.is_empty()
    }
    fn spot(&self) -> (i32, i32) {
        [self.latitude, self.longitude]
            .map(|v| (v * 100.).round() as i32)
            .into()
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sky {
    #[default]
    Clear,
    Few,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Storm,
}
impl Sky {
    /// De los códigos de la Organización Meteorológica Mundial.
    fn from(code: i64) -> Self {
        match code {
            0 | 1 => Self::Clear,
            2 => Self::Few,
            45 | 48 => Self::Fog,
            51..=57 => Self::Drizzle,
            61..=67 | 80..=82 => Self::Rain,
            71..=77 | 85 | 86 => Self::Snow,
            95..=99 => Self::Storm,
            _ => Self::Cloudy,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => tr!("Despejado"),
            Self::Few => tr!("Algo nublado"),
            Self::Cloudy => tr!("Nublado"),
            Self::Fog => tr!("Niebla"),
            Self::Drizzle => tr!("Llovizna"),
            Self::Rain => tr!("Lluvia"),
            Self::Snow => tr!("Nieve"),
            Self::Storm => tr!("Tormenta"),
        }
    }
    pub fn wet(self) -> bool {
        matches!(self, Self::Drizzle | Self::Rain | Self::Storm)
    }
}
/// Un momento o un día. Las temperaturas están en Celsius y el viento en km/h.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moment {
    /// Segundos desde 1970 en UTC.
    pub at: i64,
    pub sky: Sky,
    pub night: bool,
    pub temp: f32,
    /// Mínima y máxima, en un día.
    pub range: (f32, f32),
    pub feels: f32,
    pub wind: f32,
    pub humidity: u8,
    /// Probabilidad de lluvia, de 0 a 100.
    pub rain: u8,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub place: String,
    pub now: Moment,
    pub hours: Vec<Moment>,
    pub days: Vec<Moment>,
    pub sunrise: i64,
    pub sunset: i64,
    /// Lo que el reloj del lugar le lleva a UTC, en segundos.
    pub offset: i64,
    pub latitude: f64,
}
impl Report {
    /// Cómo está ahora. Si el dato quedó viejo, vale más el pronóstico de esta hora.
    pub fn current(&self, now: i64) -> &Moment {
        if (now - self.now.at).abs() < 5400 {
            return &self.now;
        }
        let near = self.hours.iter().rev().find(|h| h.at <= now);
        near.unwrap_or(&self.now)
    }
    /// Las horas que vienen, desde la de ahora.
    pub fn ahead(&self, now: i64) -> &[Moment] {
        let from = self.hours.iter().position(|h| h.at + 3600 > now);
        &self.hours[from.unwrap_or(self.hours.len())..]
    }
    /// Los días desde hoy.
    pub fn week(&self, now: i64) -> &[Moment] {
        let today = (now + self.offset).div_euclid(86_400);
        let from = self
            .days
            .iter()
            .position(|d| (d.at + self.offset).div_euclid(86_400) >= today);
        &self.days[from.unwrap_or(self.days.len())..]
    }
    /// Hora del reloj del lugar: hora y minuto.
    pub fn clock(&self, at: i64) -> (u32, u32) {
        let t = (at + self.offset).rem_euclid(86_400) as u32;
        (t / 3600, t / 60 % 60)
    }
    /// Día de la semana en el lugar, con 0 en domingo.
    pub fn weekday(&self, at: i64) -> usize {
        ((at + self.offset).div_euclid(86_400) + 4).rem_euclid(7) as usize
    }
    /// Lo que se ve al levantar la cabeza.
    pub fn air(&self, now: i64) -> draw::Air {
        let day = 86_400;
        // Con datos de ayer, el sol sale más o menos a la misma hora.
        let late = (now - self.sunrise).div_euclid(day) * day;
        let (rise, set) = (self.sunrise + late, self.sunset + late);
        let span = (set - rise).clamp(1, day - 1) as f32;
        let t = if now < set {
            (now - rise) as f32 / span
        } else {
            1. + (now - set) as f32 / (day as f32 - span)
        };
        let m = self.current(now);
        // Cerca de los polos no hay salida ni puesta: manda si es de noche o no.
        let t = if self.sunset <= self.sunrise {
            if m.night {
                1.5
            } else {
                0.5
            }
        } else {
            t
        };
        draw::Air {
            sky: m.sky,
            day: t,
            phase: moon::phase(now),
            south: self.latitude < 0.,
        }
    }
    /// La primera hora con lluvia segura entre las que vienen, si ahora no llueve.
    fn rain_soon(&self, now: i64) -> Option<&Moment> {
        if self.current(now).sky.wet() {
            return None;
        }
        let next = |h: &&Moment| (now + 600..now + 3 * 3600).contains(&h.at);
        let mut list = self.hours.iter().filter(next);
        list.find(|h| h.rain >= 60 && h.sky.wet())
    }
    /// Uno inventado, para las vistas previas y las pruebas.
    pub fn sample(now: i64) -> Self {
        let hour = now.div_euclid(3600) * 3600;
        let offset = -3 * 3600;
        let start = (now + offset).div_euclid(86_400) * 86_400 - offset;
        let skies = [
            Sky::Few,
            Sky::Few,
            Sky::Cloudy,
            Sky::Rain,
            Sky::Rain,
            Sky::Cloudy,
            Sky::Clear,
        ];
        let hours: Vec<_> = (0..48i64)
            .map(|i| {
                let at = hour + i * 3600;
                let clock = (at - start).rem_euclid(86_400) as f32 / 3600.;
                let temp = 21. + 5.5 * ((clock - 9.) / 24. * std::f32::consts::TAU).sin();
                let sky = skies[(i / 3) as usize % skies.len()];
                Moment {
                    at,
                    sky,
                    night: !(6.0..20.0).contains(&clock),
                    temp,
                    feels: temp + 1.4,
                    wind: 14.,
                    humidity: 62,
                    rain: if sky.wet() {
                        70
                    } else {
                        10 + (i % 4) as u8 * 5
                    },
                    ..Default::default()
                }
            })
            .collect();
        let days = (0..8i64)
            .map(|i| Moment {
                at: start + i * 86_400,
                sky: [
                    Sky::Few,
                    Sky::Rain,
                    Sky::Storm,
                    Sky::Cloudy,
                    Sky::Clear,
                    Sky::Clear,
                    Sky::Snow,
                    Sky::Fog,
                ][i as usize],
                range: (14. + (i * 5 % 4) as f32, 24. + (i * 7 % 6) as f32),
                rain: [20, 80, 90, 30, 0, 5, 40, 10][i as usize],
                ..Default::default()
            })
            .collect();
        Self {
            place: "Bariloche".into(),
            now: Moment {
                at: now,
                ..hours[0].clone()
            },
            hours,
            days,
            sunrise: start + 6 * 3600,
            sunset: start + 20 * 3600,
            offset,
            latitude: -41.13,
        }
    }
}

/// Un lugar encontrado por su nombre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub name: String,
    /// Provincia y país.
    pub region: String,
    pub latitude: f64,
    pub longitude: f64,
}
/// Lo que se busca y lo que se encontró.
#[derive(Default)]
pub struct Finder {
    pub list: Vec<Found>,
    /// Qué decir si no hay lista.
    pub note: String,
    wait: Option<Receiver<Result<Vec<Found>, String>>>,
    /// Lo escrito que todavía no se buscó, y lo último que se buscó.
    typed: Option<String>,
    asked: String,
}
impl Finder {
    /// Hay algo que mostrar de una búsqueda.
    pub fn shown(&self) -> bool {
        !self.list.is_empty() || !self.note.is_empty()
    }
    pub fn clear(&mut self) {
        *self = Self::default()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Uno de los lugares encontrados.
    Place(usize),
    /// Volver a preguntar ya.
    Again,
    /// Dejar el lugar que estaba.
    Leave,
}
#[derive(Default)]
pub struct State {
    pub report: Option<Report>,
    /// Por qué no hay datos nuevos.
    pub error: Option<String>,
    /// Cuándo se leyó el último dato bueno, en segundos UTC.
    pub read: i64,
    wait: Option<Receiver<Result<Report, String>>>,
    /// De qué lugar es lo que hay o lo que se pidió.
    spot: Option<(i32, i32)>,
    next: Option<Instant>,
    fails: u32,
    /// Hora de lluvia de la que ya se avisó.
    warned: i64,
    /// Lo último que se dibujó, para repintar cuando cambia la hora.
    drawn: i64,
}

/// Lo que esperar tras fallar: un minuto, dos, cuatro… hasta una hora.
fn pause(fails: u32) -> Duration {
    Duration::from_secs(60 * (1 << fails.saturating_sub(1).min(6)).min(60))
}
fn number(v: &Value, key: &str) -> Option<f32> {
    let n = v.get(key)?.as_f64()?;
    n.is_finite().then_some(n as f32)
}
/// Una columna de la respuesta. Los huecos llegan como `null`.
fn column<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], |v| v)
}
fn at(list: &[Value], i: usize) -> Option<f32> {
    let n = list.get(i)?.as_f64()?;
    n.is_finite().then_some(n as f32)
}
fn percent(v: Option<f32>) -> u8 {
    v.unwrap_or(0.).clamp(0., 100.) as u8
}
/// Una temperatura posible en la Tierra.
fn degrees(v: f32) -> Option<f32> {
    (-100. ..=70.).contains(&v).then_some(v)
}
/// La respuesta de Open-Meteo. Devuelve `None` si falta lo que hay ahora.
fn read(v: &Value) -> Option<Report> {
    let c = v.get("current")?;
    let temp = degrees(number(c, "temperature_2m")?)?;
    let now = Moment {
        at: c.get("time")?.as_i64()?,
        sky: Sky::from(c.get("weather_code")?.as_i64()?),
        night: number(c, "is_day") == Some(0.),
        temp,
        feels: number(c, "apparent_temperature")
            .and_then(degrees)
            .unwrap_or(temp),
        wind: number(c, "wind_speed_10m").unwrap_or(0.).clamp(0., 500.),
        humidity: percent(number(c, "relative_humidity_2m")),
        ..Default::default()
    };
    let none = Value::Null;
    let h = v.get("hourly").unwrap_or(&none);
    let [time, temps, feels, wet, code, day, wind, rain] = [
        "time",
        "temperature_2m",
        "apparent_temperature",
        "relative_humidity_2m",
        "weather_code",
        "is_day",
        "wind_speed_10m",
        "precipitation_probability",
    ]
    .map(|key| column(h, key));
    let hours: Vec<_> = (0..time.len().min(96))
        .filter_map(|i| {
            let temp = degrees(at(temps, i)?)?;
            Some(Moment {
                at: time[i].as_i64()?,
                sky: Sky::from(code.get(i)?.as_i64()?),
                night: at(day, i) == Some(0.),
                temp,
                feels: at(feels, i).and_then(degrees).unwrap_or(temp),
                wind: at(wind, i).unwrap_or(0.).clamp(0., 500.),
                humidity: percent(at(wet, i)),
                rain: percent(at(rain, i)),
                ..Default::default()
            })
        })
        .collect();
    let d = v.get("daily").unwrap_or(&none);
    let [time, code, high, low, rain, rise, set] = [
        "time",
        "weather_code",
        "temperature_2m_max",
        "temperature_2m_min",
        "precipitation_probability_max",
        "sunrise",
        "sunset",
    ]
    .map(|key| column(d, key));
    let days: Vec<_> = (0..time.len().min(16))
        .filter_map(|i| {
            let range = (degrees(at(low, i)?)?, degrees(at(high, i)?)?);
            Some(Moment {
                at: time[i].as_i64()?,
                sky: Sky::from(code.get(i)?.as_i64()?),
                temp: range.1,
                range: (range.0.min(range.1), range.1),
                rain: percent(at(rain, i)),
                ..Default::default()
            })
        })
        .collect();
    let first = |list: &[Value]| list.first().and_then(Value::as_i64).unwrap_or(0);
    let offset = v.get("utc_offset_seconds").and_then(Value::as_i64);
    let mut now = now;
    // La probabilidad no viene en lo de ahora: vale la de esta hora.
    now.rain = hours
        .iter()
        .rev()
        .find(|h| h.at <= now.at)
        .or(hours.first())
        .map_or(0, |h| h.rain);
    if let Some(today) = days.first() {
        now.range = (today.range.0.min(temp), today.range.1.max(temp))
    }
    Some(Report {
        place: String::new(),
        now,
        hours,
        days,
        sunrise: first(rise),
        sunset: first(set),
        offset: offset.unwrap_or(0).clamp(-50_400, 50_400),
        latitude: 0.,
    })
}
fn forecast(base: &str, place: &str, latitude: f64, longitude: f64) -> Result<Report, String> {
    let url = format!(
        "{base}?latitude={latitude:.2}&longitude={longitude:.2}\
         &current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,weather_code,wind_speed_10m\
         &hourly=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m,precipitation_probability\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,precipitation_probability_max\
         &timezone=auto&timeformat=unixtime&forecast_days=8&forecast_hours=48"
    );
    let r = net::Request::get(&url)
        .wait(20)
        .limit(256 << 10)
        .send()
        .map_err(|e| e.text())?;
    if !r.ok() {
        return Err(refused(r.status));
    }
    let mut report = r
        .json()
        .and_then(|v| read(&v))
        .ok_or_else(|| tr!("El servicio del clima contestó algo que no se entiende"))?;
    report.place = place.into();
    report.latitude = latitude;
    Ok(report)
}
fn refused(status: u16) -> String {
    if status == 429 {
        return tr!("El servicio del clima pide esperar un rato").into();
    }
    say!(
        "El servicio del clima no contestó bien ({status})",
        "The weather service didn't answer well ({status})"
    )
}
fn places(base: &str, name: &str) -> Result<Vec<Found>, String> {
    let language = if crate::lang::spanish() { "es" } else { "en" };
    let url = format!(
        "{base}?name={}&count=6&language={language}&format=json",
        net::encode(name)
    );
    let r = net::Request::get(&url)
        .wait(15)
        .limit(128 << 10)
        .send()
        .map_err(|e| e.text())?;
    if !r.ok() {
        return Err(refused(r.status));
    }
    let v = r
        .json()
        .ok_or_else(|| tr!("El servicio del clima contestó algo que no se entiende"))?;
    let text = |p: &Value, key: &str| {
        let s = p.get(key).and_then(Value::as_str).unwrap_or_default();
        let clean: String = s.chars().filter(|c| !c.is_control()).take(48).collect();
        clean.trim().to_owned()
    };
    let list = column(&v, "results").iter().take(6).filter_map(|p| {
        let (latitude, longitude) = (p.get("latitude")?.as_f64()?, p.get("longitude")?.as_f64()?);
        let name = text(p, "name");
        let fine = (-90. ..=90.).contains(&latitude) && (-180. ..=180.).contains(&longitude);
        if name.is_empty() || !fine {
            return None;
        }
        let mut region = vec![text(p, "admin1"), text(p, "country")];
        region.retain(|r| !r.is_empty());
        region.dedup();
        Some(Found {
            name,
            region: region.join(", "),
            // Dos decimales son como un kilómetro: alcanza para el clima y no dice la cuadra.
            latitude: (latitude * 100.).round() / 100.,
            longitude: (longitude * 100.).round() / 100.,
        })
    });
    Ok(list.collect())
}

/// Si la región de Windows usa Fahrenheit.
fn warm_region() -> bool {
    use std::sync::OnceLock;
    static F: OnceLock<bool> = OnceLock::new();
    *F.get_or_init(|| {
        let mut name = [0u16; 16];
        let n = unsafe {
            windows_sys::Win32::Globalization::GetUserDefaultGeoName(
                name.as_mut_ptr(),
                name.len() as i32,
            )
        };
        let name = String::from_utf16_lossy(&name[..(n - 1).clamp(0, 15) as usize]);
        ["US", "BS", "BZ", "KY", "PW", "LR", "FM", "MH"].contains(&name.as_str())
    })
}
pub fn fahrenheit(units: &str) -> bool {
    match units {
        "c" => false,
        "f" => true,
        _ => warm_region(),
    }
}
/// «21°», en la unidad elegida.
pub fn show(celsius: f32, units: &str) -> String {
    let v = if fahrenheit(units) {
        celsius * 1.8 + 32.
    } else {
        celsius
    };
    // Sin esto, menos medio grado se lee «-0°».
    let v = v.round() as i32;
    format!("{v}°").replace('-', "\u{2212}")
}
pub fn wind(kmh: f32, units: &str) -> String {
    if fahrenheit(units) {
        format!("{:.0} mph", kmh * 0.621_371)
    } else {
        format!("{kmh:.0} km/h")
    }
}

/// Un momento en la hora de este equipo.
pub fn local(unix: i64) -> SYSTEMTIME {
    let ticks = (unix.max(0) as u64 + 11_644_473_600) * 10_000_000;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut utc, mut out) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&file, &mut utc);
        if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut out) == 0 {
            return utc;
        }
    }
    out
}

thread_local! {
    /// Lo que muestra la barra: cielo, si es de noche y la temperatura escrita.
    static GLANCE: RefCell<Option<Glance>> = const { RefCell::new(None) };
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glance {
    pub sky: Sky,
    pub night: bool,
    pub text: String,
    /// Para el lector de pantalla y la etiqueta.
    pub label: String,
}
/// El clima en una línea, para la barra. Vacío si no hay datos.
pub fn glance() -> Option<Glance> {
    GLANCE.with_borrow(Clone::clone)
}
pub fn set_glance(g: Option<Glance>) -> bool {
    GLANCE.with_borrow_mut(|old| {
        let new = *old != g;
        *old = g;
        new
    })
}
impl Glance {
    pub fn of(r: &Report, now: i64, units: &str) -> Self {
        let m = r.current(now);
        let text = show(m.temp, units);
        Self {
            sky: m.sky,
            night: m.night,
            label: format!("{}: {text}, {}", r.place, m.sky.name()),
            text,
        }
    }
}

impl Ui {
    /// Algo a la vista usa el clima.
    fn weather_wanted(&self) -> bool {
        let page = self.panel.page == Page::Weather && self.opened();
        let island = &self.c.island;
        page || self.c.weather.rain
            || island.on && island.board.iter().any(|b| b == "weather")
            || self.c.desk.iter().any(|s| s.kind == "weather")
            || crate::modules::uses(&self.c, crate::modules::Module::Weather)
    }
    fn ask_weather(&mut self) {
        let (send, wait) = channel();
        let (dock, w) = (self.dock as isize, self.c.weather.clone());
        std::thread::spawn(move || {
            let _ = send.send(forecast(FORECAST, &w.place, w.latitude, w.longitude));
            events::ready(dock as _)
        });
        self.weather.wait = Some(wait);
        self.weather.next = None
    }
    fn weather_changed(&mut self) {
        let now = crate::ambient::unix();
        let g = self.weather.report.as_ref();
        let g = g.map(|r| Glance::of(r, now, &self.c.weather.units));
        self.weather.drawn = now.div_euclid(600);
        if set_glance(g) {
            self.topbar()
        }
        self.fill_sky();
        // Lo viejo se sigue mostrando, pero el widget dice de cuándo es.
        let old = self.weather.error.is_some() || now - self.weather.read > 3 * 3600;
        self.desk.out.stale = old.then_some(self.weather.read);
        self.desk.out.weather.clone_from(&self.weather.report);
        self.desk_paint_kind("weather")
    }
    /// Recoge lo que contestó el servicio. Devuelve si hay que volver a pintar el panel.
    pub fn weather_ready(&mut self) -> bool {
        let mut new = self.places_ready();
        new |= self.panel.sky.scene.settle();
        let Some(wait) = &self.weather.wait else {
            return new;
        };
        let result = match wait.try_recv() {
            Err(TryRecvError::Empty) => return new,
            Err(TryRecvError::Disconnected) => Err(net::Error::Offline.text()),
            Ok(r) => r,
        };
        self.weather.wait = None;
        match result {
            Ok(r) => {
                self.weather.read = crate::ambient::unix();
                self.weather.error = None;
                self.weather.fails = 0;
                self.weather.next = Some(Instant::now() + EVERY);
                self.weather.report = Some(r);
                self.warn_of_rain()
            }
            // Lo último que se supo sigue a la vista, con su hora.
            Err(e) => {
                self.weather.fails += 1;
                self.weather.error = Some(e);
                self.weather.next = Some(Instant::now() + pause(self.weather.fails))
            }
        }
        self.weather_changed();
        new |= self.panel.page == Page::Weather;
        new
    }
    fn warn_of_rain(&mut self) {
        if !self.c.weather.rain {
            return;
        }
        let now = crate::ambient::unix();
        let Some(r) = &self.weather.report else {
            return;
        };
        let Some(m) = r.rain_soon(now) else { return };
        // Una por chaparrón: la hora se corre un poco de un pronóstico al otro.
        if m.at < self.weather.warned + 6 * 3600 {
            return;
        }
        let (h, _) = r.clock(m.at);
        let news = News {
            key: "weather.rain".into(),
            from: tr!("Clima").into(),
            glyph: "\u{e753}",
            title: match m.sky {
                Sky::Storm => say!("Tormenta a las {h}:00", "Storm at {h}:00"),
                _ => say!("Lluvia a las {h}:00", "Rain at {h}:00"),
            },
            text: say!(
                "{} % de probabilidad en {}",
                "{}% chance in {}",
                m.rain,
                r.place
            ),
            color: Some(0x3a8ee6),
            stays: false,
            acts: vec![(tr!("Ver el clima").into(), Action::Page(Page::Weather))],
        };
        self.weather.warned = m.at;
        self.news(news)
    }
    /// Cada dos segundos: pregunta si hace falta. No sale a internet si está apagado o nadie lo muestra.
    pub fn weather_tick(&mut self) {
        if !self.c.weather.ready() {
            if self.weather.spot.take().is_some() {
                self.weather = State::default();
                self.weather_changed()
            }
            return;
        }
        let spot = self.c.weather.spot();
        if self.weather.spot != Some(spot) {
            // Otro lugar: lo del anterior no sirve.
            self.weather = State {
                spot: Some(spot),
                ..Default::default()
            };
            self.weather_changed()
        }
        let now = crate::ambient::unix();
        if self.weather.report.is_some() && self.weather.drawn != now.div_euclid(600) {
            self.weather_changed()
        }
        let due = self.weather.next.is_none_or(|t| Instant::now() >= t);
        if self.weather.wait.is_none() && due && self.weather_wanted() {
            self.ask_weather()
        }
    }
    /// Lo que se escribe en el buscador de lugares. Se busca cuando la mano descansa.
    pub fn find_place(&mut self, text: &str, now: bool) {
        let text = text.trim();
        let f = &mut self.panel.places;
        unsafe {
            KillTimer(self.dock, TYPED);
        }
        if text.chars().count() < 2 || text == self.c.weather.place {
            f.clear();
            return;
        }
        if text == f.asked && (f.wait.is_some() || !f.list.is_empty()) {
            f.typed = None;
            return;
        }
        if !now {
            f.typed = Some(text.into());
            unsafe {
                SetTimer(self.dock, TYPED, 600, None);
            }
            return;
        }
        let (send, wait) = channel();
        let (dock, name) = (self.dock as isize, text.to_owned());
        std::thread::spawn(move || {
            let _ = send.send(places(SEARCH, &name));
            events::ready(dock as _)
        });
        (f.typed, f.asked, f.wait) = (None, text.into(), Some(wait));
        f.list.clear();
        f.note = tr!("Buscando…").into()
    }
    /// La mano descansó: se busca lo escrito.
    pub fn place_typed(&mut self) {
        unsafe {
            KillTimer(self.dock, TYPED);
        }
        if let Some(text) = self.panel.places.typed.take() {
            self.find_place(&text, true);
            if self.opened() {
                self.panel()
            }
        }
    }
    /// Lo que la página muestra, y el temporizador que mueve su cielo.
    pub fn fill_sky(&mut self) {
        let (own, sky) = (&self.weather, &mut self.panel.sky);
        sky.report.clone_from(&own.report);
        sky.error.clone_from(&own.error);
        (sky.read, sky.asking) = (own.read, own.wait.is_some());
        if self.opened() && self.panel.page == Page::Weather && crate::motion::allowed(&self.c) {
            unsafe {
                SetTimer(self.dock, TICK, 33, None);
            }
        }
    }
    /// Al abrir la página: sin lugar elegido, ya se puede escribir.
    pub fn weather_page(&mut self) {
        self.panel.places.clear();
        if self.c.weather.place.is_empty() {
            self.panel.editing = Some((crate::panel::Field::Place, String::new()))
        }
        self.panel.sky.scene.dock = self.dock as isize;
        self.weather_tick();
        self.fill_sky()
    }
    /// Un cuadro del cielo de la página. Se detiene solo si no hay nada que mover.
    pub fn sky_tick(&mut self) {
        let seen = self.opened() && self.panel.page == Page::Weather;
        let next = (seen && crate::motion::allowed(&self.c))
            .then(|| self.panel.sky.step(&self.card, &self.t))
            .flatten();
        unsafe {
            match next {
                Some(ms) => SetTimer(self.dock, TICK, ms, None),
                None => KillTimer(self.dock, TICK) as usize,
            };
        }
        if next.is_some() {
            self.present_panel()
        }
    }
    fn places_ready(&mut self) -> bool {
        let f = &mut self.panel.places;
        let Some(wait) = &f.wait else { return false };
        let result = match wait.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(net::Error::Offline.text()),
            Ok(r) => r,
        };
        f.wait = None;
        (f.list, f.note) = match result {
            Ok(list) if list.is_empty() => (
                vec![],
                tr!("Ningún lugar con ese nombre. Probá con la ciudad más cercana.").into(),
            ),
            Ok(list) => (list, String::new()),
            Err(e) => (vec![], e),
        };
        true
    }
    pub fn weather_do(&mut self, what: Do) {
        match what {
            Do::Place(i) => {
                let Some(f) = self.panel.places.list.get(i).cloned() else {
                    return;
                };
                let mut c = self.c.clone();
                c.weather = Weather {
                    on: true,
                    place: f.name,
                    latitude: f.latitude,
                    longitude: f.longitude,
                    ..c.weather
                };
                self.panel.editing = None;
                self.panel.places.clear();
                if c != self.c {
                    self.save(c)
                }
                self.weather_tick()
            }
            Do::Again => {
                self.weather.next = None;
                self.weather_tick();
                self.fill_sky()
            }
            Do::Leave => {
                self.panel.editing = None;
                self.panel.places.clear()
            }
        }
        if self.opened() {
            self.panel()
        }
    }
}

#[cfg(test)]
mod test;
