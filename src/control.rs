//! Lo que hace la aplicación con los controles: abrirlos, obedecerlos y contar lo que cambió.
use crate::{
    audio::{self, Audio},
    blue, drives, light, mixer,
    osd::Show,
    output,
    panel::{self, Action, Page, Slider, Tap},
    quick::{Draft, Order, Quick, Tile, Way, Worker, PATIENCE},
    shell, short, system, uia, Ui,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub const LATE: usize = 21;
/// Sin lectura todavía.
const NONE: u8 = 255;
/// Escucha el brillo del panel mientras el indicador muestre también lo ajeno.
struct Glare {
    stop: Arc<AtomicBool>,
    value: Arc<AtomicU8>,
}
impl Glare {
    fn new(dock: isize) -> Self {
        let own = Self {
            stop: Arc::default(),
            value: Arc::new(AtomicU8::new(NONE)),
        };
        let (stop, value) = (own.stop.clone(), own.value.clone());
        std::thread::spawn(move || {
            use windows::Win32::System::Com::*;
            let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            light::listen(
                || stop.load(Ordering::Relaxed),
                |v| {
                    value.store(v, Ordering::Relaxed);
                    crate::events::ready(dock)
                },
            );
            if ready {
                unsafe { CoUninitialize() }
            }
        });
        own
    }
}
impl Drop for Glare {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
/// Hilos y memoria de los controles.
#[derive(Default)]
pub struct Control {
    processes: Option<std::sync::mpsc::Receiver<Option<Vec<crate::processes::Row>>>>,
    pub audio: Option<Audio>,
    pub worker: Option<Worker>,
    mixer: Option<mixer::Watch>,
    glare: Option<Glare>,
    pub blue: Option<blue::Blue>,
    outputs: Option<output::Watch>,
    drives: Option<drives::Drives>,
    /// Último brillo cambiado desde VEIL: el aviso de Windows llega después.
    dimmed: Option<Instant>,
    /// Hay que mostrar el brillo cuando el hilo lo diga.
    dimming: bool,
    caps: Option<bool>,
    /// Canción que ya se contó y cuándo se pidió cambiarla.
    song: Option<(String, String)>,
    skipped: Option<Instant>,
}
fn caps() -> bool {
    unsafe { GetKeyState(VK_CAPITAL as i32) & 1 != 0 }
}
impl Ui {
    pub fn start_control(&mut self) {
        self.control = Control {
            audio: Some(Audio::new(self.dock as isize)),
            ..Default::default()
        };
        self.control_changed();
        self.arrow_keys();
        self.notices_changed()
    }
    /// Lo que depende de la configuración del indicador.
    pub fn control_changed(&mut self) {
        let all = self.c.osd.on && self.c.osd.always;
        self.control.caps = all.then(caps);
        if all != self.control.glare.is_some() {
            self.control.glare = all.then(|| Glare::new(self.dock as isize))
        }
        if !self.c.osd.on {
            self.pill.hide()
        }
    }
    pub fn stop_control(&mut self) {
        self.control = Control::default();
        self.panel.quick.draft = None;
        self.stop_notices();
        self.pill.hide()
    }
    /// Una página recién elegida: pone en marcha lo que necesita y apaga lo de la anterior.
    pub fn enter_page(&mut self, page: Page) {
        let dock = self.dock as isize;
        if page == Page::Processes {
            self.panel.status = tr!("Leyendo aplicaciones…").into();
            self.control
                .processes
                .get_or_insert_with(|| crate::processes::read(dock));
        }
        if matches!(page, Page::Controls | Page::Bluetooth) {
            let worker = self.control.worker.get_or_insert_with(|| Worker::new(dock));
            worker.send(Order::Watch(true));
            self.panel.quick.fresh = true
        }
        if page == Page::Bluetooth {
            let own = &mut self.control.blue;
            own.get_or_insert_with(|| blue::Blue::new(dock));
        }
        if page == Page::Output {
            let own = &mut self.control.outputs;
            own.get_or_insert_with(|| output::Watch::new(dock));
        }
        if page == Page::Eject {
            let own = self.control.drives.take();
            let own = own.unwrap_or_else(|| drives::Drives::new(dock));
            self.panel.drives = self.named_drives(own.state());
            self.control.drives = Some(own)
        }
        if page == Page::Mixer {
            self.control
                .mixer
                .get_or_insert_with(|| mixer::Watch::new(dock));
        }
        if page == Page::Notices {
            self.watch_notices()
        }
        if page == Page::Weather {
            self.weather_page()
        }
        if page == Page::Spaces {
            self.panel.profiles = crate::profiles::list();
            self.fill_spaces()
        }
        if matches!(page, Page::Timer | Page::Controls) {
            self.short_notes();
            self.tempo_wait()
        }
        self.panel.settle(&self.c)
    }
    pub fn leave_page(&mut self, next: Option<Page>) {
        // Cerrar la ventana con el editor de colores abierto también guarda. Lo demás es de los paneles.
        if self.framed {
            return self.keep_draft();
        }
        if self.panel.page == Page::Processes {
            self.panel.processes.clear();
            if next != Some(Page::Processes) {
                self.control.processes = None;
            }
        }
        if self.panel.page == Page::Notices && next != Some(Page::Notices) {
            self.unwatch_notices()
        }
        if self.panel.page == Page::Note && next != Some(Page::Note) {
            self.close_note()
        }
        if !matches!(next, Some(Page::Controls | Page::Bluetooth)) {
            if let Some(w) = &self.control.worker {
                w.send(Order::Watch(false))
            }
        }
        if next != Some(Page::Bluetooth) {
            self.control.blue = None;
            self.panel.blue = Default::default();
            self.panel.forget = None
        }
        if next != Some(Page::Output) {
            self.control.outputs = None;
            self.panel.outputs = Default::default()
        }
        // Mientras saca uno, sigue: avisa al terminar.
        if next != Some(Page::Eject) && self.panel.drives.busy.is_none() {
            self.control.drives = None;
            self.panel.drives = Default::default()
        }
        if next != Some(Page::Controls) {
            self.panel.quick.draft = None;
            self.panel.quick.ask = None
        }
        if next != Some(Page::Mixer) {
            self.control.mixer = None;
            self.panel.mix.clear()
        }
    }
    /// Redibuja la página y, si cambió de alto, la vuelve a ubicar.
    pub fn refit(&mut self) {
        let old = self.panel.size();
        self.panel.settle(&self.c);
        if old != self.panel.size() {
            self.card_layout()
        }
        self.panel()
    }
    /// Está abierta, aunque lo de ahora sea otra cosa. Personalización vive en su ventana.
    pub fn on_page(&self, page: Page) -> bool {
        if page.rows() {
            return self.window_up() && self.page_at(true) == page;
        }
        self.float_on() && !self.view_on() && self.page_at(false) == page
    }
    /// Lo que dejaron listo los hilos.
    pub fn control_ready(&mut self) {
        if let Some(rows) = self
            .control
            .processes
            .as_ref()
            .and_then(|r| r.try_recv().ok())
        {
            self.control.processes = None;
            if self.on_page(Page::Processes) {
                self.panel.status = match &rows {
                    None => tr!("No se pudo leer la lista de procesos"),
                    Some(v) if v.is_empty() => tr!("Sin resultados"),
                    _ => "",
                }
                .into();
                self.panel.processes = rows.unwrap_or_default();
                self.panel()
            }
        }
        self.sound_ready();
        if let Some(r) = self.control.worker.as_ref().and_then(Worker::take) {
            if std::mem::take(&mut self.control.dimming) {
                if let Some(l) = r.lights.first() {
                    self.osd(Show::Light(l.value), true)
                }
            }
            let held = match self.sliding {
                Some((Slider::Light(i), _)) => self.panel.quick.reading.lights.get(i).cloned(),
                _ => None,
            };
            self.panel.quick.learn(r);
            if let Some(l) = held {
                let lights = &mut self.panel.quick.reading.lights;
                if let Some(now) = lights.iter_mut().find(|o| o.id == l.id) {
                    *now = l
                }
            }
            if self.on_page(Page::Controls) || self.on_page(Page::Bluetooth) {
                self.refit()
            }
        }
        if let Some(now) = self.control.blue.as_ref().map(blue::Blue::state) {
            if now != self.panel.blue {
                self.panel.blue = now;
                if self.on_page(Page::Bluetooth) {
                    self.refit()
                }
            }
        }
        if let Some(now) = self.control.outputs.as_ref().map(output::Watch::state) {
            if now != self.panel.outputs {
                self.panel.outputs = now;
                if self.on_page(Page::Output) {
                    self.refit()
                }
            }
        }
        if let Some(now) = self.control.drives.as_ref().map(drives::Drives::state) {
            let now = self.named_drives(now);
            if now != self.panel.drives {
                let old = std::mem::replace(&mut self.panel.drives, now);
                let page = self.on_page(Page::Eject);
                if page {
                    self.refit()
                }
                if old.busy.is_some() && self.panel.drives.busy.is_none() {
                    self.ejected(page)
                }
            }
        }
        if let Some(rows) = self.control.mixer.as_ref().map(mixer::Watch::rows) {
            let rows: Vec<_> = rows.into_iter().map(|r| (self.voice(&r), r)).collect();
            let rows: Vec<_> = rows.into_iter().map(|(name, r)| (r, name)).collect();
            if rows != self.panel.mix && !matches!(self.sliding, Some((Slider::Mix(_), _))) {
                self.panel.mix = rows;
                if self.on_page(Page::Mixer) {
                    self.refit()
                }
            }
        }
        let bright = self.control.glare.as_ref();
        let bright = bright.map_or(NONE, |g| g.value.swap(NONE, Ordering::Relaxed));
        let own = self
            .control
            .dimmed
            .is_some_and(|t| t.elapsed().as_millis() < 1500);
        if bright != NONE && !own {
            self.osd(Show::Light(bright), false)
        }
    }
    fn sound_ready(&mut self) {
        let Some(audio) = &self.control.audio else {
            return;
        };
        let (now, fresh, moved) = (audio.now(), audio.fresh(), audio.moved());
        if let Some((name, worn)) = moved {
            self.island_output(name, worn)
        }
        if fresh.is_none() && now == self.panel.quick.sound {
            return;
        }
        self.panel.quick.sound = now;
        if let Some(s) = now {
            self.panel.system.sound = system::level(s.value, s.muted);
            self.desk_outside();
            self.topbar();
            if let Some(own) = fresh {
                self.osd(Show::Volume(s), own)
            }
        }
        if self.on_page(Page::Controls) {
            self.refit()
        }
    }
    /// Nombre de una aplicación del mezclador.
    fn voice(&self, r: &mixer::Row) -> String {
        if r.path.is_empty() {
            return tr!("Sonidos de Windows").into();
        }
        self.called(&r.key, &r.path)
    }
    /// Cómo se llama el programa de esta ruta.
    fn called(&self, key: &str, path: &str) -> String {
        let low = path.to_lowercase();
        let known = self.apps.iter().find(|a| a.key == key || a.key == low);
        known.map_or_else(
            || {
                let name = shell::stem(path);
                let mut letters = name.chars();
                let first = letters.next().map(|c| c.to_uppercase().to_string());
                first.unwrap_or_default() + letters.as_str()
            },
            |a| a.name.clone(),
        )
    }
    /// Volumen general: cero silencia, el resto suma.
    pub fn volume(&mut self, delta: i32) {
        let Some(audio) = &self.control.audio else {
            return;
        };
        let Some(now) = audio.now() else { return };
        audio.send(if delta == 0 {
            audio::Order::Mute
        } else {
            audio::Order::Step(delta)
        });
        // En un extremo Windows no avisa: no cambió nada.
        if delta > 0 && now.value == 100 || delta < 0 && now.value == 0 {
            self.osd(Show::Volume(now), true)
        }
    }
    /// Brillo de la primera pantalla, desde un atajo.
    pub fn brighten(&mut self, delta: i32) {
        let dock = self.dock as isize;
        let worker = self.control.worker.get_or_insert_with(|| Worker::new(dock));
        worker.send(Order::Dim(delta));
        self.control.dimming = true;
        self.control.dimmed = Some(Instant::now())
    }
    pub fn slide_control(&mut self, k: Slider, f: f32) {
        let value = (f * 100.).round() as u8;
        match k {
            Slider::Volume => {
                if let (Some(audio), Some(s)) = (&self.control.audio, &mut self.panel.quick.sound) {
                    s.value = value;
                    audio.send(audio::Order::Set(value))
                }
            }
            Slider::Light(i) => self.shine(i, value),
            Slider::Mix(i) => {
                if let (Some(m), Some((row, _))) = (&self.control.mixer, self.panel.mix.get_mut(i))
                {
                    row.level.value = value;
                    m.send(&row.key, mixer::Change::Set(value))
                }
            }
            _ => {}
        }
    }
    fn shine(&mut self, i: usize, value: u8) {
        let light = self.panel.quick.reading.lights.get_mut(i);
        if let (Some(l), Some(w)) = (light, &self.control.worker) {
            l.value = value;
            w.send(Order::Light(l.id.clone(), value));
            self.control.dimmed = Some(Instant::now())
        }
    }
    /// Valor del deslizador antes de moverlo, para volver con Esc.
    pub fn level_of(&self, k: Slider) -> Option<u8> {
        match k {
            Slider::App => self.panel.music.volume.as_ref().map(|(_, l)| l.value),
            Slider::Volume => self.panel.quick.sound.map(|s| s.value),
            Slider::Light(i) => self.panel.quick.reading.lights.get(i).map(|l| l.value),
            Slider::Mix(i) => self.panel.mix.get(i).map(|r| r.0.level.value),
            _ => None,
        }
    }
    pub fn turn_control(&mut self, k: Slider, by: i32) {
        match k {
            Slider::Volume => self.action(Action::Volume(2 * by)),
            Slider::Light(i) => self.quick(Tap::Light(i, 5 * by)),
            Slider::Mix(i) => self.quick(Tap::App(i, 2 * by)),
            _ => {}
        }
    }
    pub fn quick(&mut self, what: Tap) {
        let now = Instant::now();
        match what {
            Tap::Flip(t) => return self.flip(t),
            Tap::Detail(t) => return self.detail(t),
            Tap::Yes => {
                if let Some(Order::Turn(t, _)) = self.panel.quick.ask.take().map(|a| a.order) {
                    let order = self.panel.quick.start(t, now);
                    self.wait_for(order)
                }
            }
            Tap::No => self.panel.quick.ask = None,
            Tap::Edit => {
                self.panel.quick.ask = None;
                self.panel.keyboard = None;
                self.panel.quick.draft = Some(Draft {
                    list: self.c.quick.list(),
                })
            }
            Tap::Cancel => self.panel.quick.draft = None,
            Tap::Save => {
                if let Some(d) = self.panel.quick.draft.take() {
                    let mut c = self.c.clone();
                    c.quick.store(&d.list);
                    self.save(c)
                }
            }
            Tap::Factory | Tap::Add(_) | Tap::Remove(_) | Tap::Size(_) => {
                if let Some(d) = &mut self.panel.quick.draft {
                    match what {
                        Tap::Factory => d.list = Quick::default().list(),
                        Tap::Add(t) => d.list.push((t, false)),
                        Tap::Remove(t) => d.list.retain(|v| v.0 != t),
                        Tap::Size(t) => {
                            for v in d.list.iter_mut().filter(|v| v.0 == t) {
                                v.1 = !v.1
                            }
                        }
                        _ => {}
                    }
                }
            }
            Tap::Hold(_) => {}
            Tap::Light(i, by) => {
                if let Some(l) = self.panel.quick.reading.lights.get(i) {
                    let to = (l.value as i32 + by).clamp(0, 100) as u8;
                    self.shine(i, to)
                }
            }
            Tap::App(i, by) => {
                let change = mixer::Change::Step(by);
                if let (Some(m), Some((row, _))) = (&self.control.mixer, self.panel.mix.get(i)) {
                    m.send(&row.key, change)
                }
            }
            Tap::MuteApp(i) => {
                if let (Some(m), Some((row, _))) = (&self.control.mixer, self.panel.mix.get(i)) {
                    m.send(&row.key, mixer::Change::Mute)
                }
            }
        }
        if self.opened() {
            self.refit()
        }
    }
    /// Lo que se le pide a un aparato Bluetooth desde su página.
    pub fn blue(&mut self, what: panel::Blue) {
        use panel::Blue as Do;
        let Some(own) = &self.control.blue else {
            return;
        };
        match what {
            Do::Search(on) => {
                own.send(blue::Order::Search(on));
                self.panel.blue.searching = on
            }
            Do::Ask(id, blue::Work::Forget) if self.panel.forget.as_ref() != Some(&id) => {
                self.panel.forget = Some(id)
            }
            Do::Ask(id, work) => {
                self.panel.forget = None;
                own.send(blue::Order::Ask(id.clone(), work));
                self.panel.blue.busy = Some((id, work));
                self.panel.blue.said.clear()
            }
            Do::Keep => self.panel.forget = None,
            Do::Match(yes) => {
                own.answer(yes);
                self.panel.blue.pin = None
            }
        }
        self.refit()
    }
    /// Con los nombres de los programas en lugar de sus rutas.
    fn named_drives(&self, mut s: drives::State) -> drives::State {
        if let Some(h) = &mut s.held {
            for by in &mut h.by {
                *by = self.called(by, by)
            }
        }
        s
    }
    pub fn eject(&mut self, id: &str) {
        let Some(own) = &self.control.drives else {
            return;
        };
        if self.panel.drives.busy.is_none() {
            own.eject(id);
            self.panel.drives.busy = Some(id.into());
            self.panel.drives.held = None;
            self.refit()
        }
    }
    /// Terminó de sacar uno. Con la página a la vista, solo lo dice un lector de pantalla.
    fn ejected(&mut self, page: bool) {
        let s = self.panel.drives.clone();
        if !page {
            self.control.drives = None;
            self.panel.drives = Default::default()
        }
        let text = if let Some(h) = &s.held {
            let d = s.drives.iter().find(|d| d.id == h.id);
            format!("{}: {}", d.map_or(String::new(), |d| d.title()), h.text())
        } else if let Some(o) = s.out.last() {
            say!("Ya podés sacar {}", "You can unplug {}", o.title)
        } else {
            return;
        };
        if page {
            uia::say(self.popup as isize, text)
        } else {
            self.tell("\u{e88e}", &text, None)
        }
    }
    pub fn choose_output(&mut self, id: &str) {
        if let Some(own) = &self.control.outputs {
            own.choose(id)
        }
    }
    /// Manda un cambio del equipo y pone el límite para que Windows lo confirme.
    fn wait_for(&mut self, order: Option<Order>) {
        if let (Some(order), Some(w)) = (order, &self.control.worker) {
            w.send(order);
            self.panel.status.clear();
            unsafe {
                SetTimer(self.dock, LATE, PATIENCE.as_millis() as u32 + 50, None);
            }
        }
    }
    pub fn control_late(&mut self) {
        unsafe {
            KillTimer(self.dock, LATE);
        }
        if let Some(text) = self.panel.quick.late(Instant::now()) {
            self.panel.status = text
        }
        if self.on_page(Page::Controls) || self.on_page(Page::Bluetooth) {
            self.refit()
        }
    }
    fn flip(&mut self, t: Tile) {
        match t {
            Tile::Wifi | Tile::Bluetooth | Tile::Airplane | Tile::Night
                if self.panel.quick.shown(t).is_some() =>
            {
                let online = self.panel.system.net == "Wi-Fi";
                let order = self.panel.quick.press(t, online, Instant::now());
                self.wait_for(order);
                self.refit()
            }
            Tile::Dark => self.action(Action::Toggle(crate::catalog::Toggle::Dark)),
            Tile::Awake if self.short.awake.is_some() => self.short(short::Do::Sleep),
            Tile::Awake => self.short(short::Do::Awake(None)),
            _ => self.detail(t),
        }
    }
    fn detail(&mut self, t: Tile) {
        self.action(match (t, t.way()) {
            (Tile::Wifi, _) => Action::Page(Page::Network),
            (Tile::Bluetooth, _) => Action::Page(Page::Bluetooth),
            (Tile::Output, _) => Action::Page(Page::Output),
            (Tile::Airplane, _) => Action::Launch("ms-settings:network-airplanemode".into()),
            (Tile::Night, _) => Action::Launch("ms-settings:nightlight".into()),
            // Es la lista de pantallas de Windows, no su página de ajustes.
            (Tile::Cast, _) => Action::System(system::Command::Cast),
            (Tile::Dark, _) => Action::Settings(panel::section::LOOK),
            (Tile::Mixer, _) => Action::Page(Page::Mixer),
            (Tile::Notices, _) => Action::Page(Page::Notices),
            (Tile::Spaces, _) => Action::Page(Page::Spaces),
            (Tile::Awake | Tile::Timer, _) => Action::Page(Page::Timer),
            (_, Way::Windows(page)) => Action::Launch(format!("ms-settings:{page}")),
            _ => return,
        })
    }
    /// Teclas de la edición de mosaicos. Las flechas mueven el elegido.
    pub fn tile_key(&mut self, key: u16) -> bool {
        if self.panel.page != Page::Controls || self.panel.quick.draft.is_none() {
            return false;
        }
        let at = self.panel.keyboard.and_then(|i| self.panel.hits.get(i));
        let held = match at {
            Some((_, Action::Quick(Tap::Hold(t)))) => Some(*t),
            _ => None,
        };
        match (key, held) {
            (VK_ESCAPE, _) => self.quick(Tap::Cancel),
            (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN, Some(t)) => {
                let by = match key {
                    VK_LEFT => -1,
                    VK_RIGHT => 1,
                    VK_UP => -2,
                    _ => 2,
                };
                if let Some(d) = &mut self.panel.quick.draft {
                    d.shift(t, by)
                }
                self.refit();
                let own = Action::Quick(Tap::Hold(t));
                self.panel.keyboard = self.panel.hits.iter().position(|h| h.1 == own);
                self.panel()
            }
            (VK_DELETE, Some(t)) => self.quick(Tap::Remove(t)),
            (VK_RETURN | VK_SPACE, Some(t)) => self.quick(Tap::Size(t)),
            _ => return false,
        }
        true
    }
    pub fn drag_tile_over(&mut self, at: (i32, i32)) {
        if let Some((from, old)) = self.panel.moving {
            let to = self.panel.tile_at(at.0, at.1).unwrap_or(old);
            if to != old {
                self.panel.moving = Some((from, to));
                self.panel()
            }
        }
    }
    pub fn drop_tile_at(&mut self, from: usize, to: usize) {
        if let Some(d) = self.panel.quick.draft.as_mut() {
            if from < d.list.len() && to < d.list.len() {
                let tile = d.list.remove(from);
                d.list.insert(to, tile)
            }
        }
        self.refit()
    }
    /// Bloqueo de mayúsculas: sin ganchos de teclado, se mira en el pulso de siempre.
    pub fn control_fast(&mut self) {
        if let Some(old) = self.control.caps {
            let now = caps();
            if now != old {
                self.control.caps = Some(now);
                self.osd(Show::Caps(now), false)
            }
        }
    }
    pub fn skipping(&mut self) {
        self.control.skipped = Some(Instant::now())
    }
    /// Cuenta la canción nueva. La primera que aparece no es un cambio.
    pub fn song_changed(&mut self) {
        let Some(s) = self.media.select(&self.c).filter(|s| s.playing) else {
            return;
        };
        let now = (s.title.clone(), s.artist.clone());
        if s.title.is_empty() || self.control.song.as_ref() == Some(&now) {
            return;
        }
        let first = self.control.song.replace(now).is_none();
        let own = self.control.skipped.take();
        let own = own.is_some_and(|t| t.elapsed().as_secs() < 5);
        if !first {
            let show = Show::Song(Box::new(s.clone()));
            if self.island_song(&show) {
                return;
            }
            self.osd(show, own)
        }
    }
    pub fn osd_frame(&mut self, dt: f32) {
        if self.pill.enter.tick(dt) {
            self.pill.present();
            self.pill.gone()
        }
    }
    pub fn preview_control(&mut self) {
        self.sample_control();
        self.preview_osd();
        self.panel.open(Page::Controls);
        for (name, what) in [
            ("pregunta", Tap::Flip(Tile::Bluetooth)),
            ("editar", Tap::Edit),
        ] {
            self.quick(Tap::No);
            self.quick(what);
            self.panel.settle(&self.c);
            self.card_layout();
            self.panel();
            assert_eq!(self.panel.labels.len(), self.panel.hits.len());
            self.card.save(&format!("Controls-{name}.preview.png"))
        }
        self.panel.quick.draft = None;
        self.panel.quick.ask = None;
        self.panel.open(Page::Notices);
        for (name, on, hide) in [("apagado", false, false), ("oculto", true, true)] {
            self.c.notices.on = on;
            self.c.notices.hide = hide;
            if on {
                self.panel.notices = crate::notices::sample()
            }
            self.card_layout();
            self.panel();
            self.card.save(&format!("Notices-{name}.preview.png"))
        }
        self.c.notices.hide = false;
        self.panel.rules = vec![(0, tr!("Noche tranquila: perfil Concentración").into())];
        self.panel.open(Page::Spaces);
        self.card_layout();
        self.panel();
        self.card.save("Spaces-vacio.preview.png");
        self.sample_spaces();
        self.preview_short();
        for page in [
            Page::Controls,
            Page::Mixer,
            Page::Bluetooth,
            Page::Output,
            Page::Notices,
            Page::Spaces,
        ] {
            self.panel.open(page);
            self.panel.settle(&self.c);
            self.card_layout();
            self.panel();
            self.card.save(&format!("{page:?}.preview.png"))
        }
        self.panel.open(Page::Eject);
        for (i, name) in ["", "-vacio", "-sacando", "-en-uso"].iter().enumerate() {
            self.panel.sample_drives(i);
            self.card_layout();
            self.panel();
            self.card.save(&format!("Eject{name}.preview.png"))
        }
        self.preview_rules()
    }
    /// Carpeta, temporizador, nota y el dock con separadores, Papelera y algo en marcha.
    fn preview_short(&mut self) {
        use crate::{desk::Count, extras};
        let now = Instant::now();
        let (c, apps) = (self.c.clone(), self.apps.clone());
        self.panel.folder = extras::sample();
        self.panel.sheet = Some(crate::desk::Sheet::open("vista-previa"));
        for (name, page) in [
            ("Folder", Page::Folder),
            ("Timer", Page::Timer),
            ("Timer-corriendo", Page::Timer),
            ("Note", Page::Note),
        ] {
            match name {
                "Timer-corriendo" => {
                    self.short.count = Some(Count::begin(25, true, now));
                    self.short.awake = Some(Some(now + Duration::from_secs(80 * 60)));
                    self.short_notes()
                }
                // Se escribe en memoria: la vista previa no guarda nada.
                "Note" => {
                    let text =
                        tr!("Comprar pan\n[x] Llamar a la imprenta\n[ ] Enviar el presupuesto");
                    let s = self.panel.sheet.as_mut().unwrap();
                    s.editor().paste(text);
                }
                _ => {}
            }
            self.panel.open(page);
            self.panel.settle(&self.c);
            self.card_layout();
            self.panel();
            self.card.save(&format!("{name}.preview.png"))
        }
        self.panel.sheet = None;
        let own = [
            extras::DOWNLOADS,
            "separador:1",
            "accion:reposo.abrir",
            extras::BIN,
        ];
        self.apps.truncate(4);
        self.apps.insert(2, extras::entry("separador:2").unwrap());
        self.apps
            .extend(own.iter().filter_map(|p| extras::entry(p)));
        self.m.bin = Some(tr!("Papelera · 3 elementos").into());
        self.dock_in.set(true, false);
        for edge in ["bottom", "left"] {
            self.c.dock_edge = edge.into();
            self.layout();
            self.m.hover = Some(self.l.count as f32 - 1.);
            self.l.tick(&mut self.m, &self.c, 1.);
            self.render();
            self.canvas.save(&format!("dock-extras-{edge}.preview.png"))
        }
        (self.c, self.apps) = (c, apps);
        (self.short.count, self.short.awake) = (None, None);
        self.short_notes();
        self.m.hover = None;
        self.layout();
        self.render()
    }
    /// La sección de Personalización y la edición de una regla.
    fn preview_rules(&mut self) {
        use crate::panel::{section::CONTROL, Pick, View};
        self.panel.open(Page::Settings);
        self.fill_settings();
        self.panel.section = CONTROL;
        for (name, view, part) in [
            ("", View::Rows, 0),
            ("-medio", View::Rows, 1),
            ("-fin", View::Rows, 2),
            ("-regla", View::Rule(0), 0),
            ("-elegir", View::Pick(Pick::Rule(0)), 0),
        ] {
            self.panel.view = view;
            self.panel.scroll = 0;
            self.card_layout();
            self.panel();
            for _ in 0..part {
                self.panel.scroll_by(self.panel.height);
                self.panel()
            }
            self.card.save(&format!("Controles{name}.preview.png"))
        }
        self.panel.view = View::Rows
    }
    fn sample_spaces(&mut self) {
        use crate::spaces::Space;
        for (name, profile, apps) in [
            (
                tr!("Trabajo"),
                "cristal",
                tr!("Editor, Terminal, Navegador"),
            ),
            (tr!("Música"), "", tr!("Reproductor, Notas")),
        ] {
            self.c.spaces.push(Space {
                name: name.into(),
                profile: profile.into(),
                windows: vec![],
            });
            self.panel.space_apps.push(apps.into())
        }
        self.panel.profiles = crate::profiles::list();
        self.panel.spaces.text = tr!("«Trabajo» está listo").into();
        self.panel.spaces.undo = true
    }
    /// Datos inventados para las vistas previas de los controles.
    pub fn sample_control(&mut self) {
        use crate::quick::{Device, Reading};
        self.panel.quick.sound = Some(audio::Sound {
            value: 64,
            muted: false,
        });
        self.panel.quick.learn(Reading {
            wifi: Some(true),
            bluetooth: Some(true),
            airplane: Some(false),
            night: Some(false),
            output: Some(tr!("Auriculares").into()),
            devices: vec![Device {
                name: tr!("Auriculares").into(),
                battery: Some(80),
            }],
            lights: vec![light::Light {
                id: "panel".into(),
                name: tr!("Brillo").into(),
                value: 80,
            }],
        });
        self.panel.blue = blue::sample();
        self.panel.outputs = output::sample();
        self.panel.mix = [
            (tr!("Navegador"), 82, 14),
            (tr!("Reproductor"), 40, 20),
            ("", 60, 0),
        ]
        .map(|(name, value, peak)| {
            let row = mixer::Row {
                key: name.to_lowercase(),
                path: if name.is_empty() {
                    String::new()
                } else {
                    format!(r"C:\{name}.exe")
                },
                level: mixer::Level {
                    value,
                    muted: value == 40,
                },
                peak,
            };
            let name = if name.is_empty() {
                tr!("Sonidos de Windows")
            } else {
                name
            };
            (row, name.to_owned())
        })
        .into();
    }
}
