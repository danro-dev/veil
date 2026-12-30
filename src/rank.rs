//! Puntaje de coincidencias, uso y aprendizaje del buscador. No sabe nada de Windows.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Una letra sin mayúscula ni acento. Es una por una: las posiciones no se corren.
fn plain(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        _ => c,
    }
}
pub fn fold(text: &str) -> String {
    text.chars().map(plain).collect()
}
/// Lo escrito, listo para comparar con muchos nombres.
pub struct Query {
    all: Vec<char>,
    /// Sin espacios, para iniciales y letras sueltas.
    joined: Vec<char>,
    words: Vec<Vec<char>>,
    text: Vec<String>,
    bag: u32,
}
impl Query {
    pub fn new(text: &str) -> Self {
        let folded = fold(text.trim());
        let text: Vec<String> = folded.split_whitespace().map(str::to_owned).collect();
        let joined: Vec<char> = text.iter().flat_map(|w| w.chars()).collect();
        Self {
            all: text.join(" ").chars().collect(),
            bag: bag(&joined),
            joined,
            words: text.iter().map(|w| w.chars().collect()).collect(),
            text,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}
/// Un nombre ya analizado: se prepara una vez y se consulta en cada tecla.
#[derive(Clone, Debug, Default)]
pub struct Name {
    letters: Vec<char>,
    /// Comienzo de cada palabra.
    starts: Vec<usize>,
    /// Comienzos y mayúsculas internas: PowerShell tiene dos.
    initials: Vec<usize>,
}
impl Name {
    pub fn new(text: &str) -> Self {
        let raw: Vec<char> = text.chars().collect();
        let (mut starts, mut initials) = (vec![], vec![]);
        for (i, c) in raw.iter().enumerate() {
            let before = i.checked_sub(1).map(|n| raw[n]);
            let start = c.is_alphanumeric() && !before.is_some_and(char::is_alphanumeric);
            if start {
                starts.push(i)
            }
            if start || c.is_uppercase() && before.is_some_and(char::is_lowercase) {
                initials.push(i)
            }
        }
        Self {
            letters: raw.into_iter().map(plain).collect(),
            starts,
            initials,
        }
    }
    fn has(&self, at: usize, word: &[char]) -> bool {
        self.letters
            .get(at..at + word.len())
            .is_some_and(|part| part == word)
    }
    fn find(&self, word: &[char]) -> Option<usize> {
        (0..=self.letters.len().checked_sub(word.len())?).find(|&i| self.has(i, word))
    }
}
/// Qué letras aparecen, para descartar rápido lo que no se parece en nada.
fn bag(letters: &[char]) -> u32 {
    letters
        .iter()
        .filter(|c| c.is_ascii_alphanumeric())
        .fold(0, |bits, &c| {
            bits | 1
                << match c {
                    'a'..='z' => c as u32 - 'a' as u32,
                    _ => 26 + (c as u32 - '0' as u32) % 6,
                }
        })
}
/// Palabras que unen y no dicen qué se busca.
const JOINS: [&str; 9] = ["de", "del", "la", "el", "los", "las", "en", "y", "con"];
/// Puntos y letras que coincidieron.
pub type Hit = (i32, Vec<usize>);
pub fn score(q: &Query, n: &Name, words: &str) -> Option<Hit> {
    if q.is_empty() {
        return Some((0, vec![]));
    }
    if n.has(0, &q.all) {
        let exact = n.letters.len() == q.all.len();
        return Some((if exact { 1000 } else { 850 }, (0..q.all.len()).collect()));
    }
    if let Some(marks) = beginnings(q, n) {
        return Some((700, marks));
    }
    if let Some(marks) = initials(q, n) {
        return Some((650, marks));
    }
    let inside: Option<Vec<_>> = q
        .words
        .iter()
        .map(|w| n.find(w).map(|at| at..at + w.len()))
        .collect();
    if let Some(parts) = inside {
        return Some((450, parts.into_iter().flatten().collect()));
    }
    if !words.is_empty() {
        let name: String = n.letters.iter().collect();
        let joins = |w: &str| JOINS.contains(&w) && q.text.len() > 1;
        let has = |w: &String| words.contains(w) || name.contains(w) || joins(w);
        if q.text.iter().all(has) {
            return Some((400, vec![]));
        }
    }
    scattered(q, n)
}
/// Cada palabra escrita es el comienzo de otra del nombre, en cualquier orden.
fn beginnings(q: &Query, n: &Name) -> Option<Vec<usize>> {
    let mut used = vec![false; n.starts.len()];
    let mut marks = vec![];
    // La más larga elige primero: así «c code» no se queda sin la suya.
    let mut words: Vec<_> = q.words.iter().collect();
    words.sort_by_key(|w| std::cmp::Reverse(w.len()));
    for w in words {
        let i = (0..used.len()).find(|&i| !used[i] && n.has(n.starts[i], w))?;
        used[i] = true;
        marks.extend(n.starts[i]..n.starts[i] + w.len())
    }
    Some(marks)
}
fn initials(q: &Query, n: &Name) -> Option<Vec<usize>> {
    let c = &q.joined;
    if c.len() < 2 || n.initials.len() < c.len() || q.words.len() > 1 {
        return None;
    }
    n.initials
        .windows(c.len())
        .find(|at| at.iter().zip(c).all(|(&i, c)| n.letters[i] == *c))
        .map(<[usize]>::to_vec)
}
/// Letras en orden, desde el comienzo de una palabra. Cada salto resta.
fn scattered(q: &Query, n: &Name) -> Option<Hit> {
    let c = &q.joined;
    if c.len() < 3 || n.letters.len() > 60 {
        return None;
    }
    let mut best: Option<Hit> = None;
    for &from in &n.initials {
        if n.letters[from] != c[0] {
            continue;
        }
        let mut marks = vec![from];
        for c in &c[1..] {
            let next = marks[marks.len() - 1] + 1;
            match n.letters[next..].iter().position(|l| l == c) {
                Some(i) => marks.push(next + i),
                None => break,
            }
        }
        if marks.len() < c.len() {
            continue;
        }
        let holes = marks.windows(2).filter(|m| m[1] != m[0] + 1).count() as i32;
        let points = 350 - 8 * holes;
        if best.as_ref().is_none_or(|b| b.0 < points) {
            best = Some((points, marks))
        }
    }
    best
}
/// Cuántas letras de más, de menos, cambiadas o invertidas hay contra el comienzo de `name`.
fn errors(word: &[char], name: &[char], limit: usize) -> usize {
    let wide = name.len().min(word.len() + limit);
    let mut rows = [[0u8; 40]; 3];
    if word.len() > 32 || wide >= 40 {
        return limit + 1;
    }
    for (j, v) in rows[0].iter_mut().enumerate() {
        *v = j as u8
    }
    for i in 1..=word.len() {
        rows[i % 3][0] = i as u8;
        let mut least = i as u8;
        for j in 1..=wide {
            let same = word[i - 1] == name[j - 1];
            let mut v = rows[(i - 1) % 3][j - 1] + u8::from(!same);
            v = v.min(rows[(i - 1) % 3][j] + 1).min(rows[i % 3][j - 1] + 1);
            if i > 1 && j > 1 && word[i - 1] == name[j - 2] && word[i - 2] == name[j - 1] {
                v = v.min(rows[(i - 2) % 3][j - 2] + 1)
            }
            rows[i % 3][j] = v;
            least = least.min(v)
        }
        if least as usize > limit {
            return limit + 1;
        }
    }
    // Sobra nombre: todavía se puede estar escribiendo.
    let last = &rows[word.len() % 3][..=wide];
    last.iter().copied().min().unwrap_or(u8::MAX) as usize
}
/// Escrito con uno o dos errores. Solo hace falta si lo demás dio pocos resultados.
pub fn typo(q: &Query, n: &Name) -> Option<Hit> {
    let c = &q.all;
    if c.len() < 4 {
        return None;
    }
    let limit = if c.len() > 7 { 2 } else { 1 };
    if (q.bag & !bag(&n.letters)).count_ones() as usize > limit {
        return None;
    }
    n.starts
        .iter()
        .any(|&at| errors(c, &n.letters[at..], limit) <= limit)
        .then(|| (250, vec![]))
}

const DAY: f64 = 86400.;
/// Lo usado hoy vale el doble que lo de hace dos semanas.
const HALF: f64 = 14. * DAY;
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Use {
    points: f64,
    last: i64,
}
impl Use {
    fn at(self, now: i64) -> f64 {
        let age = (now - self.last).max(0) as f64;
        self.points * 0.5f64.powf(age / HALF)
    }
    fn add(&mut self, now: i64) {
        // A centésimas: el archivo queda corto y legible.
        self.points = ((self.at(now) + 1.) * 100.).round() / 100.;
        self.last = now
    }
}
type Uses = BTreeMap<String, Use>;
/// Qué se abre y con qué dos letras. Nunca lo escrito entero, títulos ni archivos.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    items: Uses,
    starts: BTreeMap<String, Uses>,
}
fn start(query: &str) -> Option<String> {
    let letters: String = fold(query.trim()).chars().take(2).collect();
    let plain = letters.chars().all(char::is_alphanumeric);
    (letters.chars().count() == 2 && plain).then_some(letters)
}
impl Usage {
    pub fn parse(text: &str) -> Self {
        toml::from_str(text).unwrap_or_default()
    }
    pub fn text(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }
    pub fn record(&mut self, id: &str, query: &str, now: i64) {
        self.items.entry(id.into()).or_default().add(now);
        if let Some(start) = start(query) {
            let list = self.starts.entry(start).or_default();
            list.entry(id.into()).or_default().add(now)
        }
        // Lo que ya no pesa se olvida.
        let old = |list: &mut Uses| list.retain(|_, u| u.at(now) > 0.05);
        old(&mut self.items);
        self.starts.values_mut().for_each(old);
        self.starts.retain(|_, list| !list.is_empty())
    }
    /// Puntos por uso, por haberse abierto recién y por elegirse siempre con esas letras.
    pub fn boost(&self, id: &str, query: &str, now: i64) -> i32 {
        let Some(u) = self.items.get(id) else {
            return 0;
        };
        let often = |u: &Use, k: f64, top: f64| (k * (1. + u.at(now)).ln()).min(top);
        let mut points = often(u, 40., 160.);
        if now - u.last < 3600 {
            points += 60.
        }
        let chosen = start(query).and_then(|s| self.starts.get(&s)?.get(id));
        points += chosen.map_or(0., |u| often(u, 60., 200.));
        points as i32
    }
    /// Lo último que se abrió, de lo más nuevo a lo más viejo.
    pub fn latest(&self) -> Vec<&str> {
        let mut list: Vec<_> = self.items.iter().collect();
        list.sort_by_key(|v| std::cmp::Reverse(v.1.last));
        list.into_iter().map(|v| v.0.as_str()).collect()
    }
}

#[cfg(test)]
const NAMES: [&str; 34] = [
    "Visual Studio Code",
    "Visual Studio 2022",
    "Codeblocks Launcher",
    "Spotify",
    "Calculadora",
    "Calendario",
    "Excel",
    "Excel 2016",
    "Word",
    "PowerPoint",
    "Windows PowerShell",
    "PowerShell 7",
    "Símbolo del sistema",
    "Google Chrome",
    "Mozilla Firefox",
    "Microsoft Edge",
    "Bloc de notas",
    "Paint",
    "Explorador de archivos",
    "Panel de control",
    "Configuración",
    "Administrador de tareas",
    "Discord",
    "Steam",
    "OBS Studio",
    "VLC media player",
    "7-Zip File Manager",
    "Notepad++",
    "Git Bash",
    "Docker Desktop",
    "Año nuevo",
    "Recortes",
    "Adobe Photoshop 2024",
    "Unity Hub",
];
#[cfg(test)]
fn first(query: &str, names: &[(String, Name)]) -> Option<String> {
    let q = Query::new(query);
    let mut found: Vec<_> = names
        .iter()
        .filter_map(|(text, n)| Some((score(&q, n, "")?.0, text)))
        .collect();
    if found.len() < 5 {
        let more = names.iter().filter(|(_, n)| score(&q, n, "").is_none());
        found.extend(more.filter_map(|(text, n)| Some((typo(&q, n)?.0, text))))
    }
    found.sort_by_key(|(p, text)| (-p, text.chars().count(), fold(text)));
    found.first().map(|v| v.1.clone())
}
#[test]
fn expected_first_results() {
    let names = NAMES.map(|n| (n.to_owned(), Name::new(n)));
    for (query, expected) in [
        ("cod", "Codeblocks Launcher"),
        ("code", "Codeblocks Launcher"),
        ("vsc", "Visual Studio Code"),
        ("vis cod", "Visual Studio Code"),
        ("code visual", "Visual Studio Code"),
        ("vscd", "Visual Studio Code"),
        ("calculadora", tr!("Calculadora")),
        ("calculadroa", tr!("Calculadora")),
        ("calc", tr!("Calculadora")),
        ("spotfy", "Spotify"),
        ("spot", "Spotify"),
        ("sptify", "Spotify"),
        ("spotifi", "Spotify"),
        ("excel 2016", "Excel 2016"),
        ("excel", "Excel"),
        ("exel", "Excel"),
        ("ps", "PowerShell 7"),
        ("powershell", "PowerShell 7"),
        ("studio", "OBS Studio"),
        ("chrome", "Google Chrome"),
        ("chrmoe", "Google Chrome"),
        ("firefox", "Mozilla Firefox"),
        ("SIMBOLO", "Símbolo del sistema"),
        ("ano", "Año nuevo"),
        ("config", tr!("Configuración")),
        ("bloc", "Bloc de notas"),
        ("administrador tareas", tr!("Administrador de tareas")),
        ("notepad++", "Notepad++"),
        ("discrod", "Discord"),
        ("vlc", "VLC media player"),
        ("photoshop", "Adobe Photoshop 2024"),
        ("gb", "Git Bash"),
    ] {
        assert_eq!(first(query, &names).as_deref(), Some(expected), "{query}");
    }
    for nothing in ["zzz", "xqwk", "spot code"] {
        assert_eq!(first(nothing, &names), None, "{nothing}");
    }
}
#[test]
fn marks_point_at_the_letters() {
    let marked = |query: &str, name: &str| {
        let letters: Vec<char> = name.chars().collect();
        let (_, mut marks) = score(&Query::new(query), &Name::new(name), "").unwrap();
        marks.sort_unstable();
        marks.into_iter().map(|i| letters[i]).collect::<String>()
    };
    assert_eq!(marked("vsc", "Visual Studio Code"), "VSC");
    assert_eq!(marked("cod vis", "Visual Studio Code"), "VisCod");
    assert_eq!(marked("nue", "Año nuevo"), "nue");
    assert_eq!(marked("simbolo", "Símbolo"), "Símbolo");
    let words = fold("vidrio blur cristal");
    let glass = Name::new(tr!("Desenfocar el fondo"));
    assert_eq!(score(&Query::new("vidrio"), &glass, &words).unwrap().0, 400);
    assert!(score(&Query::new("vidrio"), &glass, "").is_none());
}
#[test]
fn a_thousand_names_in_time() {
    let names: Vec<Name> = (0..1000)
        .map(|i| Name::new(&format!("{} {i}", NAMES[i % NAMES.len()])))
        .collect();
    let mut worst = std::time::Duration::ZERO;
    for query in ["c", "cod", "vis cod", "spotfy", "calculadroa", "zzzz"] {
        let q = Query::new(query);
        let time = (0..5)
            .map(|_| {
                let start = std::time::Instant::now();
                let found = names.iter().filter(|n| score(&q, n, "").is_some()).count();
                if found < 5 {
                    names.iter().filter(|n| typo(&q, n).is_some()).count();
                }
                start.elapsed()
            })
            .min()
            .unwrap();
        worst = worst.max(time)
    }
    // Sin optimizar tarda varias veces más que el programa que se usa.
    let limit = if cfg!(debug_assertions) { 25 } else { 5 };
    assert!(worst.as_millis() < limit, "{worst:?}");
}
#[test]
fn habits_raise_and_fade() {
    let now = 1_800_000_000;
    let mut u = Usage::default();
    assert_eq!(u.boost("a", "co", now), 0);
    for i in 0..5 {
        u.record("a", "code", now + i * 7200)
    }
    let now = now + 10 * 7200;
    // Con esas dos letras pasa a quien solo empieza igual; con otras, no.
    let (own, other) = (u.boost("a", "cod", now), u.boost("a", "vi", now));
    assert!(own > 150 && other < 100, "{own} {other}");
    assert!(u.boost("a", "vi", now + 14 * 86400) < other);
    // Abrir algo una vez por hora no lo pone por encima de una coincidencia mejor.
    for i in 0..500 {
        u.record("b", "", now + i)
    }
    assert_eq!(u.boost("b", "", now + 500), 220);
    assert_eq!(u.latest(), ["b", "a"]);
    // Del texto solo quedan dos letras.
    let text = u.text();
    assert!(
        text.contains("starts.co") && !text.contains("cod"),
        "{text}"
    );
    assert_eq!(Usage::parse(&text), u);
    assert_eq!(Usage::parse("roto ["), Usage::default());
    u.record("c", "", now + 400 * 86400);
    assert_eq!(u.latest(), ["c"]);
}
