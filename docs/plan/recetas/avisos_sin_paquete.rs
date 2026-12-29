//! ¿Sirve UserNotificationListener sin paquete? No imprime cantidad ni contenido.
use std::time::Instant;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{Management::*, NotificationKinds};
use windows::Win32::System::Com::*;
fn main() -> windows::core::Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let l = UserNotificationListener::Current()?;
    println!("acceso: {:?} (1 = permitido)", l.GetAccessStatus()?);
    let t = Instant::now();
    match l.GetNotificationsAsync(NotificationKinds::Toast)?.join() {
        Ok(v) => println!("lectura: ok, lista accesible={} en {:?}", v.Size().is_ok(), t.elapsed()),
        Err(e) => println!("lectura: {e}"),
    }
    match l.NotificationChanged(&TypedEventHandler::new(|_, _| Ok(()))) {
        Ok(k) => { println!("aviso de cambios: suscrito"); l.RemoveNotificationChanged(k)?; }
        Err(e) => println!("aviso de cambios: {e}"),
    }
    Ok(())
}
