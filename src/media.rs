use std::{
    sync::{mpsc::*, Arc, Mutex},
    time::*,
};
use windows::{
    core::Result,
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Source,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::System::Com::*,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
pub const UPDATE: u32 = WM_APP + 2;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Can {
    pub play: bool,
    pub pause: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
    pub shuffle: bool,
    pub repeat: bool,
}
#[derive(Clone)]
pub struct Session {
    pub id: String,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can: Can,
    pub position: f64,
    pub length: f64,
    pub rate: f64,
    pub stamp: Instant,
    pub heard: bool,
    pub cover: Option<Arc<Cover>>,
    retry: Option<Instant>,
    pub since: Instant,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Mix(String, crate::mixer::Change),
    Toggle(String),
    Previous(String),
    Next(String),
    Seek(String, f64),
    Choose(Option<String>),
    Shuffle(String),
    Repeat(String),
}
#[derive(Clone, Default)]
pub struct State {
    pub sessions: Vec<Session>,
    pub volume: Option<(String, crate::mixer::Level)>,
    pub current: Option<String>,
    pub chosen: Option<String>,
}
enum Wake {
    Changed,
    Order(Order),
    Stop,
}
pub struct Player {
    tx: Sender<Wake>,
    state: Arc<Mutex<State>>,
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.tx.send(Wake::Stop);
    }
}
impl Player {
    pub fn start(hwnd: isize) -> Self {
        let (tx, rx) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let player = Self {
            tx: tx.clone(),
            state: state.clone(),
        };
        std::thread::spawn(move || {
            unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
            }
            while run(hwnd, &tx, &rx, &state).is_err() {
                if matches!(
                    rx.recv_timeout(Duration::from_secs(5)),
                    Ok(Wake::Stop) | Err(RecvTimeoutError::Disconnected)
                ) {
                    break;
                }
            }
            unsafe { CoUninitialize() }
        });
        player
    }
    pub fn send(&self, order: Order) {
        if crate::paths::tame() {
            return;
        }
        let _ = self.tx.send(Wake::Order(order));
    }
    pub fn read(&self) -> State {
        self.state.lock().unwrap().clone()
    }
}
fn advance(pos: f64, len: f64, rate: f64, elapsed: f64) -> f64 {
    let dt = if (0.0..=len).contains(&elapsed) {
        elapsed
    } else {
        0.
    };
    (pos + rate * dt).max(0.).min(len.max(0.))
}
impl Session {
    pub fn at(&self, now: Instant) -> f64 {
        advance(
            self.position,
            self.length,
            self.rate,
            now.duration_since(self.stamp)
                .as_secs_f64()
                .min(self.length),
        )
    }
    fn read(s: &Source, id: String, app: String, old: Option<&Session>) -> Result<Self> {
        let info = s.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == Status::Playing;
        let c = info.Controls()?;
        let can = Can {
            play: c.IsPlayEnabled()?,
            pause: c.IsPauseEnabled()?,
            next: c.IsNextEnabled()?,
            previous: c.IsPreviousEnabled()?,
            seek: c.IsPlaybackPositionEnabled()?,
            shuffle: c.IsShuffleEnabled()?,
            repeat: c.IsRepeatEnabled()?,
        };
        let p = s.TryGetMediaPropertiesAsync()?.join()?;
        let title = p.Title()?.to_string();
        let artist = p.Artist()?.to_string();
        let previous = old.filter(|s| s.title == title && s.artist == artist);
        let cover = p.Thumbnail().ok().and_then(|r| {
            art(r, previous.and_then(|s| s.cover.as_ref()))
                .ok()
                .flatten()
        });
        let retry = if cover.is_some() {
            None
        } else if let Some(s) = previous {
            s.retry.filter(|t| *t > Instant::now())
        } else {
            Some(Instant::now() + Duration::from_millis(400))
        };
        let rate = if playing {
            info.PlaybackRate().and_then(|v| v.Value()).unwrap_or(1.)
        } else {
            0.
        };
        let stamp = Instant::now();
        let (position, length) = s
            .GetTimelineProperties()
            .and_then(|l| {
                let len = (l.EndTime()?.Duration as f64 / 1e7).max(0.);
                let pos = l.Position()?.Duration as f64 / 1e7;
                let wall = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs_f64()
                    + 11644473600.;
                let dt = wall - l.LastUpdatedTime()?.UniversalTime as f64 / 1e7;
                Ok((advance(pos, len, rate, dt), len))
            })
            .unwrap_or_default();
        Ok(Self {
            id,
            app,
            title,
            artist,
            cover,
            retry,
            can,
            playing,
            position,
            length,
            rate,
            stamp,
            heard: playing || old.is_some_and(|o| o.heard),
            since: old
                .filter(|o| o.playing == playing)
                .map_or(stamp, |o| o.since),
        })
    }
}
struct Watch {
    source: Source,
    tokens: [Option<i64>; 3],
}
impl Drop for Watch {
    fn drop(&mut self) {
        let [a, b, c] = self.tokens;
        if let Some(t) = a {
            let _ = self.source.RemovePlaybackInfoChanged(t);
        }
        if let Some(t) = b {
            let _ = self.source.RemoveMediaPropertiesChanged(t);
        }
        if let Some(t) = c {
            let _ = self.source.RemoveTimelinePropertiesChanged(t);
        }
    }
}
macro_rules! notify {
    ($tx:expr) => {{
        let tx = $tx.clone();
        TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Wake::Changed);
            Ok(())
        })
    }};
}
impl Watch {
    fn new(source: Source, tx: &Sender<Wake>) -> Self {
        let tokens = [
            source.PlaybackInfoChanged(&notify!(tx)).ok(),
            source.MediaPropertiesChanged(&notify!(tx)).ok(),
            source.TimelinePropertiesChanged(&notify!(tx)).ok(),
        ];
        Self { source, tokens }
    }
    fn control(&self, order: &Order) -> Result<bool> {
        let s = &self.source;
        match order {
            Order::Toggle(_) => {
                if s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing {
                    s.TryPauseAsync()?.join()
                } else {
                    s.TryPlayAsync()?.join()
                }
            }
            Order::Next(_) => s.TrySkipNextAsync()?.join(),
            Order::Previous(_) => s.TrySkipPreviousAsync()?.join(),
            Order::Seek(_, v) => s.TryChangePlaybackPositionAsync((v * 1e7) as i64)?.join(),
            Order::Shuffle(_) => s
                .TryChangeShuffleActiveAsync(!s.GetPlaybackInfo()?.IsShuffleActive()?.Value()?)?
                .join(),
            Order::Repeat(_) => {
                let mode = s.GetPlaybackInfo()?.AutoRepeatMode()?.Value()?;
                s.TryChangeAutoRepeatModeAsync(windows::Media::MediaPlaybackAutoRepeatMode(
                    (mode.0 + 1) % 3,
                ))?
                .join()
            }
            Order::Mix(..) | Order::Choose(_) => Ok(false),
        }
    }
}
fn run(hwnd: isize, tx: &Sender<Wake>, rx: &Receiver<Wake>, shared: &Mutex<State>) -> Result<()> {
    let manager = Manager::RequestAsync()?.join()?;
    let list = manager.SessionsChanged(&notify!(tx)).ok();
    let cur = manager.CurrentSessionChanged(&notify!(tx)).ok();
    let mut state = State::default();
    let mut watches: Vec<(String, Watch)> = vec![];
    loop {
        if let Ok(all) = manager.GetSessions() {
            let mut counts = std::collections::HashMap::new();
            let mut sessions = vec![];
            let mut next = vec![];
            let current = manager
                .GetCurrentSession()
                .and_then(|s| s.SourceAppUserModelId())
                .ok()
                .map(|s| s.to_string());
            state.current = None;
            for source in all {
                let Ok(name) = source.SourceAppUserModelId() else {
                    continue;
                };
                let app = name.to_string();
                let n = counts.entry(app.clone()).or_insert(0);
                let id = format!("{app}#{n}");
                *n += 1;
                let watch = Watch::new(source, tx);
                let old = state.sessions.iter().find(|o| o.id == id);
                if let Ok(session) = Session::read(&watch.source, id.clone(), app, old) {
                    if state.current.is_none() && Some(&session.app) == current.as_ref() {
                        state.current = Some(id.clone())
                    }
                    sessions.push(session);
                }
                next.push((id, watch));
            }
            watches = next;
            if state
                .chosen
                .as_ref()
                .is_some_and(|id| !watches.iter().any(|(k, _)| k == id))
            {
                state.chosen = None;
            }
            let update = !sessions.is_empty() || !state.sessions.is_empty();
            state.sessions = sessions;
            if update {
                *shared.lock().unwrap() = state.clone();
                if hwnd != 0 {
                    unsafe {
                        PostMessageW(hwnd as _, UPDATE, 0, 0);
                    }
                }
            }
        }
        let wait = if watches.is_empty() { 60 } else { 5 };
        let first = rx
            .recv_timeout(
                state
                    .sessions
                    .iter()
                    .filter_map(|s| s.retry)
                    .min()
                    .map_or(Duration::from_secs(wait), |t| {
                        t.saturating_duration_since(Instant::now())
                    }),
            )
            .ok();
        for event in first.into_iter().chain(rx.try_iter()) {
            match event {
                Wake::Stop => {
                    if let Some(t) = list {
                        let _ = manager.RemoveSessionsChanged(t);
                    }
                    if let Some(t) = cur {
                        let _ = manager.RemoveCurrentSessionChanged(t);
                    }
                    return Ok(());
                }
                Wake::Changed => {}
                Wake::Order(Order::Mix(app, change)) => {
                    state.volume = crate::mixer::adjust(&app, change)
                        .ok()
                        .flatten()
                        .map(|v| (app, v));
                }
                Wake::Order(Order::Choose(id)) => state.chosen = id,
                Wake::Order(ref order) => {
                    let id = match order {
                        Order::Toggle(s)
                        | Order::Next(s)
                        | Order::Previous(s)
                        | Order::Seek(s, _)
                        | Order::Shuffle(s)
                        | Order::Repeat(s) => s,
                        _ => continue,
                    };
                    if let Some((_, watch)) = watches.iter().find(|(key, _)| key == id) {
                        let _ = watch.control(order);
                    }
                }
            }
        }
    }
}
#[test]
fn time_bounds() {
    assert_eq!(advance(2., 8., 0., 3.), 2.);
    assert_eq!(advance(2., 8., 1.5, 3.), 6.5);
    assert_eq!(advance(7., 8., 1., 3.), 8.);
    for dt in [-1., 9., f64::NAN] {
        assert_eq!(advance(2., 8., 1., dt), 2.);
    }
}

#[test]
#[ignore = "Requiere el ejemplo silencioso compilado y Windows interactivo"]
fn silent_events() {
    crate::draw::init();
    let player = Player::start(0);
    std::thread::sleep(Duration::from_millis(500));
    let wait = |playing: Option<bool>| {
        let start = Instant::now();
        loop {
            let found = player.read().sessions.into_iter().find(|s| {
                s.title == "Prueba"
                    && s.artist == "VEIL"
                    && s.app.to_lowercase().contains("sesion_de_prueba")
            });
            if found.as_ref().map(|s| s.playing) == playing {
                println!("{playing:?} {:?}", start.elapsed());
                return found;
            }
            assert!(start.elapsed() < Duration::from_secs(4));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    assert!(!player
        .read()
        .sessions
        .iter()
        .any(|s| s.app.to_lowercase().contains("sesion_de_prueba")));
    let mut child = std::process::Command::new("target/debug/examples/sesion_de_prueba.exe")
        .arg("Media.preview.png")
        .spawn()
        .unwrap();
    let session = wait(Some(true)).unwrap();
    assert!(session.cover.is_some());
    player.send(Order::Mix(session.app.clone(), crate::mixer::Change::Read));
    std::thread::sleep(Duration::from_millis(200));
    let (_, original) = player.read().volume.unwrap();
    let (path, id) = crate::shell::identity(child.id()).unwrap();
    assert!(path.ends_with("sesion_de_prueba.exe"));
    let key = id.unwrap_or(path);
    let target = if original.value > 2 {
        original.value - 2
    } else {
        original.value + 2
    };
    player.send(Order::Mix(key.clone(), crate::mixer::Change::Set(target)));
    std::thread::sleep(Duration::from_millis(180));
    let changed = player.read().volume;
    player.send(Order::Mix(key, crate::mixer::Change::Set(original.value)));
    std::thread::sleep(Duration::from_millis(180));
    assert_eq!(player.read().volume.unwrap().1, original);
    assert_eq!(changed.unwrap().1.value, target);
    player.send(Order::Toggle(session.id.clone()));
    wait(Some(false));
    player.send(Order::Toggle(session.id));
    wait(Some(true));
    child.kill().unwrap();
    child.wait().unwrap();
    wait(None);
}

impl State {
    pub fn select(&self, c: &crate::Config) -> Option<&Session> {
        let available = self.sessions.iter().filter(|s| {
            !c.media_ignore
                .iter()
                .any(|app| app.eq_ignore_ascii_case(&s.app))
        });
        available
            .clone()
            .find(|s| Some(&s.id) == self.chosen.as_ref())
            .or_else(|| {
                available
                    .clone()
                    .filter(|s| s.playing)
                    .max_by_key(|s| s.since)
            })
            .or_else(|| {
                available
                    .clone()
                    .find(|s| Some(&s.id) == self.current.as_ref())
            })
            .or_else(|| available.max_by_key(|s| s.since))
    }
}
pub fn shown(mode: &str, s: Option<&Session>, now: Instant, rest: u8) -> bool {
    match mode {
        "always" => true,
        "auto" => s.is_some_and(|s| {
            s.playing
                || s.heard && now.duration_since(s.since) < Duration::from_secs(60 * rest as u64)
        }),
        _ => false,
    }
}
pub fn sample() -> Session {
    Session {
        id: "demo#0".into(),
        app: "Demo".into(),
        title: tr!("Una tarde").into(),
        artist: "VEIL".into(),
        playing: true,
        heard: true,
        cover: None,
        retry: None,
        position: 45.,
        length: 180.,
        rate: 1.,
        stamp: Instant::now(),
        since: Instant::now(),
        can: Can {
            play: true,
            pause: true,
            next: true,
            previous: true,
            seek: true,
            shuffle: true,
            repeat: true,
        },
    }
}
#[test]
fn visibility() {
    let mut s = sample();
    let now = s.since;
    for (mode, empty, playing, paused) in [
        ("auto", false, true, true),
        ("always", true, true, true),
        ("never", false, false, false),
    ] {
        assert_eq!(shown(mode, None, now, 5), empty);
        s.playing = true;
        assert_eq!(shown(mode, Some(&s), now, 5), playing);
        s.playing = false;
        assert_eq!(shown(mode, Some(&s), now, 5), paused);
        assert_eq!(
            shown(mode, Some(&s), now + Duration::from_secs(300), 5),
            empty
        );
    }
    s.heard = false;
    assert!(!shown("auto", Some(&s), now, 5));
}

pub struct Cover {
    pub key: u64,
    pub pixels: Vec<u8>,
    pub color: Option<u32>,
}
fn art(
    r: windows::Storage::Streams::IRandomAccessStreamReference,
    old: Option<&Arc<Cover>>,
) -> Result<Option<Arc<Cover>>> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let st = r.OpenReadAsync()?.join()?;
    let size = st.Size()?;
    if !(1..=4194304).contains(&size) {
        return Ok(None);
    }
    let d = windows::Storage::Streams::DataReader::CreateDataReader(&st)?;
    if d.LoadAsync(size as u32)?.join()? as u64 != size {
        return Ok(None);
    }
    let mut bytes = vec![0; size as usize];
    d.ReadBytes(&mut bytes)?;
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    let key = hash.finish();
    if let Some(c) = old.filter(|c| c.key == key) {
        return Ok(Some(c.clone()));
    }
    Ok(crate::draw::decode(&bytes, 256)
        .map(|(pixels, color)| Arc::new(Cover { key, pixels, color })))
}

#[test]
fn selection_priority() {
    let mut c = crate::Config::parse(include_str!("../config.example.toml")).unwrap();
    let a = sample();
    let mut b = a.clone();
    b.id = "segundo".into();
    b.app = "Segundo".into();
    b.since += Duration::from_secs(1);
    let mut state = State {
        sessions: vec![a.clone(), b.clone()],
        current: Some(a.id.clone()),
        chosen: None,
        ..Default::default()
    };
    assert_eq!(state.select(&c).unwrap().id, b.id);
    state.chosen = Some(a.id.clone());
    assert_eq!(state.select(&c).unwrap().id, a.id);
    c.media_ignore.push("DEMO".into());
    assert_eq!(state.select(&c).unwrap().id, b.id);
    state.chosen = None;
    c.media_ignore.clear();
    for s in &mut state.sessions {
        s.playing = false
    }
    assert_eq!(state.select(&c).unwrap().id, a.id);
}
