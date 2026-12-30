//! El instalador: lleva los programas adentro y los deja en la carpeta de la persona.
//! `--carpeta <ruta> --simular` copia ahí y cuenta qué accesos y claves crearía, sin crearlos.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
#[path = "../lang.rs"]
mod lang;
// Quitarse y empezar con Windows los usa solo veil.exe.
#[allow(dead_code)]
#[path = "../setup.rs"]
mod setup;
use setup::{
    ask,
    install::{self, compare},
    Places, VERSION,
};
use std::{cmp::Ordering, path::PathBuf, time::Duration};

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
const FILES: [(&str, &[u8]); 6] = [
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
    let folder = args.iter().position(|a| a == "--carpeta");
    let folder = folder.and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let Some(mut places) = Places::real() else {
        return fail(tr!("Windows no dijo dónde está tu carpeta"));
    };
    // Quien ya lo usa en español lo sigue viendo así.
    let config = std::fs::read_to_string(places.data.join("config.toml"));
    lang::set(lang::wanted(&config.unwrap_or_default()));
    if args.iter().any(|a| a == "--simular") {
        let Some(folder) = folder else {
            eprintln!("Falta --carpeta <ruta>");
            std::process::exit(2)
        };
        (places.app, places.real) = (folder.clone(), false);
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
    install(&places)
}
fn fail(why: &str) {
    ask(tr!("No pude instalar VEIL"), why, &[], None);
}
fn install(p: &Places) {
    let before = install::installed().filter(|_| p.exe().exists());
    let (head, text, button) = match before.as_deref().map(|v| (v, compare(VERSION, v))) {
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
    let running = setup::running();
    let text = match &running {
        Some(_) => say!(
            "{text}\n\nVEIL está abierto: se cierra y se vuelve a abrir.",
            "{text}\n\nVEIL is open: it will close and open again."
        ),
        None => text,
    };
    let button: String = button;
    if ask(&head, &text, &[&button], None).0.is_none() {
        return;
    }
    let mut bring = None;
    if !p.data.join("config.toml").exists() {
        if let Some(from) = install::own_settings(running.clone(), std::env::current_exe().ok()) {
            let text = say!(
                "Están en {}. Los copio a {} y el original no se toca.",
                "They’re in {}. I’ll copy them to {} and leave the originals alone.",
                from.display(),
                p.data.display()
            );
            match ask(
                tr!("Encontré tus ajustes de VEIL"),
                &text,
                &[
                    tr!("Traerlos"),
                    tr!("Empezar de cero\nVas a ver la bienvenida"),
                ],
                None,
            )
            .0
            {
                Some(0) => bring = Some(from),
                Some(_) => {}
                None => return,
            }
        }
    }
    while let Err(why) = setup::close_open(Duration::from_secs(5)) {
        if ask(
            tr!("VEIL sigue abierto"),
            &why,
            &[tr!("Volver a intentar")],
            None,
        )
        .0
        .is_none()
        {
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
    // Si algo falló, sigue la copia que ya estabas usando.
    let open = match work() {
        Ok(()) => Some(p.exe()),
        Err(e) => {
            fail(&e);
            running
        }
    };
    if let Some(exe) = open {
        if let Err(e) = std::process::Command::new(&exe).spawn() {
            fail(&say!(
                "No pude abrir {}: {e}",
                "I couldn’t open {}: {e}",
                exe.display()
            ))
        }
    }
}
