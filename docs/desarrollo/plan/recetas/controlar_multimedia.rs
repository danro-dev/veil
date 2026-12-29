//! Receta probada: avisos de cambio y control de UNA sesión multimedia elegida por su aplicación.
//! Uso: controlar_multimedia.exe <aplicación>. Sin coincidencia no toca ninguna sesión.
//! Los avisos llegan en hilos de Windows: solo despiertan al hilo propio con `try_send`.
use std::{sync::mpsc::*, time::*};
use windows::{
    core::*,
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
    },
    Win32::System::Com::*,
};
fn state(s: &Session) -> Result<(i32, f64)> {
    let t = s.GetTimelineProperties()?;
    Ok((
        s.GetPlaybackInfo()?.PlaybackStatus()?.0,
        t.Position()?.Duration as f64 / 1e7,
    ))
}
fn main() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let wanted = std::env::args().nth(1).expect("falta la aplicación");
    let manager = Manager::RequestAsync()?.join()?;
    let session = manager.GetSessions()?.into_iter().find(|s| {
        s.SourceAppUserModelId()
            .is_ok_and(|id| id.to_string() == wanted)
    });
    let Some(s) = session else {
        println!("sin sesión de prueba");
        return Ok(());
    };
    let (wake, awake) = sync_channel::<()>(1);
    let (a, b, c) = (wake.clone(), wake.clone(), wake);
    let list = manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        let _ = a.try_send(());
        Ok(())
    }))?;
    let play = s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
        let _ = b.try_send(());
        Ok(())
    }))?;
    let text = s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
        let _ = c.try_send(());
        Ok(())
    }))?;
    println!("inicio {:?}", state(&s)?);
    for name in ["pausa", "reanuda", "posición"] {
        while awake.try_recv().is_ok() {}
        let t = Instant::now();
        let ok = match name {
            "posición" => s.TryChangePlaybackPositionAsync(40_000_000)?.join()?,
            _ => s.TryTogglePlayPauseAsync()?.join()?,
        };
        let told = awake.recv_timeout(Duration::from_millis(1500)).is_ok();
        println!(
            "{name}: aceptada {ok}, aviso {told} en {:?}, queda {:?}",
            t.elapsed(),
            state(&s)?
        );
    }
    s.RemovePlaybackInfoChanged(play)?;
    s.RemoveMediaPropertiesChanged(text)?;
    manager.RemoveSessionsChanged(list)?;
    Ok(())
}
