//! El reproductor de fondo con videos de verdad, fuera de la pantalla. Solo los lee.
//! `VEIL_VIDEOS=<carpeta> cargo test --test video -- --ignored --nocapture`
//! Con `VEIL_SCENE` prueba ese `veil-scene.exe` en vez del recién compilado.
#[allow(dead_code)]
#[path = "../src/films.rs"]
mod films;
#[allow(dead_code)]
#[path = "../src/job.rs"]
mod job;
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    os::windows::io::AsRawHandle,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};

struct Player {
    child: Child,
    send: Option<ChildStdin>,
    lines: Receiver<Value>,
    job: job::Job,
}
impl Player {
    fn open() -> Self {
        let exe = std::env::var("VEIL_SCENE");
        let exe = exe.unwrap_or(env!("CARGO_BIN_EXE_veil-scene").into());
        let scene = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/escenas/video");
        let mut child = Command::new(exe)
            .args(["--lugar", "over", "--zona", "-4000,-4000,1920,1080,1"])
            .arg("--escena")
            .arg(scene)
            .args(["--datos", "x"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // El mismo encierro que le pone VEIL.
        let job = job::Job::new(job::MEMORY).unwrap();
        assert!(job.take(child.as_raw_handle() as isize));
        let (tx, lines) = channel();
        let out = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                println!("    {line}");
                let _ = tx.send(serde_json::from_str(&line).unwrap_or(Value::Null));
            }
        });
        let send = child.stdin.take();
        Self {
            child,
            send,
            lines,
            job,
        }
    }
    fn say(&mut self, v: Value) {
        writeln!(self.send.as_mut().unwrap(), "{v}").unwrap()
    }
    fn option(&mut self, id: &str, v: Value) {
        self.say(json!({"kind": "opcion", "id": id, "value": v}))
    }
    fn wait(&self, kind: &str, time: u64) -> Value {
        let end = Instant::now() + Duration::from_secs(time);
        while let Ok(v) = self
            .lines
            .recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            if v["kind"] == kind {
                return v;
            }
        }
        panic!("no llegó «{kind}» en {time} s")
    }
    fn at(&mut self) -> f64 {
        while self.lines.try_recv().is_ok() {}
        self.say(json!({"kind": "avance"}));
        self.wait("avance", 3)["segundo"].as_f64().unwrap()
    }
    /// Cuánto avanzó en este rato. Si dio la vuelta, se le suma el largo.
    fn run(&mut self, time: f64, length: f64) -> f64 {
        let from = self.at();
        std::thread::sleep(Duration::from_secs_f64(time));
        let now = self.at() - from;
        if now < -0.05 {
            now + length
        } else {
            now
        }
    }
    fn close(mut self) {
        self.send = None;
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end {
            if let Some(s) = self.child.try_wait().unwrap() {
                return assert_eq!(s.code(), Some(0));
            }
            std::thread::sleep(Duration::from_millis(20))
        }
        panic!("sigue abierto tres segundos después de cortar la entrada")
    }
}
/// Formato y cuadros por segundo, leídos del índice del MP4.
fn look(path: &str) -> Option<(&'static str, f64)> {
    const PART: u64 = 6 << 20;
    let mut f = fs::File::open(path).ok()?;
    let mut data = vec![];
    // El índice va al principio o al final.
    Read::by_ref(&mut f)
        .take(PART)
        .read_to_end(&mut data)
        .ok()?;
    let long = f.metadata().ok()?.len();
    if long > PART {
        f.seek(SeekFrom::Start(PART.max(long - PART))).ok()?;
        f.read_to_end(&mut data).ok()?;
    }
    let find = |name: &[u8], from: usize| {
        let at = data[from..].windows(4).position(|w| w == name)?;
        Some(at + from)
    };
    let number = |at: usize| {
        let b = data.get(at..at + 4)?;
        Some(u32::from_be_bytes(b.try_into().ok()?) as f64)
    };
    let video = find(b"vmhd", 0)?;
    let head = data[..video].windows(4).rposition(|w| w == b"mdhd")?;
    let scale = number(head + if data[head + 4] == 1 { 24 } else { 16 })?;
    let step = number(find(b"stts", video)? + 16)?;
    let kind = if find(b"avc1", video).is_some_and(|i| i < video + 4000) {
        "H.264"
    } else if [b"hvc1", b"hev1"].iter().any(|n| find(*n, video).is_some()) {
        "HEVC"
    } else {
        ""
    };
    Some((kind, (scale / step).round()))
}
fn folder() -> String {
    std::env::var("VEIL_VIDEOS").expect("falta VEIL_VIDEOS: una carpeta con videos")
}

#[test]
#[ignore = "abre el reproductor con los videos de VEIL_VIDEOS"]
fn plays_pauses_and_closes() {
    let all: Vec<_> = films::videos(&[folder()])
        .into_iter()
        .filter_map(|f| look(&f).map(|(kind, rate)| (f, kind, rate)))
        .collect();
    let pick = |kind: &str, rate: f64| {
        let mut list = all.iter().filter(|v| v.1 == kind && v.2 == rate);
        list.next()
            .unwrap_or_else(|| panic!("no hay {kind} a {rate}"))
    };
    for (file, kind, rate) in [pick("H.264", 30.), pick("HEVC", 30.), pick("HEVC", 60.)] {
        println!("{kind} a {rate:.0}: {}", films::name(file));
        let start = Instant::now();
        let mut p = Player::open();
        p.option("archivo", json!(file));
        let clip = p.wait("video", 20);
        p.wait("lista", 5);
        println!("  a la vista en {} ms", start.elapsed().as_millis());
        assert_eq!(clip["archivo"], json!(file));
        let length = clip["segundos"].as_f64().unwrap();
        assert!(length > 1. && clip["ancho"].as_f64() > Some(1000.));

        let went = p.run(2., length);
        println!("  en 2 s avanzó {went:.2}");
        assert!((1.6..2.5).contains(&went));
        p.say(json!({"kind": "pausa", "si": true}));
        std::thread::sleep(Duration::from_millis(300));
        let went = p.run(1.2, length);
        println!("  en pausa avanzó {went:.3}");
        assert!(went.abs() < 0.02);
        p.say(json!({"kind": "pausa", "si": false}));
        std::thread::sleep(Duration::from_millis(300));
        let went = p.run(1.5, length);
        println!("  al seguir avanzó {went:.2}");
        assert!((1.1..2.).contains(&went));
        println!("  memoria: {} MB", p.job.spent().memory >> 20);
        p.close()
    }
}
#[test]
#[ignore = "abre el reproductor con los videos de VEIL_VIDEOS"]
fn plays_a_folder_and_skips_the_broken() {
    let dir: PathBuf = std::env::temp_dir().join(format!("veil-tanda-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let broken = dir.join("a.mp4");
    fs::write(&broken, "esto no es un video").unwrap();
    let mut p = Player::open();
    p.say(json!({"kind": "carpetas", "rutas": [dir, folder()]}));
    let skip = p.wait("salto", 20);
    assert_eq!(
        (&skip["archivo"], &skip["por"]),
        (&json!(broken), &json!("roto"))
    );
    let first = p.wait("video", 20);
    p.wait("lista", 5);
    p.say(json!({"kind": "siguiente"}));
    let second = p.wait("video", 20);
    assert_ne!(first["archivo"], second["archivo"]);
    assert_eq!(
        second["puesto"],
        json!(first["puesto"].as_u64().unwrap() + 1)
    );
    // Al volver a abrir sigue por donde iba.
    std::thread::sleep(Duration::from_secs(2));
    let at = p.at();
    p.close();
    let mut p = Player::open();
    p.say(json!({"kind": "seguir", "archivo": second["archivo"], "segundo": at}));
    p.say(json!({"kind": "carpetas", "rutas": [dir, folder()]}));
    assert_eq!(p.wait("video", 20)["archivo"], second["archivo"]);
    let now = p.at();
    println!("  había quedado en {at:.2} y siguió en {now:.2}");
    assert!((at - 0.2..at + 2.).contains(&now));
    p.close();
    // Con nada que se pueda ver, se va diciéndolo.
    let mut p = Player::open();
    p.say(json!({"kind": "carpetas", "rutas": [dir]}));
    p.wait("nada", 20);
    assert_eq!(p.child.wait().unwrap().code(), Some(8));
    fs::remove_dir_all(dir).unwrap()
}
