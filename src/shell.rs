use std::{
    fs,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows::{
    core::{Interface, PCWSTR},
    Win32::{System::Com::*, UI::Shell::*},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::DwmGetWindowAttribute,
        Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST},
    },
    Storage::Packaging::Appx::GetApplicationUserModelId,
    System::{Registry::*, Threading::*},
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn string(s: &[u16]) -> String {
    String::from_utf16_lossy(s.split(|x| *x == 0).next().unwrap_or_default())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId {
    pub hwnd: isize,
    pub pid: u32,
    pub thread: u32,
}
impl WindowId {
    pub fn get(hwnd: isize) -> Option<Self> {
        let mut pid = 0;
        let thread = unsafe { GetWindowThreadProcessId(hwnd as HWND, &mut pid) };
        (thread != 0).then_some(Self { hwnd, pid, thread })
    }
    pub fn valid(self) -> bool {
        Self::get(self.hwnd) == Some(self)
    }
    pub fn monitor(self) -> isize {
        unsafe { MonitorFromWindow(self.hwnd as HWND, MONITOR_DEFAULTTONEAREST) as isize }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: WindowId,
    pub title: String,
    pub monitor: isize,
    pub minimized: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub key: String,
    pub windows: Vec<Window>,
    pub pinned: bool,
}

pub fn favorites() -> Vec<u8> {
    let mut buf = vec![0u8; 1024 * 1024];
    let mut size = buf.len() as u32;
    unsafe {
        if RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband").as_ptr(),
            wide("Favorites").as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        ) != 0
        {
            return vec![];
        }
    }
    buf.truncate(size as usize);
    buf
}

// Explorer stores a marker, little-endian byte length and serialized item per pin.
// Never pass this private format to a shell parser. Match only known links or IDs.
fn records(mut bytes: &[u8]) -> Vec<&[u8]> {
    let mut out = vec![];
    while bytes.len() >= 5 && bytes[0] == 0 {
        let n = u32::from_le_bytes(bytes[1..5].try_into().unwrap()) as usize;
        if n == 0 || n > bytes.len() - 5 {
            break;
        }
        out.push(&bytes[5..5 + n]);
        bytes = &bytes[5 + n..];
    }
    out
}
fn decoded(data: &[u8]) -> [String; 2] {
    [0, 1].map(|offset| {
        String::from_utf16_lossy(
            &data[offset..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect::<Vec<_>>(),
        )
    })
}
fn package(parts: &[String; 2]) -> Option<String> {
    parts
        .iter()
        .flat_map(|s| s.split(|c: char| !c.is_ascii_alphanumeric() && !"._-!".contains(c)))
        .find(|s| {
            s.len() < 256
                && s.split_once('!')
                    .is_some_and(|(p, a)| p.contains('_') && !a.is_empty())
        })
        .map(str::to_string)
}
pub fn links(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    for f in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = f.path();
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
        {
            out.push(path)
        } else if depth > 0 && f.file_type().is_ok_and(|t| t.is_dir()) {
            links(&path, depth - 1, out)
        }
    }
}
fn target(path: &str) -> Option<String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(PCWSTR(wide(path).as_ptr()), STGM_READ).ok()?;
        let mut buf = [0; 2048];
        link.GetPath(&mut buf, null_mut(), 0).ok()?;
        let s = string(&buf);
        (!s.is_empty()).then_some(s)
    }
}
pub fn item(s: &str) -> Option<IShellItem> {
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide(s).as_ptr()), None).ok() }
}
fn app_id(id: String) -> Option<Entry> {
    let path = format!("shell:AppsFolder\\{id}");
    let obj = item(&path)?;
    let name = unsafe {
        let raw = obj.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        text?
    };
    Some(Entry {
        name,
        path,
        key: id.to_lowercase(),
        pinned: true,
        ..Default::default()
    })
}
pub fn stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
pub fn shortcut(path: String) -> Entry {
    let key = if path.to_lowercase().ends_with(".lnk") {
        target(&path)
    } else {
        None
    }
    .unwrap_or_else(|| path.clone())
    .to_lowercase();
    Entry {
        name: stem(&path),
        key,
        path,
        pinned: true,
        ..Default::default()
    }
}
pub fn pins(data: &[u8], extra: &[String]) -> Vec<Entry> {
    let root = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
        .join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned");
    let mut files = vec![];
    links(&root.join("TaskBar"), 0, &mut files);
    let normal = files.len();
    links(&root.join("ImplicitAppShortcuts"), 1, &mut files);
    files.sort_by_key(|p| std::cmp::Reverse(p.file_name().unwrap().len()));
    let mut apps = vec![];
    for rec in records(data) {
        let parts = decoded(rec);
        let lower = parts.each_ref().map(|s| s.to_lowercase());
        let found = files.iter().find(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_lowercase();
            lower.iter().any(|s| s.contains(&name))
        });
        if let Some(p) = found {
            apps.push(shortcut(p.to_string_lossy().into_owned()));
        } else if let Some(app) = package(&parts).and_then(app_id) {
            apps.push(app)
        }
    }
    if normal > 0 {
        for p in files
            .iter()
            .filter(|p| p.parent() == Some(root.join("TaskBar").as_path()))
        {
            let path = p.to_string_lossy();
            if !apps.iter().any(|e| e.path == path) {
                apps.push(shortcut(path.into_owned()))
            }
        }
    }
    for path in extra {
        if !apps.iter().any(|e| e.path == *path) {
            apps.push(shortcut(path.clone()))
        }
    }
    apps
}

pub fn bitmap(path: &str) -> Option<*mut std::ffi::c_void> {
    let factory: IShellItemImageFactory = item(path)?.cast().ok()?;
    let size = windows::Win32::Foundation::SIZE { cx: 96, cy: 96 };
    unsafe {
        factory
            .GetImage(size, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
            .ok()
            .map(|b| b.0)
    }
}
unsafe extern "system" fn collect(h: HWND, param: LPARAM) -> i32 {
    if IsWindowVisible(h) == 0 {
        return 1;
    }
    let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if style & WS_EX_TOOLWINDOW != 0
        || (!GetWindow(h, GW_OWNER).is_null() && style & WS_EX_APPWINDOW == 0)
    {
        return 1;
    }
    let Some(id) = WindowId::get(h as isize) else {
        return 1;
    };
    let pid = id.pid;
    if pid == GetCurrentProcessId() {
        return 1;
    }
    let mut title = [0; 512];
    if GetWindowTextW(h, title.as_mut_ptr(), 512) == 0 {
        return 1;
    }
    let mut hidden = 0u32;
    DwmGetWindowAttribute(h, 14, (&mut hidden as *mut u32).cast(), 4);
    if hidden != 0 {
        return 1;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if handle.is_null() {
        return 1;
    }
    let mut buf = [0; 2048];
    let mut n = 2048;
    let valid = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut n);
    let mut app_id = [0; 256];
    let mut len = 256;
    let packaged = GetApplicationUserModelId(handle, &mut len, app_id.as_mut_ptr()) == 0;
    CloseHandle(handle);
    if valid == 0 {
        return 1;
    }
    let path = string(&buf);
    let name = stem(&path);
    if matches!(
        name.to_lowercase().as_str(),
        "textinputhost"
            | "searchhost"
            | "shellexperiencehost"
            | "startmenuexperiencehost"
            | "lockapp"
    ) {
        return 1;
    }
    if name.eq_ignore_ascii_case("explorer") {
        let mut class = [0; 128];
        GetClassNameW(h, class.as_mut_ptr(), 128);
        if matches!(
            string(&class).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return 1;
        }
    }
    let apps = &mut *(param as *mut Vec<Entry>);
    let key = if packaged {
        string(&app_id).to_lowercase()
    } else {
        path.to_lowercase()
    };
    let win = Window {
        id,
        title: string(&title),
        monitor: id.monitor(),
        minimized: IsIconic(h) != 0,
    };
    if let Some(app) = apps
        .iter_mut()
        .find(|a| a.key == key || a.key == path.to_lowercase())
    {
        app.windows.push(win);
    } else {
        apps.push(Entry {
            name,
            path,
            key,
            windows: vec![win],
            pinned: false,
        })
    }
    1
}
pub fn running(pins: &[Entry]) -> Vec<Entry> {
    let mut apps = pins.to_vec();
    unsafe {
        EnumWindows(Some(collect), (&mut apps as *mut Vec<Entry>) as isize);
    }
    apps[pins.len()..].sort_by(|a, b| a.name.cmp(&b.name));
    apps
}
pub fn launch(path: &str) {
    unsafe {
        let file = if matches!(path, "explorer.exe" | "calc.exe" | "notepad.exe") {
            let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            if path == "explorer.exe" {
                format!(r"{root}\{path}")
            } else {
                format!(r"{root}\System32\{path}")
            }
        } else {
            path.to_string()
        };
        if ShellExecuteW(
            null_mut(),
            null(),
            wide(&file).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as usize
            <= 32
        {
            MessageBoxW(
                null_mut(),
                wide("Windows no pudo abrir este elemento.").as_ptr(),
                wide("VEIL").as_ptr(),
                MB_ICONWARNING,
            );
        }
    }
}
pub fn focus(id: WindowId, toggle: bool) {
    unsafe {
        let h = id.hwnd as HWND;
        if !id.valid() {
            return;
        }
        if toggle && GetForegroundWindow() == h {
            ShowWindowAsync(h, SW_MINIMIZE);
            return;
        }
        if IsIconic(h) != 0 {
            ShowWindowAsync(h, SW_RESTORE);
        }
        if SetForegroundWindow(h) == 0 {
            FlashWindow(h, 1);
        }
    }
}
#[test]
fn malformed_records() {
    assert!(records(&[0, 255, 255, 255, 255]).is_empty());
    assert_eq!(records(&[0, 1, 0, 0, 0, 9, 255]), [&[9u8][..]]);
    assert_eq!(
        package(&["abc_test!App".into(), String::new()]).unwrap(),
        "abc_test!App"
    );
}
