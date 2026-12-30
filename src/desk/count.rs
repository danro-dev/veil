//! Cuenta atrás: un temporizador, tandas de trabajo y descanso, o los días hasta una fecha.
use super::*;
use std::time::Instant;

const GO: u32 = 0;
const RESET: u32 = 1;
const SKIP: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Idle,
    Running(Instant),
    Paused(Duration),
}
pub struct Count {
    state: State,
    /// En el pomodoro, si toca descansar y cuántas tandas de trabajo van.
    resting: bool,
    rounds: u32,
    /// Lo último que se dijo que duraba: con otra duración se empieza de nuevo.
    long: Duration,
    sound: bool,
    pomodoro: bool,
    name: String,
}
impl Default for Count {
    fn default() -> Self {
        Self {
            state: State::Idle,
            resting: false,
            rounds: 0,
            long: Duration::ZERO,
            sound: true,
            pomodoro: false,
            name: String::new(),
        }
    }
}
pub fn options() -> Vec<Opt> {
    vec![
        choice(
            "mode",
            tr!("Tipo"),
            &[
                ("timer", tr!("Temporizador")),
                ("pomodoro", "Pomodoro"),
                ("date", tr!("Una fecha")),
            ],
        ),
        option("title", tr!("Título"), "text", "".into()),
        range("minutes", tr!("Temporizador (min)"), [1., 180.], 10.),
        range("work", tr!("Trabajo (min)"), [5., 90.], 25.),
        range("rest", tr!("Descanso (min)"), [1., 30.], 5.),
        option("date", tr!("Fecha (AAAA-MM-DD)"), "date", "".into()),
        toggle("sound", tr!("Avisar con un sonido"), true),
    ]
}
/// «04:59» o «1:04:59». Se redondea hacia arriba: termina justo al llegar a cero.
fn show(left: Duration) -> String {
    let s = left.as_secs_f64().ceil() as u64;
    if s >= 3600 {
        return format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    }
    format!("{:02}:{:02}", s / 60, s % 60)
}
impl Count {
    fn left(&self, now: Instant) -> Duration {
        match self.state {
            State::Idle => self.long,
            State::Running(end) => end.saturating_duration_since(now),
            State::Paused(left) => left,
        }
    }
    /// Toma lo elegido en las opciones.
    fn sync(&mut self, d: &Data) {
        self.pomodoro = d.text("mode") == "pomodoro";
        self.sound = d.on("sound");
        self.name = d.text("title").into();
        let key = match (self.pomodoro, self.resting) {
            (false, _) => "minutes",
            (_, false) => "work",
            _ => "rest",
        };
        let long = Duration::from_secs_f64(d.number(key).max(1.) * 60.);
        if self.long != long {
            // Una tanda nueva conserva la cuenta en marcha; una duración nueva, no.
            if !matches!(self.state, State::Running(_)) {
                self.state = State::Idle
            }
            self.long = long
        }
        if d.text("mode") == "date" {
            self.state = State::Idle
        }
    }
    fn act(&mut self, what: u32, now: Instant) {
        self.state = match (what, self.state) {
            (GO, State::Running(_)) => State::Paused(self.left(now)),
            (GO, _) => State::Running(now + self.left(now)),
            (RESET, _) => {
                (self.resting, self.rounds) = (false, 0);
                State::Idle
            }
            _ => {
                self.resting = !self.resting;
                State::Idle
            }
        }
    }
}
/// Lo que se le puede pedir desde fuera del widget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Go,
    Again,
    Skip,
}
/// Lo que se muestra de una cuenta.
#[derive(Clone, Debug, PartialEq)]
pub struct Dial {
    pub name: String,
    pub text: String,
    pub running: bool,
    pub pomodoro: bool,
    /// Lo que queda, de 0 a 1.
    pub part: f32,
}
/// La misma cuenta sin widget: la de la píldora del reloj.
impl Count {
    pub fn begin(minutes: u32, pomodoro: bool, now: Instant) -> Self {
        let mut out = Self {
            long: Duration::from_secs(u64::from(minutes.max(1)) * 60),
            pomodoro,
            ..Default::default()
        };
        out.act(GO, now);
        out
    }
    /// En el pomodoro, cuánto dura la tanda que toca.
    fn measure(&mut self) {
        if self.pomodoro {
            self.long = Duration::from_secs(if self.resting { 5 } else { 25 } * 60)
        }
    }
    pub fn turn(&mut self, what: Turn, now: Instant) {
        self.act(
            match what {
                Turn::Go => GO,
                Turn::Again => RESET,
                Turn::Skip => SKIP,
            },
            now,
        );
        self.measure()
    }
    pub fn end(&self) -> Option<Instant> {
        self.alarm()
    }
    pub fn pomodoro(&self) -> bool {
        self.pomodoro
    }
    /// Si terminó, qué decir. En el pomodoro queda lista la otra tanda.
    pub fn finish(&mut self) -> Option<String> {
        let text = self.ring()?.0;
        self.measure();
        Some(text)
    }
    pub fn shown(&self, now: Instant) -> String {
        show(self.left(now))
    }
    pub fn face(&self, now: Instant) -> Dial {
        let left = self.left(now).as_secs_f32();
        Dial {
            name: self.label(),
            text: self.shown(now),
            running: self.end().is_some(),
            pomodoro: self.pomodoro,
            part: left / self.long.as_secs_f32().max(1.),
        }
    }
    fn label(&self) -> String {
        match (self.pomodoro, self.resting) {
            (true, true) => tr!("Descanso").into(),
            (true, _) if self.rounds > 0 => {
                say!("Trabajo · tanda {}", "Work · round {}", self.rounds + 1)
            }
            (true, _) => tr!("Trabajo").into(),
            _ if self.name.is_empty() => tr!("Temporizador").into(),
            _ => self.name.clone(),
        }
    }
}
/// Cuánto falta para una fecha, en días.
fn until(now: &SYSTEMTIME, date: &str) -> Option<i32> {
    Some(day(date)? - days_to(now.wYear.into(), now.wMonth.into(), now.wDay.into()))
}
impl Widget for Count {
    fn every(&self, d: &Data) -> Option<Duration> {
        if d.text("mode") == "date" {
            return Some(Duration::from_secs(86_400));
        }
        let running = matches!(self.state, State::Running(_));
        running.then(|| Duration::from_secs(if d.calm { 60 } else { 1 }))
    }
    fn paint(&mut self, p: &mut Paper, d: &Data) -> Result<(), String> {
        self.sync(d);
        let (b, t, w) = (p.b, p.t, p.w);
        let title = d.text("title");
        if d.text("mode") == "date" {
            let Some(days) = until(&d.now, d.text("date")) else {
                p.target(
                    [8, 8, w - 16, p.h - 16],
                    12,
                    tr!("Elegir la fecha"),
                    Act::Options,
                );
                p.note(tr!("Elegir una fecha…"), "\u{e787}");
                return Ok(());
            };
            let (big, small) = match days {
                0 => (tr!("Hoy").into(), String::new()),
                1 => (tr!("Mañana").into(), String::new()),
                -1 => (tr!("Ayer").into(), String::new()),
                d if d > 0 => (d.to_string(), tr!("días faltan").into()),
                d => ((-d).to_string(), tr!("días pasaron").into()),
            };
            let y = if title.is_empty() { 0 } else { 14 };
            let words = small.is_empty();
            let wide = if words { w - 24 } else { 84 };
            let size = clock::fit(b, &big, wide, 40, true);
            b.figures(&big, [12, y, wide, p.h - y], size, t.fg, true);
            b.text(
                &small,
                [100, y, w - 106, p.h - y],
                13,
                t.muted,
                false,
                false,
            );
            b.text(title, [14, 6, w - 28, 22], 13, t.accent, true, false);
            return Ok(());
        }
        let now = Instant::now();
        let left = self.left(now);
        let running = matches!(self.state, State::Running(_));
        b.text(
            &self.label(),
            [14, 6, w - 28, 22],
            12,
            t.muted,
            false,
            false,
        );
        let text = if d.calm && running {
            // Con ahorro de energía se dibuja una vez por minuto: sin segundos que mientan.
            format!("{} min", left.as_secs().div_ceil(60))
        } else {
            show(left)
        };
        let size = clock::fit(b, &text, 100, 33, true);
        b.text(&text, [11, 26, 106, 40], size, t.fg, true, false);
        let (icon, what) = if running {
            ("\u{e769}", tr!("Pausar"))
        } else {
            ("\u{e768}", tr!("Empezar"))
        };
        b.rect(w - 72, 30, 32, 32, 16, t.soft(0.12));
        p.button([w - 72, 30, 32, 32], icon, 15, what, Act::Own(GO));
        if self.pomodoro {
            p.button(
                [w - 38, 30, 30, 32],
                "\u{e893}",
                13,
                tr!("Pasar a la otra tanda"),
                Act::Own(SKIP),
            )
        } else {
            p.button(
                [w - 38, 30, 30, 32],
                "\u{e72c}",
                13,
                tr!("Volver a empezar"),
                Act::Own(RESET),
            )
        }
        let part = left.as_secs_f64() / self.long.as_secs_f64().max(1.);
        b.rect(14, 72, w - 28, 4, 2, t.soft(0.16));
        let done = (f64::from(w - 28) * part.clamp(0., 1.)) as i32;
        b.rect(
            14,
            72,
            done,
            4,
            2,
            if self.resting { t.muted } else { t.accent },
        );
        Ok(())
    }
    fn press(&mut self, what: u32, d: &Data) -> Reply {
        self.sync(d);
        self.act(what, Instant::now());
        Reply::Redraw
    }
    fn alarm(&self) -> Option<Instant> {
        match self.state {
            State::Running(end) => Some(end),
            _ => None,
        }
    }
    fn ring(&mut self) -> Option<(String, bool)> {
        self.alarm().filter(|end| *end <= Instant::now())?;
        self.state = State::Idle;
        let text = if self.pomodoro {
            self.resting = !self.resting;
            if self.resting {
                self.rounds += 1;
                tr!("Tanda terminada: a descansar")
            } else {
                tr!("Terminó el descanso")
            }
        } else if self.name.is_empty() {
            tr!("Terminó el temporizador")
        } else {
            return Some((
                say!("{}: terminó el tiempo", "{}: time’s up", self.name),
                self.sound,
            ));
        };
        Some((text.into(), self.sound))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shown_time() {
        let show = |ms| show(Duration::from_millis(ms));
        assert_eq!(
            (show(0), show(1), show(1000)),
            ("00:00".into(), "00:01".into(), "00:01".into())
        );
        assert_eq!(show(299_400), "05:00");
        assert_eq!(show(3_899_000), "1:04:59");
    }
    #[test]
    fn pausing_keeps_what_is_left() {
        let mut c = Count {
            long: Duration::from_secs(600),
            ..Default::default()
        };
        let now = Instant::now();
        c.act(GO, now);
        assert_eq!(c.alarm(), Some(now + c.long));
        let later = now + Duration::from_secs(60);
        c.act(GO, later);
        assert_eq!((c.alarm(), c.left(later)), (None, Duration::from_secs(540)));
        c.act(GO, later + Duration::from_secs(500));
        assert_eq!(
            c.left(later + Duration::from_secs(500)),
            Duration::from_secs(540)
        );
        c.act(RESET, later);
        assert_eq!((c.state, c.left(later)), (State::Idle, c.long));
        assert!(c.ring().is_none());
    }
    #[test]
    fn work_and_rest_take_turns() {
        let mut c = Count {
            long: Duration::from_secs(1500),
            pomodoro: true,
            ..Default::default()
        };
        let past = Instant::now() - Duration::from_secs(1);
        c.state = State::Running(past);
        assert_eq!(c.ring().unwrap().0, "Tanda terminada: a descansar");
        assert!(c.resting && c.rounds == 1 && c.alarm().is_none());
        c.state = State::Running(past);
        assert_eq!(c.ring().unwrap().0, "Terminó el descanso");
        assert!(!c.resting && c.rounds == 1);
    }
    #[test]
    fn the_pill_uses_the_same_count() {
        let now = Instant::now();
        let mut c = Count::begin(5, false, now);
        assert_eq!(
            (c.shown(now), c.end()),
            ("05:00".into(), Some(now + c.long))
        );
        c.turn(Turn::Go, now + Duration::from_secs(30));
        let face = c.face(now + Duration::from_secs(90));
        assert_eq!((face.text.as_str(), face.running), ("04:30", false));
        assert!((face.part - 0.9).abs() < 0.001 && c.finish().is_none());
        let mut p = Count::begin(25, true, now);
        p.state = State::Running(now - Duration::from_secs(1));
        assert_eq!(p.finish().unwrap(), "Tanda terminada: a descansar");
        // Espera a que se la empiece, con la duración del descanso.
        assert_eq!((p.shown(now), p.end()), ("05:00".into(), None));
        assert_eq!(p.face(now).name, "Descanso");
        p.turn(Turn::Skip, now);
        assert_eq!(
            (p.shown(now), p.face(now).name.as_str()),
            ("25:00".into(), "Trabajo · tanda 2")
        );
        p.turn(Turn::Again, now);
        assert_eq!(p.face(now).name, "Trabajo")
    }
    #[test]
    fn days_left() {
        let now = SYSTEMTIME {
            wYear: 2026,
            wMonth: 12,
            wDay: 29,
            ..Default::default()
        };
        assert_eq!(until(&now, "2027-01-31"), Some(33));
        assert_eq!(until(&now, "2026-12-29"), Some(0));
        assert_eq!(until(&now, "2025-12-29"), Some(-365));
        assert_eq!(until(&now, ""), None);
    }
}
