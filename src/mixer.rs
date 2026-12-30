use std::{
    collections::HashMap,
    ptr::null,
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, Result},
    Win32::{
        Media::Audio::{Endpoints::IAudioMeterInformation, *},
        System::Com::*,
    },
};
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    Read,
    Set(u8),
    Step(i32),
    Mute,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub value: u8,
    pub muted: bool,
}

fn group<T>(items: impl Iterator<Item = (String, Option<String>, T)>) -> HashMap<String, Vec<T>> {
    let mut groups = HashMap::new();
    for (path, app, item) in items {
        groups
            .entry(app.unwrap_or(path).to_lowercase())
            .or_insert_with(Vec::new)
            .push(item);
    }
    groups
}
pub fn adjust(app: &str, change: Change) -> Result<Option<Level>> {
    unsafe {
        let devices: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
        let manager: IAudioSessionManager2 = devices
            .GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)?;
        let all = manager.GetSessionEnumerator()?;
        let groups = group((0..all.GetCount()?).filter_map(|i| {
            let ctl = all.GetSession(i).ok()?;
            let pid = ctl
                .cast::<IAudioSessionControl2>()
                .ok()?
                .GetProcessId()
                .ok()?;
            let (path, id) = crate::shell::identity(pid)?;
            Some((path, id, ctl.cast::<ISimpleAudioVolume>().ok()?))
        }));
        let key = app.to_lowercase();
        let mut matches = groups.iter().filter(|(name, _)| {
            **name == key
                || std::path::Path::new(name)
                    .file_name()
                    .is_some_and(|v| v.to_string_lossy() == key)
        });
        let Some((_, controls)) = matches.next() else {
            return Ok(None);
        };
        if matches.next().is_some() {
            return Ok(None);
        }
        let head = &controls[0];
        let value = (head.GetMasterVolume()? * 100.).round() as u8;
        let muted = head.GetMute()?.as_bool();
        for v in controls {
            match change {
                Change::Read => break,
                Change::Mute => v.SetMute(!muted, null())?,
                Change::Set(n) => v.SetMasterVolume(n.min(100) as f32 / 100., null())?,
                Change::Step(n) => {
                    v.SetMasterVolume((value as i32 + n).clamp(0, 100) as f32 / 100., null())?
                }
            }
        }
        Ok(Some(Level {
            value: (head.GetMasterVolume()? * 100.).round() as u8,
            muted: head.GetMute()?.as_bool(),
        }))
    }
}
/// Una aplicación con sonido.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Paquete o ruta completa, en minúsculas. La de Windows va vacía.
    pub key: String,
    pub path: String,
    pub level: Level,
    /// Lo que suena ahora, de 0 a 24.
    pub peak: u8,
}
/// Escalones del medidor: menos cambios para dibujar.
pub const STEPS: f32 = 24.;
/// Sube enseguida y baja de a poco, como un medidor de aguja.
fn fall(old: f32, new: f32) -> f32 {
    new.max(old * 0.82)
}
struct Voice {
    path: String,
    controls: Vec<(ISimpleAudioVolume, Option<IAudioMeterInformation>)>,
    peak: f32,
}
unsafe fn voices(old: &HashMap<String, Voice>) -> Result<HashMap<String, Voice>> {
    let devices: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
    let manager: IAudioSessionManager2 = devices
        .GetDefaultAudioEndpoint(eRender, eMultimedia)?
        .Activate(CLSCTX_ALL, None)?;
    let all = manager.GetSessionEnumerator()?;
    let mut out: HashMap<String, Voice> = HashMap::new();
    for i in 0..all.GetCount()? {
        let Ok(session) = all.GetSession(i) else {
            continue;
        };
        if session.GetState()? == AudioSessionStateExpired {
            continue;
        }
        let own: IAudioSessionControl2 = session.cast()?;
        let system = own.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
        let (path, id) = if system {
            (String::new(), None)
        } else {
            let pid = own.GetProcessId().unwrap_or(0);
            match crate::shell::identity(pid) {
                Some(v) => v,
                None => continue,
            }
        };
        let key = id.unwrap_or_else(|| path.clone()).to_lowercase();
        let peak = old.get(&key).map_or(0., |v| v.peak);
        let voice = out.entry(key).or_insert_with(|| Voice {
            path,
            controls: vec![],
            peak,
        });
        voice.controls.push((session.cast()?, session.cast().ok()))
    }
    Ok(out)
}
impl Voice {
    unsafe fn change(&self, change: Change) -> Result<()> {
        let Some((head, _)) = self.controls.first() else {
            return Ok(());
        };
        let (value, muted) = (head.GetMasterVolume()?, head.GetMute()?.as_bool());
        for (v, _) in &self.controls {
            let to = match change {
                Change::Read => return Ok(()),
                Change::Mute => {
                    v.SetMute(!muted, null())?;
                    continue;
                }
                Change::Set(n) => n.min(100) as f32 / 100.,
                Change::Step(n) => (value + n as f32 / 100.).clamp(0., 1.),
            };
            v.SetMasterVolume(to, null())?
        }
        Ok(())
    }
    unsafe fn row(&mut self, key: &str) -> Option<Row> {
        let peaks = self.controls.iter().filter_map(|c| c.1.as_ref());
        let now = peaks
            .filter_map(|m| m.GetPeakValue().ok())
            .fold(0., f32::max);
        self.peak = fall(self.peak, now);
        let head = &self.controls.first()?.0;
        Some(Row {
            key: key.into(),
            path: self.path.clone(),
            level: Level {
                value: (head.GetMasterVolume().ok()? * 100.).round() as u8,
                muted: head.GetMute().ok()?.as_bool(),
            },
            peak: (self.peak * STEPS).round() as u8,
        })
    }
}
/// El mezclador con su página abierta. Al soltarlo deja de medir.
pub struct Watch {
    orders: Sender<(String, Change)>,
    rows: Arc<Mutex<Vec<Row>>>,
}
impl Watch {
    pub fn new(dock: isize) -> Self {
        let (orders, work) = channel();
        let rows = Arc::new(Mutex::new(vec![]));
        let out = rows.clone();
        std::thread::spawn(move || unsafe {
            let ready = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            Self::run(&work, &out, dock);
            if ready {
                CoUninitialize()
            }
        });
        Self { orders, rows }
    }
    unsafe fn run(work: &Receiver<(String, Change)>, out: &Mutex<Vec<Row>>, dock: isize) {
        let mut all = HashMap::new();
        let mut read: Option<Instant> = None;
        loop {
            if read.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
                all = voices(&all).unwrap_or_default();
                read = Some(Instant::now())
            }
            let mut rows: Vec<_> = all.iter_mut().filter_map(|(k, v)| v.row(k)).collect();
            rows.sort_by(|a, b| {
                let name = |r: &Row| crate::shell::stem(&r.path).to_lowercase();
                name(a).cmp(&name(b)).then(a.key.cmp(&b.key))
            });
            let mut last = out.lock().unwrap_or_else(|e| e.into_inner());
            if *last != rows {
                *last = rows;
                drop(last);
                crate::events::ready(dock)
            } else {
                drop(last)
            }
            match work.recv_timeout(Duration::from_millis(66)) {
                Ok((key, change)) => {
                    for (key, change) in std::iter::once((key, change)).chain(work.try_iter()) {
                        if let Some(v) = all.get(&key) {
                            let _ = v.change(change);
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
    pub fn send(&self, key: &str, change: Change) {
        if crate::paths::tame() {
            return;
        }
        let _ = self.orders.send((key.into(), change));
    }
    pub fn rows(&self) -> Vec<Row> {
        self.rows.lock().map(|r| r.clone()).unwrap_or_default()
    }
}
#[test]
fn the_needle_falls_slowly() {
    assert_eq!(fall(0.2, 0.9), 0.9);
    let mut v = 1.;
    for _ in 0..20 {
        v = fall(v, 0.)
    }
    assert!(v > 0. && v < 0.05);
}
#[test]
fn groups_by_package_or_full_path() {
    let groups = group(
        [
            ("A.exe", None),
            ("a.exe", None),
            ("A.exe", Some("Group")),
            ("B.exe", Some("group")),
        ]
        .into_iter()
        .map(|(p, a)| (p.into(), a.map(str::to_owned), ())),
    );
    assert_eq!(groups.len(), 2);
    assert_eq!(groups["group"].len(), 2);
    assert_eq!(groups["a.exe"].len(), 2);
}
