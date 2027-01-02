//! Automatizaciones: lo que otros programas le cuentan a VEIL y lo que VEIL les pide. Todo apagado
//! de fábrica. Lo que llega solo se muestra: nada de acá ejecuta lo que recibe.
pub mod flow;
pub mod ntfy;
pub mod post;
pub mod recipe;
mod serve;
use crate::{
    ambient, events,
    island::{Live, News},
    net::{self, Halt},
    panel::{section, Action, View},
    recovery, shell, vault, Ui,
};
pub use flow::Flow;
use flow::{Eight, Passed, Seen};
use post::{Going, Notice};
use recipe::Recipe;
use serde::{Deserialize, Serialize};
use serve::{Post, Server};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant},
};

pub const GLYPH: &str = "\u{e945}";
/// Con qué nombre guarda su ficha el buzón.
const BOX: &str = "buzon";
/// Cada cuánto se mira n8n.
const LOOK: Duration = Duration::from_secs(120);
/// Lo que está en marcha y deja de contar algo se saca solo.
const STALE: Duration = Duration::from_secs(15 * 60);
/// Lugares en la isla para lo que cuentan los demás, y para lo que corre VEIL.
const SLOTS: [&str; 4] = ["buzon.1", "buzon.2", "buzon.3", "buzon.4"];
const RUNNING: &str = "automatizacion";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hooks {
    /// Recibir avisos de otros programas de este equipo.
    pub on: bool,
    pub port: u16,
    /// Mirar los flujos de n8n.
    pub flows: bool,
    pub flows_at: String,
    /// Escuchar un tema de ntfy.
    pub topics: bool,
    pub topics_at: String,
    pub topic: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub list: Vec<Flow>,
}
impl Default for Hooks {
    fn default() -> Self {
        Self {
            on: false,
            port: 47600,
            flows: false,
            flows_at: String::new(),
            topics: false,
            topics_at: "https://ntfy.sh".into(),
            topic: String::new(),
            list: vec![],
        }
    }
}
impl Hooks {
    pub fn valid(&self) -> bool {
        let at = |s: &str| s.is_empty() || net::check(s).is_ok();
        let mut ids: Vec<_> = self.list.iter().map(|f| &f.id).collect();
        ids.sort();
        ids.dedup();
        self.port >= 1024
            && at(&self.flows_at)
            && at(&self.topics_at)
            && (self.topic.is_empty() || ntfy::topic(&self.topic))
            && self.list.len() <= flow::MOST
            && ids.len() == self.list.len()
            && self.list.iter().all(Flow::valid)
    }
}
thread_local! {
    static KNOWN: std::cell::RefCell<Vec<(String, &'static str)>> = Default::default();
}
/// Anota cómo se llaman las automatizaciones, para quien las nombra por su lugar en la lista: el
/// dock, los atajos y las listas para elegir. Devuelve si cambió algo.
pub fn remember(list: &[Flow]) -> bool {
    let new: Vec<_> = list
        .iter()
        .map(|f| (f.name.clone(), post::glyph(&f.icon)))
        .collect();
    let changed = KNOWN.with_borrow(|k| *k != new);
    if changed {
        KNOWN.set(new);
        crate::extras::look_again()
    }
    changed
}
/// Nombre e icono de la que está en ese lugar.
pub fn called(i: usize) -> Option<(String, &'static str)> {
    KNOWN.with_borrow(|k| k.get(i).cloned())
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mood {
    /// Todavía no se probó.
    #[default]
    Idle,
    Busy,
    Good,
    Bad,
}
/// Cómo anda una conexión, y desde qué hora.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    pub mood: Mood,
    pub text: String,
    pub at: Option<u32>,
}
impl Health {
    fn new(mood: Mood, text: impl Into<String>) -> Self {
        Self {
            mood,
            text: text.into(),
            at: matches!(mood, Mood::Good | Mood::Bad).then(ambient::now),
        }
    }
    pub fn good(text: impl Into<String>) -> Self {
        Self::new(Mood::Good, text)
    }
    pub fn bad(text: impl Into<String>) -> Self {
        Self::new(Mood::Bad, text)
    }
    pub fn busy(text: impl Into<String>) -> Self {
        Self::new(Mood::Busy, text)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Por su identificador, o por su lugar en la lista.
    Run(String),
    RunAt(usize),
    New,
    Edit(usize),
    Drop(usize),
    Icon(usize, &'static str),
    Method(usize, &'static str),
    Copy(Recipe),
    /// Otra ficha: lo que usaba la anterior deja de entrar.
    Renew,
    /// Un aviso de prueba por el mismo camino que los demás.
    Try,
    Look,
    Topic,
    /// Solo `https`.
    Link(String),
    /// Borra una clave guardada.
    Forget(String),
}
/// Una automatización lista para mostrarla y correrla: es lo que usa la isla.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub name: String,
    pub glyph: &'static str,
    pub running: bool,
    /// Cómo terminó la última vez y a qué hora, o `Mood::Idle` si no corrió desde que abrió VEIL.
    pub last: Health,
    /// Tocarla la corre. Si ya está corriendo, no pasa nada.
    pub act: Action,
}
enum Heard {
    Post(Post),
    /// Es hora de sacar lo que quedó viejo.
    Sweep,
    Tried(Result<(), String>),
}
struct Lasting {
    key: String,
    slot: usize,
    at: Instant,
}
type Ran = (String, Result<String, String>);
#[derive(Default)]
pub struct State {
    /// Con qué configuración se puso en marcha cada cosa.
    with: Option<Hooks>,
    server: Option<(Server, Receiver<Heard>, Sender<Heard>)>,
    pub mail: Health,
    /// Último aviso que llegó: de quién y a qué hora.
    pub last: Option<(String, u32)>,
    lives: Vec<Lasting>,
    sweep: Option<Arc<AtomicBool>>,
    eight: Option<(Halt, Receiver<Result<Seen, String>>)>,
    pub flows: Health,
    pub seen: Seen,
    known: Option<Vec<String>>,
    post: Option<(Halt, Receiver<ntfy::Heard>)>,
    pub topic: Health,
    ran: Option<(Sender<Ran>, Receiver<Ran>)>,
    /// Las que están corriendo ahora, para no correr la misma dos veces.
    running: Vec<String>,
    /// Cómo terminó cada una la última vez.
    pub results: Vec<(String, Health)>,
}
/// «Martes 5 de enero», para una ficha.
pub fn day_text(y: i32, m: i32, d: i32) -> String {
    let n = crate::desk::day(&format!("{y}-{m}-{d}")).unwrap_or(0);
    let sunday = crate::desk::day("2026-12-27").unwrap_or(0);
    let t = windows_sys::Win32::Foundation::SYSTEMTIME {
        wYear: y as u16,
        wMonth: m as u16,
        wDay: d as u16,
        wDayOfWeek: (n - sunday).rem_euclid(7) as u16,
        ..Default::default()
    };
    crate::desk::long_date(&t)
}
fn fresh_id(list: &[Flow]) -> String {
    let mut seed = ambient::unix() as u64 ^ std::process::id() as u64;
    loop {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let id = format!("{:08x}", (seed >> 32) as u32);
        if !list.iter().any(|f| f.id == id) {
            return id;
        }
    }
}
impl Ui {
    /// Las automatizaciones de la persona, en su orden.
    pub fn automations(&self) -> Vec<Shown> {
        let own = |f: &Flow| Shown {
            name: f.name.clone(),
            glyph: post::glyph(&f.icon),
            running: self.hooks.running.contains(&f.id),
            last: {
                let found = self.hooks.results.iter().find(|r| r.0 == f.id);
                found.map_or_else(Health::default, |r| r.1.clone())
            },
            act: Action::Hook(Do::Run(f.id.clone())),
        };
        self.c.hooks.list.iter().map(own).collect()
    }
    /// Empieza o deja de escuchar según lo que diga la configuración. Solo toca lo que cambió.
    pub fn hooks_changed(&mut self) {
        let new = self.c.hooks.clone();
        let old = self.hooks.with.replace(new.clone());
        let changed = |f: fn(&Hooks) -> (bool, String)| old.as_ref().map(f) != Some(f(&new));
        if changed(|h| (h.on, h.port.to_string())) {
            self.mail_start()
        }
        if changed(|h| (h.flows, h.flows_at.clone())) {
            self.flows_start()
        }
        if changed(|h| (h.topics, format!("{} {}", h.topics_at, h.topic))) {
            self.topic_start()
        }
        // La clave de una automatización que ya no está no se queda guardada.
        for f in old.iter().flat_map(|h| &h.list) {
            if !new.list.iter().any(|n| n.id == f.id) {
                self.hooks.gone(f)
            }
        }
        let runs = self.automations().into_iter();
        self.view.search.runs = runs.map(|a| (a.name, a.glyph)).collect();
        self.links_changed()
    }
    /// Al salir: el puerto queda libre y nada sigue escuchando.
    pub fn hooks_stop(&mut self) {
        self.mind_stop();
        self.hooks.server = None;
        for halt in [
            self.hooks.eight.take().map(|e| e.0),
            self.hooks.post.take().map(|p| p.0),
        ]
        .into_iter()
        .flatten()
        {
            halt.raise()
        }
        if let Some(s) = self.hooks.sweep.take() {
            s.store(false, Ordering::Relaxed)
        }
    }
    fn mail_start(&mut self) {
        self.hooks.server = None;
        self.sweep(true);
        if !self.c.hooks.on || crate::paths::tame() {
            self.hooks.mail = Health::default();
            return;
        }
        let token = vault::get(BOX).or_else(|| {
            let new = serve::token()?;
            vault::set(BOX, &new).then_some(new)
        });
        let Some(token) = token else {
            self.hooks.mail = Health::bad(tr!("Windows no dejó guardar la ficha"));
            return;
        };
        let (tx, rx) = channel();
        let (own, dock) = (tx.clone(), self.dock as isize);
        let port = self.c.hooks.port;
        let made = Server::start(port, token, move |p| {
            let _ = own.send(Heard::Post(p));
            events::ready(dock)
        });
        self.hooks.mail = match made {
            Ok(s) => {
                self.hooks.server = Some((s, rx, tx));
                Health::good(say!(
                    "Escuchando en 127.0.0.1:{port}, solo este equipo",
                    "Listening on 127.0.0.1:{port}, this computer only"
                ))
            }
            Err(_) => Health::bad(say!(
                "Otro programa usa el puerto {port}. Elegí otro",
                "Another program is using port {port}. Choose another"
            )),
        };
    }
    fn flows_start(&mut self) {
        if let Some((halt, _)) = self.hooks.eight.take() {
            halt.raise()
        }
        self.hooks.known = None;
        self.hooks.seen = Seen::default();
        self.hooks.flows = Health::default();
        if !self.c.hooks.flows || crate::paths::tame() {
            return;
        }
        let key = vault::get("n8n");
        let e = match (flow::base(&self.c.hooks.flows_at), key) {
            (Err(why), _) => {
                self.hooks.flows = Health::bad(why);
                return;
            }
            (_, None) => {
                self.hooks.flows = Health::bad(tr!("Falta la clave de n8n"));
                return;
            }
            (Ok(base), Some(key)) => Eight { base, key },
        };
        self.hooks.flows = Health::busy(tr!("Conectando…"));
        let (tx, rx) = channel();
        let (halt, dock) = (Halt::default(), self.dock as isize);
        let stop = halt.clone();
        std::thread::spawn(move || {
            let mut sick = 0;
            loop {
                // Con la sesión bloqueada o un juego en marcha no hay a quién avisarle.
                if !events::paused() {
                    let seen = e.look(&stop);
                    sick = if seen.is_ok() { 0 } else { sick + 1 };
                    if stop.raised() || tx.send(seen).is_err() {
                        return;
                    }
                    events::ready(dock)
                }
                if stop.rest(LOOK * (1 << sick.min(3))) {
                    return;
                }
            }
        });
        self.hooks.eight = Some((halt, rx))
    }
    fn topic_start(&mut self) {
        if let Some((halt, _)) = self.hooks.post.take() {
            halt.raise()
        }
        self.hooks.topic = Health::default();
        let h = &self.c.hooks;
        if !h.topics || crate::paths::tame() {
            return;
        }
        if h.topic.is_empty() || h.topics_at.is_empty() {
            self.hooks.topic = Health::bad(tr!("Falta el tema"));
            return;
        }
        let p = ntfy::Post {
            server: h.topics_at.clone(),
            topic: h.topic.clone(),
            key: vault::get("ntfy"),
        };
        self.hooks.topic = Health::busy(tr!("Conectando…"));
        let (tx, rx) = channel();
        let (halt, dock) = (Halt::default(), self.dock as isize);
        let stop = halt.clone();
        std::thread::spawn(move || {
            ntfy::listen(&p, &stop, Duration::from_secs(5), &mut |h| {
                let ok = tx.send(h).is_ok();
                events::ready(dock);
                ok
            })
        });
        self.hooks.post = Some((halt, rx))
    }
    pub fn hooks_ready(&mut self) -> bool {
        let mut changed = false;
        let mail: Vec<_> = match &self.hooks.server {
            Some((_, rx, _)) => rx.try_iter().collect(),
            None => vec![],
        };
        for h in mail {
            changed = true;
            match h {
                Heard::Post(Post::News(n)) => {
                    let from = if n.from.is_empty() {
                        tr!("Un programa").into()
                    } else {
                        n.from.clone()
                    };
                    self.hooks.last = Some((from, ambient::now()));
                    self.show_notice(BOX, n)
                }
                Heard::Post(Post::Live(g)) => self.going(g),
                Heard::Sweep => self.sweep(false),
                Heard::Tried(Ok(())) => {}
                Heard::Tried(Err(why)) => self.hooks.mail = Health::bad(why),
            }
        }
        let seen: Vec<_> = match &self.hooks.eight {
            Some((_, rx)) => rx.try_iter().collect(),
            None => vec![],
        };
        for s in seen {
            changed = true;
            self.flows_seen(s)
        }
        let post: Vec<_> = match &self.hooks.post {
            Some((_, rx)) => rx.try_iter().collect(),
            None => vec![],
        };
        for h in post {
            changed = true;
            match h {
                ntfy::Heard::Open => {
                    self.hooks.topic = Health::good(say!(
                        "Escuchando «{}»",
                        "Listening to “{}”",
                        self.c.hooks.topic
                    ))
                }
                ntfy::Heard::News(mut n) => {
                    n.from = format!("ntfy · {}", n.from);
                    self.show_notice("ntfy", n)
                }
                ntfy::Heard::Lost(why) => {
                    self.hooks.topic =
                        Health::bad(say!("{why}. Vuelvo a probar solo", "{why}. Trying again"))
                }
                ntfy::Heard::Shut(why) => {
                    self.hooks.post = None;
                    self.hooks.topic = Health::bad(why)
                }
            }
        }
        let ran: Vec<_> = match &self.hooks.ran {
            Some((_, rx)) => rx.try_iter().collect(),
            None => vec![],
        };
        for (id, end) in ran {
            changed = true;
            self.ran(id, end)
        }
        if changed {
            self.links_changed()
        }
        false
    }
    /// Muestra un aviso ajeno. Tocarlo solo abre la dirección que dice.
    fn show_notice(&mut self, kind: &str, n: Notice) {
        let acts = n.link.iter().filter_map(|url| {
            let site = crate::mind::mark::site(url)?;
            let act = Action::Hook(Do::Link(url.clone()));
            Some((say!("Abrir {site}", "Open {site}"), act))
        });
        let acts = acts.collect();
        self.news(News {
            key: if n.key.is_empty() {
                String::new()
            } else {
                format!("{kind} {}", n.key)
            },
            from: if n.from.is_empty() {
                tr!("Otro programa").into()
            } else {
                n.from
            },
            glyph: n.glyph,
            title: n.title,
            text: n.text,
            color: n.color,
            stays: n.stays,
            acts,
        })
    }
    fn going(&mut self, g: Going) {
        let lives = &mut self.hooks.lives;
        let known = lives.iter().position(|l| l.key == g.key);
        if g.done {
            if let Some(i) = known {
                let slot = lives.remove(i).slot;
                self.live(SLOTS[slot], None)
            }
            return;
        }
        let now = Instant::now();
        let slot = match known {
            Some(i) => {
                lives[i].at = now;
                lives[i].slot
            }
            None => {
                let free = (0..SLOTS.len()).find(|s| !lives.iter().any(|l| l.slot == *s));
                // Llenos: sale el que hace más que no cuenta nada.
                let slot = free.unwrap_or_else(|| {
                    let old = (0..lives.len()).min_by_key(|i| lives[*i].at).unwrap_or(0);
                    lives.remove(old).slot
                });
                lives.push(Lasting {
                    key: g.key,
                    slot,
                    at: now,
                });
                slot
            }
        };
        let what = Live {
            glyph: g.glyph,
            title: g.title,
            detail: g.detail,
            part: g.part,
            color: g.color,
            act: None,
        };
        self.live(SLOTS[slot], Some(what));
        if self.hooks.sweep.is_none() {
            let Some((_, _, tx)) = &self.hooks.server else {
                return;
            };
            let (tx, dock) = (tx.clone(), self.dock as isize);
            let flag = Arc::new(AtomicBool::new(true));
            self.hooks.sweep = Some(flag.clone());
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(60));
                if !flag.load(Ordering::Relaxed) || tx.send(Heard::Sweep).is_err() {
                    return;
                }
                events::ready(dock)
            });
        }
    }
    /// Saca de la isla lo que ya nadie actualiza, o todo.
    fn sweep(&mut self, all: bool) {
        let old = |l: &Lasting| all || l.at.elapsed() > STALE;
        let slots: Vec<_> = self
            .hooks
            .lives
            .iter()
            .filter(|l| old(l))
            .map(|l| l.slot)
            .collect();
        self.hooks.lives.retain(|l| !old(l));
        for s in slots {
            self.live(SLOTS[s], None)
        }
        if self.hooks.lives.is_empty() {
            if let Some(s) = self.hooks.sweep.take() {
                s.store(false, Ordering::Relaxed)
            }
        }
    }
    fn flows_seen(&mut self, seen: Result<Seen, String>) {
        match seen {
            Ok(s) => {
                let n = s.flows.len();
                self.hooks.flows = Health::good(say!(
                    "Conectado · {n} flujos activos",
                    "Connected · {n} active workflows"
                ));
                let bad = flow::fresh(&mut self.hooks.known, &s.failed);
                self.hooks.seen = s;
                self.flows_failed(&bad)
            }
            Err(why) => self.hooks.flows = Health::bad(why),
        }
    }
    fn flows_failed(&mut self, bad: &[Passed]) {
        let Some(first) = bad.first() else {
            return;
        };
        let site = net::Address::parse(&self.c.hooks.flows_at).filter(|a| a.secure);
        let link = site.and_then(|_| flow::base(&self.c.hooks.flows_at).ok());
        let title = if bad.len() == 1 {
            say!("Falló «{}»", "“{}” failed", first.flow)
        } else {
            say!("Fallaron {} ejecuciones", "{} executions failed", bad.len())
        };
        let mut names: Vec<_> = bad.iter().map(|p| p.flow.clone()).collect();
        names.dedup();
        self.show_notice(
            "n8n",
            Notice {
                key: "error".into(),
                from: "n8n".into(),
                glyph: post::glyph("warning"),
                title,
                text: if bad.len() == 1 {
                    String::new()
                } else {
                    names.join(", ")
                },
                stays: true,
                link: link.map(|b| format!("{b}/home/executions")),
                ..Default::default()
            },
        )
    }
    fn ran(&mut self, id: String, end: Result<String, String>) {
        self.hooks.running.retain(|r| *r != id);
        if self.hooks.running.is_empty() {
            self.live(RUNNING, None)
        }
        let Some(f) = self.c.hooks.list.iter().find(|f| f.id == id).cloned() else {
            return;
        };
        let (health, title, text) = match end {
            Ok(text) => {
                let said = if text.is_empty() {
                    tr!("Funcionó").into()
                } else {
                    text.clone()
                };
                (
                    Health::good(said),
                    say!("{}: listo", "{}: done", f.name),
                    text,
                )
            }
            Err(why) => (
                Health::bad(why.clone()),
                say!("{}: falló", "{}: failed", f.name),
                why,
            ),
        };
        let bad = health.mood == Mood::Bad;
        self.hooks.results.retain(|r| r.0 != id);
        self.hooks.results.push((id.clone(), health));
        self.show_notice(
            RUNNING,
            Notice {
                key: id,
                from: tr!("Automatización").into(),
                glyph: post::glyph(if bad { "error" } else { &f.icon }),
                title,
                text,
                ..Default::default()
            },
        )
    }
    fn hook_run(&mut self, f: Flow) {
        if self.hooks.running.contains(&f.id) {
            return;
        }
        if f.url.is_empty() {
            return self.ran(f.id, Err(tr!("Falta la dirección").into()));
        }
        self.live(
            RUNNING,
            Some(Live {
                glyph: post::glyph(&f.icon),
                title: f.name.clone(),
                detail: tr!("Corriendo…").into(),
                ..Default::default()
            }),
        );
        self.hooks.running.push(f.id.clone());
        self.hooks.results.retain(|r| r.0 != f.id);
        self.hooks
            .results
            .push((f.id.clone(), Health::busy(tr!("Corriendo…"))));
        let (tx, _) = self.hooks.ran.get_or_insert_with(channel);
        let (tx, dock) = (tx.clone(), self.dock as isize);
        std::thread::spawn(move || {
            let secret = vault::get(&f.vault());
            let end = flow::run(&f, secret.as_deref(), &Halt::default());
            let _ = tx.send((f.id, end));
            events::ready(dock)
        });
        self.links_changed()
    }
    pub fn hook(&mut self, what: Do) {
        let mut c = self.c.clone();
        match what {
            Do::Run(id) => {
                if let Some(f) = c.hooks.list.into_iter().find(|f| f.id == id) {
                    self.hook_run(f)
                }
            }
            Do::RunAt(i) => {
                if let Some(f) = c.hooks.list.into_iter().nth(i) {
                    self.hook_run(f)
                }
            }
            Do::New => {
                if c.hooks.list.len() >= flow::MOST {
                    self.panel.status = say!(
                        "Hasta {} automatizaciones",
                        "Up to {} automations",
                        flow::MOST
                    );
                    return self.panel();
                }
                let n = c.hooks.list.len() + 1;
                c.hooks.list.push(Flow {
                    id: fresh_id(&c.hooks.list),
                    name: say!("Automatización {n}", "Automation {n}"),
                    ..Default::default()
                });
                self.save(c);
                self.show(View::Flow(n - 1))
            }
            Do::Edit(i) => {
                if i < c.hooks.list.len() {
                    self.show(View::Flow(i))
                }
            }
            Do::Drop(i) => {
                if i < c.hooks.list.len() {
                    c.hooks.list.remove(i);
                    self.save(c);
                    self.show(View::Rows)
                }
            }
            Do::Icon(i, name) => {
                if let Some(f) = c.hooks.list.get_mut(i) {
                    f.icon = name.into();
                    self.save(c)
                }
            }
            Do::Method(i, name) => {
                if let Some(f) = c.hooks.list.get_mut(i) {
                    f.method = name.into();
                    self.save(c)
                }
            }
            Do::Copy(r) => {
                let token = vault::get(BOX).unwrap_or_default();
                let text = r.text(c.hooks.port, &token);
                let ok = if r == Recipe::Token {
                    !token.is_empty() && recovery::copy_private(self.popup, &text)
                } else {
                    recovery::copy(self.popup, &text)
                };
                self.panel.status = if ok {
                    r.how()
                } else {
                    tr!("No se pudo copiar")
                }
                .into();
                self.panel()
            }
            Do::Renew => {
                vault::forget(BOX);
                self.mail_start();
                self.panel.status =
                    tr!("Ficha nueva. Los programas que usaban la anterior ya no entran").into();
                self.links_changed()
            }
            Do::Try => self.mail_try(),
            Do::Forget(name) => self.keep_key(&name, ""),
            Do::Look => {
                self.flows_start();
                self.links_changed()
            }
            Do::Topic => {
                self.topic_start();
                self.links_changed()
            }
            Do::Link(url) => {
                if crate::mind::mark::site(&url).is_some() {
                    shell::launch(&url)
                }
            }
        }
    }
    /// Se manda un aviso a sí mismo por la red, como lo haría otro programa.
    fn mail_try(&mut self) {
        let Some((s, _, tx)) = &self.hooks.server else {
            return;
        };
        let (port, tx, dock) = (s.port, tx.clone(), self.dock as isize);
        let body = serde_json::json!({
            "title": tr!("Los avisos llegan bien"),
            "text": tr!("Así se ve uno de otro programa"),
            "from": "VEIL", "icon": "check", "key": "prueba",
        });
        std::thread::spawn(move || {
            let key = format!("Bearer {}", vault::get(BOX).unwrap_or_default());
            let r = net::Request::json(&format!("http://127.0.0.1:{port}/v1/news"), &body);
            let end = match r.with("Authorization", &key).wait(5).send() {
                Ok(r) if r.ok() => Ok(()),
                Ok(r) => Err(say!(
                    "El aviso no entró ({})",
                    "The alert didn’t get in ({})",
                    r.status
                )),
                Err(e) => Err(e.text()),
            };
            let _ = tx.send(Heard::Tried(end));
            events::ready(dock)
        });
    }
    /// La clave que se escribió en un campo: va al almacén y a ningún otro lado.
    pub fn keep_key(&mut self, name: &str, text: &str) {
        let text = text.trim();
        // Suele copiarse con el nombre de la cabecera adelante.
        let own = if name.starts_with("automatizacion") {
            text
        } else {
            text.strip_prefix("Bearer ").unwrap_or(text).trim()
        };
        self.panel.status = if vault::set(name, own) {
            if own.is_empty() {
                tr!("Clave borrada")
            } else {
                tr!("Clave guardada en el almacén de Windows")
            }
        } else {
            tr!("Windows no aceptó esa clave")
        }
        .into();
        match name {
            "n8n" => self.flows_start(),
            "ntfy" => self.topic_start(),
            "claude" | "openrouter" | "openai" | "nvidia" | "compatible" => {
                self.mind.health = Health::default();
                self.fill_mind();
                // Con la clave puesta ya se puede elegir: la lista se busca sola.
                if !own.is_empty() && self.c.mind.who().id() == name {
                    return self.think(crate::mind::Do::Models);
                }
            }
            _ => {}
        }
        self.links_changed()
    }
    /// Lo que muestra Personalización → Conexiones, si está a la vista.
    pub fn links_changed(&mut self) {
        self.island_changed();
        let page = self.on_page(crate::Page::Settings);
        if page && self.panel.section == section::LINKS {
            self.on(true, |ui| {
                ui.fill_links();
                ui.panel()
            })
        }
    }
    pub fn fill_links(&mut self) {
        self.fill_voice();
        let list = self.c.hooks.list.iter();
        let keys = ["claude", "openrouter", "openai", "nvidia", "compatible"];
        let keys = keys.into_iter().chain(["n8n", "ntfy"]).map(str::to_owned);
        let keys: Vec<_> = keys.chain(list.map(Flow::vault)).collect();
        let web = &mut self.panel.web;
        web.keys = keys
            .into_iter()
            .filter_map(|k| Some((k.clone(), vault::hint(&k)?)))
            .collect();
        web.mind = self.mind.health.clone();
        web.models = self.mind.models.clone();
        let own = crate::mind::plan::account();
        web.fresh = own.as_ref().is_some_and(|a| !a.told);
        web.ended = crate::mind::plan::ended().is_some();
        web.account = own.map(|a| a.email);
        web.entering = self.mind.entering;
        web.left = self.mind.left;
        web.mail = self.hooks.mail.clone();
        web.last = self.hooks.last.clone();
        web.flows = self.hooks.flows.clone();
        web.seen = self.hooks.seen.clone();
        web.topic = self.hooks.topic.clone();
        web.results = self.hooks.results.clone()
    }
    /// Borra las claves y lo que quedó en memoria. Lo que las usaba deja de andar.
    pub fn hooks_forget(&mut self) {
        // Si está entrando a ChatGPT, primero se deja: lo que llegue después no se guarda.
        self.mind_quit();
        if let Some(bye) = crate::mind::plan::wipe() {
            std::thread::spawn(bye);
        }
        self.hooks.last = None;
        self.hooks.results.clear();
        self.mind_forget();
        self.mail_start();
        self.flows_start();
        self.topic_start();
        self.links_changed()
    }
}
impl State {
    fn gone(&mut self, f: &Flow) {
        vault::forget(&f.vault());
        self.results.retain(|r| r.0 != f.id)
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn valid_settings() {
        let h = Hooks::default();
        assert!(h.valid() && !h.on && !h.flows && !h.topics);
        let bad = |f: &dyn Fn(&mut Hooks)| {
            let mut own = Hooks::default();
            f(&mut own);
            !own.valid()
        };
        assert!(bad(&|h| h.port = 80));
        assert!(bad(&|h| h.topic = "a/b".into()));
        assert!(bad(&|h| h.flows_at = "http://ejemplo.com".into()));
        let one = Flow {
            id: "a".into(),
            name: "x".into(),
            ..Default::default()
        };
        assert!(bad(&|h| h.list = vec![one.clone(), one.clone()]));
        assert_ne!(fresh_id(&[]), "");
    }
    #[test]
    fn days_in_words() {
        assert!(day_text(2026, 12, 30).to_lowercase().starts_with("mi"));
        assert!(day_text(2027, 1, 1).to_lowercase().starts_with("vi"));
    }
}
