//! El micrófono elegido en Windows, de a décimas de segundo y como lo pide el reconocedor: 16 kHz y
//! un canal. Lo que se oye queda en memoria y se descarta: nunca toca el disco.
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows::{
    core::Result,
    Win32::{
        Foundation::{ERROR_NOT_FOUND, E_ACCESSDENIED},
        Media::Audio::*,
        System::Com::*,
    },
};

pub const RATE: usize = 16_000;
/// Muestras de una décima de segundo.
pub const PIECE: usize = RATE / 10;
const FLOAT: u16 = 3;
/// Un micrófono que no entrega ni silencio no anda: los límites de una pregunta se cuentan en sonido.
const MUTE: Duration = Duration::from_secs(3);

/// Por qué no se pudo oír, con el nombre que viaja a VEIL.
pub fn why(e: &windows::core::Error) -> &'static str {
    if e.code() == E_ACCESSDENIED {
        "denied"
    } else if e.code() == ERROR_NOT_FOUND.to_hresult() {
        "none"
    } else {
        "mic"
    }
}
/// Entrega lo que se oye hasta que `stop` se encienda o `send` diga que no.
pub fn hear(stop: &AtomicBool, send: &mut dyn FnMut(Vec<f32>) -> bool) -> Result<()> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = all.GetDefaultAudioEndpoint(eCapture, eConsole)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let format = WAVEFORMATEX {
            wFormatTag: FLOAT,
            nChannels: 1,
            nSamplesPerSec: RATE as u32,
            nAvgBytesPerSec: RATE as u32 * 4,
            nBlockAlign: 4,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        // Windows convierte lo que dé el micrófono a esa forma.
        let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 5_000_000, 0, &format, None)?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut heard: Vec<f32> = Vec::with_capacity(PIECE * 2);
        let mut last = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(20));
            if last.elapsed() > MUTE {
                return Err(AUDCLNT_E_ENDPOINT_CREATE_FAILED.into());
            }
            while capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let n = frames as usize;
                if data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    heard.resize(heard.len() + n, 0.)
                } else {
                    heard.extend_from_slice(std::slice::from_raw_parts(data.cast::<f32>(), n))
                }
                capture.ReleaseBuffer(frames)?;
                last = Instant::now()
            }
            while heard.len() >= PIECE {
                let rest = heard.split_off(PIECE);
                if !send(std::mem::replace(&mut heard, rest)) {
                    return client.Stop();
                }
            }
        }
        client.Stop()
    }
}
/// Qué tan fuerte es un pedazo, de 0 a 1: de −52 a −12 decibeles.
pub fn level(sound: &[f32]) -> f32 {
    let sum: f32 = sound.iter().map(|v| v * v).sum();
    let mean = (sum / sound.len().max(1) as f32).sqrt().max(1e-6);
    ((20. * mean.log10() + 52.) / 40.).clamp(0., 1.)
}
/// Un archivo de sonido en lugar del micrófono, a su velocidad, y después silencio.
#[cfg(debug_assertions)]
pub fn played(path: &std::path::Path, stop: &AtomicBool, send: &mut dyn FnMut(Vec<f32>) -> bool) {
    let data = std::fs::read(path).unwrap_or_default();
    let at = data
        .windows(4)
        .position(|w| w == b"data")
        .map_or(0, |i| i + 8);
    let units = data.get(at..).unwrap_or_default().as_chunks::<2>().0;
    let all: Vec<f32> = units
        .iter()
        .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.)
        .collect();
    let mut pieces = all.chunks(PIECE);
    while !stop.load(Ordering::Relaxed) {
        let mut one = pieces.next().unwrap_or_default().to_vec();
        one.resize(PIECE, 0.);
        std::thread::sleep(Duration::from_millis(100));
        if !send(one) {
            return;
        }
    }
}
#[test]
fn loudness_goes_from_silence_to_a_shout() {
    assert_eq!(level(&[0.; 100]), 0.);
    assert_eq!(level(&[]), 0.);
    assert_eq!(level(&[0.9; 100]), 1.);
    let calm = level(&[0.03; 100]);
    assert!((0.4..0.7).contains(&calm), "{calm}");
}
