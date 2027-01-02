//! Supertonic 3 por dentro: cuánto va a durar la frase, qué significa, y un ruido que en ocho pasos
//! se vuelve voz. Son cuatro redes que se abren juntas y se sueltan juntas.
use super::{
    pack,
    runtime::{Brake, Data, Net, Runtime},
    text::Letters,
};
use serde_json::Value;
use std::{collections::HashMap, fs, path::Path};

/// Pasos del ruido a la voz: los que usan sus autores.
const STEPS: usize = 8;
/// Un poco más ligero que el original, también como ellos.
const SPEED: f32 = 1.05;
/// Hilos que calculan. Con más no va más rápido, y le saca lugar a lo que se esté usando.
const THREADS: usize = 4;
/// Una frase no dura más que esto.
const LONGEST: f32 = 60.;

/// El modo de una voz: una cosa para el sonido y otra para el ritmo.
struct Style {
    sound: Vec<f32>,
    sound_shape: Vec<i64>,
    pace: Vec<f32>,
    pace_shape: Vec<i64>,
}
fn flat(v: &Value, out: &mut Vec<f32>) {
    match v {
        Value::Array(all) => all.iter().for_each(|v| flat(v, out)),
        v => out.push(v.as_f64().unwrap_or(0.) as f32),
    }
}
impl Style {
    fn read(text: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        let part = |name: &str| {
            let (mut data, v) = (vec![], &v[name]);
            flat(&v["data"], &mut data);
            let shape: Vec<i64> = serde_json::from_value(v["dims"].clone()).ok()?;
            (shape.iter().product::<i64>() == data.len() as i64).then_some((data, shape))
        };
        let ((sound, sound_shape), (pace, pace_shape)) = (part("style_ttl")?, part("style_dp")?);
        Some(Self {
            sound,
            sound_shape,
            pace,
            pace_shape,
        })
    }
}
/// Ruido siempre igual: la misma frase suena siempre igual, y se puede comparar con el original.
pub struct Noise(u64, Option<f64>);
impl Noise {
    pub fn new(seed: u64) -> Self {
        Self(seed, None)
    }
    /// De 0 a 1, sin el 0.
    fn part(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (((z ^ (z >> 31)) >> 11) + 1) as f64 / (1u64 << 53) as f64
    }
    fn next(&mut self) -> f32 {
        if let Some(v) = self.1.take() {
            return v as f32;
        }
        let (size, turn) = ((-2. * self.part().ln()).sqrt(), self.part());
        let turn = std::f64::consts::TAU * turn;
        self.1 = Some(size * turn.sin());
        (size * turn.cos()) as f32
    }
}
/// Las medidas que trae el modelo.
struct Shape {
    rate: f32,
    /// Muestras de cada paso, y números por paso.
    chunk: usize,
    wide: usize,
}
impl Shape {
    fn read(text: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        let get = |a: &str, b: &str| v[a][b].as_u64().filter(|n| (1..100_000).contains(n));
        let by = get("ttl", "chunk_compress_factor")?;
        Some(Self {
            rate: get("ae", "sample_rate")? as f32,
            chunk: (get("ae", "base_chunk_size")? * by) as usize,
            wide: (get("ttl", "latent_dim")? * by) as usize,
        })
    }
    /// Pasos y muestras de una frase que dura esos segundos.
    fn room(&self, seconds: f32) -> (usize, usize) {
        let samples = (seconds * self.rate) as usize;
        (samples.div_ceil(self.chunk).max(1), samples)
    }
}
// Las redes se sueltan antes que la biblioteca: el orden de los campos importa.
pub struct Model {
    pace: Net,
    meaning: Net,
    flow: Net,
    voice: Net,
    runtime: Runtime,
    letters: Letters,
    shape: Shape,
    styles: HashMap<String, Style>,
}
impl Model {
    pub fn load(folder: &Path) -> Result<Self, String> {
        let read = |name: &str| {
            fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {:?}", e.kind()))
        };
        let letters = Letters::read(&read(pack::LETTERS)?).ok_or(pack::LETTERS)?;
        let shape = Shape::read(&read(pack::SHAPE)?).ok_or(pack::SHAPE)?;
        let runtime = Runtime::open(&folder.join(pack::RUNTIME))?;
        let cores = std::thread::available_parallelism().map_or(2, usize::from);
        let threads = (cores / 2).clamp(1, THREADS) as i32;
        let [pace, meaning, flow, voice] = pack::NETS;
        let net = |name: &str| runtime.load(&folder.join(name), threads);
        Ok(Self {
            pace: net(pace)?,
            meaning: net(meaning)?,
            flow: net(flow)?,
            voice: net(voice)?,
            runtime,
            letters,
            shape,
            styles: HashMap::new(),
        })
    }
    pub fn brake(&self) -> Brake {
        self.runtime.brake.clone()
    }
    pub fn rate(&self) -> u32 {
        self.shape.rate as u32
    }
    /// La frase hecha sonido, de −1 a 1. Nada si no había qué leer.
    pub fn say(
        &mut self,
        folder: &Path,
        style: &str,
        lang: &str,
        text: &str,
        mut noise: Noise,
    ) -> Result<Vec<f32>, String> {
        if !self.styles.contains_key(style) {
            let name = format!("{style}.json");
            let own = fs::read_to_string(folder.join(&name)).ok();
            let own = own.and_then(|t| Style::read(&t)).ok_or(name)?;
            self.styles.insert(style.into(), own);
        }
        let (style, runtime) = (&self.styles[style], &self.runtime);
        let plain = self.letters.plain(text, lang);
        if !plain.contains(char::is_alphanumeric) {
            return Ok(vec![]);
        }
        let ids = self.letters.ids(&plain, lang);
        let n = ids.len() as i64;
        let mask = vec![1f32; ids.len()];
        let (flat, deep) = ([1, n], [1, 1, n]);
        let text = || (c"text_ids", &flat[..], Data::Longs(&ids));
        let long = || (c"text_mask", &deep[..], Data::Floats(&mask));
        let sound = || {
            let data = Data::Floats(&style.sound);
            (c"style_ttl", &style.sound_shape[..], data)
        };
        let pace = Data::Floats(&style.pace);
        let pace = (c"style_dp", &style.pace_shape[..], pace);
        let seconds = self
            .pace
            .run(runtime, &[text(), pace, long()], c"duration")?;
        let seconds = seconds[0] / SPEED;
        if !seconds.is_finite() || seconds <= 0. {
            return Err(format!("duration {seconds}"));
        }
        let (steps, samples) = self.shape.room(seconds.min(LONGEST));
        let means = self
            .meaning
            .run(runtime, &[text(), sound(), long()], c"text_emb")?;
        let means_shape = [1, means.len() as i64 / n, n];
        let wide = self.shape.wide;
        let mut now: Vec<f32> = (0..wide * steps).map(|_| noise.next()).collect();
        let now_shape = [1, wide as i64, steps as i64];
        let (open, open_shape) = (vec![1f32; steps], [1, 1, steps as i64]);
        for step in 0..STEPS {
            let (at, all) = ([step as f32], [STEPS as f32]);
            let inputs = [
                (c"noisy_latent", &now_shape[..], Data::Floats(&now)),
                (c"text_emb", &means_shape[..], Data::Floats(&means)),
                sound(),
                long(),
                (c"latent_mask", &open_shape[..], Data::Floats(&open)),
                (c"current_step", &[1][..], Data::Floats(&at)),
                (c"total_step", &[1][..], Data::Floats(&all)),
            ];
            let next = self.flow.run(runtime, &inputs, c"denoised_latent")?;
            if next.len() != now.len() {
                return Err("denoised_latent".into());
            }
            now = next
        }
        let latent = (c"latent", &now_shape[..], Data::Floats(&now));
        let mut wave = self.voice.run(runtime, &[latent], c"wav_tts")?;
        // Lo que sobra hasta completar el último paso es silencio.
        wave.truncate(samples);
        if wave.iter().any(|v| !v.is_finite()) {
            return Err("wav_tts".into());
        }
        Ok(wave)
    }
}
#[test]
fn a_style_has_its_shape() {
    let one = |dims: &str| {
        let text = format!(
            r#"{{"style_ttl": {{"data": [[[1, 2], [3, 4]]], "dims": {dims}}},
                "style_dp": {{"data": [[[0.5]]], "dims": [1, 1, 1]}}}}"#
        );
        Style::read(&text)
    };
    let own = one("[1, 2, 2]").unwrap();
    assert_eq!((own.sound, own.pace), (vec![1., 2., 3., 4.], vec![0.5]));
    assert!(one("[1, 2, 3]").is_none() && Style::read("{}").is_none());
    let text = r#"{"ae": {"sample_rate": 44100, "base_chunk_size": 512},
        "ttl": {"latent_dim": 24, "chunk_compress_factor": 6}}"#;
    let shape = Shape::read(text).unwrap();
    assert_eq!((shape.chunk, shape.wide), (3072, 144));
    assert_eq!(shape.room(1.), (15, 44100));
    assert!(Shape::read("{}").is_none());
}
#[test]
fn the_noise_is_always_the_same() {
    let take = |seed| {
        let mut n = Noise::new(seed);
        (0..20_000).map(|_| n.next()).collect::<Vec<_>>()
    };
    let all = take(7);
    assert!(all == take(7) && all != take(8));
    let mean = all.iter().sum::<f32>() / 2e4;
    let wide = all.iter().map(|v| v * v).sum::<f32>() / 2e4;
    assert!(
        mean.abs() < 0.03 && (wide - 1.).abs() < 0.04,
        "{mean} {wide}"
    );
}
