//! Lo que el dock puede tener además de aplicaciones: carpetas, la Papelera, separadores y
//! acciones del catálogo. En `pinned` cada uno lleva su prefijo.
use crate::{
    catalog,
    dialogs::Purpose,
    events,
    menus::{self, Command},
    panel::{Action, Page, Pick, View},
    paths, shell, Entry, Ui,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        OnceLock,
    },
    time::Duration,
};
use windows::Win32::{
    Foundation::HWND,
    System::Com::CoTaskMemFree,
    UI::Shell::{
        FOLDERID_Downloads, FOLDERID_RecycleBinFolder, SHCNRF_InterruptLevel, SHCNRF_ShellLevel,
        SHChangeNotifyDeregister, SHChangeNotifyEntry, SHChangeNotifyRegister, SHEmptyRecycleBinW,
        SHGetKnownFolderIDList, SHGetKnownFolderPath, SHQueryRecycleBinW, KF_FLAG_DEFAULT,
        SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHQUERYRBINFO,
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::WM_APP;

pub const DOWNLOADS: &str = "carpeta:descargas";
pub const BIN: &str = "papelera:";
/// La Papelera, como la nombra Windows.
const BIN_ITEM: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
/// Windows avisa que algo cambió en la Papelera.
pub const CHANGED: u32 = WM_APP + 14;
/// Archivos que muestra una carpeta. Para más está el Explorador.
const MOST: usize = 120;

#[derive(Clone, Debug, PartialEq)]
pub enum Extra {
    Folder(PathBuf),
    Bin,
    Gap,
    Act(&'static str),
}
fn downloads() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| unsafe {
        SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None)
            .ok()
            .and_then(|p| {
                let text = p.to_string().ok();
                CoTaskMemFree(Some(p.0.cast()));
                text.map(PathBuf::from)
            })
            .unwrap_or_else(|| {
                let home = std::env::var_os("USERPROFILE").unwrap_or_default();
                PathBuf::from(home).join("Downloads")
            })
    })
    .clone()
}
/// Por el prefijo alcanza: las rutas de Windows no empiezan así.
pub fn is(path: &str) -> bool {
    let kind = path.split_once(':').map(|p| p.0);
    matches!(kind, Some("carpeta" | "papelera" | "separador" | "accion"))
}
pub fn parse(path: &str) -> Option<Extra> {
    if !is(path) {
        return None;
    }
    let (kind, rest) = path.split_once(':')?;
    match kind {
        "carpeta" if path == DOWNLOADS => Some(Extra::Folder(downloads())),
        "carpeta" => Path::new(rest)
            .is_absolute()
            .then(|| Extra::Folder(rest.into())),
        "papelera" => rest.is_empty().then_some(Extra::Bin),
        "separador" => rest.parse::<u8>().is_ok().then_some(Extra::Gap),
        _ => catalog::find(rest).map(|i| Extra::Act(i.id)),
    }
}
pub fn entry(path: &str) -> Option<Entry> {
    let name = match parse(path)? {
        Extra::Folder(p) => name_of(&p),
        Extra::Bin => tr!("Papelera").into(),
        Extra::Gap => tr!("Separador").into(),
        Extra::Act(id) => catalog::find(id)?.name(),
    };
    Some(Entry {
        name,
        path: path.into(),
        key: path.to_lowercase(),
        pinned: true,
        ..Default::default()
    })
}
fn name_of(p: &Path) -> String {
    if p == downloads() {
        return tr!("Descargas").into();
    }
    let name = p.file_name().unwrap_or(p.as_os_str());
    name.to_string_lossy().into_owned()
}
/// Cómo se dibuja en el dock.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    /// Con el icono que Windows le da a esta ruta.
    Icon(String),
    Glyph(&'static str),
    Line,
}
thread_local! {
    static KNOWN: RefCell<HashMap<String, Option<Face>>> = RefCell::default();
}
/// El icono de alguna acción cambió.
pub fn look_again() {
    KNOWN.take();
}
/// Se pide en cada cuadro: recorrer el catálogo una vez alcanza.
pub fn face(path: &str) -> Option<Face> {
    if !is(path) {
        return None;
    }
    KNOWN.with_borrow_mut(|known| {
        if let Some(face) = known.get(path) {
            return face.clone();
        }
        let face = parse(path).and_then(|e| {
            Some(match e {
                Extra::Folder(p) => Face::Icon(p.to_string_lossy().into_owned()),
                Extra::Bin => Face::Icon(BIN_ITEM.into()),
                Extra::Gap => Face::Line,
                Extra::Act(id) => Face::Glyph(catalog::find(id)?.glyph()),
            })
        });
        known.insert(path.into(), face.clone());
        face
    })
}
/// Separador que todavía no está.
fn next_gap(pinned: &[String]) -> Option<String> {
    let mut all = (1..=20).map(|n| format!("separador:{n}"));
    all.find(|p| !pinned.contains(p))
}
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub name: String,
    pub path: String,
    pub folder: bool,
    /// Segundos desde 1970.
    pub at: i64,
}
/// Contenido de una carpeta, con lo más nuevo primero.
fn read(path: &Path) -> Result<Vec<File>, String> {
    const HIDDEN: u32 = 2;
    const SYSTEM: u32 = 4;
    let list = std::fs::read_dir(path).map_err(|_| tr!("No se pudo abrir la carpeta"))?;
    let mut out: Vec<_> = list
        .flatten()
        .filter_map(|f| {
            let m = f.metadata().ok()?;
            if m.file_attributes() & (HIDDEN | SYSTEM) != 0 {
                return None;
            }
            let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH);
            Some(File {
                name: f.file_name().to_string_lossy().into_owned(),
                path: f.path().to_string_lossy().into_owned(),
                folder: m.is_dir(),
                at: at.map_or(0, |d| d.as_secs() as i64),
            })
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.name.cmp(&b.name)));
    out.truncate(MOST);
    Ok(out)
}
/// La carpeta que se está mirando.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    pub title: String,
    /// Como está en `pinned`.
    pub own: String,
    /// Nada mientras se lee.
    pub files: Option<Result<Vec<File>, String>>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trash {
    pub items: i64,
    pub bytes: i64,
}
fn trash() -> Option<Trash> {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(None, &mut info) }.ok()?;
    Some(Trash {
        items: info.i64NumItems,
        bytes: info.i64Size,
    })
}
/// Mira la Papelera cuando Windows avisa. Consultarla tarda: va en su propio hilo.
pub struct Watch {
    ask: Sender<()>,
    out: Receiver<Trash>,
    notice: u32,
}
impl Watch {
    fn start(dock: isize) -> Self {
        let (ask, asks) = channel();
        let (tx, out) = channel();
        std::thread::spawn(move || {
            let mut known = None;
            loop {
                let now = trash();
                if now.is_some() && now != known {
                    known = now;
                    if tx.send(now.unwrap_or_default()).is_err() {
                        break;
                    }
                    events::ready(dock)
                }
                // Por si algún cambio llegó sin aviso, también cada tanto.
                match asks.recv_timeout(Duration::from_secs(900)) {
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                    Ok(()) => {
                        // Vaciar o borrar muchos avisa de a uno: se cuenta al final.
                        std::thread::sleep(Duration::from_millis(400));
                        asks.try_iter().for_each(drop)
                    }
                }
            }
        });
        let notice = unsafe {
            SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None).map_or(0, |id| {
                let entry = SHChangeNotifyEntry {
                    pidl: id,
                    fRecursive: true.into(),
                };
                let from = SHCNRF_InterruptLevel | SHCNRF_ShellLevel;
                let every = i32::MAX;
                let n = SHChangeNotifyRegister(HWND(dock as _), from, every, CHANGED, 1, &entry);
                CoTaskMemFree(Some(id.cast()));
                n
            })
        };
        Self { ask, out, notice }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SHChangeNotifyDeregister(self.notice);
        }
    }
}
#[derive(Default)]
pub struct Extras {
    bin: Option<Watch>,
    pub trash: Option<Trash>,
    listing: Option<Receiver<Result<Vec<File>, String>>>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Downloads,
    /// Pide la carpeta.
    Folder,
    Bin,
    Gap,
    /// Muestra el catálogo para elegir.
    Act,
    Open(String),
    /// La abre en el Explorador.
    Explore(String),
    Empty,
    Drop(String),
}
/// Lo que se puede agregar, para el menú del dock y Personalización.
pub const NEW: [(&str, &str, Do); 5] = [
    ("Descargas", "\u{e896}", Do::Downloads),
    ("Carpeta…", "\u{e8b7}", Do::Folder),
    ("Papelera", "\u{e74d}", Do::Bin),
    ("Separador", "\u{e76f}", Do::Gap),
    ("Acción…", "\u{e945}", Do::Act),
];
/// «1 elemento» o «12 elementos · 340 MB».
pub fn describe(t: Trash) -> String {
    let n = match t.items {
        0 => return tr!("Vacía").into(),
        1 => tr!("1 elemento").into(),
        n => say!("{n} elementos", "{n} items"),
    };
    format!("{n} · {}", size(t.bytes))
}
fn size(bytes: i64) -> String {
    let mut v = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if v < 1000. {
            let digits = if v < 10. && unit != "B" { 1 } else { 0 };
            return format!("{v:.digits$} {unit}").replace('.', ",");
        }
        v /= 1024.
    }
    format!("{v:.1} TB").replace('.', ",")
}
impl Ui {
    fn pin_extra(&mut self, path: String) {
        let mut c = self.c.clone();
        c.hidden.retain(|p| *p != path);
        if c.pinned.contains(&path) {
            self.panel.status = tr!("Eso ya está en el dock").into();
            if self.opened() {
                self.panel()
            }
            return;
        }
        // Al final: así no se corre lo que la mano ya conoce.
        if !c.order.is_empty() {
            c.order.push(path.clone())
        }
        c.pinned.push(path);
        self.save(c)
    }
    pub fn extra(&mut self, what: Do) {
        match what {
            Do::Downloads => self.pin_extra(DOWNLOADS.into()),
            Do::Folder => self.ask_file(Purpose::DockFolder),
            Do::Bin => self.pin_extra(BIN.into()),
            Do::Gap => {
                if let Some(path) = next_gap(&self.c.pinned) {
                    self.pin_extra(path)
                }
            }
            Do::Act => {
                self.panel.section = crate::panel::section::DOCK;
                if !self.on_page(Page::Settings) {
                    self.open(Page::Settings)
                }
                self.show(View::Pick(Pick::Extra))
            }
            Do::Open(path) => self.open_extra(&path),
            Do::Explore(path) => match parse(&path) {
                Some(Extra::Folder(p)) => {
                    self.give_way(false);
                    shell::launch(&p.to_string_lossy())
                }
                Some(Extra::Bin) => shell::launch("shell:RecycleBinFolder"),
                _ => {}
            },
            Do::Empty => self.empty_bin(),
            Do::Drop(path) => {
                let mut c = self.c.clone();
                c.pinned.retain(|p| *p != path);
                c.order.retain(|p| *p != path);
                self.save(c)
            }
        }
    }
    pub fn pin_action(&mut self, id: &str) {
        self.pin_extra(format!("accion:{id}"))
    }
    pub fn pin_folder(&mut self, path: &Path) {
        let own = if path == downloads() {
            DOWNLOADS.into()
        } else {
            format!("carpeta:{}", path.to_string_lossy())
        };
        self.pin_extra(own)
    }
    /// Un clic sobre uno de ellos.
    pub fn open_extra(&mut self, path: &str) {
        match parse(path) {
            Some(Extra::Folder(folder)) => {
                if self.on_page(Page::Folder) && self.panel.folder.own == path {
                    return self.dismiss(false);
                }
                self.list_folder(path, folder);
                self.panel_screen = None;
                let i = self.apps.iter().position(|a| a.path == path);
                let slot = i.and_then(|i| self.l.slot(&self.m, crate::Hit::App(i)));
                let (o, p) = (self.dock_origin, crate::cursor());
                let at = slot.map_or([p.x, p.y], |[x, y, w, h]| {
                    [o.x + x + w / 2, o.y + y + h / 2]
                });
                self.panel_anchor = at[usize::from(self.l.edge.tall())];
                self.open(Page::Folder)
            }
            Some(Extra::Bin) => self.extra(Do::Explore(path.into())),
            Some(Extra::Act(id)) => {
                if let Some(a) = catalog::action(id) {
                    self.action(a)
                }
            }
            Some(Extra::Gap) | None => {}
        }
    }
    fn list_folder(&mut self, own: &str, path: PathBuf) {
        let (tx, rx) = channel();
        self.extras.listing = Some(rx);
        self.panel.folder = Listing {
            title: name_of(&path),
            own: own.into(),
            files: None,
        };
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let _ = tx.send(read(&path));
            events::ready(dock)
        });
    }
    fn empty_bin(&mut self) {
        if paths::isolated() {
            return self.tell(
                "\u{e74d}",
                tr!("En modo de prueba no se vacía la Papelera"),
                None,
            );
        }
        let dock = self.dock as isize;
        std::thread::spawn(move || unsafe {
            // Ya se preguntó, con la cantidad a la vista.
            let quiet = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI;
            let _ = SHEmptyRecycleBinW(None, None, quiet);
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(dock as _, CHANGED, 0, 0);
        });
    }
    /// Enciende la vigilancia de la Papelera solo si está en el dock o en el escritorio.
    pub fn sync_extras(&mut self) {
        let desk = self.c.show_desk && self.c.desk.iter().any(|s| s.kind == "bin");
        let wanted = desk || self.pins.iter().any(|a| a.path == BIN);
        if wanted && self.extras.bin.is_none() {
            self.extras.bin = Some(Watch::start(self.dock as isize))
        } else if !wanted {
            self.extras.bin = None;
            self.extras.trash = None
        }
    }
    pub fn look_at_bin(&self) {
        if let Some(w) = &self.extras.bin {
            let _ = w.ask.send(());
        }
    }
    pub fn extras_ready(&mut self) {
        let bin = self.extras.bin.as_ref();
        if let Some(t) = bin.and_then(|w| w.out.try_iter().last()) {
            let full = |t: Option<Trash>| t.is_some_and(|t| t.items > 0);
            if full(self.extras.trash) != full(Some(t)) {
                self.dock_icons.forget(BIN_ITEM)
            }
            self.extras.trash = Some(t);
            self.m.bin = Some(say!(
                "Papelera · {}",
                "Recycle Bin · {}",
                describe(t).to_lowercase()
            ));
            self.desk_outside();
            self.render()
        }
        let files = self.extras.listing.as_ref();
        if let Some(files) = files.and_then(|r| r.try_recv().ok()) {
            self.extras.listing = None;
            self.panel.folder.files = Some(files);
            if self.on_page(Page::Folder) {
                self.refit()
            }
        }
    }
    pub fn extra_menu(&self, app: &Entry) -> Vec<menus::Item> {
        let own = app.path.clone();
        let item = |title: &str, icon, what| {
            menus::Item::new("", title, icon, Command::Run(Action::Extra(what)))
        };
        let mut rows = vec![];
        match parse(&app.path) {
            Some(Extra::Folder(_)) => rows.extend([
                item(tr!("Ver acá"), "\u{e8b7}", Do::Open(own.clone())),
                item(
                    tr!("Abrir en el Explorador"),
                    "\u{ec50}",
                    Do::Explore(own.clone()),
                ),
            ]),
            Some(Extra::Bin) => {
                rows.push(item(tr!("Abrir"), "\u{ec50}", Do::Explore(own.clone())));
                let now = self.extras.trash.unwrap_or_default();
                if now.items > 0 {
                    let title = say!("Vaciar ({})", "Empty ({})", describe(now));
                    let ask = say!(
                        "¿Borrar {} para siempre?",
                        "Delete {} forever?",
                        describe(now)
                    );
                    rows.push(item(&title, "\u{e74d}", Do::Empty).asking(ask))
                }
            }
            Some(Extra::Act(_)) => rows.push(item(&app.name, "\u{e768}", Do::Open(own.clone()))),
            _ => {}
        }
        rows.push(item(tr!("Quitar del dock"), "\u{e77a}", Do::Drop(own)).at(1));
        rows
    }
}
pub fn sample() -> Listing {
    let files = [
        (tr!("Contrato firmado.pdf"), false),
        (tr!("Fotos del viaje"), true),
        (tr!("Presupuesto 2027.xlsx"), false),
        (tr!("captura de pantalla larga.png"), false),
        (tr!("música.zip"), false),
        ("notas.txt", false),
    ];
    let files = files.map(|(name, folder)| File {
        name: name.into(),
        path: if folder {
            r"C:\Windows".into()
        } else {
            r"C:\Windows\win.ini".into()
        },
        folder,
        at: 0,
    });
    Listing {
        title: tr!("Descargas").into(),
        own: DOWNLOADS.into(),
        files: Some(Ok(files.into())),
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn what_can_be_pinned() {
        for (path, extra) in [
            ("papelera:", Some(Extra::Bin)),
            ("papelera:algo", None),
            ("separador:3", Some(Extra::Gap)),
            ("separador:tres", None),
            ("accion:reposo.abrir", Some(Extra::Act("reposo.abrir"))),
            ("accion:no.existe", None),
            ("carpeta:Fotos", None),
            (r"carpeta:C:\Fotos", Some(Extra::Folder(r"C:\Fotos".into()))),
        ] {
            assert_eq!(parse(path), extra, "{path}")
        }
        assert_eq!(parse(r"C:\App\uno.exe"), None);
        assert_eq!(entry(DOWNLOADS).unwrap().name, "Descargas");
        assert_eq!(entry(r"carpeta:C:\Fotos").unwrap().name, "Fotos");
        assert_eq!(face("separador:1"), Some(Face::Line));
        assert!(matches!(face("accion:reposo.abrir"), Some(Face::Glyph(_))));
        assert_eq!(face(r"C:\App\uno.exe"), None)
    }
    #[test]
    fn separators_do_not_repeat() {
        let own = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(next_gap(&[]).unwrap(), "separador:1");
        let next = next_gap(&own(&["separador:1", "papelera:", "separador:3"]));
        assert_eq!(next.unwrap(), "separador:2")
    }
    #[test]
    fn newest_first() {
        let dir = std::env::temp_dir().join(format!("veil-carpeta-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let start = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for (name, late) in [("viejo.txt", 0), ("nuevo.txt", 500), ("medio.txt", 200)] {
            let f = std::fs::File::create(dir.join(name)).unwrap();
            f.set_modified(start + Duration::from_secs(late)).unwrap()
        }
        let names: Vec<_> = read(&dir).unwrap().into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["nuevo.txt", "medio.txt", "viejo.txt"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(read(&dir).is_err())
    }
    #[test]
    fn sizes_in_words() {
        let t = |items, bytes| describe(Trash { items, bytes });
        assert_eq!(t(0, 0), "Vacía");
        assert_eq!(t(1, 512), "1 elemento · 512 B");
        assert_eq!(t(12, 356_000_000), "12 elementos · 340 MB");
        assert_eq!(t(2, 5_000_000), "2 elementos · 4,8 MB")
    }
}
