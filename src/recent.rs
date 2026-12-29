use crate::shell::{item, wide, Entry};
use windows::{
    core::{Interface, GUID, PCWSTR, PWSTR},
    Win32::{
        Foundation::PROPERTYKEY,
        System::Com::*,
        UI::Shell::{Common::IObjectArray, *},
    },
};
use windows_sys::Win32::System::Registry::*;
fn enabled() -> bool {
    let mut value = 0u32;
    let mut bytes = 4;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced").as_ptr(),
            wide("Start_TrackDocs").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut bytes,
        )
    };
    result == 2 || result == 0 && value == 1
}
unsafe fn take(s: PWSTR) -> Option<String> {
    let text = s.to_string().ok();
    CoTaskMemFree(Some(s.0.cast()));
    text
}
fn app_id(app: &Entry) -> Option<String> {
    if app.key.ends_with("explorer.exe") {
        return Some("Microsoft.Windows.Explorer".into());
    }
    if let Some(name) = app.path.strip_prefix("shell:AppsFolder\\") {
        return Some(name.into());
    }
    if !app.path.to_lowercase().ends_with(".lnk") {
        return app.key.contains('!').then(|| app.key.clone());
    }
    let link: IShellItem2 = item(&app.path)?.cast().ok()?;
    let key = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 5,
    };
    unsafe { take(link.GetString(&key).ok()?).filter(|v| !v.is_empty()) }
}
fn read(app: &Entry) -> Option<Vec<String>> {
    if !enabled() {
        return None;
    }
    let id = app_id(app)?;
    unsafe {
        let source: IApplicationDocumentLists =
            CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER).ok()?;
        source.SetAppID(PCWSTR(wide(&id).as_ptr())).ok()?;
        let list: IObjectArray = source.GetList(ADLT_RECENT, 8).ok()?;
        let paths = (0..list.GetCount().ok()?.min(8))
            .filter_map(|i| {
                let obj: IShellItem = list.GetAt(i).ok()?;
                let path = take(obj.GetDisplayName(SIGDN_FILESYSPATH).ok()?)?;
                let file = std::path::Path::new(&path);
                (file.is_absolute() && file.exists()).then_some(path)
            })
            .collect();
        Some(paths)
    }
}
pub fn request(app: Entry) -> std::sync::mpsc::Receiver<Vec<String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
            let _ = tx.send(read(&app).unwrap_or_default());
            CoUninitialize()
        }
    });
    rx
}
#[test]
fn explorer_identity() {
    assert_eq!(
        app_id(&Entry {
            key: "explorer.exe".into(),
            ..Default::default()
        })
        .unwrap(),
        "Microsoft.Windows.Explorer"
    );
    assert!(app_id(&Entry::default()).is_none())
}
#[test]
#[ignore = "Consulta local de solo lectura"]
fn recent_count() {
    let paths = request(Entry {
        key: "explorer.exe".into(),
        ..Default::default()
    })
    .recv_timeout(std::time::Duration::from_secs(5))
    .unwrap();
    assert!(paths.len() <= 8);
    println!("Cantidad de recientes: {}", paths.len())
}
