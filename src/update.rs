//! Actualizarse solo. Una vez por día VEIL mira en GitHub si salió una versión, la baja y comprueba que
//! sea la publicada. La instala cuando nadie usa el equipo ni hay algo que se pierda al cerrar.
//! Reemplazar los archivos es cosa del instalador de la versión nueva, que se abre sin preguntar.
use crate::{
    ambient::unix,
    events,
    net::{Error, Halt, Request},
    paths, recovery, rest, seal,
    setup::{self, compare},
    system, voice, Page, Ui,
};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering as Order,
    fs,
    io::Read,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{channel, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::SetTimer;

/// El reloj propio: los demás se detienen con la pantalla apagada, que es el mejor momento.
pub const TICK: usize = 73;
const BEAT: u32 = 30_000;
const AT: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
const OWN: &str = env!("CARGO_PKG_VERSION");
/// Lo que puede pesar el instalador.
const MOST: usize = 64 << 20;
const DAY: i64 = 24 * 3600;
/// Al abrir no compite con el arranque de Windows.
const FIRST: Duration = Duration::from_secs(120);
/// Sin tocar nada este tiempo, nadie está usando el equipo.
const CALM: Duration = Duration::from_secs(5 * 60);
/// Si pasa esto y VEIL sigue abierto, el instalador no pudo.
const LATE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Look,
    Install,
}
/// Una versión bajada y comprobada.
#[derive(Clone, Debug, PartialEq)]
struct Pack {
    version: String,
    file: PathBuf,
    sum: String,
}
#[derive(Debug, PartialEq)]
enum Found {
    Same,
    /// La conexión se cobra por lo que se baja: se espera otra, salvo que la pida la persona.
    Costly,
    New(Pack),
}
/// Lo que se recuerda entre una vez y otra.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    /// Cuándo se supo que no había otra.
    checked: i64,
    /// La que no anduvo en este equipo: no se vuelve a instalar sola.
    bad: String,
    why: String,
}
fn file() -> PathBuf {
    paths::root().join("actualizacion.toml")
}
/// Lo que se muestra en Avanzado y en Acerca de VEIL.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub text: String,
    pub button: Option<(&'static str, Do)>,
}
#[derive(Default)]
pub struct Update {
    /// La carpeta que se puede actualizar. Una copia compilada a mano no tiene.
    home: Option<PathBuf>,
    /// De dónde se baja. Solo lo cambian las pruebas.
    at: String,
    born: Option<Instant>,
    memory: Memory,
    pack: Option<Pack>,
    error: Option<String>,
    /// Desde cuándo está lista.
    since: Option<Instant>,
    /// Ya se sacaron los instaladores viejos.
    swept: bool,
    wait: Option<Receiver<Result<Found, String>>>,
    /// La pidió la persona: se dice cómo salió.
    asked: bool,
    got: Arc<AtomicU64>,
    halt: Halt,
    fails: u32,
    next: Option<Instant>,
    /// Ya se abrió el instalador, que va a cerrar VEIL.
    left: Option<Instant>,
    /// En las pruebas, lo que se hubiera abierto.
    #[cfg(debug_assertions)]
    pub ran: Option<Vec<String>>,
}
/// La carpeta de esta copia, si la puso el instalador o es una portátil. Una compilada a mano, no.
fn home() -> Option<PathBuf> {
    if paths::isolated() {
        return None;
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_owned();
    let installed = setup::Places::real().is_some_and(|p| setup::same(&p.app, &dir));
    (installed || dir.join("portable.txt").is_file()).then_some(dir)
}
/// La versión y la suma del instalador en la lista publicada. Nada si no es lo que se espera.
fn listed(text: &str) -> Option<(String, String)> {
    text.lines().find_map(|line| {
        let (sum, name) = line.trim_end().split_once("  ")?;
        let version = name.strip_prefix("VEIL-")?.strip_suffix(".exe")?;
        let number = |n: &str| (1..6).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
        let parts: Vec<_> = version.split('.').collect();
        let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        let fine = parts.len() == 3 && parts.into_iter().all(number);
        (fine && sum.len() == 64 && sum.bytes().all(hex)).then(|| (version.into(), sum.into()))
    })
}
fn sum(data: &[u8]) -> String {
    let own = seal::sha256(data).unwrap_or_default();
    own.iter().map(|b| format!("{b:02x}")).collect()
}
fn answer(status: u16) -> String {
    say!(
        "GitHub contestó {status}. VEIL vuelve a probar más tarde",
        "GitHub answered {status}. VEIL will try again later"
    )
}
/// Pregunta por la última y, si es más nueva que `own`, la deja bajada y comprobada en `folder`.
fn look(
    at: &str,
    own: &str,
    folder: &Path,
    spend: bool,
    (got, halt): (&AtomicU64, &Halt),
) -> Result<Found, String> {
    let ask = Request::get(&format!("{at}/latest/download/SHA256.txt"));
    let reply = ask.limit(8 << 10).halt(halt).send().map_err(|e| e.text())?;
    if !reply.ok() {
        return Err(answer(reply.status));
    }
    let odd = tr!("Lo que contestó GitHub no es una versión de VEIL");
    let (version, wanted) = listed(&reply.text()).ok_or(odd)?;
    if compare(&version, own) != Order::Greater {
        return Ok(Found::Same);
    }
    let pack = Pack {
        file: folder.join(format!("VEIL-{version}.exe")),
        sum: wanted,
        version,
    };
    // Quedó bajada la otra vez.
    if fs::read(&pack.file).is_ok_and(|d| sum(&d) == pack.sum) {
        return Ok(Found::New(pack));
    }
    if !spend && system::metered() {
        return Ok(Found::Costly);
    }
    let mut data = vec![];
    let v = &pack.version;
    let ask = Request::get(&format!("{at}/download/v{v}/VEIL-{v}.exe"));
    let reply = ask.limit(MOST).wait(30).halt(halt).stream(|status, part| {
        if status == 200 {
            data.extend_from_slice(part);
            got.store(data.len() as u64, Ordering::Relaxed)
        }
        status == 200
    });
    let reply = reply.map_err(|e| match e {
        Error::Big => odd.into(),
        e => e.text(),
    })?;
    if reply.status != 200 {
        return Err(answer(reply.status));
    }
    if sum(&data) != pack.sum {
        return Err(tr!("Lo que llegó no es la versión publicada y no se guardó").into());
    }
    let part = pack.file.with_extension("parte");
    let saved = fs::create_dir_all(folder)
        .and_then(|_| fs::write(&part, &data))
        .and_then(|_| fs::rename(&part, &pack.file));
    saved.map_err(|_| {
        let _ = fs::remove_file(&part);
        tr!("No se pudo guardar la versión nueva. Revisá que haya lugar en el disco")
    })?;
    Ok(Found::New(pack))
}
/// Los instaladores que ya no sirven: el de esta versión, los de antes y los cortados.
fn sweep(folder: &Path, own: &str) {
    for f in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix("VEIL-") else {
            continue;
        };
        let old = match rest.strip_suffix(".exe") {
            Some(version) => compare(version, own) != Order::Greater,
            None => rest.ends_with(".parte"),
        };
        if old {
            let _ = fs::remove_file(f.path());
        }
    }
}
/// Abre el instalador de esa versión. Lo tiene agarrado mientras lo comprueba y lo abre: nadie puede
/// cambiarlo en el medio.
fn launch(pack: &Pack, home: &Path, run: impl FnOnce(&mut Command) -> bool) -> Result<(), String> {
    const READ: u32 = 1;
    let fault = || tr!("El archivo bajado cambió o ya no está. Buscalo de nuevo").to_owned();
    let mut held = fs::OpenOptions::new()
        .read(true)
        .share_mode(READ)
        .open(&pack.file)
        .map_err(|_| fault())?;
    let mut data = vec![];
    held.read_to_end(&mut data).map_err(|_| fault())?;
    if sum(&data) != pack.sum {
        return Err(fault());
    }
    let mut call = Command::new(&pack.file);
    call.arg("--actualizar").arg(home);
    let ran = run(&mut call);
    let no = tr!("Windows no dejó abrir la actualización");
    ran.then_some(()).ok_or_else(|| no.into())
}
impl Update {
    fn save(&self) {
        if let Ok(text) = toml::to_string(&self.memory) {
            let _ = fs::write(file(), text);
        }
    }
    /// Toca preguntar: pasó un día desde la última vez, o la anterior quedó a medias.
    fn due(&self, now: i64) -> bool {
        let early = self.born.is_none_or(|t| t.elapsed() < FIRST);
        let waits = self.next.is_some_and(|t| Instant::now() < t);
        let fresh = (0..DAY).contains(&(now - self.memory.checked));
        !early && !waits && !fresh && self.wait.is_none() && self.left.is_none()
    }
    /// Lista para instalarse sin que nadie la pida.
    fn waiting(&self) -> bool {
        let good = |p: &Pack| p.version != self.memory.bad;
        self.left.is_none() && self.pack.as_ref().is_some_and(good)
    }
    fn view(&self, on: bool) -> View {
        let say = |text: String, button| View { text, button };
        if self.home.is_none() {
            let why = if paths::isolated() {
                tr!("No disponible en la prueba")
            } else {
                tr!("Esta copia no se actualiza: no la puso el instalador")
            };
            return say(why.into(), None);
        }
        if self.left.is_some() {
            return say(tr!("Instalando… VEIL se cierra y vuelve solo").into(), None);
        }
        if self.wait.is_some() {
            let text = match self.got.load(Ordering::Relaxed) >> 20 {
                0 => tr!("Buscando…").into(),
                mb => say!(
                    "Bajando la versión nueva… {mb} MB",
                    "Downloading the new version… {mb} MB"
                ),
            };
            return say(text, None);
        }
        if let Some(why) = &self.error {
            return say(why.clone(), Some((tr!("Probar de nuevo"), Do::Look)));
        }
        let install = Some((tr!("Instalar ahora"), Do::Install));
        match &self.pack {
            Some(p) if p.version == self.memory.bad => say(
                say!(
                    "La {} no anduvo en este equipo y volvió la {OWN}. {}",
                    "{} didn’t work on this computer, so {OWN} came back. {}",
                    p.version,
                    self.memory.why
                ),
                install,
            ),
            Some(p) if on => say(
                say!(
                    "La {} está lista: se instala cuando no uses el equipo",
                    "{} is ready: it installs when you’re not using the computer",
                    p.version
                ),
                install,
            ),
            Some(p) => say(say!("La {} está lista", "{} is ready", p.version), install),
            None => {
                let text = if self.memory.checked > 0 {
                    say!("Tenés la última: {OWN}", "You have the latest: {OWN}")
                } else {
                    say!("Tenés la {OWN}", "You have {OWN}")
                };
                say(text, Some((tr!("Buscar ahora"), Do::Look)))
            }
        }
    }
}
impl Ui {
    /// Al abrir VEIL. El instalador cuenta cómo le fue con un argumento.
    pub fn update_start(&mut self) {
        let text = fs::read_to_string(file()).unwrap_or_default();
        let u = &mut self.update;
        u.memory = toml::from_str(&text).unwrap_or_default();
        u.home = home();
        u.at = AT.into();
        u.born = Some(Instant::now());
        let mut args = std::env::args().skip_while(|a| a != setup::BACK).skip(1);
        if let (Some(version), why) = (args.next(), args.next()) {
            (u.memory.bad, u.memory.why) = (version, why.unwrap_or_default());
            recovery::log(&format!("VEIL {OWN} volvió de la {}", u.memory.bad));
            u.save()
        }
        // Se instaló a mano la que no andaba, u otra posterior.
        if !u.memory.bad.is_empty() && compare(OWN, &u.memory.bad) != Order::Less {
            (u.memory.bad, u.memory.why) = Default::default();
            u.save()
        }
        unsafe {
            SetTimer(self.dock, TICK, BEAT, None);
        }
        self.update_view()
    }
    fn update_view(&mut self) {
        self.panel.update = self.update.view(self.c.updates)
    }
    /// Cada medio minuto, también con la pantalla apagada o la sesión bloqueada.
    pub fn update_tick(&mut self) {
        if self.update_ready() {
            self.update_show()
        }
        if self.update.left.is_some_and(|t| t.elapsed() > LATE) {
            self.update.left = None;
            self.update.error = Some(tr!("La actualización no pudo cerrar VEIL").into());
            // Mañana, otra vez.
            self.update.memory.checked = unix();
            self.update.pack = None;
            self.update_show()
        }
        let u = &mut self.update;
        let settled = u.born.is_some_and(|t| t.elapsed() >= FIRST);
        if !self.c.updates || u.home.is_none() {
            // Apagada no busca, que es cuando se limpia: queda sacar el instalador que ya se usó.
            if settled && !u.swept && u.home.is_some() {
                u.swept = true;
                std::thread::spawn(|| sweep(&paths::root().join("cache"), OWN));
            }
            return;
        }
        if settled && self.update.waiting() && self.nobody() && !self.holding() {
            return self.update_do(Do::Install);
        }
        if self.update.due(unix()) {
            self.update_look(false)
        }
    }
    /// Nadie está mirando ni por volver: la pantalla está apagada o hace rato que no se toca nada.
    fn nobody(&self) -> bool {
        if self.sleep_mask != 0 {
            return true;
        }
        !self.quiet.on() && rest::idle().1 >= CALM && !self.watching()
    }
    /// Algo que se perdería al cerrar VEIL: por eso se espera a que termine.
    fn holding(&self) -> bool {
        let voice = &self.voice.show;
        let (talks, gets) = (
            voice.phase != voice::Phase::Off,
            voice.getting.is_some() || self.voice.choice.busy(),
        );
        // Al volver del reposo hay que bloquear: sin VEIL no pasaría.
        let guards = self.rest.open() && self.c.rest.lock != "never" && self.sleep_mask & 1 == 0;
        // Cambiar los archivos tarda un instante, pero que no sea el último de la batería.
        let low = system::battery().is_some_and(|(level, plugged)| level <= 20 && !plugged);
        let work = self.short.count.is_some()
            || self.short.awake.is_some()
            || self.mind.busy
            || self.editor.is_some()
            || self.desk.edit.is_some()
            || self.wiped.is_some();
        // Lo que alguien dejó abierto y quizás retome. Después de un día esperando, ya no.
        let left = !self.mind.chat.is_empty()
            || !self.view.search.clips.list.is_empty()
            || self.window_up()
            || self.floating()
            || self.menu.opened();
        let patient = self
            .update
            .since
            .is_none_or(|t| t.elapsed().as_secs() < DAY as u64);
        work || talks || gets || guards || low || left && patient
    }
    fn update_look(&mut self, asked: bool) {
        let u = &mut self.update;
        if u.home.is_none() || u.wait.is_some() || u.left.is_some() {
            return;
        }
        (u.asked, u.error, u.swept) = (asked, None, true);
        u.got.store(0, Ordering::Relaxed);
        let (send, wait) = channel();
        u.wait = Some(wait);
        let (got, halt, at) = (u.got.clone(), u.halt.clone(), u.at.clone());
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let folder = paths::root().join("cache");
            sweep(&folder, OWN);
            let _ = send.send(look(&at, OWN, &folder, asked, (&got, &halt)));
            events::ready(dock)
        });
        self.update_show()
    }
    /// Recoge lo que se encontró. Devuelve si cambió algo.
    pub fn update_ready(&mut self) -> bool {
        let u = &mut self.update;
        let Some(wait) = &u.wait else { return false };
        let found = match wait.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(Error::Stopped.text()),
            Ok(f) => f,
        };
        u.wait = None;
        let hour = Duration::from_secs(3600);
        match found {
            Ok(Found::Same) => {
                (u.pack, u.fails, u.next) = (None, 0, None);
                u.memory.checked = unix();
                u.save()
            }
            Ok(Found::New(p)) => {
                if u.pack.as_ref() != Some(&p) {
                    u.since = Some(Instant::now())
                }
                // Se vuelve a preguntar mañana, por si sale otra antes de instalar esta.
                (u.pack, u.fails, u.next) = (Some(p), 0, Some(Instant::now() + 24 * hour))
            }
            Ok(Found::Costly) => u.next = Some(Instant::now() + hour),
            Err(why) => {
                // Sin conexión al encender es lo normal: se insiste cada vez menos y sin decir nada.
                u.fails += 1;
                u.next = Some(Instant::now() + hour / 4 * (1 << u.fails.min(5)));
                u.error = u.asked.then_some(why)
            }
        }
        self.update_view();
        true
    }
    pub fn update_do(&mut self, what: Do) {
        if what == Do::Look {
            return self.update_look(true);
        }
        let u = &mut self.update;
        let (Some(pack), Some(home)) = (&u.pack, &u.home) else {
            return;
        };
        if u.left.is_some() {
            return;
        }
        #[cfg(debug_assertions)]
        let ran = &mut u.ran;
        let result = launch(pack, home, |call| {
            #[cfg(debug_assertions)]
            if paths::isolated() {
                let text = |s: &std::ffi::OsStr| s.to_string_lossy().into_owned();
                let args = call.get_args().map(text);
                *ran = Some([text(call.get_program())].into_iter().chain(args).collect());
                return true;
            }
            call.spawn().is_ok()
        });
        match result {
            Ok(()) => u.left = Some(Instant::now()),
            Err(why) => (u.error, u.pack) = (Some(why), None),
        }
        self.update_show()
    }
    /// Lo que se ve en Avanzado o en Acerca de VEIL, si está a la vista.
    pub fn update_show(&mut self) {
        self.update_view();
        self.each(|ui| {
            if ui.panel.page == Page::Settings {
                ui.paint_panel()
            }
        })
    }
    /// Cada dos segundos, mientras baja: cuánto va.
    pub fn update_pulse(&mut self) {
        if self.update.wait.is_some() {
            self.update_show()
        }
    }
    /// Se encendió o se apagó. Apagado, lo que se estaba bajando solo se corta.
    pub fn update_changed(&mut self) {
        let u = &mut self.update;
        if !self.c.updates && !u.asked && u.wait.take().is_some() {
            std::mem::take(&mut u.halt).raise()
        }
        self.update_view()
    }
    /// Una copia instalada de mentira, que pregunta a un servidor de este equipo.
    #[cfg(debug_assertions)]
    pub fn update_sample(&mut self, at: &str, home: &Path) {
        self.update = Update {
            at: at.into(),
            home: Some(home.to_owned()),
            born: Instant::now().checked_sub(FIRST),
            ..Default::default()
        };
        self.update_view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::mock;

    fn list(version: &str, data: &str) -> String {
        let sum = sum(data.as_bytes());
        let zip = "0".repeat(64);
        let text = format!("{zip}  VEIL-{version}-portable.zip\n{sum}  VEIL-{version}.exe\n");
        mock::reply(200, "text/plain", &text)
    }
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("veil-version-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn ask(replies: Vec<String>, own: &str, dir: &Path) -> (Result<Found, String>, Vec<String>) {
        let (url, asked) = mock::serve(replies);
        let got = AtomicU64::new(0);
        let out = look(&url, own, dir, true, (&got, &Halt::default()));
        let first = |t: String| t.lines().next().unwrap_or_default().to_owned();
        (out, asked.try_iter().map(first).collect())
    }
    #[test]
    fn only_the_published_list_is_understood() {
        let sum = "ab".repeat(32);
        let ok = Some(("1.3.2".to_owned(), sum.clone()));
        assert_eq!(listed(&format!("{sum}  VEIL-1.3.2.exe\n")), ok);
        assert_eq!(listed(&format!("{sum}  VEIL-1.3.2.exe\r\n")), ok);
        for bad in [
            String::new(),
            "<html>Not found</html>".into(),
            format!("{sum}  VEIL-1.3.2-portable.zip"),
            format!("{sum}  VEIL-1.3.exe"),
            format!("{sum}  VEIL-1.3.2/../x.exe"),
            format!(r"{sum}  VEIL-1.3.2\x.exe"),
            format!("{sum}  VEIL-1.3.2beta.exe"),
            format!("{}  VEIL-1.3.2.exe", &sum[1..]),
            format!("{}  VEIL-1.3.2.exe", "Z".repeat(64)),
        ] {
            assert_eq!(listed(&bad), None, "{bad}")
        }
    }
    #[test]
    fn only_a_newer_one_is_downloaded() {
        let dir = folder("nueva");
        let exe = || mock::reply(200, "application/octet-stream", "nuevo");
        // La misma y una anterior: no se baja nada.
        for own in ["1.3.2", "1.4.0", "1.10.0"] {
            let (found, asked) = ask(vec![list("1.3.2", "nuevo")], own, &dir);
            assert_eq!((found, asked.len()), (Ok(Found::Same), 1), "{own}")
        }
        let (found, asked) = ask(vec![list("1.3.2", "nuevo"), exe()], "1.3.1", &dir);
        let Ok(Found::New(pack)) = found else {
            panic!("{found:?}")
        };
        assert_eq!(
            asked,
            [
                "GET /latest/download/SHA256.txt HTTP/1.1",
                "GET /download/v1.3.2/VEIL-1.3.2.exe HTTP/1.1"
            ]
        );
        assert_eq!(fs::read_to_string(&pack.file).unwrap(), "nuevo");
        // Ya bajada: alcanza con preguntar.
        let (again, asked) = ask(vec![list("1.3.2", "nuevo")], "1.3.1", &dir);
        assert_eq!((again, asked.len()), (Ok(Found::New(pack)), 1));
        let _ = fs::remove_dir_all(dir);
    }
    /// Lo publicado de verdad se entiende: con una versión propia altísima alcanza con la lista.
    #[test]
    #[ignore = "sale a internet: VEIL_RED=1"]
    fn the_real_list_is_understood() {
        let halts = (&AtomicU64::new(0), &Halt::default());
        let found = look(AT, "9999.0.0", Path::new("no"), false, halts);
        assert_eq!(found, Ok(Found::Same));
    }
    #[test]
    fn what_is_not_the_published_one_is_not_kept() {
        let dir = folder("otra");
        let exe = |status, body| mock::reply(status, "application/octet-stream", body);
        for replies in [
            vec![list("1.3.2", "nuevo"), exe(200, "cambiado")],
            vec![list("1.3.2", "nuevo"), exe(200, "nuev")],
            vec![list("1.3.2", "nuevo"), exe(404, "nuevo")],
            vec![exe(404, "")],
            vec![exe(200, "<html>")],
        ] {
            assert!(ask(replies, "1.3.1", &dir).0.is_err());
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 0)
        }
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn it_is_checked_again_before_opening_it() {
        let dir = folder("abrir");
        let pack = Pack {
            version: "1.3.2".into(),
            file: dir.join("VEIL-1.3.2.exe"),
            sum: sum(b"nuevo"),
        };
        let never = |_: &mut Command| -> bool { panic!("se abrió") };
        assert!(launch(&pack, &dir, never).is_err());
        fs::write(&pack.file, "otro").unwrap();
        assert!(launch(&pack, &dir, never).is_err());
        fs::write(&pack.file, "nuevo").unwrap();
        let mut seen = false;
        let ran = launch(&pack, &dir, |call| {
            // Mientras se abre no se lo puede cambiar ni borrar.
            assert!(fs::write(&pack.file, "otro").is_err() && fs::remove_file(&pack.file).is_err());
            let args: Vec<_> = call.get_args().collect();
            seen = args == [std::ffi::OsStr::new("--actualizar"), dir.as_os_str()];
            seen
        });
        assert!(ran.is_ok() && seen);
        assert!(launch(&pack, &dir, |_| false).is_err());
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn old_installers_go_away() {
        let dir = folder("viejos");
        for name in [
            "VEIL-1.3.0.exe",
            "VEIL-1.3.1.exe",
            "VEIL-1.3.2.exe",
            "VEIL-1.3.2.parte",
            "apps.toml",
        ] {
            fs::write(dir.join(name), "x").unwrap()
        }
        sweep(&dir, "1.3.1");
        let mut left: Vec<_> = fs::read_dir(&dir).unwrap().flatten().collect();
        left.sort_by_key(|f| f.file_name());
        let left: Vec<_> = left.iter().map(|f| f.file_name()).collect();
        assert_eq!(left, ["VEIL-1.3.2.exe", "apps.toml"]);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn asks_once_a_day_and_not_while_starting() {
        let now = 1_800_000_000;
        let mut u = Update {
            born: Instant::now().checked_sub(FIRST),
            ..Default::default()
        };
        assert!(u.due(now));
        u.memory.checked = now - DAY + 60;
        assert!(!u.due(now) && u.due(now + 120));
        // El reloj del equipo estuvo adelantado.
        u.memory.checked = now + 9 * DAY;
        assert!(u.due(now));
        u.next = Some(Instant::now() + Duration::from_secs(60));
        assert!(!u.due(now));
        (u.next, u.born) = (None, Some(Instant::now()));
        assert!(!u.due(now));
        // La que no anduvo no se instala sola, pero se puede pedir.
        u.pack = Some(Pack {
            version: "1.3.2".into(),
            file: PathBuf::new(),
            sum: String::new(),
        });
        assert!(u.waiting());
        u.memory.bad = "1.3.2".into();
        u.home = Some(PathBuf::from("x"));
        assert!(!u.waiting());
        assert_eq!(u.view(true).button.map(|b| b.1), Some(Do::Install));
    }
}
