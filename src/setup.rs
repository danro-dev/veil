//! Instalar, actualizar y quitar, todo en la carpeta de la persona y sin ser administrador.
//! `veil.exe` lo usa para quitarse y para empezar con Windows; `veil-instalar.exe`, para el resto.
use std::{
    fs, io,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::Com::*,
        UI::Shell::{IShellLinkW, ShellLink},
    },
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Registry::*, Threading::*},
    UI::{Controls::*, Shell::*, WindowsAndMessaging::*},
};

#[cfg(any(test, feature = "instalador"))]
#[cfg_attr(not(test), allow(dead_code))]
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Quién lo hace y dónde está el código. Se abren en el navegador, solo con un clic.
pub const PROFILE: &str = "https://github.com/danro-dev";
pub const PROJECT: &str = env!("CARGO_PKG_REPOSITORY");
/// Lo único que se copia al instalar y lo único que se borra de esa carpeta al quitar.
pub const FILES: [&str; 6] = [
    "veil.exe",
    "veil-scene.exe",
    "Restore taskbar.cmd",
    "Restaurar barra.cmd",
    "Help.md",
    "Ayuda.md",
];
/// Lo que VEIL escribe en su carpeta de datos. Lo demás que haya ahí no es suyo.
pub const DATA_FILES: [&str; 13] = [
    "config.toml",
    "config.nuevo.toml",
    "uso.toml",
    "arranques.toml",
    "medicion.toml",
    "compatibilidad.toml",
    "bienvenida.toml",
    "ventana.toml",
    "actualizacion.toml",
    "veil.log",
    "veil.taskbar.auto",
    "veil.taskbar.state",
    "VEIL reposo.scr",
];
pub const DATA_FOLDERS: [&str; 9] = [
    "temas", "perfiles", "escenas", "iconos", "cache", "copias", "notas", "agenda", "voz",
];
/// Con esto se abre una versión recién puesta: si se cae enseguida no se vuelve a abrir sola, porque
/// el instalador la está mirando y pone la de antes.
pub const FRESH: &str = "--recien-puesta";
/// Con esto se abre la de antes: qué versión no anduvo y por qué.
pub const BACK: &str = "--volvio";
/// Cuánto se mira a la nueva.
pub const TRIAL: Duration = Duration::from_secs(30);
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VEIL";

fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain([0]).collect()
}
fn known(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    unsafe {
        let mut raw = null_mut();
        let ok = SHGetKnownFolderPath(id, 0, null_mut(), &mut raw) == 0;
        let path = ok.then(|| {
            let n = (0..).take_while(|&i| *raw.add(i) != 0).count();
            std::ffi::OsString::from_wide(std::slice::from_raw_parts(raw, n)).into()
        });
        windows_sys::Win32::System::Com::CoTaskMemFree(raw.cast());
        path
    }
}
/// Dónde va cada cosa. En una simulación, todo cuelga de una carpeta y no se toca el registro.
#[derive(Clone, Debug)]
pub struct Places {
    pub app: PathBuf,
    pub data: PathBuf,
    /// Accesos directos del menú Inicio y del arranque.
    pub menu: PathBuf,
    pub startup: PathBuf,
    pub real: bool,
}
impl Places {
    pub fn real() -> Option<Self> {
        let local = known(&FOLDERID_LocalAppData)?;
        Some(Self {
            app: local.join(r"Programs\VEIL"),
            data: local.join("VEIL"),
            menu: known(&FOLDERID_Programs)?.join("VEIL.lnk"),
            startup: known(&FOLDERID_Startup)?.join("VEIL.lnk"),
            real: true,
        })
    }
    #[cfg(any(test, feature = "instalador"))]
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn exe(&self) -> PathBuf {
        self.app.join(FILES[0])
    }
}
/// Crea o reescribe un acceso directo. COM tiene que estar iniciado en este hilo.
pub fn shortcut(at: &Path, target: &Path, args: &str) -> Result<(), String> {
    let make = || -> windows::core::Result<()> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(target))?;
            link.SetArguments(&HSTRING::from(args))?;
            link.SetIconLocation(&HSTRING::from(target), 0)?;
            link.SetDescription(&HSTRING::from(env!("CARGO_PKG_DESCRIPTION")))?;
            if let Some(dir) = target.parent() {
                link.SetWorkingDirectory(&HSTRING::from(dir))?
            }
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
        }
    };
    make().map_err(|e| {
        say!(
            "No pude crear {}: {}",
            "I couldn’t create {}: {}",
            at.display(),
            e.message()
        )
    })
}
static TEST: AtomicBool = AtomicBool::new(false);
/// Una copia de prueba solo trata con otras de prueba.
#[allow(dead_code)]
pub fn only_tests() {
    TEST.store(true, Ordering::Relaxed)
}
/// Dock de una copia abierta. Las de prueba llevan otro título y no cuentan.
fn open_dock() -> Option<(HWND, u32)> {
    unsafe {
        let test = TEST.load(Ordering::Relaxed);
        let title = wide(if test { "VEIL · prueba" } else { "VEIL" });
        let class = wide("VeilNative");
        let mut h = null_mut();
        loop {
            h = FindWindowExW(null_mut(), h, class.as_ptr(), title.as_ptr());
            if h.is_null() {
                return None;
            }
            if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(h, &mut pid);
                return Some((h, pid));
            }
        }
    }
}
/// Le avisa a la copia abierta que la volvieron a abrir: muestra el dock.
#[allow(dead_code)]
pub fn call_open(message: u32, what: usize) {
    if let Some((dock, _)) = open_dock() {
        unsafe {
            PostMessageW(dock, message, what, 0);
        }
    }
}
/// La copia abierta es otro programa: otra versión, o la misma en otra carpeta.
#[allow(dead_code)]
pub fn other_open() -> bool {
    let own = std::env::current_exe().ok();
    running().zip(own).is_some_and(|(a, b)| !same(&a, &b))
}
/// Programa de la copia abierta, si hay una.
#[allow(dead_code)]
pub fn running() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let (_, pid) = open_dock()?;
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let (mut text, mut n) = ([0u16; 2048], 2048);
        let ok = QueryFullProcessImageNameW(p, 0, text.as_mut_ptr(), &mut n) != 0;
        CloseHandle(p);
        ok.then(|| std::ffi::OsString::from_wide(&text[..n as usize]).into())
    }
}
/// Le pide a la copia abierta que salga, igual que «Salir de VEIL», y espera. Nunca la mata.
pub fn close_open(wait: Duration) -> Result<(), String> {
    let Some((dock, pid)) = open_dock() else {
        return Ok(());
    };
    unsafe {
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        PostMessageW(dock, WM_CLOSE, 0, 0);
        let gone = !p.is_null() && WaitForSingleObject(p, wait.as_millis() as u32) == WAIT_OBJECT_0;
        if !p.is_null() {
            CloseHandle(p);
        }
        if gone || open_dock().is_none() {
            return Ok(());
        }
    }
    Err(tr!("VEIL está abierto y no contesta. No lo cierro a la fuerza para no dejarte sin la barra de Windows: salí desde su logo y volvé a intentar.").into())
}
fn numbers(v: &str) -> Vec<u32> {
    let v = v.split(['-', '+']).next().unwrap_or(v);
    v.split('.').map(|n| n.parse().unwrap_or(0)).collect()
}
pub fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    numbers(a).cmp(&numbers(b))
}
/// Borrar algo que no estaba también es haberlo borrado.
pub fn gone(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
/// Vacía una carpeta de VEIL salvo lo que haya que dejar, y la borra si quedó vacía. No sigue
/// enlaces: lo que apunta afuera no es suyo. Devuelve lo que no se pudo borrar.
pub fn clear(dir: &Path, spare: &[PathBuf]) -> Vec<String> {
    let mut left = vec![];
    for f in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = f.path();
        let kind = f.file_type();
        if kind.as_ref().is_ok_and(|t| t.is_dir()) {
            left.extend(clear(&path, spare));
            continue;
        }
        if spare.iter().any(|s| same(s, &path)) {
            continue;
        }
        let link = kind.is_ok_and(|t| t.is_symlink());
        let result = match fs::remove_file(&path) {
            Err(_) if link => fs::remove_dir(&path),
            other => other,
        };
        if gone(result).is_err() {
            left.push(path.display().to_string())
        }
    }
    let _ = fs::remove_dir(dir);
    left
}
pub fn same(a: &Path, b: &Path) -> bool {
    let text = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    text(a) == text(b)
}
/// Saca los accesos, la entrada de Aplicaciones instaladas y los archivos que VEIL copió. Los
/// ajustes, solo si la persona no quiso conservarlos. Devuelve lo que no se pudo borrar.
pub fn remove(p: &Places, keep: bool, spare: &[PathBuf]) -> Vec<String> {
    let mut left = vec![];
    let mut drop_file = |path: PathBuf| {
        if gone(fs::remove_file(&path)).is_err() {
            left.push(path.display().to_string())
        }
    };
    drop_file(p.menu.clone());
    drop_file(p.startup.clone());
    for name in FILES {
        for name in [name.to_owned(), old(name), new(name)] {
            drop_file(p.app.join(name))
        }
    }
    // Solo si quedó vacía: nunca una carpeta a ciegas.
    let _ = fs::remove_dir(&p.app);
    if !keep {
        if p.real {
            forget_saver(&p.data.join("VEIL reposo.scr"));
            crate::vault::forget_all()
        }
        for name in DATA_FILES {
            drop_file(p.data.join(name))
        }
        for name in DATA_FOLDERS {
            left.extend(clear(&p.data.join(name), spare))
        }
        let _ = fs::remove_dir(&p.data);
    }
    if p.real {
        crate::logon::forget();
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(KEY).as_ptr()) };
    }
    left
}
/// Windows no debe quedar con un protector de pantalla que ya no existe.
fn forget_saver(file: &Path) {
    let (key, name) = (wide(r"Control Panel\Desktop"), wide("SCRNSAVE.EXE"));
    let (mut text, mut size) = ([0u16; 1024], 2048u32);
    unsafe {
        let ok = RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        ) == 0;
        let now = String::from_utf16_lossy(text.split(|c| *c == 0).next().unwrap_or_default());
        // Windows guarda a veces el nombre corto: alcanza con reconocer el archivo.
        if ok && fs::canonicalize(now).ok() == fs::canonicalize(file).ok() && file.exists() {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}
fn old(name: &str) -> String {
    format!("{name}.anterior")
}
fn new(name: &str) -> String {
    format!("{name}.nuevo")
}

/// Una pregunta con botones grandes. Devuelve el elegido, o nada si se cerró, y la casilla.
pub fn ask(
    head: &str,
    text: &str,
    buttons: &[&str],
    check: Option<(&str, bool)>,
) -> (Option<usize>, bool) {
    let title = wide("VEIL");
    let (head, text) = (wide(head), wide(text));
    let names: Vec<_> = buttons.iter().map(wide).collect();
    let list: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, n)| TASKDIALOG_BUTTON {
            nButtonID: 100 + i as i32,
            pszButtonText: n.as_ptr(),
        })
        .collect();
    let box_text = check.map(|c| wide(c.0));
    let mut c = TASKDIALOGCONFIG {
        cbSize: std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
        pszWindowTitle: title.as_ptr(),
        pszMainInstruction: head.as_ptr(),
        pszContent: text.as_ptr(),
        cButtons: list.len() as u32,
        pButtons: if list.is_empty() {
            null()
        } else {
            list.as_ptr()
        },
        dwCommonButtons: if list.is_empty() {
            TDCBF_CLOSE_BUTTON
        } else {
            TDCBF_CANCEL_BUTTON
        },
        ..Default::default()
    };
    if !list.is_empty() {
        c.dwFlags |= TDF_USE_COMMAND_LINKS
    }
    if let Some(text) = &box_text {
        c.pszVerificationText = text.as_ptr()
    }
    if check.is_some_and(|c| c.1) {
        c.dwFlags |= TDF_VERIFICATION_FLAG_CHECKED
    }
    unsafe {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        c.hInstance = GetModuleHandleW(null());
        // El recurso 1 es la marca.
        c.Anonymous1.pszMainIcon = std::ptr::without_provenance(1);
        let (mut chosen, mut on) = (0, 0);
        TaskDialogIndirect(&c, &mut chosen, null_mut(), &mut on);
        (usize::try_from(chosen - 100).ok(), on != 0)
    }
}

/// Lo que hace solo el instalador. En `veil.exe` existe nada más que para probarlo.
#[cfg(any(test, feature = "instalador"))]
#[cfg_attr(not(test), allow(dead_code))]
pub mod install {
    use super::*;

    /// Versión anotada en Aplicaciones instaladas.
    #[cfg_attr(test, allow(dead_code))]
    pub fn installed() -> Option<String> {
        let (mut text, mut size) = ([0u16; 64], 128u32);
        let ok = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(KEY).as_ptr(),
                wide("DisplayVersion").as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                text.as_mut_ptr().cast(),
                &mut size,
            ) == 0
        };
        let n = text.iter().position(|c| *c == 0)?;
        ok.then(|| String::from_utf16_lossy(&text[..n]))
    }
    /// Si la vez anterior se cortó la luz entre dos cambios de nombre, deja la versión que había.
    fn mend(dir: &Path, names: &[&str]) {
        for name in names {
            let (now, before) = (dir.join(name), dir.join(old(name)));
            if !now.exists() && before.exists() {
                let _ = fs::rename(before, now);
            }
        }
    }
    /// Pone los archivos nuevos sin dejar nunca la carpeta a medias: primero se escriben todos al
    /// lado, después se cambian los nombres. Si algo falla, vuelven los de antes.
    pub fn swap(dir: &Path, files: &[(&str, &[u8])]) -> Result<(), String> {
        use io::Write;
        fs::create_dir_all(dir).map_err(|e| {
            say!(
                "No pude crear la carpeta: {e}",
                "I couldn’t create the folder: {e}"
            )
        })?;
        let names: Vec<_> = files.iter().map(|f| f.0).collect();
        mend(dir, &names);
        let clean = || {
            for name in &names {
                let _ = fs::remove_file(dir.join(new(name)));
            }
        };
        for (name, data) in files {
            let write = || -> io::Result<()> {
                let mut f = fs::File::create(dir.join(new(name)))?;
                f.write_all(data)?;
                f.sync_all()
            };
            if let Err(e) = write() {
                clean();
                return Err(say!(
                    "No pude copiar {name}: {e}",
                    "I couldn’t copy {name}: {e}"
                ));
            }
        }
        let mut done = vec![];
        for name in &names {
            let (now, before) = (dir.join(name), dir.join(old(name)));
            let had = now.exists();
            let change = || -> io::Result<()> {
                if had {
                    fs::rename(&now, &before)?
                }
                fs::rename(dir.join(new(name)), &now).inspect_err(|_| {
                    if had {
                        let _ = fs::rename(&before, &now);
                    }
                })
            };
            if let Err(e) = change() {
                for (name, had) in done {
                    let (now, before) = (dir.join(name), dir.join(old(name)));
                    let _ = fs::remove_file(&now);
                    if had {
                        let _ = fs::rename(before, now);
                    }
                }
                clean();
                return Err(say!(
                    "No pude reemplazar {name}: {e}. Quedó como estaba.",
                    "I couldn’t replace {name}: {e}. It stayed as it was."
                ));
            }
            done.push((*name, had))
        }
        // Uno que siga en marcha se borra en la próxima.
        for name in &names {
            let _ = fs::remove_file(dir.join(old(name)));
        }
        Ok(())
    }
    /// Carpeta de una copia que ya se venía usando, con sus ajustes al lado.
    pub fn own_settings(program: Option<PathBuf>, beside: Option<PathBuf>) -> Option<PathBuf> {
        let up = |p: PathBuf| {
            let dir = p.parent()?.to_owned();
            // Compilada en el proyecto: los ajustes están dos carpetas más arriba.
            let built = dir.parent().is_some_and(|p| p.ends_with("target"));
            Some(if built {
                dir.parent()?.parent()?.to_owned()
            } else {
                dir
            })
        };
        [program.and_then(up), beside.and_then(up)]
            .into_iter()
            .flatten()
            .find(|dir| dir.join("config.toml").is_file())
    }
    /// Copia los ajustes y lo hecho a mano. No pisa nada y no toca el original.
    pub fn bring(from: &Path, to: &Path) -> io::Result<()> {
        fn copy(from: &Path, to: &Path, depth: u8) -> io::Result<()> {
            fs::create_dir_all(to)?;
            for f in fs::read_dir(from)? {
                let f = f?;
                let at = to.join(f.file_name());
                if f.file_type()?.is_dir() {
                    if depth > 0 {
                        copy(&f.path(), &at, depth - 1)?
                    }
                } else if !at.exists() {
                    fs::copy(f.path(), at)?;
                }
            }
            Ok(())
        }
        fs::create_dir_all(to)?;
        for name in ["temas", "perfiles", "escenas", "iconos", "notas", "agenda"] {
            if from.join(name).is_dir() {
                copy(&from.join(name), &to.join(name), 6)?
            }
        }
        // Al final: si algo se corta, VEIL no encuentra ajustes a medias.
        let config = to.join("config.toml");
        if !config.exists() {
            fs::copy(from.join("config.toml"), config)?;
        }
        Ok(())
    }
    /// Entrada en Aplicaciones instaladas: nombre, valor de texto y valor numérico.
    pub fn entry(p: &Places, kilobytes: u32) -> Vec<(&'static str, String, Option<u32>)> {
        let exe = p.exe().display().to_string();
        let text = |name, v: String| (name, v, None);
        vec![
            text("DisplayName", "VEIL".into()),
            text("DisplayVersion", VERSION.into()),
            text("DisplayIcon", exe.clone()),
            text("InstallLocation", p.app.display().to_string()),
            text("UninstallString", format!("\"{exe}\" --desinstalar")),
            ("EstimatedSize", String::new(), Some(kilobytes)),
            ("NoModify", String::new(), Some(1)),
            ("NoRepair", String::new(), Some(1)),
        ]
    }
    fn register(entry: Vec<(&'static str, String, Option<u32>)>) -> Result<(), String> {
        for (name, text, number) in entry {
            let (kind, data) = match number {
                Some(n) => (REG_DWORD, n.to_le_bytes().to_vec()),
                None => (
                    REG_SZ,
                    wide(text).into_iter().flat_map(u16::to_le_bytes).collect(),
                ),
            };
            let error = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    wide(KEY).as_ptr(),
                    wide(name).as_ptr(),
                    kind,
                    data.as_ptr().cast(),
                    data.len() as u32,
                )
            };
            if error != 0 {
                return Err(say!(
                    "No pude anotar VEIL en Aplicaciones instaladas ({error})",
                    "I couldn’t add VEIL to Installed apps ({error})"
                ));
            }
        }
        Ok(())
    }
    /// Actualiza sin preguntar. `close` cierra la versión abierta. `open` abre la que quedó con esos
    /// argumentos y, si es la nueva, la mira un rato. Si no abre bien, vuelve la de antes entera y se
    /// abre contándole por qué. Devuelve si quedó la nueva. Un error es que no quedó ninguna abierta,
    /// o que la de antes no quiso cerrarse.
    pub fn renew(
        p: &Places,
        files: &[(&str, &[u8])],
        close: impl Fn() -> Result<(), String>,
        open: impl Fn(&[&str]) -> Result<(), String>,
    ) -> Result<bool, String> {
        let version = installed().filter(|_| p.real);
        let mut before = vec![];
        for (name, _) in files {
            match fs::read(p.app.join(name)) {
                Ok(data) => before.push((*name, Some(data))),
                Err(e) if e.kind() == io::ErrorKind::NotFound => before.push((*name, None)),
                Err(e) => return Err(format!("{name}: {e}")),
            }
        }
        close()?;
        if let Err(why) = swap(&p.app, files) {
            // No cambió nada: sigue la que estaba.
            return open(&[BACK, VERSION, &why]).map(|_| false);
        }
        if p.real {
            let kilobytes = files.iter().map(|f| f.1.len() as u32).sum::<u32>() / 1024;
            // Solo es lo que dice Aplicaciones instaladas: no vale deshacer todo por eso.
            let _ = register(entry(p, kilobytes));
        }
        let Err(why) = open(&[FRESH]) else {
            return Ok(true);
        };
        close()?;
        let kept = before.iter();
        let kept: Vec<_> = kept
            .filter_map(|(name, data)| Some((*name, data.as_deref()?)))
            .collect();
        swap(&p.app, &kept)?;
        for (name, _) in before.iter().filter(|f| f.1.is_none()) {
            let _ = fs::remove_file(p.app.join(name));
        }
        if let Some(version) = version {
            let _ = register(vec![("DisplayVersion", version, None)]);
        }
        open(&[BACK, VERSION, &why]).map(|_| false)
    }
    /// Copia los archivos y crea los accesos. En una simulación solo cuenta lo que haría con lo
    /// que queda fuera de su carpeta.
    pub fn place(p: &Places, files: &[(&str, &[u8])]) -> Result<Vec<String>, String> {
        swap(&p.app, files)?;
        let kilobytes = files.iter().map(|f| f.1.len() as u32).sum::<u32>() / 1024;
        let mut told: Vec<_> = files
            .iter()
            .map(|f| format!("Archivo   {}", p.app.join(f.0).display()))
            .collect();
        told.push(format!(
            "Acceso    {} → {}",
            p.menu.display(),
            p.exe().display()
        ));
        for (name, text, number) in entry(p, kilobytes) {
            let value = number.map_or(text, |n| n.to_string());
            told.push(format!(r"Registro  HKCU\{KEY} · {name} = {value}"))
        }
        if p.real {
            shortcut(&p.menu, &p.exe(), "")?;
            register(entry(p, kilobytes))?
        }
        Ok(told)
    }
}

#[cfg(test)]
mod tests {
    use super::{install::*, *};
    use std::{cmp::Ordering, os::windows::fs::OpenOptionsExt};

    /// Todo dentro de una carpeta temporal: ni accesos, ni registro, ni la carpeta de Inicio.
    struct Trial(Places);
    impl Trial {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("veil-{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(Places {
                app: dir.join("programa"),
                data: dir.join("datos"),
                menu: dir.join("menu.lnk"),
                startup: dir.join("inicio.lnk"),
                real: false,
            })
        }
        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.0.app.join(name)).unwrap_or_default()
        }
        fn files(&self) -> Vec<String> {
            let mut v: Vec<_> = fs::read_dir(&self.0.app)
                .into_iter()
                .flatten()
                .flatten()
                .map(|f| f.file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            v
        }
    }
    impl Drop for Trial {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0.app.parent().unwrap());
        }
    }
    const ONE: [(&str, &[u8]); 2] = [("veil.exe", b"uno"), ("veil-scene.exe", b"uno")];
    const TWO: [(&str, &[u8]); 2] = [("veil.exe", b"dos"), ("veil-scene.exe", b"dos")];

    #[test]
    fn versions() {
        assert_eq!(compare("1.0.0", "0.15.0"), Ordering::Greater);
        assert_eq!(compare("0.9.0", "0.15.0"), Ordering::Less);
        assert_eq!(compare("1.0.0", "1.0.0"), Ordering::Equal);
        assert_eq!(compare("1.0.1-prueba", "1.0.0"), Ordering::Greater);
    }
    #[test]
    fn installing_and_updating() {
        let t = Trial::new("instalar");
        let told = place(&t.0, &ONE).unwrap();
        assert!(told.iter().any(|l| l.contains("--desinstalar")));
        assert!(told.iter().any(|l| l.starts_with("Acceso")));
        // Simular no crea nada fuera de la carpeta.
        assert!(!t.0.menu.exists() && !t.0.startup.exists() && !t.0.data.exists());
        place(&t.0, &TWO).unwrap();
        assert_eq!(
            (t.read("veil.exe"), t.read("veil-scene.exe")),
            ("dos".into(), "dos".into())
        );
        assert_eq!(t.files(), ["veil-scene.exe", "veil.exe"]);
    }
    /// Lo que se abrió, y la versión que había en la carpeta en ese momento.
    fn renewing(t: &Trial, fails: bool) -> (Result<bool, String>, Vec<String>) {
        let log = std::cell::RefCell::new(vec![]);
        let close = || {
            log.borrow_mut().push("cerrar".to_owned());
            Ok(())
        };
        let open = |args: &[&str]| {
            let line = format!("{} {}", t.read("veil.exe"), args.join(" "));
            log.borrow_mut().push(line);
            (!fails || args[0] != FRESH)
                .then_some(())
                .ok_or_else(|| "se cayó".into())
        };
        let result = renew(&t.0, &TWO, close, open);
        (result, log.into_inner())
    }
    #[test]
    fn updating_by_itself() {
        let t = Trial::new("sola");
        swap(&t.0.app, &ONE).unwrap();
        let (result, log) = renewing(&t, false);
        assert_eq!(result, Ok(true));
        assert_eq!(log, ["cerrar", "dos --recien-puesta"]);
        assert_eq!(t.files(), ["veil-scene.exe", "veil.exe"]);
    }
    #[test]
    fn a_version_that_falls_goes_back() {
        let t = Trial::new("vuelve");
        // La de antes no traía la otra parte: al volver, no queda.
        swap(&t.0.app, &ONE[..1]).unwrap();
        let (result, log) = renewing(&t, true);
        assert_eq!(result, Ok(false));
        let back = format!("uno --volvio {VERSION} se cayó");
        assert_eq!(log, ["cerrar", "dos --recien-puesta", "cerrar", &back]);
        assert_eq!(
            (t.read("veil.exe"), t.files()),
            ("uno".into(), vec!["veil.exe".into()])
        );
    }
    #[test]
    fn what_cannot_be_replaced_opens_again() {
        let t = Trial::new("trabada");
        swap(&t.0.app, &ONE).unwrap();
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(t.0.app.join("veil-scene.exe"))
            .unwrap();
        let (result, log) = renewing(&t, false);
        assert_eq!((result, log.len()), (Ok(false), 2));
        assert!(log[1].starts_with("uno --volvio "), "{log:?}");
        drop(held);
        assert_eq!(t.read("veil-scene.exe"), "uno");
        // Si la abierta no quiso cerrarse, no se toca nada ni se abre otra.
        let never = |_: &[&str]| -> Result<(), String> { panic!("se abrió") };
        assert!(renew(&t.0, &TWO, || Err("sigue".into()), never).is_err());
        assert_eq!(t.read("veil.exe"), "uno");
    }
    #[test]
    fn a_file_in_use_rolls_back() {
        let t = Trial::new("en-uso");
        swap(&t.0.app, &ONE).unwrap();
        // El segundo está abierto sin permiso para cambiarle el nombre.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(t.0.app.join("veil-scene.exe"))
            .unwrap();
        assert!(swap(&t.0.app, &TWO).unwrap_err().contains("veil-scene.exe"));
        assert_eq!(
            (t.read("veil.exe"), t.read("veil-scene.exe")),
            ("uno".into(), "uno".into())
        );
        assert_eq!(t.files(), ["veil-scene.exe", "veil.exe"]);
        drop(held);
        swap(&t.0.app, &TWO).unwrap();
        assert_eq!(t.read("veil-scene.exe"), "dos");
    }
    #[test]
    fn a_cut_copy_is_mended() {
        let t = Trial::new("cortada");
        swap(&t.0.app, &ONE).unwrap();
        // Se apagó con uno a medio escribir y otro ya sin su nombre.
        fs::write(t.0.app.join("veil-scene.exe.nuevo"), "d").unwrap();
        fs::rename(t.0.app.join("veil.exe"), t.0.app.join("veil.exe.anterior")).unwrap();
        // Un nombre imposible corta la copia antes de cambiar nada.
        let broken: [(&str, &[u8]); 2] = [("veil.exe", b"dos"), ("no/existe/a.exe", b"dos")];
        assert!(swap(&t.0.app, &broken).is_err());
        assert_eq!(t.read("veil.exe"), "uno");
        swap(&t.0.app, &TWO).unwrap();
        assert_eq!(t.read("veil.exe"), "dos");
        assert_eq!(t.files(), ["veil-scene.exe", "veil.exe"]);
    }
    #[test]
    fn your_settings_come_along() {
        let t = Trial::new("traer");
        let from = t.0.app.join("vieja");
        fs::create_dir_all(from.join("temas")).unwrap();
        fs::write(from.join("config.toml"), "version = 2").unwrap();
        fs::write(from.join("temas/uno.toml"), "tema").unwrap();
        assert_eq!(
            own_settings(None, Some(from.join("a.exe"))),
            Some(from.clone())
        );
        assert_eq!(
            own_settings(Some(from.join("target/release/veil.exe")), None),
            Some(from.clone())
        );
        assert_eq!(own_settings(Some(t.0.app.join("veil.exe")), None), None);
        bring(&from, &t.0.data).unwrap();
        assert!(t.0.data.join("temas/uno.toml").exists());
        // Lo que ya había no se pisa, y el original queda entero.
        fs::write(t.0.data.join("config.toml"), "propio").unwrap();
        bring(&from, &t.0.data).unwrap();
        assert_eq!(
            fs::read_to_string(t.0.data.join("config.toml")).unwrap(),
            "propio"
        );
        assert_eq!(
            fs::read_to_string(from.join("config.toml")).unwrap(),
            "version = 2"
        );
    }
    #[test]
    fn removing_only_what_is_ours() {
        let t = Trial::new("quitar");
        let files = FILES.map(|n| (n, b"x".as_slice()));
        place(&t.0, &files).unwrap();
        fs::write(t.0.app.join("mio.txt"), "de la persona").unwrap();
        for dir in DATA_FOLDERS {
            fs::create_dir_all(t.0.data.join(dir)).unwrap()
        }
        for name in ["config.toml", "ajeno.txt"] {
            fs::write(t.0.data.join(name), "x").unwrap()
        }
        fs::write(&t.0.startup, "x").unwrap();
        assert!(remove(&t.0, true, &[]).is_empty());
        assert_eq!(t.files(), ["mio.txt"]);
        assert!(!t.0.startup.exists() && t.0.data.join("config.toml").exists());
        // La imagen que sigue en el escritorio no se va con lo demás.
        let photo = t.0.data.join("cache/fondos/uno.jpg");
        fs::create_dir_all(photo.parent().unwrap()).unwrap();
        for file in [photo.clone(), photo.with_file_name("dos.jpg")] {
            fs::write(file, "x").unwrap()
        }
        assert!(remove(&t.0, false, std::slice::from_ref(&photo)).is_empty());
        assert!(photo.exists() && !photo.with_file_name("dos.jpg").exists());
        assert!(remove(&t.0, false, &[]).is_empty());
        let rest: Vec<_> = fs::read_dir(&t.0.data).unwrap().flatten().collect();
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].file_name(), "ajeno.txt");
    }
    #[test]
    fn shortcuts_point_to_veil() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let t = Trial::new("acceso");
        place(&t.0, &ONE).unwrap();
        shortcut(&t.0.menu, &t.0.exe(), "").unwrap();
        let target = crate::shell::target(&t.0.menu.display().to_string()).unwrap();
        assert!(target.ends_with(r"programa\veil.exe"), "{target}");
    }
}
