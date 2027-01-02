//! Quién contesta: una voz de Windows o una natural, que se baja aparte. Acá se elige, se oye un
//! ejemplo, se baja, se mide en este equipo y se borra.
use super::{
    mouth,
    natural::{
        self,
        pack::{self, Pace},
    },
    Getting, Phase,
};
use crate::{shell, Ui};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Get,
    Quit,
    Forget,
    /// Medir cuánto demora este equipo.
    Pace,
    /// La licencia, con los usos que prohíbe, y lo que le falta a Windows.
    Terms,
    Needs,
}
/// Una voz de la lista.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tone {
    /// Como se anota en `mind.tone`.
    pub key: String,
    pub name: String,
    pub natural: bool,
}
/// Lo que muestran los ajustes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub list: Vec<Tone>,
    pub now: Option<usize>,
    /// La que está diciendo su ejemplo.
    pub trying: Option<usize>,
    pub ready: bool,
    pub getting: Option<f32>,
    /// Lo que quedó de una descarga sin terminar.
    pub kept: u64,
    pub lacks: bool,
    pub pacing: bool,
    pub pace: Option<Pace>,
    pub fault: Option<String>,
}
#[derive(Default)]
pub struct Choice {
    getting: Option<Getting>,
    part: f32,
    fault: Option<String>,
    pacing: bool,
    trying: Option<String>,
    /// La natural falló: hasta que se vuelva a elegir, contesta la de Windows.
    broken: bool,
    /// De dónde se baja. Solo lo cambian las pruebas.
    pub source: pack::Source,
}
impl Choice {
    /// Lo que se dice no es un ejemplo.
    pub(super) fn trying(&mut self, key: Option<String>) {
        self.trying = key
    }
    pub(super) fn sampling(&self) -> bool {
        self.trying.is_some()
    }
    /// Algo que se perdería al cerrar VEIL.
    pub fn busy(&self) -> bool {
        self.getting.is_some() || self.pacing
    }
}
/// Las de Windows en ese idioma y, si están, las naturales, que hablan todos.
fn list(windows: &[mouth::Tone], lang: &str, ready: bool) -> Vec<Tone> {
    let own = windows.iter().filter(|t| t.lang == lang);
    let own = own.map(|t| Tone {
        key: t.name.clone(),
        name: format!("{} (Windows)", t.name),
        natural: false,
    });
    let more = natural::STYLES.iter().filter(|_| ready).map(|s| Tone {
        key: natural::key(s),
        name: natural::name(s),
        natural: true,
    });
    own.chain(more).collect()
}
/// La que va a hablar: la elegida o, si no está, la primera de Windows.
fn chosen(list: &[Tone], key: &str) -> Option<usize> {
    let own = list.iter().position(|t| t.key == key);
    own.or_else(|| list.iter().position(|t| !t.natural))
}
impl Ui {
    /// Con qué voz se contesta ahora.
    pub(super) fn voice_tone(&self) -> String {
        let own = &self.c.mind.tone;
        if self.voice.choice.broken && natural::style(own).is_some() {
            return String::new();
        }
        own.clone()
    }
    /// La que va a contestar es natural y está en el equipo.
    pub(super) fn voice_natural(&self) -> bool {
        natural::style(&self.voice_tone()).is_some() && pack::ready()
    }
    pub fn voice_view(&self) -> View {
        let (own, lang, ready) = (&self.voice.choice, self.voice_lang(), pack::ready());
        let list = list(&mouth::tones(), lang, ready);
        let trying = own.trying.as_ref();
        let trying = trying.filter(|_| self.voice.show.phase == Phase::Saying);
        View {
            now: chosen(&list, &self.voice_tone()),
            trying: trying.and_then(|k| list.iter().position(|t| t.key == *k)),
            list,
            ready,
            getting: own.getting.as_ref().map(|_| own.part),
            kept: if ready { 0 } else { pack::kept() },
            lacks: pack::lacks(),
            pacing: own.pacing,
            pace: Pace::read().filter(|_| ready),
            fault: own.fault.clone(),
        }
    }
    fn voice_at(&mut self, i: usize) -> Option<Tone> {
        let tone = self.panel.web.voices.list.get(i).cloned()?;
        if tone.natural {
            // La persona la pidió de nuevo: se vuelve a probar.
            (self.voice.choice.broken, self.voice.choice.fault) = (false, None)
        }
        Some(tone)
    }
    pub(super) fn voice_pick(&mut self, i: usize) {
        if let Some(t) = self.voice_at(i) {
            let mut c = self.c.clone();
            c.mind.tone = t.key;
            self.save(c);
            self.voice_changed()
        }
    }
    /// Un ejemplo de una voz, sin elegirla. Otra vez, la calla.
    pub(super) fn voice_sample(&mut self, i: usize) {
        let Some(t) = self.voice_at(i) else { return };
        let same = self.voice.choice.trying.as_ref() == Some(&t.key);
        if self.voice.show.phase == Phase::Saying && same {
            return self.voice_hush();
        }
        let text = match self.voice_lang() {
            "es" => "Hola, soy tu asistente. Así suena mi voz.",
            "it" => "Ciao, sono il tuo assistente. Questa è la mia voce.",
            "pt" => "Olá, sou o seu assistente. Esta é a minha voz.",
            _ => "Hi, I’m your assistant. This is how I sound.",
        };
        self.voice.choice.trying(Some(t.key.clone()));
        self.voice_say_as(text, false, &t.key)
    }
    /// La natural no pudo, y siguió la de Windows. Se dice una sola vez.
    pub(super) fn voice_note(&mut self, why: &str) {
        let own = &mut self.voice.choice;
        if std::mem::replace(&mut own.broken, true) {
            return;
        }
        let text = if pack::lacks() {
            tr!("La voz natural necesita Microsoft Visual C++, que no está en este equipo. Contesta la de Windows").to_owned()
        } else {
            say!(
                "La voz natural no anduvo y contesta la de Windows ({why})",
                "The natural voice didn’t work, so the Windows one answers ({why})"
            )
        };
        own.fault = Some(text.clone());
        self.panel.talk.status = text;
        self.voice_changed()
    }
    pub(super) fn natural_do(&mut self, what: Do) {
        match what {
            Do::Get => self.natural_get(),
            Do::Quit => self.natural_quit(),
            Do::Forget => self.natural_forget(),
            Do::Pace => self.natural_pace(),
            Do::Terms => shell::launch(pack::TERMS),
            Do::Needs => shell::launch(pack::NEEDS),
        }
    }
    /// Las baja, porque la persona lo pidió. Lo que haya de otra vez se aprovecha.
    fn natural_get(&mut self) {
        if self.voice.choice.getting.is_some() || pack::ready() {
            return;
        }
        let from = self.voice.choice.source.clone();
        let get = Getting::start(self.dock as isize, pack::BYTES, move |halt, got| {
            pack::get(&from, halt, got)
        });
        let own = &mut self.voice.choice;
        (own.getting, own.part, own.fault) = (Some(get), 0., None);
        self.voice_changed()
    }
    /// Deja de bajar. Lo que ya llegó queda, para seguir otro día o borrarlo.
    pub(super) fn natural_quit(&mut self) {
        if let Some(g) = self.voice.choice.getting.take() {
            g.halt.raise();
            self.voice_changed()
        }
    }
    pub(super) fn natural_got(&mut self) {
        let own = &mut self.voice.choice;
        let Some(g) = &own.getting else { return };
        match g.now(pack::BYTES) {
            Err(part) if part == own.part => return,
            Err(part) => own.part = part,
            Ok(end) => {
                own.getting = None;
                match end {
                    Err(why) => own.fault = Some(why),
                    Ok(()) => {
                        own.broken = false;
                        self.natural_pace()
                    }
                }
            }
        }
        self.voice_changed()
    }
    /// Prepara una frase sin que suene y anota cuánto demora.
    fn natural_pace(&mut self) {
        if self.voice.choice.pacing || !pack::ready() {
            return;
        }
        let ok = self.voice_order(json!({"do": "pace"}));
        let own = &mut self.voice.choice;
        own.pacing = ok;
        own.fault = (!ok).then(|| tr!("No se pudo medir en este equipo").into());
        self.voice_changed()
    }
    pub(super) fn natural_paced(&mut self, v: &Value) {
        let own = &mut self.voice.choice;
        own.pacing = false;
        let get = |k: &str| v[k].as_f64().filter(|n| *n > 0.);
        if let (Some(ratio), Some(load), Some(memory)) = (get("ratio"), get("load"), get("memory"))
        {
            let pace = Pace {
                ratio: ratio as f32,
                load: load as f32,
                memory: memory as u64,
            };
            return pace.save();
        }
        let why = v["fault"].as_str().unwrap_or("veil.exe");
        own.fault = Some(say!(
            "Estas voces no anduvieron en este equipo ({why})",
            "These voices didn’t work on this computer ({why})"
        ))
    }
    /// El otro proceso se fue: si estaba midiendo, no pudo.
    pub(super) fn natural_lost(&mut self) -> bool {
        let pacing = self.voice.choice.pacing;
        if pacing {
            self.natural_paced(&Value::Null)
        }
        pacing
    }
    /// Las saca del equipo, enteras o a medias.
    fn natural_forget(&mut self) {
        self.natural_quit();
        self.voice_hush();
        // El otro proceso las tiene abiertas.
        self.voice.helper = None;
        let own = &mut self.voice.choice;
        (own.pacing, own.broken, own.fault) = (false, false, None);
        // Un hilo que recién se cancela puede tener el archivo un instante más.
        let gone = (0..20).any(|n| {
            if n > 0 {
                std::thread::sleep(std::time::Duration::from_millis(50))
            }
            pack::forget()
        });
        if !gone {
            own.fault = Some(tr!("No se pudieron borrar las voces").into())
        }
        self.voice_changed()
    }
}
#[test]
fn the_list_has_who_can_speak() {
    let one = |name: &str, lang| mouth::Tone {
        name: name.into(),
        lang,
        ..Default::default()
    };
    let all = [one("Zira", "en"), one("Helena", "es"), one("Pablo", "es")];
    let keys = |lang, ready| {
        let list = list(&all, lang, ready);
        list.into_iter().map(|t| t.key).collect::<Vec<_>>()
    };
    assert_eq!(keys("es", false), ["Helena", "Pablo"]);
    assert_eq!(keys("it", true).len(), 10);
    assert_eq!(keys("es", true)[2], "natural:F1");
    let own = list(&all, "es", true);
    assert_eq!(chosen(&own, "Pablo"), Some(1));
    assert_eq!(chosen(&own, "natural:M5"), Some(11));
    // Sin elegir, o con las naturales borradas, habla la primera de Windows.
    assert_eq!(chosen(&own, ""), Some(0));
    assert_eq!(chosen(&list(&all, "es", false), "natural:M5"), Some(0));
    assert_eq!(chosen(&list(&all, "it", true), ""), None);
}
