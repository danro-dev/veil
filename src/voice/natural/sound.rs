//! Lo que se va a oír: una fila que llena quien prepara la voz y vacía quien la hace sonar. Callarse
//! corta en el momento, sin esperar a lo que quedaba en la fila.
use std::{
    collections::VecDeque,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use windows::{
    core::Result,
    Win32::{Media::Audio::*, System::Com::*},
};

#[derive(Default)]
struct Held {
    sound: VecDeque<f32>,
    /// No llega nada más.
    full: bool,
    stop: bool,
}
#[derive(Default)]
pub struct Line(Mutex<Held>, Condvar);
impl Line {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn push(&self, sound: &[f32]) {
        self.held().sound.extend(sound);
        self.1.notify_all()
    }
    pub fn close(&self) {
        self.held().full = true;
        self.1.notify_all()
    }
    pub fn stop(&self) {
        let mut own = self.held();
        own.stop = true;
        own.sound.clear();
        drop(own);
        self.1.notify_all()
    }
    pub fn stopped(&self) -> bool {
        self.held().stop
    }
    /// Espera a que haya algo para oír. Devuelve si lo hubo.
    fn first(&self) -> bool {
        let wait = |own: &mut Held| own.sound.is_empty() && !own.full && !own.stop;
        let own = self.1.wait_while(self.held(), wait);
        let own = own.unwrap_or_else(PoisonError::into_inner);
        !own.stop && !own.sound.is_empty()
    }
    /// Hasta `most` muestras, y si ya no queda nada ni va a llegar.
    fn take(&self, most: usize) -> (Vec<f32>, bool) {
        let mut own = self.held();
        let n = most.min(own.sound.len());
        let out = own.sound.drain(..n).collect();
        (out, own.full && own.sound.is_empty())
    }
    /// Descansa un rato, salvo que haya que callarse.
    fn rest(&self, time: Duration) {
        let _ = self
            .1
            .wait_timeout_while(self.held(), time, |own| !own.stop);
    }
}
/// Donde suena.
trait Out {
    /// Muestras que entran ahora, y las que todavía no se oyeron.
    fn room(&mut self) -> Result<usize>;
    fn left(&mut self) -> Result<usize>;
    fn put(&mut self, sound: &[f32]) -> Result<()>;
    /// Calla lo que esté sonando.
    fn cut(&mut self);
}
/// Pasa la fila a donde suena, hasta que se termine o haya que callarse.
fn pour(line: &Line, out: &mut dyn Out, rest: Duration) -> Result<()> {
    while !line.stopped() {
        let room = out.room()?;
        let (sound, over) = line.take(room);
        if !sound.is_empty() {
            out.put(&sound)?
        } else if over && out.left()? == 0 {
            break;
        }
        line.rest(rest)
    }
    out.cut();
    Ok(())
}
/// Los parlantes elegidos en Windows.
struct Speakers {
    client: IAudioClient,
    render: IAudioRenderClient,
    size: usize,
    on: bool,
}
impl Speakers {
    fn open(rate: u32) -> Result<Self> {
        const FLOAT: u16 = 3;
        let format = WAVEFORMATEX {
            wFormatTag: FLOAT,
            nChannels: 1,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * 4,
            nBlockAlign: 4,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = all.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            // Windows la convierte a lo que pidan los parlantes. Un cuarto de segundo de reserva.
            let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 2_500_000, 0, &format, None)?;
            Ok(Self {
                size: client.GetBufferSize()? as usize,
                render: client.GetService()?,
                client,
                on: false,
            })
        }
    }
}
impl Out for Speakers {
    fn room(&mut self) -> Result<usize> {
        Ok(self.size.saturating_sub(self.left()?))
    }
    fn left(&mut self) -> Result<usize> {
        Ok(unsafe { self.client.GetCurrentPadding()? } as usize)
    }
    fn put(&mut self, sound: &[f32]) -> Result<()> {
        unsafe {
            let to = self.render.GetBuffer(sound.len() as u32)?;
            std::slice::from_raw_parts_mut(to.cast::<f32>(), sound.len()).copy_from_slice(sound);
            self.render.ReleaseBuffer(sound.len() as u32, 0)?;
            if !self.on {
                self.client.Start()?;
                self.on = true
            }
        }
        Ok(())
    }
    fn cut(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
/// Hace sonar la fila. No abre los parlantes si no hay nada que oír.
pub fn play(line: &Line, rate: u32) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    if !line.first() {
        return Ok(());
    }
    pour(line, &mut Speakers::open(rate)?, Duration::from_millis(10))
}
/// Una muestra como la pide un archivo de sonido, sin pasarse de los bordes.
#[cfg(any(test, debug_assertions))]
fn sample(v: f32) -> i16 {
    (v.clamp(-1., 1.) * 32767.).round() as i16
}
/// Un `.wav` de un canal.
#[cfg(any(test, debug_assertions))]
pub fn wav(sound: &[f32], rate: u32) -> Vec<u8> {
    let size = sound.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    let mut four = |tag: &[u8; 4], n: u32| {
        out.extend_from_slice(tag);
        out.extend_from_slice(&n.to_le_bytes())
    };
    four(b"RIFF", 36 + size);
    four(b"WAVE", u32::from_le_bytes(*b"fmt "));
    // Cuántos bytes describen la forma, y la forma: números enteros y un canal.
    four(&16u32.to_le_bytes(), 1 | 1 << 16);
    four(&rate.to_le_bytes(), rate * 2);
    four(
        &(2u32 | 16 << 16).to_le_bytes(),
        u32::from_le_bytes(*b"data"),
    );
    out.extend_from_slice(&size.to_le_bytes());
    for v in sound {
        out.extend_from_slice(&sample(*v).to_le_bytes())
    }
    out
}
/// En las pruebas, la fila va a un archivo y no a los parlantes.
#[cfg(debug_assertions)]
pub fn keep(line: &Line, rate: u32, file: &std::path::Path) -> Result<()> {
    struct All(Vec<f32>);
    impl Out for All {
        fn room(&mut self) -> Result<usize> {
            Ok(1 << 20)
        }
        fn left(&mut self) -> Result<usize> {
            Ok(0)
        }
        fn put(&mut self, sound: &[f32]) -> Result<()> {
            self.0.extend_from_slice(sound);
            Ok(())
        }
        fn cut(&mut self) {}
    }
    let mut all = All(vec![]);
    if line.first() {
        pour(line, &mut all, Duration::from_millis(5))?;
        std::fs::write(file, wav(&all.0, rate))?
    }
    Ok(())
}
#[cfg(test)]
mod test {
    use super::*;
    use std::{sync::Arc, time::Instant};

    /// Unos parlantes que solo cuentan, a la velocidad que les digan.
    struct Fake {
        held: usize,
        by: usize,
        heard: Vec<f32>,
        cut: bool,
    }
    impl Out for Fake {
        fn room(&mut self) -> Result<usize> {
            self.held = self.held.saturating_sub(self.by);
            Ok(100 - self.held)
        }
        fn left(&mut self) -> Result<usize> {
            Ok(self.held)
        }
        fn put(&mut self, sound: &[f32]) -> Result<()> {
            assert!(self.held + sound.len() <= 100, "no entraba");
            self.held += sound.len();
            self.heard.extend_from_slice(sound);
            Ok(())
        }
        fn cut(&mut self) {
            self.cut = true
        }
    }
    fn fake(by: usize) -> Fake {
        Fake {
            held: 0,
            by,
            heard: vec![],
            cut: false,
        }
    }
    #[test]
    fn everything_is_heard_in_order() {
        let line = Arc::new(Line::default());
        let all: Vec<f32> = (0..1000).map(|n| n as f32).collect();
        let (own, sound) = (line.clone(), all.clone());
        let work = std::thread::spawn(move || {
            for part in sound.chunks(250) {
                std::thread::sleep(Duration::from_millis(4));
                own.push(part)
            }
            own.close()
        });
        assert!(line.first());
        let mut out = fake(40);
        pour(&line, &mut out, Duration::from_millis(1)).unwrap();
        work.join().unwrap();
        assert!(out.heard == all && out.held == 0 && out.cut);
        // Sin nada que oír no hace falta abrir los parlantes.
        let line = Line::default();
        line.close();
        assert!(!line.first())
    }
    #[test]
    fn hushing_is_immediate() {
        let line = Arc::new(Line::default());
        line.push(&vec![0.5; 44_100 * 30]);
        let own = line.clone();
        let work = std::thread::spawn(move || {
            let mut out = fake(1);
            pour(&own, &mut out, Duration::from_secs(5)).unwrap();
            out
        });
        std::thread::sleep(Duration::from_millis(40));
        let start = Instant::now();
        line.stop();
        let out = work.join().unwrap();
        // Son 30 s de sonido: lo que se mide es que no espera a terminarlo.
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(out.cut && out.heard.len() <= 200 && line.stopped());
        // También si todavía no había empezado a sonar.
        let line = Arc::new(Line::default());
        let own = line.clone();
        let work = std::thread::spawn(move || own.first());
        line.stop();
        assert!(!work.join().unwrap())
    }
    #[test]
    fn a_sound_file_says_what_it_has() {
        let data = wav(&[0., 1., -1., 2., 0.5], 44_100);
        assert_eq!(data.len(), 44 + 10);
        assert_eq!((&data[..4], &data[8..16]), (&b"RIFF"[..], &b"WAVEfmt "[..]));
        let four = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        let two = |i: usize| i16::from_le_bytes(data[i..i + 2].try_into().unwrap());
        assert_eq!((four(4), four(16), four(40)), (46, 16, 10));
        assert_eq!((two(20), two(22), two(32), two(34)), (1, 1, 2, 16));
        assert_eq!((four(24), four(28)), (44_100, 88_200));
        assert_eq!(&data[36..40], b"data");
        let all: Vec<_> = (0..5).map(|n| two(44 + 2 * n)).collect();
        assert_eq!(all, [0, 32767, -32767, 32767, 16384])
    }
}
