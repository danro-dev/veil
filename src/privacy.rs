//! Privacidad: qué lee VEIL, con su interruptor, y borrar lo que anotó. Solo sale del equipo lo que
//! usan el clima, los calendarios suscritos y las Conexiones, que vienen apagados.
use crate::{catalog::Toggle, events, media, paths, rank, setup, shell, wallpaper, Config, Ui};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Privacy {
    /// Lista, títulos y programas de las ventanas abiertas.
    pub windows: bool,
    /// Lo que publican los reproductores.
    pub music: bool,
}
impl Default for Privacy {
    fn default() -> Self {
        Self {
            windows: true,
            music: true,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    /// Apaga todas las fuentes a la vez.
    Nothing,
    /// Pregunta antes de borrar.
    Ask,
    Keep,
    Wipe,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Wipe {
    #[default]
    No,
    Ask,
    Busy,
}
/// Cada fuente, cómo se llama en la página y dónde queda lo leído.
pub const SOURCES: [(Toggle, &str, &str); 19] = [
    (Toggle::Windows, "Ventanas abiertas", "Solo en memoria"),
    (Toggle::Music, "Música", "Solo en memoria"),
    (Toggle::Spectrum, "Ritmo de lo que suena", "Solo en memoria"),
    (Toggle::Files, "Buscar en tus archivos", "Índice de Windows"),
    (Toggle::Recent, "Archivos recientes", "Los de Windows"),
    (Toggle::Clipboard, "Portapapeles", "Solo en memoria"),
    (Toggle::Notices, "Avisos", "Los de Windows"),
    (Toggle::History, "Lo que más abrís", "En tu carpeta"),
    (
        Toggle::Weather,
        "El clima de tu ciudad",
        "Se lo pide a Open-Meteo",
    ),
    (
        Toggle::Mind,
        "Lo que le preguntás al asistente",
        "Va al servicio elegido",
    ),
    (
        Toggle::MindNotes,
        "Tus notas y tareas, para el asistente",
        "Va al servicio elegido",
    ),
    (
        Toggle::MindAgenda,
        "Tu calendario, para el asistente",
        "Va al servicio elegido",
    ),
    (
        Toggle::MindMachine,
        "Cómo está este equipo, para el asistente",
        "Va al servicio elegido",
    ),
    (
        Toggle::MindWeb,
        "Lo que el asistente busca en internet",
        "Va al servicio o a Wikipedia",
    ),
    (
        Toggle::MindTalk,
        "Micrófono, al terminar de contestar",
        "Solo en memoria",
    ),
    (
        Toggle::Hooks,
        "Avisos de otros programas",
        "Solo en memoria",
    ),
    (Toggle::Flows, "Flujos de n8n", "Los pide a tu n8n"),
    (Toggle::Topics, "Tema de ntfy", "Lo pide a ese servidor"),
    (
        Toggle::Updates,
        "Si salió otra versión de VEIL",
        "Se lo pregunta a GitHub",
    ),
];
/// Lo que VEIL anotó. Es una lista cerrada: en modo portable la carpeta es también la del programa.
/// El aspecto que armó la persona se queda: ajustes, temas, perfiles, iconos y escenas.
const FILES: [&str; 8] = [
    "uso.toml",
    "medicion.toml",
    "arranques.toml",
    "compatibilidad.toml",
    "bienvenida.toml",
    "ventana.toml",
    "actualizacion.toml",
    "veil.log",
];
const FOLDERS: [&str; 3] = ["cache", "copias", "notas"];

/// Borra lo anotado. Devuelve lo que no se pudo.
fn wipe(root: &Path, spare: &[PathBuf]) -> Vec<String> {
    let mut left = vec![];
    for name in FILES {
        let file = root.join(name);
        if fs::remove_file(&file).is_err() && file.exists() {
            left.push(file.display().to_string())
        }
    }
    for name in FOLDERS {
        let dir = root.join(name);
        // Un enlace apunta afuera: lo de ahí no es de VEIL.
        if fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            left.extend(setup::clear(&dir, spare));
            let _ = fs::create_dir_all(&dir);
        }
    }
    left
}
/// El fondo puesto y, si es de VEIL, el que había antes: borrarlos dejaría el escritorio en negro.
fn spared(root: &Path) -> Vec<PathBuf> {
    let mut out = wallpaper::in_use(root);
    if !out.is_empty() {
        let old = fs::read_dir(root.join("copias")).into_iter().flatten();
        let old = old.flatten().map(|f| f.path());
        out.extend(old.filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("fondo-original")
        }))
    }
    out
}
impl Config {
    pub fn read_nothing(&mut self) {
        self.privacy = Privacy {
            windows: false,
            music: false,
        };
        self.scenes.spectrum = false;
        self.recent_files = false;
        self.updates = false;
        self.search.files = false;
        self.search.clipboard = false;
        self.search.history = false;
        self.notices.on = false;
        self.weather.on = false;
        self.mind.on = false;
        self.mind.forbid();
        self.mind.talk = false;
        self.hooks.on = false;
        self.hooks.flows = false;
        self.hooks.topics = false
    }
}
impl Ui {
    pub fn privacy_do(&mut self, what: Do) {
        match what {
            Do::Nothing => {
                let mut c = self.c.clone();
                c.read_nothing();
                return self.replace(c);
            }
            Do::Ask => self.panel.wipe = Wipe::Ask,
            Do::Keep => self.panel.wipe = Wipe::No,
            Do::Wipe => self.wipe(),
        }
        self.panel()
    }
    /// Enciende o apaga lo que lee el reproductor según lo que diga la persona.
    pub fn sync_player(&mut self) {
        if self.c.privacy.music {
            if self.player.is_none() && self.sampler.is_some() {
                self.player = Some(media::Player::start(self.dock as isize))
            }
        } else if self.player.take().is_some() || !self.media.sessions.is_empty() {
            self.media = Default::default();
            self.last_music = None;
            self.sync_music();
            self.stage.music(None);
            self.desk_music();
            self.rest_music();
            self.song_changed();
            crate::draw::retain_covers(&self.media)
        }
    }
    /// Una ventana de alguien y no el escritorio. Sin permiso para verlas, alcanza con su clase.
    pub fn someones(&self, h: isize) -> bool {
        if shell::seen() {
            let windows = |a: &shell::Entry| a.windows.iter().any(|w| w.id.hwnd == h);
            return self.apps.iter().any(windows);
        }
        let class = shell::class(h as _);
        !matches!(class.as_str(), "" | "Progman" | "WorkerW" | "VeilNative")
    }
    fn wipe(&mut self) {
        if self.panel.wipe != Wipe::Ask {
            return;
        }
        // Un widget o una nota abierta volverían a escribir lo que se está borrando.
        self.stop_typing(false);
        self.close_note();
        self.desk.tiles.clear();
        self.desk_save();
        self.view.search.usage = rank::Usage::default();
        self.view.search.clips.forget();
        self.hooks_forget();
        self.panel.wipe = Wipe::Busy;
        let (tx, rx) = channel();
        let dock = self.dock as isize;
        self.wiped = Some(rx);
        std::thread::spawn(move || {
            use windows::Win32::System::Com::*;
            let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            let root = paths::root();
            let _ = tx.send(wipe(root, &spared(root)));
            if ready {
                unsafe { CoUninitialize() }
            }
            events::ready(dock)
        });
    }
    pub fn wipe_ready(&mut self) -> bool {
        let Some(left) = self.wiped.as_ref().and_then(|w| w.try_recv().ok()) else {
            return false;
        };
        self.wiped = None;
        self.panel.wipe = Wipe::No;
        self.panel.status = match left.len() {
            0 => tr!("Datos borrados").into(),
            n => say!("Datos borrados, salvo {n} en uso: se van al cerrar la escena o el fondo", "Data deleted, except {n} in use: they go when you close the scene or the wallpaper"),
        };
        self.desk_sync();
        if self.sampler.is_some() {
            self.watch_apps()
        }
        true
    }
}
pub type Wiped = Receiver<Vec<String>>;

#[test]
fn only_what_was_noted_goes() {
    let dir = std::env::temp_dir().join(format!("veil-privacidad-{}", std::process::id()));
    let put = |name: &str| {
        let file = dir.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, name).unwrap()
    };
    // La carpeta de datos portable es la del programa: también están el ejecutable y lo ajeno.
    let own = [
        "config.toml",
        "temas/mio.toml",
        "perfiles/tarde.toml",
        "iconos/uno.png",
        "escenas/lluvia/index.html",
        "veil.exe",
        "veil.taskbar.state",
        "src/main.rs",
        "documento.docx",
        "copias/fondo-original.toml",
        "copias/fondo-original-0.jpg",
    ];
    let noted = [
        "uso.toml",
        "veil.log",
        "bienvenida.toml",
        "ventana.toml",
        "notas/tasks.txt",
        "cache/apps.toml",
        "cache/webview/a/b.bin",
        "copias/ultima-valida.toml",
    ];
    own.iter().chain(&noted).for_each(|n| put(n));
    let spare = ["copias/fondo-original.toml", "copias/fondo-original-0.jpg"];
    let left = wipe(&dir, &spare.map(|n| dir.join(n)));
    assert!(left.is_empty(), "{left:?}");
    for name in own {
        assert!(dir.join(name).exists(), "se borró {name}")
    }
    for name in noted {
        assert!(!dir.join(name).exists(), "quedó {name}")
    }
    // Otra vez, sin nada anotado, no falla.
    assert!(wipe(&dir, &[]).is_empty());
    assert!(!dir.join("copias/fondo-original.toml").exists());
    assert!(dir.join("notas").is_dir());
    fs::remove_dir_all(dir).unwrap()
}
#[test]
fn nothing_is_read_when_all_is_off() {
    let mut c = Config::factory();
    assert!(SOURCES.iter().any(|s| s.0.get(&c)));
    c.read_nothing();
    assert!(SOURCES.iter().all(|s| !s.0.get(&c)));
    // Un perfil cambia el aspecto, nunca lo que se puede leer.
    assert!(c.validate().is_ok() && !Toggle::Windows.get(&c));
}
