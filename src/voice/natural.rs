//! Voces naturales: Supertonic 3, que se baja aparte y habla sin internet. Solo las abre el proceso
//! `--escuchar`, la primera vez que tienen que decir algo, y las suelta al rato de no usarlas. Van de
//! a una frase: la primera suena mientras se preparan las demás.
mod model;
pub mod pack;
mod runtime;
mod sound;
mod text;
use model::{Model, Noise};
use runtime::Brake;
use sound::Line;
use std::{
    path::PathBuf,
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, PoisonError,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::{
    ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
    Threading::GetCurrentProcess,
};

/// Como se anota en la configuración: «natural:F1».
const MARK: &str = "natural:";
/// Cinco de mujer y cinco de varón, con el nombre que les pusieron sus autores.
pub const STYLES: [&str; 10] = ["F1", "F2", "F3", "F4", "F5", "M1", "M2", "M3", "M4", "M5"];
/// Sin decir nada este rato, devuelve la memoria.
const REST: Duration = Duration::from_secs(60);
/// Silencio entre una frase y la que sigue.
const PAUSE: f32 = 0.25;
/// Siempre el mismo ruido: una frase suena igual cada vez.
const SEED: u64 = 7;

/// La voz de un nombre de la configuración. Nada si es de Windows.
pub fn style(tone: &str) -> Option<&'static str> {
    let own = tone.strip_prefix(MARK)?;
    STYLES.into_iter().find(|s| *s == own)
}
pub fn key(style: &str) -> String {
    format!("{MARK}{style}")
}
/// Cómo se llama en la lista.
pub fn name(style: &str) -> String {
    let n = STYLES.iter().position(|s| *s == style).unwrap_or(0) + 1;
    if style.starts_with('F') {
        say!("Natural {n} (femenina)", "Natural {n} (female)")
    } else {
        say!("Natural {n} (masculina)", "Natural {n} (male)")
    }
}
/// Cómo terminó un pedido.
pub enum End {
    Said,
    /// No pudo seguir: por qué, y lo que quedó sin decir.
    Mute {
        why: String,
        rest: String,
    },
    /// Windows no la dejó sonar.
    Deaf,
    /// Lo que demora este equipo.
    Paced(Result<pack::Pace, String>),
}
enum Work {
    Say {
        id: u64,
        text: String,
        lang: String,
        style: &'static str,
        line: Arc<Line>,
        /// En las pruebas, donde queda en vez de sonar.
        file: Option<PathBuf>,
    },
    /// Se va a usar enseguida.
    Warm,
    Pace,
}
type Held = Arc<Mutex<Option<Brake>>>;
/// El hilo que prepara la voz, y cómo callarlo.
pub struct Voice {
    to: Sender<Work>,
    brake: Held,
    work: JoinHandle<()>,
    /// Lo que se está diciendo, con su número y entero: hace falta si el hilo se cae.
    now: Option<(u64, Arc<Line>, String)>,
    pacing: bool,
}
impl Voice {
    /// `report` recibe el número del pedido y cómo terminó.
    pub fn start(report: impl Fn(u64, End) + Send + 'static) -> Self {
        let (to, rx) = channel();
        let brake = Held::default();
        let own = brake.clone();
        let work = std::thread::spawn(move || run(rx, &own, &report));
        Self {
            to,
            brake,
            work,
            now: None,
            pacing: false,
        }
    }
    pub fn say(
        &mut self,
        id: u64,
        text: &str,
        lang: &str,
        style: &'static str,
        file: Option<PathBuf>,
    ) {
        self.hush();
        let line = Arc::new(Line::default());
        self.now = Some((id, line.clone(), text.into()));
        // Si el hilo ya no está, se nota en `lost`.
        let _ = self.to.send(Work::Say {
            id,
            text: text.into(),
            lang: lang.into(),
            style,
            line,
            file,
        });
    }
    pub fn warm(&self) {
        let _ = self.to.send(Work::Warm);
    }
    pub fn pace(&mut self) {
        self.pacing = self.to.send(Work::Pace).is_ok()
    }
    /// Se calla en el momento: lo que suena y lo que se estaba preparando.
    pub fn hush(&mut self) {
        if let Some((_, line, _)) = self.now.take() {
            line.stop();
            let own = self.brake.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(b) = own.as_ref() {
                b.pull()
            }
        }
    }
    pub fn busy(&self) -> bool {
        self.now.is_some() || self.pacing
    }
    /// Terminó ese pedido. El final de uno anterior puede llegar con otro ya empezado, que se
    /// tiene que poder callar igual.
    pub fn done(&mut self, id: u64, end: &End) {
        match end {
            End::Paced(_) => self.pacing = false,
            _ if self.now.as_ref().is_some_and(|n| n.0 == id) => self.now = None,
            _ => {}
        }
    }
    /// El hilo se cayó en medio de algo: lo que estaba diciendo.
    pub fn lost(&mut self) -> Option<String> {
        let gone = self.work.is_finished() && self.busy();
        gone.then(|| self.now.take().map(|n| n.2).unwrap_or_default())
    }
}
/// Lo más que ocupó este proceso, en megas.
fn memory() -> u64 {
    let mut own = PROCESS_MEMORY_COUNTERS::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut own, size) };
    own.PeakWorkingSetSize as u64 / 1_000_000
}
fn open(model: &mut Option<Model>, brake: &Held) -> Result<(), String> {
    if model.is_none() {
        let own = Model::load(&pack::folder())?;
        *brake.lock().unwrap_or_else(PoisonError::into_inner) = Some(own.brake());
        *model = Some(own)
    }
    Ok(())
}
fn run(rx: Receiver<Work>, brake: &Held, report: &dyn Fn(u64, End)) {
    let mut model: Option<Model> = None;
    loop {
        let work = match rx.recv_timeout(REST) {
            Ok(w) => w,
            Err(RecvTimeoutError::Timeout) => {
                *brake.lock().unwrap_or_else(PoisonError::into_inner) = None;
                model = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // El freno que se tiró para callar lo anterior no es para esto.
        if let Some(m) = &model {
            m.brake().release()
        }
        match work {
            Work::Warm => {
                // Si no abre, se sabrá al hablar.
                let _ = open(&mut model, brake);
            }
            Work::Pace => report(0, End::Paced(pace(&mut model, brake))),
            Work::Say {
                id,
                text,
                lang,
                style,
                line,
                file,
            } => {
                let end = say(&mut model, brake, (&text, &lang, style), &line, file);
                // Lo que se calló no termina: ya no lo espera nadie.
                if !line.stopped() || matches!(end, End::Deaf) {
                    report(id, end)
                }
            }
        }
    }
}
fn say(
    model: &mut Option<Model>,
    brake: &Held,
    (text, lang, style): (&str, &str, &str),
    line: &Arc<Line>,
    file: Option<PathBuf>,
) -> End {
    if line.stopped() {
        return End::Said;
    }
    let mute = |why: String, rest: &[String]| End::Mute {
        why,
        rest: rest.join(" "),
    };
    let all = text::sentences(text);
    if let Err(why) = open(model, brake) {
        return mute(why, &all);
    }
    let Some(m) = model else {
        return mute(String::new(), &all);
    };
    let (rate, own) = (m.rate(), line.clone());
    let speaker = std::thread::spawn(move || {
        #[cfg(debug_assertions)]
        if let Some(file) = file {
            return sound::keep(&own, rate, &file);
        }
        #[cfg(not(debug_assertions))]
        drop(file);
        let end = sound::play(&own, rate);
        if end.is_err() {
            // Sin parlantes no tiene sentido seguir preparando.
            own.stop()
        }
        end
    });
    let mut fault = None;
    let folder = pack::folder();
    let pause = vec![0.; (PAUSE * rate as f32) as usize];
    for (i, one) in all.iter().enumerate() {
        if line.stopped() {
            break;
        }
        match m.say(&folder, style, lang, one, Noise::new(SEED)) {
            Ok(wave) if wave.is_empty() => {}
            Ok(wave) => {
                line.push(&wave);
                if i + 1 < all.len() {
                    line.push(&pause)
                }
            }
            Err(why) => {
                fault = Some((why, i));
                break;
            }
        }
    }
    line.close();
    let heard = speaker.join();
    // Frenarla a pedido no es una falla.
    if fault.is_some() && !line.stopped() {
        // Algo anduvo mal adentro: la próxima se abre de nuevo.
        *brake.lock().unwrap_or_else(PoisonError::into_inner) = None;
        *model = None
    }
    match (heard, fault) {
        (Ok(Ok(())), None) => End::Said,
        (Ok(Ok(())), Some((why, i))) => mute(why, &all[i..]),
        _ => End::Deaf,
    }
}
/// Prepara una frase sin que suene y cuenta cuánto demora.
fn pace(model: &mut Option<Model>, brake: &Held) -> Result<pack::Pace, String> {
    let start = Instant::now();
    open(model, brake)?;
    let load = start.elapsed().as_secs_f32();
    let m = model.as_mut().ok_or_else(String::new)?;
    let rate = m.rate();
    let folder = pack::folder();
    let mut say = |text: &str| m.say(&folder, STYLES[0], "es", text, Noise::new(SEED));
    // La primera de todas demora más: esa no cuenta.
    say("Hola, ¿cómo estás?")?;
    // Otro programa puede estar ocupando el equipo justo ahora: vale la mejor de tres.
    let mut ratio = f32::MAX;
    for _ in 0..3 {
        let start = Instant::now();
        let wave = say("El martes a las cuatro y media tenés turno con el dentista.")?;
        let long = wave.len() as f32 / rate as f32;
        ratio = ratio.min(start.elapsed().as_secs_f32() / long.max(0.1))
    }
    Ok(pack::Pace {
        ratio,
        load,
        memory: memory(),
    })
}
/// Con el modelo de verdad, en la carpeta que diga `VOZ_NATURAL`: dice unas frases en archivos y las
/// compara con lo que sacó el programa de sus autores con el mismo ruido. Sin la carpeta, no corre.
#[cfg(test)]
mod live {
    use super::*;

    /// Una muestra de cada `by`, sin los agudos que no entran.
    fn slower(sound: &[f32], by: f32) -> Vec<f32> {
        const SIDE: i32 = 24;
        let wave = |x: f32| {
            let pi = std::f32::consts::PI;
            let edge = (pi * x / SIDE as f32 / by).cos() * 0.5 + 0.5;
            let x = pi * x / by;
            edge * if x.abs() < 1e-4 { 1. } else { x.sin() / x }
        };
        let count = (sound.len() as f32 / by) as usize;
        let one = |i: usize| {
            let (at, far) = (i as f32 * by, (SIDE as f32 * by) as i32);
            let near = (at as i32 - far)..=(at as i32 + far);
            let own = near.filter(|n| *n >= 0 && *n < sound.len() as i32);
            own.map(|n| sound[n as usize] * wave(at - n as f32))
                .sum::<f32>()
                / by
        };
        (0..count).map(one).collect()
    }
    /// Lo que entiende el reconocedor de VEIL de cada frase, si `VOZ_MODELO` dice dónde está.
    fn heard(list: &[serde_json::Value], mut say: impl FnMut(&serde_json::Value) -> Vec<f32>) {
        let Some(from) = std::env::var_os("VOZ_MODELO").map(PathBuf::from) else {
            return;
        };
        let [asr, vad] = ["en-es-it-pt.tzf", "silero_vad.onnx"].map(|f| from.join(f));
        let mut models = tinyasr::Models::load_file(asr, vad).unwrap();
        models.set_threads(2);
        let plain = |t: &str| {
            let t = t
                .to_lowercase()
                .replace(|c: char| !c.is_alphanumeric(), " ");
            t.split_whitespace().map(str::to_owned).collect::<Vec<_>>()
        };
        for v in list {
            let (lang, text) = (v["lang"].as_str().unwrap(), v["text"].as_str().unwrap());
            let mut ear = tinyasr::Session::new(&models, lang, Default::default()).unwrap();
            let (mut sure, mut open) = (vec![], vec![]);
            let mut sound = say(v);
            sound.extend([0.; 16_000]);
            let mut events: Vec<_> = sound.chunks(1600).flat_map(|p| ear.push(p)).collect();
            events.extend(ear.finish());
            for e in events {
                match e {
                    tinyasr::Event::Commit(mut w) => {
                        sure.append(&mut w);
                        open.clear()
                    }
                    tinyasr::Event::Replace(w) => (sure, open) = (w, vec![]),
                    tinyasr::Event::Partial { open: a, tail } => {
                        open = a;
                        open.extend(tail)
                    }
                    _ => {}
                }
            }
            let mut out = String::new();
            for w in sure.iter().chain(&open) {
                if !w.join && !out.is_empty() {
                    out.push(' ')
                }
                out += &w.text
            }
            let (own, all) = (plain(&out), plain(text));
            let same = all.iter().filter(|w| own.contains(w)).count();
            println!("{}: {same} de {}: «{out}»", v["name"], all.len());
            // Los números los escribe de otra manera.
            if !text.contains(|c: char| c.is_ascii_digit()) {
                assert!(same * 10 >= all.len() * 7, "{text} → {out}")
            }
        }
    }
    #[test]
    fn sounds_like_the_original() {
        let Some(folder) = std::env::var_os("VOZ_NATURAL").map(PathBuf::from) else {
            return;
        };
        let to = std::env::var_os("VOZ_MUESTRAS").map(PathBuf::from);
        let start = Instant::now();
        let mut m = Model::load(&folder).unwrap();
        println!("Abre en {:?}", start.elapsed());
        let list = std::fs::read_to_string(folder.join("comparar.json")).unwrap();
        let list: Vec<serde_json::Value> = serde_json::from_str(&list).unwrap();
        for v in &list {
            let get = |k: &str| v[k].as_str().unwrap().to_owned();
            let (name, style, lang) = (get("name"), get("style"), get("lang"));
            let start = Instant::now();
            let own = m.say(&folder, &style, &lang, &get("text"), Noise::new(SEED));
            let own = own.unwrap();
            let took = start.elapsed().as_secs_f32();
            let long = own.len() as f32 / m.rate() as f32;
            if let Some(to) = &to {
                std::fs::write(to.join(format!("{name}.wav")), sound::wav(&own, m.rate())).unwrap()
            }
            let like = std::fs::read(folder.join(format!("{name}.f32"))).unwrap();
            let like: Vec<f32> = like
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            assert!(
                like.len() >= own.len() && like.len() - own.len() < 3072,
                "{name}"
            );
            let most = |f: &dyn Fn(usize) -> f32| (0..own.len()).map(f).fold(0., f32::max);
            let (peak, far) = (most(&|i| own[i].abs()), most(&|i| (own[i] - like[i]).abs()));
            let rms = (own.iter().map(|v| v * v).sum::<f32>() / own.len() as f32).sqrt();
            println!(
                "{name}: {long:.2} s en {took:.2} s ({:.2}), pico {peak:.3}, media {rms:.3}, lejos {far:.5}",
                took / long
            );
            assert!(peak < 1. && rms > 0.01, "{name}: {peak} {rms}");
            assert!(far < 0.02, "{name}: {far}")
        }
        heard(&list, |v| {
            let (style, lang) = (v["style"].as_str().unwrap(), v["lang"].as_str().unwrap());
            let text = v["text"].as_str().unwrap();
            let own = m.say(&folder, style, lang, text, Noise::new(SEED));
            slower(&own.unwrap(), m.rate() as f32 / 16_000.)
        });
        // Frenar corta la cuenta en el momento.
        let brake = m.brake();
        let long =
            "Esta frase es larga para que haya tiempo de frenarla mientras se prepara. ".repeat(3);
        let start = Instant::now();
        let end = std::thread::scope(|s| {
            let work = s.spawn(|| m.say(&folder, "M1", "es", &long, Noise::new(SEED)));
            std::thread::sleep(Duration::from_millis(600));
            brake.pull();
            let start = Instant::now();
            let end = work.join().unwrap();
            println!("Frenó en {:?}: {:?}", start.elapsed(), end.as_ref().err());
            assert!(start.elapsed() < Duration::from_millis(900));
            end
        });
        assert!(end.is_err(), "{:?}", start.elapsed());
        brake.release();
        assert!(!m
            .say(&folder, "M1", "es", "Listo.", Noise::new(SEED))
            .unwrap()
            .is_empty());
        println!("Memoria: {} MB", memory())
    }
}
#[test]
fn a_late_end_does_not_lose_the_next_one() {
    let (to, _rx) = channel();
    let line = Arc::new(Line::default());
    let mut voice = Voice {
        to,
        brake: Held::default(),
        work: std::thread::spawn(|| {}),
        now: Some((2, line.clone(), "Dos.".into())),
        pacing: true,
    };
    voice.done(1, &End::Said);
    voice.done(0, &End::Paced(Err(String::new())));
    assert!(voice.busy() && !voice.pacing);
    voice.hush();
    assert!(line.stopped() && !voice.busy());
    voice.now = Some((3, line, "Tres.".into()));
    voice.done(3, &End::Said);
    assert!(!voice.busy())
}
#[test]
fn a_natural_voice_has_a_mark() {
    assert_eq!(style("natural:F1"), Some("F1"));
    assert_eq!(style(&key("M5")), Some("M5"));
    for other in [
        "",
        "F1",
        "Helena",
        "natural:",
        "natural:F9",
        "natural:../F1",
    ] {
        assert_eq!(style(other), None, "{other}")
    }
    let all: Vec<_> = STYLES.iter().map(|s| name(s)).collect();
    assert!(all[0].starts_with("Natural 1 (") && all[9].starts_with("Natural 10 ("));
    assert!(all[4] != all[5])
}
