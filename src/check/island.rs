//! La isla de punta a punta, con su ventana de verdad: aparece, avisa, se abre, cambia de solapa y
//! se cierra sin llevarse el teclado, y quieta no gasta nada.
use super::*;
use crate::{
    audio::Sound,
    island::{Do, Face, Hold, Island, Live, News, Tab},
    osd::Show,
    paths,
};
use std::time::{Duration, Instant};

const FAR: (i32, i32) = (300, 700);
thread_local! {
    static WRONG: Cell<u32> = const { Cell::new(0) };
}
/// Anota lo que no da y sigue: una sola vuelta muestra todo lo que falla.
macro_rules! ok {
    ($good:expr) => {
        ok!($good, "")
    };
    ($good:expr, $($why:tt)+) => {
        if !$good {
            WRONG.set(WRONG.get() + 1);
            println!("FALLA {}:{} {} · {}", file!(), line!(), stringify!($good), format!($($why)+))
        }
    };
}
macro_rules! same {
    ($a:expr, $b:expr) => {
        same!($a, $b, "")
    };
    ($a:expr, $b:expr, $($why:tt)+) => {{
        let (a, b) = (&$a, &$b);
        ok!(a == b, "{a:?} ≠ {b:?} · {}", format!($($why)+))
    }};
}
/// Una ventana de la prueba con el teclado: la isla no se lo tiene que sacar.
struct Desk(HWND);
impl Desk {
    fn new() -> Self {
        let hwnd = crate::window("VEIL · Prueba", true, false);
        visible(hwnd, true);
        unsafe {
            SetFocus(hwnd);
        }
        Self(hwnd)
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
fn news(from: &str, title: &str) -> News {
    News {
        from: from.into(),
        glyph: "\u{e715}",
        title: title.into(),
        text: "Texto de prueba".into(),
        ..Default::default()
    }
}
impl Ui {
    fn face(&self) -> Face {
        self.island.view.as_ref().map_or(Face::Gone, |v| v.face)
    }
    fn still(&self) -> bool {
        self.island.view.as_ref().is_none_or(|v| !v.pace.running())
    }
    fn paints(&self) -> usize {
        self.island.view.as_ref().map_or(0, |v| v.times.len())
    }
    /// Espera a que termine de moverse en ese estado.
    fn reach_face(&mut self, face: Face) {
        let start = Instant::now();
        self.turn(Duration::from_secs(6), |ui| ui.face() == face && ui.still());
        same!(self.face(), face, "tras {} ms", start.elapsed().as_millis());
        ok!(self.still(), "{face:?} no se quedó quieta")
    }
    /// El centro del control que hace `what`, en la pantalla.
    fn spot_of(&self, what: &Action) -> (i32, i32) {
        let v = self.island.view.as_ref().unwrap();
        let hits = &v.layer().out.hits;
        let hit = hits.iter().find(|h| h.what == *what);
        let hit = hit.unwrap_or_else(|| {
            let names: Vec<_> = hits.iter().map(|h| &h.name).collect();
            panic!("falta {what:?} en {names:?}")
        });
        middle(v.on_screen(hit.area))
    }
    fn tap_on(&mut self, what: &Action) {
        let (hwnd, at) = (self.island.view.as_ref().unwrap().hwnd, self.spot_of(what));
        self.press(hwnd, at)
    }
    fn away(&mut self) {
        POINTER.set(Some(FAR));
        if let Some(h) = self.island.view.as_ref().map(|v| v.hwnd) {
            self.send(h, 0x02a3, 0);
        }
    }
    pub fn check_isla(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        let start = Instant::now();
        POINTER.set(Some(FAR));
        self.apps.clear();
        self.dock_in.set(true, false);
        self.update_bars(crate::display(self.c.monitor));
        self.layout();
        self.render();
        let desk = Desk::new();
        let focus = || unsafe { GetFocus() };
        same!(focus(), desk.0);
        self.check_piece(desk.0);
        self.check_notice(desk.0);
        self.check_hover(desk.0);
        self.check_tabs(desk.0);
        self.check_keys(desk.0);
        self.check_shelf();
        self.check_hidden();
        self.check_styles();
        self.check_still();
        same!(focus(), desk.0);
        self.speed();
        POINTER.set(None);
        println!("Isla: {} s", start.elapsed().as_secs());
        assert_eq!(WRONG.get(), 0, "hay cosas que no dan")
    }
    fn check_piece(&mut self, desk: HWND) {
        let mut c = self.c.clone();
        c.island.on = false;
        self.save(c.clone());
        ok!(self.island.view.is_none());
        self.topbar();
        c.island.on = true;
        self.save(c);
        self.reach_face(Face::Rest);
        let v = self.island.view.as_ref().unwrap();
        let own = v.hwnd;
        ok!(v.shown() && unsafe { IsWindowVisible(v.hwnd) } != 0);
        let mut r = Default::default();
        unsafe { GetWindowRect(v.hwnd, &mut r) };
        let axis = (self.bounds.left + self.bounds.right) / 2;
        let [x, y, w, h] = v.area();
        same!((x + w / 2, (r.left + r.right) / 2), (axis, axis));
        let mut bar = Default::default();
        unsafe { GetWindowRect(self.top, &mut bar) };
        same!(
            (y, h),
            (
                bar.top,
                crate::bar::Metrics::new(&self.c, self.scale).face()
            ),
            "como la barra"
        );
        println!("En reposo: {w}×{h} en {x},{y}");
        // La barra le deja el lugar.
        self.topbar();
        let left = self.work.left;
        let clear = |b: &crate::bar::Target| left + b.x + b.w <= x || left + b.x >= x + w;
        let hits = &self.targets.list;
        ok!(
            !hits.is_empty() && hits.iter().all(clear),
            "la barra pasa por debajo"
        );
        // Fuera de la silueta el clic sigue de largo.
        let at = |x, y| unsafe { WindowFromPoint(POINT { x, y }) };
        println!(
            "Clic en el centro: {} · al costado: {}",
            at(axis, y + h / 2) == own,
            at(r.left, r.bottom - 1) == own
        );
        ok!(at(r.left, r.bottom - 1) != own, "el clic no sigue de largo");
        same!(unsafe { GetFocus() }, desk)
    }
    fn check_notice(&mut self, desk: HWND) {
        self.news(news("Correo", "Uno"));
        self.reach_face(Face::Toast);
        same!(unsafe { GetFocus() }, desk, "un aviso se llevó el teclado");
        self.news(news("Correo", "Dos"));
        same!(self.island.toast.as_ref().map(|t| t.count), Some(2));
        let from = Instant::now();
        self.reach_face(Face::Toast);
        self.turn(Duration::from_secs(9), |ui| ui.face() == Face::Rest);
        let took = from.elapsed().as_millis();
        println!("Un aviso se guarda solo a los {took} ms");
        ok!((3500..7000).contains(&took));
        same!((self.island.kept.len(), self.island.fresh), (2, 2));
        self.reach_face(Face::Rest);
        // Con el puntero encima se queda.
        self.news(news("Correo", "Tres"));
        self.reach_face(Face::Toast);
        let (hwnd, at) = {
            let v = self.island.view.as_ref().unwrap();
            (v.hwnd, middle(v.area()))
        };
        POINTER.set(Some(at));
        self.send(hwnd, WM_MOUSEMOVE, 0);
        self.turn(Duration::from_millis(5200), |_| false);
        same!(self.face(), Face::Toast, "no esperó con el puntero encima");
        // La rueda lo guarda.
        self.send(hwnd, WM_MOUSEWHEEL, (120u32 as usize) << 16);
        self.away();
        self.reach_face(Face::Rest);
        // Deslizarlo hacia arriba también.
        self.news(news("Calendario", "Cuatro"));
        self.reach_face(Face::Toast);
        POINTER.set(Some(at));
        self.send(hwnd, WM_MOUSEMOVE, 0);
        self.send(hwnd, WM_LBUTTONDOWN, 1);
        POINTER.set(Some((at.0, at.1 - 60)));
        self.send(hwnd, WM_MOUSEMOVE, 1);
        self.send(hwnd, WM_LBUTTONUP, 0);
        self.away();
        self.reach_face(Face::Rest);
        // No molestar: queda en la bandeja y nada más.
        self.island(Do::Silent);
        let paints = self.paints();
        self.news(news("Correo", "Cinco"));
        self.turn(Duration::from_millis(500), |_| false);
        same!((self.face(), self.island.kept.len()), (Face::Rest, 5));
        println!("Con No molestar: {} cuadros", self.paints() - paints);
        self.island(Do::Silent);
        // El volumen sale acá y no en el indicador.
        let sound = Sound {
            value: 40,
            muted: false,
        };
        self.osd(Show::Volume(sound), true);
        self.reach_face(Face::Level);
        same!(unsafe { IsWindowVisible(self.pill.hwnd) }, 0);
        self.reach_face(Face::Rest);
        // Algo en marcha la ensancha sin abrirla.
        let wide = self.island.view.as_ref().unwrap().area()[2];
        let live = Live {
            glyph: "\u{e945}",
            title: "Respaldar".into(),
            detail: "1/3".into(),
            part: Some(0.3),
            ..Default::default()
        };
        self.live("prueba", Some(live));
        self.reach_face(Face::Rest);
        let v = self.island.view.as_ref().unwrap();
        let hits: Vec<_> = v.layer().out.hits.iter().map(|h| &h.name).collect();
        ok!(
            v.area()[2] >= wide && hits.len() == 1,
            "{wide} → {:?} {hits:?}",
            v.area()
        );
        ok!(v.facts.live.iter().any(|l| l.1.title == "Respaldar"));
        self.live("prueba", None);
        self.reach_face(Face::Rest)
    }
    fn check_hover(&mut self, desk: HWND) {
        let v = self.island.view.as_ref().unwrap();
        let (hwnd, at) = (v.hwnd, middle(v.area()));
        POINTER.set(Some(at));
        self.send(hwnd, WM_MOUSEMOVE, 0);
        self.reach_face(Face::Peek);
        self.away();
        self.reach_face(Face::Rest);
        self.press(hwnd, at);
        self.reach_face(Face::Open(Tab::Now));
        same!(
            unsafe { GetFocus() },
            desk,
            "abrirla con un clic se llevó el teclado"
        );
        // A mitad de camino cambia de idea: sigue desde donde está, sin saltos.
        self.away();
        self.island(Do::Close);
        self.turn(Duration::from_millis(90), |_| false);
        let mid = self.island.view.as_ref().unwrap().area();
        self.press(hwnd, at);
        let next = self.island.view.as_ref().unwrap().area();
        println!("Interrumpida: {mid:?} → {next:?}");
        ok!((mid[3] - next[3]).abs() < 60);
        self.reach_face(Face::Open(Tab::Now))
    }
    fn check_tabs(&mut self, desk: HWND) {
        for tab in Tab::ALL.into_iter().rev() {
            self.tap_on(&Action::Island(Do::Show(tab)));
            self.reach_face(Face::Open(tab));
            let v = self.island.view.as_ref().unwrap();
            let hits = &v.layer().out.hits;
            ok!(
                hits.len() >= 6 && hits.iter().all(|h| !h.name.is_empty()),
                "{tab:?}"
            );
            if tab != Tab::Now {
                continue;
            }
            let (hwnd, [x, y, w, _]) = (v.hwnd, v.area());
            // La rueda sobre las solapas pasa a la siguiente.
            POINTER.set(Some((x + w / 2, y + 12)));
            self.turn(Duration::from_millis(300), |_| false);
            self.send(hwnd, WM_MOUSEWHEEL, (-120i32 as u32 as usize) & 0xffff_0000);
            self.send(
                hwnd,
                WM_MOUSEWHEEL,
                ((-120i16 as u16 as u32) << 16) as usize,
            );
            self.reach_face(Face::Open(Tab::Tray));
        }
        same!(self.island.fresh, 0);
        let list = self.island.kept.len();
        let id = self.island.kept[0].id;
        self.island(Do::Drop(id));
        same!(self.island.kept.len(), list - 1);
        self.island(Do::Clear);
        ok!(self.island.kept.is_empty());
        same!(unsafe { GetFocus() }, desk);
        self.island(Do::Close);
        self.away();
        self.reach_face(Face::Rest)
    }
    fn check_keys(&mut self, desk: HWND) {
        let hwnd = self.island.view.as_ref().unwrap().hwnd;
        self.island(Do::Silent);
        self.news(news("Correo", "Llegó la luz"));
        self.news(news("Correo", "Otra cosa"));
        self.island(Do::Silent);
        FRONT.set(Some(desk as isize));
        self.action(Action::Island(Do::Show(Tab::Tray)));
        self.reach_face(Face::Open(Tab::Tray));
        same!(unsafe { GetFocus() }, hwnd, "con el atajo entra el teclado");
        FRONT.set(Some(hwnd as isize));
        self.island(Do::Write);
        for c in "luz".chars() {
            self.send(hwnd, WM_CHAR, c as usize);
        }
        same!(self.island.find.get(), "luz");
        self.send(hwnd, WM_KEYDOWN, usize::from(VK_BACK));
        same!(self.island.find.get(), "lu");
        self.send(hwnd, WM_KEYDOWN, usize::from(VK_ESCAPE));
        same!(self.face(), Face::Open(Tab::Tray));
        // Todo se alcanza con Tab, con nombre para el lector.
        let n = self.island.view.as_ref().unwrap().layer().out.hits.len();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..n + 1 {
            self.send(hwnd, WM_KEYDOWN, usize::from(VK_TAB));
            seen.insert(self.island.view.as_ref().unwrap().focus);
        }
        same!(seen.len(), n);
        self.send(hwnd, WM_KEYDOWN, usize::from(VK_RIGHT));
        self.reach_face(Face::Open(Tab::Agenda));
        self.send(hwnd, WM_KEYDOWN, usize::from(VK_ESCAPE));
        self.reach_face(Face::Rest);
        // Lo devuelve a quien lo tenía, y deja de pedirlo.
        same!(unsafe { GetFocus() }, desk, "el teclado no volvió");
        let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        ok!(style & WS_EX_NOACTIVATE != 0);
        FRONT.set(Some(desk as isize));
        unsafe {
            SetFocus(desk);
        }
    }
    fn check_shelf(&mut self) {
        let file = paths::root().join("para el estante.txt");
        std::fs::write(&file, "hola").unwrap();
        let path = file.to_string_lossy().into_owned();
        let hwnd = {
            let v = self.island.view.as_ref().unwrap();
            let mut b = v.inbox.borrow_mut();
            b.files = vec![path.clone()];
            v.hwnd
        };
        self.island_dropped();
        ok!(self.island.shelf.files().iter().any(|f| f.0 == path && f.1));
        self.island(Do::Show(Tab::Shelf));
        // Pedida con el teclado, Windows la pone adelante.
        let front = FRONT.replace(Some(hwnd as isize));
        self.reach_face(Face::Open(Tab::Shelf));
        self.tap_on(&Action::Island(Do::Hold(Hold::Drop(0))));
        ok!(
            self.island.shelf.files().is_empty() && file.exists(),
            "el archivo no se toca"
        );
        self.send(hwnd, WM_KEYDOWN, usize::from(VK_ESCAPE));
        FRONT.set(front);
        self.away();
        self.reach_face(Face::Rest)
    }
    fn check_hidden(&mut self) {
        // Con algo a pantalla completa no está, y vuelve sola.
        self.full = true;
        self.island_changed();
        ok!(!self.island.view.as_ref().unwrap().shown());
        self.news(news("Correo", "Durante"));
        same!(self.face(), Face::Gone);
        self.full = false;
        self.island_changed();
        self.reach_face(Face::Rest);
        // Escondida en reposo: vuelve al llegar al borde.
        let mut c = self.c.clone();
        c.island.hide = true;
        self.save(c.clone());
        self.reach_face(Face::Gone);
        let v = self.island.view.as_ref().unwrap();
        ok!(!v.shown());
        POINTER.set(Some((v.spot.axis, v.spot.top + 1)));
        self.turn(Duration::from_secs(2), |ui| ui.face() != Face::Gone);
        ok!(self.face() != Face::Gone, "no volvió desde el borde");
        POINTER.set(Some(FAR));
        self.reach_face(Face::Gone);
        c.island.hide = false;
        self.save(c);
        self.reach_face(Face::Rest)
    }
    fn check_styles(&mut self) {
        let before = self.c.clone();
        for (style, color, tint) in [
            ("pill", "black", 1.),
            ("pill", "bar", 1.),
            ("notch", "bar", 1.),
            ("notch", "glass", 0.6),
            ("notch", "black", 0.6),
            ("notch", "black", 1.),
        ] {
            let mut c = before.clone();
            c.island = Island {
                style: style.into(),
                color: color.into(),
                tint,
                ..c.island
            };
            self.save(c);
            self.reach_face(Face::Rest);
            let top = self.island.view.as_ref().unwrap().spot.top;
            let floats = top > self.free(&crate::display(self.c.monitor)).top;
            same!(floats, style != "notch", "{style}");
            // Lo pintado y lo que lleva debajo dicen lo mismo: o se ve a través, o no.
            let clear = crate::glass::active() && (color != "black" || tint < 1.);
            let v = self.island.view.as_ref().unwrap();
            same!(v.solid(), !clear, "{style} {color} {tint}");
            same!(crate::glass::under(v.hwnd), clear, "{style} {color} {tint}");
            self.island_open(None, false);
            self.reach_face(Face::Open(Tab::Shelf));
            let [x, _, w, h] = self.island.view.as_ref().unwrap().area();
            println!("{style} {color}: {w}×{h} en {x},{top}");
            self.island_close();
            self.reach_face(Face::Rest)
        }
        // Sin animaciones cambia de una vez.
        let mut c = before.clone();
        c.motion = false;
        self.save(c);
        let paints = self.paints();
        self.island_open(Some(Tab::Now), false);
        ok!(self.still() && self.face() == Face::Open(Tab::Now));
        ok!(self.paints() - paints <= 2);
        self.island_close();
        ok!(self.still() && self.face() == Face::Rest);
        self.save(before);
        self.reach_face(Face::Rest)
    }
    /// En reposo, sin nada que contar: ni un cuadro ni un reloj propio.
    fn check_still(&mut self) {
        self.turn(Duration::from_millis(600), |_| false);
        let paints = self.paints();
        let mut own = 0;
        let from = Instant::now();
        while from.elapsed() < Duration::from_secs(4) {
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    let mine = msg.message == WM_TIMER && (60..=65).contains(&msg.wParam);
                    own += usize::from(mine || msg.message == crate::island::FRAME);
                    if !self.handle(&msg) {
                        DispatchMessageW(&msg);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5))
        }
        println!(
            "Quieta 4 s: {} cuadros y {own} avisos",
            self.paints() - paints
        );
        same!((self.paints() - paints, own), (0, 0))
    }
    /// Lo que cuesta cada cuadro.
    fn speed(&mut self) {
        let v = self.island.view.as_mut().unwrap();
        let all = std::mem::take(&mut v.times);
        let show = |name: &str, part: &dyn Fn(&[f64; 3]) -> f64| {
            let mut all: Vec<_> = all.iter().map(part).collect();
            all.sort_by(f64::total_cmp);
            let at = |p: f64| all[((all.len() - 1) as f64 * p) as usize];
            println!(
                "{name}: 10 % {:.2} · mitad {:.2} · 90 % {:.2} ms",
                at(0.1),
                at(0.5),
                at(0.9)
            )
        };
        println!("Cuadros: {}", all.len());
        show("Entero", &|t| t.iter().sum());
        show("Armar", &|t| t[0]);
        show("Sombra", &|t| t[1]);
        show("Mostrar", &|t| t[2])
    }
}
