//! El instalador: lleva los programas adentro y los deja en la carpeta de la persona.
//! `--carpeta <ruta> --simular` copia ahí y cuenta qué accesos y claves crearía, sin crearlos.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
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
const FILES: [(&str, &[u8]); 4] = [
    part!("veil.exe"),
    part!("veil-scene.exe"),
    part!("Restaurar barra.cmd"),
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
        return fail("Windows no dijo dónde está tu carpeta");
    };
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
    ask("No pude instalar VEIL", why, &[], None);
}
fn install(p: &Places) {
    let before = install::installed().filter(|_| p.exe().exists());
    let (head, text, button) = match before.as_deref().map(|v| (v, compare(VERSION, v))) {
        None => (
            format!("Instalar VEIL {VERSION}"),
            "Se copia en tu carpeta de usuario: no hace falta ser administrador. Tu barra de Windows queda como está hasta que vos elijas otra cosa.".into(),
            "Instalar".into(),
        ),
        Some((v, Ordering::Greater)) => (
            format!("Actualizar VEIL a la {VERSION}"),
            format!("Tenés la {v}. Tus ajustes se conservan."),
            "Actualizar".into(),
        ),
        Some((v, Ordering::Equal)) => (
            format!("VEIL {v} ya está instalado"),
            "Podés volver a copiar sus archivos. Tus ajustes se conservan.".into(),
            "Volver a instalar".into(),
        ),
        Some((v, Ordering::Less)) => (
            "Tenés una versión más nueva".into(),
            format!("La instalada es la {v} y esta es la {VERSION}. Una versión anterior puede no entender tus ajustes."),
            format!("Volver a la {VERSION}\nQueda una copia de tus ajustes en la carpeta copias"),
        ),
    };
    let running = setup::running();
    let text = match &running {
        Some(_) => format!("{text}\n\nVEIL está abierto: se cierra y se vuelve a abrir."),
        None => text,
    };
    let button: String = button;
    if ask(&head, &text, &[&button], None).0.is_none() {
        return;
    }
    let mut bring = None;
    if !p.data.join("config.toml").exists() {
        if let Some(from) = install::own_settings(running.clone(), std::env::current_exe().ok()) {
            let text = format!(
                "Están en {}. Los copio a {} y el original no se toca.",
                from.display(),
                p.data.display()
            );
            match ask(
                "Encontré tus ajustes de VEIL",
                &text,
                &["Traerlos", "Empezar de cero\nVas a ver la bienvenida"],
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
        if ask("VEIL sigue abierto", &why, &["Volver a intentar"], None)
            .0
            .is_none()
        {
            return;
        }
    }
    let work = || -> Result<(), String> {
        if let Some(from) = &bring {
            install::bring(from, &p.data).map_err(|e| format!("No pude traer tus ajustes: {e}"))?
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
            fail(&format!("No pude abrir {}: {e}", exe.display()))
        }
    }
}
