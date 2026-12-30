//! El fondo de Windows: leerlo, cambiarlo y volver al que había. En su propio hilo.
use crate::{events, library, paths, shell::wide};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver, Sender},
};
use windows::{
    core::{Result, HSTRING, PWSTR},
    Win32::{
        System::Com::*,
        UI::Shell::{Common::ITEMIDLIST, *},
    },
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

/// En el orden de `DESKTOP_WALLPAPER_POSITION`.
pub const FITS: [&str; 6] = [
    "Centrar", "Mosaico", "Estirar", "Ajustar", "Rellenar", "Extender",
];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Screen {
    /// Identificador de Windows para este monitor.
    pub id: String,
    /// Vacío es un color liso.
    pub file: String,
    /// Copia de la imagen, por si el original desaparece.
    #[serde(default)]
    pub copy: String,
    #[serde(skip)]
    pub area: [i32; 4],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Slides {
    /// Carpetas o imágenes de la presentación.
    pub items: Vec<String>,
    pub tick: u32,
    pub shuffle: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub fit: i32,
    pub slides: Option<Slides>,
    pub screens: Vec<Screen>,
    /// Lo último que puso VEIL: si el fondo ya no es ese, lo cambió la persona.
    #[serde(default)]
    pub ours: Vec<String>,
}
impl State {
    fn files(&self) -> Vec<String> {
        match &self.slides {
            Some(s) => s.items.clone(),
            None => self.screens.iter().map(|s| s.file.clone()).collect(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Read,
    Set {
        /// Un monitor o todos.
        screen: Option<String>,
        file: String,
        blur: i32,
        dim: i32,
        /// Sin valor queda el ajuste que haya.
        fit: Option<i32>,
    },
    /// Deja quieta la imagen que muestra la presentación.
    Freeze,
    Slides {
        folder: String,
        minutes: i32,
        shuffle: bool,
    },
    Restore,
    /// Otra imagen por un rato. Sin imagen, vuelve lo que había.
    Lend(Option<String>),
}
#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub state: State,
    /// Programa que ya dibuja sobre el escritorio.
    pub other: Option<String>,
    /// Hay un fondo anterior guardado.
    pub kept: bool,
    /// Qué pasó con el pedido. Leer no dice nada.
    pub done: Option<std::result::Result<String, String>>,
}
pub struct Desk {
    send: Sender<Order>,
    answers: Receiver<Answer>,
}
fn text(p: PWSTR) -> String {
    unsafe {
        let text = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        text
    }
}
fn items(list: &IShellItemArray) -> Vec<String> {
    unsafe {
        (0..list.GetCount().unwrap_or(0).min(400))
            .filter_map(|i| {
                let item = list.GetItemAt(i).ok()?;
                item.GetDisplayName(SIGDN_FILESYSPATH).ok().map(text)
            })
            .collect()
    }
}
fn read(d: &IDesktopWallpaper) -> Result<State> {
    unsafe {
        let mut state = State {
            fit: d.GetPosition()?.0,
            ..Default::default()
        };
        for i in 0..d.GetMonitorDevicePathCount()? {
            let id = text(d.GetMonitorDevicePathAt(i)?);
            // Los desconectados siguen en la lista, sin lugar en el escritorio.
            let Ok(r) = d.GetMonitorRECT(&HSTRING::from(&id)) else {
                continue;
            };
            if r.right <= r.left {
                continue;
            }
            let file = d.GetWallpaper(&HSTRING::from(&id)).map(text);
            state.screens.push(Screen {
                id,
                file: file.unwrap_or_default(),
                area: [r.left, r.top, r.right, r.bottom],
                ..Default::default()
            })
        }
        let on = d
            .GetStatus()
            .is_ok_and(|s| s.0 & (DSS_ENABLED.0 | DSS_SLIDESHOW.0) == 3);
        if on {
            let (mut options, mut tick) = (DESKTOP_SLIDESHOW_OPTIONS::default(), 0);
            d.GetSlideshowOptions(&mut options, &mut tick)?;
            state.slides = Some(Slides {
                items: d.GetSlideshow().map(|l| items(&l)).unwrap_or_default(),
                tick,
                shuffle: options.0 & DSO_SHUFFLEIMAGES.0 != 0,
            })
        }
        Ok(state)
    }
}
/// Lista de elementos del explorador a partir de rutas.
fn shell_items(paths: &[String]) -> Result<IShellItemArray> {
    unsafe {
        let ids: Vec<*mut ITEMIDLIST> = paths
            .iter()
            .filter_map(|p| {
                let mut id = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(p), None, &mut id, 0, None)
                    .ok()
                    .map(|()| id)
            })
            .collect();
        let list: Vec<*const ITEMIDLIST> = ids.iter().map(|p| *p as *const _).collect();
        let out = SHCreateShellItemArrayFromIDLists(&list);
        for id in ids {
            CoTaskMemFree(Some(id.cast()))
        }
        out
    }
}
fn start(d: &IDesktopWallpaper, s: &Slides) -> Result<()> {
    unsafe {
        let list = shell_items(&s.items)?;
        d.SetSlideshow(&list)?;
        let options = if s.shuffle {
            DSO_SHUFFLEIMAGES
        } else {
            DESKTOP_SLIDESHOW_OPTIONS(0)
        };
        d.SetSlideshowOptions(options, s.tick)
    }
}
fn put(d: &IDesktopWallpaper, screen: &str, file: &str) -> Result<()> {
    unsafe { d.SetWallpaper(&HSTRING::from(screen), &HSTRING::from(file)) }
}
fn record() -> PathBuf {
    paths::root().join("copias/fondo-original.toml")
}
fn load(path: &Path) -> Option<State> {
    toml::from_str(&fs::read_to_string(path).ok()?).ok()
}
fn store(path: &Path, s: &State) -> std::result::Result<(), String> {
    let text = toml::to_string_pretty(s).map_err(|e| e.to_string())?;
    let new = path.with_extension("nuevo.toml");
    fs::write(&new, text)
        .and_then(|()| fs::rename(&new, path))
        .map_err(|e| {
            say!(
                "No se pudo guardar el fondo actual: {e}",
                "Couldn’t save the current wallpaper: {e}"
            )
        })
}
/// Guarda lo que hay antes de tocarlo. Si ya había una copia y el fondo sigue siendo
/// el que puso VEIL, la copia sigue valiendo.
fn keep(path: &Path, now: &State) -> std::result::Result<(), String> {
    if load(path).is_some_and(|old| old.ours == now.files()) {
        return Ok(());
    }
    let mut first = now.clone();
    first.ours.clear();
    for (i, s) in first.screens.iter_mut().enumerate() {
        let from = Path::new(&s.file);
        let kind = from.extension().unwrap_or_default().to_string_lossy();
        let to = path.with_file_name(format!("fondo-original-{i}.{kind}"));
        if from.is_file() && fs::copy(from, &to).is_ok() {
            s.copy = to.to_string_lossy().into_owned()
        }
    }
    store(path, &first)
}
/// Anota lo que quedó puesto, para reconocerlo después.
fn note(path: &Path, now: &State) {
    if let Some(mut old) = load(path) {
        old.ours = now.files();
        let _ = store(path, &old);
    }
}
/// Cómo estaba el escritorio antes de prestarlo y lo que se puso.
type Lent = Option<(State, Vec<String>)>;
/// Si mientras tanto la persona eligió otra imagen, gana la suya.
fn lend(
    d: &IDesktopWallpaper,
    file: Option<String>,
    lent: &mut Lent,
) -> std::result::Result<(), String> {
    let failed = |e: windows::core::Error| e.message();
    let now = read(d).map_err(failed)?;
    let ours = lent.as_ref().is_some_and(|l| l.1 == now.files());
    let Some(file) = file else {
        return match lent.take() {
            Some((old, _)) if ours => bring_back(d, &old).map(|_| ()),
            _ => Ok(()),
        };
    };
    let order = Order::Set {
        screen: None,
        file,
        blur: 0,
        dim: 0,
        fit: None,
    };
    apply(d, &order)?;
    let old = lent.take().filter(|_| ours).map_or(now, |l| l.0);
    *lent = Some((old, read(d).map_err(failed)?.files()));
    Ok(())
}
/// Imágenes del escritorio que están dentro de esta carpeta.
fn under(d: &IDesktopWallpaper, dir: &Path) -> Vec<PathBuf> {
    let files = read(d).map(|s| s.files()).unwrap_or_default();
    let dir = dir.join("").to_string_lossy().to_lowercase();
    let inside = |f: &String| f.to_lowercase().starts_with(&dir);
    files.into_iter().filter(inside).map(Into::into).collect()
}
pub fn in_use(dir: &Path) -> Vec<PathBuf> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
        .map(|d: IDesktopWallpaper| under(&d, dir))
        .unwrap_or_default()
}
/// Antes de borrar esa carpeta: si el escritorio usa algo de ahí, vuelve el fondo que había.
/// Devuelve lo que aun así sigue en uso.
pub fn leave(dir: &Path) -> Vec<PathBuf> {
    let desk = unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) };
    let Ok(d) = desk as Result<IDesktopWallpaper> else {
        return vec![];
    };
    if !under(&d, dir).is_empty() {
        let _ = restore(&d, &record());
    }
    under(&d, dir)
}
fn restore(d: &IDesktopWallpaper, path: &Path) -> std::result::Result<String, String> {
    let old = load(path).ok_or(tr!("No hay un fondo anterior guardado"))?;
    bring_back(d, &old)?;
    let _ = fs::remove_file(path);
    Ok(tr!("Volvió el fondo que tenías").into())
}
fn bring_back(d: &IDesktopWallpaper, old: &State) -> std::result::Result<(), String> {
    let failed = |e: windows::core::Error| {
        say!(
            "Windows no aceptó el fondo: {}",
            "Windows didn’t accept the wallpaper: {}",
            e.message()
        )
    };
    unsafe {
        let _ = d.SetPosition(DESKTOP_WALLPAPER_POSITION(old.fit));
    }
    match &old.slides {
        Some(s) => start(d, s).map_err(failed)?,
        None => {
            for s in &old.screens {
                if s.file.is_empty() {
                    unsafe { d.Enable(false) }.map_err(failed)?;
                    continue;
                }
                let own = Path::new(&s.file).is_file();
                put(d, &s.id, if own { &s.file } else { &s.copy }).map_err(failed)?
            }
        }
    }
    Ok(())
}
fn apply(d: &IDesktopWallpaper, order: &Order) -> std::result::Result<String, String> {
    // Una prueba nunca toca el escritorio de la persona.
    if paths::isolated() {
        return Err(tr!("En modo de prueba no se cambia el fondo").into());
    }
    let failed = |e: windows::core::Error| {
        say!(
            "Windows no aceptó el fondo: {}",
            "Windows didn’t accept the wallpaper: {}",
            e.message()
        )
    };
    let path = record();
    if *order == Order::Restore {
        return restore(d, &path);
    }
    let ready = match order {
        Order::Set {
            file, blur, dim, ..
        } => library::ready(Path::new(file), *blur, *dim, &library::folder())?,
        Order::Slides { folder, .. } if !Path::new(folder).is_dir() => {
            return Err(tr!("Esa carpeta ya no está").into())
        }
        _ => PathBuf::new(),
    };
    let now = read(d).map_err(failed)?;
    keep(&path, &now)?;
    let done = match order {
        Order::Set { screen, fit, .. } => {
            let file = ready.to_string_lossy();
            for s in &now.screens {
                // Volver a poner la misma haría parpadear el escritorio.
                let same = now.slides.is_none() && s.file.eq_ignore_ascii_case(&file);
                if !same && screen.as_ref().is_none_or(|id| *id == s.id) {
                    put(d, &s.id, &file).map_err(failed)?
                }
            }
            if let Some(fit) = fit.filter(|f| *f != now.fit) {
                unsafe { d.SetPosition(DESKTOP_WALLPAPER_POSITION(fit)) }.map_err(failed)?
            }
            tr!("Fondo cambiado")
        }
        Order::Freeze => {
            for s in now.screens.iter().filter(|s| !s.file.is_empty()) {
                put(d, &s.id, &s.file).map_err(failed)?
            }
            tr!("Presentación detenida")
        }
        Order::Slides {
            folder,
            minutes,
            shuffle,
        } => {
            let s = Slides {
                items: vec![folder.clone()],
                tick: (*minutes).max(1) as u32 * 60_000,
                shuffle: *shuffle,
            };
            start(d, &s).map_err(failed)?;
            tr!("Presentación en marcha. Sigue aunque cierres VEIL")
        }
        Order::Read | Order::Restore | Order::Lend(_) => "",
    };
    if let Ok(now) = read(d) {
        note(&path, &now)
    }
    Ok(done.into())
}
/// Ventana de otro programa metida dentro del escritorio: un gestor de fondos animados.
pub fn other() -> Option<String> {
    unsafe extern "system" fn look(h: HWND, out: isize) -> i32 {
        let class = crate::shell::class(h);
        let (mut owner, mut own) = (0, 0);
        GetWindowThreadProcessId(h, &mut owner);
        GetWindowThreadProcessId(GetParent(h), &mut own);
        if owner != own && class != "VeilScene" && IsWindowVisible(h) != 0 {
            *(out as *mut u32) = owner;
            return 0;
        }
        1
    }
    let mut owner = 0u32;
    unsafe {
        let desk = FindWindowW(wide("Progman").as_ptr(), std::ptr::null());
        let mut hosts = vec![desk];
        let mut last = std::ptr::null_mut();
        loop {
            let class = wide("WorkerW");
            last = FindWindowExW(std::ptr::null_mut(), last, class.as_ptr(), std::ptr::null());
            if last.is_null() || hosts.len() > 40 {
                break;
            }
            hosts.push(last)
        }
        for h in hosts.into_iter().filter(|h| !h.is_null()) {
            EnumChildWindows(h, Some(look), &mut owner as *mut u32 as isize);
            if owner != 0 {
                break;
            }
        }
    }
    let path = (owner != 0).then(|| crate::shell::program(owner))?;
    let name = Path::new(&path).file_stem()?.to_string_lossy().into_owned();
    Some(if name.is_empty() {
        tr!("Otro programa").into()
    } else {
        name
    })
}
impl Desk {
    pub fn start(dock: isize) -> Self {
        let (send, orders) = channel();
        let (tx, answers) = channel();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let desk: Result<IDesktopWallpaper> =
                unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) };
            let mut lent = None;
            for order in orders {
                let done = match (&desk, &order) {
                    (Ok(_), Order::Read) => None,
                    (Ok(d), Order::Lend(file)) => lend(d, file.clone(), &mut lent).err().map(Err),
                    (Ok(d), _) => Some(apply(d, &order)),
                    (Err(e), _) => Some(Err(e.message())),
                };
                let state = desk.as_ref().ok().and_then(|d| read(d).ok());
                let answer = Answer {
                    state: state.unwrap_or_default(),
                    other: other(),
                    kept: record().is_file(),
                    done,
                };
                if tx.send(answer).is_err() {
                    break;
                }
                events::ready(dock)
            }
            drop(desk);
            unsafe { CoUninitialize() }
        });
        Self { send, answers }
    }
    /// Termina lo pedido, con un límite: salir no puede quedar esperando a Windows.
    pub fn finish(self) {
        drop(self.send);
        let wait = std::time::Duration::from_secs(2);
        while self.answers.recv_timeout(wait).is_ok() {}
    }
    pub fn ask(&self, order: Order) {
        if crate::paths::tame() {
            return;
        }
        let _ = self.send.send(order);
    }
    pub fn answer(&self) -> Option<Answer> {
        // Un pedido viejo sin leer no tapa el resultado del último.
        self.answers.try_iter().reduce(|a, b| Answer {
            done: b.done.clone().or(a.done),
            ..b
        })
    }
}
/// Solo lectura del escritorio de verdad.
#[test]
fn reads_without_touching() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).unwrap();
        let s = read(&d).unwrap();
        assert!((0..FITS.len() as i32).contains(&s.fit));
        assert!(s
            .screens
            .iter()
            .all(|s| !s.id.is_empty() && s.area[2] > s.area[0]));
    }
    let _ = other();
}
#[test]
fn the_first_one_is_kept() {
    let dir = std::env::temp_dir().join(format!("veil-original-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("fondo-original.toml");
    let photo = dir.join("mía.jpg");
    fs::write(&photo, "imagen").unwrap();
    let at = |file: &str| State {
        fit: 4,
        screens: vec![Screen {
            id: "pantalla".into(),
            file: file.into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let own = photo.to_string_lossy().into_owned();
    keep(&path, &at(&own)).unwrap();
    let first = load(&path).unwrap();
    assert_eq!(fs::read(&first.screens[0].copy).unwrap(), b"imagen");
    note(&path, &at("veil-1.jpg"));
    // Cambiar otra vez desde VEIL conserva el de la persona.
    keep(&path, &at("veil-1.jpg")).unwrap();
    assert_eq!(load(&path).unwrap().screens[0].file, own);
    // Si lo cambió por su cuenta, ese pasa a ser el que hay que devolver.
    keep(&path, &at("otra.jpg")).unwrap();
    assert_eq!(load(&path).unwrap().screens[0].file, "otra.jpg");
    fs::remove_dir_all(dir).unwrap();
}
