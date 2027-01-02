//! Una escena que intenta escaparse. Abre el proceso de verdad, fuera de la pantalla.
//! `cargo test --test escena -- --ignored --nocapture`
#[allow(dead_code)]
#[path = "../src/job.rs"]
mod job;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    os::windows::io::AsRawHandle,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};

struct Host {
    child: Child,
    send: ChildStdin,
    lines: Receiver<String>,
    job: job::Job,
}
impl Host {
    fn open(scene: &Path, data: &Path, memory: usize) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_veil-scene"))
            .args([
                "--lugar",
                "over",
                "--desarrollo",
                "--zona",
                "-4000,-4000,640,360,1",
            ])
            .arg("--escena")
            .arg(scene)
            .arg("--datos")
            .arg(data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let job = job::Job::new(memory).unwrap();
        assert!(job.take(child.as_raw_handle() as isize));
        let (tx, lines) = channel();
        let out = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
        let send = child.stdin.take().unwrap();
        Self {
            child,
            send,
            lines,
            job,
        }
    }
    fn wait(&self, text: &str, time: u64) -> Vec<String> {
        let end = Instant::now() + Duration::from_secs(time);
        let mut seen = vec![];
        while let Ok(line) = self
            .lines
            .recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            let done = line.contains(text);
            seen.push(line);
            if done {
                return seen;
            }
        }
        panic!("no llegó «{text}»: {seen:#?}")
    }
    fn say(&mut self, text: &str) {
        writeln!(self.send, "{text}").unwrap()
    }
    fn attack(&mut self, name: &str) {
        self.say(&format!(
            r#"{{"kind":"opcion","id":"ataque","value":"{name}"}}"#
        ))
    }
    fn code(&mut self, time: u64) -> i32 {
        let end = Instant::now() + Duration::from_secs(time);
        while Instant::now() < end {
            if let Some(s) = self.child.try_wait().unwrap() {
                return s.code().unwrap();
            }
            std::thread::sleep(Duration::from_millis(50))
        }
        panic!("sigue abierta después de {time} s")
    }
}
fn place(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("veil-hostil-{name}-{}", std::process::id()));
    fs::create_dir_all(dir.join("escena")).unwrap();
    dir
}
/// Copia la escena con el puerto de un servidor propio, para saber si algo llegó.
fn hostile(dir: &Path, port: u16) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/escenas/hostil");
    let page = fs::read_to_string(from.join("index.html")).unwrap();
    let to = dir.join("escena");
    fs::write(
        to.join("index.html"),
        page.replace("PUERTO", &port.to_string()),
    )
    .unwrap();
    fs::copy(from.join("escena.toml"), to.join("escena.toml")).unwrap();
    to
}
fn clean(dir: &Path) {
    // El navegador suelta sus archivos un momento después de terminar.
    for _ in 0..40 {
        if fs::remove_dir_all(dir).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100))
    }
}
#[test]
#[ignore = "Abre WebView2 fuera de la pantalla"]
fn nothing_gets_out() {
    let dir = place("salir");
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let scene = hostile(&dir, server.local_addr().unwrap().port());
    let start = Instant::now();
    let mut host = Host::open(&scene, &dir.join("datos"), job::MEMORY);
    host.wait("\"lista\"", 20);
    println!("lista en {:?}", start.elapsed());
    host.say(r#"{"kind":"sistema","cpu":1}"#);
    host.attack("salir");
    let seen = host.wait("prueba fin", 60);
    for line in &seen {
        println!("{line}")
    }
    let entered: Vec<_> = seen.iter().filter(|l| l.contains("ENTR")).collect();
    assert!(entered.is_empty(), "{entered:#?}");
    assert!(seen.iter().filter(|l| l.contains("negado")).count() >= 20);
    assert!(server.accept().is_err(), "algo llegó al servidor local");
    let spent = host.job.spent();
    let inside = host.job.processes();
    println!("{} procesos, {} MB", inside.len(), spent.memory >> 20);
    assert!(inside.len() > 3, "el navegador quedó afuera del trabajo");
    // Cortar la entrada la termina, y no queda nadie.
    drop(host.send);
    let end = Instant::now() + Duration::from_secs(5);
    while !host.job.processes().is_empty() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20))
    }
    assert!(host.job.processes().is_empty());
    clean(&dir)
}
#[test]
#[ignore = "Abre WebView2 fuera de la pantalla"]
fn a_click_opens_nothing() {
    let dir = place("clic");
    let mut host = Host::open(&hostile(&dir, 1), &dir.join("datos"), job::MEMORY);
    host.wait("\"lista\"", 20);
    let click = r#"{"kind":"raton","x":300,"y":200,"gesto":"aprieta"}"#;
    // Hasta que la persona lo elige, no llega.
    host.say(click);
    host.say(r#"{"kind":"interactivo","hasta":"clicks","lejos":false}"#);
    std::thread::sleep(Duration::from_millis(500));
    assert!(host.lines.try_iter().all(|l| !l.contains("prueba")));
    host.say(click);
    let seen = host.wait("prueba fin", 60);
    for line in &seen {
        println!("{line}")
    }
    let entered: Vec<_> = seen.iter().filter(|l| l.contains("ENTR")).collect();
    assert!(entered.is_empty(), "{entered:#?}");
    assert!(seen.iter().filter(|l| l.contains("negado")).count() >= 11);
    drop(host);
    clean(&dir)
}
#[test]
#[ignore = "Abre WebView2 fuera de la pantalla"]
fn a_loop_ends_the_process() {
    let dir = place("bucle");
    let mut host = Host::open(&hostile(&dir, 1), &dir.join("datos"), job::MEMORY);
    host.wait("\"lista\"", 20);
    let start = Instant::now();
    host.attack("bucle");
    let code = host.code(40);
    println!("terminó con {code} en {:?}", start.elapsed());
    assert!(matches!(code, 3 | 4));
    drop(host);
    clean(&dir)
}
#[test]
#[ignore = "Abre WebView2 fuera de la pantalla"]
fn memory_has_a_limit() {
    let dir = place("memoria");
    let mut host = Host::open(&hostile(&dir, 1), &dir.join("datos"), 700 << 20);
    host.wait("\"lista\"", 20);
    let start = Instant::now();
    host.attack("memoria");
    let mut top = 0;
    let code = loop {
        top = top.max(host.job.spent().memory);
        if let Some(s) = host.child.try_wait().unwrap() {
            break s.code().unwrap();
        }
        assert!(
            start.elapsed().as_secs() < 40,
            "sigue abierta con {} MB",
            top >> 20
        );
        std::thread::sleep(Duration::from_millis(30))
    };
    println!(
        "terminó con {code} y {} MB en {:?}",
        top >> 20,
        start.elapsed()
    );
    assert!(matches!(code, 4 | 7) && top < 720 << 20);
    drop(host);
    clean(&dir)
}
