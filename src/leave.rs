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
            setup::ask(tr!("No pude empezar"), &e.to_string(), &[], None);
        }
        return;
    }
    let (chosen, keep) = setup::ask(
        tr!("¿Quitar VEIL?"),
        tr!("Primero vuelve la barra de Windows; después se borran el programa, sus accesos y las claves de tus conexiones."),
        &[tr!("Quitar VEIL")],
        Some((tr!("Conservar mis ajustes, temas y notas"), true)),
    );
    if chosen.is_none() {
        return;
    }
    paths::fix(places.data.clone());
    taskbar::give_back();
    if let Err(why) = setup::close_open(Duration::from_secs(5)) {
        setup::ask(tr!("VEIL sigue abierto"), &why, &[], None);
        return;
    }
    // Sin VEIL nadie las usa: no se dejan aunque se conserve lo demás.
    if let Some(bye) = crate::mind::plan::wipe() {
        bye()
    }
    // Si la imagen del escritorio está en lo que se borra, vuelve la que había antes.
    let spare = match keep {
        true => vec![],
        false => wallpaper::leave(&places.data),
    };
    let left = setup::remove(&places, keep, &spare);
    let mut text = if keep {
        say!(
            "Tus ajustes quedaron en {}",
            "Your settings are in {}",
            places.data.display()
        )
    } else {
        tr!("No quedó nada tuyo guardado.").into()
    };
    if !left.is_empty() {
        text = say!(
            "Esto quedó sin borrar porque está en uso:\n{}",
            "This wasn’t deleted because it’s in use:\n{}",
            left.join("\n")
        )
    }
    setup::ask(tr!("VEIL se quitó"), &text, &[], None);
}
