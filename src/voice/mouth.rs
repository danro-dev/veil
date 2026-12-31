//! La voz de Windows, sin bajar nada: las que ya trae para cada idioma, también las del Narrador.
#[cfg(debug_assertions)]
use std::path::Path;
use std::ptr::null_mut;
use windows::{
    core::{interface, IUnknown, IUnknown_Vtbl, Result, GUID, HRESULT, PCWSTR},
    Win32::System::Com::{CoCreateInstance, CLSCTX_ALL},
};
use windows_sys::Win32::System::Registry::*;

const VOICE: GUID = GUID::from_u128(0x96749377_3391_11d2_9ee3_00c04f797396);
const TOKEN: GUID = GUID::from_u128(0xef411752_3736_4cb4_9c8c_8ef4ccb58efe);
/// No espera, calla lo anterior y no busca etiquetas: el texto se dice como está.
const HOW: u32 = 1 | 2 | 16;
/// Donde Windows anota sus voces: primero las nuevas.
const PLACES: [&str; 2] = [
    r"SOFTWARE\Microsoft\Speech_OneCore\Voices\Tokens",
    r"SOFTWARE\Microsoft\Speech\Voices\Tokens",
];

/// De la tabla de Windows solo se usan algunas; las demás ocupan su lugar.
#[interface("6c44df74-72b9-4992-a1ec-ef996e0422d4")]
unsafe trait ISpVoice: IUnknown {
    unsafe fn set_sink(&self) -> HRESULT;
    unsafe fn set_window(&self) -> HRESULT;
    unsafe fn set_callback(&self) -> HRESULT;
    unsafe fn set_callback_to(&self) -> HRESULT;
    unsafe fn set_event(&self) -> HRESULT;
    unsafe fn wait_event(&self) -> HRESULT;
    unsafe fn event(&self) -> HRESULT;
    unsafe fn interest(&self) -> HRESULT;
    unsafe fn events(&self) -> HRESULT;
    unsafe fn info(&self) -> HRESULT;
    unsafe fn set_output(&self, to: *mut std::ffi::c_void, changes: i32) -> HRESULT;
    unsafe fn output_token(&self) -> HRESULT;
    unsafe fn output(&self) -> HRESULT;
    unsafe fn pause(&self) -> HRESULT;
    unsafe fn resume(&self) -> HRESULT;
    unsafe fn set_voice(&self, token: *mut std::ffi::c_void) -> HRESULT;
    unsafe fn voice(&self) -> HRESULT;
    unsafe fn speak(&self, text: PCWSTR, how: u32, number: *mut u32) -> HRESULT;
    unsafe fn speak_stream(&self) -> HRESULT;
    unsafe fn status(&self) -> HRESULT;
    unsafe fn skip(&self) -> HRESULT;
    unsafe fn set_priority(&self) -> HRESULT;
    unsafe fn priority(&self) -> HRESULT;
    unsafe fn set_alert(&self) -> HRESULT;
    unsafe fn alert(&self) -> HRESULT;
    unsafe fn set_rate(&self, rate: i32) -> HRESULT;
    unsafe fn rate(&self) -> HRESULT;
    unsafe fn set_volume(&self, volume: u16) -> HRESULT;
    unsafe fn volume(&self) -> HRESULT;
    unsafe fn wait(&self, ms: u32) -> HRESULT;
}
#[interface("14056589-e16c-11d2-bb90-00c04f8ee6c0")]
unsafe trait ISpObjectToken: IUnknown {
    unsafe fn set_data(&self) -> HRESULT;
    unsafe fn data(&self) -> HRESULT;
    unsafe fn set_string(&self) -> HRESULT;
    unsafe fn string(&self) -> HRESULT;
    unsafe fn set_number(&self) -> HRESULT;
    unsafe fn number(&self) -> HRESULT;
    unsafe fn open_key(&self) -> HRESULT;
    unsafe fn create_key(&self) -> HRESULT;
    unsafe fn delete_key(&self) -> HRESULT;
    unsafe fn delete_value(&self) -> HRESULT;
    unsafe fn keys(&self) -> HRESULT;
    unsafe fn values(&self) -> HRESULT;
    unsafe fn set_id(&self, category: PCWSTR, id: PCWSTR, create: i32) -> HRESULT;
}
/// Una voz de Windows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tone {
    /// Dónde está anotada.
    pub id: String,
    pub name: String,
    /// El idioma, sin el país: «es».
    pub lang: &'static str,
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn read(path: &str, value: &str) -> Option<String> {
    let (mut out, mut size) = ([0u16; 200], 400);
    let ok = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(path).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            out.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (ok == 0).then(|| crate::shell::string(&out))
}
/// El idioma de un número de Windows: «C0A» es español.
fn tongue(code: &str) -> Option<&'static str> {
    let first = code.split(';').next()?;
    let id = u32::from_str_radix(first.trim(), 16).ok()?;
    Some(match id & 0x3ff {
        0x09 => "en",
        0x0a => "es",
        0x10 => "it",
        0x16 => "pt",
        _ => return None,
    })
}
/// Las que hablan alguno de los idiomas que se entienden, sin repetir.
pub fn tones() -> Vec<Tone> {
    let mut out: Vec<Tone> = vec![];
    for place in PLACES {
        for key in crate::island::keys(place) {
            let path = format!(r"{place}\{key}");
            let mine = format!(r"{path}\Attributes");
            let Some(lang) = read(&mine, "Language").as_deref().and_then(tongue) else {
                continue;
            };
            let name = read(&mine, "Name").unwrap_or(key);
            let name = name
                .trim_start_matches("Microsoft ")
                .trim_end_matches(" Desktop");
            if out.iter().any(|t| t.name == name && t.lang == lang) {
                continue;
            }
            out.push(Tone {
                name: name.into(),
                id: format!(r"HKEY_LOCAL_MACHINE\{path}"),
                lang,
            })
        }
    }
    out
}
/// La elegida si habla ese idioma; si no, la primera que lo hable.
pub fn pick<'a>(all: &'a [Tone], name: &str, lang: &str) -> Option<&'a Tone> {
    let mut own = all.iter().filter(|t| t.lang == lang);
    let first = own.clone().next();
    own.find(|t| t.name == name).or(first)
}
pub struct Mouth {
    voice: ISpVoice,
    pub busy: bool,
}
impl Mouth {
    pub fn new() -> Result<Self> {
        let voice = unsafe { CoCreateInstance(&VOICE, None, CLSCTX_ALL)? };
        Ok(Self { voice, busy: false })
    }
    pub fn say(&mut self, text: &str, tone: &Tone) -> Result<()> {
        unsafe {
            let token: ISpObjectToken = CoCreateInstance(&TOKEN, None, CLSCTX_ALL)?;
            let id = wide(&tone.id);
            token.set_id(PCWSTR::null(), PCWSTR(id.as_ptr()), 0).ok()?;
            self.voice
                .set_voice(windows::core::Interface::as_raw(&token))
                .ok()?;
            self.voice.set_rate(1).ok()?;
            let text = wide(text);
            self.voice
                .speak(PCWSTR(text.as_ptr()), HOW, null_mut())
                .ok()?
        }
        self.busy = true;
        Ok(())
    }
    /// Terminó de decirlo.
    pub fn done(&mut self) -> bool {
        // Con lo que sigue hablando, Windows contesta que pasó el tiempo.
        self.busy = self.busy && unsafe { self.voice.wait(0) } != HRESULT(0);
        !self.busy
    }
    pub fn hush(&mut self) {
        if std::mem::take(&mut self.busy) {
            unsafe {
                let _ = self.voice.speak(PCWSTR::null(), HOW, null_mut());
            }
        }
    }
    /// Lo que diga va a un archivo y no a los parlantes.
    #[cfg(debug_assertions)]
    pub fn write_to(&mut self, path: &Path) -> Result<()> {
        use windows::Win32::Media::Audio::WAVEFORMATEX;
        const STREAM: GUID = GUID::from_u128(0x715d9c59_4442_11d2_9605_00c04f8ee628);
        const WAVE: GUID = GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
        let format = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 1,
            nSamplesPerSec: 16_000,
            nAvgBytesPerSec: 32_000,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        unsafe {
            let to: ISpStream = CoCreateInstance(&STREAM, None, CLSCTX_ALL)?;
            let name = wide(&path.to_string_lossy());
            to.bind(PCWSTR(name.as_ptr()), 3, &WAVE, &format, 0).ok()?;
            self.voice
                .set_output(windows::core::Interface::as_raw(&to), 1)
                .ok()
        }
    }
}
#[cfg(debug_assertions)]
#[interface("12e3cca9-7518-44c5-a5e7-ba5a79cb929e")]
unsafe trait ISpStream: IUnknown {
    unsafe fn read(&self) -> HRESULT;
    unsafe fn write(&self) -> HRESULT;
    unsafe fn seek(&self) -> HRESULT;
    unsafe fn set_size(&self) -> HRESULT;
    unsafe fn copy_to(&self) -> HRESULT;
    unsafe fn commit(&self) -> HRESULT;
    unsafe fn revert(&self) -> HRESULT;
    unsafe fn lock(&self) -> HRESULT;
    unsafe fn unlock(&self) -> HRESULT;
    unsafe fn stat(&self) -> HRESULT;
    unsafe fn clone_it(&self) -> HRESULT;
    unsafe fn format(&self) -> HRESULT;
    unsafe fn set_base(&self) -> HRESULT;
    unsafe fn base(&self) -> HRESULT;
    unsafe fn bind(
        &self,
        name: PCWSTR,
        mode: u32,
        kind: *const GUID,
        format: *const windows::Win32::Media::Audio::WAVEFORMATEX,
        events: u64,
    ) -> HRESULT;
}
#[test]
fn a_voice_that_speaks_the_language() {
    let one = |name: &str, lang| Tone {
        name: name.into(),
        lang,
        ..Default::default()
    };
    let all = [one("Zira", "en"), one("Helena", "es"), one("Pablo", "es")];
    let name = |n, l| pick(&all, n, l).map(|t| t.name.as_str());
    assert_eq!(name("Pablo", "es"), Some("Pablo"));
    assert_eq!(name("", "es"), Some("Helena"));
    // La elegida no habla inglés: se usa una que sí.
    assert_eq!(name("Pablo", "en"), Some("Zira"));
    assert_eq!(name("Pablo", "it"), None);
    assert_eq!(tongue("C0A"), Some("es"));
    assert_eq!(tongue("409;9"), Some("en"));
    assert_eq!((tongue("407"), tongue("")), (None, None));
}
