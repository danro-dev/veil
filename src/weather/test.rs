//! Contra un servidor de este equipo que contesta como Open-Meteo: ninguna prueba sale a internet.
use super::*;
use crate::net::mock::{reply, serve};

/// Una respuesta de verdad, recortada a dos horas y dos días.
const GOOD: &str = r#"{"latitude":-41.125,"longitude":-71.25,"generationtime_ms":0.2,
"utc_offset_seconds":-10800,"timezone":"America/Argentina/Salta","elevation":846.0,
"current_units":{"time":"unixtime","temperature_2m":"°C"},
"current":{"time":1798632000,"interval":900,"temperature_2m":17.6,"relative_humidity_2m":48,
"apparent_temperature":15.9,"is_day":1,"weather_code":2,"wind_speed_10m":18.4},
"hourly":{"time":[1798632000,1798635600,1798639200],"temperature_2m":[17.6,18.1,null],
"apparent_temperature":[15.9,16.2,16.0],"relative_humidity_2m":[48,46,45],"is_day":[1,1,1],
"weather_code":[2,61,61],"wind_speed_10m":[18.4,19.0,20.1],"precipitation_probability":[8,72,80]},
"daily":{"time":[1798599600,1798686000],"weather_code":[61,3],"temperature_2m_max":[20.3,16.8],
"temperature_2m_min":[8.1,6.9],"sunrise":[1798620600,1798707060],"sunset":[1798675080,1798761480],
"precipitation_probability_max":[80,33]}}"#;

#[test]
fn a_real_answer_is_understood() {
    let (url, asked) = serve(vec![reply(200, "application/json", GOOD)]);
    let r = forecast(&url, "Bariloche", -41.1335, -71.3103).unwrap();
    assert_eq!(
        (r.place.as_str(), r.now.sky, r.now.night),
        ("Bariloche", Sky::Few, false)
    );
    assert_eq!((r.now.temp, r.now.feels, r.now.humidity), (17.6, 15.9, 48));
    assert_eq!((r.now.range, r.now.rain), ((8.1, 20.3), 8));
    // La hora sin temperatura se saltea: no se inventa.
    assert_eq!((r.hours.len(), r.days.len()), (2, 2));
    assert_eq!((r.hours[1].sky, r.hours[1].rain), (Sky::Rain, 72));
    assert_eq!((r.offset, r.sunrise), (-10_800, 1_798_620_600));
    // Lo único que viaja son las coordenadas con dos decimales y qué datos se piden.
    let text = asked.recv().unwrap();
    let head = text.lines().next().unwrap();
    assert!(head.contains("latitude=-41.13&longitude=-71.31&"), "{head}");
    assert!(
        !head.contains("Bariloche") && !head.contains("-41.1335"),
        "{head}"
    );
}
#[test]
fn nonsense_is_told_and_never_panics() {
    let bad = [
        (200, "", "no se entiende"),
        (200, "<html>Portal del hotel</html>", "no se entiende"),
        (200, "{}", "no se entiende"),
        (
            200,
            r#"{"current":{"time":1,"temperature_2m":9000,"weather_code":0}}"#,
            "no se entiende",
        ),
        (
            200,
            r#"{"current":{"time":"ayer","temperature_2m":9,"weather_code":0}}"#,
            "no se entiende",
        ),
        (400, r#"{"error":true,"reason":"Parameter"}"#, "(400)"),
        (429, "", "esperar un rato"),
        (503, "", "(503)"),
    ];
    let (url, _asked) = serve(
        bad.iter()
            .map(|b| reply(b.0, "application/json", b.1))
            .collect(),
    );
    for (status, body, why) in bad {
        let e = forecast(&url, "x", 0., 0.).unwrap_err();
        assert!(e.contains(why), "{status} {body}: {e}");
    }
    // Sin horas ni días, lo de ahora alcanza.
    let v = r#"{"current":{"time":1798632000,"temperature_2m":9,"weather_code":999},"hourly":{"time":[1]},"daily":[]}"#;
    let r = read(&serde_json::from_str(v).unwrap()).unwrap();
    assert_eq!(
        (r.now.sky, r.hours.len(), r.days.len()),
        (Sky::Cloudy, 0, 0)
    );
    let now = r.now.at;
    assert!(r.ahead(now).is_empty() && r.week(now).is_empty() && r.rain_soon(now).is_none());
    assert!(r.air(now).day.is_finite())
}
#[test]
fn places_are_found_by_name() {
    let list = r#"{"results":[
      {"id":1,"name":"San Carlos de Bariloche","latitude":-41.14557,"longitude":-71.30822,"country":"Argentina","admin1":"Río Negro"},
      {"id":2,"name":"Malo","latitude":412,"longitude":0},
      {"id":3,"latitude":1,"longitude":1},
      {"id":4,"name":"Singapur\u0007","latitude":1.28967,"longitude":103.85007,"country":"Singapur","admin1":"Singapur"}],
      "generationtime_ms":0.6}"#;
    let (url, asked) = serve(vec![
        reply(200, "application/json", list),
        reply(200, "application/json", r#"{"generationtime_ms":0.2}"#),
        reply(500, "text/plain", "nada"),
    ]);
    let found = places(&url, "bari & luna").unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].region, "Río Negro, Argentina");
    assert_eq!((found[0].latitude, found[0].longitude), (-41.15, -71.31));
    assert_eq!(
        (found[1].name.as_str(), found[1].region.as_str()),
        ("Singapur", "Singapur")
    );
    let head = asked.recv().unwrap();
    assert!(head.contains("name=bari%20%26%20luna&count=6"), "{head}");
    assert_eq!(places(&url, "zzz").unwrap(), []);
    assert!(places(&url, "zzz").is_err());
}
#[test]
fn it_waits_longer_each_time() {
    let minutes = |n| pause(n).as_secs() / 60;
    assert_eq!([1, 2, 3, 4, 5, 6].map(minutes), [1, 2, 4, 8, 16, 32]);
    assert_eq!((minutes(7), minutes(400)), (60, 60));
}
#[test]
fn old_data_falls_back_to_the_forecast() {
    let now = 1_798_632_000;
    let r = Report::sample(now);
    assert_eq!(r.current(now + 1800).at, now);
    // A las tres horas sin datos nuevos, lo que se había pronosticado para entonces.
    let later = r.current(now + 3 * 3600 + 60);
    assert!((now + 2 * 3600..=now + 3 * 3600 + 60).contains(&later.at));
    assert_eq!(r.ahead(now + 5 * 3600)[0].at, r.hours[5].at);
    assert_eq!(r.week(now + 86_400)[0], r.days[1]);
    let far = now + 40 * 86_400;
    assert!(r.week(far).is_empty() && r.ahead(far).is_empty());
    assert_eq!(r.current(far), r.hours.last().unwrap())
}
#[test]
fn rain_is_announced_only_if_it_is_coming() {
    let now = 1_798_632_000;
    let hour = |h: i64, sky, rain| Moment {
        at: now + h * 3600,
        sky,
        rain,
        ..Default::default()
    };
    let mut r = Report {
        now: hour(0, Sky::Clear, 0),
        hours: vec![
            hour(0, Sky::Clear, 0),
            hour(1, Sky::Cloudy, 90),
            hour(2, Sky::Rain, 70),
        ],
        ..Default::default()
    };
    assert_eq!(r.rain_soon(now).unwrap().at, now + 7200);
    r.hours[2].rain = 40;
    assert!(r.rain_soon(now).is_none(), "poco probable");
    r.hours[2].rain = 95;
    r.now.sky = Sky::Drizzle;
    assert!(r.rain_soon(now).is_none(), "ya llueve");
    r.now.sky = Sky::Clear;
    r.hours[2].at = now + 5 * 3600;
    assert!(r.rain_soon(now).is_none(), "falta mucho")
}
#[test]
fn degrees_in_both_scales() {
    assert_eq!(
        (show(-0.3, "c"), show(-7.6, "c")),
        ("0°".into(), "−8°".into())
    );
    assert_eq!(
        (show(0., "f"), show(21., "f")),
        ("32°".into(), "70°".into())
    );
    assert_eq!(
        (wind(10., "c"), wind(100., "f")),
        ("10 km/h".into(), "62 mph".into())
    );
}
#[test]
fn the_day_goes_round() {
    let now = 1_798_632_000;
    let r = Report::sample(now);
    let at = |t| r.air(t).day;
    assert!(at(r.sunrise).abs() < 0.01 && (at((r.sunrise + r.sunset) / 2) - 0.5).abs() < 0.01);
    assert!((at(r.sunset + 60) - 1.).abs() < 0.01 && at(r.sunrise - 60) > 1.99);
    // Con el dato de anteayer, hoy también amanece.
    assert!((at(r.sunrise + 2 * 86_400 + 60)).abs() < 0.01);
    // En el invierno polar no hay salida ni puesta.
    let dark = Report {
        now: Moment {
            at: now,
            night: true,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(dark.air(now).day, 1.5)
}
#[test]
fn settings_are_checked() {
    let mut w = Weather::default();
    assert!(
        w.valid() && !w.ready(),
        "apagado hasta que se elige un lugar"
    );
    w.on = true;
    assert!(!w.ready());
    w.place = "Bariloche".into();
    assert!(w.ready());
    w.latitude = 400.;
    assert!(!w.valid());
    w = Weather {
        units: "kelvin".into(),
        ..Default::default()
    };
    assert!(!w.valid())
}
