//! Las notas y las listas de tareas sin su widget: los mismos archivos, para quien los lee o les suma
//! algo desde afuera. No dibuja nada ni borra ninguno.
use super::{
    notes::{self, Paged},
    tasks, *,
};
use crate::rank::fold;

/// Letras del nombre de una nota: las de su primer renglón.
const NAME: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Sheaf {
    pub id: String,
    /// Una lista para marcar, y no una nota.
    pub tasks: bool,
    pub title: String,
    pub text: String,
    /// Hay un widget que la muestra.
    pub shown: bool,
}
fn stem(s: &Spot) -> Option<String> {
    Some(notes::path(s).file_stem()?.to_str()?.to_owned())
}
/// Sin un widget que lo diga, es una lista si todos sus renglones tienen casilla.
fn boxes(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next();
    let own = |l: &str| ["[ ]", "[x]", "[X]"].iter().any(|b| l.starts_with(b));
    first.is_some_and(own) && lines.all(own)
}
fn named(text: &str) -> Option<String> {
    let first = text
        .lines()
        .map(|l| l.trim().trim_start_matches('#').trim());
    let first = first.into_iter().find(|l| !l.is_empty())?;
    Some(first.chars().take(NAME).collect())
}
/// Todas: primero las que están en el escritorio, en su orden.
pub fn all(c: &Config) -> Vec<Sheaf> {
    let mut out: Vec<Sheaf> = vec![];
    let mut put = |id: String, spot: Option<&Spot>| {
        if out.iter().any(|p| p.id == id) {
            return;
        }
        let (file, text) = Paged::open(notes::folder().join(format!("{id}.txt")));
        if file.error.is_some() {
            return;
        }
        let tasks = spot.map_or_else(|| boxes(&text), |s| s.kind == "tasks");
        let own = spot.and_then(|s| s.options.get("title")?.as_str());
        let own = own.map(str::trim).filter(|t| tasks && !t.is_empty());
        let title = own.map(str::to_owned);
        let title = title.or_else(|| named(&text).filter(|_| !tasks));
        out.push(Sheaf {
            title: title.unwrap_or_else(|| id.clone()),
            id,
            tasks,
            text,
            shown: spot.is_some(),
        })
    };
    let own = |s: &&Spot| matches!(s.kind.as_str(), "notes" | "tasks");
    for s in c.desk.iter().filter(own) {
        if let Some(id) = stem(s) {
            put(id, Some(s))
        }
    }
    for id in notes::list() {
        put(id, None)
    }
    out
}
/// Un widget nuevo de tareas muestra la lista que ya había, si ninguno la muestra: pudo haberla
/// escrito el asistente.
pub fn shown(list: &[Spot], mut new: Spot) -> Spot {
    if new.kind == "tasks" {
        let used: Vec<_> = list.iter().filter_map(stem).collect();
        let idle = notes::list().into_iter().find(|id| {
            let own = || Paged::open(notes::folder().join(format!("{id}.txt"))).1;
            !used.contains(id) && boxes(&own())
        });
        if let Some(id) = idle {
            new.options.insert("file".into(), id.into());
        }
    }
    new
}
/// La que se nombra: por su identificador, por su título entero, o la única que lo contiene.
pub fn find<'a>(all: &'a [Sheaf], name: &str) -> Option<&'a Sheaf> {
    let want = fold(name.trim());
    if want.is_empty() {
        return None;
    }
    let same = |p: &&Sheaf| p.id == name.trim() || fold(&p.title) == want;
    if let Some(p) = all.iter().find(same) {
        return Some(p);
    }
    let mut some = all.iter().filter(|p| fold(&p.title).contains(&want));
    let first = some.next()?;
    some.next().is_none().then_some(first)
}
/// Lo que se escribió, para poder volver atrás.
#[derive(Clone, Debug, PartialEq)]
pub struct Wrote {
    pub id: String,
    before: String,
    after: String,
}
/// Cambia un archivo entero de una vez. Lo que haya escrito otro programa queda en una copia.
pub fn write(id: &str, f: impl FnOnce(&str) -> Result<String, String>) -> Result<Wrote, String> {
    if !crate::scene::name(id) {
        return Err("that note does not exist".into());
    }
    let (mut file, before) = Paged::open(notes::folder().join(format!("{id}.txt")));
    if let Some(why) = &file.error {
        return Err(why.clone());
    }
    let after = f(&before)?;
    if after.len() > text::LIMIT {
        return Err("the note would be too long: suggest starting another one".into());
    }
    if !file.write(&after) {
        return Err("the note could not be saved".into());
    }
    Ok(Wrote {
        id: id.into(),
        before,
        after,
    })
}
/// Deja la nota como estaba, si nadie la cambió desde entonces.
pub fn undo(w: &Wrote) -> bool {
    let back = |now: &str| (now == w.after).then(|| w.before.clone());
    write(&w.id, |now| back(now).ok_or_else(String::new)).is_ok()
}
/// Un texto debajo de lo que ya había.
pub fn below(old: &str, more: &str) -> String {
    let old = old.trim_end();
    if old.is_empty() {
        more.trim().into()
    } else {
        format!("{old}\n{}", more.trim())
    }
}
/// Suma tareas pendientes. Las que ya estaban no se repiten. Devuelve las que entraron.
pub fn add(old: &str, more: &[String]) -> Result<(String, Vec<String>), String> {
    let mut list = tasks::parse(old);
    let mut new = vec![];
    for text in more {
        let there = |t: &tasks::Task| !t.done && fold(&t.text) == fold(text);
        if list.iter().any(there) {
            continue;
        }
        if list.len() >= tasks::MOST {
            return Err("that list is full".into());
        }
        list.push(tasks::Task {
            done: false,
            text: text.clone(),
        });
        new.push(text.clone())
    }
    Ok((tasks::write(&list), new))
}
/// Marca o desmarca las que se nombran. Devuelve cuáles fueron y las que no se encontraron.
pub fn mark(old: &str, which: &[String], done: bool) -> (String, Vec<String>, Vec<String>) {
    let mut list = tasks::parse(old);
    let (mut did, mut lost) = (vec![], vec![]);
    for name in which {
        let want = fold(name.trim());
        let open = |t: &tasks::Task| t.done != done;
        let same = |t: &tasks::Task| open(t) && fold(&t.text) == want;
        let like = |t: &tasks::Task| open(t) && fold(&t.text).contains(&want);
        let one = list.iter().position(same).or_else(|| {
            let sure = !want.is_empty() && list.iter().filter(|t| like(t)).count() == 1;
            list.iter().position(like).filter(|_| sure)
        });
        match one {
            Some(i) => {
                list[i].done = done;
                did.push(list[i].text.clone())
            }
            None => lost.push(name.clone()),
        }
    }
    (tasks::write(&list), did, lost)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn tasks_come_and_go() {
        let (text, new) = add("[ ] Pan\n[x] Leche\n", &list(&["pan", "Leche", "Café"])).unwrap();
        // El pan ya estaba; la leche ya se había comprado y hace falta de nuevo.
        assert_eq!(text, "[ ] Pan\n[x] Leche\n[ ] Leche\n[ ] Café\n");
        assert_eq!(new, ["Leche", "Café"]);
        let full = "[ ] a\n".repeat(tasks::MOST);
        assert!(add(&full, &list(&["otra"])).is_err());
        let old = "[ ] Llamar al contador\n[ ] Llamar a Laura\n[x] Pan\n";
        let (text, did, lost) = mark(old, &list(&["contador", "llamar", "pan"]), true);
        // Con la primera hecha, «llamar» ya es una sola. El pan ya estaba.
        assert_eq!(did, ["Llamar al contador", "Llamar a Laura"]);
        assert_eq!(lost, ["pan"]);
        assert_eq!(
            text,
            "[x] Llamar al contador\n[x] Llamar a Laura\n[x] Pan\n"
        );
        let (text, did, lost) = mark(old, &list(&["llamar"]), true);
        assert_eq!((text.as_str(), did.len(), lost.len()), (old, 0, 1));
    }
    #[test]
    fn found_by_name_only_without_doubt() {
        let one = |id: &str, title: &str| Sheaf {
            id: id.into(),
            tasks: false,
            title: title.into(),
            text: String::new(),
            shown: false,
        };
        let all = [
            one("nota", "Ideas para el viaje"),
            one("nota-2", "Ideas de regalos"),
            one("tareas", "Compras"),
        ];
        let id = |n: &str| find(&all, n).map(|p| p.id.as_str());
        assert_eq!(id("nota-2"), Some("nota-2"));
        assert_eq!(id("compras"), Some("tareas"));
        assert_eq!(id("viaje"), Some("nota"));
        assert_eq!(id("ideas"), None);
        assert_eq!(id("  "), None);
        assert_eq!(id("../config"), None);
    }
    #[test]
    fn writes_and_goes_back() {
        let id = "asistente-prueba";
        let file = notes::folder().join(format!("{id}.txt"));
        let _ = std::fs::remove_file(&file);
        let one = write(id, |old| Ok(below(old, "Primera idea"))).unwrap();
        let two = write(id, |old| Ok(below(old, "\nSegunda\n"))).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "Primera idea\nSegunda"
        );
        let c = Config {
            desk: vec![],
            ..Config::factory()
        };
        let all = all(&c);
        let own = all.iter().find(|p| p.id == id).unwrap();
        assert_eq!((own.title.as_str(), own.tasks), ("Primera idea", false));
        // La primera ya no es lo último que pasó: no se pisa lo que vino después.
        assert!(!undo(&one) && undo(&two) && undo(&one));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
        assert!(write("../config", |_| Ok("x".into())).is_err());
        assert!(write(id, |_| Ok("a".repeat(text::LIMIT + 1))).is_err());
        // Una lista que nadie muestra es la que muestra el próximo widget de tareas, una sola vez.
        let list = "asistente-lista";
        write(list, |_| Ok("[ ] Pan\n".into())).unwrap();
        let one = shown(&[], offered("tasks"));
        assert_eq!(stem(&one).as_deref(), Some(list));
        let two = shown(&[one], offered("tasks"));
        assert_ne!(stem(&two).as_deref(), Some(list));
        let _ = std::fs::remove_file(notes::folder().join(format!("{list}.txt")));
        assert!(boxes("[ ] a\n\n[x] b") && !boxes("[ ] a\nb") && !boxes(""));
        let _ = std::fs::remove_file(&file);
    }
}
