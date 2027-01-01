//! Abrir VEIL al entrar a Windows. La carpeta de Inicio espera a que Windows termine con todo lo
//! demás y VEIL llegaba tarde; una tarea de la persona, sin ser administrador, no espera. Si Windows
//! no la acepta queda el acceso directo de siempre.
use crate::{
    files::{call, object},
    setup::{self, Places},
    wide,
};
use std::{
    fs,
    path::Path,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows::{
    core::{Result, BSTR, GUID},
    Win32::System::{Com::*, Variant::VARIANT},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME},
    Security::{
        GetSidIdentifierAuthority, GetSidSubAuthority, GetSidSubAuthorityCount,
        GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER,
    },
    System::{
        Registry::*,
        RemoteDesktop::{
            WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfo, WTSINFOW,
            WTS_CURRENT_SESSION,
        },
        SystemInformation::GetSystemTimeAsFileTime,
        Threading::{GetCurrentProcess, GetProcessTimes, OpenProcessToken},
    },
};

/// Así sabe VEIL que lo abrió Windows.
pub const ARG: &str = "--al-entrar";
/// Crear la tarea, o cambiar la que hay.
const SAVE: i32 = 6;
/// Con la sesión de la persona, sin contraseña guardada.
const IN_SESSION: i32 = 3;
const METHOD: DISPATCH_FLAGS = DISPATCH_METHOD;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Task,
    /// El acceso de la carpeta de Inicio.
    Link,
}
/// El usuario actual como lo escribe Windows: «S-1-5-21-…».
fn sid() -> Option<String> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        // Alineado como pide la estructura que va adentro.
        let mut data = [0u64; 32];
        let mut size = std::mem::size_of_val(&data) as u32;
        let out = data.as_mut_ptr().cast();
        let ok = GetTokenInformation(token, TokenUser, out, size, &mut size) != 0;
        CloseHandle(token);
        if !ok {
            return None;
        }
        let sid = (*data.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        let who = (*GetSidIdentifierAuthority(sid)).Value;
        let who = who.iter().fold(0u64, |n, b| n << 8 | *b as u64);
        let mut text = format!("S-1-{who}");
        for i in 0..*GetSidSubAuthorityCount(sid) {
            text += &format!("-{}", *GetSidSubAuthority(sid, i as u32))
        }
        Some(text)
    }
}
/// Las tareas son de todo el equipo: el nombre lleva el de la persona para no pisar la de otra.
fn name() -> String {
    let who = std::env::var("USERNAME").unwrap_or_default();
    let who: String = who
        .chars()
        .filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c))
        .collect();
    if who.is_empty() {
        "VEIL".into()
    } else {
        format!("VEIL ({who})")
    }
}
fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            _ => out.push(c),
        }
    }
    out
}
/// Sin espera, sin límite de tiempo y también con batería. La prioridad de fábrica de una tarea es
/// más baja que la de un programa: con 4 arranca como cualquier otro.
fn task(user: &str, exe: &Path) -> String {
    let about = tr!("Abre VEIL al entrar a Windows. Se saca desde Personalización → Avanzado.");
    let dir = exe.parent().unwrap_or(exe).display().to_string();
    let (user, about, exe, dir) = (
        escape(user),
        escape(about),
        escape(&exe.display().to_string()),
        escape(&dir),
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Author>VEIL</Author><Description>{about}</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>{ARG}</Arguments><WorkingDirectory>{dir}</WorkingDirectory></Exec></Actions>
</Task>"#
    )
}
fn text(s: &str) -> VARIANT {
    BSTR::from(s).into()
}
/// La carpeta de tareas. COM tiene que estar iniciado en este hilo.
fn folder() -> Result<IDispatch> {
    const SCHEDULER: GUID = GUID::from_u128(0x0f87369f_a4e5_4cfc_bd3e_73e6154572dd);
    let s: IDispatch = unsafe { CoCreateInstance(&SCHEDULER, None, CLSCTX_INPROC_SERVER)? };
    call(&s, "Connect", METHOD, &[])?;
    object(&call(&s, "GetFolder", METHOD, &[text(r"\")])?)
}
fn save(xml: &str, how: i32) -> Result<()> {
    let none = VARIANT::default;
    let what = [
        text(&name()),
        text(xml),
        how.into(),
        none(),
        none(),
        IN_SESSION.into(),
        none(),
    ];
    call(&folder()?, "RegisterTask", METHOD, &what).map(|_| ())
}
/// Si está la tarea y nadie la apagó desde Windows.
fn task_on() -> Option<bool> {
    let t = call(&folder().ok()?, "GetTask", METHOD, &[text(&name())]).ok()?;
    let on = call(&object(&t).ok()?, "Enabled", DISPATCH_PROPERTYGET, &[]).ok()?;
    bool::try_from(&on).ok()
}
fn drop_task() -> Result<()> {
    if task_on().is_none() {
        return Ok(());
    }
    call(
        &folder()?,
        "DeleteTask",
        METHOD,
        &[text(&name()), 0i32.into()],
    )
    .map(|_| ())
}
/// Lo que anota el Administrador de tareas cuando se apaga algo de Inicio: el primer número es impar.
fn allowed(note: Option<u8>) -> bool {
    note.is_none_or(|n| n & 1 == 0)
}
fn link_allowed() -> bool {
    let (mut data, mut size) = ([0u8; 64], 64u32);
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
            )
            .as_ptr(),
            wide("VEIL.lnk").as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        ) == 0
    };
    allowed((ok && size > 0).then_some(data[0]))
}
/// Cómo se abre con Windows, si es que se abre.
pub fn way() -> Option<Way> {
    if task_on() == Some(true) {
        return Some(Way::Task);
    }
    let link = Places::real()?.startup;
    (link.exists() && link_allowed()).then_some(Way::Link)
}
/// Lo pone o lo saca. Solo a pedido de la persona.
pub fn set(on: bool) -> std::result::Result<(), String> {
    let p = Places::real().ok_or(tr!("No encontré la carpeta de Inicio"))?;
    if !on {
        drop_task().map_err(|e| e.message())?;
        return setup::gone(fs::remove_file(p.startup)).map_err(|e| e.to_string());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if sid().is_some_and(|who| save(&task(&who, &exe), SAVE).is_ok()) {
        // Con los dos, la segunda vez solo saludaría.
        return setup::gone(fs::remove_file(p.startup)).map_err(|e| e.to_string());
    }
    setup::shortcut(&p.startup, &exe, ARG)
}
/// Al quitar VEIL.
pub fn forget() {
    let _ = drop_task();
}
/// Quien ya lo abría con Windows desde la carpeta de Inicio pasa a la tarea. Si lo había apagado, o
/// el acceso es de otra copia, queda como está.
pub fn modernize() {
    let Some(link) = Places::real().map(|p| p.startup).filter(|p| p.exists()) else {
        return;
    };
    let own = std::env::current_exe().ok();
    let target = crate::shell::target(&link.display().to_string());
    let same = own
        .zip(target)
        .is_some_and(|(a, b)| setup::same(&a, Path::new(&b)));
    if same && link_allowed() && task_on().is_none() {
        let _ = set(true);
    }
}
/// Cuánto tardó en verse, para el diagnóstico.
#[derive(Clone, Copy, Debug)]
pub struct Opened {
    /// Desde que empezó el programa hasta que se vio el dock, en milésimas.
    pub took: u64,
    /// Segundos desde que se entró a Windows, si lo abrió Windows.
    pub after: Option<u64>,
}
static OPENED: OnceLock<Opened> = OnceLock::new();
fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
/// Cuándo se entró a esta sesión.
fn entered() -> Option<u64> {
    unsafe {
        let (mut raw, mut size) = (null_mut(), 0);
        if WTSQuerySessionInformationW(
            null_mut(),
            WTS_CURRENT_SESSION,
            WTSSessionInfo,
            &mut raw,
            &mut size,
        ) == 0
        {
            return None;
        }
        let whole = size as usize >= std::mem::size_of::<WTSINFOW>();
        let at = whole.then(|| std::ptr::read_unaligned(raw.cast::<WTSINFOW>()).LogonTime);
        WTSFreeMemory(raw.cast());
        at.filter(|t| *t > 0).map(|t| t as u64)
    }
}
/// El dock ya está a la vista.
pub fn shown() {
    OPENED.get_or_init(|| unsafe {
        let [mut born, mut a, mut b, mut c, mut now] = [FILETIME::default(); 5];
        GetProcessTimes(GetCurrentProcess(), &mut born, &mut a, &mut b, &mut c);
        GetSystemTimeAsFileTime(&mut now);
        let now = ticks(now);
        let after = std::env::args_os()
            .any(|a| a == ARG)
            .then(entered)
            .flatten();
        Opened {
            took: now.saturating_sub(ticks(born)) / 10_000,
            after: after.map(|t| now.saturating_sub(t) / 10_000_000),
        }
    });
}
pub fn opened() -> Option<Opened> {
    OPENED.get().copied()
}
/// Con COM listo en un hilo propio: no demora la apertura.
pub fn later() {
    std::thread::spawn(|| unsafe {
        let ready = CoInitializeEx(Some(null()), COINIT_MULTITHREADED).is_ok();
        modernize();
        if ready {
            CoUninitialize()
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }
    #[test]
    fn windows_accepts_the_task_without_keeping_it() {
        com();
        /// Windows lee la tarea entera y no la guarda.
        const ONLY_LOOK: i32 = 1;
        let before = task_on();
        let who = sid().unwrap();
        assert!(who.starts_with("S-1-5-") && who.len() > 12, "{who}");
        let exe = Path::new(r"C:\Programas & cosas\<VEIL> ñandú\veil.exe");
        let good = task(&who, exe);
        save(&good, ONLY_LOOK).unwrap();
        // La revisión sirve: una mal escrita no pasa.
        let bad = good.replace("<Priority>4<", "<Priority>40<");
        assert!(save(&bad, ONLY_LOOK).is_err());
        assert_eq!(task_on(), before, "quedó una tarea guardada");
    }
    #[test]
    fn it_waits_for_nothing() {
        let t = task("S-1-5-21-1", Path::new(r"C:\a\veil.exe"));
        for line in [
            "<Priority>4</Priority>",
            "<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>",
            "<DisallowStartIfOnBatteries>false<",
            "<StopIfGoingOnBatteries>false<",
            r"<Command>C:\a\veil.exe</Command>",
            r"<WorkingDirectory>C:\a</WorkingDirectory>",
        ] {
            assert!(t.contains(line), "{line}")
        }
        assert!(!t.contains("<Delay>") && !t.contains("HighestAvailable"));
        // Solo al entrar esta persona, no cualquiera.
        assert_eq!(t.matches("<UserId>S-1-5-21-1</UserId>").count(), 2);
    }
    #[test]
    fn what_was_turned_off_stays_off() {
        // Lo que escribe el Administrador de tareas: 2 y 6, encendido; 3 y 7, apagado.
        let all = [None, Some(2), Some(6), Some(3), Some(7)];
        assert_eq!(all.map(allowed), [true, true, true, false, false]);
    }
    #[test]
    fn the_session_has_a_beginning() {
        let mut now = FILETIME::default();
        unsafe { GetSystemTimeAsFileTime(&mut now) };
        if let Some(t) = entered() {
            assert!(t < ticks(now));
            println!("Sesión: hace {} s", (ticks(now) - t) / 10_000_000)
        }
    }
}
