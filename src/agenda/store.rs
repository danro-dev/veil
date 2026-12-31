//! Los calendarios en memoria y en disco. Cada uno propio es un archivo `agenda\<nombre>.ics`, que se
//! puede abrir con cualquier otro programa. Se escribe entero aparte y recién entonces reemplaza al
//! que había: si se corta la luz queda el de antes o el nuevo, nunca uno por la mitad.
use super::{
    event::{self, Event, Scope},
    ics::{self, Fault},
    say,
    time::{day_of, Day, Wall, DAY},
    zone::Zone,
    Def,
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

/// Colores de fábrica. Se acercan al texto del tema si hace falta para leerlos.
pub const COLORS: [u32; 8] = [
    0xff4c8dff, 0xffe5484d, 0xff30a46c, 0xfff5a524, 0xff9b6dff, 0xffe54892, 0xff12a5b0, 0xff8b95a5,
];
const STEPS: usize = 40;

/// Cómo se nombra una vez de un evento.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Key {
    pub cal: String,
    pub uid: String,
    pub at: Wall,
}
/// Una vez de un evento, lista para mostrarse. `from` y `to` son la hora de acá.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub key: Key,
    pub title: String,
    pub place: String,
    pub link: String,
    pub start: i64,
    pub end: i64,
    pub from: Wall,
    pub to: Wall,
    pub whole: bool,
    pub repeats: bool,
    /// De un calendario suscrito: no se cambia.
    pub fixed: bool,
    pub color: u32,
}
impl Item {
    pub fn title(&self) -> &str {
        if self.title.is_empty() {
            tr!("Sin título")
        } else {
            &self.title
        }
    }
    /// Primer y último día que toca.
    pub fn days(&self) -> (Day, Day) {
        let first = day_of(self.from);
        (first, day_of(self.to - 1).max(first))
    }
    /// Se dibuja como una franja y no por horas.
    pub fn band(&self) -> bool {
        self.whole || self.end - self.start >= DAY
    }
    /// «15:30–16:30», visto desde un día.
    pub fn hours(&self, on: Day, twelve: bool) -> String {
        let (first, last) = self.days();
        let clock = |w: Wall| say::clock(super::time::clock_of(w), twelve);
        if self.whole {
            return tr!("Todo el día").into();
        }
        match (first == on, last == on) {
            (true, true) if self.from == self.to => clock(self.from),
            (true, true) => format!("{} – {}", clock(self.from), clock(self.to)),
            (true, false) => {
                let at = clock(self.from);
                say!("Desde las {at}", "From {at}")
            }
            (false, true) => {
                let at = clock(self.to);
                say!("Hasta las {at}", "Until {at}")
            }
            _ => tr!("Todo el día").into(),
        }
    }
}
/// Lo que se sabe de una suscripción. Se guarda al lado de lo último que bajó.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feed {
    pub name: String,
    pub color: String,
    /// Última vez que trajo algo bueno, y última que se preguntó.
    pub updated: i64,
    pub tried: i64,
    pub etag: String,
    pub modified: String,
    /// Fallos seguidos y por qué.
    pub fails: u32,
    pub fault: String,
    #[serde(skip)]
    pub busy: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Calendar {
    pub def: Def,
    pub color: u32,
    pub events: Arc<Vec<Event>>,
    /// Entre qué momentos hay algo de cada evento: evita mirar la repetición de casi todos.
    reach: Arc<Vec<(i64, i64)>>,
    pub feed: Feed,
    /// Tamaño y fecha del archivo leído, para notar si otro programa lo cambió.
    mark: Option<(u64, SystemTime)>,
    /// El archivo estaba roto y se abrió la copia anterior.
    pub saved: bool,
    /// No se pudo leer ni el archivo ni la copia.
    pub fault: Option<&'static str>,
    /// El recordatorio más anticipado, en segundos.
    early: i64,
}
impl Calendar {
    fn settle(&mut self, home: &Zone) {
        self.reach = Arc::new(self.events.iter().map(|e| e.reach(home)).collect());
        let all = self.events.iter().flat_map(|e| {
            let changed = e.changes.iter().flat_map(|c| &c.1.alarms);
            e.alarms.iter().chain(changed)
        });
        self.early = i64::from(all.copied().max().unwrap_or(0)).max(0) * 60
    }
    pub fn name(&self) -> &str {
        match self.def.name.as_str() {
            "" if self.def.feed => tr!("Calendario suscrito"),
            "" => tr!("Personal"),
            n => n,
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Book {
    pub home: Zone,
    /// Sin carpeta no se guarda nada: es de una prueba o de una vista previa.
    pub dir: Option<PathBuf>,
    pub list: Vec<Calendar>,
    /// Cambia con cada cambio.
    pub rev: u32,
    /// Cambia solo con lo que cambia la persona, no con lo que trae un calendario suscrito.
    pub steps: u32,
    past: Vec<Vec<(String, Arc<Vec<Event>>)>>,
}
fn mark(path: &Path) -> Option<(u64, SystemTime)> {
    let m = fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}
/// Escribe aparte, espera a que llegue al disco y reemplaza.
pub fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use io::Write;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".nuevo");
    let tmp = PathBuf::from(tmp);
    let done = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}
fn bytes(path: &Path) -> io::Result<Vec<u8>> {
    use io::Read;
    let mut out = vec![];
    let most = ics::SIZE as u64 + 1;
    fs::File::open(path)?.take(most).read_to_end(&mut out)?;
    Ok(out)
}
pub fn load(path: &Path, keep: bool) -> io::Result<Result<ics::File, Fault>> {
    Ok(ics::read(&ics::decode(&bytes(path)?), keep))
}
/// Un nombre de archivo que no puede salir de su carpeta.
pub fn safe(id: &str) -> bool {
    let fine = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let taken = ["con", "prn", "aux", "nul", "clock"];
    let port = id.len() == 4 && (id.starts_with("com") || id.starts_with("lpt"));
    (1..=40).contains(&id.len()) && id.bytes().all(fine) && !taken.contains(&id) && !port
}
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in crate::rank::fold(name).chars() {
        match c {
            'ñ' => out.push('n'),
            c if c.is_ascii_alphanumeric() => out.push(c.to_ascii_lowercase()),
            _ if !out.ends_with('-') && !out.is_empty() => out.push('-'),
            _ => {}
        }
        if out.len() >= 30 {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    if safe(&out) {
        out
    } else {
        "calendario".into()
    }
}
impl Book {
    pub fn own(&self, id: &str) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join(format!("{id}.ics")))
    }
    fn before(&self, id: &str) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join(format!("anterior\\{id}.ics")))
    }
    fn fed(&self, id: &str, kind: &str) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join(format!("suscritos\\{id}.{kind}")))
    }
    /// Lee todo de la carpeta. Tarda lo que tarde el disco: va en un hilo.
    pub fn open(dir: PathBuf, defs: &[Def], home: Zone) -> Self {
        for folder in ["anterior", "suscritos"] {
            let _ = fs::create_dir_all(dir.join(folder));
        }
        let mut book = Self {
            home,
            dir: Some(dir),
            ..Default::default()
        };
        book.list = defs.iter().cloned().map(|d| book.read(d)).collect();
        // Un archivo que nadie nombra también es de la persona: aparece igual.
        for (folder, kind, feed) in [("", "ics", false), ("suscritos", "toml", true)] {
            let dir = book
                .dir
                .as_ref()
                .map(|d| d.join(folder))
                .unwrap_or_default();
            let mut more: Vec<String> = fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == kind) && p.is_file())
                .filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned()))
                .filter(|id| safe(id) && !book.list.iter().any(|c| c.def.id == *id))
                .take(30)
                .collect();
            more.sort();
            for id in more {
                let c = book.read(Def {
                    id,
                    feed,
                    ..Default::default()
                });
                // Uno propio vacío y sin nombre es un resto, no un calendario.
                if c.fault.is_none() && (feed || !c.events.is_empty()) {
                    book.list.push(c)
                }
            }
        }
        book
    }
    fn read(&self, def: Def) -> Calendar {
        let mut c = Calendar::default();
        let mut took = ics::File::default();
        if def.feed {
            if let Some(text) = self.fed(&def.id, "toml").and_then(|p| bytes(&p).ok()) {
                c.feed = toml::from_str(&String::from_utf8_lossy(&text)).unwrap_or_default()
            }
            let last = self.fed(&def.id, "ics");
            match last.map(|p| load(&p, false)) {
                Some(Ok(Ok(f))) => took = f,
                // Sin nada bueno guardado hay que pedirlo entero.
                _ => (c.feed.etag, c.feed.modified, c.feed.updated) = Default::default(),
            }
            took.name.clone_from(&c.feed.name);
            took.color = crate::themes::hex(&c.feed.color)
        } else if let (Some(path), Some(before)) = (self.own(&def.id), self.before(&def.id)) {
            c.mark = mark(&path);
            let now = load(&path, true);
            let copy = || load(&before, true).ok().and_then(Result::ok);
            match now {
                Ok(Ok(f)) => took = f,
                Err(e) if e.kind() == io::ErrorKind::NotFound && !before.exists() => {}
                bad => match copy() {
                    Some(f) => {
                        // Lo roto se aparta: el próximo guardado no lo puede pisar.
                        let _ = fs::rename(&path, path.with_extension("roto"));
                        c.mark = None;
                        c.saved = true;
                        took = f
                    }
                    None => {
                        c.fault = Some(match bad {
                            Ok(Err(f)) => f.text(),
                            _ => tr!("No se pudo leer el archivo."),
                        })
                    }
                },
            }
        }
        c.def = def;
        if c.def.name.is_empty() {
            c.def.name = took.name
        }
        let place = self.list.len();
        c.color = crate::themes::hex(&c.def.color)
            .or(took.color)
            .unwrap_or(COLORS[place % COLORS.len()]);
        c.events = Arc::new(took.events);
        c.settle(&self.home);
        c
    }
    /// Toma nombres, colores y encendidos de los ajustes, sin volver a leer lo que ya está.
    pub fn arrange(&mut self, defs: &[Def]) {
        let mut old = std::mem::take(&mut self.list);
        for def in defs {
            let at = old
                .iter()
                .position(|c| c.def.id == def.id && c.def.feed == def.feed);
            let mut c = match at {
                Some(i) => old.remove(i),
                None => self.read(def.clone()),
            };
            c.def = def.clone();
            if let Some(color) = crate::themes::hex(&def.color) {
                c.color = color
            }
            self.list.push(c)
        }
        self.list.extend(old);
        self.rev += 1
    }
    pub fn settle(&mut self, home: Zone) {
        self.home = home;
        for c in &mut self.list {
            c.settle(&self.home)
        }
        self.rev += 1
    }
    pub fn calendar(&self, id: &str) -> Option<&Calendar> {
        self.list.iter().find(|c| c.def.id == id)
    }
    /// Los que se pueden escribir.
    pub fn owned(&self) -> impl Iterator<Item = &Calendar> {
        self.list
            .iter()
            .filter(|c| !c.def.feed && c.fault.is_none())
    }
    pub fn event(&self, key: &Key) -> Option<&Event> {
        let c = self.calendar(&key.cal)?;
        c.events.iter().find(|e| e.uid == key.uid)
    }
    fn item(&self, c: &Calendar, main: &Event, t: event::Time) -> Item {
        let e = t.event;
        Item {
            key: Key {
                cal: c.def.id.clone(),
                uid: main.uid.clone(),
                at: t.at,
            },
            title: e.title.clone(),
            place: e.place.clone(),
            link: join(e).unwrap_or_default(),
            start: t.start,
            end: t.end,
            from: self.home.wall(t.start),
            to: self.home.wall(t.end),
            whole: e.whole,
            repeats: main.repeats(),
            fixed: c.def.feed,
            color: e.color.or(main.color).unwrap_or(c.color),
        }
    }
    /// Todo lo que toca un tramo de UTC, en orden: primero lo más largo.
    pub fn between(&self, from: i64, to: i64) -> Vec<Item> {
        let mut out = vec![];
        for c in self.list.iter().filter(|c| c.def.on) {
            for (e, reach) in c.events.iter().zip(c.reach.iter()) {
                if reach.0 >= to || reach.1 < from {
                    continue;
                }
                e.times(&self.home, from, to, &mut |t| {
                    out.push(self.item(c, e, t));
                    out.len() < 20_000
                })
            }
        }
        sort(&mut out);
        out
    }
    /// Lo que toca unos días de acá.
    pub fn days(&self, from: Day, days: i32) -> Vec<Item> {
        let at = |d: Day| self.home.utc(super::time::wall(d, 0));
        let mut out = self.between(at(from), at(from + days));
        // Lo que termina justo a medianoche no es del día siguiente.
        out.retain(|i| i.days().1 >= from);
        out
    }
    pub fn find_item(&self, key: &Key) -> Option<Item> {
        let c = self.calendar(&key.cal)?;
        let e = c.events.iter().find(|e| e.uid == key.uid)?;
        let one = e.once(key.at);
        let (start, end) = one.when(one.start, &self.home);
        let mut found = None;
        e.times(&self.home, start - DAY, end + DAY, &mut |t| {
            if t.at == key.at {
                found = Some(self.item(c, e, t))
            }
            found.is_none()
        });
        found
    }
    /// Recordatorios que caen en un tramo de UTC, en orden.
    pub fn alerts(&self, from: i64, to: i64) -> Vec<(i64, Item)> {
        let mut out: Vec<(i64, Item)> = vec![];
        for c in self.list.iter().filter(|c| c.def.on && c.def.alerts) {
            for (e, reach) in c.events.iter().zip(c.reach.iter()) {
                // Un aviso de un día entero puede ir después de su medianoche.
                let (low, high) = (from - DAY, to + c.early + DAY);
                let silent = e.alarms.is_empty() && e.changes.is_empty();
                if silent || reach.0 >= high || reach.1 < low {
                    continue;
                }
                e.times(&self.home, low, high, &mut |t| {
                    let base = self.home.wall(t.start);
                    for m in &t.event.alarms {
                        let before = i64::from(*m) * 60;
                        // En un día entero se cuenta con el reloj, aunque ese día cambie la hora.
                        let when = match t.event.whole {
                            true => self.home.utc(base - before),
                            false => t.start - before,
                        };
                        if (from..to).contains(&when) {
                            out.push((when, self.item(c, e, t)))
                        }
                    }
                    out.len() < 5000
                })
            }
        }
        out.sort_by_key(|(when, i)| (*when, i.start));
        // El mismo evento en dos calendarios avisa una vez.
        let mut last: Vec<(i64, i64, String)> = vec![];
        out.retain(|(when, i)| {
            let own = (*when, i.start, i.title.clone());
            let new = !last.contains(&own);
            last.push(own);
            if last.len() > 50 {
                last.remove(0);
            }
            new
        });
        out
    }
    /// Los que tienen todas las palabras, de hoy en adelante y después los pasados.
    pub fn search(&self, text: &str, now: i64, most: usize) -> Vec<Item> {
        let fold = |s: &str| crate::rank::fold(s);
        let words: Vec<String> = fold(text).split_whitespace().map(str::to_owned).collect();
        if words.is_empty() {
            return vec![];
        }
        let (mut ahead, mut past) = (vec![], vec![]);
        for c in self.list.iter().filter(|c| c.def.on) {
            for (e, reach) in c.events.iter().zip(c.reach.iter()) {
                let all = fold(&format!("{} {}", e.title, e.place));
                if !words.iter().all(|w| all.contains(w.as_str())) {
                    continue;
                }
                let mut best: Option<Item> = None;
                if reach.1 >= now {
                    e.times(&self.home, now, now + 800 * DAY, &mut |t| {
                        if best.as_ref().is_none_or(|b| t.start < b.start) {
                            best = Some(self.item(c, e, t))
                        }
                        // Las cambiadas llegan antes que las demás.
                        t.event.uid == e.uid && e.changes.iter().any(|c| c.0 == t.at)
                    });
                    ahead.extend(best)
                } else {
                    e.times(&self.home, now - 800 * DAY, now, &mut |t| {
                        if best.as_ref().is_none_or(|b| t.start > b.start) {
                            best = Some(self.item(c, e, t))
                        }
                        true
                    });
                    past.extend(best)
                }
            }
        }
        sort(&mut ahead);
        sort(&mut past);
        ahead.extend(past.into_iter().rev());
        ahead.truncate(most);
        ahead
    }
    /// Si otro programa cambió el archivo, se lee de nuevo antes de tocarlo.
    pub fn refresh(&mut self, id: &str) {
        let (Some(path), Some(i)) = (self.own(id), self.place(id)) else {
            return;
        };
        let now = mark(&path);
        if self.list[i].def.feed || now.is_none() || now == self.list[i].mark {
            return;
        }
        if let Ok(Ok(f)) = load(&path, true) {
            let c = &mut self.list[i];
            c.events = Arc::new(f.events);
            c.mark = now;
            c.settle(&self.home);
            self.rev += 1
        }
    }
    fn place(&self, id: &str) -> Option<usize> {
        self.list.iter().position(|c| c.def.id == id)
    }
    fn write(&mut self, i: usize) -> Result<(), String> {
        let Some(path) = self.own(&self.list[i].def.id) else {
            return Ok(());
        };
        let before = self.before(&self.list[i].def.id);
        let c = &mut self.list[i];
        let text = ics::write(&c.def.name, &c.events);
        if text.len() > ics::SIZE {
            return Err(tr!("Ese calendario ya no admite más eventos.").into());
        }
        if let Some(before) = before.filter(|_| path.exists()) {
            // Sin copia no se arriesga lo que hay.
            fs::copy(&path, before).map_err(failed)?;
        }
        atomic(&path, text.as_bytes()).map_err(failed)?;
        c.mark = mark(&path);
        c.saved = false;
        Ok(())
    }
    /// Cambia uno o más calendarios propios y los guarda. Si el disco falla queda todo como estaba.
    fn change(
        &mut self,
        ids: &[&str],
        f: impl FnOnce(&mut [Vec<Event>], &Zone) -> bool,
    ) -> Result<(), String> {
        let mut places = vec![];
        for id in ids {
            self.refresh(id);
            let i = self.place(id).ok_or(tr!("Ese calendario ya no está."))?;
            if self.list[i].def.feed {
                return Err(tr!("Ese calendario es de solo lectura.").into());
            }
            if let Some(why) = self.list[i].fault {
                return Err(why.into());
            }
            places.push(i)
        }
        let old: Vec<_> = places
            .iter()
            .map(|i| self.list[*i].events.clone())
            .collect();
        let mut new: Vec<Vec<Event>> = old.iter().map(|e| e.to_vec()).collect();
        if !f(&mut new, &self.home) {
            return Err(tr!("Ese evento ya no está.").into());
        }
        for (i, events) in places.iter().zip(new) {
            self.list[*i].events = Arc::new(events);
        }
        let saved: Result<(), String> = places.iter().try_for_each(|i| self.write(*i));
        if let Err(why) = saved {
            for (i, events) in places.iter().zip(old) {
                self.list[*i].events = events
            }
            return Err(why);
        }
        for i in &places {
            let home = self.home.clone();
            self.list[*i].settle(&home)
        }
        let step = ids.iter().map(|s| s.to_string()).zip(old).collect();
        self.past.push(step);
        if self.past.len() > STEPS {
            self.past.remove(0);
        }
        self.steps += 1;
        self.rev += 1;
        Ok(())
    }
    pub fn add(&mut self, cal: &str, mut e: Event) -> Result<Key, String> {
        e.stamp = crate::ambient::unix();
        let key = Key {
            cal: cal.into(),
            uid: e.uid.clone(),
            at: e.start,
        };
        self.change(&[cal], |l, _| {
            l[0].push(e);
            true
        })?;
        Ok(key)
    }
    /// Guarda los datos nuevos de una vez, de las que siguen o de todas, en el mismo calendario o en
    /// otro. Devuelve cómo se llama ahora.
    pub fn edit(
        &mut self,
        key: &Key,
        cal: &str,
        scope: Scope,
        mut new: Event,
    ) -> Result<Key, String> {
        new.stamp = crate::ambient::unix();
        let mut out = Key {
            cal: cal.into(),
            uid: key.uid.clone(),
            at: new.start,
        };
        let at = key.at;
        if cal == key.cal {
            self.change(&[cal], |l, home| {
                let Some(old) = l[0].iter().find(|e| e.uid == key.uid) else {
                    return false;
                };
                if scope == Scope::One && old.repeats() {
                    out.at = at
                }
                match event::change(&mut l[0], &key.uid, at, scope, new, home) {
                    Some(uid) => out.uid = uid,
                    None => return false,
                }
                true
            })?;
            return Ok(out);
        }
        self.change(&[&key.cal, cal], |l, home| {
            let Some(old) = l[0].iter().find(|e| e.uid == key.uid) else {
                return false;
            };
            if scope == Scope::One && old.repeats() {
                new.rule = None;
                new.uid = event::uid();
                out.uid = new.uid.clone();
                l[1].push(new);
                return event::remove(&mut l[0], &key.uid, at, Scope::One, home);
            }
            let Some(uid) = event::change(&mut l[0], &key.uid, at, scope, new, home) else {
                return false;
            };
            let Some(i) = l[0].iter().position(|e| e.uid == uid) else {
                return false;
            };
            let e = l[0].remove(i);
            l[1].retain(|o| o.uid != uid);
            l[1].push(e);
            out.uid = uid;
            true
        })?;
        Ok(out)
    }
    pub fn remove(&mut self, key: &Key, scope: Scope) -> Result<(), String> {
        self.change(&[&key.cal], |l, home| {
            event::remove(&mut l[0], &key.uid, key.at, scope, home)
        })
    }
    pub fn undo(&mut self) -> Result<bool, String> {
        let Some(step) = self.past.pop() else {
            return Ok(false);
        };
        for (id, events) in step {
            let Some(i) = self.place(&id) else { continue };
            let now = std::mem::replace(&mut self.list[i].events, events);
            if let Err(why) = self.write(i) {
                self.list[i].events = now;
                return Err(why);
            }
            let home = self.home.clone();
            self.list[i].settle(&home)
        }
        self.steps += 1;
        self.rev += 1;
        Ok(true)
    }
    /// Un nombre de archivo que no use otro.
    pub fn free_id(&self, name: &str) -> String {
        let base = slug(name);
        let used = |id: &str| {
            let on_disk = [self.own(id), self.fed(id, "toml")];
            self.place(id).is_some() || on_disk.into_iter().flatten().any(|p| p.exists())
        };
        (1..)
            .map(|n| match n {
                1 => base.clone(),
                n => format!("{base}-{n}"),
            })
            .find(|id| !used(id))
            .unwrap_or(base)
    }
    /// Suma los de un archivo: los que ya estaban se actualizan. Cuenta nuevos y actualizados.
    pub fn merge(&mut self, cal: &str, events: Vec<Event>) -> Result<(usize, usize), String> {
        let (mut new, mut same) = (0, 0);
        self.change(&[cal], |l, _| {
            let places: std::collections::HashMap<String, usize> = l[0]
                .iter()
                .enumerate()
                .map(|(i, e)| (e.uid.clone(), i))
                .collect();
            for e in events {
                match places.get(&e.uid) {
                    Some(i) => {
                        l[0][*i] = e;
                        same += 1
                    }
                    None => {
                        l[0].push(e);
                        new += 1
                    }
                }
            }
            true
        })?;
        Ok((new, same))
    }
    /// Empieza un calendario propio vacío.
    pub fn start(&mut self, def: Def) {
        let mut c = self.read(def);
        c.settle(&self.home);
        self.list.push(c);
        self.rev += 1
    }
    /// Saca un calendario. El archivo de uno propio se aparta en vez de borrarse.
    pub fn leave(&mut self, id: &str) -> Result<(), String> {
        let Some(i) = self.place(id) else {
            return Ok(());
        };
        let feed = self.list[i].def.feed;
        if let (Some(dir), false) = (&self.dir, feed) {
            let from = dir.join(format!("{id}.ics"));
            if from.exists() {
                let to = dir.join("quitados");
                fs::create_dir_all(&to).map_err(failed)?;
                let name = format!("{id}-{}.ics", crate::ambient::unix());
                fs::rename(from, to.join(name)).map_err(failed)?
            }
        }
        for path in [self.before(id), self.fed(id, "ics"), self.fed(id, "toml")] {
            let _ = path.map(fs::remove_file);
        }
        self.list.remove(i);
        self.past.retain(|s| s.iter().all(|p| p.0 != id));
        self.rev += 1;
        Ok(())
    }
    /// Lo que trajo una suscripción. Lo bueno que había solo se cambia por algo bueno.
    pub fn fed_with(&mut self, id: &str, feed: Feed, events: Option<Vec<Event>>) {
        let home = self.home.clone();
        let Some(c) = self.list.iter_mut().find(|c| c.def.id == id && c.def.feed) else {
            return;
        };
        c.feed = feed;
        if let Some(events) = events {
            if *c.events != events {
                c.events = Arc::new(events);
                c.settle(&home);
                self.rev += 1
            }
        }
    }
    /// Todo lo propio en un solo archivo.
    pub fn export(&self) -> String {
        let all: Vec<Event> = self
            .owned()
            .flat_map(|c| c.events.iter().cloned())
            .collect();
        ics::write(tr!("Mis eventos"), &all)
    }
    #[cfg(any(test, debug_assertions))]
    pub fn with(home: Zone, list: Vec<(Def, Vec<Event>)>) -> Self {
        let mut book = Self {
            home,
            ..Default::default()
        };
        for (def, events) in list {
            let mut c = Calendar {
                color: crate::themes::hex(&def.color)
                    .unwrap_or(COLORS[book.list.len() % COLORS.len()]),
                def,
                events: Arc::new(events),
                ..Default::default()
            };
            c.settle(&book.home);
            book.list.push(c)
        }
        book
    }
}
fn failed(e: io::Error) -> String {
    say!(
        "No pude guardar el calendario: {e}",
        "Couldn’t save the calendar: {e}"
    )
}
pub fn sort(list: &mut [Item]) {
    list.sort_by(|a, b| {
        let key = |i: &Item| (i.start, !i.whole, -i.end);
        key(a)
            .cmp(&key(b))
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.key.uid.cmp(&b.key.uid))
    })
}
/// La dirección para entrar a la reunión: la del evento, o una de videollamada en el lugar o las notas.
fn join(e: &Event) -> Option<String> {
    if let Some(l) = ics::web(&e.link) {
        return Some(l.into());
    }
    const ROOMS: [&str; 9] = [
        "zoom.us/",
        "meet.google.com/",
        "teams.microsoft.com/",
        "teams.live.com/",
        "webex.com/",
        "whereby.com/",
        "meet.jit.si/",
        "gotomeeting.com/",
        "discord.gg/",
    ];
    let words = e.place.split_whitespace().chain(
        e.notes
            .split(|c: char| c.is_whitespace() || "<>\"()".contains(c))
            .take(4000),
    );
    words
        .filter(|w| w.starts_with("https://"))
        .map(|w| w.trim_end_matches([',', '.', ';', ')']))
        .find(|w| {
            // El nombre del servidor, no cualquier parte de la dirección.
            let rest = &w[8..];
            let end = rest.find('/').map_or(rest.len(), |i| i + 1);
            let host = &rest[..end];
            ROOMS
                .iter()
                .any(|r| host == *r || host.ends_with(&format!(".{r}")))
        })
        .and_then(ics::web)
        .map(str::to_owned)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::agenda::event::tests::{at, event, home};
    pub fn def(id: &str) -> Def {
        Def {
            id: id.into(),
            name: id.into(),
            ..Default::default()
        }
    }
    pub struct Folder(pub PathBuf);
    impl Folder {
        pub fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("veil-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn titles(b: &Book) -> Vec<String> {
        let all = b.between(at("20270101"), at("20280101"));
        all.into_iter().map(|i| i.title).collect()
    }
    #[test]
    fn keeps_what_is_written() {
        let f = Folder::new("agenda-guarda");
        let open = || Book::open(f.0.clone(), &[def("personal"), def("trabajo")], home());
        let mut b = open();
        assert!(b.list.len() == 2 && titles(&b).is_empty());
        let gym = b
            .add(
                "personal",
                event("Gym", "20270104T070000", 60, "FREQ=WEEKLY;COUNT=3"),
            )
            .unwrap();
        b.add("personal", event("Médico", "20270105T100000", 30, ""))
            .unwrap();
        assert_eq!(titles(&open()), ["Gym", "Médico", "Gym", "Gym"]);
        // Una sola vez pasa al otro calendario; después, todas.
        let second = Key {
            at: at("20270111T070000"),
            ..gym.clone()
        };
        let mut new = b.event(&second).unwrap().once(second.at);
        new.title = "Pileta".into();
        let moved = b.edit(&second, "trabajo", Scope::One, new).unwrap();
        assert_eq!(b.find_item(&moved).unwrap().title, "Pileta");
        assert_eq!((b.list[0].events.len(), b.list[1].events.len()), (2, 1));
        let first = b.event(&gym).unwrap().once(gym.at);
        b.edit(&gym, "trabajo", Scope::All, first).unwrap();
        assert_eq!((b.list[0].events.len(), b.list[1].events.len()), (1, 2));
        let want = ["Gym", "Médico", "Pileta", "Gym"];
        assert_eq!(
            (titles(&b), titles(&open())),
            (want.map(Into::into).to_vec(), want.map(Into::into).to_vec())
        );
        // Deshacer vuelve paso a paso, también en el disco.
        b.undo().unwrap();
        b.undo().unwrap();
        assert_eq!(titles(&open()), ["Gym", "Médico", "Gym", "Gym"]);
        b.undo().unwrap();
        b.undo().unwrap();
        assert!(!b.undo().unwrap() && titles(&open()).is_empty());
    }
    #[test]
    fn a_broken_file_gives_way_to_the_copy() {
        let f = Folder::new("agenda-roto");
        let open = || Book::open(f.0.clone(), &[def("personal")], home());
        let mut b = open();
        b.add("personal", event("Uno", "20270104T070000", 60, ""))
            .unwrap();
        b.add("personal", event("Dos", "20270105T070000", 60, ""))
            .unwrap();
        let path = f.0.join("personal.ics");
        let whole = fs::read_to_string(&path).unwrap();
        // Cortado por la mitad en cualquier lado: nunca se pierde lo anterior.
        fs::write(&path, &whole[..whole.len() / 2]).unwrap();
        let mut b = open();
        assert!(b.list[0].saved);
        assert_eq!(titles(&b), ["Uno"]);
        assert!(f.0.join("personal.roto").exists());
        b.add("personal", event("Tres", "20270106T070000", 60, ""))
            .unwrap();
        assert_eq!(titles(&open()), ["Uno", "Tres"]);
        // Sin copia se dice y no se escribe encima.
        fs::remove_dir_all(f.0.join("anterior")).unwrap();
        fs::write(&path, "cualquier cosa").unwrap();
        let mut b = open();
        assert!(b.list[0].fault.is_some() && b.owned().count() == 0);
        assert!(b
            .add("personal", event("X", "20270106T070000", 60, ""))
            .is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "cualquier cosa");
        // Un resto de una escritura cortada no molesta.
        fs::write(f.0.join("personal.ics.nuevo"), "BEGIN").unwrap();
        fs::write(&path, &whole).unwrap();
        assert_eq!(titles(&open()), ["Uno", "Dos"]);
    }
    #[test]
    fn other_programs_can_write_too() {
        let f = Folder::new("agenda-otro");
        let mut b = Book::open(f.0.clone(), &[def("personal")], home());
        b.add("personal", event("Uno", "20270104T070000", 60, ""))
            .unwrap();
        let path = f.0.join("personal.ics");
        let more = ics::write("personal", &[event("Ajeno", "20270103T070000", 60, "")]);
        fs::write(&path, more).unwrap();
        b.add("personal", event("Dos", "20270105T070000", 60, ""))
            .unwrap();
        assert_eq!(titles(&b), ["Ajeno", "Dos"]);
        // Uno que nadie nombra aparece igual, con su nombre.
        let loose = ics::write("Facultad", &[event("Parcial", "20270201T080000", 60, "")]);
        fs::write(f.0.join("facultad.ics"), loose).unwrap();
        fs::write(f.0.join("vacio.ics"), ics::write("Nada", &[])).unwrap();
        let b = Book::open(f.0.clone(), &[def("personal")], home());
        assert_eq!((b.list.len(), b.list[1].name()), (2, "Facultad"));
        // Sacarlo lo aparta, no lo borra.
        let mut b = b;
        b.leave("facultad").unwrap();
        assert!(!f.0.join("facultad.ics").exists());
        assert_eq!(fs::read_dir(f.0.join("quitados")).unwrap().count(), 1);
    }
    #[test]
    fn a_failed_write_changes_nothing() {
        let f = Folder::new("agenda-falla");
        let mut b = Book::open(f.0.clone(), &[def("personal")], home());
        b.add("personal", event("Uno", "20270104T070000", 60, ""))
            .unwrap();
        // Una carpeta donde va el archivo nuevo: no se puede escribir.
        fs::create_dir(f.0.join("personal.ics.nuevo")).unwrap();
        let rev = b.rev;
        assert!(b
            .add("personal", event("Dos", "20270105T070000", 60, ""))
            .is_err());
        assert_eq!((titles(&b), b.rev), (vec!["Uno".to_owned()], rev));
        fs::remove_dir(f.0.join("personal.ics.nuevo")).unwrap();
        b.add("personal", event("Dos", "20270105T070000", 60, ""))
            .unwrap();
        assert_eq!(titles(&b), ["Uno", "Dos"]);
    }
    #[test]
    fn days_and_alerts() {
        let mut meet = event("Reunión", "20270104T100000", 60, "FREQ=DAILY;COUNT=3");
        meet.alarms = vec![10, 1440];
        let mut trip = event("Viaje", "20270104", 2 * 1440, "");
        trip.alarms = vec![-540, 900];
        let night = event("Fiesta", "20270104T230000", 180, "");
        let mut b = Book::with(
            home(),
            vec![
                (def("a"), vec![meet.clone(), trip, night]),
                (def("b"), vec![meet]),
            ],
        );
        let day = day_of(at("20270105"));
        let list = b.days(day, 1);
        let names: Vec<_> = list
            .iter()
            .map(|i| (i.title.as_str(), i.hours(day, false)))
            .collect();
        assert_eq!(names[0], ("Viaje", "Todo el día".into()));
        assert_eq!(names[1], ("Fiesta", "Hasta las 02:00".into()));
        assert_eq!(names.len(), 4, "{names:?}");
        assert_eq!(names[2], ("Reunión", "10:00 – 11:00".into()));
        assert_eq!(list.iter().filter(|i| i.band()).count(), 1);
        // Los avisos de dos calendarios iguales salen una vez.
        let utc = |s: &str| home().utc(at(s));
        let all = b.alerts(utc("20270103"), utc("20270105"));
        let all: Vec<_> = all
            .iter()
            .map(|(t, i)| (home().wall(*t), i.title.as_str()))
            .collect();
        assert_eq!(
            all,
            [
                (at("20270103T090000"), "Viaje"),
                (at("20270103T100000"), "Reunión"),
                (at("20270104T090000"), "Viaje"),
                (at("20270104T095000"), "Reunión"),
                (at("20270104T100000"), "Reunión"),
            ]
        );
        b.list[0].def.on = false;
        b.list[1].def.alerts = false;
        assert!(b.alerts(utc("20270103"), utc("20270105")).is_empty());
        assert_eq!(b.days(day, 1).len(), 1);
    }
    #[test]
    fn finds_events() {
        let b = Book::with(
            home(),
            vec![(
                def("a"),
                vec![
                    event("Médico de Ana", "20260104T100000", 60, ""),
                    event("Médico", "20270304T100000", 60, ""),
                    event("Gym", "20260104T100000", 60, "FREQ=WEEKLY"),
                ],
            )],
        );
        let now = home().utc(at("20270104T120000"));
        let found = b.search("medico", now, 9);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].title, "Médico");
        assert_eq!(b.search("ANA med", now, 9).len(), 1);
        let gym = &b.search("gym", now, 9)[0];
        assert_eq!(gym.from, at("20270110T100000"));
        assert!(b.search("", now, 9).is_empty() && b.search("nada", now, 9).is_empty());
    }
    #[test]
    fn rooms_and_names() {
        let mut e = event("x", "20270104T100000", 60, "");
        e.notes = "Unirse: <https://us02web.zoom.us/j/123?pwd=a>. Gracias".into();
        assert_eq!(
            join(&e).as_deref(),
            Some("https://us02web.zoom.us/j/123?pwd=a")
        );
        e.notes = "https://malo.test/zoom.us/j https://zoom.us.malo.test/x".into();
        assert_eq!(join(&e), None);
        e.place = "https://meet.google.com/abc-def".into();
        assert!(join(&e).is_some());
        for (name, id) in [
            ("Trabajo y más", "trabajo-y-mas"),
            ("Año Ñandú", "ano-nandu"),
            ("CON", "calendario"),
            ("..\\..\\x", "x"),
            ("🎂", "calendario"),
        ] {
            assert_eq!(slug(name), id);
            assert!(safe(id))
        }
        assert!(!safe("com1") && !safe("../x") && !safe("") && !safe("A"));
        let f = Folder::new("agenda-nombres");
        let b = Book::open(f.0.clone(), &[def("personal")], home());
        assert_eq!(b.free_id("Personal"), "personal-2");
    }
    #[test]
    fn a_big_calendar_is_quick() {
        let mut all = vec![];
        for i in 0..15_000 {
            let mut e = event(&format!("Evento {i}"), "20200101T100000", 60, "");
            e.start += i64::from(i % 3650) * DAY;
            all.push(e)
        }
        for i in 0..500 {
            all.push(event(
                &format!("Serie {i}"),
                "20200101T100000",
                60,
                "FREQ=WEEKLY",
            ))
        }
        let b = Book::with(home(), vec![(def("a"), all)]);
        let now = std::time::Instant::now();
        let n = b.days(day_of(at("20270101")), 42).len();
        assert!(n > 3000);
        // Con margen de sobra para una compilación sin optimizar y un equipo ocupado.
        assert!(now.elapsed().as_millis() < 3000, "{:?}", now.elapsed());
    }
}
