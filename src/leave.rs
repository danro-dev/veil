//! Quitar VEIL desde Aplicaciones instaladas. La barra de Windows vuelve antes que nada.
use crate::{
    paths,
    setup::{self, Places},
    taskbar, wallpaper,
};
use std::time::Duration;

pub fn run() {
    let (Some(places), Ok(exe)) = (Places::real(), std::env::current_exe()) else {
        return;
    };
    // Un programa no puede borrarse mientras corre: sigue una copia, que limpia Windows.
    if exe.parent() == Some(places.app.as_path()) {
        let name = format!("veil-quitar-{}.exe", std::process::id());
        let copy = std::env::temp_dir().join(name);
        let moved = std::fs::copy(&exe, &copy).and_then(|_| {
            std::process::Command::new(&copy)
                .arg("--desinstalar")
                .spawn()
        });
        if let Err(e) = moved {
            setup::ask("No pude empezar", &e.to_string(), &[], None);
        }
        return;
    }
    let (chosen, keep) = setup::ask(
        "¿Quitar VEIL?",
        "Primero vuelve la barra de Windows; después se borran el programa y sus accesos.",
        &["Quitar VEIL"],
        Some(("Conservar mis ajustes, temas y notas", true)),
    );
    if chosen.is_none() {
        return;
    }
    paths::fix(places.data.clone());
    taskbar::give_back();
    if let Err(why) = setup::close_open(Duration::from_secs(5)) {
        setup::ask("VEIL sigue abierto", &why, &[], None);
        return;
    }
    // Si la imagen del escritorio está en lo que se borra, vuelve la que había antes.
    let spare = match keep {
        true => vec![],
        false => wallpaper::leave(&places.data),
    };
    let left = setup::remove(&places, keep, &spare);
    let mut text = if keep {
        format!("Tus ajustes quedaron en {}", places.data.display())
    } else {
        "No quedó nada tuyo guardado.".into()
    };
    if !left.is_empty() {
        text = format!(
            "Esto quedó sin borrar porque está en uso:\n{}",
            left.join("\n")
        )
    }
    setup::ask("VEIL se quitó", &text, &[], None);
}
