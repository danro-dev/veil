//! Trae una página que no se escribió para VEIL: un HTML suelto, una carpeta o un fondo de Lively
//! Wallpaper. VEIL le escribe la ficha y le saca la vista. El original no se toca.
use crate::{
    lang, scene,
    scene::{Miss, Scene},
    search, themes,
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const LIVELY: &str = "LivelyInfo.json";
/// Lo que se lee de una página para saber cómo se llama.
const HEAD: u64 = 256 << 10;
/// Nombres que no dicen nada: los pone el editor.
const IDLE: [&str; 6] = [
    "document",
    "documento",
    "index",
    "untitled",
    "sin título",
    "html",
];

#[derive(Debug)]
pub struct Done {
    pub id: String,
    pub name: String,
    /// Lo que la página pidió y no tiene.
    pub lost: Vec<Miss>,
    /// Se le pudo sacar la vista.
    pub seen: bool,
}
/// Una página encontrada, antes de copiar nada.
#[derive(Debug)]
struct Found {
    dir: PathBuf,
    files: Vec<PathBuf>,
    entry: PathBuf,
    /// Un archivo suelto pasa a llamarse como se llaman todas.
    alone: bool,
    name: String,
}
/// Copia la página a `into` y devuelve con qué identificador quedó. `shoot` le saca la vista en su
/// carpeta y cuenta qué le faltó.
pub fn adopt(
    from: &Path,
    into: &Path,
    taken: &[&str],
    shoot: impl FnOnce(&Path) -> Option<Vec<Miss>>,
) -> Result<Done, String> {
    let page = if from.is_dir() {
        folder(from)?
    } else {
        file(from)?
    };
    let id = free(&page.name, into, taken).ok_or(tr!("Hay demasiadas escenas con ese nombre"))?;
    let entry = if page.alone {
        "index.html".into()
    } else {
        page.entry.to_string_lossy().replace('\\', "/")
    };
    let new = scene::aside(into, &id);
    let fail = |text: String| {
        let _ = fs::remove_dir_all(&new);
        text
    };
    let copy = || -> std::io::Result<()> {
        if page.alone {
            fs::create_dir_all(&new)?;
            fs::copy(page.dir.join(&page.entry), new.join(&entry))?;
        } else {
            scene::carry(&page.dir, &page.files, &new)?
        }
        fs::write(new.join(scene::FILE), sheet(&id, &page.name, &entry))
    };
    copy().map_err(|e| fail(scene::uncopied(e)))?;
    Scene::read(&new).map_err(fail)?;
    let lost = shoot(&new);
    let seen = lost.is_some();
    let end = || -> std::io::Result<()> {
        if !seen {
            let blank = include_bytes!("../assets/escenas/plantilla/vista.jpg");
            fs::write(new.join(scene::PICTURE), blank)?
        }
        fs::rename(&new, into.join(&id))
    };
    end().map_err(|e| fail(scene::uncopied(e)))?;
    Ok(Done {
        id,
        name: page.name,
        lost: lost.unwrap_or_default(),
        seen,
    })
}
/// Una página que todavía no es de nadie, lista para abrirse en una ventana. La que estaba se pisa.
pub fn draft(html: &str, dir: &Path) -> Result<Scene, String> {
    let name = title(html).unwrap_or_else(|| {
        lang::pick("Página del asistente", "Page from the assistant").to_owned()
    });
    let text = sheet("pagina", &name, "index.html").replace("fps = 30", "fps = 60");
    fs::create_dir_all(dir)
        .and_then(|()| fs::write(dir.join("index.html"), html))
        .and_then(|()| fs::write(dir.join(scene::FILE), text))
        .map_err(scene::uncopied)?;
    Scene::parse(&fs::read_to_string(dir.join(scene::FILE)).unwrap_or_default())
}
/// Cómo se llama una página, si lo dice.
pub fn titled(html: &str) -> Option<String> {
    title(html)
}
/// La ficha. Recibe el ratón: es lo que hacen casi todas las que se bajan de internet.
fn sheet(id: &str, name: &str, entry: &str) -> String {
    let [id, name, entry] = [id, name, entry].map(|t| toml::Value::String(t.into()));
    let note = lang::pick(
        "# La escribió VEIL al agregar la página. Se puede cambiar: ver docs/ESCENAS.md",
        "# VEIL wrote this when the page was added. You can change it: see docs/SCENES.md",
    );
    format!(
        "{note}\nformat = 1\nid = {id}\nname = {name}\nentry = {entry}\npermissions = [\"mouse\"]\nfps = 30\n"
    )
}
fn file(path: &Path) -> Result<Found, String> {
    use std::os::windows::fs::MetadataExt;
    if !scene::page(path) {
        return Err(tr!("Ese archivo no es una página HTML").into());
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let m = fs::symlink_metadata(path)
        .map_err(|_| say!("No se pudo leer {name}", "Couldn’t read {name}"))?;
    if !m.is_file() || m.file_attributes() & 0x400 != 0 {
        return Err(say!(
            "«{name}» es un enlace a otro lugar",
            "“{name}” is a link to somewhere else"
        ));
    }
    if m.len() > scene::BYTES {
        return Err(tr!("La escena supera los 200 MB o los 2000 archivos").into());
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    Ok(Found {
        dir: path.parent().unwrap_or(path).to_owned(),
        files: vec![],
        entry: path.file_name().unwrap_or_default().into(),
        alone: true,
        name: called(path, &stem),
    })
}
fn folder(from: &Path) -> Result<Found, String> {
    let dir = inner(from);
    let files = scene::survey(&dir, true)?;
    let lively = lively(&dir);
    let entry = match lively.as_ref().and_then(|l| l.1.clone()) {
        Some(named) => listed(&files, &named).ok_or_else(|| {
            say!(
                "Este fondo de Lively abre «{}», que no es una página de la carpeta. VEIL solo trae los que son HTML.",
                "This Lively wallpaper opens “{}”, which isn’t a page in the folder. VEIL only brings in HTML ones.",
                clean(&named).unwrap_or_default()
            )
        })?,
        None => main(&files)?,
    };
    let own = from.file_name().unwrap_or_default().to_string_lossy();
    let name = match lively.and_then(|l| clean(&l.0)) {
        Some(title) => title,
        None => called(&dir.join(&entry), &own),
    };
    Ok(Found {
        dir,
        files,
        entry,
        alone: false,
        name,
    })
}
/// Un paquete descomprimido suele traer una carpeta adentro de otra.
fn inner(from: &Path) -> PathBuf {
    let mut dir = from.to_owned();
    for _ in 0..3 {
        let mut all = fs::read_dir(&dir).into_iter().flatten().flatten();
        match (all.next(), all.next()) {
            (Some(one), None) if one.file_type().is_ok_and(|t| t.is_dir()) => dir = one.path(),
            _ => break,
        }
    }
    dir
}
/// Título y archivo que abre, según Lively. Lo demás que dice su ficha no hace falta.
fn lively(dir: &Path) -> Option<(String, Option<String>)> {
    let data = head(&dir.join(LIVELY))?;
    let v: serde_json::Value = serde_json::from_str(data.trim_start_matches('\u{feff}')).ok()?;
    let text = |key: &str| v[key].as_str().unwrap_or("").to_owned();
    let file = Some(text("FileName")).filter(|f| !f.is_empty());
    Some((text("Title"), file))
}
/// Ese archivo, si es una página de las que se van a copiar.
fn listed(files: &[PathBuf], name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/").to_lowercase();
    let name = name.trim_start_matches("./");
    let same = |f: &&PathBuf| f.to_string_lossy().replace('\\', "/").to_lowercase() == name;
    files.iter().filter(|f| scene::page(f)).find(same).cloned()
}
/// La `index.html` de más afuera o, si no hay, la única página.
fn main(files: &[PathBuf]) -> Result<PathBuf, String> {
    let pages: Vec<_> = files.iter().filter(|f| scene::page(f)).collect();
    let index = pages.iter().filter(|f| {
        let stem = f.file_stem().unwrap_or_default();
        stem.eq_ignore_ascii_case("index")
    });
    if let Some(first) = index.min_by_key(|f| (f.components().count(), f.as_os_str().len())) {
        return Ok(first.to_path_buf());
    }
    match pages[..] {
        [one] => Ok(one.clone()),
        [] => Err(tr!("En esa carpeta no hay ninguna página HTML. Las fotos van en Presentación y los videos en Videos.").into()),
        _ => Err(tr!("Hay varias páginas y ninguna se llama index.html: agregá el archivo que corresponda o cambiale el nombre").into()),
    }
}
/// El principio de un archivo de texto. Los viejos no vienen en UTF-8.
fn head(path: &Path) -> Option<String> {
    let mut data = vec![];
    fs::File::open(path)
        .ok()?
        .take(HEAD)
        .read_to_end(&mut data)
        .ok()?;
    Some(match std::str::from_utf8(&data) {
        Ok(text) => text.to_owned(),
        // Solo se cortó la última letra.
        Err(e) if e.error_len().is_none() => {
            String::from_utf8_lossy(&data[..e.valid_up_to()]).into_owned()
        }
        Err(_) => data.iter().map(|b| *b as char).collect(),
    })
}
/// Cómo se llama una página: su título o, si no dice nada, el nombre de su archivo o carpeta.
fn called(page: &Path, own: &str) -> String {
    let title = head(page).as_deref().and_then(title);
    let title = title.filter(|t| !IDLE.contains(&t.to_lowercase().as_str()));
    title
        .or_else(|| clean(own))
        .unwrap_or_else(|| tr!("Página sin nombre").into())
}
fn title(html: &str) -> Option<String> {
    let low = html.to_ascii_lowercase();
    let at = low.find("<title")?;
    let start = at + low[at..].find('>')? + 1;
    let end = start + low[start..].find("</title")?;
    clean(&plain(&html[start..end]))
}
/// Los signos que en un HTML se escriben con `&`.
fn plain(text: &str) -> String {
    let sign = |name: &str| {
        let code = |n: &str| match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => n.parse().ok(),
        };
        match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => char::from_u32(code(name.strip_prefix('#')?)?),
        }
    };
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let end = rest.find(';').filter(|e| *e < 10);
        match end.and_then(|e| Some((sign(&rest[..e])?, e))) {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..]
            }
            None => out.push('&'),
        }
    }
    out + rest
}
/// En un solo renglón y del largo que admite una ficha.
fn clean(text: &str) -> Option<String> {
    let words: Vec<_> = text.split_whitespace().collect();
    let text: String = words
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(60)
        .collect();
    Some(text.trim().to_owned()).filter(|t| !t.is_empty())
}
/// Un identificador que nadie usa.
fn free(name: &str, into: &Path, taken: &[&str]) -> Option<String> {
    // En otro alfabeto no queda ninguna letra para armarlo.
    let known = search::fold(name)
        .bytes()
        .any(|b| b.is_ascii_alphanumeric());
    let base = if known {
        themes::slug(name)
    } else {
        lang::pick("pagina", "page").into()
    };
    let base = base.get(..36).unwrap_or(&base).trim_end_matches('-');
    (1..1000)
        .map(|n| match n {
            1 => base.to_owned(),
            n => format!("{base}-{n}"),
        })
        .find(|id| {
            scene::name(id)
                && scene::inside(id).is_some()
                && !taken.contains(&id.as_str())
                && !into.join(id).exists()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Place(PathBuf);
    impl Place {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("veil-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("escenas")).unwrap();
            Self(dir)
        }
        fn put(&self, name: &str, data: impl AsRef<[u8]>) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, data).unwrap();
            path
        }
        fn adopt(&self, from: &str) -> Result<Done, String> {
            adopt(
                &self.0.join(from),
                &self.0.join("escenas"),
                &["lluvia"],
                |_| None,
            )
        }
        fn read(&self, id: &str) -> Scene {
            Scene::read(&self.0.join("escenas").join(id)).unwrap()
        }
    }
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn a_loose_page() {
        let p = Place::new("suelta");
        p.put(
            "bajados/Mi Ojo (1).HTM",
            "<html><TITLE lang=es>\n Ojo &amp; puntero &#9733; </TITLE>",
        );
        p.put("bajados/otra cosa.exe", "MZ");
        let done = p.adopt("bajados/Mi Ojo (1).HTM").unwrap();
        assert_eq!(
            (done.id.as_str(), done.name.as_str(), done.seen),
            ("ojo-puntero", "Ojo & puntero ★", false)
        );
        let s = p.read("ojo-puntero");
        assert_eq!((s.entry.as_str(), s.fps), ("index.html", 30));
        assert!(s.may(scene::Grant::Mouse) && s.permissions.len() == 1);
        // Solo viene la página: lo que había al lado no es suyo.
        let files = fs::read_dir(p.0.join("escenas/ojo-puntero")).unwrap();
        assert_eq!(files.count(), 3);
        // Otra vez la misma: queda al lado, sin pisar la anterior.
        assert_eq!(
            p.adopt("bajados/Mi Ojo (1).HTM").unwrap().id,
            "ojo-puntero-2"
        );
        assert!(p
            .adopt("bajados/otra cosa.exe")
            .unwrap_err()
            .contains("HTML"));
        assert!(p.adopt("bajados/no está.html").is_err());
        assert_eq!(fs::read_dir(p.0.join("escenas")).unwrap().count(), 2);
    }
    #[test]
    fn names() {
        let p = Place::new("nombres");
        for (file, data, id, name) in [
            // El identificador de una de VEIL no se repite.
            (
                "a.html",
                "<title>Lluvia</title>".as_bytes(),
                "lluvia-2",
                "Lluvia",
            ),
            (
                "Reloj de arena.html",
                b"<title>Document</title>",
                "reloj-de-arena",
                "Reloj de arena",
            ),
            ("b.html", b"<title></title>", "b", "b"),
            // Uno viejo, en Latin-1.
            ("c.html", b"<title>A\xf1o</title>", "ano", "Año"),
            // Windows no deja que una carpeta se llame así.
            ("d.html", b"<title>Con</title>", "con-2", "Con"),
            (
                "e.html",
                "<title>星空</title>".as_bytes(),
                lang::pick("pagina", "page"),
                "星空",
            ),
        ] {
            p.put(file, data);
            let done = p.adopt(file).unwrap();
            assert_eq!((done.id.as_str(), done.name.as_str()), (id, name), "{file}");
        }
        let long = "palabra ".repeat(40);
        p.put("f.html", format!("<title>{long}\u{7}</title>"));
        let done = p.adopt("f.html").unwrap();
        assert!(done.name.chars().count() <= 60 && done.id.len() <= 40);
        assert_eq!(plain("a &copy; b & c &#x41;&#0;"), "a &copy; b & c A\0");
    }
    #[test]
    fn a_folder() {
        let p = Place::new("carpeta");
        // Descomprimida: una carpeta adentro de otra, con cosas que una página no usa.
        p.put("zip/fondo/src/index.html", "<title>De más adentro</title>");
        p.put("zip/fondo/index.html", "<title>Galaxia propia</title>");
        p.put("zip/fondo/js/a b.js", "1");
        p.put("zip/fondo/.git/config", "x");
        p.put("zip/fondo/LICENSE", "x");
        p.put("zip/fondo/abrir.exe", "MZ");
        let done = p.adopt("zip").unwrap();
        assert_eq!(done.name, "Galaxia propia");
        let to = p.0.join("escenas/galaxia-propia");
        assert!(to.join("js/a b.js").is_file() && to.join("src/index.html").is_file());
        for no in [".git", "LICENSE", "abrir.exe"] {
            assert!(!to.join(no).exists(), "{no}");
        }
        // La única página, con un nombre cualquiera.
        p.put("una/web/fondo ñ.html", "x");
        p.put("una/datos.json", "{}");
        assert_eq!(p.adopt("una").unwrap().name, "una");
        assert_eq!(p.read("una").entry, "web/fondo ñ.html");
        p.put("dos/a.html", "x");
        p.put("dos/b.html", "x");
        assert!(p.adopt("dos").unwrap_err().contains("index.html"));
        p.put("fotos/a.png", "x");
        assert!(p.adopt("fotos").unwrap_err().contains("HTML"));
        assert!(!p.0.join("escenas/.fotos-nueva").exists());
    }
    #[test]
    fn from_lively() {
        let p = Place::new("lively");
        let info =
            |file: &str| format!("\u{feff}{{\"Title\":\"Eco\",\"Type\":1,\"FileName\":{file}}}");
        p.put("eco/LivelyInfo.json", info(r#"".\\Web\\Fondo.html""#));
        p.put("eco/LivelyProperties.json", "{}");
        p.put("eco/web/fondo.html", "<title>Otro</title>");
        p.put("eco/index.html", "no es esta");
        assert_eq!(p.adopt("eco").unwrap().name, "Eco");
        assert_eq!(p.read("eco").entry, "web/fondo.html");
        // Sin decir cuál abre, vale la regla de siempre.
        p.put("eco/LivelyInfo.json", info("null"));
        assert_eq!(p.adopt("eco").unwrap().id, "eco-2");
        assert_eq!(p.read("eco-2").entry, "index.html");
        for other in [
            r#""video.mp4""#,
            r#""https://ejemplo.com/""#,
            r#""../fuera.html""#,
        ] {
            p.put("eco/LivelyInfo.json", info(other));
            assert!(p.adopt("eco").unwrap_err().contains("Lively"), "{other}");
        }
    }
    #[test]
    fn limits() {
        let p = Place::new("limites");
        p.put("honda/index.html", "x");
        p.put("honda/1/2/3/4/5/6/7/8/9/a.js", "x");
        assert!(p.adopt("honda").is_err());
        p.put("muchos/index.html", "x");
        for i in 0..2000 {
            p.put(&format!("muchos/{i}.js"), "");
        }
        assert!(p.adopt("muchos").unwrap_err().contains("2000"));
        p.put("pesada/index.html", "x");
        let big = p.put("pesada/a.mp4", "");
        let file = fs::File::options().write(true).open(big).unwrap();
        file.set_len(scene::BYTES + 1).unwrap();
        assert!(p.adopt("pesada").unwrap_err().contains("200 MB"));
        // Una unión lleva afuera de la carpeta. Crearla no pide permisos.
        p.put("afuera/secreto.html", "x");
        p.put("trampa/index.html", "x");
        let [link, to] = [r"trampa\adentro", "afuera"].map(|n| p.0.join(n));
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&link, &to])
            .output();
        assert!(made.unwrap().status.success());
        assert!(p.adopt("trampa").unwrap_err().contains("adentro"));
        fs::remove_dir(link).unwrap();
        assert_eq!(fs::read_dir(p.0.join("escenas")).unwrap().count(), 0);
    }
    #[test]
    fn the_picture_and_what_is_missing() {
        let p = Place::new("vista");
        p.put("a.html", "x");
        let lost = Miss {
            site: "ejemplo.com".into(),
            file: "a.js".into(),
        };
        let done = adopt(&p.0.join("a.html"), &p.0.join("escenas"), &[], |dir| {
            // La mira antes de que aparezca en la lista.
            assert!(Scene::read(dir).is_ok() && scene::list(&p.0.join("escenas")).is_empty());
            fs::write(dir.join(scene::PICTURE), "foto").unwrap();
            Some(vec![lost.clone()])
        });
        let done = done.unwrap();
        assert!(done.seen && done.lost == [lost]);
        assert_eq!(fs::read(p.0.join("escenas/a/vista.jpg")).unwrap(), b"foto");
    }
    #[test]
    fn a_page_from_the_model() {
        let p = Place::new("borrador");
        let dir = p.0.join("cache/pagina");
        let first = draft("<!doctype html><title>Mi \"reloj\" &lt;3</title>", &dir).unwrap();
        assert_eq!((first.id.as_str(), first.fps), ("pagina", 60));
        assert_eq!(first.name, "Mi \"reloj\" <3");
        // La que sigue la pisa, y sin nombre tiene uno.
        let second = draft("<canvas></canvas>", &dir).unwrap();
        assert!(!second.name.is_empty() && second.name != first.name);
        assert_eq!(
            fs::read_to_string(dir.join("index.html")).unwrap(),
            "<canvas></canvas>"
        )
    }
}
