//! La isla: una pieza arriba, en el centro, que muestra lo que está pasando y avisa lo que llega.
//! Lo demás de VEIL solo conoce dos cosas: `news`, algo que llegó y se va, y `live`, algo que está en
//! marcha y se queda hasta que termina.
//!
//! Es siempre la misma pieza que cambia de forma. `facts` junta lo que hay para mostrar, `paint` y
//! `board` lo dibujan sin saber de ventanas, `motion` mueve la forma y `window` la pone en pantalla
//! y atiende el puntero y el teclado.
use crate::{ambient, desk::Text, panel::Action, Ui};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, time::Instant};

mod board;
mod drop;
mod facts;
mod joint;
mod motion;
mod paint;
#[cfg(debug_assertions)]
mod preview;
#[cfg(debug_assertions)]
pub use preview::talk;
mod privacy;
mod shelf;
mod speak;
mod window;
pub use drop::{listen, Registration, Shared as Inbox, NEWS as DROPPED};
pub use motion::{outline, FRAME};
#[cfg(debug_assertions)]
pub use paint::Face;
pub use privacy::keys;
pub use shelf::Do as Hold;

/// Lo que se puede mostrar en reposo, avisar y poner en «Ahora».
pub const RESTS: [&str; 7] = [
    "music", "timer", "agenda", "mind", "hooks", "awake", "devices",
];
pub const TELLS: [&str; 5] = ["windows", "battery", "audio", "song", "copied"];
pub const BLOCKS: [&str; 5] = ["music", "actions", "timer", "agenda", "weather"];

/// Los mismos, con su nombre.
pub fn rests() -> [(&'static str, &'static str); 7] {
    let names = [
        tr!("Música"),
        tr!("Temporizador"),
        tr!("Próximo evento"),
        tr!("Asistente"),
        tr!("Automatizaciones"),
        tr!("Mantener despierto"),
        tr!("Mic y cámara"),
    ];
    std::array::from_fn(|i| (RESTS[i], names[i]))
}
pub fn tells() -> [(&'static str, &'static str); 5] {
    let names = [
        "Windows",
        tr!("Batería"),
        tr!("Salida de audio"),
        tr!("Canción nueva"),
        tr!("Texto copiado"),
    ];
    std::array::from_fn(|i| (TELLS[i], names[i]))
}
pub fn blocks() -> [(&'static str, &'static str); 5] {
    let names = [
        tr!("Música"),
        tr!("Acciones"),
        tr!("Temporizador"),
        tr!("Próximo evento"),
        tr!("Clima"),
    ];
    std::array::from_fn(|i| (BLOCKS[i], names[i]))
}
/// Los colores que puede tener, con su nombre.
pub fn colors() -> [(&'static str, &'static str); 3] {
    [
        ("black", crate::lang::pick("Negra", "Black")),
        ("bar", tr!("Como la barra")),
        ("glass", tr!("Cristal")),
    ]
}
fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).into()).collect()
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Island {
    pub on: bool,
    /// notch o pill.
    pub style: String,
    /// De qué color es: black, bar (el tema, como la barra) o glass (el tema, con su opacidad).
    pub color: String,
    /// Cuánto tapa lo que tiene detrás. 1 es opaca.
    pub tint: f32,
    /// small, normal o large.
    pub size: String,
    /// Sin nada en marcha se esconde hasta acercar el puntero.
    pub hide: bool,
    /// main o pointer.
    pub screen: String,
    /// click o hover.
    pub open: String,
    /// Segundos que se queda un aviso.
    pub stay: u8,
    pub sound: bool,
    /// El volumen y el brillo salen acá y no en el indicador.
    pub osd: bool,
    /// Lo que se muestra en reposo, lo más importante primero.
    pub rest: Vec<String>,
    /// Lo que avisa, además de lo propio de VEIL.
    pub tell: Vec<String>,
    /// Lo que hay en «Ahora».
    pub board: Vec<String>,
    /// Orígenes que van a la bandeja sin avisar.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mute: Vec<String>,
    /// No molestar hasta apagarlo, y con horario.
    pub silent: bool,
    pub hours: bool,
    pub from: String,
    pub to: String,
}
impl Default for Island {
    fn default() -> Self {
        Self {
            on: true,
            style: "notch".into(),
            color: "black".into(),
            tint: 1.,
            size: "normal".into(),
            hide: false,
            screen: "main".into(),
            open: "click".into(),
            stay: 4,
            sound: false,
            osd: true,
            rest: list(&RESTS),
            tell: list(&["windows", "battery", "audio"]),
            board: list(&BLOCKS),
            mute: vec![],
            silent: false,
            hours: false,
            from: "22:00".into(),
            to: "07:00".into(),
        }
    }
}
impl Island {
    pub fn valid(&self) -> bool {
        let known = |own: &[String], all: &[&str]| {
            own.len() <= all.len() && own.iter().all(|v| all.contains(&v.as_str()))
        };
        matches!(self.style.as_str(), "notch" | "pill")
            && matches!(self.color.as_str(), "black" | "bar" | "glass")
            && matches!(self.size.as_str(), "small" | "normal" | "large")
            && matches!(self.screen.as_str(), "main" | "pointer")
            && matches!(self.open.as_str(), "click" | "hover")
            && (2..=15).contains(&self.stay)
            && known(&self.rest, &RESTS)
            && known(&self.tell, &TELLS)
            && known(&self.board, &BLOCKS)
            && self.mute.len() <= MUTES
            && [&self.from, &self.to]
                .iter()
                .all(|v| ambient::minutes(v).is_some())
    }
    fn has(own: &[String], key: &str) -> bool {
        own.iter().any(|v| v == key)
    }
    pub fn tells(&self, key: &str) -> bool {
        Self::has(&self.tell, key)
    }
    /// Pegada al borde de arriba, por encima de la barra.
    pub fn glued(&self) -> bool {
        self.style == "notch"
    }
    /// Negra con cualquier tema, como la pieza que imita.
    pub fn black(&self) -> bool {
        self.color == "black"
    }
    /// Un cristal que no deja ver nada parecería que no hizo caso: al elegirlo se aclara.
    pub fn clear_up(&mut self) {
        if self.color == "glass" && self.tint > 0.9 {
            self.tint = 0.7
        }
    }
    /// No molestar en este minuto del día.
    pub fn hushed(&self, minute: u32) -> bool {
        self.silent || self.hours && ambient::night(minute, &self.to, &self.from)
    }
    pub fn muted(&self, from: &str) -> bool {
        self.mute.iter().any(|m| m.eq_ignore_ascii_case(from))
    }
    /// Las tres listas que se prenden de a una cosa.
    fn part(&mut self, part: Part) -> (&mut Vec<String>, &'static [&'static str]) {
        match part {
            Part::Rest => (&mut self.rest, &RESTS),
            Part::Tell => (&mut self.tell, &TELLS),
            Part::Board => (&mut self.board, &BLOCKS),
        }
    }
    /// Pone o saca una cosa. Al volver ocupa su lugar de fábrica, sin tocar el orden del resto.
    fn flip(&mut self, part: Part, key: &str) {
        let (own, all) = self.part(part);
        if let Some(i) = own.iter().position(|v| v == key) {
            own.remove(i);
            return;
        }
        let place = |k: &str| all.iter().position(|v| *v == k);
        let Some(rank) = place(key) else { return };
        let at = own.iter().position(|v| place(v) > Some(rank));
        own.insert(at.unwrap_or(own.len()), key.into())
    }
}
/// Orígenes silenciados que se guardan como mucho.
const MUTES: usize = 100;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Rest,
    Tell,
    Board,
}
/// Algo que llegó: se muestra unos segundos y queda en la lista de la isla.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    /// Otra con la misma clave la reemplaza en vez de sumarse. Vacía, siempre es nueva.
    pub key: String,
    /// De quién es: «Calendario», «n8n», el nombre de una aplicación.
    pub from: String,
    /// Letra de Segoe Fluent Icons.
    pub glyph: &'static str,
    pub title: String,
    pub text: String,
    pub color: Option<u32>,
    /// Se queda a la vista hasta que la persona la saque.
    pub stays: bool,
    /// Lo que se puede hacer con ella: nombre y acción. La primera es la de tocarla entera.
    pub acts: Vec<(String, Action)>,
}
/// Algo en marcha.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub glyph: &'static str,
    pub title: String,
    /// Lo que cambia: «2:31», «Paso 3 de 5».
    pub detail: String,
    /// De 0 a 1. Sin valor, solo se sabe que sigue.
    pub part: Option<f32>,
    pub color: Option<u32>,
    pub act: Option<Action>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Now,
    Tray,
    Agenda,
    Mind,
    Links,
    Shelf,
}
impl Tab {
    pub const ALL: [Self; 6] = [
        Self::Now,
        Self::Tray,
        Self::Agenda,
        Self::Mind,
        Self::Links,
        Self::Shelf,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Now => tr!("Ahora"),
            Self::Tray => tr!("Avisos"),
            Self::Agenda => tr!("Agenda"),
            Self::Mind => tr!("Asistente"),
            Self::Links => tr!("Conexiones"),
            Self::Shelf => tr!("Estante"),
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Now => "\u{e80f}",
            Self::Tray => "\u{ea8f}",
            Self::Agenda => "\u{e787}",
            Self::Mind => "\u{e8bd}",
            Self::Links => "\u{e945}",
            Self::Shelf => "\u{e7b8}",
        }
    }
    fn step(self, by: i32) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap_or(0) as i32;
        Self::ALL[(i + by).clamp(0, Self::ALL.len() as i32 - 1) as usize]
    }
}
/// Lo que se le puede pedir a la isla.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Abrirla o cerrarla.
    Toggle,
    Show(Tab),
    #[cfg(debug_assertions)]
    Close,
    /// Guardar el aviso que está a la vista.
    Fold,
    /// Entrar a una reunión.
    Join(String),
    /// No molestar, hasta apagarlo.
    Silent,
    /// No molestar por estos minutos.
    Hush(u32),
    /// Sacar un aviso propio, todos los de un origen, o todos.
    Drop(u64),
    DropFrom(String),
    Clear,
    /// Que un origen avise o deje de avisar.
    Mute(String),
    Unmute(usize),
    /// Apretar un botón del aviso que está a la vista.
    Press(usize),
    /// Empezar a escribir en el campo de la solapa.
    Write,
    Ask,
    /// Llevar la canción a donde está el puntero.
    Seek,
    Hold(Hold),
    Flip(Part, &'static str),
    Stay(u8),
    /// Un aviso de muestra, para ver cómo se comporta.
    Try,
}
/// Un aviso propio que sigue en la bandeja.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub id: u64,
    pub news: News,
    /// Segundos desde 1970.
    pub at: i64,
}
/// Lo que está desplegado o espera su turno.
#[derive(Clone)]
pub struct Toast {
    pub news: News,
    /// Cuántos seguidos hubo del mismo origen.
    pub count: u32,
    /// Aplicación cuyo icono lleva.
    pub icon: Option<String>,
    /// El que quedó en la bandeja, para sacarlo junto.
    pub kept: Option<u64>,
    pub notice: Option<u32>,
    /// La tapa de una canción.
    pub cover: Option<std::sync::Arc<crate::media::Cover>>,
}
impl Toast {
    pub fn new(news: News) -> Self {
        Self {
            news,
            count: 1,
            icon: None,
            kept: None,
            notice: None,
            cover: None,
        }
    }
    /// Un renglón solo, sin origen: «Copiado», «Despierto 1 h».
    pub fn short(&self) -> bool {
        self.news.from.is_empty() && self.news.text.is_empty() && self.news.acts.is_empty()
    }
}
/// Volumen o brillo: icono, valor y si está apagado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub glyph: &'static str,
    pub value: u8,
    pub off: bool,
}
/// Avisos propios que se guardan, y los que esperan para desplegarse.
const KEEP: usize = 100;
const LINE: usize = 5;
#[derive(Default)]
pub struct State {
    pub live: Vec<(&'static str, Live)>,
    /// El más nuevo primero.
    pub kept: Vec<Kept>,
    last: u64,
    pub line: VecDeque<Toast>,
    pub toast: Option<Toast>,
    pub level: Option<Level>,
    /// Hasta cuándo no molestar, en segundos desde 1970. No se guarda: al reiniciar se vuelve a avisar.
    pub hush: i64,
    pub open: bool,
    pub tab: Tab,
    /// Avisos que llegaron desde la última vez que se miró la bandeja.
    pub fresh: u32,
    /// Lo escrito en la bandeja y en el asistente.
    pub find: Text,
    pub ask: Text,
    pub shelf: shelf::Shelf,
    /// Avisos de Windows ya vistos. Nada hasta la primera lectura: los viejos no se avisan.
    seen: Option<Vec<u32>>,
    /// Si está enchufado y el último nivel de batería que se avisó.
    power: Option<(bool, u8)>,
    warned: Option<u8>,
    privacy: privacy::Watch,
    pub view: Option<window::View>,
    /// Cuándo se abrió por última vez, para no cerrarla con el mismo gesto.
    since: Option<Instant>,
}
impl State {
    /// Guarda uno propio. Con la misma clave reemplaza al anterior.
    fn keep(&mut self, news: News, at: i64) -> u64 {
        if !news.key.is_empty() {
            self.kept.retain(|k| k.news.key != news.key)
        }
        self.last += 1;
        self.kept.insert(
            0,
            Kept {
                id: self.last,
                news,
                at,
            },
        );
        self.kept.truncate(KEEP);
        self.last
    }
    /// Suma uno al que ya se ve o a la fila. Los seguidos del mismo origen se juntan en uno.
    fn queue(&mut self, new: Toast) {
        let same = |t: &Toast| {
            let (a, b) = (&t.news, &new.news);
            !a.key.is_empty() && a.key == b.key || !a.from.is_empty() && a.from == b.from
        };
        let old = self.toast.as_mut().filter(|t| same(t));
        let old = match old {
            Some(t) => Some(t),
            None => self.line.iter_mut().find(|t| same(t)),
        };
        if let Some(old) = old {
            // La misma noticia dicha otra vez no son dos.
            let again = !new.news.key.is_empty() && old.news.key == new.news.key;
            let count = old.count + u32::from(!again);
            *old = Toast { count, ..new };
            return;
        }
        // Un renglón corto cuenta algo que se acaba de hacer: no espera su turno ni vuelve después.
        let brief = |t: &Toast| t.short() && !t.news.stays;
        if self.toast.as_ref().is_some_and(brief) {
            self.toast = None
        }
        self.line.retain(|t| !brief(t));
        if self.line.len() >= LINE {
            self.line.pop_front();
        }
        self.line.push_back(new)
    }
}
impl Ui {
    /// Avisa algo que llegó. Con la isla apagada sale en el indicador breve.
    pub fn news(&mut self, n: News) {
        if !self.c.island.on {
            let text = if n.text.is_empty() {
                n.title
            } else {
                format!("{} · {}", n.title, n.text)
            };
            return self.tell(n.glyph, &text, n.color);
        }
        let id = self.island.keep(n.clone(), ambient::unix());
        let toast = Toast {
            kept: Some(id),
            ..Toast::new(n)
        };
        self.unfold(toast)
    }
    /// Pone, cambia o quita lo que está en marcha con esa clave.
    pub fn live(&mut self, key: &'static str, what: Option<Live>) {
        let old = self.island.live.iter().position(|l| l.0 == key);
        match (old, what) {
            // En su lugar: si no, dos cosas que cambian se turnarían de costado.
            (Some(i), Some(l)) if self.island.live[i].1 == l => return,
            (Some(i), Some(l)) => self.island.live[i].1 = l,
            (Some(i), None) => {
                self.island.live.remove(i);
            }
            (None, Some(l)) => self.island.live.push((key, l)),
            (None, None) => return,
        }
        self.island_changed()
    }
    /// Si ahora no hay que molestar: apagado a mano, por horario o por un rato.
    pub fn silent(&self) -> bool {
        self.c.island.hushed(ambient::now()) || ambient::unix() < self.island.hush
    }
    /// Cumple lo pedido desde la isla, un atajo, el buscador o Personalización.
    pub fn island(&mut self, what: Do) {
        match what {
            Do::Toggle if self.island.open => self.island_close(),
            Do::Toggle => self.island_open(None, true),
            Do::Show(tab) => self.island_open(Some(tab), true),
            #[cfg(debug_assertions)]
            Do::Close => self.island_close(),
            Do::Fold => return self.island_fold(),
            Do::Join(link) => {
                // Lo escribió quien invita: solo se abre si es una página.
                if link.starts_with("http") && crate::net::Address::parse(&link).is_some() {
                    self.island_close();
                    crate::shell::launch(&link)
                }
            }
            Do::Silent if self.island.hush > ambient::unix() => self.island.hush = 0,
            Do::Hush(minutes) => self.island.hush = ambient::unix() + minutes as i64 * 60,
            Do::Silent => {
                let mut c = self.c.clone();
                c.island.silent = !c.island.silent;
                self.save(c)
            }
            Do::Drop(id) => self.island.kept.retain(|k| k.id != id),
            Do::DropFrom(from) => {
                self.island.kept.retain(|k| k.news.from != from);
                let own = |n: &&crate::notices::Notice| n.name == from;
                let app = self.panel.notices.list.iter().find(own);
                if let Some(app) = app.map(|n| n.app.clone()) {
                    self.notice(crate::notices::Do::DropApp(app))
                }
            }
            Do::Clear => {
                self.island.kept.clear();
                if !self.panel.notices.list.is_empty() {
                    self.notice(crate::notices::Do::DropAll)
                }
            }
            Do::Mute(from) => {
                let mut c = self.c.clone();
                let own = &mut c.island.mute;
                match own.iter().position(|m| m.eq_ignore_ascii_case(&from)) {
                    Some(i) => {
                        own.remove(i);
                    }
                    None if own.len() < MUTES => own.push(from),
                    None => {}
                }
                self.save(c)
            }
            Do::Unmute(i) => {
                let mut c = self.c.clone();
                if i < c.island.mute.len() {
                    c.island.mute.remove(i);
                    self.save(c)
                }
            }
            Do::Press(i) => return self.island_press(i),
            Do::Write => return self.island_write(),
            Do::Ask => return self.island_ask(),
            // Se lleva con el puntero o con las flechas: apretarlo solo no dice a dónde.
            Do::Seek => return,
            Do::Hold(what) => return self.shelf_do(what),
            Do::Flip(part, key) => {
                let mut c = self.c.clone();
                c.island.flip(part, key);
                self.save(c)
            }
            Do::Try => {
                return self.unfold(Toast::new(News {
                    from: tr!("Isla").into(),
                    glyph: "\u{ea8f}",
                    title: tr!("Así se ve un aviso").into(),
                    text: tr!("Con el puntero encima se queda; deslizalo para sacarlo").into(),
                    ..Default::default()
                }))
            }
            Do::Stay(n) => {
                let mut c = self.c.clone();
                c.island.stay = n.clamp(2, 15);
                self.save(c)
            }
        }
        self.island_changed()
    }
}
#[cfg(test)]
mod test {
    use super::*;
    fn news(key: &str, from: &str, title: &str) -> News {
        News {
            key: key.into(),
            from: from.into(),
            title: title.into(),
            ..Default::default()
        }
    }
    #[test]
    fn keeps_the_newest_first() {
        let mut s = State::default();
        for i in 0..KEEP + 20 {
            s.keep(news("", "n8n", &i.to_string()), i as i64);
        }
        assert_eq!((s.kept.len(), s.kept[0].at), (KEEP, (KEEP + 19) as i64));
        s.keep(news("luz", "Casa", "uno"), 1);
        s.keep(news("luz", "Casa", "dos"), 2);
        let own: Vec<_> = s.kept.iter().filter(|k| k.news.key == "luz").collect();
        assert_eq!((own.len(), own[0].news.title.as_str()), (1, "dos"));
    }
    #[test]
    fn the_same_origin_is_one() {
        let mut s = State {
            toast: Some(Toast::new(news("", "Correo", "a"))),
            ..Default::default()
        };
        s.queue(Toast::new(news("", "Correo", "b")));
        s.queue(Toast::new(news("", "Correo", "c")));
        let now = s.toast.as_ref().map(|t| (t.count, t.news.title.as_str()));
        assert_eq!((now, s.line.len()), (Some((3, "c")), 0));
        // La misma clave cambia lo dicho sin contar otra.
        s.toast = Some(Toast::new(news("x", "n8n", "1 de 2")));
        s.queue(Toast::new(news("x", "n8n", "2 de 2")));
        assert_eq!(s.toast.as_ref().map(|t| t.count), Some(1));
        for i in 0..9 {
            s.queue(Toast::new(news("", &format!("app {i}"), "hola")))
        }
        assert_eq!(s.line.len(), LINE);
        assert_eq!(s.line[LINE - 1].news.from, "app 8");
    }
    #[test]
    fn a_short_line_never_waits() {
        let mut s = State {
            toast: Some(Toast::new(news("", "", "Copiado"))),
            ..Default::default()
        };
        s.queue(Toast::new(news("", "", "Despierto")));
        assert!(s.toast.is_none() && s.line.len() == 1);
        s.queue(Toast::new(news("", "Correo", "Hola")));
        assert_eq!(s.line.len(), 1);
    }
    #[test]
    fn lists_turn_on_and_off_in_order() {
        let mut c = Island::default();
        assert!(c.valid());
        c.flip(Part::Rest, "timer");
        assert_eq!(c.rest[..2], ["music", "agenda"]);
        c.flip(Part::Rest, "timer");
        assert_eq!(c.rest, list(&RESTS));
        c.flip(Part::Tell, "nada");
        assert!(c.valid());
        c.board.push("music".into());
        assert!(!c.valid());
        for bad in ["26:00", "", "x"] {
            let c = Island {
                from: bad.into(),
                ..Default::default()
            };
            assert!(!c.valid(), "{bad}")
        }
    }
    #[test]
    fn quiet_at_night() {
        let mut c = Island::default();
        assert!(!c.hushed(23 * 60));
        c.hours = true;
        assert!(c.hushed(23 * 60) && c.hushed(60) && !c.hushed(12 * 60) && !c.hushed(7 * 60));
        c.silent = true;
        assert!(c.hushed(12 * 60));
        c.mute.push("Correo".into());
        assert!(c.muted("correo") && !c.muted("Calendario"));
    }
}
