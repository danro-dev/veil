//! La vista de reposo: tu hora, tu música y tu fondo a pantalla completa. No protege la sesión:
//! para eso le pide el bloqueo a Windows, que dibuja su pantalla y pide la clave.
use crate::{
    active, cursor,
    desk::{self, load, Charge},
    displays, draw, events, library, media, motion, paths,
    scene::Grant,
    shell,
    stage::{self, Spec, Stage},
    system, visible, wide, Action, Canvas, Config, Theme, Ui,
};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{GetDC, ReleaseDC},
    System::{Power::*, Shutdown::LockWorkStation, SystemInformation::GetTickCount},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Temporizador del dock mientras está abierta.
pub const TICK: usize = 19;
/// Lo que puede mostrar: nombre y cómo se guarda.
pub const BLOCKS: [(&str, &str); 5] = [
    ("Hora", "hora"),
    ("Fecha", "fecha"),
    ("Música", "musica"),
    ("Notas", "notas"),
    ("Batería", "bateria"),
];
/// Recién abierta no se cierra: quien la pidió todavía tiene la mano en el ratón.
const CALM: Duration = Duration::from_millis(400);
/// Píxeles que se puede mover el ratón sin cerrarla.
const LOOSE: i32 = 12;
/// Renglones de una nota.
const LINES: usize = 6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rest {
    /// Minutos sin uso para entrar sola. Con cero no entra.
    pub idle: i32,
    /// `never`, `after` (al volver) o `now` (al entrar).
    pub lock: String,
    /// Segundos antes de bloquear.
    pub grace: i32,
    /// `wallpaper`, `color`, `folder` o `scene`.
    pub background: String,
    pub folder: String,
    pub scene: String,
    pub blur: f32,
    pub dim: f32,
    pub blocks: Vec<String>,
    /// Nota que se muestra, o vacío para la primera.
    pub note: String,
    /// `center`, `left` o `corner`.
    pub layout: String,
    /// `all`, `main` o `black`: la principal, y las demás en negro.
    pub screens: String,
}
impl Default for Rest {
    fn default() -> Self {
        Self {
            idle: 0,
            lock: "after".into(),
            grace: 5,
            background: "wallpaper".into(),
            folder: String::new(),
            scene: String::new(),
            blur: 0.3,
            dim: 0.35,
            blocks: ["hora", "fecha", "musica"].map(String::from).into(),
            note: String::new(),
            layout: "center".into(),
            screens: "all".into(),
        }
    }
}
impl Rest {
    pub fn valid(&self) -> bool {
        let known = |b: &String| BLOCKS.iter().any(|k| k.1 == b);
        let name = |id: &str| id.is_empty() || crate::scene::name(id);
        matches!(self.lock.as_str(), "never" | "after" | "now")
            && matches!(
                self.background.as_str(),
                "wallpaper" | "color" | "folder" | "scene"
            )
            && matches!(self.layout.as_str(), "center" | "left" | "corner")
            && matches!(self.screens.as_str(), "all" | "main" | "black")
            && self.blocks.len() <= BLOCKS.len()
            && self.blocks.iter().all(known)
            && name(&self.scene)
            && name(&self.note)
    }
    fn has(&self, block: &str) -> bool {
        self.blocks.iter().any(|b| b == block)
    }
}

/// Lo que hizo la persona.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    Key,
    Click,
    Move([i32; 2]),
}
/// Cuándo entra, cuándo sale y cuándo bloquea. No mira nada: se prueba con un reloj inventado.
#[derive(Default)]
struct Judge {
    open: Option<Instant>,
    from: [i32; 2],
    /// Última señal de la persona al cerrarse: sin otra nueva, no vuelve a entrar sola.
    seen: Option<u32>,
}
impl Judge {
    fn enters(&self, idle: Duration, input: u32, minutes: i32, busy: bool) -> bool {
        let long = Duration::from_secs(minutes.max(0) as u64 * 60);
        self.open.is_none() && minutes > 0 && !busy && self.seen != Some(input) && idle >= long
    }
    fn start(&mut self, at: [i32; 2], now: Instant) {
        (self.open, self.from) = (Some(now), at)
    }
    fn leaves(&mut self, what: Input, now: Instant) -> bool {
        let Some(open) = self.open else {
            return false;
        };
        let calm = now.duration_since(open) < CALM;
        match what {
            Input::Move(at) if calm => {
                self.from = at;
                false
            }
            Input::Move(at) => {
                let far = |i: usize| i64::from(at[i] - self.from[i]).pow(2);
                far(0) + far(1) > i64::from(LOOSE).pow(2)
            }
            _ => !calm,
        }
    }
    /// Pasó el tiempo que la persona se dio para arrepentirse.
    fn spent(&self, grace: i32, now: Instant) -> bool {
        let grace = Duration::from_secs(grace.max(0) as u64);
        self.open.is_some_and(|t| now.duration_since(t) >= grace)
    }
    /// Se cierra. Devuelve si al volver hay que bloquear.
    fn end(&mut self, r: &Rest, input: u32, now: Instant) -> bool {
        let locks = r.lock != "never" && self.spent(r.grace, now);
        self.open = None;
        self.seen = Some(input);
        locks
    }
}
/// Momento de la última tecla o movimiento y cuánto hace.
pub fn idle() -> (u32, Duration) {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        if GetLastInputInfo(&mut last) == 0 {
            return (0, Duration::ZERO);
        }
        let past = GetTickCount().wrapping_sub(last.dwTime);
        (last.dwTime, Duration::from_millis(past.into()))
    }
}
/// Algo pidió que la pantalla no se apague: un video, una llamada, una presentación.
fn awake() -> bool {
    let mut state = 0u32;
    let read = unsafe {
        CallNtPowerInformation(
            SystemExecutionState,
            std::ptr::null(),
            0,
            (&mut state as *mut u32).cast(),
            size_of::<u32>() as u32,
        )
    };
    read == 0 && state & ES_DISPLAY_REQUIRED != 0
}
/// Corrimiento de cada minuto. Un paso de 8 por vez, en ronda: ningún punto queda siempre igual.
fn shift(minute: i64) -> [i32; 2] {
    const ROUND: [[i32; 2]; 8] = [
        [0, 0],
        [1, 0],
        [1, 1],
        [0, 1],
        [-1, 1],
        [-1, 0],
        [-1, -1],
        [0, -1],
    ];
    ROUND[minute.rem_euclid(8) as usize].map(|v| v * 8)
}

type Picture = ([i32; 2], Vec<u8>);
/// Lo que se dibuja encima del fondo.
struct Show<'a> {
    c: &'a Config,
    t: &'a Theme,
    now: SYSTEMTIME,
    song: Option<&'a media::Session>,
    charge: Charge,
    note: &'a str,
    /// Color de lo que hay detrás del texto.
    behind: u32,
}
type Hit = ([i32; 4], media::Order);
impl Show<'_> {
    /// El fondo entero: la imagen, el color, o nada si detrás hay una escena.
    fn ground(&self, b: &Canvas, picture: Option<&Picture>, live: bool) {
        b.clear();
        b.scale(1.);
        let all = [0, 0, b.w, b.h];
        if live {
            // Un punto de opacidad no se ve, pero recibe el clic.
            return b.rect(0, 0, b.w, b.h, 0, 0x0100_0000);
        }
        b.rect(0, 0, b.w, b.h, 0, self.t.bg | 0xff00_0000);
        if let Some((size, data)) = picture {
            b.photo(data, *size, all, 0)
        }
    }
    /// Escribe todo sobre el fondo ya puesto. Devuelve lo que se puede tocar, en píxeles.
    fn words(&self, b: &Canvas, moved: [i32; 2]) -> Vec<Hit> {
        let r = &self.c.rest;
        let k = (b.w as f32 / 1600.).min(b.h as f32 / 900.).max(0.1);
        let t = desk::loose(self.t, self.behind);
        const W: i32 = 860;
        let center = r.layout == "center";
        let text = |p: &Canvas, s: &str, y: i32, h: i32, size: i32, color: u32, bold: bool| {
            let size = desk::fit(p, s, W - 20, size, bold);
            // GDI+ deja un sexto de la letra antes de la primera: sin quitarlo, lo grande queda corrido.
            let x = if center { 10 } else { 14 - size / 6 };
            p.text(s, [x, y, W - 20, h], size, color, bold, center)
        };
        let song = self.song.filter(|_| r.has("musica"));
        let lines: Vec<&str> = self.note.lines().filter(|l| !l.trim().is_empty()).collect();
        let lines = &lines[..lines.len().min(LINES)];
        let notes = r.has("notas") && !lines.is_empty();
        let charge = self.charge.percent.filter(|_| r.has("bateria"));
        let mut tall = 0;
        for (on, h) in [
            (r.has("hora"), 176),
            (r.has("fecha"), 50),
            (charge.is_some(), 34),
            (song.is_some(), 122),
            (notes, 26 + 28 * lines.len() as i32),
        ] {
            tall += if on { h } else { 0 }
        }
        if tall == 0 {
            return vec![];
        }
        let px = |v: i32| (v as f32 * k).round() as i32;
        let p = Canvas::new(px(W).max(1), px(tall).max(1));
        p.scale(k);
        p.clear();
        let (mut y, mut hits) = (0, vec![]);
        if r.has("hora") {
            let hour = crate::bar::hour(self.c, self.now.wHour, self.now.wMinute, None);
            text(&p, &hour, y, 170, 148, t.fg, true);
            y += 176
        }
        if r.has("fecha") {
            text(&p, &desk::long_date(&self.now), y, 40, 28, t.fg, false);
            y += 50
        }
        if let Some(percent) = charge {
            let state = if self.charge.plugged {
                tr!(" · Cargando")
            } else {
                ""
            };
            let line = say!("Batería {percent} %{state}", "Battery {percent}%{state}");
            text(&p, &line, y, 26, 17, t.muted, false);
            y += 34
        }
        if let Some(s) = song {
            hits = self.song(&p, &t, s, y + 20, center);
            y += 122
        }
        if notes {
            y += 22;
            for line in lines {
                text(&p, line.trim(), y, 28, 18, t.fg, false);
                y += 28
            }
        }
        p.halo(crate::theme::alpha(t.bg, 0.55), px(5));
        let (margin, free) = (px(96), b.h - p.h);
        let left = if center { (b.w - p.w) / 2 } else { margin };
        let top = match r.layout.as_str() {
            "corner" => free - margin,
            _ => free * 46 / 100,
        };
        let [dx, dy] = moved.map(px);
        let at = [left + dx, top.max(0) + dy];
        b.place(&p, [at[0], at[1], p.w, p.h]);
        for (area, _) in &mut hits {
            let [x, y, w, h] = area.map(px);
            *area = [at[0] + x, at[1] + y, w, h]
        }
        hits
    }
    fn song(&self, p: &Canvas, t: &Theme, s: &media::Session, y: i32, center: bool) -> Vec<Hit> {
        let wide = |s: &str, size, bold| p.measure(s, size, bold).min(420);
        let words = wide(&s.title, 20, true).max(wide(&s.artist, 16, false)) + 12;
        let whole = 84 + 18 + words + 24 + 3 * 52;
        let x = if center { (860 - whole) / 2 } else { 12 };
        match &s.cover {
            Some(art) => p.cover(art, [x, y, 84, 84], 12, t),
            None => {
                p.rect(x, y, 84, 84, 12, t.soft(0.16));
                p.glyph("\u{e8d6}", [x, y, 84, 84], 28, t.accent)
            }
        }
        let left = x + 102;
        p.text(&s.title, [left, y + 14, words, 28], 20, t.fg, true, false);
        p.text(
            &s.artist,
            [left, y + 42, words, 24],
            16,
            t.muted,
            false,
            false,
        );
        let id = || s.id.clone();
        let (on, icon) = if s.playing {
            (s.can.pause, "\u{e769}")
        } else {
            (s.can.play, "\u{e768}")
        };
        let list = [
            (s.can.previous, "\u{e892}", media::Order::Previous(id())),
            (on, icon, media::Order::Toggle(id())),
            (s.can.next, "\u{e893}", media::Order::Next(id())),
        ];
        let mut out = vec![];
        for (i, (on, icon, order)) in list.into_iter().enumerate() {
            if on {
                let area = [left + words + 24 + 52 * i as i32, y + 18, 48, 48];
                p.glyph(icon, area, if i == 1 { 24 } else { 18 }, t.fg);
                out.push((area, order))
            }
        }
        out
    }
}
/// Color medio de una imagen, para elegir con qué se escribe encima.
fn tone(data: &[u8]) -> u32 {
    let (mut sum, mut n) = ([0u64; 3], 0);
    for p in data.as_chunks::<4>().0.iter().step_by(97) {
        for (s, v) in sum.iter_mut().zip([p[2], p[1], p[0]]) {
            *s += u64::from(v)
        }
        n += 1
    }
    let [r, g, b] = sum.map(|v| (v / n.max(1)) as u32);
    0xff00_0000 | r << 16 | g << 8 | b
}

struct Screen {
    hwnd: HWND,
    at: [i32; 4],
    canvas: Canvas,
    /// El fondo sin el texto, para no volver a escalar la imagen cada minuto.
    ground: Vec<u8>,
    hits: Vec<Hit>,
    /// Negra entera: cuida la pantalla y no distrae.
    black: bool,
}
impl Drop for Screen {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
#[derive(Default)]
pub struct View {
    judge: Judge,
    screens: Vec<Screen>,
    shown: motion::Presence,
    picture: Option<Picture>,
    wait: Option<Receiver<Option<Picture>>>,
    turn: i64,
    beat: u32,
    /// Se está mostrando una escena detrás del texto.
    live: bool,
    note: String,
    /// Título, si suena y portada: lo único de la música que se ve.
    song: Option<(String, bool, u64)>,
    /// Se pidió el bloqueo y Windows todavía no mostró su pantalla.
    locking: Option<Instant>,
    pub stage: Stage,
    /// Este proceso es el protector de pantalla.
    pub saver: bool,
    ready: Option<Receiver<Result<(), String>>>,
}
impl View {
    pub fn open(&self) -> bool {
        self.judge.open.is_some()
    }
    #[cfg(debug_assertions)]
    pub fn windows(&self) -> Vec<(HWND, [i32; 4])> {
        self.screens.iter().map(|s| (s.hwnd, s.at)).collect()
    }
    /// Ya llegó la imagen de fondo.
    #[cfg(debug_assertions)]
    pub fn settled(&self) -> bool {
        self.wait.is_none() && self.picture.is_some()
    }
    fn own(&self, h: HWND) -> bool {
        self.screens.iter().any(|s| s.hwnd == h)
    }
}
fn heard(s: Option<&media::Session>) -> Option<(String, bool, u64)> {
    let art = |s: &media::Session| s.cover.as_ref().map_or(0, |c| c.key);
    s.map(|s| (format!("{}|{}", s.title, s.artist), s.playing, art(s)))
}
/// Una imagen de la carpeta, otra cada diez minutos.
fn pick(dir: &str, turn: i64) -> Option<String> {
    let list = library::album(dir.as_ref());
    let n = list.len();
    // Un salto que no comparte divisores con la mayoría de los tamaños: parece al azar y no repite.
    list.into_iter()
        .nth((turn.unsigned_abs() as usize * 37) % n.max(1))
}
impl Ui {
    /// Algo que la persona está mirando sin tocar nada.
    pub fn watching(&self) -> bool {
        let power = stage::power();
        let front = active();
        let screens = displays();
        let windows = self.apps.iter().flat_map(|a| &a.windows);
        let full = windows
            .filter(|w| w.id.hwnd == front)
            .filter_map(|w| shell::frame(w.id))
            .any(|r| {
                let same = |b: &RECT| {
                    (b.left, b.top, b.right, b.bottom) == (r.left, r.top, r.right, r.bottom)
                };
                screens.iter().any(|d| same(&d.bounds))
            });
        let mut saving = 0i32;
        unsafe {
            let to = (&mut saving as *mut i32).cast();
            SystemParametersInfoW(SPI_GETSCREENSAVERRUNNING, 0, to, 0);
        }
        power.full || full || saving != 0 || awake()
    }
    /// Cada dos segundos: si nadie usa el equipo, entra sola.
    pub fn rest_idle(&mut self) {
        let minutes = self.c.rest.idle;
        if minutes == 0 || self.rest.open() || self.rest.saver {
            return;
        }
        let (input, past) = idle();
        if self.rest.judge.enters(past, input, minutes, false) && !self.watching() {
            self.rest_open()
        }
    }
    pub fn rest_open(&mut self) {
        if self.rest.open() || self.sleep_mask != 0 {
            return;
        }
        self.dismiss(false);
        self.menu.hide(false);
        self.peek.hide();
        self.hide_hint();
        self.close_editor(false);
        self.close_desk_edit(false);
        self.stop_typing(false);
        self.island_close();
        let p = cursor();
        self.rest.judge.start([p.x, p.y], Instant::now());
        self.rest.locking = None;
        self.rest.live = false;
        self.rest.turn = desk::minute(&system::now());
        self.rest.song = heard(self.media.select(&self.c));
        self.rest.note = if self.c.rest.has("notas") {
            desk::read_note(&self.c.rest.note)
        } else {
            String::new()
        };
        let only = self.c.rest.screens == "main";
        let black = self.c.rest.screens == "black";
        let list = displays();
        let main = list.iter().any(|d| d.id == self.screen.0);
        for (i, d) in list.iter().enumerate() {
            let own = d.id == self.screen.0 || !main && i == 0;
            if only && !own {
                continue;
            }
            let r = d.bounds;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            // Una prueba aislada no le tapa la pantalla a nadie.
            let x = if paths::isolated() {
                -12000 + r.left
            } else {
                r.left
            };
            self.rest.screens.push(Screen {
                hwnd: crate::window(tr!("VEIL · Reposo"), true, true),
                at: [x, r.top, w, h],
                canvas: Canvas::new(w.max(1), h.max(1)),
                ground: vec![],
                hits: vec![],
                black: black && !own,
            })
        }
        self.rest.shown.restart(motion::allowed(&self.c));
        self.rest_picture();
        self.rest_ground();
        self.rest_paint();
        for s in &self.rest.screens {
            crate::raise(s.hwnd);
            visible(s.hwnd, true)
        }
        self.island_changed();
        if let Some(s) = self.rest.screens.first().filter(|_| !paths::isolated()) {
            unsafe {
                SetForegroundWindow(s.hwnd);
                SetFocus(s.hwnd);
                ShowCursor(0);
            }
        }
        // El escritorio ya no se ve: su escena y sus widgets descansan.
        if !self.rest.saver {
            self.stage_now();
            self.desk_look(true);
            self.desk_stages()
        }
        self.rest_stage();
        unsafe {
            SetTimer(self.dock, TICK, 250, None);
        }
        self.animate();
    }
    /// Pide la imagen de fondo a un hilo: abrirla y desenfocarla tarda.
    fn rest_picture(&mut self) {
        let r = &self.c.rest;
        let (kind, folder) = (r.background.clone(), r.folder.clone());
        if kind == "color" {
            self.rest.picture = None;
            return;
        }
        let (wall, turn) = (self.wall.clone(), self.rest.turn / 10);
        let [blur, dim] = [r.blur, r.dim].map(|v| (v * 100.).round() as i32);
        let most = self.rest.screens.iter().map(|s| s.at[2]).max();
        let most = most.unwrap_or(1920) as u32;
        let (send, wait) = channel();
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let own = (kind == "folder").then(|| pick(&folder, turn)).flatten();
            let path = PathBuf::from(own.unwrap_or(wall));
            let _ = send.send(library::softened(&path, most, blur, dim));
            events::ready(dock)
        });
        self.rest.wait = Some(wait)
    }
    fn rest_show(&self) -> Show<'_> {
        let r = &self.rest;
        let bare = self.t.bg | 0xff00_0000;
        let behind = r.picture.as_ref().filter(|_| !r.live);
        Show {
            c: &self.c,
            t: &self.t,
            now: system::now(),
            song: self.media.select(&self.c),
            charge: load::charge(),
            note: &r.note,
            behind: behind.map_or(bare, |p| tone(&p.1)),
        }
    }
    fn rest_ground(&mut self) {
        let mut screens = std::mem::take(&mut self.rest.screens);
        let show = self.rest_show();
        for s in &mut screens {
            if s.black {
                s.canvas.clear();
                let (w, h) = (s.canvas.w, s.canvas.h);
                s.canvas.rect(0, 0, w, h, 0, 0xff00_0000)
            } else {
                show.ground(&s.canvas, self.rest.picture.as_ref(), self.rest.live)
            }
            s.ground = s.canvas.snapshot()
        }
        self.rest.screens = screens
    }
    fn rest_paint(&mut self) {
        let mut screens = std::mem::take(&mut self.rest.screens);
        let show = self.rest_show();
        let moved = shift(self.rest.turn);
        for s in screens.iter_mut().filter(|s| !s.black) {
            s.canvas.blend(&s.ground, 1.);
            s.hits = show.words(&s.canvas, moved)
        }
        self.rest.screens = screens;
        self.rest_present()
    }
    fn rest_present(&self) {
        for s in &self.rest.screens {
            let alpha = self.rest.shown.alpha();
            s.canvas.present(s.hwnd, s.at[0], s.at[1], alpha)
        }
    }
    /// Un paso de la aparición. Devuelve si sigue en movimiento.
    pub fn rest_frame(&mut self, dt: f32) -> bool {
        if self.rest.shown.tick(dt) && self.rest.open() {
            self.rest_present()
        }
        self.rest.open() && self.rest.shown.moving()
    }
    /// La escena de reposo, justo debajo del texto.
    fn rest_stage(&mut self) {
        let id = self.c.rest.scene.clone();
        if !self.rest.open() || self.c.rest.background != "scene" || id.is_empty() {
            return;
        }
        self.need_scenes();
        let known = self.panel.back.scenes.iter().find(|k| k.scene.id == id);
        let Some(k) = known else { return };
        let shown = self.rest.screens.iter().filter(|s| !s.black);
        let Some(under) = shown.clone().next().map(|s| s.hwnd as isize) else {
            return;
        };
        let spec = Spec {
            id: k.scene.id.clone(),
            name: k.scene.name.clone(),
            dir: k.dir.clone(),
            place: "under",
            under,
            folder: "reposo".into(),
            zones: shown
                .map(|s| (s.at, (s.at[2] as f32 / 1600.).clamp(0.5, 5.)))
                .collect(),
            clicks: false,
            rhythm: self.c.scenes.spectrum && k.scene.may(Grant::Spectrum),
            quiet: !motion::allowed(&self.c),
            english: !crate::lang::spanish(),
            develop: false,
        };
        let options = stage::options(&self.c.scenes, &k.scene);
        let mut now = stage::power();
        now.covered = vec![false; spec.zones.len()];
        // Lo que está a pantalla completa es esta misma vista.
        now.full = false;
        let r = &mut self.rest;
        r.stage.dock = self.dock as isize;
        r.stage
            .settle(Some((spec, options)), &now, &self.c.scenes.battery);
        r.stage.theme(&self.t, self.c.dark());
        if k.scene.may(Grant::Media) {
            r.stage.music(self.media.select(&self.c))
        }
        if k.scene.may(Grant::System) {
            let s = &self.panel.system;
            r.stage.system(s.cpu, s.memory, stage::battery())
        }
    }
    /// Cuatro veces por segundo mientras está abierta.
    pub fn rest_tick(&mut self) {
        if !self.rest.open() {
            return unsafe {
                KillTimer(self.dock, TICK);
            };
        }
        let now = Instant::now();
        if let Some(t) = self.rest.locking {
            if now.duration_since(t).as_secs() >= 3 {
                self.rest_end();
                self.announce(tr!("Windows no bloqueó la sesión"))
            }
            return;
        }
        // Si otra ventana tiene el teclado, sus teclas no llegan acá: se nota por la última señal.
        let front = active() as HWND;
        if !self.rest.own(front) && !paths::isolated() {
            let (_, past) = idle();
            let p = cursor();
            let at = Input::Move([p.x, p.y]);
            let still = [p.x, p.y] == self.rest.judge.from;
            let key = past < Duration::from_millis(250) && still;
            if self.rest.judge.leaves(at, now) || key && self.rest.judge.leaves(Input::Key, now) {
                return self.rest_leave();
            }
        }
        if self.c.rest.lock == "now" && self.rest.judge.spent(self.c.rest.grace, now) {
            return self.rest_leave();
        }
        let turn = desk::minute(&system::now());
        if turn != self.rest.turn {
            let album = self.c.rest.background == "folder" && turn / 10 != self.rest.turn / 10;
            self.rest.turn = turn;
            if album {
                self.rest_picture()
            }
            self.rest_paint()
        }
        self.rest.beat = self.rest.beat.wrapping_add(1);
        if self.rest.beat.is_multiple_of(8) {
            self.rest_stage()
        }
    }
    /// Llegó la imagen, la escena o la copia del protector.
    pub fn rest_ready(&mut self) {
        if let Some(done) = self.rest.ready.as_ref().and_then(|r| r.try_recv().ok()) {
            self.rest.ready = None;
            let text = match done {
                Ok(()) => tr!("Elegilo en el panel de Windows").into(),
                Err(e) => e,
            };
            if self.over() {
                self.panel.status = text;
                self.panel()
            } else {
                self.announce(&text)
            }
        }
        let picture = self.rest.wait.as_ref().and_then(|w| w.try_recv().ok());
        self.rest.stage.listen();
        if !self.rest.open() {
            return;
        }
        let live = self.rest.stage.ready();
        if picture.is_none() && live == self.rest.live {
            return;
        }
        if let Some(p) = picture {
            (self.rest.wait, self.rest.picture) = (None, p)
        }
        self.rest.live = live;
        self.rest_ground();
        self.rest_paint()
    }
    pub fn rest_music(&mut self) {
        let new = heard(self.media.select(&self.c));
        if self.rest.open() && new != self.rest.song {
            self.rest.song = new;
            self.rest_paint()
        }
    }
    /// La persona volvió, o pasó el tiempo de bloquear.
    fn rest_leave(&mut self) {
        let (input, _) = idle();
        let locks = self.rest.judge.spent(self.c.rest.grace, Instant::now());
        let locks = locks && self.c.rest.lock != "never";
        // El protector no bloquea: eso lo decide Windows. Una prueba, tampoco.
        if !locks || self.rest.saver || paths::isolated() {
            self.rest.judge.end(&self.c.rest, input, Instant::now());
            return self.rest_end();
        }
        if unsafe { LockWorkStation() } == 0 {
            self.rest_end();
            return self.announce(tr!("Windows no dejó bloquear la sesión"));
        }
        // Sigue tapando el escritorio hasta que aparece la pantalla de Windows.
        self.rest.locking = Some(Instant::now())
    }
    /// La sesión se bloqueó, el equipo se suspende o se apagó la pantalla.
    pub fn rest_sleep(&mut self) {
        if !self.rest.open() {
            return;
        }
        let (input, _) = idle();
        let locks = self.rest.judge.end(&self.c.rest, input, Instant::now());
        // Al apagarse la pantalla no hay «al volver»: la sesión se cuida ahora.
        if locks && self.rest.locking.is_none() && !self.rest.saver && !paths::isolated() {
            unsafe {
                LockWorkStation();
            }
        }
        self.rest_end()
    }
    fn rest_end(&mut self) {
        let (input, _) = idle();
        self.rest.judge.open = None;
        self.rest.judge.seen = Some(input);
        unsafe {
            KillTimer(self.dock, TICK);
            if !paths::isolated() && !self.rest.screens.is_empty() {
                ShowCursor(1);
            }
        }
        let r = &mut self.rest;
        r.screens.clear();
        r.stage.close("");
        (r.picture, r.wait, r.locking, r.live) = (None, None, None, false);
        r.note.clear();
        if r.saver {
            return unsafe { PostQuitMessage(0) };
        }
        if self.sleep_mask == 0 {
            self.stage_now();
            self.desk_look(true);
            self.desk_stages()
        }
    }
    pub fn rest_input(&mut self, msg: &MSG) -> bool {
        if !self.rest.own(msg.hwnd) {
            return false;
        }
        let p = cursor();
        let what = match msg.message {
            WM_KEYDOWN | WM_SYSKEYDOWN => Input::Key,
            WM_MOUSEMOVE => Input::Move([p.x, p.y]),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL => {
                Input::Click
            }
            m if m == WM_APP + 1 || m == WM_CLOSE => {
                self.rest_leave();
                return true;
            }
            _ => return false,
        };
        if self.rest.locking.is_some() {
            return true;
        }
        // Los botones de la música actúan sin cerrarla.
        if msg.message == WM_LBUTTONDOWN {
            let on = |[x, y, w, h]: [i32; 4], at: [i32; 4]| {
                let (px, py) = (p.x - at[0], p.y - at[1]);
                (x..x + w).contains(&px) && (y..y + h).contains(&py)
            };
            let hits = self.rest.screens.iter().filter(|s| s.hwnd == msg.hwnd);
            let hit = hits
                .flat_map(|s| s.hits.iter().map(move |h| (s.at, h)))
                .find(|(at, h)| on(h.0, *at));
            if let Some(order) = hit.map(|h| h.1 .1.clone()) {
                self.action(Action::Player(order));
                return true;
            }
        }
        if self.rest.judge.leaves(what, Instant::now()) {
            self.rest_leave()
        }
        true
    }
    /// Copia VEIL como protector de pantalla y abre el panel de Windows, donde se elige.
    pub fn make_saver(&mut self) {
        let (send, ready) = channel();
        let dock = self.dock as isize;
        std::thread::spawn(move || {
            let _ = send.send(copy_saver());
            events::ready(dock)
        });
        self.rest.ready = Some(ready)
    }
    /// La vista como protector: abre, y el proceso termina cuando se cierra.
    pub fn run_saver(&mut self) {
        self.rest.saver = true;
        self.player = Some(media::Player::start(self.dock as isize));
        self.rest_open();
        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if !self.handle(&msg) {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
    /// Un cuadro de ejemplo en cada lugar, para mirarlo sin abrir ninguna ventana.
    pub fn preview_rest(&mut self) {
        let own = self.c.clone();
        let data = draw::sample_photo([640, 360]);
        let picture = ([640, 360], data);
        for (name, layout, blocks) in [
            ("centro", "center", &["hora", "fecha", "musica"][..]),
            ("izquierda", "left", &["hora", "fecha", "musica", "bateria"]),
            ("esquina", "corner", &["hora", "fecha", "notas", "bateria"]),
        ] {
            self.c.rest.layout = layout.into();
            self.c.rest.blocks = blocks.iter().map(|b| (*b).into()).collect();
            let b = Canvas::new(1366, 768);
            let show = Show {
                charge: Charge {
                    percent: Some(82),
                    plugged: false,
                    left: None,
                },
                note: tr!("Llamar al taller\nComprar pan y café\nPagar la luz antes del viernes"),
                behind: tone(&picture.1),
                ..self.rest_show()
            };
            show.ground(&b, Some(&picture), false);
            show.words(&b, [0, 0]);
            b.save(&format!("reposo-{name}.preview.png"))
        }
        self.c = own
    }
}
#[cfg(debug_assertions)]
pub fn shot(ui: &Ui, b: &Canvas, picture: &Picture) {
    let show = Show {
        charge: Charge {
            percent: Some(82),
            plugged: false,
            left: None,
        },
        behind: tone(&picture.1),
        ..ui.rest_show()
    };
    show.ground(b, Some(picture), false);
    show.words(b, [0, 0]);
}
fn copy_saver() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let to = paths::root().join("VEIL reposo.scr");
    std::fs::copy(exe, &to).map_err(|e| {
        say!(
            "No se pudo preparar el protector: {e}",
            "Couldn’t prepare the screen saver: {e}"
        )
    })?;
    if paths::isolated() {
        return Ok(());
    }
    // La forma de Windows de instalar un protector: lo deja elegido en su panel, sin aplicarlo.
    std::process::Command::new("rundll32.exe")
        .arg("desk.cpl,InstallScreenSaver")
        .arg(to)
        .spawn()
        .map(|_| ())
        .map_err(|e| {
            say!(
                "No se pudo abrir el panel de Windows: {e}",
                "Couldn’t open the Windows panel: {e}"
            )
        })
}
/// Cómo llamó Windows al protector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Show,
    /// Muestra chica dentro del panel de Windows.
    Sample(isize),
    Settings,
}
/// Lee `/s`, `/p 1234`, `/p:1234` y `/c:1234`. Un protector sin nada es «configurar».
pub fn call(exe: &str, args: &[String]) -> Option<Call> {
    let saver = exe.to_lowercase().ends_with(".scr");
    let Some(first) = args.first() else {
        return saver.then_some(Call::Settings);
    };
    let first = first.to_lowercase();
    let (name, joined) = first.split_once(':').unwrap_or((&first, ""));
    let window = || {
        let text = if joined.is_empty() {
            args.get(1)?.as_str()
        } else {
            joined
        };
        text.parse().ok()
    };
    match name {
        "/s" => Some(Call::Show),
        "/p" => window().map(Call::Sample),
        "/c" => Some(Call::Settings),
        _ => None,
    }
}
/// Dibuja la muestra dentro del panel de Windows hasta que la cierre.
pub fn sample(c: &Config, parent: isize) {
    let parent = parent as HWND;
    let (t, wall) = (Theme::new(c, &draw::wallpaper()), draw::wallpaper());
    let [blur, dim] = [c.rest.blur, c.rest.dim].map(|v| (v * 100.) as i32);
    let picture = library::softened(wall.as_ref(), 480, blur, dim);
    while unsafe { IsWindow(parent) } != 0 {
        let mut r = RECT::default();
        unsafe {
            GetClientRect(parent, &mut r);
        }
        let b = Canvas::new(r.right.max(1), r.bottom.max(1));
        let bare = t.bg | 0xff00_0000;
        let show = Show {
            c,
            t: &t,
            now: system::now(),
            song: None,
            charge: load::charge(),
            note: "",
            behind: picture.as_ref().map_or(bare, |p| tone(&p.1)),
        };
        show.ground(&b, picture.as_ref(), false);
        show.words(&b, [0, 0]);
        unsafe {
            let dc = GetDC(parent);
            b.copy_to(dc);
            ReleaseDC(parent, dc);
        }
        std::thread::sleep(Duration::from_millis(1000))
    }
}
/// Dónde se ajusta el protector.
pub fn explain() {
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(tr!(
                "Se ajusta en VEIL: Personalización → Widgets → Vista de reposo."
            ))
            .as_ptr(),
            wide(tr!("VEIL · Reposo")).as_ptr(),
            MB_ICONINFORMATION,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn after(t: Instant, ms: u64) -> Instant {
        t + Duration::from_millis(ms)
    }
    #[test]
    fn enters_only_when_nobody_is_there() {
        let mut j = Judge::default();
        let min = |n: u64| Duration::from_secs(n * 60);
        assert!(!j.enters(min(600), 7, 0, false), "con cero no entra nunca");
        assert!(!j.enters(min(4), 7, 5, false));
        assert!(j.enters(min(5), 7, 5, false));
        assert!(!j.enters(min(5), 7, 5, true), "con un video tampoco");
        let start = Instant::now();
        j.start([0, 0], start);
        assert!(!j.enters(min(9), 7, 5, false), "ya está abierta");
        // Se apagó la pantalla: sin que nadie toque nada, no vuelve a aparecer.
        j.end(&Rest::default(), 7, after(start, 1000));
        assert!(!j.enters(min(30), 7, 5, false));
        assert!(j.enters(min(5), 8, 5, false));
    }
    #[test]
    fn small_moves_do_not_close_it() {
        let mut j = Judge::default();
        let start = Instant::now();
        assert!(!j.leaves(Input::Key, start));
        j.start([100, 100], start);
        for what in [Input::Key, Input::Click, Input::Move([900, 900])] {
            assert!(!j.leaves(what, after(start, 399)), "{what:?}");
        }
        // La mano que la abrió terminó de moverse en 900: se cuenta desde ahí.
        let late = after(start, 500);
        assert!(!j.leaves(Input::Move([912, 900]), late));
        assert!(!j.leaves(Input::Move([908, 908]), late));
        assert!(j.leaves(Input::Move([913, 900]), late));
        assert!(j.leaves(Input::Key, late) && j.leaves(Input::Click, late));
    }
    #[test]
    fn locks_after_the_grace() {
        let start = Instant::now();
        for (lock, ms, locks) in [
            ("never", 60_000, false),
            ("after", 4_999, false),
            ("after", 5_000, true),
            ("now", 4_000, false),
            ("now", 6_000, true),
        ] {
            let mut j = Judge::default();
            j.start([0, 0], start);
            let r = Rest {
                lock: lock.into(),
                ..Default::default()
            };
            assert_eq!(j.end(&r, 1, after(start, ms)), locks, "{lock} {ms}");
            assert!(j.open.is_none());
        }
    }
    #[test]
    fn it_never_stays_still() {
        for i in 0..32 {
            let (a, b) = (shift(i), shift(i + 1));
            assert_eq!((a[0] - b[0]).abs() + (a[1] - b[1]).abs(), 8, "{i}");
        }
        let places: std::collections::HashSet<_> = (0..8).map(shift).collect();
        assert_eq!(places.len(), 8);
    }
    #[test]
    fn windows_calls() {
        let ask = |exe: &str, args: &[&str]| {
            let args: Vec<_> = args.iter().map(|a| (*a).to_owned()).collect();
            call(exe, &args)
        };
        let scr = r"C:\x\VEIL reposo.scr";
        assert_eq!(ask(scr, &["/S"]), Some(Call::Show));
        assert_eq!(ask(scr, &["/p", "1234"]), Some(Call::Sample(1234)));
        assert_eq!(ask(scr, &["/P:55"]), Some(Call::Sample(55)));
        assert_eq!(ask(scr, &["/c:77"]), Some(Call::Settings));
        assert_eq!(ask(scr, &[]), Some(Call::Settings));
        assert_eq!(ask(r"C:\x\veil.exe", &[]), None);
        assert_eq!(ask(r"C:\x\veil.exe", &["--preview"]), None);
    }
    #[test]
    fn fits_any_screen() {
        draw::init();
        let mut c = Config::factory();
        c.rest.blocks = BLOCKS.map(|b| b.1.into()).to_vec();
        assert!(c.rest.valid());
        let song = media::sample();
        let t = Theme::new(&c, "");
        for layout in ["center", "left", "corner"] {
            c.rest.layout = layout.into();
            for [w, h] in [[152, 112], [1280, 720], [1080, 1920], [3440, 1440]] {
                let b = Canvas::new(w, h);
                let show = Show {
                    c: &c,
                    t: &t,
                    now: system::now(),
                    song: Some(&song),
                    charge: Charge {
                        percent: Some(40),
                        plugged: true,
                        left: None,
                    },
                    note: "uno\n\ndos\ntres\ncuatro\ncinco\nseis\nsiete",
                    behind: 0xff10_1010,
                };
                show.ground(&b, None, false);
                for (i, moved) in (0..8).map(shift).enumerate() {
                    for ([x, y, cw, ch], _) in show.words(&b, moved) {
                        let inside = x >= 0 && y >= 0 && x + cw <= w && y + ch <= h;
                        assert!(inside, "{layout} {w}×{h} {i}: {x},{y} {cw}×{ch}");
                    }
                }
            }
        }
        c.rest.blocks.clear();
        let show = Show {
            c: &c,
            t: &t,
            now: system::now(),
            song: Some(&song),
            charge: Charge::default(),
            note: "",
            behind: 0,
        };
        assert!(show.words(&Canvas::new(800, 600), [0, 0]).is_empty());
    }
}
