//! Receta probada: crea una sesión multimedia propia y silenciosa para ensayar el reproductor
//! sin depender de Spotify ni del navegador. Uso: sesion_de_prueba.exe portada.png
//! Características: Media, Media_Core, Media_Playback, Storage_Streams.
use windows::{
    core::h,
    Media::{Core::MediaSource, MediaPlaybackType, Playback::*},
    Storage::Streams::*,
};
fn main() -> windows::core::Result<()> {
    unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
        .ok()?;
    }
    let seconds = std::env::args()
        .nth(2)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(8)
        .clamp(1, 180);
    let n = 8000u32 * (seconds + 4);
    let mut w = vec![];
    w.extend(b"RIFF");
    w.extend((36 + n).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(8000u32.to_le_bytes());
    w.extend(8000u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(8u16.to_le_bytes());
    w.extend(b"data");
    w.extend(n.to_le_bytes());
    w.extend(vec![128u8; n as usize]);
    let mem = InMemoryRandomAccessStream::new()?;
    let d = DataWriter::CreateDataWriter(&mem)?;
    d.WriteBytes(&w)?;
    d.StoreAsync()?.join()?;
    mem.Seek(0)?;
    let png = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let art = InMemoryRandomAccessStream::new()?;
    let d2 = DataWriter::CreateDataWriter(&art)?;
    d2.WriteBytes(&png)?;
    d2.StoreAsync()?.join()?;
    art.Seek(0)?;
    let item = MediaPlaybackItem::Create(&MediaSource::CreateFromStream(&mem, h!("audio/wav"))?)?;
    let p = item.GetDisplayProperties()?;
    p.SetType(MediaPlaybackType::Music)?;
    p.MusicProperties()?.SetTitle(h!("Prueba"))?;
    p.MusicProperties()?.SetArtist(h!("VEIL"))?;
    p.SetThumbnail(&RandomAccessStreamReference::CreateFromStream(&art)?)?;
    item.ApplyDisplayProperties(&p)?;
    let m = MediaPlayer::new()?;
    m.SetSource(&item)?;
    m.SetVolume(0.)?;
    m.Play()?;
    std::thread::sleep(std::time::Duration::from_secs(seconds.into()));
    Ok(())
}
