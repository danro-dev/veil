//! Receta probada el 28/12/2026 en Windows 11 build 26300, sin empaquetar.
//! Lee todas las sesiones multimedia: estado, acciones admitidas, tiempos, textos y portada.
//! Solo lectura. No imprime títulos ni nombres de aplicaciones.
//! Características nuevas de `windows`: Media_Control, Storage_Streams, Foundation_Collections.
//! En windows 0.62 las operaciones asíncronas se esperan con `join()`, no con `get()`.
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
use windows::Storage::Streams::DataReader;
fn main() -> windows::core::Result<()> {
    unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
        .ok()?;
    }
    let t = std::time::Instant::now();
    let m = Manager::RequestAsync()?.join()?;
    println!("gestor en {:?}", t.elapsed());
    let all = m.GetSessions()?;
    println!(
        "sesiones: {}, actual: {}",
        all.Size()?,
        m.GetCurrentSession().is_ok()
    );
    for i in 0..all.Size()? {
        let s = all.GetAt(i)?;
        let info = s.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let line = s.GetTimelineProperties()?;
        println!("estado {:?} play {} pausa {} sig {} ant {} buscar {} aleatorio {} repetir {} fin {} pos {}", info.PlaybackStatus()?.0, c.IsPlayEnabled()?, c.IsPauseEnabled()?, c.IsNextEnabled()?, c.IsPreviousEnabled()?, c.IsPlaybackPositionEnabled()?, c.IsShuffleEnabled()?, c.IsRepeatEnabled()?, line.EndTime()?.Duration, line.Position()?.Duration);
        let p = s.TryGetMediaPropertiesAsync()?.join()?;
        println!(
            "título {} car., artista {} car., álbum {} car., app {} car.",
            p.Title()?.len(),
            p.Artist()?.len(),
            p.AlbumTitle()?.len(),
            s.SourceAppUserModelId()?.len()
        );
        if let Ok(r) = p.Thumbnail() {
            let st = r.OpenReadAsync()?.join()?;
            let n = st.Size()? as u32;
            let d = DataReader::CreateDataReader(&st)?;
            d.LoadAsync(n)?.join()?;
            let mut b = vec![0u8; n as usize];
            d.ReadBytes(&mut b)?;
            println!(
                "portada {n} bytes, tipo {}, cabecera {:02x?}",
                st.ContentType()?,
                &b[..4.min(b.len())]
            );
        } else {
            println!("sin portada")
        }
    }
    Ok(())
}
