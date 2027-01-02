//! Lo que se hace en la página del asistente además de preguntar: volver sobre una pregunta, cambiar
//! de modelo en el momento, sumar imágenes y volver a una conversación anterior.
use super::{past, pics, Do, Health, Turn, With};
use crate::{
    panel::{Over, Page},
    Ui,
};
use std::path::PathBuf;

/// Dónde se guardan las conversaciones, si la persona lo pidió.
fn folder() -> PathBuf {
    crate::paths::root().join("charlas")
}
/// Cuándo fue: hoy, la hora; antes, el día.
fn when(at: u64) -> String {
    use crate::agenda::time::{clock_of, date, day_of};
    let home = crate::agenda::with(|b| b.home.clone());
    let local = |at: u64| home.wall(at as i64);
    let (then, now) = (local(at), local(past::now() / 1000));
    match day_of(now) - day_of(then) {
        0 => crate::ambient::clock(clock_of(then) as u32 / 60),
        1 => tr!("Ayer").into(),
        _ => {
            let (y, m, d) = date(day_of(then));
            crate::hooks::day_text(y, m, d)
        }
    }
}
/// Una conversación anterior, como se ve en la lista.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub title: String,
    pub about: String,
    /// Es la que está abierta.
    pub on: bool,
}
impl Ui {
    /// Lo que se hace sin preguntarle nada a nadie. Devuelve lo que no es de acá.
    pub(super) fn mind_browse(&mut self, what: Do) -> Option<Do> {
        match what {
            Do::Step(i, n) => {
                let open = &mut self.panel.talk.open;
                if !open.remove(&(i, n)) {
                    open.insert((i, n));
                }
            }
            Do::Edit(i) => {
                let t = self.mind.chat.get(i).filter(|_| !self.mind.busy)?;
                let (ask, piece, pics) = (t.ask.clone(), t.piece.clone(), t.pics.clone());
                let talk = &mut self.panel.talk;
                talk.clear();
                talk.insert(&ask);
                (talk.piece, talk.pics, talk.editing) = (piece, pics, Some(i))
            }
            Do::Unedit => self.panel.talk.leave(),
            Do::Down => self.panel.talk.enter(),
            Do::Poke => self.pet_poke(),
            Do::Choose(again) => {
                self.mind_shelf();
                self.panel.talk.show(Over::Models(again));
                self.mind_list()
            }
            Do::Use(id) => {
                let again = self.panel.talk.over == Some(Over::Models(true));
                self.panel.talk.hide();
                let mut c = self.c.clone();
                c.mind.choose(&id);
                if c.mind != self.c.mind && !self.keep(c, true) {
                    self.panel.talk.status = self.panel.status.clone();
                    self.panel();
                    return None;
                }
                self.fill_mind();
                if again {
                    return Some(Do::Again);
                }
            }
            Do::Past => {
                self.panel.talk.show(Over::Past);
                if self.c.mind.keep {
                    self.mind.past.open(&folder())
                }
                self.mind_list()
            }
            Do::Shut => self.panel.talk.hide(),
            Do::Resume(id) => {
                self.mind_stop();
                let found = self.mind.past.list.iter().find(|c| c.id == id).cloned();
                self.panel.talk.hide();
                if let Some(c) = found.filter(|c| c.id != self.mind.id) {
                    self.mind_new();
                    self.mind.id = c.id;
                    // No se sabe qué leyó entonces: nada sale a internet sin preguntar.
                    self.mind.foreign = c.turns.iter().any(|t| !t.did.is_empty());
                    self.mind.chat = c.turns;
                    self.panel.talk.enter()
                }
                self.mind_changed()
            }
            Do::Erase(id) => {
                self.mind.past.drop(id, &folder());
                if id == self.mind.id {
                    // Lo que se está mirando sigue en pantalla, y es otra si se sigue.
                    self.mind.id = past::now()
                }
                self.mind_list()
            }
            Do::Unpic(n) => {
                let talk = &mut self.panel.talk;
                if n < talk.pics.len() {
                    talk.pics.remove(n);
                }
            }
            other => return Some(other),
        }
        if self.on_page(Page::Mind) {
            self.panel()
        }
        None
    }
    /// Pone en la página lo que se va a elegir: modelos o conversaciones.
    pub(super) fn mind_list(&mut self) {
        let talk = &mut self.panel.talk;
        match talk.over {
            Some(Over::Models(_)) => talk.models = self.mind.models.clone(),
            Some(Over::Past) => {
                let state = &self.mind;
                let entry = |c: &past::Chat| {
                    let n = c.turns.len();
                    let n = if n == 1 {
                        tr!("1 pregunta").to_owned()
                    } else {
                        say!("{n} preguntas", "{n} questions")
                    };
                    Entry {
                        id: c.id,
                        title: c.title(),
                        about: format!("{} · {n}", when(c.at)),
                        on: c.id == state.id,
                    }
                };
                let found = state.past.find(talk.find.get());
                talk.past = found.into_iter().map(entry).collect()
            }
            None => {}
        }
    }
    /// Anota cómo quedó la conversación, y la guarda si la persona lo pidió.
    pub(super) fn mind_keep(&mut self) {
        let turns: Vec<Turn> = self.mind.chat.clone();
        if turns.is_empty() {
            return;
        }
        if self.mind.id == 0 {
            self.mind.id = past::now()
        }
        let chat = past::Chat {
            id: self.mind.id,
            at: past::now() / 1000,
            turns,
        };
        let dir = self.c.mind.keep.then(folder);
        if !self.mind.past.keep(chat, dir.as_deref()) {
            self.panel.talk.status = tr!("No se pudo guardar la conversación").into()
        }
    }
    /// Cambió si se guardan. Apagarlo borra las guardadas: lo que queda es lo de esta vez.
    pub(super) fn mind_keeping(&mut self) {
        if !self.c.mind.keep {
            return self.mind.past.erase(&folder(), true);
        }
        self.mind.past.open(&folder());
        if !self.mind.past.store_all(&folder()) {
            self.mind.health = Health::bad(tr!("No se pudo guardar la conversación"))
        }
    }
    pub(super) fn mind_wipe(&mut self) {
        self.mind.past.erase(&folder(), false);
        self.mind.id = 0
    }
    /// El modelo elegido dijo que no ve imágenes.
    fn mind_blind(&self) -> bool {
        let id = self.c.mind.model();
        let own = self.mind.models.iter().find(|m| m.id == id);
        own.is_some_and(|m| m.sees == Some(false))
    }
    /// Empieza a traer una imagen, si entra y si sirve de algo.
    pub(super) fn mind_take(&mut self, get: impl FnOnce(&Ui) -> Option<pics::Taking>) {
        let n = self.panel.talk.pics.len() + self.mind.taking.len();
        let why = if self.mind_blind() {
            tr!("Este modelo no ve imágenes. Elegí otro arriba")
        } else if n >= pics::COUNT {
            tr!("Entran hasta cuatro imágenes")
        } else {
            match get(self) {
                Some(t) => {
                    self.mind.taking.push(t);
                    tr!("Preparando la imagen…")
                }
                None => tr!("No se pudo leer la imagen"),
            }
        };
        self.panel.talk.status = why.into();
        self.panel()
    }
    /// Las imágenes que ya están listas.
    pub(super) fn mind_taken(&mut self) {
        use std::sync::mpsc::TryRecvError::Empty;
        let (mut some, mut wrong) = (vec![], false);
        self.mind.taking.retain(|t| match t.try_recv() {
            Err(Empty) => true,
            Ok(Some(p)) => {
                some.push(p);
                false
            }
            _ => {
                wrong = true;
                false
            }
        });
        if some.is_empty() && !wrong {
            return;
        }
        let talk = &mut self.panel.talk;
        talk.pics.append(&mut some);
        talk.status = if wrong {
            tr!("No se pudo leer la imagen").into()
        } else {
            String::new()
        };
        if self.on_page(Page::Mind) {
            self.panel()
        }
    }
    /// Lo que se arrastra encima de la página, y lo que se soltó.
    pub fn mind_dropped(&mut self) {
        let files = {
            let mut b = self.mind.inbox.borrow_mut();
            if self.panel.talk.over_drop == b.over && b.files.is_empty() {
                return;
            }
            self.panel.talk.over_drop = b.over;
            std::mem::take(&mut b.files)
        };
        if !self.on_page(Page::Mind) {
            return;
        }
        for f in files.iter().take(pics::COUNT) {
            self.mind_file(std::path::Path::new(f))
        }
        self.panel()
    }
    /// Solo esta página recibe lo que se arrastra.
    pub fn mind_door(&mut self) {
        let on = self.on_page(Page::Mind);
        if on && self.mind.door.is_none() && !crate::paths::tame() {
            let inbox = self.mind.inbox.clone();
            self.mind.door =
                crate::island::listen(self.float as isize, self.dock as isize, inbox).ok()
        } else if !on {
            self.mind.door = None;
            self.panel.talk.over_drop = false
        }
    }
    /// Lo escrito y lo que lo acompaña. Nada: falta algo.
    pub(super) fn mind_written(&mut self) -> Option<(String, With)> {
        let talk = &mut self.panel.talk;
        let text = talk.field.get().trim().to_owned();
        let bare = talk.piece.is_none() && talk.pics.is_empty();
        if !self.mind.taking.is_empty() {
            talk.status = tr!("Preparando la imagen…").into();
            self.panel();
            return None;
        }
        if text.is_empty() {
            if !bare {
                talk.status = if talk.piece.is_some() {
                    tr!("Escribí qué querés hacer con el texto")
                } else {
                    tr!("Escribí qué querés saber de la imagen")
                }
                .into();
                self.panel()
            }
            return None;
        }
        let with = With {
            piece: talk.piece.take(),
            pics: std::mem::take(&mut talk.pics),
        };
        // Cambiar una pregunta vuelve hasta ahí: lo que siguió contestaba a la otra.
        let from = talk.editing.take();
        talk.clear();
        if let Some(i) = from {
            self.mind.chat.truncate(i)
        }
        Some((text, with))
    }
}
