//! Los videos de una carpeta. Lo usan los dos ejecutables: VEIL los muestra y `veil-scene` los pasa.
use std::path::Path;

/// Lo que Windows puede reproducir, si tiene el códec.
const KINDS: [&str; 5] = ["mp4", "m4v", "mov", "mkv", "webm"];
/// Carpetas adentro de la elegida que también se miran.
pub const DEPTH: usize = 3;
pub const MOST: usize = 3000;
/// Separa las carpetas de una tanda. Windows no lo admite en una ruta.
const BAR: char = '|';

pub fn video(path: &Path) -> bool {
    let kind = path.extension().unwrap_or_default().to_string_lossy();
    KINDS.contains(&kind.to_lowercase().as_str())
}
/// Archivos aceptados de una carpeta, por nombre, y de las que tiene adentro.
pub fn collect(dir: &Path, depth: usize, out: &mut Vec<String>, accept: fn(&Path) -> bool) {
    let mut list: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    list.sort_by_key(|f| f.file_name().to_ascii_lowercase());
    for f in list {
        let Ok(kind) = f.file_type() else { continue };
        if out.len() >= MOST {
            return;
        }
        // Los enlaces no se siguen: podrían dar vueltas.
        if kind.is_dir() && depth > 0 {
            collect(&f.path(), depth - 1, out, accept)
        } else if kind.is_file() && accept(&f.path()) {
            out.push(f.path().to_string_lossy().into_owned())
        }
    }
}
/// Nombre de un archivo, para contar cuál es.
#[allow(dead_code)]
pub fn name(path: &str) -> String {
    let name = Path::new(path).file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
/// Si un archivo está en esa carpeta o en una de adentro.
#[allow(dead_code)]
pub fn inside(path: &str, folder: &str) -> bool {
    let folder = folder.trim_end_matches('\\').to_lowercase();
    let path = path.to_lowercase();
    let rest = path.strip_prefix(&folder);
    !folder.is_empty() && rest.is_some_and(|r| r.starts_with('\\'))
}
/// Los videos de varias carpetas, sin repetir.
pub fn videos<S: AsRef<str>>(dirs: &[S]) -> Vec<String> {
    let mut out = vec![];
    for path in dirs.iter().map(|d| Path::new(d.as_ref())) {
        // También puede ser un video suelto.
        if video(path) && path.is_file() {
            out.push(path.to_string_lossy().into_owned())
        } else {
            collect(path, DEPTH, &mut out, video)
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.to_lowercase()));
    out
}
/// Carpetas de una tanda, como quedan en `scenes.playlist`.
#[allow(dead_code)]
pub fn folders(tape: &str) -> Vec<&str> {
    tape.split(BAR).filter(|f| !f.is_empty()).collect()
}
#[allow(dead_code)]
pub fn tape(folders: &[String]) -> String {
    folders.join(&BAR.to_string())
}

#[test]
fn only_videos_and_never_twice() {
    let dir = std::env::temp_dir().join(format!("veil-films-{}", std::process::id()));
    std::fs::create_dir_all(dir.join(r"b\c\d\e")).unwrap();
    for file in [
        "a.MP4",
        "z.mkv",
        "nota.txt",
        "d.mp4.txt",
        r"b\uno.webm",
        r"b\c\d\dos.Mov",
        r"b\c\d\e\lejos.mp4",
    ] {
        std::fs::write(dir.join(file), "x").unwrap()
    }
    let [all, inner] = [dir.clone(), dir.join("b")].map(|d| d.to_string_lossy().into_owned());
    let list = videos(&[all.clone(), inner.clone()]);
    let names: Vec<_> = list.iter().map(|p| p[all.len() + 1..].to_owned()).collect();
    // La de adentro ya se miró; a la cuarta no se llega desde la primera, sí desde la segunda.
    assert_eq!(
        names,
        [
            "a.MP4",
            r"b\c\d\dos.Mov",
            r"b\uno.webm",
            "z.mkv",
            r"b\c\d\e\lejos.mp4"
        ]
    );
    // Uno suelto va donde se lo puso, y no se repite con el de su carpeta.
    let one = format!(r"{all}\z.mkv");
    let mixed = videos(&[one.clone(), all.clone(), format!(r"{all}\nota.txt")]);
    assert_eq!((mixed.len(), &mixed[0]), (4, &one));
    assert!(inside(&one, &all) && inside(&one.to_uppercase(), &format!(r"{all}\")));
    assert!(!inside(&one, "") && !inside(r"C:\ab\x.mp4", r"C:\a"));
    let both = [all, inner];
    assert_eq!(folders(&tape(&both)), both);
    assert!(folders("").is_empty() && videos::<&str>(&[]).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}
