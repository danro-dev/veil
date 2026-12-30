//! Videos de fondo sin navegador. Los decodifica la placa con el reproductor de Windows y los
//! muestra la composición: VEIL no toca un solo píxel, y un decodificador sirve a todas las pantallas.
use crate::{
    blur::{self, Studio},
    create, desk, exit, films,
    job::Job,
    playlist::{same, Fault, Playlist},
    say, Args, Place, END, LINE,
};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    io::BufRead,
    path::Path,
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, Result, HSTRING},
    Foundation::{Size, TimeSpan, TypedEventHandler},
    Media::{
        Core::{MediaDecoderStatus, MediaSource},
        Playback::*,
    },
    Storage::StorageFile,
    Win32::{
        Foundation::*,
        System::{
            Com::{CoInitializeEx, COINIT_MULTITHREADED},
            WinRT::{Composition::ICompositorDesktopInterop, *},
        },
        UI::WindowsAndMessaging::*,
    },
    UI::{
        Color,
        Composition::{
            CompositionBrush, CompositionEffectBrush, CompositionStretch, CompositionSurfaceBrush,
            Compositor, ContainerVisual, Desktop::DesktopWindowTarget, SpriteVisual, Visual,
        },
    },
};
use windows_numerics::Vector2;

/// Algo que pasó en el reproductor, que avisa desde sus propios hilos.
const NEWS: u32 = WM_APP + 4;
/// Temporizadores. Fuera de un cambio de video solo corre el primero.
const BEAT: usize = 1;
const FAREWELL: usize = 2;
const START: usize = 3;
const FIRST: usize = 4;
const TURN: usize = 5;
const FADED: usize = 6;

const PULSE: Duration = Duration::from_secs(4);
/// Fundido entre dos videos, y al llegar o irse.
const FADE: Duration = Duration::from_millis(700);
const LEAVE: Duration = Duration::from_millis(220);
/// Con «al terminar», cuánto antes del final se abre el que sigue.
const LEAD: f64 = 2.5;
/// La repetición de Windows se detiene unos 80 ms en cada vuelta. Dar la vuelta con otra copia ya
/// abierta, desde esta duración, está apagado: con el equipo ocupado la copia entraba hasta 1,9 s
/// corrida y el doble de memoria no lo vale. Para retomarlo, bajar esto a 5 y medir.
const SHORT: f64 = f64::INFINITY;
/// Lo que la copia arranca antes del final.
const HEAD: f64 = 0.06;
/// Lo que se espera el primer cuadro antes de dar el archivo por roto.
const PATIENCE: Duration = Duration::from_secs(15);
/// Veces por minuto que se rearma un reproductor que se cortó.
const RESCUES: usize = 3;
const WHOLE: Vector2 = Vector2 { X: 1., Y: 1. };

enum News {
    Opened,
    Ended,
    Failed(u32),
    /// Lo que hay en las carpetas de la tanda.
    Files(Vec<String>),
}
type Note = (u32, News);

struct View {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    /// Oscurecido, siempre encima de todo.
    shade: SpriteVisual,
}
impl View {
    fn size(&self) -> [f64; 2] {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        [r.right.max(1) as f64, r.bottom.max(1) as f64]
    }
}
/// Un video abierto: su reproductor y cómo se ve en cada pantalla.
struct Deck {
    id: u32,
    file: String,
    player: MediaPlayer,
    item: Arc<Mutex<Option<MediaPlaybackItem>>>,
    surface: Option<MediaPlayerSurface>,
    brush: Option<CompositionSurfaceBrush>,
    /// El mismo pincel, desenfocado.
    soft: Option<CompositionEffectBrush>,
    faces: Vec<(ContainerVisual, SpriteVisual)>,
    size: [f64; 2],
    length: f64,
    /// Dónde empieza y desde cuándo se espera su primer cuadro.
    from: f64,
    asked: Instant,
    ready: bool,
    ended: bool,
    /// Aparece cuando al anterior le falte esto. Sin nada, apenas esté listo.
    hold: Option<f64>,
    /// La misma película, abierta otra vez para dar la vuelta sin corte.
    echo: bool,
    /// Ya no se le abre otra copia: la vuelta la da Windows.
    plain: bool,
    /// Posición en la última vuelta del vigilante.
    last: f64,
}
impl Deck {
    fn at(&self) -> f64 {
        let now = self.player.PlaybackSession().and_then(|s| s.Position());
        now.map_or(self.last, seconds)
    }
    fn go(&self, on: bool) {
        let _ = if on {
            self.player.Play()
        } else {
            self.player.Pause()
        };
    }
    fn seek(&self, to: f64) {
        if let Ok(s) = self.player.PlaybackSession() {
            let _ = s.SetPosition(TimeSpan {
                Duration: (to * 1e7) as i64,
            });
        }
    }
    /// Lo saca de la pantalla y lo cierra. Cerrar espera al decodificador: va en otro hilo.
    fn close(self) {
        for (root, picture) in &self.faces {
            let _ = picture.SetBrush(None::<&CompositionBrush>);
            if let Ok(all) = root.Parent().and_then(|p| p.Children()) {
                let _ = all.Remove(root);
            }
        }
        if let Some(s) = &self.surface {
            let _ = s.Close();
        }
        let (player, item) = (self.player, self.item);
        std::thread::spawn(move || {
            let _ = player.Pause();
            let _ = player.SetSource(None::<&IMediaPlaybackSource>);
            if let Some(source) = item.lock().ok().and_then(|mut i| i.take()?.Source().ok()) {
                let _ = source.Close();
            }
            let _ = player.Close();
        });
    }
}
fn seconds(t: TimeSpan) -> f64 {
    t.Duration as f64 / 1e7
}
/// Tamaño al que conviene decodificar: lo que pide la pantalla más grande, nunca más que el video.
fn drawn(video: [f64; 2], views: &[[f64; 2]], cover: bool) -> [f64; 2] {
    let scale = |v: &[f64; 2]| {
        let (x, y) = (v[0] / video[0], v[1] / video[1]);
        if cover {
            x.max(y)
        } else {
            x.min(y)
        }
    };
    let k = views.iter().map(scale).fold(0., f64::max).min(1.);
    video.map(|v| ((v * k / 2.).ceil() * 2.).max(2.))
}
/// Lo que eligió la persona.
struct Wish {
    file: String,
    /// Carpetas enteras. Sin ninguna, solo ese archivo.
    folders: Vec<String>,
    shuffled: bool,
    /// Cuánto dura cada uno. Sin nada, hasta que termina.
    each: Option<Duration>,
    minutes: f64,
    cover: bool,
    dim: f32,
    blur: f32,
    volume: f64,
}
struct Theater {
    quiet: bool,
    place: Place,
    compositor: Compositor,
    studio: Option<Studio>,
    views: Vec<View>,
    wish: Wish,
    list: Playlist,
    now: Option<Deck>,
    /// El que se está abriendo, invisible todavía.
    next: Option<Deck>,
    /// El que se está yendo.
    old: Option<Deck>,
    paused: Vec<bool>,
    /// Dónde había quedado antes de cerrarse.
    mark: Option<(String, f64)>,
    /// Tiempo a la vista del actual, para el cambio cada tantos minutos.
    seen: Duration,
    since: Option<Instant>,
    stuck: u8,
    rescues: Vec<Instant>,
    told: bool,
    turn: u32,
    /// Búsqueda en las carpetas que todavía no contestó.
    asked: Option<u32>,
    lines: Receiver<String>,
    send: Sender<Note>,
    news: Receiver<Note>,
}
thread_local! {static THEATER: RefCell<Option<Theater>> = const { RefCell::new(None) };}

impl Theater {
    fn owner(&self) -> HWND {
        self.views[0].hwnd
    }
    fn timer(&self, id: usize, after: Duration) {
        unsafe {
            SetTimer(Some(self.owner()), id, after.as_millis() as u32, None);
        }
    }
    fn stop(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.owner()), id);
        }
    }
    fn resting(&self) -> bool {
        self.paused.iter().all(|p| *p)
    }

    /// Un mensaje de veil.exe.
    fn line(&mut self, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else {
            return;
        };
        match v["kind"].as_str().unwrap_or("") {
            "cerrar" => self.farewell(),
            "pausa" => {
                let on = v["si"].as_bool().unwrap_or(false);
                let n = v["zona"].as_u64().map(|n| n as usize);
                let before = self.resting();
                for (i, p) in self.paused.iter_mut().enumerate() {
                    if n.is_none_or(|n| n == i) {
                        *p = on
                    }
                }
                if self.resting() != before {
                    self.rest(!before)
                }
            }
            "opcion" => self.option(v["id"].as_str().unwrap_or(""), &v["value"]),
            "carpetas" => {
                let list = v["rutas"].as_array().into_iter().flatten();
                let list = list.filter_map(|f| f.as_str().map(str::to_owned));
                self.wish.folders = list.take(40).collect();
                self.soon()
            }
            "seguir" => {
                let file = v["archivo"].as_str().unwrap_or("").to_owned();
                self.mark = Some((file, v["segundo"].as_f64().unwrap_or(0.)))
            }
            "siguiente" => self.advance(None),
            "avance" => self.tell_place(),
            _ => {}
        }
    }
    fn option(&mut self, id: &str, v: &Value) {
        let n = v.as_f64().unwrap_or(0.);
        let w = &mut self.wish;
        match id {
            "archivo" => {
                w.file = v.as_str().unwrap_or("").to_owned();
                self.soon()
            }
            "azar" => {
                w.shuffled = v.as_bool().unwrap_or(false);
                self.soon()
            }
            "cambio" => {
                let after = Duration::from_secs_f64(w.minutes.clamp(1., 240.) * 60.);
                w.each = (v.as_str() != Some("fin")).then_some(after);
                self.arrange()
            }
            "minutos" => {
                w.minutes = n;
                let after = Duration::from_secs_f64(n.clamp(1., 240.) * 60.);
                w.each = w.each.map(|_| after);
                self.arrange()
            }
            "ajuste" => {
                w.cover = v.as_str() != Some("contain");
                self.fit()
            }
            "sombra" => {
                w.dim = (n / 100.).clamp(0., 0.95) as f32;
                self.shade()
            }
            "desenfoque" => {
                w.blur = (n / 100.).clamp(0., 1.) as f32;
                self.soften()
            }
            "volumen" => {
                w.volume = (n / 100.).clamp(0., 1.);
                let volume = w.volume;
                for d in self.now.iter().chain(&self.next) {
                    let _ = sound(d, volume);
                }
            }
            _ => {}
        }
    }
    /// Lo elegido puede llegar en varios mensajes seguidos: se atiende todo junto.
    fn soon(&self) {
        self.timer(START, Duration::from_millis(50))
    }
    fn settle(&mut self) {
        self.stop(START);
        if self.wish.folders.is_empty() {
            let one = Some(self.wish.file.clone()).filter(|f| !f.is_empty());
            return self.play(one.into_iter().collect());
        }
        self.search()
    }
    /// Recorrer las carpetas puede tardar: va en otro hilo.
    fn search(&mut self) {
        self.turn += 1;
        self.asked = Some(self.turn);
        let (id, folders, tell) = (self.turn, self.wish.folders.clone(), self.teller());
        std::thread::spawn(move || tell((id, News::Files(films::videos(&folders)))));
    }
    fn teller(&self) -> impl Fn(Note) + Clone + Send + 'static {
        let (owner, send) = (self.owner().0 as isize, self.send.clone());
        move |note| {
            let _ = send.send(note);
            unsafe {
                let _ = PostMessageW(Some(HWND(owner as *mut _)), NEWS, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Pone esta tanda. Lo que ya se ve sigue, si está en ella.
    fn play(&mut self, files: Vec<String>) {
        let w = &self.wish;
        if files.is_empty() && !w.folders.is_empty() {
            return nothing(0);
        }
        let shown = self.now.as_ref().map(|d| d.file.clone());
        let keep = shown
            .clone()
            .or_else(|| self.mark.as_ref().map(|m| m.0.clone()));
        let kept = self.list.set(files, w.shuffled, keep.as_deref());
        if self.list.len() == 0 {
            self.stop(TURN);
            let all = [self.next.take(), self.now.take(), self.old.take()];
            all.into_iter().flatten().for_each(Deck::close);
            return say(json!({"kind": "vacio"}));
        }
        if let Some(d) = self.next.take() {
            d.close()
        }
        if kept && shown.is_some() {
            // Lo que se ve sigue en la tanda: no se interrumpe.
            self.tell();
            return self.arrange();
        }
        let from = self
            .mark
            .take()
            .filter(|_| kept)
            .map_or(0., |(_, second)| second);
        if let Some(file) = self.list.now().map(str::to_owned) {
            self.open(file, from, None)
        }
    }
    /// Abre un video sin mostrarlo. Lo que tarda, buscarlo en el disco y leerlo, va en otro hilo.
    fn open(&mut self, file: String, from: f64, hold: Option<f64>) {
        for d in [self.next.take(), self.old.take()].into_iter().flatten() {
            d.close()
        }
        self.turn += 1;
        let id = self.turn;
        let post = self.teller();
        let tell = move |news| post((id, news));
        let player = (|| -> Result<MediaPlayer> {
            let p = MediaPlayer::new()?;
            // Sin esto Windows lo anuncia como música y VEIL mostraría su propio fondo en la barra.
            p.CommandManager()?.SetIsEnabled(false)?;
            p.SetAutoPlay(false)?;
            p.SetIsMuted(self.wish.volume <= 0.)?;
            p.SetVolume(self.wish.volume)?;
            let say = tell.clone();
            p.MediaOpened(&TypedEventHandler::new(move |_, _| {
                say(News::Opened);
                Ok(())
            }))?;
            let say = tell.clone();
            p.MediaEnded(&TypedEventHandler::new(move |_, _| {
                say(News::Ended);
                Ok(())
            }))?;
            let say = tell.clone();
            p.MediaFailed(&TypedEventHandler::new(
                move |_, a: windows::core::Ref<MediaPlayerFailedEventArgs>| {
                    let code = a.as_ref().and_then(|a| a.ExtendedErrorCode().ok());
                    let kind = a.as_ref().and_then(|a| a.Error().ok());
                    let code = code.map_or(0, |c| c.0 as u32);
                    say(News::Failed(match kind {
                        // «Formato no admitido» sin más detalle: falta el códec.
                        Some(MediaPlayerError::SourceNotSupported) if code == 0 => 0xc00d_5212,
                        _ => code,
                    }));
                    Ok(())
                },
            ))?;
            Ok(p)
        })();
        let player = match player {
            Ok(p) => p,
            // Las ediciones N de Windows vienen sin los componentes multimedia.
            Err(_) => {
                say(json!({"kind": "sin-reproductor"}));
                std::process::exit(exit::NO_PLAYER)
            }
        };
        let item = Arc::new(Mutex::new(None));
        let (own, keep, path) = (player.clone(), item.clone(), file.clone());
        std::thread::spawn(move || {
            let made = (|| -> Result<()> {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let path = HSTRING::from(Path::new(&path).as_os_str());
                let file = StorageFile::GetFileFromPathAsync(&path)?.join()?;
                let made = MediaPlaybackItem::Create(&MediaSource::CreateFromStorageFile(&file)?)?;
                if let Ok(mut keep) = keep.lock() {
                    *keep = Some(made.clone())
                }
                own.SetSource(&made)
            })();
            if let Err(e) = made {
                tell(News::Failed(e.code().0 as u32))
            }
        });
        self.next = Some(Deck {
            id,
            file,
            player,
            item,
            surface: None,
            brush: None,
            soft: None,
            faces: vec![],
            size: [0.; 2],
            length: 0.,
            from,
            asked: Instant::now(),
            ready: false,
            ended: false,
            hold,
            echo: false,
            plain: false,
            last: 0.,
        });
        self.timer(FIRST, Duration::from_millis(33))
    }
    fn hear(&mut self) {
        while let Ok((id, news)) = self.news.try_recv() {
            let on = |d: &Option<Deck>| d.as_ref().is_some_and(|d| d.id == id);
            let (next, now) = (on(&self.next), on(&self.now));
            match news {
                News::Files(files) if self.asked == Some(id) => {
                    self.asked = None;
                    // Igual que la vuelta anterior: no hay nada que cambiar.
                    if self.now.is_none() || self.list.differs(&files, self.wish.shuffled) {
                        self.play(files)
                    }
                }
                News::Opened if next => {
                    if let Err(why) = self.dress() {
                        self.failed(why)
                    }
                }
                News::Failed(code) if next => self.failed(Fault::from(code)),
                News::Failed(code) if now => self.broke(code),
                News::Ended if now => {
                    if let Some(d) = &mut self.now {
                        d.ended = true
                    }
                    if self.next.as_ref().is_some_and(|d| d.ready) {
                        self.reveal()
                    } else {
                        self.arrange()
                    }
                }
                _ => {}
            }
        }
    }
    /// El archivo abrió: se mira qué trae y se arma su imagen, todavía transparente.
    fn dress(&mut self) -> std::result::Result<(), Fault> {
        let Some(d) = &mut self.next else {
            return Ok(());
        };
        let look = |d: &Deck| -> Result<([f64; 2], f64, u32, bool)> {
            let s = d.player.PlaybackSession()?;
            let size = [s.NaturalVideoWidth()?, s.NaturalVideoHeight()?].map(f64::from);
            let length = seconds(s.NaturalDuration()?);
            let item = d.item.lock().ok().and_then(|i| i.clone());
            let Some(tracks) = item.and_then(|i| i.VideoTracks().ok()) else {
                return Ok((size, length, 1, true));
            };
            let n = tracks.Size()?;
            let status = (n > 0)
                .then(|| tracks.GetAt(0)?.SupportInfo()?.DecoderStatus())
                .transpose()?;
            let bad = [
                MediaDecoderStatus::UnsupportedSubtype,
                MediaDecoderStatus::UnsupportedEncoderProperties,
            ];
            Ok((size, length, n, !status.is_some_and(|s| bad.contains(&s))))
        };
        let (size, length, tracks, plays) = look(d).map_err(|_| Fault::Broken)?;
        if tracks == 0 {
            return Err(Fault::Blind);
        }
        if !plays {
            return Err(Fault::Codec);
        }
        if size.contains(&0.) {
            return Err(Fault::Broken);
        }
        (d.size, d.length) = (size, length);
        if d.from + 1. > length {
            d.from = 0.
        }
        let _ = sound(d, self.wish.volume);
        self.build().map_err(|_| Fault::Broken)?;
        let Some(d) = &self.next else { return Ok(()) };
        if d.from > 0. {
            d.seek(d.from)
        }
        if !self.resting() {
            d.go(true)
        }
        Ok(())
    }
    fn build(&mut self) -> Result<()> {
        let sizes: Vec<_> = self.views.iter().map(View::size).collect();
        let Some(d) = &mut self.next else {
            return Ok(());
        };
        let c = &self.compositor;
        let [w, h] = drawn(d.size, &sizes, self.wish.cover);
        d.player.SetSurfaceSize(Size {
            Width: w as f32,
            Height: h as f32,
        })?;
        let surface = d.player.GetSurface(c)?;
        let brush = c.CreateSurfaceBrushWithSurface(&surface.CompositionSurface()?)?;
        let black = c.CreateColorBrushWithColor(BLACK)?;
        for v in &self.views {
            let root = c.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(WHOLE)?;
            root.SetOpacity(0.)?;
            let back = c.CreateSpriteVisual()?;
            back.SetRelativeSizeAdjustment(WHOLE)?;
            back.SetBrush(&black)?;
            let picture = c.CreateSpriteVisual()?;
            picture.SetRelativeSizeAdjustment(WHOLE)?;
            root.Children()?.InsertAtBottom(&back)?;
            root.Children()?.InsertAtTop(&picture)?;
            v.root.Children()?.InsertBelow(&root, &v.shade)?;
            d.faces.push((root, picture))
        }
        (d.surface, d.brush) = (Some(surface), Some(brush));
        self.fit();
        self.soften();
        Ok(())
    }
    /// Cubrir o entero, en todos los que hay.
    fn fit(&mut self) {
        let sizes: Vec<_> = self.views.iter().map(View::size).collect();
        let how = if self.wish.cover {
            CompositionStretch::UniformToFill
        } else {
            CompositionStretch::Uniform
        };
        for d in self.now.iter().chain(&self.next) {
            let Some(brush) = &d.brush else { continue };
            let _ = brush.SetStretch(how);
            let [w, h] = drawn(d.size, &sizes, self.wish.cover);
            let _ = d.player.SetSurfaceSize(Size {
                Width: w as f32,
                Height: h as f32,
            });
        }
    }
    fn soften(&mut self) {
        let amount = self.wish.blur;
        if amount > 0. && self.studio.is_none() {
            self.studio = Studio::new(&self.compositor).ok()
        }
        // Proporcional al alto: se ve igual en cualquier pantalla.
        let tall = self.views.iter().map(|v| v.size()[1]).fold(0., f64::max);
        let radius = (amount * tall as f32 / 1080. * 48.).min(200.);
        for d in self.now.iter_mut().chain(&mut self.next) {
            let Some(plain) = &d.brush else { continue };
            let plain: Result<CompositionBrush> = plain.cast();
            let Ok(plain) = plain else { continue };
            let blurred = if amount > 0. {
                match (&d.soft, &self.studio) {
                    (Some(b), _) => blur::set(b, radius).is_ok(),
                    (None, Some(s)) => {
                        d.soft = s.brush(&plain, radius).ok();
                        d.soft.is_some()
                    }
                    _ => false,
                }
            } else {
                d.soft = None;
                false
            };
            let soft = d
                .soft
                .as_ref()
                .filter(|_| blurred)
                .and_then(|b| b.cast().ok());
            let brush: CompositionBrush = soft.unwrap_or(plain);
            for (_, picture) in &d.faces {
                let _ = picture.SetBrush(&brush);
            }
        }
    }
    fn shade(&self) {
        for v in &self.views {
            let _ = v.shade.SetOpacity(self.wish.dim);
        }
    }
    /// ¿Ya tiene su primer cuadro el que se está abriendo?
    fn first(&mut self) {
        let resting = self.resting();
        let Some(d) = &mut self.next else {
            return self.stop(FIRST);
        };
        if resting {
            // Sin nadie mirando no hay apuro: la cuenta empieza al volver.
            d.asked = Instant::now();
            return self.stop(FIRST);
        }
        let still = if d.ready { d.last } else { d.from };
        if d.brush.is_none() || d.at() <= still + 0.001 {
            if d.asked.elapsed() > PATIENCE {
                self.failed(Fault::Broken)
            }
            return;
        }
        if d.ready {
            // Una copia que ya corre: el cambio es en el acto.
            return self.reveal();
        }
        d.ready = true;
        self.stop(FIRST);
        if !self.await_turn() {
            self.reveal()
        }
    }
    /// Deja al que está listo quieto en su primer cuadro hasta que al anterior le falte poco.
    fn await_turn(&mut self) -> bool {
        let (Some(now), Some(d)) = (&self.now, &mut self.next) else {
            return false;
        };
        let Some(hold) = d.hold.filter(|_| !now.ended) else {
            return false;
        };
        let left = now.length - now.at() - hold;
        if left < 0.02 {
            return false;
        }
        d.go(false);
        d.last = d.at();
        self.timer(TURN, Duration::from_secs_f64(left));
        true
    }
    /// El que estaba listo aparece sobre el anterior.
    fn reveal(&mut self) {
        let Some(mut d) = self.next.take() else {
            return;
        };
        if let Some(old) = self.old.take() {
            old.close()
        }
        if self.quiet {
            d.go(false)
        } else {
            d.go(true)
        }
        let (echo, fade) = (d.echo, if d.echo { Duration::ZERO } else { FADE });
        self.show(&d, 1., fade);
        d.last = d.at();
        self.list.good_one(&d.file);
        self.old = self.now.replace(d);
        self.timer(FADED, fade + Duration::from_millis(60));
        self.stuck = 0;
        if echo {
            // Para la persona es el mismo video, que sigue.
            return self.arrange();
        }
        (self.seen, self.since) = (Duration::ZERO, Some(Instant::now()));
        self.tell();
        if !self.told {
            self.told = true;
            for i in 0..self.views.len() {
                say(json!({"kind": "lista", "zona": i}))
            }
        }
        self.arrange()
    }
    fn show(&self, d: &Deck, to: f32, time: Duration) {
        let run = |v: &Visual| -> Result<()> {
            let a = self.compositor.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(1., to)?;
            a.SetDuration(TimeSpan {
                Duration: time.as_nanos() as i64 / 100,
            })?;
            v.StartAnimation(&"Opacity".into(), &a)
        };
        for (root, _) in &d.faces {
            // Con las animaciones apagadas, aparece y listo.
            let now = self.quiet || time.is_zero();
            if now || root.cast().and_then(|v| run(&v)).is_err() {
                let _ = root.SetOpacity(to);
            }
        }
    }
    /// Se repite o deja paso, y cuándo hay que cambiar.
    fn arrange(&mut self) {
        self.stop(TURN);
        if self.quiet || self.next.is_some() {
            return;
        }
        let alone = self.list.alone();
        let resting = self.resting();
        let seen = self.watched();
        let Some(d) = &mut self.now else { return };
        let each = self.wish.each;
        let again = alone || each.is_some();
        let echo = again && !d.plain && d.length >= SHORT;
        // Aunque haya copia: si no llega a tiempo, la vuelta la da Windows y la copia espera otra.
        let _ = d.player.SetIsLoopingEnabled(again);
        if resting {
            return;
        }
        if d.ended {
            if again {
                d.ended = false;
                d.seek(0.);
                d.go(true)
            } else {
                return self.advance(None);
            }
        }
        let lap = d.length - d.at() - LEAD;
        let turn = each
            .filter(|_| !alone)
            .map(|e| e.saturating_sub(seen).as_secs_f64());
        let left = match (turn, echo || !again) {
            (Some(turn), true) => turn.min(lap),
            (None, true) => lap,
            (Some(turn), false) => turn,
            (None, false) => return,
        };
        self.timer(TURN, Duration::from_secs_f64(left.max(0.01)))
    }
    /// Cuánto lleva a la vista el actual, sin contar las pausas.
    fn watched(&self) -> Duration {
        self.seen + self.since.map_or(Duration::ZERO, |t| t.elapsed())
    }
    /// Venció el tiempo del actual, o le falta lo que tarda el cambio.
    fn due(&mut self) {
        self.stop(TURN);
        match &self.next {
            // Echa a andar la copia: se muestra apenas se mueva.
            Some(d) if d.ready && d.echo => {
                d.go(true);
                return self.timer(FIRST, Duration::from_millis(10));
            }
            Some(d) if d.ready => return self.reveal(),
            Some(_) => return,
            None => {}
        }
        let several = !self.list.alone();
        match self.wish.each {
            None if several => self.advance(Some(FADE.as_secs_f64())),
            Some(each) if several && self.watched() + Duration::from_millis(50) >= each => {
                self.advance(None)
            }
            _ => {
                let Some(file) = self.now.as_ref().map(|d| d.file.clone()) else {
                    return;
                };
                self.open(file, 0., Some(HEAD));
                if let Some(d) = &mut self.next {
                    d.echo = true
                }
            }
        }
    }
    fn advance(&mut self, hold: Option<f64>) {
        let shown = self.now.as_ref().map(|d| d.file.clone());
        // Al dar la vuelta se mira si sumaste o sacaste videos de la carpeta.
        if self.list.ending() && !self.wish.folders.is_empty() && self.asked.is_none() {
            self.search()
        }
        match self.list.follow().map(str::to_owned) {
            Some(file) if shown.is_none_or(|s| !same(&s, &file)) => self.open(file, 0., hold),
            Some(_) => self.arrange(),
            None if self.now.is_some() => self.arrange(),
            None => nothing(self.list.len()),
        }
    }
    /// El que se estaba abriendo no se puede ver: se dice cuál y por qué, y sigue el próximo.
    fn failed(&mut self, why: Fault) {
        self.stop(FIRST);
        let Some(d) = self.next.take() else { return };
        if d.echo {
            // El original se ve bien: la vuelta la da Windows, con su pausa chica.
            d.close();
            if let Some(now) = &mut self.now {
                now.plain = true
            }
            return self.arrange();
        }
        say(json!({"kind": "salto", "archivo": d.file, "por": why.code()}));
        self.list.fail(&d.file, why);
        let hold = d.hold;
        d.close();
        self.advance(hold)
    }
    /// Se cortó el que se estaba viendo. Casi siempre es la placa: un controlador que se
    /// actualiza, una pantalla que cambia. Se vuelve a armar en el mismo segundo.
    fn broke(&mut self, code: u32) {
        let Some(d) = &self.now else { return };
        let (file, at) = (d.file.clone(), d.last);
        self.rescues
            .retain(|t| t.elapsed() < Duration::from_secs(60));
        self.rescues.push(Instant::now());
        if self.rescues.len() <= RESCUES {
            say(json!({"kind": "rearmado", "codigo": format!("{code:08x}"), "segundo": at}));
            self.stuck = 0;
            return self.open(file, at, None);
        }
        let why = Fault::from(code);
        say(json!({"kind": "salto", "archivo": file, "por": why.code()}));
        self.list.fail(&file, why);
        if let Some(d) = self.now.take() {
            d.close()
        }
        self.rescues.clear();
        self.advance(None)
    }
    /// Detiene o sigue. Detenido no decodifica nada y queda en el cuadro en que estaba.
    fn rest(&mut self, on: bool) {
        if on {
            self.seen = self.watched();
            self.since = None;
            self.stop(TURN);
            self.stop(FIRST);
            if let Some(old) = self.old.take() {
                old.close()
            }
            for d in self.now.iter().chain(&self.next) {
                d.go(false)
            }
            return self.tell_place();
        }
        self.since = Some(Instant::now());
        self.stuck = 0;
        if !self.quiet {
            if let Some(d) = self.now.as_ref().filter(|d| !d.ended) {
                d.go(true)
            }
        }
        if self.next.as_ref().is_some_and(|d| d.ready) {
            if !self.await_turn() {
                self.reveal()
            }
        } else if let Some(d) = &mut self.next {
            d.asked = Instant::now();
            d.go(true);
            self.timer(FIRST, Duration::from_millis(33))
        }
        self.arrange()
    }
    fn tell(&self) {
        if let Some(d) = &self.now {
            say(json!({
                "kind": "video", "archivo": d.file, "puesto": self.list.place() + 1,
                "de": self.list.len(), "segundos": d.length, "ancho": d.size[0], "alto": d.size[1],
            }))
        }
    }
    /// Por dónde va: si el proceso se cierra o se corta, el siguiente empieza acá.
    fn tell_place(&self) {
        if let Some(d) = &self.now {
            let at = (d.at() * 1000.).round() / 1000.;
            say(json!({"kind": "avance", "archivo": d.file, "segundo": at}))
        }
    }
    fn beat(&mut self) -> Option<i32> {
        let (own, limit) = (Job::own(), Job::own().limit());
        if limit > 0 && own.spent().memory > limit / 100 * 88 {
            return Some(exit::MEMORY);
        }
        // Si la composición de Windows se reinició, nada de lo armado sirve: se abre de nuevo.
        if self.compositor.CreateContainerVisual().is_err() {
            return Some(exit::CRASHED);
        }
        if self.resting() || self.quiet {
            return None;
        }
        self.tell_place();
        let waiting = self.next.is_some();
        let Some(d) = &mut self.now else { return None };
        let at = d.at();
        let moved = (at - d.last).abs() > 0.001;
        self.stuck = if moved || d.ended || waiting {
            0
        } else {
            self.stuck + 1
        };
        if moved {
            d.last = at
        }
        if self.stuck >= 2 {
            self.broke(0)
        }
        None
    }
    /// Se despide con un fundido corto en vez de cortar.
    fn farewell(&mut self) {
        self.tell_place();
        for id in [BEAT, START, FIRST, TURN, FADED] {
            self.stop(id)
        }
        for d in self.now.iter().chain(&self.old) {
            self.show(d, 0., LEAVE)
        }
        self.timer(FAREWELL, LEAVE + Duration::from_millis(20))
    }
}
const BLACK: Color = Color {
    A: 255,
    R: 0,
    G: 0,
    B: 0,
};
/// No hay nada que mostrar: el fondo de Windows queda a la vista y VEIL lo cuenta.
fn nothing(of: usize) {
    say(json!({"kind": "nada", "de": of}));
    std::process::exit(exit::NOTHING)
}
/// Mudo no abre siquiera la pista: no aparece en el mezclador ni gasta procesador.
fn sound(d: &Deck, volume: f64) -> Result<()> {
    let on = volume > 0.;
    d.player.SetIsMuted(!on)?;
    d.player.SetVolume(volume)?;
    let item = d.item.lock().ok().and_then(|i| i.clone());
    if let Some(tracks) = item.and_then(|i| i.AudioTracks().ok()) {
        if tracks.Size()? > 0 {
            let want = if on { 0 } else { -1 };
            if tracks.SelectedIndex()? != want {
                tracks.SetSelectedIndex(want)?
            }
        }
    }
    Ok(())
}
unsafe extern "system" fn window(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let with = |f: &mut dyn FnMut(&mut Theater)| {
        THEATER.with(|t| {
            if let Ok(mut t) = t.try_borrow_mut() {
                if let Some(t) = t.as_mut() {
                    f(t)
                }
            }
        })
    };
    match m {
        LINE => with(&mut |t| {
            while let Ok(text) = t.lines.try_recv() {
                t.line(&text)
            }
        }),
        NEWS => with(&mut Theater::hear),
        END => with(&mut Theater::farewell),
        WM_TIMER => {
            let mut code = None;
            with(&mut |t| match wp.0 {
                BEAT => code = t.beat(),
                START => t.settle(),
                FIRST => t.first(),
                TURN => t.due(),
                FADED => {
                    t.stop(FADED);
                    if let Some(old) = t.old.take() {
                        old.close()
                    }
                }
                _ => code = Some(0),
            });
            if let Some(code) = code {
                std::process::exit(code)
            }
        }
        WM_SIZE => {
            with(&mut |t| {
                t.fit();
                t.soften()
            });
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 == 27 => std::process::exit(0),
        WM_MOUSEACTIVATE => {
            let mut keep = false;
            with(&mut |t| keep = t.place != Place::Window);
            if keep {
                return LRESULT(MA_NOACTIVATE as isize);
            }
            return DefWindowProcW(h, m, wp, l);
        }
        WM_WINDOWPOSCHANGING => {
            with(&mut |t| desk::pin(t.place, l));
            return DefWindowProcW(h, m, wp, l);
        }
        WM_CLOSE => {
            say(json!({"kind": "cerrada"}));
            std::process::exit(0)
        }
        // Al cerrarse el escritorio se lleva la ventana: veil.exe la abre de nuevo.
        WM_NCDESTROY => {
            let mut own = false;
            with(&mut |t| own = t.views.iter().any(|v| v.hwnd == h));
            if own {
                std::process::exit(exit::NO_DESK)
            }
        }
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}
fn view(c: &Compositor, place: Place, area: [i32; 4]) -> Result<View> {
    unsafe {
        let hwnd = create(window, place, area, true, "VEIL · Video")
            .ok_or_else(windows::core::Error::from_thread)?;
        let _target = c
            .cast::<ICompositorDesktopInterop>()?
            .CreateDesktopWindowTarget(hwnd, false)?;
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(WHOLE)?;
        let shade = c.CreateSpriteVisual()?;
        shade.SetRelativeSizeAdjustment(WHOLE)?;
        shade.SetBrush(&c.CreateColorBrushWithColor(BLACK)?)?;
        shade.SetOpacity(0.)?;
        root.Children()?.InsertAtTop(&shade)?;
        _target.SetRoot(&root)?;
        if !desk::put(hwnd, place, area) {
            std::process::exit(exit::NO_DESK)
        }
        Ok(View {
            hwnd,
            _target,
            root,
            shade,
        })
    }
}
/// Corre hasta que se corta la entrada. Con `quiet`, muestra solo el primer cuadro.
pub fn run(args: Args) -> Result<()> {
    unsafe {
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })?;
        let compositor = Compositor::new()?;
        let mut views = vec![];
        for (area, _) in &args.zones {
            views.push(view(&compositor, args.place, *area)?)
        }
        let first = views[0].hwnd;
        let owner = first.0 as isize;
        let post = move |m| {
            let _ = PostMessageW(Some(HWND(owner as *mut _)), m, WPARAM(0), LPARAM(0));
        };
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                match line {
                    // Un mensaje enorme no viene de VEIL.
                    Ok(text) if text.len() < 4 << 20 => {
                        if tx.send(text).is_err() {
                            break;
                        }
                        post(LINE)
                    }
                    _ => break,
                }
            }
            post(END)
        });
        let (send, news) = channel();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |t| t.as_nanos() as u64);
        let minutes = 5.;
        THEATER.set(Some(Theater {
            quiet: args.quiet,
            place: args.place,
            compositor,
            studio: None,
            paused: vec![false; views.len()],
            views,
            wish: Wish {
                file: String::new(),
                folders: vec![],
                shuffled: false,
                each: Some(Duration::from_secs_f64(minutes * 60.)),
                minutes,
                cover: true,
                dim: 0.,
                blur: 0.,
                volume: 0.,
            },
            list: Playlist::new(seed),
            now: None,
            next: None,
            old: None,
            mark: None,
            seen: Duration::ZERO,
            since: None,
            stuck: 0,
            rescues: vec![],
            told: false,
            turn: 0,
            asked: None,
            lines,
            send,
            news,
        }));
        SetTimer(Some(first), BEAT, PULSE.as_millis() as u32, None);
        // Lo que llegó antes de estar todo listo.
        post(LINE);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        Ok(())
    }
}

#[test]
fn no_more_pixels_than_needed() {
    let uhd = [3840., 2160.];
    assert_eq!(drawn(uhd, &[[1920., 1080.]], true), [1920., 1080.]);
    // La pantalla más exigente manda.
    let two = [[1920., 1080.], [2560., 1440.]];
    assert_eq!(drawn(uhd, &two, true), [2560., 1440.]);
    // Un video chico no se agranda acá: lo estira la composición.
    assert_eq!(drawn([640., 360.], &two, true), [640., 360.]);
    // Vertical en una pantalla apaisada: cubrir pide más que entero.
    let tall = [1080., 1920.];
    assert_eq!(drawn(tall, &[[1920., 1080.]], true), [1080., 1920.]);
    assert_eq!(drawn(tall, &[[1920., 1080.]], false), [608., 1080.]);
}
