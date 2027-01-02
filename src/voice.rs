//! Hablarle al asistente. El micrófono se abre solo con un botón o un atajo, mientras se ve en
//! pantalla que escucha, y se entiende en este equipo: ningún audio sale ni se guarda. El trabajo lo
//! hace otro proceso, que se va cuando no hace falta.
pub mod choose;
pub mod helper;
mod mic;
pub mod mouth;
pub mod natural;
pub mod pack;
use crate::{
    events,
    island::Tab,
    mind::{self, mark},
    net::Halt,
    panel::Page,
    shell, Ui,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{channel, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};

/// Sin una ventana negra.
const NO_WINDOW: u32 = 0x0800_0000;
/// Letras que se dicen de una respuesta: más es para leer.
const ALOUD: usize = 1200;
pub const MIC: &str = "\u{e720}";
pub const HUSH: &str = "\u{e74f}";
pub const SPEAKER: &str = "\u{e767}";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    /// Empieza a escuchar, o manda lo dicho.
    Talk,
    /// Deja de escuchar o de hablar.
    Hush,
    /// El reconocedor: bajarlo, dejar de bajarlo y borrarlo.
    Get,
    Quit,
    Forget,
    /// Lee la respuesta de esa vuelta.
    Read(usize),
    /// Elegir una voz de la lista, y oír un ejemplo.
    Pick(usize),
    Sample(usize),
    /// Las que se bajan aparte.
    Natural(choose::Do),
    /// En Windows: el permiso del micrófono y las voces.
    Mic,
    Tones,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Off,
    /// El micrófono ya oye, pero todavía se carga lo que entiende.
    Waking,
    Hearing,
    Saying,
}
/// Lo que se muestra.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Show {
    pub phase: Phase,
    /// Lo que se va entendiendo.
    pub text: String,
    /// Qué tan fuerte se oye, de 0 a 1.
    pub level: f32,
    /// Falta bajar el reconocedor y la persona quiso hablar.
    pub offer: bool,
    /// Cuánto bajó, de 0 a 1.
    pub getting: Option<f32>,
    pub fault: Option<String>,
    /// Con qué se arregla.
    pub fix: Option<Do>,
}
impl Show {
    pub fn hearing(&self) -> bool {
        matches!(self.phase, Phase::Waking | Phase::Hearing)
    }
    /// Lo último que se dijo, si entero no entra.
    pub fn last(&self, most: usize) -> String {
        let extra = self.text.chars().count().saturating_sub(most);
        if extra == 0 {
            return self.text.clone();
        }
        let tail: String = self.text.chars().skip(extra).collect();
        // Desde una palabra entera.
        let tail = tail.split_once(' ').map_or(tail.as_str(), |t| t.1);
        format!("…{tail}")
    }
    /// Ocupa el lugar donde se escribe.
    pub fn big(&self) -> bool {
        self.hearing() || self.offer || self.fault.is_some()
    }
}
/// El otro proceso y su charla. Al soltarlo se termina: el micrófono no puede quedar abierto.
struct Helper {
    child: Child,
    to: ChildStdin,
    heard: Receiver<Value>,
}
impl Helper {
    fn start(dock: isize) -> std::io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--escuchar")
            .arg(if crate::paths::isolated() {
                "--aislado"
            } else {
                "--datos"
            })
            .arg(crate::paths::root())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(NO_WINDOW)
            .spawn()?;
        let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(std::io::ErrorKind::BrokenPipe.into());
        };
        let (tx, heard) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str(&line) else {
                    continue;
                };
                if tx.send(v).is_err() {
                    return;
                }
                events::ready(dock)
            }
            drop(tx);
            events::ready(dock)
        });
        Ok(Self { child, to, heard })
    }
    fn order(&mut self, v: &Value) -> bool {
        writeln!(self.to, "{v}")
            .and_then(|_| self.to.flush())
            .is_ok()
    }
}
impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
struct Getting {
    halt: Halt,
    got: Arc<AtomicU64>,
    end: Receiver<Result<(), String>>,
}
impl Getting {
    /// Baja en otro hilo `all` bytes, y avisa cada tanto cuánto va.
    fn start(
        dock: isize,
        all: u64,
        work: impl FnOnce(&Halt, &AtomicU64) -> Result<(), String> + Send + 'static,
    ) -> Self {
        let (tx, end) = channel();
        let (halt, got) = (Halt::default(), Arc::new(AtomicU64::new(0)));
        let (stop, count) = (halt.clone(), got.clone());
        std::thread::spawn(move || {
            let _ = tx.send(work(&stop, &count));
            events::ready(dock)
        });
        // Quien baja no sabe de ventanas: otro hilo avisa cuánto va.
        let (count, stop) = (got.clone(), halt.clone());
        std::thread::spawn(move || {
            while count.load(Ordering::Relaxed) < all && !stop.rest(Duration::from_millis(250)) {
                events::ready(dock)
            }
        });
        Self { halt, got, end }
    }
    /// Cómo terminó o, si todavía no, cuánto va de 0 a 1.
    fn now(&self, all: u64) -> Result<Result<(), String>, f32> {
        let end = match self.end.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Disconnected) => Err(tr!("No se pudo bajar").into()),
            Err(TryRecvError::Empty) => {
                let part = self.got.load(Ordering::Relaxed) as f32 / all as f32;
                return Err((part * 100.).floor() / 100.);
            }
        };
        // El que avisaba cuánto va ya no hace falta.
        self.halt.raise();
        Ok(end)
    }
}
#[derive(Default)]
pub struct State {
    pub show: Show,
    helper: Option<Helper>,
    /// El pedido en curso. Lo que llegue de otro es de algo que ya se canceló.
    id: u64,
    getting: Option<Getting>,
    pub choice: choose::Choice,
    /// Lo que dice una voz natural, por si se cae en el medio.
    saying: Option<(String, bool)>,
    /// La última pregunta se dijo en voz alta: la respuesta también, si así se eligió.
    pub asked: bool,
    /// Se vuelve a escuchar al terminar de hablar.
    again: bool,
    /// Hasta cuándo se deja a la vista la respuesta de algo que se preguntó hablando.
    until: Option<Instant>,
    /// En las pruebas, lo que se oye y donde se dice.
    #[cfg(debug_assertions)]
    pub play: Option<std::path::PathBuf>,
    #[cfg(debug_assertions)]
    pub record: Option<std::path::PathBuf>,
    /// Cuántas cosas se dijeron: cada una va a su archivo.
    #[cfg(debug_assertions)]
    pub count: usize,
}
/// «Sí» o «no», y nada más que eso: cualquier otra cosa no acepta nada.
pub fn verdict(text: &str) -> Option<bool> {
    let text = crate::rank::fold(text);
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|w| !w.is_empty()).collect();
    const YES: [&str; 22] = [
        "si",
        "dale",
        "ok",
        "okay",
        "claro",
        "bueno",
        "listo",
        "acepto",
        "permitir",
        "permitilo",
        "confirmo",
        "hacelo",
        "hazlo",
        "yes",
        "yeah",
        "yep",
        "sure",
        "allow",
        "accept",
        "sim",
        "certo",
        "va",
    ];
    const NO: [&str; 9] = [
        "no", "nope", "cancelar", "cancela", "cancel", "nao", "deja", "dejalo", "stop",
    ];
    // Lo que acompaña sin cambiar lo que se dice.
    const SOFT: [&str; 8] = [
        "por", "favor", "gracias", "please", "thanks", "do", "it", "bien",
    ];
    if words.is_empty() || words.len() > 4 {
        return None;
    }
    let all = |set: &[&str]| words.iter().all(|w| set.contains(w) || SOFT.contains(w));
    let any = |set: &[&str]| words.iter().any(|w| set.contains(w));
    match (all(&YES) && any(&YES), all(&NO) && any(&NO)) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    }
}
/// En qué idioma está un texto, por sus palabras más comunes. Sin una señal clara, `usual`.
pub fn tongue(text: &str, usual: &'static str) -> &'static str {
    const COMMON: [(&str, &[&str]); 4] = [
        (
            "en",
            &[
                "the", "and", "you", "is", "of", "to", "your", "it", "for", "with", "are",
            ],
        ),
        (
            "es",
            &[
                "el", "los", "las", "y", "que", "una", "tu", "con", "para", "es", "está",
            ],
        ),
        (
            "it",
            &[
                "il", "gli", "e", "che", "una", "tuo", "con", "per", "è", "sono", "di",
            ],
        ),
        (
            "pt",
            &[
                "o", "os", "as", "e", "que", "uma", "seu", "com", "para", "é", "não",
            ],
        ),
    ];
    let text = text.to_lowercase();
    let words: Vec<_> = text.split(|c: char| !c.is_alphanumeric()).collect();
    let score = |set: &[&str]| words.iter().filter(|w| set.contains(w)).count();
    let own = COMMON
        .iter()
        .find(|c| c.0 == usual)
        .map_or(0, |c| score(c.1));
    let best = COMMON.iter().map(|c| (score(c.1), c.0)).max_by_key(|s| s.0);
    best.filter(|b| b.0 > own + 1).map_or(usual, |b| b.1)
}
/// Sin los números de las fuentes, «[1]», que tampoco se dicen.
fn unnumbered(text: &str) -> String {
    let mut out = String::new();
    let (mut rest, mut gone) = (text, false);
    while let Some(at) = rest.find('[') {
        let (before, own) = rest.split_at(at);
        out += before;
        let n = own[1..].bytes().take_while(u8::is_ascii_digit).count();
        // Pegado a una palabra es otra cosa, «lista[1]», salvo que siga a otro: «[1][2]».
        let apart = !out.ends_with(char::is_alphanumeric) || gone && at == 0;
        gone = false;
        if apart && (1..=2).contains(&n) && own[1 + n..].starts_with(']') {
            out.truncate(out.trim_end().len());
            rest = &own[n + 2..];
            gone = true
        } else {
            out.push('[');
            rest = &own[1..]
        }
    }
    out + rest
}
/// Una respuesta como se dice: sin marcas, sin direcciones y sin leer código.
pub fn spoken(answer: &str) -> String {
    let doc = mark::read(answer);
    // En pantalla, un enlace dice a qué sitio va; al oído, sobra.
    let sites: Vec<_> = doc.links.iter().filter_map(|l| mark::site(l)).collect();
    let clean = |line: String| {
        let line = sites
            .iter()
            .fold(line, |l, s| l.replace(&format!(" ({s})"), ""));
        let line = unnumbered(&line);
        let words = line.split_whitespace().filter(|w| !w.contains("://"));
        words.collect::<Vec<_>>().join(" ")
    };
    let mut out = String::new();
    for b in &doc.blocks {
        let line = match b {
            mark::Block::Text(_, s) | mark::Block::Item(_, _, s) => mark::words(s),
            mark::Block::Code(..) => tr!("El código queda en pantalla.").to_owned(),
            mark::Block::Table(_) => tr!("La tabla queda en pantalla.").to_owned(),
            mark::Block::Sum(s) => s.clone(),
            _ => continue,
        };
        let line = clean(line);
        if line.is_empty() || out.trim_end().ends_with(&line) {
            continue;
        }
        if out.chars().count() + line.chars().count() > ALOUD {
            out += tr!("Lo demás queda en pantalla.");
            break;
        }
        out += &line;
        // Con un punto al final, la voz descansa entre renglones.
        out += if line.ends_with(['.', '!', '?', ':', '…']) {
            " "
        } else {
            ". "
        }
    }
    out.trim().into()
}
impl Ui {
    /// El idioma en que se le habla: el elegido o, si no, el de VEIL.
    pub fn voice_lang(&self) -> &'static str {
        let own = pack::LANGS.iter().find(|l| **l == self.c.mind.hear);
        own.copied()
            .unwrap_or(if crate::lang::spanish() { "es" } else { "en" })
    }
    /// Se ve en pantalla lo que se está oyendo.
    fn voice_seen(&self) -> bool {
        let island = self.island.open && self.island.tab == Tab::Mind;
        self.c.mind.on && (self.on_page(Page::Mind) || island)
    }
    /// La isla no se cierra sola mientras se habla.
    pub fn voice_holds(&self) -> bool {
        let reading = self.voice.until.is_some_and(|t| t > Instant::now());
        self.voice.show.phase != Phase::Off || self.voice.asked && self.mind.busy || reading
    }
    fn voice_changed(&mut self) {
        self.mind_light();
        self.panel.talk.voice = self.voice.show.clone();
        if self.on_page(Page::Mind) {
            self.panel()
        }
        self.links_changed()
    }
    fn voice_order(&mut self, mut v: Value) -> bool {
        // Mandar lo dicho no es otro pedido: es el final del que está.
        if v["do"] != "end" && v["do"] != "pace" {
            self.voice.id += 1;
            v["id"] = self.voice.id.into()
        }
        if self.voice.helper.is_none() {
            self.voice.helper = Helper::start(self.dock as isize).ok()
        }
        let ok = self.voice.helper.as_mut().is_some_and(|h| h.order(&v));
        if !ok {
            // Pudo haberse ido justo por no tener nada que hacer.
            self.voice.helper = Helper::start(self.dock as isize).ok();
            return self.voice.helper.as_mut().is_some_and(|h| h.order(&v));
        }
        ok
    }
    /// El botón o el atajo: empieza a escuchar o, si ya escuchaba, manda lo dicho.
    pub fn voice_talk(&mut self) {
        match self.voice.show.phase {
            Phase::Hearing => {
                self.voice_order(json!({"do": "end"}));
                return;
            }
            Phase::Waking => return self.voice_hush(),
            _ => {}
        }
        self.voice.again = false;
        self.voice_open()
    }
    fn voice_open(&mut self) {
        let lacks = !self.c.mind.on || self.c.mind.service().is_err();
        let ready = !lacks && pack::ready();
        if !self.voice_seen() || !ready && !self.on_page(Page::Mind) {
            if ready && self.c.island.on && self.island_free() {
                self.island_open(Some(Tab::Mind), true)
            }
            if !self.voice_seen() || !ready {
                self.open(Page::Mind)
            }
        }
        if lacks || self.mind.busy && self.mind.cards.is_empty() {
            return;
        }
        let show = &mut self.voice.show;
        (show.fault, show.fix) = (None, None);
        if !ready {
            show.offer = self.voice.getting.is_none();
            return self.voice_changed();
        }
        show.phase = Phase::Waking;
        show.text.clear();
        show.level = 0.;
        // Si va a contestar una voz natural, se abre mientras tanto: así no hay que esperarla.
        let warm = self.c.mind.speak && self.voice_natural();
        let lang = self.voice_lang();
        let order = json!({"do": "hear", "lang": lang, "words": ["VEIL"], "warm": warm});
        #[cfg(debug_assertions)]
        let order = {
            let mut order = order;
            if let Some(p) = &self.voice.play {
                order["file"] = p.to_string_lossy().into()
            }
            order
        };
        if !self.voice_order(order) {
            self.voice.show.phase = Phase::Off;
            self.voice.show.fault = Some(tr!("No se pudo empezar a escuchar").into())
        }
        self.voice_changed()
    }
    /// Deja de escuchar sin mandar nada, o se calla.
    pub fn voice_hush(&mut self) {
        self.voice.again = false;
        let show = &mut self.voice.show;
        let on = std::mem::take(&mut show.phase) != Phase::Off;
        let clean = !on && !show.big();
        (show.offer, show.fix, show.fault) = (false, None, None);
        show.text.clear();
        if on {
            self.voice_order(json!({"do": "stop"}));
        }
        if !clean {
            self.voice_changed()
        }
    }
    /// Lo que mostraba que se escucha se cerró.
    pub fn voice_left(&mut self) {
        // Un ejemplo suena desde los ajustes, aunque el asistente esté apagado.
        let sample = self.voice.choice.sampling() && self.on_page(Page::Settings);
        if self.voice.show.phase != Phase::Off && !sample && !self.voice_seen() {
            self.voice_hush()
        }
    }
    /// Dice algo en voz alta. `again`: después vuelve a escuchar.
    pub fn voice_say(&mut self, text: &str, again: bool) {
        self.voice.choice.trying(None);
        let tone = self.voice_tone();
        self.voice_say_as(text, again, &tone)
    }
    fn voice_say_as(&mut self, text: &str, again: bool, tone: &str) {
        if text.is_empty() {
            return;
        }
        let natural = natural::style(tone).is_some();
        self.voice.saying = natural.then(|| (text.into(), again));
        let lang = tongue(text, self.voice_lang());
        let order = json!({"do": "say", "text": text, "lang": lang, "tone": tone});
        #[cfg(debug_assertions)]
        let order = {
            let mut order = order;
            if let Some(p) = &self.voice.record {
                self.voice.count += 1;
                let name = format!("dicho-{}.wav", self.voice.count);
                order["file"] = p.join(name).to_string_lossy().into()
            }
            order
        };
        if self.voice_order(order) {
            self.voice.again = again;
            self.voice.show.phase = Phase::Saying
        }
        self.voice_changed()
    }
    /// Como si el otro proceso se hubiera caído. Solo para las pruebas.
    #[cfg(debug_assertions)]
    pub fn voice_crash(&mut self) {
        if let Some(h) = &mut self.voice.helper {
            let _ = h.child.kill();
        }
    }
    /// Lee una respuesta que ya está en pantalla.
    pub fn voice_read(&mut self, turn: usize) {
        if self.voice.show.phase == Phase::Saying {
            return self.voice_hush();
        }
        let text = self.mind.chat.get(turn).map(|t| spoken(&t.answer));
        self.voice_say(&text.unwrap_or_default(), false)
    }
    /// Llegó la respuesta de algo que se preguntó hablando.
    pub fn voice_answer(&mut self) {
        let asked = std::mem::take(&mut self.voice.asked);
        let Some(t) = self.mind.chat.last().filter(|_| asked) else {
            return;
        };
        let long = t.answer.chars().count() as u64 / 15;
        self.voice.until = Some(Instant::now() + Duration::from_secs(long.clamp(6, 25)));
        if !self.c.mind.speak || !self.voice_seen() {
            return;
        }
        let text = match &t.error {
            Some(why) => why.clone(),
            None if t.answer.trim().is_empty() => {
                let did = t.did.iter().map(|d| d.text.as_str());
                did.collect::<Vec<_>>().join(". ")
            }
            None => spoken(&t.answer),
        };
        let again = t.error.is_none() && self.c.mind.talk;
        self.voice_say(&text, again)
    }
    /// Algo espera un sí: también se puede contestar hablando.
    pub fn voice_card(&mut self) {
        let card = self.mind.cards.first().map(|k| &k.wish);
        let Some(w) = card.filter(|_| self.voice.asked && self.c.mind.speak) else {
            return;
        };
        let more: Vec<_> = w.text.lines().take(3).collect();
        let text = format!("{} {}.", w.title, more.join(", "));
        self.voice_say(&text, true)
    }
    /// Se terminó de hablar.
    fn voice_final(&mut self, text: &str) {
        self.voice.show.phase = Phase::Off;
        self.voice.show.text.clear();
        let again = self.voice.again;
        if text.is_empty() {
            // En una conversación, el silencio es la despedida.
            if !again {
                self.voice.show.fault = Some(tr!("No te escuché. Probá de nuevo").into())
            }
            return self.voice_changed();
        }
        self.voice_changed();
        if let Some(id) = self.mind.cards.first().map(|k| k.wish.id) {
            return match verdict(text) {
                Some(true) => self.think(mind::Do::Yes(id)),
                Some(false) => self.think(mind::Do::No(id)),
                None => {
                    let text = tr!("Decí sí o no, o elegí en pantalla").to_owned();
                    self.voice.show.fault = Some(text);
                    self.voice_changed()
                }
            };
        }
        self.voice.asked = true;
        self.mind_said(text)
    }
    fn voice_fault(&mut self, why: &str) {
        let lang = self.voice_lang();
        self.voice.show.phase = Phase::Off;
        self.voice.again = false;
        self.voice.show.fix = match why {
            "denied" => Some(Do::Mic),
            "tone" => Some(Do::Tones),
            _ => None,
        };
        self.voice.show.fault = Some(
            match why {
                "denied" => tr!("Windows no deja que los programas usen el micrófono"),
                "none" => tr!("No hay ningún micrófono conectado"),
                "mic" => tr!("El micrófono no contesta. Puede estar usándolo otro programa"),
                "model" => tr!("El reconocedor no se pudo abrir. Borralo y volvé a bajarlo en Personalización → Conexiones"),
                "tone" if lang == "es" => tr!("Windows no tiene una voz en español. Se agrega en Configuración → Hora e idioma → Voz"),
                "tone" => tr!("Windows no tiene una voz en ese idioma. Se agrega en Configuración → Hora e idioma → Voz"),
                _ => tr!("Windows no pudo decirlo en voz alta"),
            }
            .into(),
        );
        self.voice_changed()
    }
    /// Lo que contó el otro proceso y lo que se bajó.
    pub fn voice_ready(&mut self) {
        self.voice_got();
        self.natural_got();
        // Cómo suena y qué se entiende llega varias veces por segundo: se dibuja una vez por tanda.
        if self.voice_heard() {
            self.voice_changed()
        }
    }
    fn voice_heard(&mut self) -> bool {
        let mut drawn = false;
        loop {
            let Some(h) = &self.voice.helper else {
                return false;
            };
            let v = match h.heard.try_recv() {
                Ok(v) => v,
                Err(TryRecvError::Empty) => return drawn,
                Err(TryRecvError::Disconnected) => {
                    // Se fue por no tener nada que hacer, o se cayó en el medio.
                    self.voice.helper = None;
                    let paced = self.natural_lost();
                    if self.voice.show.phase == Phase::Saying {
                        // Lo que decía una voz natural lo dice entero la de Windows.
                        let Some((text, again)) = self.voice.saying.take() else {
                            self.voice_fault("voice");
                            return false;
                        };
                        self.voice_note("veil.exe");
                        self.voice_say_as(&text, again, "");
                        return false;
                    }
                    if self.voice.show.phase != Phase::Off {
                        self.voice_fault("mic")
                    }
                    return paced;
                }
            };
            if v["on"] == "pace" {
                self.natural_paced(&v["v"]);
                drawn = true;
                continue;
            }
            if v["id"] != self.voice.id {
                continue;
            }
            let text = v["v"].as_str().unwrap_or_default().to_owned();
            let hearing = self.voice.show.hearing();
            match v["on"].as_str().unwrap_or_default() {
                "ready" if hearing => {
                    self.voice.show.phase = Phase::Hearing;
                    drawn = true
                }
                "level" if hearing => {
                    if !self.voice_seen() {
                        self.voice_hush();
                        continue;
                    }
                    let now = v["v"].as_f64().unwrap_or(0.) as f32;
                    self.voice.show.level = now.max(self.voice.show.level * 0.6);
                    drawn = true
                }
                "text" if hearing => {
                    self.voice.show.text = text;
                    drawn = true
                }
                "final" if hearing => self.voice_final(text.trim()),
                "note" if self.voice.show.phase == Phase::Saying => self.voice_note(&text),
                "said" if self.voice.show.phase == Phase::Saying => {
                    self.voice.show.phase = Phase::Off;
                    if self.voice.again && self.voice_seen() && pack::ready() {
                        self.voice_open()
                    } else {
                        self.voice_changed()
                    }
                }
                "error" if self.voice.show.phase != Phase::Off => self.voice_fault(&text),
                _ => {}
            }
        }
    }
    /// Baja el reconocedor, porque la persona lo pidió.
    pub fn voice_get(&mut self) {
        if self.voice.getting.is_some() || pack::ready() {
            return;
        }
        let get = Getting::start(self.dock as isize, pack::BYTES, pack::get);
        self.voice.getting = Some(get);
        let show = &mut self.voice.show;
        (show.offer, show.fault, show.getting) = (false, None, Some(0.));
        self.voice_changed()
    }
    pub fn voice_unget(&mut self) {
        if let Some(g) = self.voice.getting.take() {
            g.halt.raise();
            self.voice.show.getting = None;
            self.voice_changed()
        }
    }
    fn voice_got(&mut self) {
        let Some(g) = &self.voice.getting else { return };
        let end = match g.now(pack::BYTES) {
            Ok(end) => end,
            Err(part) => {
                if self.voice.show.getting != Some(part) {
                    self.voice.show.getting = Some(part);
                    self.voice_changed()
                }
                return;
            }
        };
        self.voice.getting = None;
        self.voice.show.getting = None;
        match end {
            Err(why) => self.voice.show.fault = Some(why),
            // El micrófono no se abre solo, aunque se haya querido hablar.
            Ok(()) => self.panel.talk.status = tr!("Listo: ya podés hablarle").into(),
        }
        self.voice_changed()
    }
    /// Saca el reconocedor del equipo.
    pub fn voice_forget(&mut self) {
        self.voice_unget();
        self.voice_hush();
        // El otro proceso lo tiene abierto.
        self.voice.helper = None;
        if !pack::forget() {
            self.voice.show.fault = Some(tr!("No se pudo borrar el reconocedor").into())
        }
        self.voice_changed()
    }
    pub fn speech(&mut self, what: Do) {
        match what {
            Do::Talk => self.voice_talk(),
            Do::Hush => self.voice_hush(),
            Do::Get => self.voice_get(),
            Do::Quit => self.voice_unget(),
            Do::Forget => self.voice_forget(),
            Do::Read(turn) => self.voice_read(turn),
            Do::Pick(i) => self.voice_pick(i),
            Do::Sample(i) => self.voice_sample(i),
            Do::Natural(what) => self.natural_do(what),
            Do::Mic => shell::launch("ms-settings:privacy-microphone"),
            Do::Tones => shell::launch("ms-settings:speech"),
        }
    }
    /// Lo que muestran los ajustes.
    pub fn fill_voice(&mut self) {
        let voices = self.voice_view();
        let web = &mut self.panel.web;
        web.voice = self.voice.show.clone();
        web.heard = pack::ready();
        web.voices = voices
    }
    /// Nada queda escuchando ni hablando.
    pub fn voice_end(&mut self) {
        self.voice_unget();
        self.natural_quit();
        self.voice.show = Show::default();
        self.voice.again = false;
        self.voice.asked = false;
        self.voice.helper = None
    }
}
#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn only_a_clear_yes_accepts() {
        for yes in [
            "Sí.",
            "sí, dale",
            "Dale",
            "Yes, please.",
            "OK",
            "Sí, por favor",
        ] {
            assert_eq!(verdict(yes), Some(true), "{yes}")
        }
        for no in ["No.", "no, gracias", "Cancelar", "No, déjalo"] {
            assert_eq!(verdict(no), Some(false), "{no}")
        }
        for other in [
            "",
            "por favor",
            "sí, pero a las seis",
            "no sé",
            "Sí y también borrá lo demás",
            "bueno no",
            "mañana",
        ] {
            assert_eq!(verdict(other), None, "{other}")
        }
    }
    #[test]
    fn each_text_in_its_language() {
        assert_eq!(
            tongue("The meeting is on Friday and it starts at five.", "es"),
            "en"
        );
        assert_eq!(
            tongue(
                "Los eventos de tu calendario y las tareas que faltan.",
                "en"
            ),
            "es"
        );
        assert_eq!(
            tongue(
                "Il tuo appuntamento è per domani, e gli altri sono di sera.",
                "es"
            ),
            "it"
        );
        // Sin señal clara, el de siempre.
        assert_eq!(tongue("Ok", "es"), "es");
        assert_eq!(tongue("Laura 17:00", "pt"), "pt");
    }
    #[test]
    fn answers_are_said_without_marks() {
        let said = spoken("**Listo**: agregué [la cita](https://ejemplo.com), ver https://otro.com/a\n\n- Pan\n- Café\n\n```sh\nrm x\n```");
        assert!(
            said.starts_with("Listo: agregué la cita, ver. Pan. Café."),
            "{said}"
        );
        assert!(
            !said.contains("rm x") && !said.contains("http") && !said.contains('*'),
            "{said}"
        );
        let said = spoken("Mide 330 metros [1][2]. Se ve en `lista[1]` [3], y [tal vez] no.");
        assert_eq!(
            said.trim(),
            "Mide 330 metros. Se ve en lista[1], y [tal vez] no."
        );
        let long = spoken(&"Una frase cualquiera.\n\n".repeat(3));
        assert_eq!(long, "Una frase cualquiera.", "lo repetido se dice una vez");
        let many: String = (0..200)
            .map(|n| format!("Renglón número {n}.\n\n"))
            .collect();
        assert!(spoken(&many).chars().count() < ALOUD + 60);
    }
}
