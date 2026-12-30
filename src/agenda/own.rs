//! Los calendarios vistos desde Personalización: crear, suscribirse, vestir, sacar, importar y
//! exportar. Los eventos no se tocan acá.
use super::{
    feed,
    run::folder,
    store::{self, COLORS},
    Def, MOST,
};
use crate::{
    dialogs::Purpose,
    net,
    panel::{section, Page, View},
    vault, Ui,
};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum Own {
    /// Abre uno para cambiarlo.
    Edit(String),
    Show(String),
    Alerts(String),
    Color(String, u32),
    /// Pregunta antes de sacarlo.
    Leave(String),
    Keep,
    Drop(String),
    Fetch(String),
    Create,
    Remind(i32),
    Import,
    Export,
    /// Pregunta antes de borrar todo lo del calendario.
    Ask,
    Erase,
}
/// La dirección como la copia la gente: `webcal://` es lo mismo que `https://`.
pub fn address(text: &str) -> Result<String, String> {
    let text = text.trim().trim_matches(['<', '>', '"']);
    let lower = text.to_ascii_lowercase();
    let url = match lower.split_once("://") {
        Some(("webcal" | "webcals", _)) => {
            format!("https{}", &text[text.find("://").unwrap_or(0)..])
        }
        Some(_) => text.to_owned(),
        None if text.contains('.') && !text.contains(char::is_whitespace) => {
            format!("https://{text}")
        }
        None => return Err(tr!("Pegá la dirección del calendario, que termina en .ics").into()),
    };
    net::check(&url).map_err(|e| e.text())?;
    Ok(url)
}
/// Un nombre para mostrar mientras el calendario no trajo el suyo.
fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |u| u.1);
    let host = rest.split(['/', ':', '?']).next().unwrap_or(rest);
    match host {
        h if h.ends_with("google.com") => "Google".into(),
        h if h.contains("outlook") || h.contains("office365") => "Outlook".into(),
        h if h.ends_with("icloud.com") => "iCloud".into(),
        h => h.trim_start_matches("www.").chars().take(40).collect(),
    }
}
impl Ui {
    pub fn agenda_own(&mut self, what: Own) {
        self.agenda_wait();
        let flip = |id: &str, f: fn(&mut Def)| {
            let id = id.to_owned();
            move |l: &mut Vec<Def>| l.iter_mut().filter(|d| d.id == id).for_each(f)
        };
        match what {
            Own::Edit(id) => {
                self.panel.section = section::AGENDA;
                if !self.on_page(Page::Settings) {
                    self.open(Page::Settings)
                }
                self.panel.board.leaving = false;
                let at = super::with(|b| b.list.iter().position(|c| c.def.id == id));
                return self.show(at.map_or(View::Rows, View::Calendar));
            }
            Own::Show(id) => {
                self.agenda_defs(true, flip(&id, |d| d.on = !d.on));
            }
            Own::Alerts(id) => {
                self.agenda_defs(true, flip(&id, |d| d.alerts = !d.alerts));
            }
            Own::Color(id, color) => {
                let set = |l: &mut Vec<Def>| {
                    let own = l.iter_mut().filter(|d| d.id == id);
                    own.for_each(|d| d.color = crate::themes::text(color))
                };
                self.agenda_defs(true, set);
            }
            Own::Leave(_) => self.panel.board.leaving = true,
            Own::Keep => {
                self.panel.board.leaving = false;
                self.panel.board.erasing = false
            }
            Own::Ask => self.panel.board.erasing = true,
            Own::Erase => self.agenda_erase(),
            Own::Drop(id) => self.agenda_leave(&id),
            Own::Fetch(id) => self.agenda_fetch(|c| c.def.id == id),
            Own::Create => {
                let name = tr!("Calendario nuevo").to_owned();
                if let Some(id) = self.agenda_create(&name) {
                    return self.agenda_own(Own::Edit(id));
                }
            }
            Own::Remind(n) => {
                let mut c = self.c.clone();
                c.agenda.remind = n;
                self.save(c)
            }
            Own::Import => self.ask_file(Purpose::AgendaImport),
            Own::Export => self.ask_file(Purpose::AgendaExport),
        }
        if self.opened() {
            self.panel()
        }
    }
    fn agenda_erase(&mut self) {
        if !std::mem::take(&mut self.panel.board.erasing) {
            return;
        }
        // Una suscripción que esté bajando volvería a escribir lo que se borra.
        self.agenda.stop();
        self.panel.board = Default::default();
        let left = erase();
        let home = super::with(|b| b.home.clone());
        super::change(|b| {
            let rev = b.rev + 1;
            *b = store::Book::open(folder(), &[], home);
            b.rev = rev
        });
        self.agenda.forget();
        let mut c = self.c.clone();
        c.agenda.calendars.clear();
        self.history.clear();
        self.keep(c, false);
        self.agenda_changed();
        self.panel.status = if left.is_empty() {
            tr!("Eventos borrados").into()
        } else {
            let n = left.len();
            say!("Quedaron {n} archivos en uso", "{n} files in use were left")
        }
    }
    fn agenda_full(&mut self) -> bool {
        let full = super::with(|b| b.list.len()) >= MOST;
        if full {
            self.panel.status = say!(
                "Se pueden tener hasta {MOST} calendarios",
                "You can have up to {MOST} calendars"
            )
        }
        full
    }
    /// Un color que todavía no use ningún otro.
    fn agenda_color(&self) -> String {
        let used: Vec<u32> = super::with(|b| b.list.iter().map(|c| c.color).collect());
        let free = COLORS.into_iter().find(|c| !used.contains(c));
        crate::themes::text(free.unwrap_or(COLORS[used.len() % COLORS.len()]))
    }
    fn agenda_create(&mut self, name: &str) -> Option<String> {
        if self.agenda_full() {
            return None;
        }
        let id = super::with(|b| b.free_id(name));
        let def = Def {
            id: id.clone(),
            name: name.chars().take(60).collect(),
            color: self.agenda_color(),
            ..Default::default()
        };
        super::change(|b| b.start(def.clone()));
        self.agenda_defs(false, |_| {}).then_some(id)
    }
    fn agenda_leave(&mut self, id: &str) {
        self.panel.board.leaving = false;
        let feed = super::with(|b| b.calendar(id).is_some_and(|c| c.def.feed));
        if let Err(why) = super::change(|b| b.leave(id)) {
            self.panel.status = why;
            return;
        }
        if feed {
            vault::forget(&feed::secret(id))
        }
        // Sin historial: deshacer un ajuste no puede traer de vuelta un archivo que se apartó.
        self.agenda_defs(false, |_| {});
        self.panel.view = View::Rows;
        self.panel.status = if feed {
            tr!("Suscripción quitada").into()
        } else {
            tr!("Calendario quitado. Su archivo quedó en la carpeta de datos, en agenda/quitados.")
                .into()
        }
    }
    pub fn agenda_rename(&mut self, id: &str, name: &str) {
        let name: String = name.chars().filter(|c| !c.is_control()).take(60).collect();
        let name = name.trim().to_owned();
        if !name.is_empty() {
            self.agenda_defs(true, |l| {
                l.iter_mut()
                    .filter(|d| d.id == id)
                    .for_each(|d| d.name.clone_from(&name))
            });
        }
    }
    /// Suma una suscripción. La dirección va a las credenciales y no se vuelve a mostrar.
    pub fn agenda_join(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.agenda_wait();
        let url = match address(text) {
            Ok(url) => url,
            Err(why) => {
                self.panel.status = why;
                return;
            }
        };
        if self.agenda_full() {
            return;
        }
        let known: Vec<String> = super::with(|b| {
            let feeds = b.list.iter().filter(|c| c.def.feed);
            feeds.map(|c| c.def.id.clone()).collect()
        });
        if known
            .iter()
            .any(|id| vault::get(&feed::secret(id)).as_deref() == Some(&url))
        {
            self.panel.status = tr!("Ya estás suscrito a ese calendario").into();
            return;
        }
        let id = super::with(|b| b.free_id(&host(&url)));
        if !vault::set(&feed::secret(&id), &url) {
            self.panel.status = tr!("Windows no pudo guardar la dirección").into();
            return;
        }
        let def = Def {
            id: id.clone(),
            color: self.agenda_color(),
            feed: true,
            ..Default::default()
        };
        super::change(|b| b.start(def));
        self.agenda_defs(false, |_| {});
        self.agenda_fetch(|c| c.def.id == id);
        self.panel.status = tr!("Suscrito. Trayendo los eventos…").into()
    }
    /// Lo que eligió la persona en el diálogo de abrir o guardar.
    pub fn agenda_file(&mut self, what: &Purpose, path: &Path) {
        self.agenda_wait();
        self.panel.section = section::AGENDA;
        self.open(Page::Settings);
        self.panel.status = if *what == Purpose::AgendaExport {
            let text = super::with(|b| b.export());
            match store::atomic(path, text.as_bytes()) {
                Ok(()) => tr!("Eventos exportados").into(),
                Err(e) => say!("No se pudo exportar: {e}", "Couldn’t export: {e}"),
            }
        } else {
            self.agenda_import(path).unwrap_or_else(|why| why)
        };
        self.panel()
    }
    /// Un archivo entra en un calendario con su nombre. Traerlo otra vez actualiza ese mismo.
    fn agenda_import(&mut self, path: &Path) -> Result<String, String> {
        let file = store::load(path, true)
            .map_err(|_| tr!("No se pudo leer el archivo").to_owned())?
            .map_err(|f| f.text().to_owned())?;
        if file.events.is_empty() {
            return Err(tr!("Ese archivo no tiene eventos").into());
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let name = if file.name.trim().is_empty() {
            stem.into_owned()
        } else {
            file.name.clone()
        };
        let name: String = name.chars().filter(|c| !c.is_control()).take(60).collect();
        let known = super::with(|b| {
            let found = b.owned().find(|c| c.name() == name);
            found.map(|c| c.def.id.clone())
        });
        let fresh = known.is_none();
        let id = match known {
            Some(id) => id,
            None => match self.agenda_create(&name) {
                Some(id) => id,
                None => return Err(std::mem::take(&mut self.panel.status)),
            },
        };
        let done = super::change(|b| b.merge(&id, file.events));
        let (new, same) = match done {
            Ok(n) => n,
            Err(why) => {
                if fresh {
                    self.agenda_leave(&id)
                }
                return Err(why);
            }
        };
        self.agenda_changed();
        let mut text = if same == 0 {
            say!(
                "«{name}»: {new} eventos agregados",
                "“{name}”: {new} events added"
            )
        } else {
            say!(
                "«{name}»: {new} agregados, {same} actualizados",
                "“{name}”: {new} added, {same} updated"
            )
        };
        if file.missed > 0 {
            text += &say!(
                ". {} no se entendieron",
                ". {} couldn’t be read",
                file.missed
            )
        }
        Ok(text)
    }
}
/// Todo lo del calendario, para siempre: eventos, lo suscrito y sus direcciones.
pub fn erase() -> Vec<String> {
    let mut left = vec![];
    let dir = folder();
    let feeds = std::fs::read_dir(dir.join("suscritos"));
    for f in feeds.into_iter().flatten().flatten() {
        if let Some(id) = f.path().file_stem().and_then(|s| s.to_str()) {
            if store::safe(id) {
                vault::forget(&feed::secret(id))
            }
        }
    }
    // Un enlace apunta afuera: lo de ahí no es de VEIL.
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
        left.extend(crate::setup::clear(&dir, &[]))
    }
    left
}
#[test]
fn addresses_are_read_as_people_copy_them() {
    let google = "https://calendar.google.com/calendar/ical/x%40group/private-0/basic.ics";
    assert_eq!(address(&format!(" {google}\n")).unwrap(), google);
    assert_eq!(
        address("webcal://p01-caldav.icloud.com/published/2/abc").unwrap(),
        "https://p01-caldav.icloud.com/published/2/abc"
    );
    assert_eq!(
        address("feriados.example.org/uy.ics").unwrap(),
        "https://feriados.example.org/uy.ics"
    );
    for bad in [
        "mi calendario",
        "",
        "http://example.org/a.ics",
        "ftp://example.org/a.ics",
        "file:///c:/a.ics",
        "javascript:alert(1)",
    ] {
        assert!(address(bad).is_err(), "{bad}")
    }
    assert_eq!(host(google), "Google");
    assert_eq!(host("https://outlook.live.com/owa/x.ics"), "Outlook");
    assert_eq!(host("https://www.example.org:8443/x"), "example.org");
}
