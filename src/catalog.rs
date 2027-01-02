use crate::{
    knob::Knob,
    panel::{section, Action, Do, Page, Wall},
    system::Command,
    Config,
};
/// Páginas de la configuración de Windows: nombre, dirección y otras palabras.
pub const PAGES: [(&str, &str, &str); 38] = [
    (
        "Bluetooth y dispositivos",
        "bluetooth",
        "auriculares teclado inalámbrico",
    ),
    (
        "Pantalla en Windows",
        "display",
        "monitor resolución brillo escala",
    ),
    ("Luz nocturna", "nightlight", "pantalla cálida ojos"),
    (
        "Sonido en Windows",
        "sound",
        "audio micrófono salida entrada",
    ),
    (
        "Notificaciones de Windows",
        "notifications",
        "avisos no molestar",
    ),
    ("Inicio y suspensión", "powersleep", "energía batería"),
    ("Batería en Windows", "batterysaver", "energía ahorro"),
    ("Almacenamiento", "storagesense", "disco espacio limpiar"),
    ("Multitarea", "multitasking", "ventanas acoplar escritorios"),
    (
        "Wi-Fi en Windows",
        "network-wifi",
        "red internet inalámbrica",
    ),
    ("Red e internet", "network-status", "conexión ethernet"),
    ("VPN", "network-vpn", "red privada"),
    ("Modo avión", "network-airplanemode", "radios"),
    (
        "Zona con cobertura móvil",
        "network-mobilehotspot",
        "compartir internet",
    ),
    (
        "Fondo de pantalla en Windows",
        "personalization-background",
        "escritorio imagen",
    ),
    ("Colores en Windows", "colors", "acento oscuro claro"),
    ("Temas de Windows", "themes", "aspecto"),
    ("Pantalla de bloqueo", "lockscreen", "fondo"),
    (
        "Barra de tareas de Windows",
        "taskbar",
        "ocultar automáticamente",
    ),
    ("Fuentes", "fonts", "letra tipografía"),
    (
        "Aplicaciones instaladas",
        "appsfeatures",
        "desinstalar programas quitar",
    ),
    (
        "Aplicaciones predeterminadas",
        "defaultapps",
        "navegador abrir con",
    ),
    (
        "Aplicaciones de arranque",
        "startupapps",
        "iniciar con Windows",
    ),
    ("Cuentas", "yourinfo", "usuario perfil"),
    (
        "Opciones de inicio de sesión",
        "signinoptions",
        "contraseña pin huella hello",
    ),
    ("Fecha y hora", "dateandtime", "reloj zona horaria"),
    ("Idioma y región", "regionlanguage", "teclado formato"),
    (
        "Accesibilidad de Windows",
        "easeofaccess",
        "lupa narrador contraste",
    ),
    ("Mouse", "mousetouchpad", "ratón puntero velocidad"),
    ("Panel táctil", "devices-touchpad", "gestos"),
    ("Impresoras y escáneres", "printers", "imprimir"),
    ("Cámara y privacidad", "privacy-webcam", "permiso"),
    ("Micrófono y privacidad", "privacy-microphone", "permiso"),
    ("Ubicación", "privacy-location", "permiso gps"),
    (
        "Búsqueda de Windows",
        "cortana-windowssearch",
        "índice archivos carpetas",
    ),
    (
        "Windows Update",
        "windowsupdate",
        "actualizar actualizaciones versión",
    ),
    ("Recuperación", "recovery", "restablecer restaurar equipo"),
    (
        "Información del equipo",
        "about",
        "sistema especificaciones procesador memoria",
    ),
];
pub const LINKS: [(&str, Command); 20] = [
    ("Inicio", Command::Start),
    ("Buscar en Windows", Command::Search),
    ("Vista de tareas", Command::Tasks),
    ("Escritorio anterior", Command::Previous),
    ("Nuevo escritorio", Command::NewDesktop),
    ("Escritorio siguiente", Command::Next),
    ("Mostrar escritorio", Command::Desktop),
    ("Widgets de Windows", Command::Widgets),
    ("Menú avanzado", Command::Advanced),
    ("Ajustes rápidos", Command::Quick),
    ("Notificaciones", Command::Notifications),
    ("Mezclador y salida", Command::Sound),
    ("Cambiar idioma", Command::Language),
    ("Teclado en pantalla", Command::Touch),
    ("Emojis", Command::Emoji),
    ("Proyectar", Command::Project),
    ("Transmitir", Command::Cast),
    ("Accesibilidad", Command::Accessibility),
    ("Administrador de tareas", Command::TaskManager),
    ("Botones de Windows", Command::TaskButtons),
];

/// Un interruptor es un campo de la configuración: nombre, clave, texto y lugar.
macro_rules! toggles {
    ($($name:ident $key:literal $label:literal $($field:ident).+;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Toggle {
            /// No es un campo: elige entre los modos claro y oscuro de `mode`.
            Dark,
            $($name,)*
        }
        impl Toggle {
            pub const ALL: &'static [Self] = &[Self::Dark, $(Self::$name,)*];
            /// Clave en config.toml. Con punto, dentro de una tabla.
            pub fn key(self) -> &'static str {
                match self {
                    Self::Dark => "mode",
                    $(Self::$name => $key,)*
                }
            }
            pub fn get(self, c: &Config) -> bool {
                match self {
                    Self::Dark => c.dark(),
                    $(Self::$name => c.$($field).+,)*
                }
            }
            pub fn flip(self, c: &mut Config) {
                let on = !self.get(c);
                match self {
                    Self::Dark => c.mode = if on { "dark" } else { "light" }.into(),
                    $(Self::$name => c.$($field).+ = on,)*
                }
            }
            pub fn label(self) -> &'static str {
                match self {
                    Self::Dark => tr!("Modo oscuro"),
                    $(Self::$name => tr!($label),)*
                }
            }
        }
    };
}
toggles! {
    Date "show_date" "Fecha" show_date;
    Clock12 "clock12" "Formato de 12 horas" clock12;
    Wall "wallpaper" "Color del fondo" wallpaper;
    ThemeShape "theme_shape" "El tema cambia también la forma" theme_shape;
    ThemeIcons "theme_icons" "El tema cambia también los iconos" theme_icons;
    IconSigns "icon_signs" "Dibujos de VEIL en las conocidas" icon_signs;
    Glow "border_glow" "Brillo interior" border_glow;
    Blur "blur" "Desenfocar el fondo" blur;
    Clock "clock" "Reloj del dock" clock;
    Motion "motion" "Animaciones" motion;
    Sync "sync_taskbar" "Anclados de Windows" sync_taskbar;
    Hide "auto_hide" "Ocultar si lo tapan" auto_hide;
    Link "link_sizes" "Mantener la proporción" link_sizes;
    DockReserve "dock_reserve" "Reservar lugar para el dock" dock_reserve;
    Bar "bar" "Barra superior" bar;
    Taskbar "replace_taskbar" "Ocultar barra Windows" replace_taskbar;
    Group "group_windows" "Agrupar ventanas" group_windows;
    Touch "touch" "Tamaño táctil" touch;
    Seconds "seconds" "Segundos" seconds;
    Reserve "reserve_bar" "Reservar espacio" reserve_bar;
    Displays "all_displays" "En cada pantalla" all_displays;
    Widgets "widgets" "Acceso a los widgets de Windows" widgets;
    Recent "recent_files" "Archivos recientes en los menús" recent_files;
    Updates "updates" "Actualizar VEIL solo" updates;
    Accent "media_accent" "Acento según la portada" media_accent;
    Previews "live_previews" "Miniaturas en vivo" live_previews;
    MenuIcons "menus.icons" "Iconos" menus.icons;
    MenuHints "menus.shortcuts" "Atajos a la derecha" menus.shortcuts;
    MenuHead "menus.head" "Encabezado" menus.head;
    MenuQuick "menus.quick" "Botones de acceso rápido" menus.quick;
    MenuTint "menus.tint" "Iconos con el acento" menus.tint;
    History "search.history" "Subir lo que más abrís" search.history;
    Files "search.files" "Buscar archivos" search.files;
    Clipboard "search.clipboard" "Guardar lo que copiás" search.clipboard;
    Switcher "search.switcher" "Cambiar de ventana con Alt + Espacio" search.switcher;
    Labels "launcher.labels" "Nombres bajo los iconos" launcher.labels;
    Latest "launcher.recent" "Usadas últimamente" launcher.recent;
    Letters "launcher.letters" "Letras para saltar" launcher.letters;
    WallColors "wallpapers.colors" "VEIL usa los colores de la imagen" wallpapers.colors;
    Shuffle "wallpapers.shuffle" "Orden al azar" wallpapers.shuffle;
    Schedule "wallpapers.schedule" "Cambiar el fondo según la hora" wallpapers.schedule;
    Desk "show_desk" "Mostrar los widgets" show_desk;
    Spectrum "scenes.spectrum" "Pasarle el ritmo de lo que suena" scenes.spectrum;
    Osd "osd.on" "Mostrarlo al cambiar algo" osd.on;
    OsdAlways "osd.always" "Mostrar siempre" osd.always;
    Arrows "tiling.keys" "Mover ventanas con Ctrl + Alt + flechas" tiling.keys;
    Notices "notices.on" "Mostrar avisos en VEIL" notices.on;
    NoticeHide "notices.hide" "Ocultar el texto hasta pasar el puntero" notices.hide;
    NoticeCount "notices.count" "Cantidad de avisos en el dock" notices.count;
    Quiet "quiet.on" "Callarse con juegos y presentaciones" quiet.on;
    Tray "tray" "Bandeja de Windows en VEIL" tray;
    Windows "privacy.windows" "Ver las ventanas abiertas" privacy.windows;
    Music "privacy.music" "Ver la música que suena" privacy.music;
    Island "island.on" "Mostrar la isla" island.on;
    IslandHide "island.hide" "Esconderla cuando no hay nada" island.hide;
    IslandOsd "island.osd" "Volumen y brillo en la isla" island.osd;
    IslandSound "island.sound" "Sonido al avisar" island.sound;
    IslandSilent "island.silent" "No molestar hasta apagarlo" island.silent;
    IslandHours "island.hours" "No molestar con horario" island.hours;
    Weather "weather.on" "Mostrar el clima" weather.on;
    Rain "weather.rain" "Avisar antes de que llueva" weather.rain;
    Mind "mind.on" "Usar el asistente" mind.on;
    Hooks "hooks.on" "Recibir avisos de otros programas" hooks.on;
    AgendaAlerts "agenda.alerts" "Avisar antes de cada evento" agenda.alerts;
    AgendaWeeks "agenda.weeks" "Número de semana" agenda.weeks;
    MindTools "mind.tools" "Que pueda hacer cosas en VEIL" mind.tools;
    MindNotes "mind.notes" "Que pueda leer tus notas y tareas" mind.notes;
    MindAgenda "mind.agenda" "Que pueda leer tu calendario" mind.agenda;
    MindMachine "mind.machine" "Que pueda mirar cómo está el equipo" mind.machine;
    MindWeb "mind.web" "Que pueda buscar en internet" mind.web;
    MindSpeak "mind.speak" "Contestar en voz cuando le hablás" mind.speak;
    MindTalk "mind.talk" "Volver a escuchar después de contestar" mind.talk;
    MindPin "mind.pin" "Dejarlo abierto al costado" mind.pin;
    MindKeep "mind.keep" "Guardar las conversaciones" mind.keep;
    Flows "hooks.flows" "Mirar los flujos de n8n" hooks.flows;
    Topics "hooks.topics" "Escuchar un tema de ntfy" hooks.topics;
    SceneDesk "scenes.desktop" "Escenas en el escritorio" scenes.desktop;
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    Ventana,
    Dock,
    Barra,
    Musica,
    Sistema,
    Apariencia,
    Veil,
}
#[derive(Debug, PartialEq)]
pub enum Ready {
    Yes,
    No(&'static str),
    Hidden,
}
pub struct Context {
    pub isolated: bool,
    pub music: bool,
    /// Espacios de trabajo guardados.
    pub spaces: usize,
    /// Automatizaciones guardadas.
    pub hooks: usize,
    /// El asistente está encendido.
    pub mind: bool,
}
pub struct Item {
    pub id: &'static str,
    pub title: &'static str,
    pub words: &'static str,
    pub icon: &'static str,
    pub group: Group,
    pub action: Action,
    pub ready: fn(&Context) -> Ready,
}
impl Item {
    fn run(&self) -> Option<usize> {
        match self.action {
            Action::Hook(crate::hooks::Do::RunAt(i)) => Some(i),
            _ => None,
        }
    }
    /// Una automatización lleva el nombre que le puso la persona.
    pub fn name(&self) -> String {
        let own = self.run().and_then(crate::hooks::called);
        own.map_or(self.title.into(), |(n, _)| say!("Correr {n}", "Run {n}"))
    }
    pub fn glyph(&self) -> &'static str {
        let own = self.run().and_then(crate::hooks::called);
        own.map_or(self.icon, |o| o.1)
    }
    /// El lugar de una automatización que no existe: no se ofrece.
    pub fn vacant(&self) -> bool {
        self.run()
            .is_some_and(|i| crate::hooks::called(i).is_none())
    }
}
/// Acciones de cada medida que no tienen texto propio más arriba: subir y bajar un paso.
const STEPS: [(Knob, [&str; 2], [&str; 2]); 30] = [
    (
        Knob::Shine,
        ["cristal.brillo.aumentar", "cristal.brillo.reducir"],
        ["Más brillo en el cristal", "Menos brillo en el cristal"],
    ),
    (
        Knob::Saturation,
        ["cristal.color.aumentar", "cristal.color.reducir"],
        ["Avivar los colores de atrás", "Apagar los colores de atrás"],
    ),
    (
        Knob::IconScale,
        ["iconos.dibujo.aumentar", "iconos.dibujo.reducir"],
        [
            "Agrandar el dibujo de los iconos",
            "Achicar el dibujo de los iconos",
        ],
    ),
    (
        Knob::WindowGap,
        ["ventanas.aire.aumentar", "ventanas.aire.reducir"],
        ["Separar las ventanas", "Juntar las ventanas"],
    ),
    (
        Knob::OsdSize,
        ["indicador.aumentar", "indicador.reducir"],
        ["Agrandar el indicador", "Achicar el indicador"],
    ),
    (
        Knob::WallBlur,
        ["fondo.desenfoque.aumentar", "fondo.desenfoque.reducir"],
        ["Desenfocar más el fondo", "Desenfocar menos el fondo"],
    ),
    (
        Knob::WallDim,
        ["fondo.oscuro.aumentar", "fondo.oscuro.reducir"],
        ["Oscurecer más el fondo", "Oscurecer menos el fondo"],
    ),
    (
        Knob::WallMinutes,
        ["fondo.minutos.aumentar", "fondo.minutos.reducir"],
        ["Más minutos por imagen", "Menos minutos por imagen"],
    ),
    (
        Knob::Spread,
        ["dock.alcance.aumentar", "dock.alcance.reducir"],
        ["Ampliar más iconos", "Ampliar menos iconos"],
    ),
    (
        Knob::DockPad,
        ["dock.relleno.aumentar", "dock.relleno.reducir"],
        ["Aumentar relleno del dock", "Reducir relleno del dock"],
    ),
    (
        Knob::DotSize,
        ["dock.indicadores.aumentar", "dock.indicadores.reducir"],
        ["Agrandar indicadores", "Achicar indicadores"],
    ),
    (
        Knob::BarGap,
        ["barra.aire.aumentar", "barra.aire.reducir"],
        ["Separar módulos de la barra", "Juntar módulos de la barra"],
    ),
    (
        Knob::Border,
        ["borde.grosor.aumentar", "borde.grosor.reducir"],
        ["Engrosar bordes", "Afinar bordes"],
    ),
    (
        Knob::BorderAlpha,
        ["borde.intensidad.aumentar", "borde.intensidad.reducir"],
        ["Marcar más los bordes", "Marcar menos los bordes"],
    ),
    (
        Knob::Shadow,
        ["sombra.aumentar", "sombra.reducir"],
        ["Aumentar sombra", "Reducir sombra"],
    ),
    (
        Knob::PanelRadius,
        ["paneles.radio.aumentar", "paneles.radio.reducir"],
        ["Redondear paneles", "Enderezar paneles"],
    ),
    (
        Knob::InnerRadius,
        ["botones.radio.aumentar", "botones.radio.reducir"],
        ["Redondear botones", "Enderezar botones"],
    ),
    (
        Knob::TextScale,
        ["texto.aumentar", "texto.reducir"],
        ["Agrandar el texto", "Achicar el texto"],
    ),
    (
        Knob::PanelScale,
        ["paneles.tamano.aumentar", "paneles.tamano.reducir"],
        ["Agrandar paneles", "Achicar paneles"],
    ),
    (
        Knob::ViewScale,
        ["vista.tamano.aumentar", "vista.tamano.reducir"],
        ["Agrandar la vista general", "Achicar la vista general"],
    ),
    (
        Knob::LaunchColumns,
        ["lanzador.columnas.aumentar", "lanzador.columnas.reducir"],
        [
            "Más columnas en el lanzador",
            "Menos columnas en el lanzador",
        ],
    ),
    (
        Knob::LaunchIcon,
        ["lanzador.iconos.aumentar", "lanzador.iconos.reducir"],
        [
            "Agrandar iconos del lanzador",
            "Achicar iconos del lanzador",
        ],
    ),
    (
        Knob::LaunchWidth,
        ["lanzador.ancho.aumentar", "lanzador.ancho.reducir"],
        ["Ensanchar el lanzador", "Angostar el lanzador"],
    ),
    (
        Knob::LaunchHeight,
        ["lanzador.alto.aumentar", "lanzador.alto.reducir"],
        ["Alargar el lanzador", "Acortar el lanzador"],
    ),
    (
        Knob::RestIdle,
        ["reposo.espera.aumentar", "reposo.espera.reducir"],
        ["Entrar en reposo más tarde", "Entrar en reposo antes"],
    ),
    (
        Knob::RestGrace,
        ["reposo.gracia.aumentar", "reposo.gracia.reducir"],
        [
            "Más gracia antes de bloquear",
            "Menos gracia antes de bloquear",
        ],
    ),
    (
        Knob::RestBlur,
        ["reposo.desenfoque.aumentar", "reposo.desenfoque.reducir"],
        ["Desenfocar más el reposo", "Desenfocar menos el reposo"],
    ),
    (
        Knob::RestDim,
        ["reposo.oscuro.aumentar", "reposo.oscuro.reducir"],
        ["Oscurecer más el reposo", "Oscurecer menos el reposo"],
    ),
    (
        Knob::MindWide,
        ["asistente.ancho.aumentar", "asistente.ancho.reducir"],
        ["Ensanchar el asistente", "Angostar el asistente"],
    ),
    (
        Knob::MindText,
        ["asistente.letra.aumentar", "asistente.letra.reducir"],
        [
            "Agrandar la letra de la conversación",
            "Achicar la letra de la conversación",
        ],
    ),
];
/// Interruptores sin más texto que el suyo.
const FLIPS: [(Toggle, &str, &str, &str); 56] = [
    (
        Toggle::MenuHead,
        "menus.encabezado",
        "Encabezado en los menús",
        "menú título icono",
    ),
    (
        Toggle::MenuQuick,
        "menus.botones",
        "Botones de acceso rápido en los menús",
        "menú iconos arriba",
    ),
    (
        Toggle::MenuTint,
        "menus.tinte",
        "Iconos de los menús con el acento",
        "menú color",
    ),
    (
        Toggle::ThemeIcons,
        "tema.iconos",
        "El tema cambia los iconos",
        "estilo placa aspecto",
    ),
    (
        Toggle::IconSigns,
        "iconos.dibujos",
        "Dibujos de VEIL en los iconos",
        "signos estilo placa",
    ),
    (
        Toggle::IslandHide,
        "isla.esconder",
        "Esconder la isla cuando no hay nada",
        "notch ocultar reposo",
    ),
    (
        Toggle::IslandOsd,
        "isla.indicador",
        "Ver el volumen y el brillo en la isla",
        "notch indicador",
    ),
    (
        Toggle::IslandSound,
        "isla.sonido",
        "Sonido al avisar en la isla",
        "notch silencio",
    ),
    (
        Toggle::IslandSilent,
        "isla.molestar",
        "Prender o apagar No molestar",
        "silencio avisos notificaciones isla",
    ),
    (
        Toggle::IslandHours,
        "isla.horario",
        "No molestar con horario",
        "silencio noche avisos isla",
    ),
    (
        Toggle::AgendaAlerts,
        "calendario.avisar",
        "Encender o apagar los recordatorios del calendario",
        "agenda evento alarma aviso",
    ),
    (
        Toggle::AgendaWeeks,
        "calendario.semanas",
        "Mostrar u ocultar el número de semana",
        "agenda calendario mes",
    ),
    (
        Toggle::Island,
        "isla.mostrar",
        "Mostrar u ocultar la isla",
        "notch arriba avisos",
    ),
    (
        Toggle::Weather,
        "clima.mostrar",
        "Mostrar u ocultar el clima",
        "tiempo lluvia temperatura",
    ),
    (
        Toggle::Rain,
        "clima.lluvia",
        "Avisar o no antes de que llueva",
        "paraguas tormenta notificación",
    ),
    (
        Toggle::Mind,
        "asistente.usar",
        "Prender o apagar el asistente",
        "ia inteligencia artificial claude",
    ),
    (
        Toggle::Hooks,
        "conexiones.recibir",
        "Recibir avisos de otros programas",
        "n8n webhook automatización",
    ),
    (
        Toggle::MindTools,
        "asistente.acciones",
        "Que el asistente pueda hacer cosas en VEIL",
        "ia inteligencia artificial claude",
    ),
    (
        Toggle::MindNotes,
        "asistente.notas",
        "Que el asistente pueda leer tus notas y tareas",
        "ia inteligencia artificial permiso privacidad",
    ),
    (
        Toggle::MindAgenda,
        "asistente.calendario",
        "Que el asistente pueda leer tu calendario",
        "ia inteligencia artificial permiso privacidad agenda eventos",
    ),
    (
        Toggle::MindMachine,
        "asistente.equipo",
        "Que el asistente pueda mirar cómo está el equipo",
        "ia inteligencia artificial permiso privacidad memoria disco batería procesos",
    ),
    (
        Toggle::MindWeb,
        "asistente.internet",
        "Que el asistente pueda buscar en internet",
        "ia inteligencia artificial permiso privacidad web fuentes wikipedia",
    ),
    (
        Toggle::MindSpeak,
        "asistente.voz",
        "Que el asistente conteste en voz",
        "ia inteligencia artificial hablar leer escuchar",
    ),
    (
        Toggle::MindTalk,
        "asistente.conversar",
        "Seguir la charla con el asistente sin tocar nada",
        "ia inteligencia artificial hablar conversación voz micrófono",
    ),
    (
        Toggle::MindPin,
        "asistente.fijar",
        "Dejar abierto el asistente al costado",
        "ia inteligencia artificial panel lateral fijar siempre",
    ),
    (
        Toggle::MindKeep,
        "asistente.guardar",
        "Guardar las conversaciones con el asistente",
        "ia inteligencia artificial historial chat charlas cifradas",
    ),
    (
        Toggle::Updates,
        "veil.actualizar",
        "Actualizar VEIL solo",
        "versión nueva automática descargar internet",
    ),
    (
        Toggle::Flows,
        "conexiones.n8n",
        "Mirar los flujos de n8n",
        "n8n webhook automatización",
    ),
    (
        Toggle::Topics,
        "conexiones.ntfy",
        "Escuchar un tema de ntfy",
        "celular teléfono avisos suscripción",
    ),
    (
        Toggle::Windows,
        "privacidad.ventanas",
        "Ver las ventanas abiertas",
        "privacidad títulos programas",
    ),
    (
        Toggle::Music,
        "privacidad.musica",
        "Ver la música que suena",
        "privacidad canción reproductor",
    ),
    (
        Toggle::Tray,
        "bandeja.leer",
        "Leer la bandeja de Windows",
        "iconos área notificación",
    ),
    (
        Toggle::SceneDesk,
        "escena.escritorio",
        "Permitir escenas en el escritorio",
        "fondo html animado",
    ),
    (
        Toggle::Quiet,
        "juegos.callar",
        "Callarse con juegos y presentaciones",
        "pantalla completa pausa silencio",
    ),
    (
        Toggle::Arrows,
        "ventanas.flechas",
        "Mover ventanas con las flechas",
        "mosaico mitades teclas",
    ),
    (
        Toggle::Notices,
        "avisos.activar",
        "Leer los avisos de Windows",
        "notificaciones",
    ),
    (
        Toggle::NoticeHide,
        "avisos.ocultar",
        "Ocultar el texto de los avisos",
        "notificaciones privacidad",
    ),
    (
        Toggle::NoticeCount,
        "avisos.cantidad",
        "Cantidad de avisos en el dock",
        "notificaciones número insignia",
    ),
    (
        Toggle::Osd,
        "indicador.activar",
        "Indicador de volumen y brillo",
        "pantalla píldora osd",
    ),
    (
        Toggle::OsdAlways,
        "indicador.siempre",
        "Mostrar siempre el indicador",
        "pantalla píldora osd mayúsculas",
    ),
    (
        Toggle::Desk,
        "escritorio.widgets",
        "Mostrar u ocultar los widgets",
        "escritorio",
    ),
    (
        Toggle::WallColors,
        "fondo.colores",
        "Usar los colores del fondo elegido",
        "imagen paleta acento",
    ),
    (
        Toggle::Shuffle,
        "fondo.azar",
        "Presentación al azar",
        "fondo orden imágenes",
    ),
    (
        Toggle::Schedule,
        "fondo.horario",
        "Fondo según la hora",
        "momento día noche",
    ),
    (
        Toggle::Spectrum,
        "escena.ritmo",
        "Ritmo en la escena",
        "sonido música barras",
    ),
    (
        Toggle::ThemeShape,
        "tema.forma",
        "Aplicar la forma del tema",
        "bordes redondeo",
    ),
    (
        Toggle::Glow,
        "borde.brillo",
        "Brillo interior del borde",
        "cristal luz",
    ),
    (
        Toggle::Link,
        "dock.proporcion",
        "Mantener la proporción del dock",
        "tamaño medidas",
    ),
    (
        Toggle::DockReserve,
        "dock.reservar",
        "Reservar lugar para el dock",
        "maximizadas espacio",
    ),
    (
        Toggle::History,
        "buscar.uso",
        "Subir en el buscador lo que más abrís",
        "historial orden aprender",
    ),
    (
        Toggle::Files,
        "buscar.archivos",
        "Buscar archivos",
        "índice documentos",
    ),
    (
        Toggle::Clipboard,
        "portapapeles.guardar",
        "Guardar lo que copiás",
        "portapapeles historial",
    ),
    (
        Toggle::Switcher,
        "ventanas.cambiador",
        "Cambiar de ventana con Alt + Espacio",
        "cambiador",
    ),
    (
        Toggle::Labels,
        "lanzador.nombres",
        "Nombres en el lanzador",
        "texto etiquetas",
    ),
    (
        Toggle::Latest,
        "lanzador.recientes",
        "Usadas últimamente en el lanzador",
        "recientes",
    ),
    (
        Toggle::Letters,
        "lanzador.letras",
        "Letras para saltar en el lanzador",
        "alfabeto",
    ),
];
fn plain() -> impl Iterator<Item = Item> {
    let steps = STEPS.into_iter().flat_map(|(k, ids, titles)| {
        [1, -1]
            .into_iter()
            .zip(ids)
            .zip(titles)
            .map(move |((delta, id), title)| Item {
                id,
                title: tr!(title),
                words: tr!("medida"),
                icon: "\u{e9e9}",
                group: Group::Apariencia,
                action: Action::Step(k, delta),
                ready: |_| Ready::Yes,
            })
    });
    let flips = FLIPS.into_iter().map(|(t, id, title, words)| Item {
        id,
        title: tr!(title),
        words: tr!(words),
        icon: "\u{e790}",
        group: Group::Apariencia,
        action: Action::Toggle(t),
        ready: |_| Ready::Yes,
    });
    let profiles = [
        ("perfil.impulso", tr!("Perfil Impulso"), tr!("impulso")),
        ("perfil.cristal", tr!("Perfil Cristal"), tr!("cristal")),
        (
            "perfil.concentracion",
            tr!("Perfil Concentración"),
            tr!("concentracion"),
        ),
        ("perfil.tactil", tr!("Perfil Táctil"), tr!("tactil")),
        ("perfil.siguiente", tr!("Pasar al perfil siguiente"), ""),
    ];
    let profiles = profiles.into_iter().map(|(id, title, profile)| Item {
        id,
        title,
        words: tr!("aspecto modo tema"),
        icon: "\u{e790}",
        group: Group::Apariencia,
        action: match profile {
            "" => Action::NextProfile,
            id => Action::Profile(id.into()),
        },
        ready: |_| Ready::Yes,
    });
    let surprise = Item {
        id: "tema.sorpresa",
        title: tr!("Sorprendeme con un tema"),
        words: tr!("azar combinar aspecto"),
        icon: "\u{e790}",
        group: Group::Apariencia,
        action: Action::Surprise,
        ready: |_| Ready::Yes,
    };
    steps.chain(flips).chain(profiles).chain([surprise])
}
pub fn all() -> Vec<Item> {
    use Group::*;
    let mut out = vec![
        Item {
            id: "barra.fecha",
            title: tr!("Mostrar fecha"),
            words: "reloj",
            icon: "\u{e823}",
            group: Barra,
            action: Action::Toggle(Toggle::Date),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.formato",
            title: tr!("Formato de 12 horas"),
            words: "reloj",
            icon: "\u{e823}",
            group: Barra,
            action: Action::Toggle(Toggle::Clock12),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.atajos",
            title: tr!("Ayuda de atajos"),
            words: tr!("teclado combinaciones"),
            icon: "\u{e765}",
            group: Veil,
            action: Action::Shortcuts,
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.entrar",
            title: tr!("Entrar en la barra y el dock"),
            words: tr!("teclado foco accesibilidad narrador"),
            icon: "\u{e92e}",
            group: Veil,
            action: Action::Reach,
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.ajustes",
            title: tr!("Ajustes de VEIL"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Page(Page::Settings),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "calendario.abrir",
            title: tr!("Abrir el calendario"),
            words: tr!("agenda eventos mes semana"),
            icon: "\u{e787}",
            group: Sistema,
            action: Action::Agenda(crate::agenda::Do::Open(None)),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "calendario.nuevo",
            title: tr!("Evento nuevo"),
            words: tr!("agenda calendario crear cita reunión"),
            icon: "\u{e710}",
            group: Sistema,
            action: Action::Agenda(crate::agenda::Do::New),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "calendario.rapido",
            title: tr!("Evento rápido"),
            words: tr!("agenda calendario escribir cita"),
            icon: "\u{e70f}",
            group: Sistema,
            action: Action::Agenda(crate::agenda::Do::Quick(String::new())),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "calendario.actualizar",
            title: tr!("Actualizar los calendarios"),
            words: tr!("agenda suscripción sincronizar"),
            icon: "\u{e72c}",
            group: Sistema,
            action: Action::Agenda(crate::agenda::Do::Refresh),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.iconos",
            title: tr!("Iconos de la bandeja"),
            words: tr!("Procesos en segundo plano"),
            icon: "\u{e70e}",
            group: Sistema,
            action: Action::TrayIcons,
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.bandeja",
            title: tr!("Bandeja y menús de aplicaciones"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Page(Page::Tray),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.calendario",
            title: tr!("Calendario"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Page(Page::Calendar),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.clima",
            title: tr!("Clima"),
            words: "",
            icon: "\u{e706}",
            group: Sistema,
            action: Action::Page(Page::Weather),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.asistente",
            title: tr!("Asistente"),
            words: "",
            icon: "\u{e99a}",
            group: Veil,
            action: Action::Page(Page::Mind),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.escritorio",
            title: tr!("Sistema y escritorio"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Page(Page::System),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.controles",
            title: tr!("Centro de controles"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Page(Page::Controls),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.red",
            title: tr!("Internet y redes Wi-Fi"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Page(Page::Network),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.accesos",
            title: tr!("Accesos rápidos"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Page(Page::Sidebar),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.editar",
            title: tr!("Editar configuración"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Edit,
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.visible",
            title: tr!("Mostrar u ocultar barra superior"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Toggle(Toggle::Bar),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "dock.agrupar",
            title: tr!("Agrupar o separar ventanas del dock"),
            words: "",
            icon: "\u{e8b7}",
            group: Dock,
            action: Action::Toggle(Toggle::Group),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "dock.tactil",
            title: tr!("Alternar tamaño táctil del dock"),
            words: "",
            icon: "\u{e8b7}",
            group: Dock,
            action: Action::Toggle(Toggle::Touch),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.expulsar",
            title: tr!("Expulsar USB"),
            words: tr!("Dispositivos USB"),
            icon: "\u{e88e}",
            group: Sistema,
            action: Action::Page(Page::Eject),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.procesos",
            title: tr!("Procesos en segundo plano"),
            words: tr!("Administrador de tareas"),
            icon: "\u{e9d9}",
            group: Sistema,
            action: Action::Page(Page::Processes),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.usb",
            title: tr!("Dispositivos USB"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Launch("ms-settings:usb".into()),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.microfono",
            title: tr!("Privacidad del micrófono"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Launch("ms-settings:privacy-microphone".into()),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.ubicacion",
            title: tr!("Permisos de ubicación"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Launch("ms-settings:privacy-location".into()),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.avion",
            title: tr!("Modo avión"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Launch("ms-settings:network-airplanemode".into()),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.lapiz",
            title: tr!("Preferencias de lápiz"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Launch("ms-settings:pen".into()),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.notificaciones",
            title: tr!("No molestar y notificaciones"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Launch("ms-settings:notifications".into()),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.reservar",
            title: tr!("Reservar espacio para la barra superior"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Toggle(Toggle::Reserve),
            ready: |c| {
                if c.isolated {
                    Ready::No(tr!("No disponible en la copia de prueba"))
                } else {
                    Ready::Yes
                }
            },
        },
        Item {
            id: "barra.pantallas",
            title: tr!("Barra superior en todas las pantallas"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Toggle(Toggle::Displays),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "dock.alinear",
            title: tr!("Cambiar alineación del dock"),
            words: "",
            icon: "\u{e8b7}",
            group: Dock,
            action: Action::Preference("align"),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "dock.crecer",
            title: tr!("Dock · iconos más grandes"),
            words: "",
            icon: "\u{e8b7}",
            group: Dock,
            action: Action::Step(Knob::Size, 4),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "dock.reducir",
            title: tr!("Dock · iconos más pequeños"),
            words: "",
            icon: "\u{e8b7}",
            group: Dock,
            action: Action::Step(Knob::Size, -4),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "dock.subir",
            title: tr!("Dock · subir"),
            words: "",
            icon: "\u{e8b7}",
            group: Dock,
            action: Action::Step(Knob::Margin, 4),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "dock.bajar",
            title: tr!("Dock · bajar"),
            words: "",
            icon: "\u{e8b7}",
            group: Dock,
            action: Action::Step(Knob::Margin, -4),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.crecer",
            title: tr!("Barra superior · más alta"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Step(Knob::BarHeight, 2),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.reducir",
            title: tr!("Barra superior · más fina"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Step(Knob::BarHeight, -2),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.curva",
            title: tr!("Barra superior · curva"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Shape("curve"),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.flotante",
            title: tr!("Barra superior · flotante"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Shape("float"),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.recta",
            title: tr!("Barra superior · recta"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Shape("flat"),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.desenfoque",
            title: tr!("Alternar desenfoque del fondo"),
            words: tr!("blur vidrio cristal"),
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Toggle(Toggle::Blur),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.medidas",
            title: tr!("Restablecer medidas originales"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Reset,
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.segundos",
            title: tr!("Mostrar u ocultar segundos"),
            words: "",
            icon: "\u{e7f4}",
            group: Barra,
            action: Action::Toggle(Toggle::Seconds),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.widgets",
            title: tr!("Mostrar u ocultar acceso a los widgets de Windows"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Toggle(Toggle::Widgets),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.oscuro",
            title: tr!("Alternar modo oscuro"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Toggle(Toggle::Dark),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "dock.ocultar",
            title: tr!("Dock · ocultar cuando lo tapa una ventana"),
            words: "",
            icon: "\u{e8b7}",
            group: Dock,
            action: Action::Toggle(Toggle::Hide),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.silenciar",
            title: tr!("Silenciar o activar sonido"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::Volume(0),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.start",
            title: tr!("Inicio"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Start),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.search",
            title: tr!("Buscar en Windows"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Search),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.tasks",
            title: tr!("Vista de tareas"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Tasks),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.previous",
            title: tr!("Escritorio anterior"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Previous),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.newdesktop",
            title: tr!("Nuevo escritorio"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::NewDesktop),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.next",
            title: tr!("Escritorio siguiente"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Next),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.desktop",
            title: tr!("Mostrar escritorio"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Desktop),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.widgets",
            title: tr!("Widgets de Windows"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Widgets),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.advanced",
            title: tr!("Menú avanzado"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Advanced),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.quick",
            title: tr!("Ajustes rápidos"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Quick),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.notifications",
            title: tr!("Notificaciones"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Notifications),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.sound",
            title: tr!("Mezclador y salida"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Sound),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.language",
            title: tr!("Cambiar idioma"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Language),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.touch",
            title: tr!("Teclado en pantalla"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Touch),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.emoji",
            title: tr!("Emojis"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Emoji),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.fondos",
            title: tr!("Fondos y escenas"),
            words: tr!("wallpaper imagen papel tapiz escritorio animado html"),
            icon: "\u{eb9f}",
            group: Veil,
            action: Action::Page(Page::Backgrounds),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "fondo.volver",
            title: tr!("Volver al fondo que tenía"),
            words: tr!("restaurar imagen escritorio original"),
            icon: "\u{eb9f}",
            group: Veil,
            action: Action::Wall(Wall::Restore),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "escena.apagar",
            title: tr!("Apagar la escena"),
            words: tr!("fondo animado html detener"),
            icon: "\u{e8b2}",
            group: Veil,
            action: Action::Wall(Wall::Off),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "escena.clics",
            title: tr!("Clics en la escena"),
            words: tr!("fondo html animado interactivo"),
            icon: "\u{e8b2}",
            group: Veil,
            action: Action::Wall(Wall::Clicks),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.project",
            title: tr!("Proyectar"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Project),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.cast",
            title: tr!("Transmitir"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Cast),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.accessibility",
            title: tr!("Accesibilidad"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::Accessibility),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.taskmanager",
            title: tr!("Administrador de tareas"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::TaskManager),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.taskbuttons",
            title: tr!("Botones de Windows"),
            words: "",
            icon: "\u{e770}",
            group: Sistema,
            action: Action::System(Command::TaskButtons),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "vista.general",
            title: tr!("Vista general"),
            words: "",
            icon: "\u{e737}",
            group: Ventana,
            action: Action::Page(Page::Overview),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "lanzador.abrir",
            title: tr!("Lanzador"),
            words: tr!("inicio aplicaciones programas menú"),
            icon: "\u{e71d}",
            group: Ventana,
            action: Action::Page(Page::Launcher),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "portapapeles.abrir",
            title: tr!("Historial del portapapeles"),
            words: tr!("copiado pegar"),
            icon: "\u{e8c8}",
            group: Ventana,
            action: Action::Page(Page::Clips),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "windows.clipboard",
            title: tr!("Portapapeles de Windows"),
            words: tr!("copiado pegar"),
            icon: "\u{e8c8}",
            group: Sistema,
            action: Action::System(Command::Clipboard),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.wall",
            title: tr!("Color del fondo"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Toggle(Toggle::Wall),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.clock",
            title: tr!("Reloj del dock"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Toggle(Toggle::Clock),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.motion",
            title: tr!("Animaciones"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Toggle(Toggle::Motion),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.sync",
            title: tr!("Anclados de Windows"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Toggle(Toggle::Sync),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.taskbar",
            title: tr!("Ocultar barra Windows"),
            words: "",
            icon: "\u{e713}",
            group: Veil,
            action: Action::Toggle(Toggle::Taskbar),
            ready: |c| {
                if c.isolated {
                    Ready::No(tr!("No disponible en la copia de prueba"))
                } else {
                    Ready::Yes
                }
            },
        },
        Item {
            id: "apariencia.separacion.aumentar",
            title: tr!("Aumentar separación"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Gap, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.separacion.reducir",
            title: tr!("Reducir separación"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Gap, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.zoom.aumentar",
            title: tr!("Aumentar ampliación"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Zoom, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.zoom.reducir",
            title: tr!("Reducir ampliación"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Zoom, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.radio.aumentar",
            title: tr!("Aumentar redondeo"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Radius, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.radio.reducir",
            title: tr!("Reducir redondeo"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Radius, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.tinte.aumentar",
            title: tr!("Aumentar tinte"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Tint, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.tinte.reducir",
            title: tr!("Reducir tinte"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Tint, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.opacidad.aumentar",
            title: tr!("Aumentar opacidad"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Opacity, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.opacidad.reducir",
            title: tr!("Reducir opacidad"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::Opacity, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.iconos.aumentar",
            title: tr!("Aumentar iconos de la barra"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::BarIcons, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.iconos.reducir",
            title: tr!("Reducir iconos de la barra"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::BarIcons, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.curvatura.aumentar",
            title: tr!("Aumentar curva de la barra"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::BarCurve, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "apariencia.curvatura.reducir",
            title: tr!("Reducir curva de la barra"),
            words: "",
            icon: "\u{e790}",
            group: Apariencia,
            action: Action::Step(Knob::BarCurve, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "musica.abrir",
            title: tr!("Abrir reproductor"),
            words: "",
            icon: "\u{e8d6}",
            group: Musica,
            action: Action::Page(Page::Media),
            ready: |c| if c.music { Ready::Yes } else { Ready::Hidden },
        },
        Item {
            id: "sistema.volumen.subir",
            title: tr!("Subir volumen"),
            words: tr!("audio sonido"),
            icon: "\u{e995}",
            group: Sistema,
            action: Action::Volume(2),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.volumen.bajar",
            title: tr!("Bajar volumen"),
            words: tr!("audio sonido"),
            icon: "\u{e993}",
            group: Sistema,
            action: Action::Volume(-2),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.brillo.subir",
            title: tr!("Subir brillo"),
            words: tr!("pantalla luz"),
            icon: "\u{e706}",
            group: Sistema,
            action: Action::Light(5),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "sistema.brillo.bajar",
            title: tr!("Bajar brillo"),
            words: tr!("pantalla luz"),
            icon: "\u{ec8a}",
            group: Sistema,
            action: Action::Light(-5),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "mezclador.abrir",
            title: tr!("Mezclador de volumen"),
            words: tr!("audio sonido aplicaciones"),
            icon: "\u{e9e9}",
            group: Sistema,
            action: Action::Page(Page::Mixer),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "avisos.abrir",
            title: tr!("Avisos"),
            words: tr!("notificaciones mensajes"),
            icon: "\u{e91c}",
            group: Sistema,
            action: Action::Page(Page::Notices),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "espacios.abrir",
            title: tr!("Espacios de trabajo"),
            words: tr!("ventanas mosaico disposición mitades tercios cuartos"),
            icon: "\u{e737}",
            group: Ventana,
            action: Action::Page(Page::Spaces),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "espacios.guardar",
            title: tr!("Guardar las ventanas como espacio"),
            words: tr!("escritorio trabajo"),
            icon: "\u{e74e}",
            group: Ventana,
            action: Action::Space(crate::spaces::Do::Keep),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "espacios.deshacer",
            title: tr!("Devolver las ventanas a su lugar"),
            words: tr!("deshacer espacio"),
            icon: "\u{e7a7}",
            group: Ventana,
            action: Action::Space(crate::spaces::Do::Undo),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "controles.editar",
            title: tr!("Editar controles"),
            words: tr!("mosaicos wifi bluetooth orden"),
            icon: "\u{e70f}",
            group: Sistema,
            action: Action::Quick(crate::panel::Tap::Edit),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "barra.editar",
            title: tr!("Editar barra"),
            words: tr!("módulos orden mover"),
            icon: "\u{e70f}",
            group: Barra,
            action: Action::EditBar,
            ready: |_| Ready::Yes,
        },
        Item {
            id: "escritorio.editar",
            title: tr!("Mover y ordenar los widgets"),
            words: tr!("editar escritorio agregar tamaño"),
            icon: "\u{e70f}",
            group: Veil,
            action: Action::Desk(Do::Edit(None)),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "reposo.abrir",
            title: tr!("Vista de reposo"),
            words: tr!("descanso pantalla completa reloj bloqueo"),
            icon: "\u{e708}",
            group: Veil,
            action: Action::Desk(Do::Rest),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.deshacer",
            title: tr!("Deshacer el último cambio"),
            words: tr!("volver atrás"),
            icon: "\u{e7a7}",
            group: Veil,
            action: Action::Undo,
            ready: |_| Ready::Yes,
        },
        Item {
            id: "veil.menus",
            title: tr!("Personalizar menús"),
            words: tr!("clic derecho densidad"),
            icon: "\u{e700}",
            group: Veil,
            action: Action::Settings(section::MENUS),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "menus.recientes",
            title: tr!("Archivos recientes en los menús"),
            words: "documentos",
            icon: "\u{e823}",
            group: Dock,
            action: Action::Toggle(Toggle::Recent),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "menus.iconos",
            title: tr!("Iconos en los menús"),
            words: "",
            icon: "\u{e700}",
            group: Apariencia,
            action: Action::Toggle(Toggle::MenuIcons),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "menus.atajos",
            title: tr!("Atajos en los menús"),
            words: "teclado",
            icon: "\u{e765}",
            group: Apariencia,
            action: Action::Toggle(Toggle::MenuHints),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "musica.acento",
            title: tr!("Acento según la portada"),
            words: tr!("carátula color"),
            icon: "\u{e790}",
            group: Musica,
            action: Action::Toggle(Toggle::Accent),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "vista.miniaturas",
            title: tr!("Miniaturas en vivo"),
            words: tr!("ventanas vista previa"),
            icon: "\u{e737}",
            group: Ventana,
            action: Action::Toggle(Toggle::Previews),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "musica.pausa.aumentar",
            title: tr!("Aumentar minutos en pausa"),
            words: "",
            icon: "\u{e8d6}",
            group: Musica,
            action: Action::Step(Knob::MediaRest, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "musica.pausa.reducir",
            title: tr!("Reducir minutos en pausa"),
            words: "",
            icon: "\u{e8d6}",
            group: Musica,
            action: Action::Step(Knob::MediaRest, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "musica.titulo.aumentar",
            title: tr!("Aumentar largo del título"),
            words: "",
            icon: "\u{e8d6}",
            group: Musica,
            action: Action::Step(Knob::MediaTitle, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "musica.titulo.reducir",
            title: tr!("Reducir largo del título"),
            words: "",
            icon: "\u{e8d6}",
            group: Musica,
            action: Action::Step(Knob::MediaTitle, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "menus.espera.aumentar",
            title: tr!("Aumentar espera del submenú"),
            words: "",
            icon: "\u{e700}",
            group: Apariencia,
            action: Action::Step(Knob::MenuDelay, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "menus.espera.reducir",
            title: tr!("Reducir espera del submenú"),
            words: "",
            icon: "\u{e700}",
            group: Apariencia,
            action: Action::Step(Knob::MenuDelay, -1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "menus.radio.aumentar",
            title: tr!("Aumentar redondeo del menú"),
            words: "",
            icon: "\u{e700}",
            group: Apariencia,
            action: Action::Step(Knob::MenuRadius, 1),
            ready: |_| Ready::Yes,
        },
        Item {
            id: "menus.radio.reducir",
            title: tr!("Reducir redondeo del menú"),
            words: "",
            icon: "\u{e700}",
            group: Apariencia,
            action: Action::Step(Knob::MenuRadius, -1),
            ready: |_| Ready::Yes,
        },
    ];
    out.extend(plain());
    out.extend(spaces());
    out.extend(short());
    out.extend(links());
    out
}
/// El asistente y las automatizaciones. Una automatización tiene un identificador por lugar en la
/// lista, para poder darle un atajo o ponerla en el dock.
fn links() -> Vec<Item> {
    fn has<const N: usize>(c: &Context) -> Ready {
        if c.hooks > N {
            Ready::Yes
        } else {
            Ready::Hidden
        }
    }
    fn on(c: &Context) -> Ready {
        if c.mind {
            Ready::Yes
        } else {
            Ready::Hidden
        }
    }
    macro_rules! list {
        ($($n:literal $id:literal $title:literal;)*) => {
            vec![$(Item {
                id: $id,
                title: tr!($title),
                words: tr!("webhook automatización"),
                icon: crate::hooks::GLYPH,
                group: Group::Sistema,
                action: Action::Hook(crate::hooks::Do::RunAt($n)),
                ready: has::<$n>,
            }),*]
        };
    }
    let mut out = list! {
        0 "automatizacion.1" "Correr la primera automatización";
        1 "automatizacion.2" "Correr la segunda automatización";
        2 "automatizacion.3" "Correr la tercera automatización";
        3 "automatizacion.4" "Correr la cuarta automatización";
        4 "automatizacion.5" "Correr la quinta automatización";
        5 "automatizacion.6" "Correr la sexta automatización";
        6 "automatizacion.7" "Correr la séptima automatización";
        7 "automatizacion.8" "Correr la octava automatización";
        8 "automatizacion.9" "Correr la novena automatización";
    };
    let mind = |id, title, icon, what| Item {
        id,
        title,
        words: tr!("ia inteligencia artificial claude"),
        icon,
        group: Group::Veil,
        action: Action::Mind(what),
        ready: on,
    };
    out.extend([
        mind(
            "asistente.copiado",
            tr!("Preguntar sobre lo copiado"),
            "\u{e77f}",
            crate::mind::Do::Clip,
        ),
        mind(
            "asistente.nueva",
            tr!("Empezar otra conversación"),
            "\u{e710}",
            crate::mind::Do::New,
        ),
    ]);
    out
}
/// Herramientas cortas.
fn short() -> Vec<Item> {
    use crate::{extras, short::Do};
    let own = |id, title, words, icon, action| Item {
        id,
        title: tr!(title),
        words: tr!(words),
        icon,
        group: Group::Sistema,
        action,
        ready: |_| Ready::Yes,
    };
    let run = Action::Short;
    let open = |path: &str| Action::Extra(extras::Do::Open(path.into()));
    vec![
        own(
            "despierto.activar",
            tr!("Mantener despierto"),
            tr!("pantalla suspender cafeína"),
            "\u{ec32}",
            run(Do::Awake(None)),
        ),
        own(
            "despierto.hora",
            tr!("Mantener despierto una hora"),
            tr!("pantalla suspender cafeína"),
            "\u{ec32}",
            run(Do::Awake(Some(60))),
        ),
        own(
            "despierto.apagar",
            tr!("Dejar que el equipo se suspenda"),
            tr!("despierto pantalla cafeína"),
            "\u{ec32}",
            run(Do::Sleep),
        ),
        own(
            "temporizador.abrir",
            tr!("Temporizador"),
            tr!("cuenta atrás minutos alarma"),
            "\u{e916}",
            Action::Page(Page::Timer),
        ),
        own(
            "temporizador.pomodoro",
            tr!("Empezar un pomodoro"),
            tr!("trabajo descanso concentración"),
            "\u{e916}",
            run(Do::Pomodoro),
        ),
        own(
            "cuentagotas.abrir",
            tr!("Cuentagotas"),
            tr!("color hexadecimal lupa píxel"),
            "\u{ef3c}",
            run(Do::Dropper),
        ),
        own(
            "notas.abrir",
            tr!("Nota rápida"),
            tr!("escribir texto apunte"),
            "\u{e70b}",
            run(Do::Note),
        ),
        own(
            "notas.nueva",
            tr!("Nota nueva"),
            tr!("escribir texto apunte"),
            "\u{e70b}",
            run(Do::NewNote),
        ),
        own(
            "carpeta.descargas",
            tr!("Ver Descargas"),
            tr!("archivos carpeta bajados"),
            "\u{e896}",
            open(extras::DOWNLOADS),
        ),
        own(
            "papelera.abrir",
            tr!("Abrir la Papelera"),
            tr!("borrados reciclaje"),
            "\u{e74d}",
            open(extras::BIN),
        ),
        own(
            "isla.abrir",
            tr!("Abrir o cerrar la isla"),
            tr!("notch arriba avisos"),
            "\u{e70d}",
            Action::Island(crate::island::Do::Toggle),
        ),
        own(
            "isla.avisos",
            tr!("Ver los avisos en la isla"),
            tr!("notch notificaciones bandeja"),
            "\u{ea8f}",
            Action::Island(crate::island::Do::Show(crate::island::Tab::Tray)),
        ),
        own(
            "isla.asistente",
            tr!("Preguntar en la isla"),
            tr!("notch asistente inteligencia artificial"),
            "\u{e8bd}",
            Action::Island(crate::island::Do::Show(crate::island::Tab::Mind)),
        ),
        own(
            crate::hotkey::SPEAK,
            tr!("Hablarle al asistente"),
            tr!("voz micrófono dictar escuchar inteligencia artificial"),
            crate::voice::MIC,
            Action::Mind(crate::mind::Do::Voice(crate::voice::Do::Talk)),
        ),
        own(
            "isla.estante",
            tr!("Ver el estante de la isla"),
            tr!("notch archivos guardar arrastrar"),
            "\u{e7b8}",
            Action::Island(crate::island::Do::Show(crate::island::Tab::Shelf)),
        ),
        own(
            "isla.opacidad.aumentar",
            tr!("Isla más opaca"),
            tr!("transparencia notch transparente cristal"),
            "\u{e790}",
            Action::Step(Knob::IslandTint, 5),
        ),
        own(
            "isla.opacidad.reducir",
            tr!("Isla más transparente"),
            tr!("transparencia notch transparente cristal"),
            "\u{e790}",
            Action::Step(Knob::IslandTint, -5),
        ),
        own(
            "buscar.comandos",
            tr!("Buscar en los menús de VEIL"),
            tr!("comandos acciones ajustes"),
            "\u{e721}",
            run(Do::Commands),
        ),
    ]
}
/// Un identificador por espacio posible, para poder darle un atajo.
fn spaces() -> Vec<Item> {
    fn has<const N: usize>(c: &Context) -> Ready {
        if c.spaces > N {
            Ready::Yes
        } else {
            Ready::Hidden
        }
    }
    macro_rules! list {
        ($($n:literal $id:literal $title:literal;)*) => {
            vec![$(Item {
                id: $id,
                title: tr!($title),
                words: tr!("ventanas escritorio trabajo"),
                icon: "\u{e737}",
                group: Group::Ventana,
                action: Action::Space(crate::spaces::Do::Open($n)),
                ready: has::<$n>,
            }),*]
        };
    }
    list! {
        0 "espacio.1" "Abrir el primer espacio";
        1 "espacio.2" "Abrir el segundo espacio";
        2 "espacio.3" "Abrir el tercer espacio";
        3 "espacio.4" "Abrir el cuarto espacio";
        4 "espacio.5" "Abrir el quinto espacio";
        5 "espacio.6" "Abrir el sexto espacio";
        6 "espacio.7" "Abrir el séptimo espacio";
        7 "espacio.8" "Abrir el octavo espacio";
        8 "espacio.9" "Abrir el noveno espacio";
    }
}
pub fn find(id: &str) -> Option<Item> {
    if id.is_empty() {
        return None;
    }
    all().into_iter().find(|item| item.id == id)
}
/// La acción de un identificador guardado en config.toml.
pub fn action(id: &str) -> Option<Action> {
    find(id).map(|item| item.action)
}
pub fn title(action: &Action) -> Option<&'static str> {
    all()
        .into_iter()
        .find(|item| &item.action == action)
        .map(|item| item.title)
}
#[test]
fn unique() {
    let mut ids = std::collections::HashSet::new();
    let items = all();
    for item in &items {
        assert!(ids.insert(item.id) && !item.title.is_empty() && !item.icon.is_empty())
    }
    let c = Config::factory();
    let both = toml::Table::try_from(&c).unwrap();
    let known = |key: &str| match key.split_once('.') {
        Some((table, name)) => both[table].get(name).is_some(),
        None => both.contains_key(key),
    };
    for &t in Toggle::ALL {
        assert!(known(t.key()), "{t:?}");
        assert!(items.iter().any(|i| i.action == Action::Toggle(t)), "{t:?}");
        let mut changed = c.clone();
        t.flip(&mut changed);
        assert!(t.get(&changed) != t.get(&c));
        assert!(crate::config::Changes::new(&c, &changed).has(t.key()));
    }
    for k in crate::knob::all() {
        assert!(known(k.key()), "{k:?}");
        assert!(items
            .iter()
            .any(|i| matches!(i.action,Action::Step(n,_) if n==k)))
    }
}
