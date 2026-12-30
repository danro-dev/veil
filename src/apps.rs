//! Todas las aplicaciones instaladas: menú Inicio, Store y programas sin acceso directo.
use crate::{ambient, events, paths, rank::fold, shell, wide};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver},
};
use windows::{
    core::{GUID, PCWSTR},
    Win32::{System::Com::*, UI::Shell::*},
};

pub const STORE: &str = r"shell:AppsFolder\";
/// Pasado este tiempo se vuelve a leer al abrir.
const FRESH: i64 = 600;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    /// Lo que se abre: un acceso directo o un elemento de `shell:AppsFolder`.
    pub path: String,
    /// Con qué se reconocen sus ventanas, igual que en `Entry`.
    #[serde(default)]
    pub key: String,
    /// Dónde está, para distinguir dos con el mismo nombre.
    #[serde(default)]
    pub folder: String,
}
impl App {
    /// Cómo se guarda al fijarla en el dock. Nada si Windows no da una ruta que se pueda conservar.
    pub fn pin(&self) -> Option<String> {
        let exe = self.key.ends_with(".exe") && Path::new(&self.key).is_absolute();
        if pinnable(&self.path) {
            Some(self.path.clone())
        } else {
            exe.then(|| self.key.clone())
        }
    }
}
/// Identificador de una aplicación empaquetada escrita como `shell:AppsFolder\…!…`.
pub fn packaged(path: &str) -> Option<&str> {
    let id = path.strip_prefix(STORE)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-!".contains(c);
    let (family, app) = id.split_once('!')?;
    (id.len() < 256 && family.contains('_') && !app.is_empty() && id.chars().all(plain))
        .then_some(id)
}
/// Lo que admite `pinned`: rutas completas a `.exe` o `.lnk` y aplicaciones empaquetadas.
pub fn pinnable(path: &str) -> bool {
    let kind = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    packaged(path).is_some()
        || Path::new(path).is_absolute() && matches!(kind.as_deref(), Some("exe" | "lnk"))
}
/// Fuera desinstaladores, manuales y enlaces web: por cómo empieza el nombre o por lo que abre.
pub fn wanted(name: &str, target: Option<&str>) -> bool {
    let name = fold(name);
    if ["uninstall", "desinstalar", "readme"]
        .iter()
        .any(|w| name.starts_with(w))
    {
        return false;
    }
    let Some(target) = target else { return true };
    if target.contains("://") {
        return false;
    }
    // Un identificador sin ruta no dice qué abre: se conserva.
    if !target.contains('\\') {
        return true;
    }
    let kind = Path::new(target)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    matches!(
        kind.as_deref(),
        Some("exe" | "com" | "bat" | "cmd" | "msc" | "cpl" | "lnk")
    )
}
/// Un acceso directo del menú Inicio y lo que abre, si se sabe.
pub struct Link {
    pub name: String,
    pub path: String,
    pub target: Option<String>,
    /// Carpeta del menú Inicio, como la muestra Windows. Vacía si está suelto.
    pub folder: String,
}
/// Junta los accesos directos con lo que Windows lista como aplicación, sin repetir.
pub fn merge(links: Vec<Link>, store: Vec<(String, String)>) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut names = HashSet::new();
    let mut out: Vec<App> = vec![];
    for l in links {
        let name = fold(&l.name);
        let key = l.target.as_ref().unwrap_or(&l.path).to_lowercase();
        if !wanted(&l.name, l.target.as_deref()) || !seen.insert((name.clone(), key.clone())) {
            continue;
        }
        names.insert(name);
        out.push(App {
            name: l.name,
            path: l.path,
            key,
            folder: l.folder,
        })
    }
    for (name, id) in store {
        // Cada acceso directo aparece también acá: gana el archivo, que conserva sus argumentos.
        let own = packaged(&format!("{STORE}{id}")).is_some();
        if !wanted(&name, Some(&id)) || !own && names.contains(&fold(&name)) {
            continue;
        }
        let key = known(&id).unwrap_or_else(|| id.clone()).to_lowercase();
        if !seen.insert((fold(&name), key.clone())) {
            continue;
        }
        out.push(App {
            path: format!("{STORE}{id}"),
            name,
            key,
            folder: if own { "Store" } else { "" }.into(),
        })
    }
    out.sort_by_cached_key(|a| (fold(&a.name), a.path.clone()));
    out
}
/// `{carpeta conocida}\programa.exe` como ruta de verdad.
fn known(id: &str) -> Option<String> {
    let (folder, rest) = id.strip_prefix('{')?.split_once(r"}\")?;
    let id = GUID::try_from(folder).ok()?;
    unsafe {
        let raw = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        Some(format!(r"{}\{rest}", text?))
    }
}
fn named(item: &IShellItem, kind: SIGDN) -> Option<String> {
    unsafe {
        let raw = item.GetDisplayName(kind).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        text
    }
}
/// Nombre con el que Windows muestra un archivo o una carpeta. Los suyos están traducidos.
fn shown(path: &Path) -> Option<String> {
    let text = wide(&path.to_string_lossy());
    let item: IShellItem =
        unsafe { SHCreateItemFromParsingName(PCWSTR(text.as_ptr()), None).ok()? };
    named(&item, SIGDN_NORMALDISPLAY)
}
/// Nombre e identificador de todo lo que hay en `shell:AppsFolder`.
fn folder() -> windows::core::Result<Vec<(String, String)>> {
    let mut out = vec![];
    unsafe {
        let root: IShellItem =
            SHCreateItemFromParsingName(PCWSTR(wide("shell:AppsFolder").as_ptr()), None)?;
        let list: IEnumShellItems = root.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let (mut items, mut got) = ([None], 0);
            if list.Next(&mut items, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let Some(item) = &items[0] else { break };
            let name = named(item, SIGDN_NORMALDISPLAY);
            let id = named(item, SIGDN_PARENTRELATIVEPARSING);
            if let (Some(name), Some(id)) = (name, id) {
                out.push((name, id))
            }
        }
    }
    Ok(out)
}
fn start_folders() -> impl Iterator<Item = PathBuf> {
    ["APPDATA", "ProgramData"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|dir| PathBuf::from(dir).join(r"Microsoft\Windows\Start Menu\Programs"))
}
fn read() -> Vec<App> {
    unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let mut files = vec![];
        for dir in start_folders() {
            shell::links(&dir, 4, &mut files)
        }
        let roots: Vec<_> = start_folders().collect();
        let mut folders = HashMap::new();
        let links = files
            .into_iter()
            .map(|p| {
                let dir = p.parent().unwrap_or(&p).to_path_buf();
                let folder = folders.entry(dir).or_insert_with_key(|dir| {
                    let own = !roots.contains(dir);
                    own.then(|| shown(dir)).flatten().unwrap_or_default()
                });
                let path = p.to_string_lossy().into_owned();
                Link {
                    name: shown(&p).unwrap_or_else(|| shell::stem(&path)),
                    target: shell::target(&path),
                    folder: folder.clone(),
                    path,
                }
            })
            .collect();
        let out = merge(links, folder().unwrap_or_default());
        if ready {
            CoUninitialize()
        }
        out
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    read: i64,
    #[serde(default)]
    apps: Vec<App>,
}
fn file() -> PathBuf {
    paths::root().join("cache").join("apps.toml")
}
/// La lista conocida. Se abre con lo guardado y se actualiza detrás.
#[derive(Default)]
pub struct Apps {
    pub list: Vec<App>,
    read: i64,
    /// Lectura en curso.
    work: Option<Receiver<Vec<App>>>,
    /// Windows avisó un cambio en Inicio: se espera a que termine de instalar.
    stale: Option<std::time::Instant>,
}
impl Apps {
    pub fn saved() -> Self {
        let text = std::fs::read_to_string(file()).unwrap_or_default();
        let saved: Saved = toml::from_str(&text).unwrap_or_default();
        Self {
            list: saved.apps,
            read: saved.read,
            ..Default::default()
        }
    }
    pub fn loading(&self) -> bool {
        self.work.is_some()
    }
    pub fn load(&mut self, dock: isize) {
        if self.loading() {
            return;
        }
        self.stale = None;
        let (tx, rx) = channel();
        self.work = Some(rx);
        std::thread::spawn(move || {
            let apps = read();
            let saved = Saved {
                read: ambient::unix(),
                apps,
            };
            if let (false, Ok(text)) = (saved.apps.is_empty(), toml::to_string(&saved)) {
                let path = file();
                let _ = path.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(path, text);
            }
            let _ = tx.send(saved.apps);
            events::ready(dock);
        });
    }
    /// Al abrir: si la lista es vieja, se renueva detrás.
    pub fn renew(&mut self, dock: isize) {
        if self.list.is_empty() || (ambient::unix() - self.read).abs() > FRESH {
            self.load(dock)
        }
    }
    /// La lista es la que hay que usar, sin leer la del equipo.
    #[cfg(debug_assertions)]
    pub fn fresh(&mut self) {
        self.read = ambient::unix()
    }
    pub fn touched(&mut self) {
        self.stale = Some(std::time::Instant::now())
    }
    pub fn tick(&mut self, dock: isize) {
        if self.stale.is_some_and(|t| t.elapsed().as_secs() >= 2) {
            self.load(dock)
        }
    }
    /// Devuelve si llegó una lista distinta.
    pub fn settle(&mut self) -> bool {
        let Some(list) = self.work.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return false;
        };
        self.work = None;
        self.read = ambient::unix();
        if list.is_empty() || list == self.list {
            return false;
        }
        self.list = list;
        true
    }
}
/// Pide avisos cuando cambia el menú Inicio. Se cancela al soltarlo.
pub struct Watch(u32);
impl Watch {
    pub fn new(dock: isize) -> Self {
        unsafe {
            let hwnd = windows::Win32::Foundation::HWND(dock as *mut _);
            let lists: Vec<_> = start_folders()
                .filter_map(|p| {
                    let path = wide(&p.to_string_lossy());
                    let list = ILCreateFromPathW(PCWSTR(path.as_ptr()));
                    (!list.is_null()).then_some(list)
                })
                .collect();
            let entries: Vec<_> = lists
                .iter()
                .map(|&list| SHChangeNotifyEntry {
                    pidl: list,
                    fRecursive: true.into(),
                })
                .collect();
            let kinds = SHCNE_CREATE | SHCNE_DELETE | SHCNE_RENAMEITEM | SHCNE_UPDATEDIR;
            let id = SHChangeNotifyRegister(
                hwnd,
                SHCNRF_ShellLevel | SHCNRF_InterruptLevel,
                kinds.0 as i32,
                events::APPS,
                entries.len() as i32,
                entries.as_ptr(),
            );
            for list in lists {
                ILFree(Some(list))
            }
            Self(id)
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                let _ = SHChangeNotifyDeregister(self.0);
            }
        }
    }
}
#[test]
fn unwanted_links() {
    for (name, target) in [
        ("Uninstall Git", Some(r"C:\Git\unins000.exe")),
        ("Desinstalar Editor", None),
        ("Readme", Some(r"C:\Git\leer.exe")),
        ("Manual", Some(r"C:\Git\manual.pdf")),
        (tr!("Ayuda"), Some(r"C:\Git\ayuda.chm")),
        (tr!("Sitio web"), Some("https://ejemplo.com")),
        (tr!("Carpeta"), Some(r"C:\Git")),
        (
            "Notas",
            Some(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Git\notas.html"),
        ),
    ] {
        assert!(!wanted(name, target), "{name}");
    }
    for (name, target) in [
        ("Git Bash", Some(r"C:\Git\git-bash.exe")),
        (tr!("Panel de control"), None),
        (tr!("Servicios"), Some(r"C:\Windows\System32\services.msc")),
        (
            "Terminal",
            Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
        ),
        (tr!("Explorador"), Some("Microsoft.Windows.Explorer")),
    ] {
        assert!(wanted(name, target), "{name}");
    }
}
#[test]
fn one_row_per_app() {
    let link = |name: &str, path: &str, target: &str| Link {
        name: name.into(),
        path: path.into(),
        target: (!target.is_empty()).then(|| target.into()),
        folder: path
            .split('\\')
            .rev()
            .nth(1)
            .filter(|f| *f != "Programs")
            .unwrap_or_default()
            .into(),
    };
    let apps = merge(
        vec![
            link("Editor", r"C:\Inicio\Programs\Editor.lnk", r"C:\Ed\ed.exe"),
            link("Editor", r"C:\Todos\Programs\Editor.lnk", r"C:\ED\ed.exe"),
            link("Consola", r"C:\I\Kit x86\Consola.lnk", r"C:\K\86\c.exe"),
            link("Consola", r"C:\I\Kit x64\Consola.lnk", r"C:\K\64\c.exe"),
            link("Uninstall", r"C:\I\U.lnk", r"C:\K\u.exe"),
        ],
        vec![
            ("Editor".into(), "Editor.Aplicacion".into()),
            ("Editor".into(), "Editor_abc!App".into()),
            ("Web".into(), "https://ejemplo.com".into()),
            ("Ábaco".into(), "Abaco_abc!App".into()),
            ("Suelto".into(), r"C:\Suelto\s.exe".into()),
        ],
    );
    let shown: Vec<_> = apps
        .iter()
        .map(|a| (a.name.as_str(), a.folder.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("Ábaco", "Store"),
            ("Consola", "Kit x64"),
            ("Consola", "Kit x86"),
            ("Editor", ""),
            ("Editor", "Store"),
            ("Suelto", ""),
        ]
    );
    // Las ventanas se reconocen por el programa o por el identificador.
    assert_eq!(apps[0].key, "abaco_abc!app");
    assert_eq!(apps[3].key, r"c:\ed\ed.exe");
    // Fijar conserva un acceso directo, un paquete o el programa.
    assert_eq!(apps[0].pin().unwrap(), r"shell:AppsFolder\Abaco_abc!App");
    assert_eq!(apps[3].pin().unwrap(), apps[3].path);
    assert_eq!(apps[5].pin().unwrap(), r"c:\suelto\s.exe");
    let loose = App {
        path: format!("{STORE}Microsoft.Windows.Explorer"),
        key: "microsoft.windows.explorer".into(),
        ..Default::default()
    };
    assert_eq!(loose.pin(), None);
}
#[test]
fn only_known_shapes_are_pinned() {
    for good in [
        r"C:\Ed\ed.exe",
        r"C:\Inicio\Ed.LNK",
        r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
    ] {
        assert!(pinnable(good), "{good}");
    }
    for bad in [
        "ed.exe",
        r"C:\Ed\ed.bat",
        r"shell:AppsFolder\Microsoft.Windows.Explorer",
        r"shell:AppsFolder\a_b!c\..\otra",
        r"shell:startup\a_b!c",
        r"shell:AppsFolder\a_b!",
        "https://a_b!c",
    ] {
        assert!(!pinnable(bad), "{bad}");
    }
}
#[test]
#[ignore = "Lee las aplicaciones instaladas y solo imprime recuentos"]
fn count_installed() {
    let start = std::time::Instant::now();
    let list = read();
    let store = list.iter().filter(|a| packaged(&a.path).is_some()).count();
    let pins = list.iter().filter(|a| a.pin().is_some()).count();
    println!(
        "{} aplicaciones, {store} empaquetadas, {pins} se pueden fijar, {:?}",
        list.len(),
        start.elapsed()
    );
    assert!(list.len() > 20 && store > 3);
}
