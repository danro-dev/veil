//! Diálogos de archivo de Windows en su propio hilo: el de las ventanas no espera a nadie.
use crate::{events, wide};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Receiver},
};
use windows::{
    core::{Result, PCWSTR},
    Win32::{
        System::Com::*,
        UI::Shell::{Common::COMDLG_FILTERSPEC, *},
    },
};

/// Para qué se pidió el archivo.
#[derive(Clone, Debug, PartialEq)]
pub enum Purpose {
    ExportTheme,
    ImportTheme,
    /// Icono propio de esta aplicación.
    Icon(String),
    /// Carpeta que el buscador no mira.
    SkipFolder,
    WallFolder,
    WallImage,
    SlidesFolder,
    /// Videos para el fondo: una carpeta o uno suelto.
    Videos(bool),
    /// Imagen de un momento del día, o de uno nuevo.
    Moment(Option<usize>),
    /// Una página para agregar como escena: una carpeta o un archivo suelto.
    SceneHtml(bool),
    /// Archivo para una opción de una escena: escena, opción y si es un video.
    SceneFile(String, String, bool),
    /// Carpeta de fotos de un widget: cuál y qué opción.
    WidgetFolder(String, String),
    /// Acceso para un widget: cuál, y si es una carpeta.
    WidgetLink(String, bool),
    RestFolder,
    /// Fondo que pone una regla.
    RuleImage(usize),
    /// Carpeta para el dock.
    DockFolder,
    AgendaImport,
    AgendaExport,
    /// Un archivo de texto para el asistente.
    MindFile,
}
pub type Answer = Receiver<(Purpose, Option<PathBuf>)>;

struct Ask {
    title: &'static str,
    /// Nombre de la lista y extensiones. Sin extensiones se elige una carpeta.
    kinds: (&'static str, &'static str),
    /// Nombre propuesto, solo al guardar.
    name: Option<String>,
}
impl Purpose {
    fn ask(&self) -> Ask {
        let folder = |title| Ask {
            title,
            kinds: ("", ""),
            name: None,
        };
        match self {
            Self::ExportTheme => Ask {
                title: tr!("Exportar tema"),
                kinds: (tr!("Tema de VEIL"), "*.veiltema"),
                name: Some(tr!("Mi tema.veiltema").into()),
            },
            Self::ImportTheme => Ask {
                title: tr!("Importar tema"),
                kinds: (tr!("Tema de VEIL"), "*.veiltema;*.toml"),
                name: None,
            },
            Self::Icon(_) => Ask {
                title: tr!("Elegir icono"),
                kinds: (tr!("Imágenes e iconos"), "*.png;*.ico;*.jpg;*.jpeg;*.bmp"),
                name: None,
            },
            Self::WallFolder => folder(tr!("Agregar una carpeta de imágenes")),
            Self::Videos(true) => folder(tr!("Agregar una carpeta de videos")),
            Self::SlidesFolder => folder(tr!("Carpeta de la presentación")),
            Self::SceneHtml(true) => folder(tr!("Agregar un HTML: su carpeta")),
            Self::SceneHtml(false) => Ask {
                title: tr!("Agregar un HTML"),
                kinds: (tr!("Páginas HTML"), "*.html;*.htm"),
                name: None,
            },
            Self::WidgetFolder(..) => folder(tr!("Carpeta de fotos")),
            Self::WidgetLink(_, true) => folder(tr!("Agregar una carpeta")),
            Self::DockFolder => folder(tr!("Agregar una carpeta al dock")),
            Self::RestFolder => folder(tr!("Imágenes para la vista de reposo")),
            Self::WidgetLink(_, false) => Ask {
                title: tr!("Agregar un acceso"),
                kinds: (tr!("Cualquier archivo"), "*.*"),
                name: None,
            },
            Self::MindFile => Ask {
                title: tr!("Elegir una imagen o un texto"),
                kinds: (
                    tr!("Imágenes y archivos de texto"),
                    "*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.heic;*.avif;*.gif;*.txt;*.md;*.csv;*.json;*.log;*.xml;*.html;*.css;*.js;*.ts;*.py;*.rs;*.toml;*.yaml;*.yml;*.ini;*.srt",
                ),
                name: None,
            },
            Self::WallImage
            | Self::RuleImage(_)
            | Self::Moment(_)
            | Self::SceneFile(_, _, false) => Ask {
                title: tr!("Elegir imagen"),
                kinds: (
                    tr!("Imágenes"),
                    "*.jpg;*.jpeg;*.jfif;*.png;*.bmp;*.webp;*.heic;*.heif;*.avif;*.tiff",
                ),
                name: None,
            },
            Self::SceneFile(_, _, true) | Self::Videos(false) => Ask {
                title: tr!("Elegir video"),
                kinds: ("Videos", "*.mp4;*.m4v;*.mov;*.mkv;*.webm"),
                name: None,
            },
            Self::AgendaImport => Ask {
                title: tr!("Importar eventos"),
                kinds: (tr!("Calendario"), "*.ics;*.ical;*.ifb"),
                name: None,
            },
            Self::AgendaExport => Ask {
                title: tr!("Exportar eventos"),
                kinds: (tr!("Calendario"), "*.ics"),
                name: Some(tr!("Mis eventos.ics").into()),
            },
            Self::SkipFolder => Ask {
                title: tr!("Carpeta que no se busca"),
                kinds: ("", ""),
                name: None,
            },
        }
    }
}
fn show(ask: &Ask) -> Result<PathBuf> {
    unsafe {
        let (label, pattern, title) = (wide(ask.kinds.0), wide(ask.kinds.1), wide(ask.title));
        let filter = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(pattern.as_ptr()),
        }];
        let save = ask.name.is_some();
        let dialog: IFileDialog = if save {
            let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)?;
            windows::core::Interface::cast(&d)?
        } else {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            windows::core::Interface::cast(&d)?
        };
        let mut options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR;
        if ask.kinds.1.is_empty() {
            options |= FOS_PICKFOLDERS
        } else {
            dialog.SetFileTypes(&filter)?
        }
        dialog.SetTitle(PCWSTR(title.as_ptr()))?;
        dialog.SetOptions(options)?;
        if let Some(name) = &ask.name {
            let extension = wide(ask.kinds.1.rsplit('.').next().unwrap_or(""));
            let name = wide(name);
            dialog.SetFileName(PCWSTR(name.as_ptr()))?;
            dialog.SetDefaultExtension(PCWSTR(extension.as_ptr()))?;
        }
        dialog.Show(None)?;
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(text?))
    }
}
/// Abre el diálogo. La respuesta llega con un aviso `RESULT` a la ventana del dock.
pub fn pick(purpose: Purpose, dock: isize) -> Answer {
    let (send, receive) = channel();
    if crate::paths::tame() {
        let _ = send.send((purpose, None));
        events::ready(dock);
        return receive;
    }
    std::thread::spawn(move || {
        let path = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let path = show(&purpose.ask()).ok();
            CoUninitialize();
            path
        };
        let _ = send.send((purpose, path));
        events::ready(dock)
    });
    receive
}
