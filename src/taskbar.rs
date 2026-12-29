//! La barra de Explorer sólo se modifica desde un acompañante de la sesión real.
use crate::wide;
use std::{
    fs,
    io::{self, Write},
    process::{Child, Command},
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
const STATE: &str = "veil.taskbar.state";
const STOP: &str = r"Local\Veil.Taskbar.Stop";
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn bars() -> Vec<HWND> {
    let mut rows = vec![];
    unsafe {
        let main = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
        if main.is_null() {
            return rows;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(main, &mut pid);
        rows.push(main);
        let class = wide("Shell_SecondaryTrayWnd");
        let mut h = null_mut();
        loop {
            h = FindWindowExW(null_mut(), h, class.as_ptr(), null());
            if h.is_null() || rows.contains(&h) {
                break;
            }
            let mut owner = 0;
            GetWindowThreadProcessId(h, &mut owner);
            if owner == pid {
                rows.push(h)
            }
        }
    }
    rows
}
fn flags(h: HWND, value: Option<u32>) -> u32 {
    let mut data = APPBARDATA {
        hWnd: h,
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        lParam: value.unwrap_or_default() as isize,
        ..Default::default()
    };
    unsafe {
        SHAppBarMessage(
            if value.is_some() {
                ABM_SETSTATE
            } else {
                ABM_GETSTATE
            },
            &mut data,
        ) as u32
    }
}
fn recover() {
    let Ok(data) = fs::read_to_string(STATE) else {
        return;
    };
    let Ok(original) = data.parse::<u32>() else {
        return;
    };
    if original > 3 {
        return;
    }
    let bars = bars();
    let Some(&main) = bars.first() else { return };
    if flags(main, None) != original {
        flags(main, Some(original));
    }
    for &bar in &bars {
        unsafe {
            ShowWindowAsync(bar, SW_SHOWNOACTIVATE);
        }
    }
    for _ in 0..20 {
        if bars.iter().all(|&bar| unsafe { IsWindowVisible(bar) != 0 })
            && flags(main, None) == original
        {
            let _ = fs::remove_file(STATE);
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}
pub fn restore() {
    unsafe {
        let stop = OpenEventW(EVENT_MODIFY_STATE, 0, wide(STOP).as_ptr());
        if !stop.is_null() {
            SetEvent(stop);
            CloseHandle(stop);
            return;
        }
    }
    recover()
}
pub struct Guard(Child);
impl Guard {
    pub fn start() -> io::Result<Self> {
        Command::new(std::env::current_exe()?)
            .arg("--guard-taskbar")
            .arg(std::process::id().to_string())
            .spawn()
            .map(Self)
    }
    pub fn ended(&mut self) -> bool {
        self.0.try_wait().is_ok_and(|s| s.is_some())
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        // El proceso también observa el identificador del padre si el evento aún no existe.
        if !self.ended() {
            restore()
        }
    }
}
struct Backup;
impl Drop for Backup {
    fn drop(&mut self) {
        recover()
    }
}
pub fn run(pid: u32) -> io::Result<()> {
    unsafe {
        let dock = FindWindowW(wide("VeilNative").as_ptr(), wide("VEIL").as_ptr());
        let mut owner = 0;
        GetWindowThreadProcessId(dock, &mut owner);
        if owner != pid || pid == 0 {
            return Err(io::ErrorKind::NotFound.into());
        }
        let parent = Handle(OpenProcess(PROCESS_SYNCHRONIZE, 0, pid));
        if parent.0.is_null() {
            return Err(io::Error::last_os_error());
        }
        let stop = Handle(CreateEventW(null(), 1, 0, wide(STOP).as_ptr()));
        if stop.0.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !crate::Config::load().is_ok_and(|c| c.replace_taskbar) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if RegisterHotKey(
            null_mut(),
            91,
            MOD_NOREPEAT | MOD_CONTROL | MOD_SHIFT | MOD_ALT,
            VK_T as u32,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        recover();
        let initial = bars();
        if initial.is_empty() || initial.iter().any(|&h| IsWindowVisible(h) == 0) {
            return Err(io::ErrorKind::NotFound.into());
        }
        let state = flags(initial[0], None);
        if state > 3 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        {
            let mut file = fs::File::create_new(STATE)?;
            write!(file, "{state}")?;
            file.sync_all()?;
        }
        let _backup = Backup;
        let handles = [parent.0, stop.0];
        let mut last = null_mut();
        let mut tick = 0u32;
        while WaitForMultipleObjects(2, handles.as_ptr(), 0, if tick == 0 { 0 } else { 160 })
            == WAIT_TIMEOUT
        {
            if PeekMessageW(
                &mut MSG::default(),
                null_mut(),
                WM_HOTKEY,
                WM_HOTKEY,
                PM_REMOVE,
            ) != 0
            {
                break;
            }
            tick = tick.wrapping_add(1);
            let current = bars();
            let Some(&main) = current.first() else {
                last = null_mut();
                continue;
            };
            if main != last || tick.is_multiple_of(20) {
                let wanted = state | ABS_AUTOHIDE;
                if flags(main, None) != wanted {
                    flags(main, Some(wanted));
                }
                last = main;
            }
            for bar in current {
                if IsWindowVisible(bar) != 0 {
                    ShowWindowAsync(bar, SW_HIDE);
                }
            }
        }
    }
    Ok(())
}
pub fn status() {
    let trays = bars();
    println!(
        "Barras: {}, visibles: {}, estado guardado: {}",
        trays.len(),
        trays
            .iter()
            .filter(|h| unsafe { IsWindowVisible(**h) != 0 })
            .count(),
        std::path::Path::new(STATE).exists()
    );
    unsafe {
        let mut r = RECT::default();
        let top = FindWindowW(wide("VeilNative").as_ptr(), wide("VEIL · Barra").as_ptr());
        GetWindowRect(top, &mut r);
        let screen = crate::display(0);
        println!(
            "Barra VEIL visible: {}, límites: {},{}-{},{}; área útil: {},{}-{},{}",
            IsWindowVisible(top) != 0,
            r.left,
            r.top,
            r.right,
            r.bottom,
            screen.work.left,
            screen.work.top,
            screen.work.right,
            screen.work.bottom
        );
        for app in crate::shell::running(&[], true) {
            for win in app.windows {
                let h = win.id.hwnd as HWND;
                if win.monitor == screen.id && IsZoomed(h) != 0 && !win.minimized {
                    let mut frame = RECT::default();
                    if windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
                        h,
                        9,
                        (&mut frame as *mut RECT).cast(),
                        std::mem::size_of::<RECT>() as u32,
                    ) == 0
                    {
                        println!(
                            "{} maximizada: borde visible {}, solapamiento {} px",
                            if app.name.eq_ignore_ascii_case("chrome") {
                                "Chrome"
                            } else {
                                "Aplicación"
                            },
                            frame.top,
                            (r.bottom - frame.top).max(0)
                        );
                    }
                }
            }
        }
    }
}
