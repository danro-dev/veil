use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};
static ISOLATED: OnceLock<bool> = OnceLock::new();
static ROOT: OnceLock<PathBuf> = OnceLock::new();
pub fn isolate() {
    let _ = ISOLATED.set(true);
}
pub fn isolated() -> bool {
    ISOLATED.get() == Some(&true)
}
static TAME: AtomicBool = AtomicBool::new(false);
#[cfg(debug_assertions)]
pub fn calm() {
    TAME.store(true, Ordering::Relaxed)
}
/// Nada sale de VEIL: ni programas, ni sonido, ni radios, ni energía. Lo pide la prueba al azar; en
/// la versión que se entrega siempre es que no.
pub fn tame() -> bool {
    cfg!(debug_assertions) && TAME.load(Ordering::Relaxed)
}
pub fn root() -> &'static Path {
    ROOT.get().expect(tr!("Carpeta de datos sin inicializar"))
}
/// Ya se sabe dónde van los datos.
pub fn known() -> bool {
    ROOT.get().is_some()
}
pub fn config() -> PathBuf {
    root().join("config.toml")
}
pub fn portable() -> io::Result<PathBuf> {
    let exe = env::current_exe()?;
    let dir = exe.parent().ok_or(io::ErrorKind::InvalidInput)?;
    Ok(if dir.parent().is_some_and(|p| p.ends_with("target")) {
        dir.parent().and_then(Path::parent).unwrap_or(dir)
    } else {
        dir
    }
    .to_owned())
}
fn choose(dir: &Path, explicit: Option<PathBuf>, local: Option<PathBuf>) -> io::Result<PathBuf> {
    if let Some(p) = explicit {
        return std::path::absolute(p);
    }
    if dir.join("config.toml").try_exists()? || dir.join("portable.txt").is_file() {
        return Ok(dir.to_owned());
    }
    Ok(local.ok_or(io::ErrorKind::NotFound)?.join("VEIL"))
}
fn option(name: &str) -> io::Result<Option<PathBuf>> {
    let mut args = env::args_os().skip(1);
    if !args.any(|a| a == name) {
        return Ok(None);
    }
    Ok(Some(
        args.next()
            .filter(|s| !s.is_empty() && !s.to_string_lossy().starts_with("--"))
            .ok_or(io::ErrorKind::InvalidInput)?
            .into(),
    ))
}
/// Al desinstalar se sabe cuál es y no hay que crear nada.
pub fn fix(dir: PathBuf) {
    let _ = ROOT.set(dir);
}
pub fn setup() -> io::Result<()> {
    let testing = option("--aislado")?;
    if testing.is_some() {
        isolate()
    }
    let explicit = if env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--guard-taskbar" || s == "--escuchar")
    {
        testing.or(option("--datos")?)
    } else {
        testing
    };
    let dir = choose(
        &portable()?,
        explicit,
        env::var_os("LOCALAPPDATA").map(PathBuf::from),
    )?;
    fs::create_dir_all(&dir)?;
    for folder in [
        "temas", "perfiles", "escenas", "iconos", "cache", "copias", "notas", "agenda",
    ] {
        fs::create_dir_all(dir.join(folder))?;
    }
    env::set_current_dir(&dir)?;
    ROOT.set(dir).map_err(|_| io::ErrorKind::AlreadyExists)?;
    if isolated() && !config().try_exists()? {
        use io::Write;
        fs::File::create_new(config())?.write_all(include_bytes!("../config.example.toml"))?;
    }
    Ok(())
}
#[test]
fn roots() {
    let temp = env::temp_dir().join(format!("veil-roots-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let dir = temp.join("bin");
    fs::create_dir(&dir).unwrap();
    assert_eq!(
        choose(&dir, None, Some(temp.clone())).unwrap(),
        temp.join("VEIL")
    );
    for name in ["portable.txt", "config.toml"] {
        let marker = dir.join(name);
        fs::write(&marker, "").unwrap();
        assert_eq!(choose(&dir, None, None).unwrap(), dir);
        assert_eq!(choose(&dir, Some(temp.clone()), None).unwrap(), temp);
        fs::remove_file(marker).unwrap();
    }
    fs::remove_dir(dir).unwrap();
    fs::remove_dir(temp).unwrap();
}
