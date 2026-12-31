//! El proceso que escucha y habla, aparte de VEIL: carga el reconocedor recién cuando hace falta, le
//! devuelve a Windows toda la memoria al terminar y, si falla, no se lleva la barra. Recibe órdenes y
//! cuenta lo que pasa de a un renglón, con el número del pedido: lo que llega tarde de uno que ya se
//! canceló se reconoce y se descarta. Sin pedidos se cierra solo.
use super::{
    mic::{self, PIECE, RATE},
    mouth::{self, Mouth},
    pack,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    time::{Duration, Instant},
};
use tinyasr::{Event, Models, Options, Session, Word};

/// Sin nada que hacer, se va.
const IDLE: Duration = Duration::from_secs(90);
/// Segundos de una pregunta, y los que se espera a que alguien empiece a hablar.
const LONGEST: f32 = 60.;
const NOBODY: f32 = 9.;
/// Pausa después de una frase terminada, y la que alcanza aunque parezca a medias.
const PAUSE: f32 = 0.5;
const REST: f32 = 2.2;

enum Msg {
    Order(Value),
    /// Una décima de segundo, de cuál de los pedidos.
    Sound(u64, Vec<f32>),
    Deaf(u64, &'static str),
    Gone,
}
fn tell(id: u64, on: &str, v: Value) {
    let v = json!({"id": id, "on": on, "v": v});
    let mut out = std::io::stdout().lock();
    // Si nadie lee, VEIL se fue.
    if writeln!(out, "{v}").and_then(|_| out.flush()).is_err() {
        std::process::exit(0)
    }
}
/// Lo que se va entendiendo, hasta que se termina de hablar.
struct Ear {
    id: u64,
    stop: Arc<AtomicBool>,
    session: Session<'static>,
    sure: Vec<Word>,
    open: Vec<Word>,
    /// Segundos oídos, los que había en el último cambio y al parecer terminar.
    heard: f32,
    changed: f32,
    over: Option<f32>,
}
fn joined(words: &[&[Word]]) -> String {
    let mut out = String::new();
    for w in words.iter().copied().flatten() {
        if !w.join && !out.is_empty() {
            out.push(' ')
        }
        out += &w.text
    }
    out
}
impl Ear {
    fn text(&self) -> String {
        joined(&[&self.sure, &self.open])
    }
    fn words(&self) -> usize {
        self.sure.len() + self.open.len()
    }
    /// Un pedazo más. Devuelve si ya terminó de hablar.
    fn sound(&mut self, piece: &[f32]) -> bool {
        let (before, many) = (self.text(), self.words());
        let events = self.session.push(piece);
        self.heard += piece.len() as f32 / RATE as f32;
        for e in events {
            self.take(e)
        }
        let text = self.text();
        if text != before {
            tell(self.id, "text", json!(text))
        }
        // Al terminar se acomodan comas y mayúsculas: solo una palabra más es seguir hablando.
        if self.words() > many {
            self.changed = self.heard;
            self.over = None
        }
        let still = self.heard - self.changed;
        match (text.is_empty(), self.over) {
            _ if self.heard >= LONGEST => true,
            (true, _) => self.heard >= NOBODY,
            (_, Some(at)) if self.heard - at >= PAUSE => true,
            _ => still >= REST,
        }
    }
    fn take(&mut self, e: Event) {
        match e {
            Event::Commit(mut w) => {
                self.sure.append(&mut w);
                self.open.clear()
            }
            Event::Replace(w) => {
                self.sure = w;
                self.open.clear()
            }
            Event::Partial { mut open, mut tail } => {
                open.append(&mut tail);
                self.open = open
            }
            Event::Eou { p, .. } => self.over = (p > 0.5).then_some(self.heard),
        }
    }
    fn finish(mut self) -> String {
        self.stop.store(true, Ordering::Relaxed);
        for e in self.session.finish() {
            self.take(e)
        }
        self.text().trim().to_owned()
    }
}
/// Abre el micrófono en su hilo: lo que se diga mientras carga el modelo espera su turno.
fn open(id: u64, tx: &Sender<Msg>, played: Option<std::path::PathBuf>) -> Arc<AtomicBool> {
    let (stop, tx) = (Arc::new(AtomicBool::new(false)), tx.clone());
    let own = stop.clone();
    std::thread::spawn(move || {
        let mut send = |piece: Vec<f32>| {
            let level = (mic::level(&piece) * 100.).round() / 100.;
            tell(id, "level", json!(level));
            tx.send(Msg::Sound(id, piece)).is_ok()
        };
        #[cfg(debug_assertions)]
        if let Some(path) = played {
            return mic::played(&path, &own, &mut send);
        }
        #[cfg(not(debug_assertions))]
        drop(played);
        unsafe {
            use windows::Win32::System::Com::*;
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        if let Err(e) = mic::hear(&own, &mut send) {
            let _ = tx.send(Msg::Deaf(id, mic::why(&e)));
        }
    });
    stop
}
struct Desk {
    tx: Sender<Msg>,
    models: Option<&'static Models>,
    ear: Option<Ear>,
    mouth: Option<Mouth>,
    /// El último pedido.
    last: u64,
}
impl Desk {
    fn models(&mut self) -> Option<&'static Models> {
        if self.models.is_none() {
            let [asr, vad] = pack::files();
            let mut all = Models::load_file(asr, vad).ok()?;
            all.set_threads(2);
            // Vive lo que viva este proceso.
            self.models = Some(Box::leak(Box::new(all)))
        }
        self.models
    }
    fn hear(&mut self, v: &Value) -> Result<(), &'static str> {
        self.hush();
        let played = v["file"].as_str().map(Into::into);
        let stop = open(self.last, &self.tx, played);
        let close = |why| {
            stop.store(true, Ordering::Relaxed);
            why
        };
        let models = self.models().ok_or("model").map_err(close)?;
        let start = Instant::now();
        let how = Options {
            clock: Some(Box::new(move || start.elapsed().as_secs_f64())),
            ..Default::default()
        };
        let lang = v["lang"].as_str().unwrap_or("en");
        let session = Session::new(models, lang, how).map_err(|_| close("model"))?;
        let mut ear = Ear {
            id: self.last,
            stop,
            session,
            sure: vec![],
            open: vec![],
            heard: 0.,
            changed: 0.,
            over: None,
        };
        let words = v["words"].as_array();
        let words: Vec<_> = words
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !words.is_empty() {
            ear.session
                .set_context_phrases(&words, tinyasr::DEFAULT_CONTEXT_SCORE)
        }
        self.ear = Some(ear);
        tell(self.last, "ready", Value::Null);
        Ok(())
    }
    fn say(&mut self, v: &Value) -> Result<(), &'static str> {
        self.deafen();
        if self.mouth.is_none() {
            self.mouth = Some(Mouth::new().map_err(|_| "voice")?)
        }
        let all = mouth::tones();
        let get = |k: &str| v[k].as_str().unwrap_or_default();
        let tone = mouth::pick(&all, get("tone"), get("lang")).ok_or("tone")?;
        let mouth = self.mouth.as_mut().ok_or("voice")?;
        #[cfg(debug_assertions)]
        if let Some(path) = v["file"].as_str() {
            mouth.write_to(path.as_ref()).map_err(|_| "voice")?
        }
        mouth.say(get("text"), tone).map_err(|_| "voice")
    }
    fn hush(&mut self) {
        self.deafen();
        if let Some(m) = &mut self.mouth {
            m.hush()
        }
    }
    /// Suelta el micrófono sin entender nada más.
    fn deafen(&mut self) {
        if let Some(e) = self.ear.take() {
            e.stop.store(true, Ordering::Relaxed)
        }
    }
    fn end(&mut self) {
        if let Some(e) = self.ear.take() {
            tell(e.id, "final", json!(e.finish()))
        }
    }
    fn order(&mut self, v: &Value) {
        let what = v["do"].as_str().unwrap_or_default();
        if let Some(id) = v["id"].as_u64() {
            self.last = id
        }
        let done = match what {
            "hear" => self.hear(v),
            "say" => self.say(v),
            "end" => {
                self.end();
                Ok(())
            }
            _ => {
                self.hush();
                Ok(())
            }
        };
        if let Err(why) = done {
            self.deafen();
            tell(self.last, "error", json!(why))
        }
    }
    fn run(&mut self, rx: Receiver<Msg>) {
        loop {
            let busy = self.mouth.as_ref().is_some_and(|m| m.busy);
            let wait = if busy {
                Duration::from_millis(60)
            } else {
                IDLE
            };
            match rx.recv_timeout(wait) {
                Ok(Msg::Order(v)) => self.order(&v),
                Ok(Msg::Sound(id, piece)) => {
                    let own = self.ear.as_mut().filter(|e| e.id == id);
                    if own.is_some_and(|e| e.sound(&piece)) {
                        self.end()
                    }
                }
                Ok(Msg::Deaf(id, why)) => {
                    if self.last == id {
                        self.deafen();
                        tell(id, "error", json!(why))
                    }
                }
                Ok(Msg::Gone) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) if !busy => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let said = busy && self.mouth.as_mut().is_some_and(Mouth::done);
            if said && self.ear.is_none() {
                tell(self.last, "said", Value::Null)
            }
        }
    }
}
pub fn run() {
    unsafe {
        use windows::Win32::System::Com::*;
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let (tx, rx) = channel();
    let orders = tx.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if let Ok(v) = serde_json::from_str(&line) {
                let _ = orders.send(Msg::Order(v));
            }
        }
        // VEIL se cerró: el micrófono no puede quedar abierto.
        let _ = orders.send(Msg::Gone);
    });
    Desk {
        tx,
        models: None,
        ear: None,
        mouth: None,
        last: 0,
    }
    .run(rx);
    std::process::exit(0)
}
const _: () = assert!(PIECE * 10 == RATE);

#[test]
fn words_are_joined_as_written() {
    let one = |text: &str, join| Word {
        text: text.into(),
        start: 0.,
        end: 0.,
        join,
    };
    let sure = [one("Anotá", false), one("pan", false)];
    let open = [one("y", false), one("ca", false), one("fé", true)];
    assert_eq!(joined(&[&sure, &open]), "Anotá pan y café");
    assert_eq!(joined(&[]), "");
}
