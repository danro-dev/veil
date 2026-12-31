//! Lo que el calendario hace andando: leer al arrancar, avisar a su hora y bajar las suscripciones.
//! Todo lo que espera va en un hilo aparte y vuelve por un canal.
use super::{
    event, feed, here, ics, now,
    remind::{Call, Watch},
    say, sense,
    store::{self, Book, Feed, Item, Key},
    time::{clock_of, day_of, Wall, DAY},
    words,
    zone::Zone,
    Agenda, Coming, Def, Do, Happening, FIRST, MOST,
};
use crate::{
    island::{Live, News},
    panel::Action,
    vault, Ui,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    time::Duration,
};

/// Días que se tienen a mano para la barra, la isla y los widgets.
const SOON: i64 = 45;
pub const GLYPH: &str = "\u{e787}";

/// Una respuesta de un hilo.
enum Word {
    Loaded(Box<Book>),
    Fed(String, Feed, Option<Vec<event::Event>>),
}
pub struct State {
    /// Los calendarios ya están en memoria.
    pub ready: bool,
    started: bool,
    talk: (Sender<Word>, Receiver<Word>),
    stop: Arc<AtomicBool>,
    watch: Watch,
    /// Lo que sigue, con el libro del que salió y hasta cuándo vale.
    soon: Vec<Item>,
    rev: u32,
    until: i64,
    minute: i64,
    seen: Agenda,
    /// Lo próximo para la barra.
    pub coming: Option<Coming>,
    /// Cuántas veces se avisó.
    pub calls: u32,
}
impl Default for State {
    fn default() -> Self {
        Self {
            ready: false,
            started: false,
            talk: channel(),
            stop: Default::default(),
            watch: Default::default(),
            soon: vec![],
            rev: 0,
            until: 0,
            minute: 0,
            seen: Default::default(),
            coming: None,
            calls: 0,
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl State {
    /// Corta lo que se esté bajando. Lo próximo empieza de nuevo.
    pub fn stop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        self.stop = Default::default();
        // Y lo que ya venía en camino se pierde.
        self.talk = std::sync::mpsc::channel()
    }
    /// Olvida los recordatorios: eran de eventos que ya no están.
    pub fn forget(&mut self) {
        self.watch = Watch::open(Some(folder().join("avisos.toml")), now());
        self.soon.clear()
    }
    /// Lo que sigue o está pasando, en orden, hasta `most`.
    pub fn next(&self, most: usize) -> Vec<Happening> {
        self.items().take(most).map(Happening::from).collect()
    }
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        let now = now();
        let on = move |i: &&Item| i.end.max(i.start + 60) > now;
        self.soon.iter().filter(on)
    }
    /// Lo que está por empezar o empezó recién, dentro de las próximas doce horas.
    pub fn coming(&self, twelve: bool) -> Option<Coming> {
        let now = now();
        let near = |i: &&Item| !i.band() && (now - 600..=now + 12 * 3600).contains(&i.start);
        let i = self.items().find(near)?;
        let left = i.start - now;
        let when = match left {
            ..=59 => tr!("Ahora").to_owned(),
            60..=3600 => say::away(left),
            _ => say::clock(clock_of(i.from), twelve),
        };
        Some(Coming {
            key: i.key.clone(),
            text: format!("{when} · {}", i.title()),
            color: i.color,
        })
    }
    /// Rehace la lista si algo cambió o si ya quedó vieja.
    pub fn fill(&mut self, now: i64) -> bool {
        let rev = super::with(|b| b.rev);
        if rev == self.rev && now < self.until && now > self.until - 7200 {
            return false;
        }
        self.soon = super::with(|b| b.between(now, now + SOON * DAY));
        self.soon.truncate(300);
        self.rev = rev;
        self.until = now + 3600;
        true
    }
    /// Con lo que ya haya en memoria, sin leer nada del equipo.
    #[cfg(test)]
    pub fn show(&mut self) {
        (self.ready, self.started, self.until) = (true, true, 0);
        self.fill(now());
    }
}
pub fn folder() -> PathBuf {
    crate::paths::root().join("agenda")
}
impl Ui {
    fn agenda_start(&mut self) {
        self.agenda.started = true;
        self.agenda.seen = self.c.agenda.clone();
        let (tx, dock) = (self.agenda.talk.0.clone(), self.dock as isize);
        let defs = self.c.agenda.defs();
        std::thread::spawn(move || {
            let book = Book::open(folder(), &defs, Zone::home());
            let _ = tx.send(Word::Loaded(Box::new(book)));
            crate::events::ready(dock)
        });
    }
    /// Espera a que esté leído. Casi siempre ya lo está: son milésimas al arrancar.
    pub fn agenda_wait(&mut self) {
        if !self.agenda.started {
            self.agenda_start()
        }
        while !self.agenda.ready {
            match self.agenda.talk.1.recv_timeout(Duration::from_secs(10)) {
                Ok(w) => self.agenda_take(w),
                Err(_) => return,
            }
        }
    }
    fn agenda_take(&mut self, w: Word) {
        match w {
            Word::Loaded(book) => {
                let bad = book.list.iter();
                let bad = bad.filter(|c| c.saved || c.fault.is_some());
                let bad: Vec<String> = bad.map(|c| c.name().to_owned()).collect();
                let lost = book.list.iter().any(|c| c.fault.is_some());
                super::change(|b| *b = *book);
                self.agenda.ready = true;
                let file = folder().join("avisos.toml");
                self.agenda.watch = Watch::open(Some(file), now());
                self.agenda_changed();
                if !bad.is_empty() {
                    self.news(News {
                        key: "agenda:roto".into(),
                        from: tr!("Calendario").into(),
                        glyph: "\u{e7ba}",
                        title: bad.join(", "),
                        text: if lost {
                            tr!("No se pudo leer el archivo. No se le escribe encima.")
                        } else {
                            tr!("El archivo estaba dañado: se abrió la copia anterior.")
                        }
                        .into(),
                        stays: true,
                        acts: vec![(tr!("Ver").into(), Action::Agenda(Do::Open(None)))],
                        ..Default::default()
                    })
                }
            }
            Word::Fed(id, feed, events) => {
                let named: String = feed.name.chars().take(60).collect();
                super::change(|b| b.fed_with(&id, feed, events));
                // El nombre que trae el calendario, si la persona no le puso otro.
                let bare = |d: &Def| d.id == id && d.name.is_empty();
                if !named.is_empty() && self.c.agenda.calendars.iter().any(bare) {
                    let mut c = self.c.clone();
                    let mut list = c.agenda.calendars.iter_mut();
                    if let Some(d) = list.find(|d| bare(d)) {
                        d.name = named
                    }
                    self.keep(c, false);
                }
                self.agenda_changed()
            }
        }
    }
    /// Llegó algo de un hilo del calendario. Devuelve si hay que volver a dibujar.
    pub fn agenda_ready(&mut self) -> bool {
        let mut any = false;
        while let Ok(w) = self.agenda.talk.1.try_recv() {
            self.agenda_take(w);
            any = true
        }
        any
    }
    /// Cambió algún evento o ajuste: se rehace lo que depende de ellos.
    pub fn agenda_changed(&mut self) {
        if !self.agenda.ready {
            return;
        }
        let now = now();
        if self.agenda.seen != self.c.agenda {
            self.agenda.seen = self.c.agenda.clone();
            let defs = self.c.agenda.defs();
            super::change(|b| b.arrange(&defs))
        }
        if self.agenda.fill(now) {
            self.desk_paint_kind("calendar")
        }
        let on = self.c.agenda.alerts;
        super::with(|b| self.agenda.watch.renew(b, now, on));
        self.agenda_live(now)
    }
    /// Un pulso cada dos segundos, para los recordatorios.
    pub fn agenda_tick(&mut self) {
        if !self.agenda.started {
            return self.agenda_start();
        }
        if !self.agenda.ready {
            return;
        }
        let now = now();
        if self.agenda.seen != self.c.agenda {
            self.agenda_changed()
        }
        let on = self.c.agenda.alerts;
        if self.agenda.watch.old(now) {
            super::with(|b| self.agenda.watch.build(b, now, on))
        }
        for call in self.agenda.watch.due(now) {
            self.agenda_call(call, now)
        }
        if self.agenda.minute == now / 60 {
            return;
        }
        self.agenda.minute = now / 60;
        // Un viaje o un cambio en la configuración de Windows corren las horas de acá.
        let home = Zone::home();
        if super::with(|b| b.home != home) {
            super::change(|b| b.settle(home));
            self.agenda_changed()
        }
        self.agenda.fill(now);
        self.agenda_live(now);
        self.board_minute();
        self.agenda_feeds(false)
    }
    /// Pide lo nuevo de los calendarios suscritos: los que ya toca, o todos.
    pub fn agenda_feeds(&mut self, all: bool) {
        let now = now();
        self.agenda_fetch(|c| all || c.def.on && now >= c.feed.due())
    }
    pub fn agenda_fetch(&mut self, which: impl Fn(&store::Calendar) -> bool) {
        let now = now();
        let mut ask = vec![];
        let dir = super::change(|b| {
            let feeds = b.list.iter_mut().filter(|c| c.def.feed && !c.feed.busy);
            for c in feeds.filter(|c| which(c)) {
                c.feed.busy = true;
                ask.push((c.def.id.clone(), c.feed.clone()))
            }
            b.dir.clone()
        });
        for (id, feed) in ask {
            let (tx, stop) = (self.agenda.talk.0.clone(), self.agenda.stop.clone());
            let (dir, dock) = (dir.clone(), self.dock as isize);
            std::thread::spawn(move || {
                let url = vault::get(&feed::secret(&id));
                let (feed, events) = feed::update(dir.as_deref(), &id, url, feed, now, &stop);
                let _ = tx.send(Word::Fed(id, feed, events));
                crate::events::ready(dock)
            });
        }
    }
    /// «Mañana 15:30», o el día solo.
    pub fn agenda_when(&self, i: &Item) -> String {
        let (day, today) = (day_of(i.from), here().0);
        let clock = say::clock(clock_of(i.from), self.c.clock12);
        match (i.whole, day == today) {
            (true, _) => say::near(day, today),
            (_, true) => clock,
            _ => format!("{} {clock}", say::near(day, today)),
        }
    }
    fn agenda_call(&mut self, call: Call, now: i64) {
        self.agenda.calls += 1;
        let see = |k: &Key| (tr!("Ver").to_owned(), Action::Agenda(Do::Show(k.clone())));
        let list = |l: &[Item]| {
            let some = l.iter().take(3);
            let some = some.map(|i| format!("{} {}", self.agenda_when(i), i.title()));
            let some = some.collect::<Vec<_>>().join(" · ");
            match l.len().saturating_sub(3) {
                0 => some,
                n => say!("{some} y {n} más", "{some} and {n} more"),
            }
        };
        let mut news = News {
            from: tr!("Calendario").into(),
            glyph: GLYPH,
            stays: true,
            ..Default::default()
        };
        match call {
            Call::One(i) => {
                let left = i.start - now;
                let mut text = vec![];
                if !i.whole {
                    text.push(if left < -60 {
                        tr!("Ya empezó").to_owned()
                    } else {
                        say::away(left)
                    })
                }
                text.push(self.agenda_when(&i));
                if !i.place.is_empty() && ics::web(&i.place).is_none() {
                    text.push(i.place.clone())
                }
                news.key = format!("agenda:{}", i.key.text());
                news.title = i.title().into();
                news.text = text.join(" · ");
                news.color = Some(i.color);
                news.acts = vec![see(&i.key)];
                if !i.link.is_empty() {
                    let go = Action::Agenda(Do::Join(i.link.clone()));
                    news.acts.push((tr!("Entrar").into(), go))
                }
                let later = Action::Agenda(Do::Snooze(i.key.clone()));
                news.acts.push((tr!("Posponer 5 min").into(), later))
            }
            Call::Many(l) => {
                news.key = "agenda:varios".into();
                news.title = say!("{} eventos", "{} events", l.len());
                news.text = list(&l);
                news.acts = vec![see(&l[0].key)]
            }
            Call::Missed(l) => {
                news.key = "agenda:perdidos".into();
                news.title = tr!("Mientras no estabas").into();
                news.text = list(&l);
                news.acts = vec![see(&l[0].key)]
            }
        }
        self.news(news)
    }
    /// El que empieza dentro de una hora, con su cuenta atrás.
    fn agenda_live(&mut self, now: i64) {
        let coming = self.agenda.coming(self.c.clock12);
        if coming != self.agenda.coming {
            self.agenda.coming = coming;
            self.topbar()
        }
        let near = |i: &&Item| !i.band() && (-300..=3600).contains(&(i.start - now));
        let next = self.agenda.soon.iter().find(near);
        let next = next.filter(|_| self.c.agenda.alerts).map(|i| {
            let left = i.start - now;
            Live {
                glyph: GLYPH,
                title: i.title().into(),
                detail: say::away(left),
                part: Some((1. - left as f32 / 3600.).clamp(0., 1.)),
                color: Some(i.color),
                act: Some(Action::Agenda(Do::Show(i.key.clone()))),
            }
        });
        self.live("agenda", next)
    }
    pub fn agenda_do(&mut self, what: Do) {
        match what {
            Do::Refresh => {
                self.agenda_wait();
                if super::with(|b| b.list.iter().all(|c| !c.def.feed)) {
                    return self.tell(GLYPH, tr!("No hay calendarios suscritos"), None);
                }
                self.agenda_feeds(true);
                if self.opened() {
                    self.panel()
                }
            }
            Do::Snooze(key) => {
                self.agenda_wait();
                if let Some(i) = super::with(|b| b.find_item(&key)) {
                    self.agenda.watch.snooze(i, now(), 5);
                    self.tell(GLYPH, tr!("Te aviso en 5 minutos"), None)
                }
            }
            Do::Join(link) => {
                // Puede venir de un archivo ajeno: solo se abren direcciones de internet.
                if let Some(link) = ics::web(&link) {
                    self.action(Action::Launch(link.into()))
                }
            }
            Do::Add(text) => self.agenda_add(&text),
            Do::Open(day) => self.board_open(day),
            Do::Show(key) => self.board_event(&key),
            Do::New => self.board_new(),
            Do::Quick(text) => self.board_quick(&text),
            Do::Page(what) => self.board_do(what),
            Do::Own(what) => self.agenda_own(what),
        }
    }
    /// En qué calendario va lo nuevo: el nombrado, el último usado o el primero.
    pub fn agenda_target(&self, name: &str) -> String {
        let name = crate::rank::fold(name);
        super::with(|b| {
            let like = |c: &&store::Calendar| {
                let own = crate::rank::fold(c.name()).replace(' ', "-");
                !name.is_empty() && own.starts_with(&name)
            };
            let named = b.owned().find(like);
            let shown = named.or_else(|| b.owned().find(|c| c.def.on));
            let any = shown.or_else(|| b.owned().next());
            any.map_or(FIRST.into(), |c| c.def.id.clone())
        })
    }
    /// Un evento con sus datos ya sabidos, para el asistente. `start` es la hora de este equipo; sin
    /// `minutes`, dura todo el día; sin `remind`, avisa como lo tenga elegido la persona. Queda en
    /// el calendario de siempre y se puede deshacer desde la página.
    pub fn agenda_create_event(
        &mut self,
        title: &str,
        place: &str,
        start: Wall,
        minutes: Option<u32>,
        rule: Option<super::rule::Rule>,
        remind: Option<i32>,
    ) -> Result<Key, String> {
        self.agenda_wait();
        let clean = |s: &str| -> String {
            let s: String = s.chars().filter(|c| !c.is_control()).take(200).collect();
            s.trim().into()
        };
        let title = clean(title);
        if title.is_empty() {
            return Err(tr!("Falta el título").into());
        }
        let home = super::with(|b| b.home.clone());
        let e = event::Event {
            uid: event::uid(),
            title,
            place: clean(place),
            whole: minutes.is_none(),
            start,
            long: minutes.map_or(DAY, |m| i64::from(m.min(60 * 24 * 30)) * 60),
            zone: home,
            rule,
            alarms: remind.or(self.c.agenda.remind()).into_iter().collect(),
            ..Default::default()
        };
        let cal = self.agenda_target("");
        let key = super::change(|b| b.add(&cal, e))?;
        self.agenda_changed();
        Ok(key)
    }
    fn agenda_add(&mut self, text: &str) {
        self.agenda_wait();
        let how = sense();
        let heard = words::hear(text, how);
        let home = super::with(|b| b.home.clone());
        let e = heard.event(&how, &home, self.c.agenda.remind());
        let cal = self.agenda_target(&heard.calendar);
        let title = e.title.clone();
        match super::change(|b| b.add(&cal, e)) {
            Ok(key) => {
                let when = super::with(|b| b.find_item(&key));
                let when = when.map(|i| self.agenda_when(&i)).unwrap_or_default();
                self.agenda_changed();
                self.news(News {
                    key: format!("agenda:{}", key.text()),
                    from: tr!("Calendario").into(),
                    glyph: GLYPH,
                    title,
                    text: say!("Agregado: {when}", "Added: {when}"),
                    acts: vec![(tr!("Ver").into(), Action::Agenda(Do::Show(key)))],
                    ..Default::default()
                })
            }
            Err(why) => self.tell("\u{e7ba}", &why, None),
        }
    }
    /// Los calendarios como están ahora, para guardarlos en config.toml con un cambio.
    pub fn agenda_defs(&mut self, record: bool, f: impl FnOnce(&mut Vec<Def>)) -> bool {
        let mut list: Vec<Def> = super::with(|b| {
            let one = |c: &store::Calendar| Def {
                // Una suscripción sin nombre propio espera el que traiga.
                name: match c.def.feed {
                    true => c.def.name.clone(),
                    false => c.name().chars().take(60).collect(),
                },
                color: crate::themes::text(c.color),
                ..c.def.clone()
            };
            b.list.iter().map(one).collect()
        });
        f(&mut list);
        list.truncate(MOST);
        let mut c = self.c.clone();
        c.agenda.calendars = list;
        let done = c.agenda.valid() && self.keep(c, record);
        self.agenda_changed();
        done
    }
    /// Antes de mostrar: todo leído y con lo que otro programa haya cambiado.
    pub fn agenda_look(&mut self) {
        self.agenda_wait();
        super::change(|b| {
            let own: Vec<String> = b.owned().map(|c| c.def.id.clone()).collect();
            own.iter().for_each(|id| b.refresh(id))
        });
        self.agenda_changed()
    }
}
