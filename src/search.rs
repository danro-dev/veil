//! Buscador: qué se pidió, qué coincide y en qué orden. Sin ventanas.
use crate::{
    ambient,
    apps::App,
    calc,
    catalog::{self, Toggle},
    clips::Clips,
    files::{self, Files},
    panel::Action,
    rank::{self, Hit, Name, Query, Usage},
    shell::{Entry, WindowId},
};
pub use rank::fold;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

/// Tabla `[search]` de config.toml.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Finder {
    /// Recordar qué se abre para subirlo.
    pub history: bool,
    pub files: bool,
    pub web: String,
    pub clipboard: bool,
    /// Cambiador de ventanas con Alt + Espacio.
    pub switcher: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skip_folders: Vec<String>,
    /// Programas cuyas copias no se guardan.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skip_apps: Vec<String>,
}
impl Default for Finder {
    fn default() -> Self {
        Self {
            history: true,
            files: true,
            web: "google".into(),
            clipboard: false,
            switcher: false,
            skip_folders: vec![],
            skip_apps: vec![],
        }
    }
}
/// Buscadores web: valor guardado, nombre y dirección.
pub const ENGINES: [(&str, &str, &str); 4] = [
    ("google", "Google", "https://www.google.com/search?q="),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    ("brave", "Brave", "https://search.brave.com/search?q="),
];
impl Finder {
    pub fn valid(&self) -> bool {
        ENGINES.iter().any(|e| e.0 == self.web)
            && self.skip_folders.iter().all(|p| Path::new(p).is_absolute())
            && self.skip_apps.iter().all(|p| p.chars().count() <= 100)
    }
    pub fn engine(&self) -> &'static str {
        ENGINES
            .iter()
            .find(|e| e.0 == self.web)
            .map_or(tr!("la web"), |e| e.1)
    }
    /// Dirección completa. Lo escrito va codificado: nunca puede cambiar el sitio.
    pub fn address(&self, text: &str) -> String {
        let base = ENGINES
            .iter()
            .find(|e| e.0 == self.web)
            .unwrap_or(&ENGINES[0]);
        let mut out = base.2.to_owned();
        for b in text.trim().bytes() {
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    out.push(b as char)
                }
                b' ' => out.push('+'),
                _ => out += &format!("%{b:02X}"),
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scope {
    #[default]
    All,
    Windows,
    Apps,
    Commands,
}
pub const SCOPES: [(Scope, &str); 4] = [
    (Scope::All, "Todo"),
    (Scope::Windows, "Ventanas"),
    (Scope::Apps, "Aplicaciones"),
    (Scope::Commands, "Acciones"),
];
/// Qué se ve con el cuadro vacío.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Home {
    #[default]
    Windows,
    Launcher,
    Clips,
    /// Cambiador con la tecla sostenida.
    Switch,
}
/// Qué se busca, según el primer signo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    All,
    Calc,
    Commands,
    /// Con `//`, dentro del contenido.
    Files(bool),
    Windows,
    Emoji,
    Web,
    Clips,
    /// Una pregunta para el asistente.
    Mind,
}
/// Prefijo, para qué sirve y qué se dice con el cuadro vacío detrás de él.
pub const PREFIXES: [(&str, &str, &str); 7] = [
    (
        "=",
        "calcular",
        "Escribí una cuenta o una conversión: 200 + 10 %, 5 km a mi",
    ),
    (">", "acciones", "Escribí una acción de VEIL o de Windows"),
    (
        "/",
        "archivos",
        "Usa el índice de Windows. No sale de tu equipo. Con // busca en el contenido",
    ),
    ("@", "ventanas", "Escribí el título de una ventana"),
    (":", "emojis", "Escribí el nombre de un emoji o símbolo"),
    ("?", "web", "Se abre en tu navegador recién al pulsar Enter"),
    (
        ASK,
        "preguntar",
        "Escribí una pregunta para el asistente. Se manda recién al pulsar Enter",
    ),
];
/// Con qué signo se le pregunta al asistente.
pub const ASK: &str = "!";
/// Letras que entran en la búsqueda, y en una pregunta.
const MOST: [usize; 2] = [256, 1000];
pub fn route(text: &str) -> (Mode, &str) {
    let rest = |n: usize| text[n..].trim();
    match text.as_bytes() {
        [b'=', ..] => (Mode::Calc, rest(1)),
        [b'>', ..] => (Mode::Commands, rest(1)),
        [b'/', b'/', ..] => (Mode::Files(true), rest(2)),
        [b'/', ..] => (Mode::Files(false), rest(1)),
        [b'@', ..] => (Mode::Windows, rest(1)),
        [b':', ..] => (Mode::Emoji, rest(1)),
        [b'?', ..] => (Mode::Web, rest(1)),
        [b'!', ..] => (Mode::Mind, rest(1)),
        _ => (Mode::All, text.trim()),
    }
}

#[derive(Clone)]
pub struct Row {
    pub title: String,
    pub detail: String,
    pub icon: String,
    pub action: Action,
    pub minimized: bool,
    pub monitor: Option<usize>,
    /// Letras del título que coincidieron.
    pub marks: Vec<usize>,
    points: i32,
}
impl Row {
    fn new(title: &str, detail: &str, icon: &str, action: Action) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            icon: icon.into(),
            action,
            minimized: false,
            monitor: None,
            marks: vec![],
            points: 0,
        }
    }
    pub fn verb(&self) -> &str {
        match self.action {
            Action::Focus(_) => tr!("Cambiar a"),
            Action::Launch(_) | Action::Settings(_) | Action::File(_) => tr!("Abrir"),
            Action::Copy(_) | Action::Paste(_) => tr!("Copiar"),
            Action::Web(_) | Action::Query(_) => tr!("Buscar"),
            Action::Mind(crate::mind::Do::Ask(_)) => tr!("Preguntar"),
            _ => tr!("Acción"),
        }
    }
}
/// Una aplicación con su nombre ya analizado.
pub struct Known {
    pub app: App,
    name: Name,
}

#[derive(Default)]
pub struct Search {
    pub home: Home,
    pub song: Option<crate::media::Session>,
    /// Nombres de los espacios de trabajo.
    pub spaces: Vec<String>,
    /// Nombre e icono de cada automatización.
    pub runs: Vec<(String, &'static str)>,
    /// A dónde va una pregunta, si el asistente está encendido. Vacío: no sale del equipo.
    pub mind: Option<String>,
    /// Lo que se preguntó desde acá, qué contestó y si falló.
    pub answer: Option<Reply>,
    pub answering: bool,
    pub query: String,
    pub scope: Scope,
    pub rows: Vec<Row>,
    pub selected: Option<usize>,
    pub offset: usize,
    pub lost: bool,
    /// No hubo resultados: las filas son lo que se puede hacer igual.
    pub nothing: bool,
    pub origin: Option<WindowId>,
    pub monitors: Vec<isize>,
    /// Filas que entran a la vista.
    pub page: usize,
    pub finder: Finder,
    pub usage: Usage,
    pub files: Files,
    pub clips: Clips,
    /// Ventana a la que avisan los hilos.
    pub dock: isize,
    /// Orden de uso de las ventanas, para el cambiador.
    pub recent: Vec<isize>,
    before_query: Option<Action>,
    pub known: Vec<Known>,
    /// La hora de los eventos, de a doce.
    pub twelve: bool,
}
/// Una pregunta hecha desde el buscador y su respuesta, hasta donde llegó.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub ask: String,
    pub text: String,
    pub error: Option<String>,
    /// El error se arregla en Personalización → Conexiones.
    pub fix: bool,
    /// Se terminó lo que incluye el plan.
    pub spent: bool,
}
/// Un signo y sus nombres por línea, en español y en inglés, en el mismo orden.
const EMOJIS: [&str; 2] = [include_str!("emojis.txt"), include_str!("emojis.en.txt")];
const NEW: &str = "\u{e8a5}";

impl Search {
    pub fn open(&mut self, home: Home, origin: Option<WindowId>, apps: &[Entry], scope: Scope) {
        self.home = home;
        self.origin = origin;
        self.scope = scope;
        self.query.clear();
        self.before_query = None;
        self.files.stop();
        self.rebuild(apps, true);
        if home == Home::Switch && self.rows.len() > 1 {
            // La primera es la que ya está al frente.
            self.select(1)
        }
    }
    pub fn close(&mut self) {
        self.files.stop();
        self.rows.clear();
        self.query.clear()
    }
    pub fn set_apps(&mut self, apps: &[App]) {
        self.known = apps
            .iter()
            .map(|app| Known {
                name: Name::new(&app.name),
                app: app.clone(),
            })
            .collect()
    }
    pub fn mode(&self) -> (Mode, &str) {
        if self.home == Home::Clips {
            return (Mode::Clips, self.query.trim());
        }
        route(&self.query)
    }
    /// Lo escrito es una pregunta para el asistente.
    pub fn asking(&self) -> bool {
        self.mode().0 == Mode::Mind
    }
    /// Los signos que se ofrecen. El del asistente, solo si está encendido.
    pub fn signs(&self) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
        let mind = self.mind.is_some();
        PREFIXES.into_iter().filter(move |p| mind || p.0 != ASK)
    }
    /// La respuesta a lo que está escrito ahora.
    pub fn reply(&self) -> Option<&Reply> {
        let (mode, text) = self.mode();
        let own = |r: &&Reply| mode == Mode::Mind && r.ask == text;
        self.answer.as_ref().filter(own)
    }
    pub fn filter(&mut self, scope: Scope, apps: &[Entry]) {
        self.before_query = None;
        self.scope = scope;
        self.rebuild(apps, true);
    }
    pub fn grid(&self) -> bool {
        self.home == Home::Windows
            && self.query.is_empty()
            && matches!(self.scope, Scope::All | Scope::Windows)
    }
    /// Se ve la grilla del lanzador.
    pub fn tiles(&self) -> bool {
        self.home == Home::Launcher && self.query.is_empty()
    }
    pub fn current(&self) -> Option<Action> {
        self.rows.get(self.selected?).map(|r| r.action.clone())
    }
    pub fn select(&mut self, index: usize) {
        if self.rows.is_empty() {
            self.selected = None;
            self.offset = 0;
            return;
        }
        let i = index.min(self.rows.len() - 1);
        self.selected = Some(i);
        self.lost = false;
        let page = self.page.max(1);
        self.offset = if self.grid() {
            i / 6 * 6
        } else {
            self.offset.min(i).max(i.saturating_sub(page - 1))
        };
    }
    pub fn step(&mut self, delta: i32) {
        let i = self
            .selected
            .map_or(self.offset as i32, |i| i as i32 + delta);
        self.select(i.max(0) as usize)
    }
    /// Pasa a la siguiente dando la vuelta, como un cambiador de ventanas.
    pub fn turn(&mut self, by: i32) {
        let long = self.rows.len() as i32;
        if long > 0 {
            let i = self.selected.map_or(0, |i| i as i32 + by);
            self.select(i.rem_euclid(long) as usize)
        }
    }
    /// Filas que entran a la vista. Lo elegido sigue visible.
    pub fn fit(&mut self, page: usize) {
        if self.page != page {
            self.page = page;
            if let Some(i) = self.selected {
                self.select(i)
            }
        }
    }
    pub fn edit(&mut self, ch: char, apps: &[Entry]) {
        if self.query.is_empty() {
            self.before_query = self.current()
        }
        if ch == '\u{8}' {
            self.query.pop();
        } else if !ch.is_control() && self.query.len() < MOST[usize::from(self.asking())] {
            self.query.push(ch)
        } else {
            return;
        }
        self.typed(apps)
    }
    pub fn write(&mut self, text: &str, apps: &[Entry]) {
        if self.query.is_empty() {
            self.before_query = self.current()
        }
        self.query = text.into();
        self.typed(apps)
    }
    fn typed(&mut self, apps: &[Entry]) {
        self.rebuild(apps, true);
        if self.query.is_empty() {
            if let Some(a) = self.before_query.take() {
                self.restore(&a)
            }
        }
    }
    fn restore(&mut self, action: &Action) {
        if let Some(i) = self.rows.iter().position(|r| r.action == *action) {
            self.select(i)
        } else if self.asking() {
            // Al llegar la respuesta, la primera fila es seguir en el asistente.
            self.select(0)
        } else {
            // Never let Enter target the row that inherited a closed window's position.
            self.selected = None;
            self.lost = true;
            self.offset = 0;
        }
    }
    /// Con qué se recuerda el uso de algo que se abrió. Nada si no se recuerda.
    pub fn identity(&self, action: &Action, apps: &[Entry]) -> Option<String> {
        if let Action::Launch(path) = action {
            if self.known.iter().any(|k| k.app.path == *path) {
                return Some(path.clone());
            }
            // Un anclado es otro archivo: cuenta como la aplicación que abre.
            let e = apps.iter().find(|e| e.path == *path)?;
            return Some(self.own_id(e));
        }
        let id = |a: &Action| catalog::all().into_iter().find(|i| i.action == *a);
        id(action).map(|i| i.id.to_owned())
    }
    fn own_id(&self, e: &Entry) -> String {
        let name = fold(&e.name);
        let same = |k: &&Known| k.app.key == e.key && fold(&k.app.name) == name;
        let any = |k: &&Known| k.app.key == e.key;
        let list = &self.known;
        let found = list.iter().find(same).or_else(|| list.iter().find(any));
        found.map_or_else(|| e.path.clone(), |k| k.app.path.clone())
    }
    /// Las últimas abiertas que siguen instaladas.
    pub fn latest(&self) -> impl Iterator<Item = &App> {
        self.usage
            .latest()
            .into_iter()
            .filter_map(|id| self.known.iter().find(|k| k.app.path == id))
            .map(|k| &k.app)
    }
    pub fn rebuild(&mut self, apps: &[Entry], reset: bool) {
        let previous = self.current();
        self.nothing = false;
        let (mode, text) = self.mode();
        let text = text.to_owned();
        let mut rows = match mode {
            _ if self.home == Home::Switch => self.switcher(apps),
            Mode::Calc => sum(&text),
            Mode::Emoji => emojis(&text),
            Mode::Web => self.web(&text),
            Mode::Files(inside) => self.found(&text, inside),
            Mode::Clips => self.copies(&text),
            Mode::Mind => self.ask(&text),
            Mode::Windows => self.matching(apps, &text, Scope::Windows),
            Mode::Commands => self.matching(apps, &text, Scope::Commands),
            Mode::All if self.grid() => self.matching(apps, "", Scope::Windows),
            Mode::All if self.tiles() => vec![],
            Mode::All => {
                let mut rows = self.matching(apps, &text, self.scope);
                if let Some(v) = calc::guess(&text).filter(|_| self.scope == Scope::All) {
                    rows.insert(0, result(v))
                }
                rows
            }
        };
        if rows.is_empty() && mode == Mode::All && !text.is_empty() {
            self.nothing = true;
            rows = self.web(&text);
            rows.push(Row::new(
                tr!("Buscar en archivos"),
                tr!("Con el índice de Windows"),
                NEW,
                Action::Query(format!("/{text}")),
            ))
        }
        let whole = mode == Mode::All && self.scope == Scope::All && !text.is_empty();
        if whole && self.home != Home::Switch && self.mind.is_some() {
            // Al final: escribir algo y pulsar Enter nunca manda nada a otro lado sin querer.
            let mut row = self.question(&text);
            row.title = tr!("Preguntarle al asistente").into();
            rows.push(row)
        }
        self.rows = rows;
        if reset {
            self.offset = 0;
            self.lost = false;
            self.select(0);
            if self.nothing {
                // Enter no manda nada a la web sin haberlo elegido.
                self.selected = None
            }
        } else if let Some(a) = previous {
            self.restore(&a)
        } else if !self.lost && !self.nothing {
            self.select(0)
        }
    }
    fn web(&self, text: &str) -> Vec<Row> {
        if text.is_empty() {
            return vec![];
        }
        vec![Row::new(
            &say!(
                "Buscar «{text}» en {}",
                "Search “{text}” in {}",
                self.finder.engine()
            ),
            tr!("Se abre en tu navegador"),
            "\u{e774}",
            Action::Web(text.into()),
        )]
    }
    fn question(&self, text: &str) -> Row {
        let detail = match self.mind.as_deref() {
            None | Some("") => tr!("El modelo corre en este equipo").into(),
            Some(place) => say!("Se manda a {place}", "It’s sent to {place}"),
        };
        let act = Action::Mind(crate::mind::Do::Ask(text.into()));
        Row::new(text, &detail, crate::mind::GLYPH, act)
    }
    /// La pregunta y, cuando ya se hizo, qué se puede hacer con la respuesta.
    fn ask(&self, text: &str) -> Vec<Row> {
        use crate::{
            mind::Do,
            panel::{section, Page},
        };
        let links = |title: &str| {
            let act = Action::Settings(section::LINKS);
            Row::new(title, tr!("Personalización → Conexiones"), "\u{e713}", act)
        };
        if self.mind.is_none() {
            return vec![links(tr!("El asistente está apagado"))];
        }
        if text.is_empty() {
            return vec![];
        }
        let Some(r) = self.reply() else {
            return vec![self.question(text)];
        };
        let open = Action::Page(Page::Mind);
        let next = tr!("La conversación entera, con más lugar");
        let mut rows = vec![Row::new(
            tr!("Seguir en el asistente"),
            next,
            crate::mind::GLYPH,
            open,
        )];
        rows.push(if self.answering {
            Row::new(tr!("Parar"), "", "\u{e71a}", Action::Mind(Do::Stop))
        } else if r.fix {
            links(tr!("Abrir Conexiones"))
        } else if r.spent {
            Row::new(tr!("Ver uso"), "", "\u{e8a7}", Action::Mind(Do::Usage))
        } else if r.error.is_some() {
            Row::new(tr!("Reintentar"), "", "\u{e72c}", Action::Mind(Do::Again))
        } else {
            let copy = Action::Copy(r.text.clone());
            Row::new(tr!("Copiar la respuesta"), "", "\u{e8c8}", copy)
        });
        rows
    }
    fn found(&mut self, text: &str, inside: bool) -> Vec<Row> {
        if !self.finder.files {
            let mut row = Row::new(
                tr!("Encender la búsqueda de archivos"),
                tr!(PREFIXES[2].2),
                NEW,
                Action::Toggle(Toggle::Files),
            );
            row.points = 1;
            return vec![row];
        }
        let skip = std::mem::take(&mut self.finder.skip_folders);
        self.files.seek(text, inside, &skip, self.dock);
        self.finder.skip_folders = skip;
        if self.files.off {
            return vec![Row::new(
                tr!("La búsqueda de Windows está apagada"),
                tr!("Abrir su configuración"),
                "\u{e7ba}",
                Action::Launch("ms-settings:cortana-windowssearch".into()),
            )];
        }
        let q = Query::new(text);
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        self.files
            .rows
            .iter()
            .map(|path| {
                let p = Path::new(path);
                let name = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
                let folder = p.parent().map(|p| p.to_string_lossy().into_owned());
                let folder = folder.unwrap_or_default();
                let short = match folder.strip_prefix(&home) {
                    Some(rest) if !home.is_empty() => format!("~{rest}"),
                    _ => folder,
                };
                let mut row = Row::new(&name, &short, path, Action::File(path.clone()));
                if !inside {
                    let hit = rank::score(&q, &Name::new(&name), "");
                    row.marks = hit.map(|h| h.1).unwrap_or_default()
                }
                row
            })
            .collect()
    }
    fn copies(&self, text: &str) -> Vec<Row> {
        if !self.finder.clipboard {
            return vec![Row::new(
                tr!("Guardar lo que copiás"),
                tr!("Está apagado. Los textos quedan en memoria hasta bloquear la sesión"),
                "\u{e8c8}",
                Action::Toggle(Toggle::Clipboard),
            )];
        }
        let q = Query::new(text);
        let mut out = vec![];
        for clip in &self.clips.list {
            let line: String = clip.text.split_whitespace().collect::<Vec<_>>().join(" ");
            let short: String = line.chars().take(160).collect();
            let Some((_, marks)) = rank::score(&q, &Name::new(&short), &fold(&line)) else {
                continue;
            };
            let lines = clip.text.lines().count();
            let size = clip.text.chars().count();
            let detail = match lines {
                0 | 1 => say!("{size} letras", "{size} letters"),
                n => say!("{n} líneas", "{n} lines"),
            };
            let icon = if clip.fixed { "\u{e718}" } else { "\u{e8c8}" };
            let mut row = Row::new(&short, &detail, icon, Action::Paste(clip.id));
            row.marks = marks;
            // Lo fijado queda arriba.
            row.points = i32::from(clip.fixed);
            out.push(row)
        }
        out.sort_by_key(|r| -r.points);
        out
    }
    /// Las ventanas, de la última usada a la primera.
    fn switcher(&self, apps: &[Entry]) -> Vec<Row> {
        let mut rows = self.matching(apps, "", Scope::Windows);
        let place = |r: &Row| match r.action {
            Action::Focus(id) => self.recent.iter().position(|h| *h == id.hwnd),
            _ => None,
        };
        rows.sort_by_key(|r| place(r).unwrap_or(usize::MAX));
        rows
    }
    /// Ventanas, aplicaciones y acciones que coinciden, de mejor a peor.
    fn matching(&self, apps: &[Entry], text: &str, scope: Scope) -> Vec<Row> {
        let q = Query::new(text);
        let mut rows = self.gather(apps, &q, text, scope, false);
        if !q.is_empty() && rows.len() < 5 {
            // Recién acá se prueba con errores: con buenos resultados solo agregaría ruido.
            rows.extend(self.gather(apps, &q, text, scope, true))
        }
        if !q.is_empty() {
            rows.sort_by_cached_key(|r| (-r.points, r.title.chars().count(), fold(&r.title)))
        }
        if scope == Scope::Windows && !q.is_empty() && self.monitors.len() > 1 {
            rows.sort_by_key(|r| r.monitor)
        }
        rows
    }
    fn gather(&self, apps: &[Entry], q: &Query, text: &str, scope: Scope, typos: bool) -> Vec<Row> {
        let now = ambient::unix();
        let one = |name: &Name, words: &str| -> Option<Hit> {
            let exact = rank::score(q, name, words);
            if typos {
                exact.is_none().then(|| rank::typo(q, name)).flatten()
            } else {
                exact
            }
        };
        let mut out = vec![];
        if matches!(scope, Scope::All | Scope::Windows) {
            for e in apps.iter().filter(|e| !e.windows.is_empty()) {
                let own = one(&Name::new(&e.name), "").map(|h| h.0);
                let used = self.usage.boost(&self.own_id(e), text, now);
                for w in &e.windows {
                    let title = one(&Name::new(&w.title), "");
                    let both = || one(&Name::new(&format!("{} {}", e.name, w.title)), "");
                    let points = title.as_ref().map(|h| h.0).max(own);
                    let points = points.or_else(|| both().map(|h| h.0));
                    let Some(points) = points else { continue };
                    let mut row = Row::new(&w.title, &e.name, &e.path, Action::Focus(w.id));
                    row.marks = title.map(|h| h.1).unwrap_or_default();
                    row.minimized = w.minimized;
                    row.monitor = self
                        .monitors
                        .iter()
                        .position(|id| *id == w.monitor)
                        .map(|i| i + 1);
                    // Ir a la que está abierta va antes que abrir otra.
                    row.points = points + used + 35;
                    out.push(row)
                }
            }
            if q.is_empty() {
                out.sort_by_key(|r| {
                    let first = Some(r.action.clone()) != self.origin.map(Action::Focus);
                    (first, r.monitor, r.minimized)
                })
            }
        }
        if matches!(scope, Scope::All | Scope::Apps) {
            let mut seen = HashSet::new();
            let running = |key: &str| apps.iter().any(|e| e.key == key && !e.windows.is_empty());
            for e in apps
                .iter()
                .filter(|e| e.pinned && !crate::extras::is(&e.path))
            {
                let name = Name::new(&e.name);
                let Some((points, marks)) = one(&name, "") else {
                    continue;
                };
                if !seen.insert((fold(&e.name), e.key.clone())) {
                    continue;
                }
                let action = Action::Launch(e.path.clone());
                let mut row = Row::new(&e.name, tr!("Anclada"), &e.path, action);
                let open = if e.windows.is_empty() { 0 } else { 30 };
                row.points = points + open + self.usage.boost(&self.own_id(e), text, now);
                row.marks = marks;
                out.push(row)
            }
            for k in &self.known {
                let Some((points, marks)) = one(&k.name, "") else {
                    continue;
                };
                if !seen.insert((fold(&k.app.name), k.app.key.clone())) {
                    continue;
                }
                let detail = match k.app.folder.as_str() {
                    "" => tr!("Aplicación"),
                    folder => folder,
                };
                let path = &k.app.path;
                let mut row = Row::new(&k.app.name, detail, path, Action::Launch(path.clone()));
                let open = if running(&k.app.key) { 30 } else { 0 };
                row.points = points + open + self.usage.boost(path, text, now);
                row.marks = marks;
                out.push(row)
            }
        }
        if matches!(scope, Scope::All | Scope::Commands) {
            self.commands(&mut out, &one, text, now)
        }
        if scope == Scope::All && !typos && text.chars().count() > 2 {
            self.events(&mut out, text)
        }
        out
    }
    /// Eventos que coinciden y, si lo escrito dice cuándo, la forma de agendarlo.
    fn events(&self, out: &mut Vec<Row>, text: &str) {
        use crate::agenda::{self, say, Do};
        const GLYPH: &str = "\u{e787}";
        let how = agenda::sense();
        for i in agenda::with(|b| b.search(text, agenda::now(), 4)) {
            let day = i.days().0;
            let when = format!(
                "{} · {}",
                say::near(day, how.today),
                i.hours(day, self.twelve)
            );
            let go = Action::Agenda(Do::Show(i.key.clone()));
            let mut row = Row::new(i.title(), &when, GLYPH, go);
            row.points = 60;
            out.push(row)
        }
        let heard = agenda::words::hear(text, how);
        if heard.timed() && !heard.title.is_empty() {
            let title = say!("Agendar «{}»", "Add “{}” to the calendar", heard.title);
            let when = say::heard(&heard, &how, self.twelve);
            let mut row = Row::new(
                &title,
                &when,
                "\u{e710}",
                Action::Agenda(Do::Add(text.into())),
            );
            // Primero: nadie busca una ventana escribiendo un día y una hora.
            row.points = if heard.clock.is_some() { 1000 } else { 20 };
            out.push(row)
        }
    }
    fn commands(
        &self,
        out: &mut Vec<Row>,
        one: &dyn Fn(&Name, &str) -> Option<Hit>,
        text: &str,
        now: i64,
    ) {
        let mut add = |row: Row, words: &str, bonus: i32| {
            if let Some((points, marks)) = one(&Name::new(&row.title), &fold(words)) {
                out.push(Row {
                    points: points + bonus,
                    marks,
                    ..row
                })
            }
        };
        if let Some(song) = &self.song {
            use crate::media::Order;
            let (can, verb) = if song.playing {
                (song.can.pause, tr!("Pausar"))
            } else {
                (song.can.play, tr!("Reanudar"))
            };
            if can {
                let order = Action::Player(Order::Toggle(song.id.clone()));
                let title = format!("{verb} {}", song.title);
                add(Row::new(&title, tr!("Música"), "\u{e768}", order), "", 0)
            }
            if song.can.next {
                let order = Action::Player(Order::Next(song.id.clone()));
                add(
                    Row::new(tr!("Siguiente canción"), tr!("Música"), "\u{e893}", order),
                    "",
                    0,
                )
            }
        }
        let context = catalog::Context {
            isolated: crate::paths::isolated(),
            music: self.song.is_some(),
            spaces: self.spaces.len(),
            hooks: self.runs.len(),
            mind: self.mind.is_some(),
        };
        for item in catalog::all() {
            let (action, detail, off) = match (item.ready)(&context) {
                catalog::Ready::Hidden => continue,
                catalog::Ready::No(reason) => (Action::Disabled(reason), reason, -300),
                catalog::Ready::Yes => match item.group {
                    catalog::Group::Musica => (item.action, tr!("Música"), 0),
                    _ => (item.action, "VEIL", 0),
                },
            };
            let bonus = off + self.usage.boost(item.id, text, now);
            let words = format!("{} {}", item.words, item.id);
            let (title, icon) = match &action {
                Action::Space(crate::spaces::Do::Open(i)) => {
                    let title = self.spaces.get(*i);
                    let title = title.map(|n| say!("Abrir espacio {n}", "Open space {n}"));
                    (title, item.icon)
                }
                Action::Hook(crate::hooks::Do::RunAt(i)) => {
                    let run = self.runs.get(*i);
                    let title = run.map(|(n, _)| say!("Correr {n}", "Run {n}"));
                    let icon = run.map_or(item.icon, |r| r.1);
                    (title, icon)
                }
                _ => (None, item.icon),
            };
            let title = title.unwrap_or(item.title.into());
            add(Row::new(&title, detail, icon, action), &words, bonus)
        }
        for (title, page, words) in catalog::PAGES {
            let action = Action::Launch(format!("ms-settings:{page}"));
            add(
                Row::new(
                    tr!(title),
                    tr!("Configuración de Windows"),
                    "\u{e713}",
                    action,
                ),
                tr!(words),
                0,
            )
        }
    }
}
fn result(v: String) -> Row {
    let detail = tr!("Enter copia el resultado");
    Row::new(&v, detail, "\u{e8ef}", Action::Copy(v.clone()))
}
fn sum(text: &str) -> Vec<Row> {
    match calc::answer(text) {
        Ok(v) => vec![result(v)],
        Err(calc::Fault::Impossible) => vec![Row::new(
            tr!("No se puede calcular"),
            tr!("Revisá la división o el tamaño del número"),
            "\u{e8ef}",
            Action::Disabled(tr!("No se puede calcular")),
        )],
        // Todavía se está escribiendo.
        Err(calc::Fault::Unclear) => vec![],
    }
}
fn emojis(text: &str) -> Vec<Row> {
    let q = Query::new(text);
    let mut out: Vec<Row> = EMOJIS[usize::from(!crate::lang::spanish())]
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(sign, names)| {
            let (points, marks) = rank::score(&q, &Name::new(names), "")?;
            // Letras salteadas entre varios nombres no dicen nada.
            (points > 350 || q.is_empty()).then(|| {
                let mut row = Row::new(
                    names,
                    tr!("Enter lo copia"),
                    sign,
                    Action::Copy(sign.into()),
                );
                row.marks = marks;
                row.points = points;
                row
            })
        })
        .collect();
    out.sort_by_key(|r| -r.points);
    out
}
/// Ventanas de arriba hacia abajo: el orden en que se usaron.
pub fn stacking() -> Vec<isize> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let mut out = vec![];
    unsafe {
        let mut h = GetTopWindow(std::ptr::null_mut());
        while !h.is_null() && out.len() < 4000 {
            out.push(h as isize);
            h = GetWindow(h, GW_HWNDNEXT)
        }
    }
    out
}
/// La aplicación de una fila, con sus ventanas si está abierta.
pub fn entry(s: &Search, apps: &[Entry], action: &Action) -> Option<Entry> {
    match action {
        Action::Focus(id) => {
            let e = apps
                .iter()
                .find(|e| e.windows.iter().any(|w| w.id == *id))?;
            let own = e.windows.iter().find(|w| w.id == *id)?.clone();
            Some(Entry {
                windows: vec![own],
                ..e.clone()
            })
        }
        Action::Launch(path) => {
            if let Some(e) = apps.iter().find(|e| e.path == *path) {
                return Some(e.clone());
            }
            let app = &s.known.iter().find(|k| k.app.path == *path)?.app;
            let same = |e: &&Entry| e.key == app.key && fold(&e.name) == fold(&app.name);
            Some(apps.iter().find(same).cloned().unwrap_or_else(|| Entry {
                name: app.name.clone(),
                path: app.path.clone(),
                key: app.key.clone(),
                ..Default::default()
            }))
        }
        _ => None,
    }
}
/// Si abrir este archivo ejecuta algo, hay que confirmarlo.
pub fn asks(action: &Action) -> bool {
    matches!(action, Action::File(path) if files::runs(path))
}
/// Cómo se guarda una aplicación al fijarla. Nada si no hay una ruta que se conserve.
pub fn pin(s: &Search, e: &Entry) -> Option<String> {
    let store = e.key.contains('!') && !e.path.starts_with(crate::apps::STORE);
    if !store && crate::apps::pinnable(&e.path) {
        return Some(e.path.clone());
    }
    // Una empaquetada abierta trae la ruta de su versión: se guarda por identificador.
    let own = s.known.iter().find(|k| k.app.key == e.key);
    own.and_then(|k| k.app.pin())
}
#[cfg(test)]
fn known(names: &[&str]) -> Vec<App> {
    names
        .iter()
        .map(|n| App {
            name: n.to_string(),
            path: format!(r"C:\Inicio\{n}.lnk"),
            key: format!(r"c:\{}.exe", fold(n)),
            folder: String::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::Window;
    fn chrome() -> Entry {
        Entry {
            name: "Chrome".into(),
            path: "Chrome.lnk".into(),
            key: "chrome.exe".into(),
            pinned: true,
            windows: [1, 2]
                .map(|hwnd| Window {
                    id: WindowId {
                        hwnd,
                        pid: 11,
                        thread: 2,
                    },
                    title: format!("Documento {hwnd}"),
                    monitor: 1,
                    minimized: false,
                })
                .to_vec(),
        }
    }
    fn ready() -> Search {
        Search {
            page: 6,
            ..Default::default()
        }
    }
    fn write(s: &mut Search, text: &str, apps: &[Entry]) {
        s.query.clear();
        for c in text.chars() {
            s.edit(c, apps)
        }
    }
    #[test]
    fn search_then_return() {
        let apps = [chrome()];
        let mut s = ready();
        s.open(Home::Windows, None, &apps, Scope::All);
        s.step(1);
        let prior = s.current();
        for c in "chrome".chars() {
            s.edit(c, &apps)
        }
        assert_eq!(s.rows.len(), 3);
        assert_eq!(
            s.rows.iter().map(Row::verb).collect::<Vec<_>>(),
            ["Cambiar a", "Cambiar a", "Abrir"]
        );
        for _ in 0..6 {
            s.edit('\u{8}', &apps)
        }
        assert_eq!(s.current(), prior);
    }
    #[test]
    fn closing_or_reusing_handle_never_selects_another_row() {
        let mut apps = [chrome()];
        let mut s = ready();
        s.open(Home::Windows, None, &apps, Scope::All);
        let initial = s.current();
        apps[0].windows.reverse();
        s.rebuild(&apps, false);
        assert_eq!(s.current(), initial);
        apps[0].windows[1].id.pid = 42;
        s.rebuild(&apps, false);
        assert!(s.lost && s.current().is_none());
        s.rebuild(&apps, false);
        assert!(s.current().is_none());
        s.step(1);
        assert!(s.current().is_some());
        apps[0].windows.remove(0);
        s.rebuild(&apps, false);
        assert!(s.lost && s.current().is_none());
    }
    #[test]
    fn synonyms() {
        for word in ["blur", "vidrio", "desenfoque"] {
            let mut s = ready();
            s.open(Home::Windows, None, &[], Scope::Commands);
            write(&mut s, word, &[]);
            assert_eq!(s.current(), Some(Action::Toggle(Toggle::Blur)), "{word}")
        }
    }
    #[test]
    fn commands_and_no_match() {
        let mut s = ready();
        s.open(Home::Windows, None, &[], Scope::All);
        write(&mut s, "configuracion de veil", &[]);
        assert_eq!(s.current(), Some(Action::Edit));
        write(&mut s, "zzqx", &[]);
        // Sin resultados se ofrece la web y los archivos, pero Enter solo no hace nada.
        assert!(s.nothing && s.current().is_none() && !s.lost);
        assert_eq!(s.rows[0].action, Action::Web("zzqx".into()));
        assert_eq!(s.rows[1].action, Action::Query("/zzqx".into()));
        s.rebuild(&[], false);
        assert!(s.current().is_none());
        s.step(1);
        assert_eq!(s.current(), Some(Action::Web("zzqx".into())));
    }
    #[test]
    fn filter_and_page_selection() {
        let apps = [chrome()];
        let mut s = ready();
        let many: Vec<_> = (0..10).map(|i| format!("Chrome {i}")).collect();
        s.set_apps(&known(&many.iter().map(String::as_str).collect::<Vec<_>>()));
        s.open(Home::Windows, None, &apps, Scope::All);
        s.edit('c', &apps);
        s.filter(Scope::Apps, &apps);
        s.edit('\u{8}', &apps);
        assert!(!s.lost);
        assert_eq!(s.rows.len(), 11);
        s.step(8);
        let selected = s.current();
        assert!(s.offset > 0);
        s.rebuild(&apps, false);
        assert_eq!(s.current(), selected);
    }
    #[test]
    fn habits_change_the_order() {
        let mut s = ready();
        s.set_apps(&known(&["Cortana", "Visual Studio Code", "Contactos"]));
        s.open(Home::Windows, None, &[], Scope::Apps);
        write(&mut s, "co", &[]);
        assert_ne!(s.rows[0].title, "Visual Studio Code");
        let code = Action::Launch(r"C:\Inicio\Visual Studio Code.lnk".into());
        let id = s.identity(&code, &[]).unwrap();
        for _ in 0..6 {
            s.usage.record(&id, "co", ambient::unix())
        }
        write(&mut s, "co", &[]);
        assert_eq!(s.current(), Some(code));
        assert_eq!(s.latest().next().unwrap().name, "Visual Studio Code");
        // Lo que no es una aplicación ni una acción no deja rastro.
        for a in [
            Action::File(r"C:\nota.txt".into()),
            Action::Web("clima".into()),
            Action::Copy("96".into()),
            Action::Launch(r"C:\ajeno.exe".into()),
        ] {
            assert_eq!(s.identity(&a, &[]), None)
        }
    }
    #[test]
    fn a_pin_counts_as_its_app() {
        let mut s = ready();
        s.set_apps(&known(&["Editor"]));
        let pin = Entry {
            name: "Editor".into(),
            path: r"C:\Barra\Editor.lnk".into(),
            key: r"c:\editor.exe".into(),
            pinned: true,
            ..Default::default()
        };
        let apps = [pin];
        s.open(Home::Windows, None, &apps, Scope::Apps);
        assert_eq!(s.rows.len(), 1, "la misma aplicación no aparece dos veces");
        let id = s.identity(&Action::Launch(apps[0].path.clone()), &apps);
        assert_eq!(id.as_deref(), Some(r"C:\Inicio\Editor.lnk"));
    }
    #[test]
    fn prefixes() {
        for (text, expected) in [
            ("=12*8", (Mode::Calc, "12*8")),
            ("> oscuro", (Mode::Commands, "oscuro")),
            ("/informe", (Mode::Files(false), "informe")),
            ("//informe", (Mode::Files(true), "informe")),
            ("@factura", (Mode::Windows, "factura")),
            (":corazon", (Mode::Emoji, "corazon")),
            ("?clima", (Mode::Web, "clima")),
            ("! hola", (Mode::Mind, "hola")),
            ("ñandú", (Mode::All, "ñandú")),
            ("", (Mode::All, "")),
        ] {
            assert_eq!(route(text), expected);
        }
        let apps = [chrome()];
        let mut s = ready();
        s.open(Home::Windows, None, &apps, Scope::All);
        for (text, expected) in [
            ("=12*8", Action::Copy("96".into())),
            ("12*8", Action::Copy("96".into())),
            ("=1/0", Action::Disabled("No se puede calcular")),
            (">oscuro", Action::Toggle(Toggle::Dark)),
            (">bluetooth", Action::Launch("ms-settings:bluetooth".into())),
            ("@documento 2", Action::Focus(apps[0].windows[1].id)),
            (":corazon rojo", Action::Copy("❤️".into())),
            ("?clima", Action::Web("clima".into())),
        ] {
            write(&mut s, text, &apps);
            assert_eq!(s.current(), Some(expected), "{text}");
        }
        for empty in ["=", "=2+", "?", "/a", ":zzzz"] {
            write(&mut s, empty, &apps);
            assert!(s.rows.is_empty() && s.current().is_none(), "{empty}");
        }
        s.finder.files = false;
        write(&mut s, "/informe", &apps);
        assert_eq!(s.current(), Some(Action::Toggle(Toggle::Files)));
    }
    #[test]
    fn questions_are_sent_only_on_purpose() {
        use crate::{
            mind::Do,
            panel::{section, Page},
        };
        let mut s = ready();
        s.open(Home::Windows, None, &[], Scope::All);
        // Apagado: ni se ofrece, y con el signo dice dónde se enciende.
        write(&mut s, "zzqx", &[]);
        assert_eq!(s.rows.len(), 2);
        assert_eq!(s.signs().count(), PREFIXES.len() - 1);
        write(&mut s, "!hola", &[]);
        assert_eq!(s.current(), Some(Action::Settings(section::LINKS)));
        s.mind = Some("api.ejemplo.com".into());
        let ask = Action::Mind(Do::Ask("zzqx".into()));
        write(&mut s, "zzqx", &[]);
        assert_eq!(s.rows.last().unwrap().action, ask);
        assert!(s.current().is_none(), "Enter solo no la manda");
        write(&mut s, "oscuro", &[]);
        assert!(s.selected == Some(0) && s.rows.len() > 1);
        assert!(!matches!(s.current(), Some(Action::Mind(Do::Ask(_)))));
        write(&mut s, "!", &[]);
        assert!(s.rows.is_empty());
        write(&mut s, "!zzqx", &[]);
        assert_eq!(s.current(), Some(ask.clone()));
        assert!(s.rows[0].detail.contains("api.ejemplo.com"));
        // La respuesta va con su pregunta: si se escribe otra cosa, deja de verse.
        s.answer = Some(Reply {
            ask: "zzqx".into(),
            text: "Una".into(),
            ..Default::default()
        });
        s.answering = true;
        s.rebuild(&[], false);
        assert_eq!(s.current(), Some(Action::Page(Page::Mind)));
        assert!(!s.lost);
        assert_eq!(s.rows[1].action, Action::Mind(Do::Stop));
        s.answering = false;
        s.rebuild(&[], false);
        assert_eq!(s.current(), Some(Action::Page(Page::Mind)));
        assert_eq!(s.rows[1].action, Action::Copy("Una".into()));
        s.edit('y', &[]);
        assert!(s.reply().is_none());
        assert_eq!(s.current(), Some(Action::Mind(Do::Ask("zzqxy".into()))));
        write(&mut s, &format!("!{}", "a".repeat(2000)), &[]);
        assert_eq!(s.query.len(), MOST[1]);
    }
    #[test]
    fn automations_go_by_their_name() {
        let mut s = ready();
        s.open(Home::Windows, None, &[], Scope::Commands);
        write(&mut s, "luces del estudio", &[]);
        assert!(s.nothing || s.rows.is_empty());
        s.runs = vec![("Luces del estudio".into(), "\u{e793}")];
        write(&mut s, "luces del estudio", &[]);
        assert_eq!(s.rows[0].title, "Correr Luces del estudio");
        assert_eq!(s.current(), Some(Action::Hook(crate::hooks::Do::RunAt(0))));
    }
    #[test]
    fn web_text_cannot_leave_the_address() {
        let mut f = Finder::default();
        assert_eq!(
            f.address("a b&c=1#x ñ/../"),
            "https://www.google.com/search?q=a+b%26c%3D1%23x+%C3%B1%2F..%2F"
        );
        assert!(f.valid());
        f.web = "otro".into();
        assert!(!f.valid() && f.address("x").starts_with("https://www.google.com/"));
        f = Finder {
            skip_folders: vec!["relativa".into()],
            ..Default::default()
        };
        assert!(!f.valid());
    }
    #[test]
    fn switcher_goes_to_the_previous_window() {
        let apps = [chrome()];
        let mut s = ready();
        s.recent = vec![2, 9, 1];
        s.open(Home::Switch, None, &apps, Scope::Windows);
        assert_eq!(s.current(), Some(Action::Focus(apps[0].windows[0].id)));
        s.step(-1);
        assert_eq!(s.current(), Some(Action::Focus(apps[0].windows[1].id)));
    }
    #[test]
    fn emoji_table() {
        let order = EMOJIS.map(|all| {
            let mut signs = HashSet::new();
            for line in all.lines() {
                let (sign, names) = line.split_once(' ').unwrap_or_else(|| panic!("{line}"));
                assert!(signs.insert(sign), "{sign} repetido");
                assert!(!names.trim().is_empty() && sign.chars().count() < 8);
            }
            assert!(signs.len() > 300);
            all.lines().map(|l| l.split(' ').next()).collect::<Vec<_>>()
        });
        assert_eq!(order[0], order[1]);
        for (text, sign) in [("fuego", "🔥"), ("pulgar arriba", "👍"), ("cafe", "☕")] {
            assert_eq!(emojis(text)[0].icon, sign, "{text}");
        }
        crate::lang::set("en");
        for (text, sign) in [("fire", "🔥"), ("thumbs up", "👍"), ("coffee", "☕")] {
            assert_eq!(emojis(text)[0].icon, sign, "{text}");
        }
    }
    #[test]
    fn pins_survive_an_update() {
        let mut s = ready();
        s.set_apps(&[App {
            name: "Terminal".into(),
            path: r"shell:AppsFolder\Microsoft.Terminal_8we!App".into(),
            key: "microsoft.terminal_8we!app".into(),
            folder: "Store".into(),
        }]);
        let open = Entry {
            name: "WindowsTerminal".into(),
            path: r"C:\Program Files\WindowsApps\Terminal_1.2\WindowsTerminal.exe".into(),
            key: "microsoft.terminal_8we!app".into(),
            ..Default::default()
        };
        assert_eq!(pin(&s, &open).unwrap(), s.known[0].app.path);
        let plain = Entry {
            path: r"C:\Ed\ed.exe".into(),
            key: r"c:\ed\ed.exe".into(),
            ..Default::default()
        };
        assert_eq!(pin(&s, &plain).unwrap(), plain.path);
    }
}
