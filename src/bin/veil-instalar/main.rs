//! El instalador: lleva los programas adentro y los deja en la carpeta de la persona.
//! `--carpeta <ruta> --simular` copia ahí y cuenta qué accesos y claves crearía, sin crearlos.
//! En desarrollo, `--probar` recorre las pantallas sola y `--fotos <carpeta>` las dibuja en PNG.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
#[path = "../../lang.rs"]
mod lang;
// Quitarse y empezar con Windows los usa solo veil.exe.
#[allow(dead_code)]
#[path = "../../setup.rs"]
mod setup;
#[path = "../../vault/sweep.rs"]
mod sweep;
/// Lo único de las claves que hace falta para desinstalar.
mod vault {
    pub fn forget_all() {
        crate::sweep::all("VEIL/")
    }
}
mod stage;
mod window;
use setup::{
    install::{self, compare},
    Places, VERSION,
};
use stage::Page;
use std::{cmp::Ordering, path::PathBuf, time::Duration};
use window::Face;

macro_rules! part {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/target/entrega/partes/",
                $name
            ))
            .as_slice(),
        )
    };
}
// `static` y no `const`: así los programas van adentro una sola vez.
static FILES: [(&str, &[u8]); 6] = [
    part!("veil.exe"),
    part!("veil-scene.exe"),
    part!("Restore taskbar.cmd"),
    part!("Restaurar barra.cmd"),
    part!("Help.md"),
    part!("Ayuda.md"),
];

fn main() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
    }
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let folder = args.iter().position(|a| a == "--carpeta");
    let folder = folder.and_then(|i| args.get(i + 1)).map(PathBuf::from);
    #[cfg(debug_assertions)]
    if let Some(i) = args.iter().position(|a| a == "--fotos") {
        return photos(&PathBuf::from(&args[i + 1]));
    }
    let Some(mut places) = Places::real() else {
        return fail(
            &mut Face::new(),
            tr!("Windows no dijo dónde está tu carpeta"),
        );
    };
    // Quien ya lo usa en español lo sigue viendo así.
    let config = std::fs::read_to_string(places.data.join("config.toml"));
    lang::set(lang::wanted(&config.unwrap_or_default()));
    if has("--simular") {
        let Some(folder) = folder else {
            eprintln!("Falta --carpeta <ruta>");
            std::process::exit(2)
        };
        (places.app, places.real) = (folder.clone(), false);
        if cfg!(debug_assertions) && has("--probar") {
            // Nunca le habla al VEIL que la persona tenga abierto.
            setup::only_tests();
            (places.app, places.data) = (folder.join("programa"), folder.join("datos"));
            return run(&places, &mut Face::new());
        }
        match install::place(&places, &FILES) {
            Ok(told) => {
                let text = told.join("\r\n");
                println!("{text}");
                let _ = std::fs::write(folder.join("simulacion.txt"), text);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return;
    }
    run(&places, &mut Face::new())
}
fn fail(face: &mut Face, why: &str) {
    face.ask(&|| Page {
        head: tr!("No pude instalar VEIL").into(),
        text: why.into(),
        buttons: vec![tr!("Cerrar").into()],
        ..Default::default()
    });
}
/// La primera pantalla, según lo que haya instalado.
fn welcome(before: Option<&str>, open: bool) -> Page {
    let (head, text, button) = match before.map(|v| (v, compare(VERSION, v))) {
        None => (
            say!("Instalar VEIL {VERSION}", "Install VEIL {VERSION}"),
            tr!("Se copia en tu carpeta de usuario: no hace falta ser administrador. Tu barra de Windows queda como está hasta que vos elijas otra cosa.").into(),
            tr!("Instalar").into(),
        ),
        Some((v, Ordering::Greater)) => (
            say!("Actualizar VEIL a la {VERSION}", "Update VEIL to {VERSION}"),
            say!("Tenés la {v}. Tus ajustes se conservan.", "You have {v}. Your settings are kept."),
            tr!("Actualizar").into(),
        ),
        Some((v, Ordering::Equal)) => (
            say!("VEIL {v} ya está instalado", "VEIL {v} is already installed"),
            tr!("Podés volver a copiar sus archivos. Tus ajustes se conservan.").into(),
            tr!("Volver a instalar").into(),
        ),
        Some((v, Ordering::Less)) => (
            tr!("Tenés una versión más nueva").into(),
            say!("La instalada es la {v} y esta es la {VERSION}. Una versión anterior puede no entender tus ajustes.", "{v} is installed and this one is {VERSION}. An older version may not understand your settings."),
            say!("Volver a la {VERSION}\nQueda una copia de tus ajustes en la carpeta copias", "Go back to {VERSION}\nA copy of your settings is kept in the “copias” folder"),
        ),
    };
    let text = if open {
        say!(
            "{text}\n\nVEIL está abierto: se cierra y se vuelve a abrir.",
            "{text}\n\nVEIL is open: it will close and open again."
        )
    } else {
        text
    };
    Page {
        head,
        text,
        buttons: vec![button],
        ..Default::default()
    }
}
fn found(from: &std::path::Path, to: &std::path::Path) -> Page {
    Page {
        head: tr!("Encontré tus ajustes de VEIL").into(),
        text: say!(
            "Están en {}. Los copio a {} y el original no se toca.",
            "They’re in {}. I’ll copy them to {} and leave the originals alone.",
            from.display(),
            to.display()
        ),
        buttons: [
            tr!("Traerlos"),
            tr!("Empezar de cero\nVas a ver la bienvenida"),
        ]
        .map(String::from)
        .into(),
        ..Default::default()
    }
}
fn copying() -> Page {
    Page {
        head: tr!("Instalando VEIL…").into(),
        text: tr!("Se están copiando los archivos y el acceso del menú Inicio.").into(),
        busy: true,
        open: true,
        ..Default::default()
    }
}
/// `open` dice si ya quedó abierto, porque lo estaba antes de actualizar.
fn done(open: bool) -> Page {
    let text = if open {
        tr!("Ya está abierto, con tus ajustes.")
    } else {
        tr!("Lo vas a encontrar en el menú Inicio.")
    };
    let thanks = tr!(
        "Es gratis y de código abierto. Una estrella en GitHub ayuda a que más gente lo encuentre."
    );
    Page {
        head: tr!("VEIL está listo").into(),
        text: format!("{text}\n\n{thanks}"),
        buttons: [
            if open {
                tr!("Listo")
            } else {
                tr!("Abrir VEIL")
            },
            tr!("★  Dar una estrella en GitHub"),
        ]
        .map(String::from)
        .into(),
        open: true,
        ..Default::default()
    }
}
fn run(p: &Places, face: &mut Face) {
    let before = install::installed().filter(|_| p.exe().exists());
    let running = setup::running();
    let first = || welcome(before.as_deref(), running.is_some());
    if face.ask(&first).is_none() {
        return;
    }
    let fresh = !p.data.join("config.toml").exists();
    let mut bring = None;
    if fresh {
        if let Some(from) = install::own_settings(running.clone(), std::env::current_exe().ok()) {
            match face.ask(&|| found(&from, &p.data)) {
                Some(0) => bring = Some(from),
                Some(_) => {}
                None => return,
            }
        }
    }
    while let Err(why) = setup::close_open(Duration::from_secs(5)) {
        let again = face.ask(&|| Page {
            head: tr!("VEIL sigue abierto").into(),
            text: why.clone(),
            buttons: vec![tr!("Volver a intentar").into()],
            ..Default::default()
        });
        if again.is_none() {
            return;
        }
    }
    let work = || -> Result<(), String> {
        if let Some(from) = &bring {
            install::bring(from, &p.data).map_err(|e| {
                say!(
                    "No pude traer tus ajustes: {e}",
                    "I couldn’t bring your settings over: {e}"
                )
            })?
        }
        install::place(p, &FILES).map(|_| ())
    };
    let result = face.work(copying(), work);
    // Si algo falló, sigue la copia que ya estabas usando.
    if let Err(e) = result {
        if let Some(exe) = running {
            open(face, &exe, false)
        }
        return fail(face, &e);
    }
    let was_open = running.is_some();
    if was_open {
        open(face, &p.exe(), false)
    }
    while let Some(i) = face.ask(&|| done(was_open)) {
        if i == 0 {
            if !was_open {
                open(face, &p.exe(), fresh && bring.is_none())
            }
            return;
        }
        window::browse(setup::PROJECT);
        if cfg!(debug_assertions) && !p.real {
            return;
        }
    }
}
/// La primera vez, VEIL arranca en el idioma en que se lo instaló.
fn open(face: &mut Face, exe: &std::path::Path, first: bool) {
    let mut call = std::process::Command::new(exe);
    if first && lang::spanish() {
        call.args(["--idioma", "es"]);
    }
    if cfg!(debug_assertions) && std::env::args().any(|a| a == "--probar") {
        return println!("Abrir {call:?}");
    }
    if let Err(e) = call.spawn() {
        fail(
            face,
            &say!(
                "No pude abrir {}: {e}",
                "I couldn’t open {}: {e}",
                exe.display()
            ),
        )
    }
}
/// Cada pantalla en los dos idiomas y a dos escalas, sin abrir ninguna ventana.
#[cfg(debug_assertions)]
fn photos(folder: &std::path::Path) {
    assert!(stage::ready());
    let (a, b) = (
        PathBuf::from(r"D:\Programas\VEIL"),
        PathBuf::from(r"C:\Users\Alex\AppData\Local\VEIL"),
    );
    for (dpi, tongue) in [(96, "en"), (120, "es"), (192, "en"), (192, "es")] {
        lang::set(tongue);
        let stage = stage::Stage::new(dpi);
        let pages = [
            ("instalar", welcome(None, false), 0.),
            ("actualizar", welcome(Some("1.0.0"), true), 0.),
            ("anterior", welcome(Some("9.0.0"), true), 0.),
            ("ajustes", found(&a, &b), 0.),
            ("copiando", copying(), 0.55),
            ("listo", done(false), 1.),
        ];
        for (i, (name, page, open)) in pages.into_iter().enumerate() {
            let touch = stage::Touch {
                hot: [0, 0, stage::AUTHOR, stage::BUTTON + 1, 0, 0][i],
                ring: [0, stage::BUTTON, 0, 0, 0, stage::BUTTON + 1][i],
                down: 0,
            };
            stage.paint(&page, open, 1., touch);
            let [w, h] = stage.size();
            // Nada se pisa ni se sale, con cualquier texto.
            let pieces = stage.layout(&page);
            for (i, p) in pieces.iter().enumerate() {
                let [x, y, pw, ph] = p.area;
                assert!(x >= 0 && y >= 0 && x + pw <= w && y + ph <= h, "{}", p.name);
                for q in &pieces[i + 1..] {
                    let [qx, qy, qw, qh] = q.area;
                    let apart = x + pw <= qx || qx + qw <= x || y + ph <= qy || qy + qh <= y;
                    assert!(apart, "{name} {tongue}: «{}» pisa «{}»", p.name, q.name);
                }
            }
            let file = folder.join(format!("{name}-{tongue}-{dpi}.png"));
            let mut out =
                png::Encoder::new(std::fs::File::create(file).unwrap(), w as u32, h as u32);
            out.set_color(png::ColorType::Rgba);
            let mut out = out.write_header().unwrap();
            out.write_image_data(&stage.pixels()).unwrap();
        }
    }
}
