//! Aguante: miles de aperturas, cambios, suspensiones y pantallas nuevas en un minuto. Si algo no se
//! devuelve, acá se nota antes que en ocho horas de uso.
use super::*;
use crate::{events, paths};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*};

/// Vueltas hasta que se repiten todas las secciones, temas, formas y bordes.
const CYCLE: usize = 16;
/// Lo que el proceso tiene pedido a Windows.
#[derive(Clone, Copy, Debug)]
struct Held {
    memory: usize,
    gdi: usize,
    user: usize,
    handles: usize,
    threads: usize,
    windows: usize,
}
const NAMES: [&str; 6] = [
    "memoria privada",
    "GDI",
    "USER",
    "handles",
    "hilos",
    "ventanas",
];
fn title(h: isize) -> String {
    let mut text = [0u16; 96];
    let n = unsafe { GetWindowTextW(h as HWND, text.as_mut_ptr(), 96) };
    String::from_utf16_lossy(&text[..n as usize])
}
impl Held {
    fn now() -> Self {
        unsafe extern "system" fn count(h: HWND, total: isize) -> i32 {
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == GetCurrentProcessId() {
                *(total as *mut usize) += 1
            }
            1
        }
        unsafe {
            let me = GetCurrentProcess();
            let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
            let size = std::mem::size_of_val(&m) as u32;
            GetProcessMemoryInfo(me, (&raw mut m).cast(), size);
            let mut handles = 0;
            GetProcessHandleCount(me, &mut handles);
            let mut windows = 0usize;
            EnumWindows(Some(count), &raw mut windows as isize);
            let all = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            let mut t = THREADENTRY32 {
                dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
                ..Default::default()
            };
            let (mut threads, mut more) = (0, Thread32First(all, &mut t) != 0);
            while more {
                threads += (t.th32OwnerProcessID == GetCurrentProcessId()) as usize;
                more = Thread32Next(all, &mut t) != 0
            }
            windows_sys::Win32::Foundation::CloseHandle(all);
            Self {
                memory: m.PrivateUsage,
                gdi: GetGuiResources(me, GR_GDIOBJECTS) as usize,
                user: GetGuiResources(me, GR_USEROBJECTS) as usize,
                handles: handles as usize,
                threads,
                windows,
            }
        }
    }
    fn list(self) -> [usize; 6] {
        [
            self.memory,
            self.gdi,
            self.user,
            self.handles,
            self.threads,
            self.windows,
        ]
    }
}
impl std::fmt::Display for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{:.1} MB, GDI {}, USER {}, handles {}, hilos {}, ventanas {}",
            self.memory as f32 / 1048576.,
            self.gdi,
            self.user,
            self.handles,
            self.threads,
            self.windows
        )
    }
}
impl Ui {
    fn system(&mut self, message: u32, flag: usize, on: bool) {
        self.handle(&MSG {
            hwnd: self.dock,
            message,
            wParam: flag,
            lParam: on as isize,
            ..Default::default()
        });
    }
    pub(super) fn breathe(&mut self, ms: u64) {
        self.turn(Duration::from_millis(ms), |_| false);
    }
    /// En reposo y con lo de siempre abierto, para comparar igual con igual.
    fn settle_down(&mut self) -> Held {
        self.dismiss(false);
        self.breathe(1500);
        Held::now()
    }
    pub fn check_long(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        let args: Vec<_> = std::env::args().collect();
        let rounds = args.iter().position(|a| a == "--vueltas");
        let rounds = rounds.and_then(|i| args.get(i + 1)?.parse().ok());
        let rounds: usize = rounds.unwrap_or(2 * CYCLE);
        assert!(rounds >= 2 * CYCLE, "pocas vueltas para comparar");
        let factory = self.c.clone();
        POINTER.set(Some((900, 500)));
        self.start_sources();
        self.sampler = Some(crate::monitor::Sampler::new(self.dock as isize));
        self.sync_player();
        self.start_control();
        self.dock_in.set(true, false);
        self.layout();
        self.render();
        self.topbar();
        visible(self.dock, true);
        // El indicador crea su cristal la primera vez que aparece: acá, para no contarlo después.
        self.tell("\u{e7ba}", "prueba", None);
        visible(self.top, true);
        self.put_desk(&["clock", "calendar", "system", "music", "tasks"]);

        // El primer ciclo llena las memorias de iconos, miniaturas y medidas.
        let start = Instant::now();
        let mut opened = 0;
        let mut first = Held::now();
        for i in 0..rounds {
            if i == CYCLE {
                first = self.settle_down();
                println!("Tras {CYCLE} vueltas: {first}")
            }
            opened += self.long_round(i)
        }
        let last = self.settle_down();
        println!("Tras {rounds} vueltas: {last}");
        println!(
            "{opened} superficies abiertas y cerradas en {:?}",
            start.elapsed()
        );

        let (names, count) = (self.app_names(), Held::now().windows);
        let dressed = crate::glass::dressed();
        for i in 0..50 {
            // Bloqueo, suspensión, pantalla apagada; a veces varias y en otro orden.
            let flags: &[usize] = [&[2][..], &[1, 2], &[4, 2, 1]][i % 3];
            flags
                .iter()
                .for_each(|f| self.system(events::SYSTEM, *f, true));
            assert!(
                self.sampler.is_none() && self.player.is_none(),
                "sigue leyendo dormido"
            );
            self.breathe(4);
            flags
                .iter()
                .for_each(|f| self.system(events::SYSTEM, *f, false));
            assert!(
                self.sampler.is_some() && self.player.is_some(),
                "no despertó"
            );
            self.breathe(10)
        }
        let slept = self.settle_down();
        println!("Tras 50 suspensiones: {slept}");
        assert_eq!(self.app_names(), names, "faltan o se repiten aplicaciones");
        assert_eq!(slept.windows, count, "ventanas de más o de menos");

        // El primer aviso carga una vez las piezas de accesibilidad de Windows, que después quedan.
        self.shell_again(5);
        let calm = self.settle_down();
        self.shell_again(20);
        let shell = self.settle_down();
        println!("Tras 20 avisos de Explorer y de pantallas: {shell}");
        assert_eq!(self.app_names(), names);
        let more = crate::glass::dressed();
        let more: Vec<_> = more
            .iter()
            .filter(|h| !dressed.contains(h))
            .map(|h| title(*h))
            .collect();
        assert_eq!(shell.windows, count, "con cristal nuevo: {more:?}");

        let mut bad = vec![];
        for (what, from, end) in [
            ("uso", first, last),
            ("suspensiones", first, slept),
            ("Explorer", calm, shell),
        ] {
            for (i, (a, b)) in from.list().into_iter().zip(end.list()).enumerate() {
                // De a pocos, un cinco por ciento es menos que uno.
                let room = if i == 0 { a / 20 } else { (a / 20).max(4) };
                if b > a + room {
                    bad.push(format!("{what}: {} pasó de {a} a {b}", NAMES[i]))
                }
            }
        }
        self.save(factory);
        self.stop_control();
        (self.sampler, self.player) = (None, None);
        POINTER.set(None);
        assert!(bad.is_empty(), "{bad:#?}");
        println!("Sin crecer")
    }
    /// Explorer que vuelve a empezar y pantallas que cambian.
    fn shell_again(&mut self, times: usize) {
        for _ in 0..times {
            self.system(events::SHELL, 0, false);
            unsafe {
                PostMessageW(self.dock, WM_DISPLAYCHANGE, 32, 0);
            }
            self.breathe(60)
        }
    }
    fn app_names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.apps.iter().map(|a| a.key.clone()).collect();
        names.sort();
        names
    }
    /// Un rato de uso. Devuelve cuántas cosas abrió.
    fn long_round(&mut self, i: usize) -> usize {
        let mut n = 0;
        for page in [
            Page::Controls,
            Page::Mixer,
            Page::Sidebar,
            Page::System,
            Page::Calendar,
            Page::Media,
            Page::Timer,
            Page::Spaces,
            Page::Note,
        ] {
            self.open(page);
            self.breathe(3);
            self.dismiss(false);
            n += 1
        }
        self.panel.section = i % section::NAMES.len();
        self.open(Page::Settings);
        self.panel.scroll_by(400);
        self.panel();
        self.breathe(5);
        self.dismiss(false);
        for page in [Page::Launcher, Page::Overview] {
            self.open(page);
            for text in ["c", "co", "con", ""] {
                self.view.search.query = text.into();
                self.view.fill(&self.c, &self.apps, true);
                self.draw_view()
            }
            self.breathe(3);
            // Un clic donde no hay nada.
            for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
                self.handle(&MSG {
                    hwnd: self.view.hwnd,
                    message,
                    lParam: (4 << 16) | 4,
                    ..Default::default()
                });
            }
            self.dismiss(false);
            n += 1
        }
        for hit in [Hit::Logo, Hit::App(i % self.l.count.max(1)), Hit::Clock] {
            let o = self.dock_origin;
            if let Some([x, y, w, h]) = self.l.slot(&self.m, hit) {
                self.right(self.dock, middle([o.x + x, o.y + y, w, h]));
                self.breathe(2);
                let menu = self.menu.hwnd;
                self.send(menu, WM_KEYDOWN, VK_ESCAPE as usize);
                n += 1
            }
        }
        // El puntero cruza el dock, con ampliación y nombres.
        let rest = self.dock_rest();
        for step in 0..12 {
            let x = rest.left + (rest.right - rest.left) * step / 11;
            POINTER.set(Some((x, (rest.top + rest.bottom) / 2)));
            self.send(self.dock, WM_MOUSEMOVE, 0);
            self.breathe(2)
        }
        POINTER.set(Some((900, 500)));
        let before = self.c.clone();
        let mut c = before.clone();
        match i % 4 {
            0 => c.theme = ["", "oceano", "papel", "neon"][i / 4 % 4].into(),
            1 => Knob::Size.place(&mut c, 40. + (i % 3) as f32 * 8.),
            2 => c.bar_shape = ["float", "flat", "curve"][i / 4 % 3].into(),
            _ => c.dock_edge = ["left", "top", "right"][i / 4 % 3].into(),
        }
        self.save(c);
        self.breathe(5);
        self.save(before);
        self.desk_repaint();
        self.refresh();
        self.topbar();
        n
    }
}
