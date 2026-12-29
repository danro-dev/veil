//! Ritmo de lo que suena, para las escenas con ese permiso. Calcula 32 bandas y descarta el audio.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::Sender,
    Arc,
};
use windows::{
    core::Result,
    Win32::{Media::Audio::*, System::Com::*},
};

pub const BANDS: usize = 32;
const SIZE: usize = 2048;

/// Transformada rápida en el lugar. `re` e `im` miden una potencia de dos.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j)
        }
    }
    let mut len = 2;
    while len <= n {
        let step = -2. * std::f32::consts::PI / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (step * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y
            }
        }
        len *= 2
    }
}
/// Bandas de 0 a 1, repartidas como oye el oído entre 40 Hz y 16 kHz.
pub fn bands(sound: &[f32], rate: f32) -> [f32; BANDS] {
    let n = sound.len();
    let mut re: Vec<f32> = sound
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let turn = 2. * std::f32::consts::PI * i as f32 / n as f32;
            v * (0.5 - 0.5 * turn.cos())
        })
        .collect();
    let mut im = vec![0.; n];
    fft(&mut re, &mut im);
    let edge = |i: usize| 40. * 400f32.powf(i as f32 / BANDS as f32) * n as f32 / rate;
    std::array::from_fn(|i| {
        let from = (edge(i) as usize).clamp(1, n / 2 - 1);
        let to = (edge(i + 1) as usize).clamp(from + 1, n / 2);
        let top = (from..to)
            .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt() * 4. / n as f32)
            .fold(0., f32::max);
        // De −60 a 0 decibeles.
        (1. + 20. * top.max(1e-6).log10() / 60.).clamp(0., 1.)
    })
}
fn listen(send: &Sender<[f32; BANDS]>, wake: &dyn Fn(), stop: &AtomicBool) -> Result<()> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = all.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let format = client.GetMixFormat()?;
        let (rate, channels, bits) = (
            (*format).nSamplesPerSec as f32,
            (*format).nChannels as usize,
            (*format).wBitsPerSample,
        );
        let started = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            1_000_000,
            0,
            format,
            None,
        );
        CoTaskMemFree(Some(format.cast()));
        started?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut heard = vec![0f32; SIZE];
        let mut quiet = false;
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(33));
            let mut fresh = false;
            while capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                // El motor de audio de Windows mezcla en coma flotante de 32 bits.
                if bits == 32 && flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 {
                    let all =
                        std::slice::from_raw_parts(data.cast::<f32>(), frames as usize * channels);
                    heard.extend(
                        all.chunks_exact(channels)
                            .map(|c| c.iter().sum::<f32>() / channels as f32),
                    );
                    fresh = true
                }
                capture.ReleaseBuffer(frames)?
            }
            if !fresh {
                // Un solo aviso de silencio: después no hay nada que contar.
                if !quiet {
                    quiet = true;
                    heard.fill(0.);
                    let _ = send.send([0.; BANDS]);
                    wake()
                }
                continue;
            }
            quiet = false;
            heard.drain(..heard.len() - SIZE);
            if send.send(bands(&heard, rate)).is_err() {
                break;
            }
            wake()
        }
        client.Stop()
    }
}
/// Escucha en su hilo hasta que `stop` se encienda. Si cambia la salida, vuelve a empezar.
pub fn start(send: Sender<[f32; BANDS]>, wake: impl Fn() + Send + 'static, stop: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        while !stop.load(Ordering::Relaxed) {
            if listen(&send, &wake, &stop).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(2))
        }
    });
}
#[test]
fn a_tone_lights_its_band() {
    let rate = 48000.;
    let tone = |hz: f32| -> Vec<f32> {
        (0..SIZE)
            .map(|i| (2. * std::f32::consts::PI * hz * i as f32 / rate).sin())
            .collect()
    };
    let top = |b: [f32; BANDS]| (0..BANDS).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
    let mut last = 0;
    for hz in [120., 440., 2000., 9000.] {
        let b = bands(&tone(hz), rate);
        let i = top(b);
        assert!(i > last && b[i] > 0.9, "{hz}: {i} {}", b[i]);
        last = i
    }
    assert_eq!(bands(&vec![0.; SIZE], rate), [0.; BANDS]);
}
