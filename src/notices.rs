//! Avisos de Windows. Se leen cada tanto porque un ejecutable común no puede suscribirse a los
//! cambios. Nada se guarda en disco.
use crate::{
    events,
    panel::{Action, Page},
    shell, Ui,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender},
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notices {
    pub on: bool,
    /// El texto se ve recién al pasar el puntero.
    pub hide: bool,
    /// Cantidad sobre el icono del dock.
    pub count: bool,
}
impl Default for Notices {
    fn default() -> Self {
        Self {
            on: false,
            hide: false,
            count: true,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub id: u32,
    /// Identificador de la aplicación, en minúsculas.
    pub app: String,
    pub name: String,
    pub title: String,
    pub text: String,
    /// Segundos desde 1970.
    pub at: i64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Access {
    /// Todavía no se preguntó.
    #[default]
    Unknown,
    Allowed,
    Denied,
    /// Windows no responde: no es una vía garantizada para un ejecutable común.
    Broken,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feed {
    pub access: Access,
    /// El más nuevo primero.
    pub list: Vec<Notice>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Encender la función desde la página.
    Start,
    Drop(u32),
    /// Todos los de una aplicación.
    DropApp(String),
    DropAll,
    Open(String),
}
/// Aplicaciones con sus avisos, en el orden del más nuevo de cada una.
pub fn groups(list: &[Notice]) -> Vec<(&str, Vec<&Notice>)> {
    let mut out: Vec<(&str, Vec<&Notice>)> = vec![];
    for n in list {
        match out.iter_mut().find(|g| g.0 == n.app) {
            Some(g) => g.1.push(n),
            None => out.push((&n.app, vec![n])),
        }
    }
    out
}
pub fn ago(seconds: i64) -> String {
    match seconds {
        ..60 => crate::lang::pick("ahora", "now").into(),
        60..3600 => say!("hace {} min", "{} min ago", seconds / 60),
        3600..86400 => say!("hace {} h", "{} h ago", seconds / 3600),
        _ => say!("hace {} d", "{} d ago", seconds / 86400),
    }
}
/// Si un aviso es de esta aplicación. Un programa clásico no publica el mismo identificador que
/// su ventana: en ese caso queda el nombre.
pub fn belongs(n: &Notice, a: &shell::Entry) -> bool {
    n.app == a.key || n.name.to_lowercase() == a.name.to_lowercase()
}
enum Order {
    Watch(bool),
    Remove(Vec<u32>),
}
pub struct Reader {
    orders: Sender<Order>,
    feeds: Receiver<Feed>,
}
impl Reader {
    fn new(dock: isize) -> Self {
        let (orders, work) = channel();
        let (out, feeds) = channel();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::*;
            let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            run(&work, &out, dock);
            if ready {
                unsafe { CoUninitialize() }
            }
        });
        Self { orders, feeds }
    }
}
fn run(work: &Receiver<Order>, out: &Sender<Feed>, dock: isize) {
    let (mut watching, mut asked, mut last) = (false, false, None::<Feed>);
    // Al abrir la página se relee todo: un aviso puede cambiar su texto.
    let mut whole = false;
    loop {
        // El permiso se pide con la página a la vista, y una sola vez.
        let ask = watching && !asked;
        asked |= watching;
        let known = last.as_ref().filter(|_| !whole);
        let feed = live::read(ask, known.map_or(&[], |f| &f.list));
        whole = false;
        if last.as_ref() != Some(&feed) {
            last = Some(feed.clone());
            if out.send(feed).is_err() {
                return;
            }
            events::ready(dock)
        }
        let wait = Duration::from_secs(if watching { 1 } else { 5 });
        match work.recv_timeout(wait) {
            Ok(order) => {
                for order in std::iter::once(order).chain(work.try_iter()) {
                    match order {
                        Order::Watch(on) => {
                            whole |= on;
                            watching = on
                        }
                        Order::Remove(ids) => live::remove(&ids),
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
mod live {
    use super::{Access, Feed, Notice};
    use windows::{
        core::Result,
        UI::Notifications::{Management::*, NotificationKinds, UserNotification},
    };
    /// Se consulta el permiso cada vez: si lo revocan, la lista llega vacía y sin error.
    /// El contenido se pide solo para lo nuevo: con 50 avisos, todo junto tarda un segundo.
    pub fn read(ask: bool, known: &[Notice]) -> Feed {
        let found = || -> Result<Feed> {
            let l = UserNotificationListener::Current()?;
            let mut status = l.GetAccessStatus()?;
            if status == UserNotificationListenerAccessStatus::Unspecified && ask {
                status = l.RequestAccessAsync()?.join()?
            }
            let access = match status {
                UserNotificationListenerAccessStatus::Allowed => Access::Allowed,
                UserNotificationListenerAccessStatus::Denied => Access::Denied,
                _ => Access::Unknown,
            };
            let mut list: Vec<_> = if access == Access::Allowed {
                let all = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
                let one = |n: UserNotification| {
                    let id = n.Id().ok()?;
                    let old = known.iter().find(|k| k.id == id).cloned();
                    old.or_else(|| notice(&n).ok())
                };
                all.into_iter().filter_map(one).collect()
            } else {
                vec![]
            };
            list.sort_by_key(|n| (-n.at, n.id));
            Ok(Feed { access, list })
        };
        found().unwrap_or(Feed {
            access: Access::Broken,
            list: vec![],
        })
    }
    fn notice(n: &UserNotification) -> Result<Notice> {
        let app = n.AppInfo()?;
        let mut lines = vec![];
        for binding in n.Notification()?.Visual()?.Bindings()? {
            for line in binding.GetTextElements()? {
                let line = line.Text()?.to_string();
                // Un aviso puede traer un texto larguísimo: solo se muestran dos renglones.
                lines.push(line.chars().take(300).collect::<String>())
            }
        }
        let mut lines = lines.into_iter().filter(|l| !l.trim().is_empty());
        Ok(Notice {
            id: n.Id()?,
            app: app.AppUserModelId()?.to_string().to_lowercase(),
            name: app.DisplayInfo()?.DisplayName()?.to_string(),
            title: lines.next().unwrap_or_default(),
            text: lines.collect::<Vec<_>>().join(" "),
            // De intervalos de 100 ns desde 1601.
            at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        })
    }
    pub fn remove(ids: &[u32]) {
        if crate::paths::tame() {
            return;
        }
        if let Ok(l) = UserNotificationListener::Current() {
            for id in ids {
                let _ = l.RemoveNotification(*id);
            }
        }
    }
}
impl Ui {
    /// Enciende o apaga el hilo según la configuración.
    pub fn notices_changed(&mut self) {
        if self.c.notices.on && self.notices.is_none() {
            self.notices = Some(Reader::new(self.dock as isize))
        }
        if !self.c.notices.on {
            self.stop_notices()
        }
        self.count_notices();
        self.watch_notices()
    }
    pub fn stop_notices(&mut self) {
        self.notices = None;
        self.panel.notices = Feed::default();
        self.count_notices();
    }
    /// Con la página a la vista se lee más seguido.
    pub fn watch_notices(&self) {
        if let Some(r) = self
            .notices
            .as_ref()
            .filter(|_| self.panel.page == Page::Notices)
        {
            let _ = r.orders.send(Order::Watch(true));
        }
    }
    pub fn unwatch_notices(&self) {
        if let Some(r) = &self.notices {
            let _ = r.orders.send(Order::Watch(false));
        }
    }
    /// Devuelve si cambió la cantidad de algún icono.
    pub fn notices_ready(&mut self) -> bool {
        let feed = self
            .notices
            .as_ref()
            .and_then(|r| r.feeds.try_iter().last());
        let Some(feed) = feed else { return false };
        self.panel.notices = feed;
        self.island_notices();
        if self.on_page(Page::Notices) {
            self.refit()
        }
        self.count_notices()
    }
    pub fn count_notices(&mut self) -> bool {
        let list = &self.panel.notices.list;
        let mut counts = std::collections::HashMap::new();
        if self.c.notices.count {
            for a in &self.apps {
                let n = list.iter().filter(|n| belongs(n, a)).count();
                if n > 0 {
                    counts.insert(a.key.clone(), n);
                }
            }
        }
        let text = match list.len() {
            0 => None,
            1 => Some(tr!("1 aviso").to_owned()),
            n => Some(say!("{n} avisos", "{n} notifications")),
        };
        let tile = crate::quick::Tile::Notices;
        match text {
            Some(text) => self.panel.quick.notes.insert(tile, text),
            None => self.panel.quick.notes.remove(&tile),
        };
        let changed = counts != self.m.counts;
        self.m.counts = counts;
        changed
    }
    pub fn notice(&mut self, what: Do) {
        let ids = match what {
            Do::Start => {
                let mut c = self.c.clone();
                c.notices.on = true;
                self.save(c);
                return self.panel();
            }
            Do::Open(app) => {
                let of = |a: &&shell::Entry| {
                    let own = self.panel.notices.list.iter().find(|n| n.app == app);
                    own.is_some_and(|n| belongs(n, a))
                };
                let known = self.apps.iter().find(of);
                let action = match known {
                    Some(a) => match a.windows.first() {
                        Some(w) => Action::Focus(w.id),
                        None => Action::Launch(a.path.clone()),
                    },
                    // Lo que no está en el dock se abre por su identificador, si es una aplicación instalada.
                    None => Action::System(crate::system::Command::Notifications),
                };
                self.dismiss(false);
                return self.action(action);
            }
            Do::Drop(id) => vec![id],
            Do::DropApp(app) => {
                let own = self.panel.notices.list.iter().filter(|n| n.app == app);
                own.map(|n| n.id).collect()
            }
            Do::DropAll => self.panel.notices.list.iter().map(|n| n.id).collect(),
        };
        self.panel.notices.list.retain(|n| !ids.contains(&n.id));
        if let Some(r) = &self.notices {
            let _ = r.orders.send(Order::Remove(ids));
        }
        if self.count_notices() {
            self.render()
        }
        self.refit()
    }
}
pub fn sample() -> Feed {
    let now = crate::ambient::unix();
    let one = |id, name: &str, title: &str, text: &str, old| Notice {
        id,
        app: name.to_lowercase(),
        name: name.into(),
        title: title.into(),
        text: text.into(),
        at: now - old,
    };
    Feed {
        access: Access::Allowed,
        list: vec![
            one(
                1,
                tr!("Correo"),
                tr!("Reunión del jueves"),
                tr!("¿Te queda bien a las diez? Si no, la pasamos para la tarde sin problema."),
                40,
            ),
            one(
                3,
                tr!("Calendario"),
                tr!("Dentista"),
                tr!("Hoy, 16:30"),
                1500,
            ),
            one(
                2,
                tr!("Correo"),
                tr!("Factura de diciembre"),
                tr!("Ya está lista para descargar."),
                7300,
            ),
        ],
    }
}
#[test]
fn grouped_by_the_newest() {
    let feed = sample();
    let all = groups(&feed.list);
    assert_eq!(all.len(), 2);
    assert_eq!((all[0].0, all[0].1.len()), ("correo", 2));
    assert_eq!(all[1].0, "calendario");
    for (seconds, text) in [
        (-5, "ahora"),
        (59, "ahora"),
        (61, tr!("hace 1 min")),
        (7200, tr!("hace 2 h")),
        (200_000, tr!("hace 2 d")),
    ] {
        assert_eq!(ago(seconds), text)
    }
}
#[test]
fn matches_the_icon() {
    let n = &sample().list[0];
    let entry = |key: &str, name: &str| shell::Entry {
        name: name.into(),
        path: String::new(),
        key: key.into(),
        windows: vec![],
        pinned: true,
    };
    assert!(belongs(n, &entry("correo", tr!("Otro nombre"))));
    assert!(belongs(n, &entry(r"c:\correo.exe", "CORREO")));
    assert!(!belongs(n, &entry("calendario", tr!("Calendario"))));
}
