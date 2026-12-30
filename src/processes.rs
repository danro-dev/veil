//! Una lectura local al abrir o actualizar el panel. No se leen argumentos ni rutas.
use std::{collections::HashSet, sync::mpsc};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM},
    System::{
        Diagnostics::ToolHelp::*,
        ProcessStatus::*,
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::WindowsAndMessaging::*,
};

pub struct Row {
    pub name: String,
    pub pid: u32,
    pub memory: Option<usize>,
}

unsafe extern "system" fn visible(h: HWND, data: LPARAM) -> i32 {
    let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if IsWindowVisible(h) != 0
        && style & WS_EX_TOOLWINDOW == 0
        && (GetWindow(h, GW_OWNER).is_null() || style & WS_EX_APPWINDOW != 0)
    {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        // EnumWindows llama en este mismo hilo mientras `windows` sigue vivo.
        (*(data as *mut HashSet<u32>)).insert(pid);
    }
    1
}

fn memory(pid: u32) -> Option<usize> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut counters = PROCESS_MEMORY_COUNTERS::default();
        let ok = K32GetProcessMemoryInfo(
            process,
            &mut counters,
            size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        );
        CloseHandle(process);
        (ok != 0).then_some(counters.WorkingSetSize)
    }
}

fn snapshot() -> Option<Vec<Row>> {
    let mut rows = Vec::new();
    let mut windows = HashSet::<u32>::new();
    unsafe {
        let mut session = 0;
        if ProcessIdToSessionId(std::process::id(), &mut session) == 0
            || EnumWindows(Some(visible), (&mut windows as *mut HashSet<u32>) as LPARAM) == 0
        {
            return None;
        }
        let handle = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let first = Process32FirstW(handle, &mut entry);
        let mut found = first;
        while found != 0 {
            let pid = entry.th32ProcessID;
            let mut owner = 0;
            if pid != 0
                && !windows.contains(&pid)
                && ProcessIdToSessionId(pid, &mut owner) != 0
                && session == owner
            {
                let raw = &entry.szExeFile;
                let n = raw.iter().position(|v| *v == 0).unwrap_or(raw.len());
                rows.push(Row {
                    name: String::from_utf16_lossy(&raw[..n]),
                    pid,
                    memory: memory(pid),
                });
            }
            found = Process32NextW(handle, &mut entry);
        }
        CloseHandle(handle);
        if first == 0 {
            return None;
        }
    }
    rows.sort_by_key(|r| (std::cmp::Reverse(r.memory), r.pid));
    Some(rows)
}

pub fn read(dock: isize) -> mpsc::Receiver<Option<Vec<Row>>> {
    let (send, recv) = mpsc::channel();
    std::thread::spawn(move || {
        if send.send(snapshot()).is_ok() {
            crate::events::ready(dock)
        }
    });
    recv
}

pub fn example() -> Vec<Row> {
    [
        "OneDrive.exe",
        "SearchHost.exe",
        "veil-scene.exe",
        "audiodg.exe",
        "RuntimeBroker.exe",
        "TextInputHost.exe",
        "ctfmon.exe",
        "conhost.exe",
        "dllhost.exe",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| Row {
        name: name.into(),
        pid: 1040 + i as u32 * 224,
        memory: Some((208 >> (i / 2)) * 1024 * 1024),
    })
    .collect()
}

#[test]
fn reads_background_processes_by_memory() {
    let rows = snapshot().expect("lectura de la sesión");
    assert!(rows.windows(2).all(|pair| pair[0].memory >= pair[1].memory));
    assert!(rows.iter().all(|r| r.pid != 0 && !r.name.is_empty()));
}
