//! Versión final: VEIL leído y manejado por un cliente de UI Automation como el del Narrador, la
//! entrada con teclado, y lo que pasa cuando Windows cambió por dentro. Nada toca el escritorio.
use super::*;
use crate::{
    compat::{self, Part},
    panel::Paper,
    paths,
    privacy::Do,
};
use std::{
    collections::HashSet,
    sync::mpsc::{channel, Receiver, Sender},
    time::Duration,
};
use windows::{
    core::{implement, Interface, Ref, BSTR},
    Win32::{System::Com::*, UI::Accessibility::*},
};

/// Un control como lo ve el lector.
#[derive(Clone, Debug)]
struct Seen {
    name: String,
    kind: UIA_CONTROLTYPE_ID,
    area: [i32; 4],
    away: bool,
    stop: bool,
    /// Tiene alguno de los patrones que le corresponden a su tipo.
    works: bool,
    id: Vec<i32>,
}
#[implement(
    IUIAutomationFocusChangedEventHandler,
    IUIAutomationNotificationEventHandler
)]
struct Ear(Sender<String>);
#[allow(non_snake_case)]
impl IUIAutomationFocusChangedEventHandler_Impl for Ear_Impl {
    fn HandleFocusChangedEvent(&self, e: Ref<IUIAutomationElement>) -> windows::core::Result<()> {
        if let Some(e) = e.as_ref() {
            let own = unsafe { e.CurrentProcessId()? } == std::process::id() as i32;
            if own {
                let _ = self.0.send(format!("foco {}", unsafe { e.CurrentName()? }));
            }
        }
        Ok(())
    }
}
#[allow(non_snake_case)]
impl IUIAutomationNotificationEventHandler_Impl for Ear_Impl {
    fn HandleNotificationEvent(
        &self,
        _: Ref<IUIAutomationElement>,
        _: NotificationKind,
        _: NotificationProcessing,
        text: &BSTR,
        _: &BSTR,
    ) -> windows::core::Result<()> {
        let _ = self.0.send(format!("dice {text}"));
        Ok(())
    }
}
fn client() -> IUIAutomation {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let a: IUIAutomation2 =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        // De fábrica espera dos segundos: con el equipo cargado no alcanza, y no es lo que se mide.
        a.SetConnectionTimeout(15_000).unwrap();
        a.SetTransactionTimeout(15_000).unwrap();
        a.cast().unwrap()
    }
}
fn root(a: &IUIAutomation, h: isize) -> IUIAutomationElement {
    unsafe { a.ElementFromHandle(windows::Win32::Foundation::HWND(h as _)) }.unwrap()
}
fn children(a: &IUIAutomation, h: isize) -> Vec<IUIAutomationElement> {
    unsafe {
        let all = root(a, h)
            .FindAll(TreeScope_Children, &a.CreateTrueCondition().unwrap())
            .unwrap();
        let n = all.Length().unwrap();
        let all = (0..n).map(|i| all.GetElement(i).unwrap());
        // El título que Windows le agrega por su cuenta a una ventana con borde.
        let bar = |e: &IUIAutomationElement| {
            e.CurrentControlType().unwrap_or_default() == UIA_TitleBarControlTypeId
        };
        all.filter(|e| !bar(e)).collect()
    }
}
fn has(e: &IUIAutomationElement, id: UIA_PATTERN_ID) -> bool {
    unsafe { e.GetCurrentPattern(id) }.is_ok()
}
#[allow(non_upper_case_globals)]
fn look(a: &IUIAutomation, e: &IUIAutomationElement) -> windows::core::Result<Seen> {
    unsafe {
        let r = e.CurrentBoundingRectangle()?;
        let kind = e.CurrentControlType()?;
        let fit: &[UIA_PATTERN_ID] = match kind {
            UIA_CheckBoxControlTypeId => &[UIA_TogglePatternId],
            UIA_SliderControlTypeId => &[UIA_RangeValuePatternId],
            UIA_EditControlTypeId => &[UIA_ValuePatternId],
            UIA_TabItemControlTypeId | UIA_RadioButtonControlTypeId | UIA_ListItemControlTypeId => {
                &[UIA_SelectionItemPatternId, UIA_InvokePatternId]
            }
            _ => &[
                UIA_InvokePatternId,
                UIA_TogglePatternId,
                UIA_ExpandCollapsePatternId,
            ],
        };
        let mut id = vec![];
        let list = e.GetRuntimeId()?;
        let mut data = std::ptr::null_mut();
        let n = a.IntSafeArrayToNativeArray(list, &mut data)?;
        id.extend_from_slice(std::slice::from_raw_parts(data, n as usize));
        Ok(Seen {
            name: e.CurrentName()?.to_string(),
            area: [r.left, r.top, r.right, r.bottom],
            away: e.CurrentIsOffscreen()?.as_bool(),
            stop: e.CurrentIsKeyboardFocusable()?.as_bool(),
            works: kind == UIA_TextControlTypeId || fit.iter().any(|p| has(e, *p)),
            kind,
            id,
        })
    }
}
fn named(a: &IUIAutomation, h: isize, name: &str) -> IUIAutomationElement {
    for _ in 0..10 {
        let found = children(a, h).into_iter().find(|e| {
            // Uno que acaba de desaparecer no es el que se busca.
            let own = unsafe { e.CurrentName() }.unwrap_or_default().to_string();
            let kind = unsafe { e.CurrentControlType() }.unwrap_or_default();
            own == name && kind != UIA_TextControlTypeId
        });
        match found {
            Some(e) => return e,
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    panic!("no está «{name}»")
}
/// Lo mismo que revisa Accessibility Insights en cada elemento.
fn audit(what: &str, title: &str, bounds: [i32; 4], all: &[Seen]) {
    assert!(!title.is_empty(), "{what} no tiene nombre");
    assert!(!all.is_empty(), "{what} está vacía");
    let (mut ids, mut names) = (HashSet::new(), HashSet::new());
    for s in all {
        assert!(!s.name.trim().is_empty(), "{what}: {s:?}");
        assert!(s.works, "{what}: sin patrón {s:?}");
        assert!(ids.insert(s.id.clone()), "{what}: repetido {s:?}");
        if s.stop {
            assert!(
                names.insert((s.name.clone(), s.kind.0)),
                "{what}: igual {s:?}"
            );
        }
        if !s.away {
            let ([l, t, r, b], [x, y, w, h]) = (s.area, bounds);
            assert!(r > l && b > t, "{what}: sin lugar {s:?}");
            let text = s.kind == UIA_TextControlTypeId;
            let inside = l >= x - 2 && t >= y - 2 && (text || r <= w + 2 && b <= h + 2);
            assert!(inside, "{what}: afuera {s:?} de {bounds:?}");
        }
    }
    let stops = all.iter().filter(|s| s.stop).count();
    println!(
        "{what} · «{title}»: {} controles y {} textos",
        stops,
        all.len() - stops
    )
}
impl Ui {
    /// Corre algo como lector, en su hilo, mientras VEIL sigue atendiendo su ventana.
    fn read<T: Send + 'static>(
        &mut self,
        f: impl FnOnce(&IUIAutomation) -> T + Send + 'static,
    ) -> T {
        let (tx, rx) = channel();
        let job = std::thread::spawn(move || {
            let _ = tx.send(f(&client()));
        });
        let mut out = None;
        self.turn(Duration::from_secs(20), |_| {
            out = rx.try_recv().ok();
            out.is_some() || job.is_finished()
        });
        let out = out.or_else(|| rx.try_recv().ok());
        out.expect("el lector no terminó")
    }
    fn audit(&mut self, what: &str, h: HWND) -> Vec<Seen> {
        let h = h as isize;
        self.turn(Duration::from_millis(60), |_| false);
        // Una página que todavía lee puede cambiar en mitad del recorrido: se empieza otra vez.
        let once = move |a: &IUIAutomation| unsafe {
            let e = root(a, h);
            let r = e.CurrentBoundingRectangle()?;
            let all: Result<Vec<_>, _> = children(a, h).iter().map(|e| look(a, e)).collect();
            let title = e.CurrentName()?.to_string();
            if e.CurrentBoundingRectangle()? != r {
                return Err(windows::core::Error::empty());
            }
            Ok::<_, windows::core::Error>((title, [r.left, r.top, r.right, r.bottom], all?))
        };
        let read = (0..6).find_map(|_| {
            let out = self.read(once).ok();
            if out.is_none() {
                self.turn(Duration::from_millis(400), |_| false);
            }
            out
        });
        let (title, bounds, all) = read.expect("la página no se queda quieta");
        audit(what, &title, bounds, &all);
        all
    }
    fn key(&mut self, h: HWND, key: u16) {
        let msg = MSG {
            hwnd: h,
            message: WM_KEYDOWN,
            wParam: key.into(),
            ..Default::default()
        };
        assert!(self.handle(&msg), "tecla {key} sin uso");
        self.turn(Duration::from_millis(50), |_| false);
    }
    /// Espera un aviso que empiece así.
    fn hear(&mut self, ear: &Receiver<String>, what: &str) {
        let mut all = vec![];
        self.turn(Duration::from_secs(4), |_| {
            all.extend(ear.try_iter());
            all.iter().any(|t: &String| t.starts_with(what))
        });
        let heard = all.iter().find(|t| t.starts_with(what));
        println!(
            "Se oyó: {}",
            heard.unwrap_or_else(|| panic!("nadie dijo «{what}»: {all:?}"))
        );
    }
    pub fn check_final(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        let factory = self.c.clone();
        POINTER.set(Some((900, 500)));
        self.dock_in.set(true, false);
        self.layout();
        self.render();
        self.topbar();
        visible(self.dock, true);
        visible(self.top, true);
        self.check_changed_windows();
        let (tx, ear) = channel();
        // El que escucha queda anotado hasta el final de la prueba.
        self.read(move |a| unsafe {
            let e = Ear(tx);
            let focus: IUIAutomationFocusChangedEventHandler = e.into();
            a.AddFocusChangedEventHandler(None, &focus).unwrap();
            let words: IUIAutomationNotificationEventHandler = focus.cast().unwrap();
            let a5: IUIAutomation5 = a.cast().unwrap();
            let desk = a.GetRootElement().unwrap();
            a5.AddNotificationEventHandler(&desk, TreeScope_Subtree, None, &words)
                .unwrap();
            // Soltarlo acá sacaría al que escucha.
            std::mem::forget((a.clone(), a5));
        });
        self.check_panel(&ear);
        self.check_view(&ear);
        self.check_read_menus(&ear);
        self.check_reach(&ear);
        self.check_bar_editor(&ear);
        self.check_read_desk();
        self.check_privacy();
        self.save(factory.clone());
        POINTER.set(None);
        FRONT.set(None);
        assert!(self.c == factory);
        println!("Todo leído")
    }
    /// Cada función sin contrato, rota: VEIL sigue, la barra de Windows queda a la vista y se explica.
    fn check_changed_windows(&mut self) {
        use compat::State::*;
        let bar = crate::taskbar::look();
        for states in [
            [Some(Missing), Some(Works), Some(Works), Some(Works)],
            [Some(Works), Some(Missing), Some(Works), Some(Works)],
            [Some(Works), Some(Works), Some(Changed), Some(Works)],
            [Some(Works), Some(Works), Some(Works), Some(Missing)],
            [Some(Changed), Some(Changed), Some(Changed), Some(Changed)],
        ] {
            self.compat = Default::default();
            self.compat_found(states, "0.0");
            self.render();
            self.topbar();
            self.turn(Duration::from_millis(30), |_| false);
            assert!(self.guard.is_none(), "{states:?}: tomó la barra");
            assert!(unsafe { IsWindowVisible(self.dock) } != 0);
            assert!(self.compat.marked(), "{states:?}: no avisó");
            for (part, state) in Part::ALL.into_iter().zip(states).skip(1) {
                assert_eq!(self.compat.good(part), state == Some(Works), "{part:?}")
            }
        }
        assert_eq!(crate::taskbar::look(), bar, "se tocó la barra de Windows");
        // La bandeja no se lee y ofrece otra cosa.
        self.open(Page::Tray);
        assert!(self.tray.is_none());
        self.shut();
        self.click(Hit::Logo, false);
        assert!(self.on_page(Page::Settings) && self.panel.section == section::ADVANCED);
        assert!(!self.compat.marked());
        self.shut();
        self.compat = Default::default();
        self.compat_view();
        println!("Windows cambiado: 5 casos con reserva y aviso")
    }
    fn check_panel(&mut self, ear: &Receiver<String>) {
        let h = self.window as isize;
        FRONT.set(Some(h));
        for i in 0..section::NAMES.len() {
            self.panel.section = i;
            self.open(Page::Settings);
            self.audit(section::NAMES[i].0, self.popup);
        }
        // Con la ventana al frente, un panel se cerraría.
        FRONT.set(Some(self.float as isize));
        for page in [
            Page::Controls,
            Page::Mixer,
            Page::Notices,
            Page::Spaces,
            Page::Timer,
            Page::Note,
            Page::Calendar,
            Page::Media,
            Page::Backgrounds,
            Page::System,
            Page::Sidebar,
            Page::Tray,
        ] {
            self.open(page);
            self.audit(&format!("{page:?}"), self.popup);
        }
        FRONT.set(Some(h));
        self.panel.section = section::LOOK;
        for (i, name) in crate::panel::tab::NAMES.into_iter().enumerate() {
            self.panel.tab = i;
            self.open(Page::Settings);
            self.audit(name, self.popup);
        }
        self.panel.tab = crate::panel::tab::GLASS;
        self.open(Page::Settings);
        // Interruptor, con el patrón y con lo que se lee después.
        let name = crate::catalog::Toggle::Motion.label();
        let before = self.c.motion;
        let flip = move |a: &IUIAutomation| unsafe {
            let e = named(a, h, name);
            let p: IUIAutomationTogglePattern = e.GetCurrentPatternAs(UIA_TogglePatternId).unwrap();
            let now = p.CurrentToggleState().unwrap() == ToggleState_On;
            p.Toggle().unwrap();
            now
        };
        assert_eq!(self.read(flip), before);
        self.wait("Interruptor cambiado por el lector", 3, |ui| {
            ui.c.motion != before
        });
        self.turn(Duration::from_millis(80), |_| false);
        assert_eq!(self.read(flip), !before);
        self.wait("Y devuelto", 3, |ui| ui.c.motion == before);
        // Deslizador.
        let k = Knob::PanelRadius;
        let old = k.get(&self.c);
        let set = move |a: &IUIAutomation, v: f64| unsafe {
            let e = named(a, h, k.label());
            let p: IUIAutomationRangeValuePattern =
                e.GetCurrentPatternAs(UIA_RangeValuePatternId).unwrap();
            assert!(p.SetValue(9999.).is_err(), "aceptó un valor fuera de rango");
            let now = p.CurrentValue().unwrap();
            p.SetValue(v).unwrap();
            now
        };
        assert_eq!(self.read(move |a| set(a, 9.)), f64::from(old));
        self.wait("Deslizador cambiado por el lector", 3, |ui| {
            k.get(&ui.c) == 9. && ui.sliding.is_none()
        });
        self.read(move |a| set(a, f64::from(old)));
        self.wait("Y devuelto", 3, |ui| k.get(&ui.c) == old);
        // Foco con el teclado.
        let hwnd = self.popup;
        self.key(hwnd, VK_TAB);
        self.hear(ear, "foco ");
        self.read(move |a| unsafe { named(a, h, k.label()).SetFocus() }.ok());
        // Buscar un ajuste.
        self.panel.keyboard = None;
        self.read(move |a| unsafe {
            let e = named(a, h, "Buscar un ajuste");
            let p: IUIAutomationValuePattern = e.GetCurrentPatternAs(UIA_ValuePatternId).unwrap();
            p.SetValue(&BSTR::from("sombra")).unwrap()
        });
        self.hear(ear, "dice ");
        assert_eq!(self.panel.find, "sombra");
        self.audit("Ajustes encontrados", self.popup);
        self.shut();
        FRONT.set(None)
    }
    fn check_view(&mut self, ear: &Receiver<String>) {
        let h = self.view.hwnd as isize;
        FRONT.set(Some(h));
        for page in [Page::Overview, Page::Apps, Page::Launcher, Page::Clips] {
            self.open(page);
            self.audit(&format!("{page:?}"), self.view.hwnd);
        }
        self.open(Page::Launcher);
        for ch in "ajust".chars() {
            let msg = MSG {
                hwnd: self.view.hwnd,
                message: WM_CHAR,
                wParam: ch as usize,
                ..Default::default()
            };
            self.handle(&msg);
        }
        self.hear(ear, "dice ");
        let hwnd = self.view.hwnd;
        self.key(hwnd, VK_DOWN);
        self.hear(ear, "foco ");
        self.audit("Resultados", self.view.hwnd);
        // Elegir y abrir un resultado de VEIL.
        let title = "Ajustes de VEIL";
        let i = self.view.search.rows.iter().position(|r| r.title == title);
        let row = &self.view.search.rows[i.expect("falta «Ajustes de VEIL»")];
        let name = format!("{}, {}", row.title, row.detail);
        self.read(move |a| unsafe {
            let e = named(a, h, &name);
            let p: IUIAutomationSelectionItemPattern =
                e.GetCurrentPatternAs(UIA_SelectionItemPatternId).unwrap();
            p.Select().unwrap()
        });
        self.wait("Resultado abierto por el lector", 3, |ui| {
            ui.on_page(Page::Settings)
        });
        self.shut();
        FRONT.set(None)
    }
    fn check_read_menus(&mut self, ear: &Receiver<String>) {
        self.click(Hit::Logo, true);
        assert!(self.menu.opened());
        let hwnd = self.menu.hwnd;
        FRONT.set(Some(hwnd as isize));
        let all = self.audit("Menú del logo", hwnd);
        assert!(all.iter().all(|s| s.kind != UIA_ButtonControlTypeId));
        self.key(hwnd, VK_DOWN);
        self.hear(ear, "foco ");
        let h = hwnd as isize;
        self.read(move |a| unsafe {
            let all = children(a, h);
            let e = all
                .iter()
                .find(|e| has(e, UIA_ExpandCollapsePatternId))
                .expect("ningún submenú");
            let p: IUIAutomationExpandCollapsePattern =
                e.GetCurrentPatternAs(UIA_ExpandCollapsePatternId).unwrap();
            p.Expand().unwrap()
        });
        let sub = self.menu.sub;
        self.wait("Submenú abierto por el lector", 3, |_| {
            (unsafe { IsWindowVisible(sub) }) != 0
        });
        self.audit("Submenú", sub);
        self.menu.hide(false);
        FRONT.set(None)
    }
    /// La barra y el dock con el teclado.
    fn check_reach(&mut self, ear: &Receiver<String>) {
        self.audit("Barra", self.top);
        self.audit("Dock", self.dock);
        let (top, dock) = (self.top, self.dock);
        FRONT.set(Some(top as isize));
        self.reach_enter();
        assert_eq!(self.reach, Some((top as isize, 0)));
        self.hear(ear, "foco ");
        let n = self.targets.list.len();
        self.key(top, VK_LEFT);
        assert_eq!(self.reach.unwrap().1, n - 1, "da la vuelta");
        self.key(top, VK_HOME);
        for i in 1..n {
            self.key(top, VK_RIGHT);
            assert_eq!(self.reach.unwrap().1, i)
        }
        FRONT.set(Some(dock as isize));
        self.key(top, VK_TAB);
        assert_eq!(self.reach, Some((dock as isize, 0)));
        self.key(dock, VK_RIGHT);
        assert_eq!(self.reach.unwrap().1, 1);
        // El menú sale del control y al cerrarlo se sigue ahí.
        FRONT.set(Some(self.menu.hwnd as isize));
        self.key(dock, VK_APPS);
        assert!(self.menu.opened());
        self.menu.hide(false);
        FRONT.set(Some(dock as isize));
        self.turn(Duration::from_millis(300), |_| false);
        assert_eq!(self.reach, Some((dock as isize, 1)));
        self.key(dock, VK_ESCAPE);
        assert!(self.reach.is_none());
        // Enter en el reloj de la barra abre el calendario colgado de él.
        let clock = self.targets.list.iter();
        let i = clock
            .clone()
            .position(|t| t.module == modules::Module::Clock);
        let i = i.unwrap();
        let t = self.targets.list[i].clone();
        FRONT.set(Some(top as isize));
        self.reach_at(top, i);
        FRONT.set(Some(self.popup as isize));
        self.key(top, VK_RETURN);
        assert!(self.on_page(Page::Calendar) && self.reach.is_none());
        let middle = self.work.left + t.x + t.w / 2;
        assert_eq!(self.panel_anchor, middle);
        self.shut();
        FRONT.set(None);
        println!("Teclado: {n} controles en la barra, dock, menú y vuelta")
    }
    /// Con todo apagado no se lee nada, y borrar deja solo lo que armó la persona.
    fn check_privacy(&mut self) {
        let before = self.c.clone();
        self.sampler = Some(crate::monitor::Sampler::new(self.dock as isize));
        self.sync_player();
        assert!(self.player.is_some());
        self.panel.section = section::PRIVACY;
        self.open(Page::Settings);
        self.action(Action::Privacy(Do::Nothing));
        assert!(!crate::shell::seen() && self.player.is_none());
        assert!(crate::shell::running(&[], true).is_empty());
        for _ in 0..3 {
            self.refresh();
            self.turn(Duration::from_millis(200), |_| false);
        }
        assert!(
            self.apps.iter().all(|a| a.windows.is_empty()),
            "vio ventanas"
        );
        assert!(self.media.sessions.is_empty() && self.last_music.is_none());
        assert!(self.notices.is_none(), "escucha avisos");
        assert!(!self.view.search.clips.on(), "escucha el portapapeles");
        self.remember(&Action::Launch(r"C:\VEIL de prueba\uno.exe".into()));
        assert!(
            self.view.search.usage.text() == crate::rank::Usage::default().text(),
            "anotó un uso"
        );
        self.view.search.query = "documento".into();
        self.view.fill(&self.c, &self.apps, false);
        assert!(!self.view.search.files.waiting(), "buscó archivos");
        self.view.search.query.clear();

        let root = paths::root();
        self.panel.section = section::ADVANCED;
        self.open(Page::Settings);
        self.action(Action::About);
        let text = crate::recovery::diagnostic(self);
        println!("{text}");
        assert!(text.contains(env!("CARGO_PKG_VERSION")) && text.contains("Bandeja: "));
        assert!(!text.contains('\\'), "el diagnóstico lleva una ruta");
        for paper in [Paper::Help, Paper::Licences] {
            self.action(Action::Read(paper));
            let text = std::fs::read_to_string(root.join("cache").join(paper.file())).unwrap();
            assert_eq!(text, paper.text())
        }
        self.action(Action::Welcome(crate::welcome::Do::News));
        assert!(self.on_page(Page::News), "no mostró qué cambió");
        let put = |name: &str| std::fs::write(root.join(name), "x").unwrap();
        ["uso.toml", "veil.log", "notas/tasks.txt"]
            .iter()
            .chain(&["temas/mío.toml", "ajeno.txt"])
            .for_each(|n| put(n));
        self.panel.section = section::PRIVACY;
        self.open(Page::Settings);
        self.action(Action::Privacy(Do::Ask));
        // Irse sin contestar no borra ni deja la pregunta hecha.
        self.open(Page::Settings);
        self.action(Action::Privacy(Do::Wipe));
        assert!(self.wiped.is_none() && root.join("uso.toml").exists());
        self.action(Action::Privacy(Do::Ask));
        self.action(Action::Privacy(Do::Wipe));
        self.wait("Datos borrados", 20, |ui| ui.wiped.is_none());
        println!("{}", self.panel.status);
        let mut left: Vec<_> = tree(root)
            .into_iter()
            .map(|p| p.strip_prefix(root).unwrap().display().to_string())
            .collect();
        left.retain(|n| !n.starts_with("escenas") && !n.starts_with("cache"));
        left.sort();
        println!("Quedó: {}", left.join(", "));
        for name in ["uso.toml", "veil.log", r"notas\tasks.txt"] {
            assert!(!left.iter().any(|n| n == name), "quedó {name}")
        }
        for name in ["config.toml", r"temas\mío.toml", "ajeno.txt"] {
            assert!(left.iter().any(|n| n == name), "se borró {name}")
        }
        for name in ["temas/mío.toml", "ajeno.txt"] {
            std::fs::remove_file(root.join(name)).unwrap()
        }
        self.shut();
        self.sampler = None;
        self.player = None;
        self.save(before);
        assert!(crate::shell::seen())
    }
    fn check_read_desk(&mut self) {
        // Sin ventanas no hay widgets tapados, que no se dibujan. Una escena es un navegador.
        self.apps.clear();
        let kinds = crate::desk::KINDS.iter().map(|k| k.id);
        self.put_desk(&kinds.filter(|k| *k != "scene").collect::<Vec<_>>());
        for i in 0..self.desk.tiles.len() {
            let hwnd = self.desk.tiles[i].hwnd;
            self.audit("Widget", hwnd);
        }
        let i = self.desk.index("count").unwrap();
        let h = self.desk.tiles[i].hwnd as isize;
        self.read(move |a| unsafe {
            let e = named(a, h, "Empezar");
            let p: IUIAutomationInvokePattern = e.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
            p.Invoke().unwrap()
        });
        self.wait("Cuenta atrás empezada por el lector", 3, |ui| {
            ui.desk.tiles[i].face.waits()
        });
    }
    fn check_bar_editor(&mut self, ear: &Receiver<String>) {
        self.edit_bar(self.screen.0);
        let hwnd = self.editor.as_ref().unwrap().hwnd;
        FRONT.set(Some(hwnd as isize));
        self.audit("Editar barra", hwnd);
        self.key(hwnd, VK_RIGHT);
        self.hear(ear, "foco ");
        let h = hwnd as isize;
        let before = children_count(self, h);
        self.read(move |a| unsafe {
            let all = children(a, h);
            let e = all.iter().find(|e| {
                let name = e.CurrentName().unwrap().to_string();
                name.starts_with("Agregar ")
            });
            let e = e.expect("ningún módulo libre");
            let p: IUIAutomationInvokePattern = e.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
            p.Invoke().unwrap()
        });
        self.turn(Duration::from_millis(200), |_| false);
        println!(
            "Módulo agregado por el lector: {before} → {}",
            children_count(self, h)
        );
        self.audit("Barra con un módulo más", hwnd);
        self.read(move |a| unsafe {
            let e = named(a, h, "Cancelar");
            let p: IUIAutomationInvokePattern = e.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
            p.Invoke().unwrap()
        });
        self.wait("Edición cancelada", 3, |ui| ui.editor.is_none());
        FRONT.set(None);
    }
}
fn tree(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let inside = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path());
    inside
        .flat_map(|p| if p.is_dir() { tree(&p) } else { vec![p] })
        .collect()
}
fn children_count(ui: &mut Ui, h: isize) -> usize {
    ui.read(move |a| children(a, h).len())
}
