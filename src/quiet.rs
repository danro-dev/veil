//! Juegos y presentaciones: mientras duran, VEIL no dibuja, no escucha y no despierta solo.
use crate::{
    active, control, events, extras, monitor, motion, osd, rest, shell, short, spaces, update,
    view, visible, Config, Ui,
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Media::timeEndPeriod,
    UI::{
        Shell::{SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE},
        WindowsAndMessaging::{KillTimer, SetTimer, MSG, WM_HOTKEY, WM_TIMER},
    },
};

/// Un video que pasa un instante por pantalla completa no detiene todo.
const WAIT: Duration = Duration::from_secs(1);
const MOST: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quiet {
    pub on: bool,
    /// Aplicaciones que lo activan aunque estén en ventana, como las nombra el dock.
    pub apps: Vec<String>,
}
impl Default for Quiet {
    fn default() -> Self {
        Self {
            on: true,
            apps: vec![],
        }
    }
}
impl Quiet {
    pub fn valid(&self) -> bool {
        self.apps.len() <= MOST && self.apps.iter().all(|a| !a.is_empty())
    }
}
/// Un juego con la pantalla para él solo, o el modo de presentación de Windows.
fn busy(state: QUERY_USER_NOTIFICATION_STATE) -> bool {
    matches!(state, 3 | 4)
}
fn state() -> QUERY_USER_NOTIFICATION_STATE {
    let mut s = 0;
    if unsafe { SHQueryUserNotificationState(&mut s) } == 0 {
        s
    } else {
        0
    }
}
/// `full` es una ventana que ocupa toda la pantalla; `app`, la que se está usando.
fn wanted(q: &Quiet, full: bool, app: &str, state: impl Fn() -> i32) -> bool {
    q.on && (full || !app.is_empty() && q.apps.iter().any(|a| a == app) || busy(state()))
}
#[derive(Default)]
pub struct Calm {
    on: bool,
    since: Option<Instant>,
}
impl Calm {
    pub fn on(&self) -> bool {
        self.on
    }
    /// Devuelve si hay que entrar ahora.
    fn step(&mut self, wanted: bool, now: Instant) -> bool {
        if !wanted {
            self.since = None;
            return false;
        }
        now.duration_since(*self.since.get_or_insert(now)) >= WAIT
    }
}
impl Ui {
    fn quiet_wanted(&self) -> bool {
        let fg = active();
        if self.own_window(fg) || self.rest.open() || self.dropper.is_some() {
            return false;
        }
        let of = |a: &&shell::Entry| a.windows.iter().any(|w| w.id.hwnd == fg);
        let app = self.apps.iter().find(of).map_or("", |a| a.key.as_str());
        wanted(&self.c.quiet, self.full, app, state)
    }
    /// Entra o sale según lo que haya al frente.
    pub fn quiet_look(&mut self) {
        let wanted = self.quiet_wanted();
        if self.quiet.on {
            if !wanted {
                self.quiet_end()
            }
        } else if self.quiet.step(wanted, Instant::now()) {
            self.quiet_begin()
        }
    }
    /// Lo que no se atiende mientras dura. Lo demás sigue su camino.
    pub fn hushed(&mut self, msg: &MSG) -> bool {
        match msg.message {
            events::CHANGE => {
                self.full = self.filled();
                self.quiet_look()
            }
            // Quien pulsa un atajo quiere ver algo.
            WM_HOTKEY | events::SHELL => {
                self.quiet_end();
                return false;
            }
            // Uno que ya estaba en camino volvería a encender los demás. Quedan la alarma, el fin
            // de «mantener despierto» y el de una medición.
            WM_TIMER if !matches!(msg.wParam, 9 | short::AWAKE | short::TEMPO | update::TICK) => unsafe {
                KillTimer(msg.hwnd, msg.wParam);
            },
            events::RESULT | events::LOOK | extras::CHANGED => {}
            other if other != 0 && other == self.shell_msg => {}
            _ => return false,
        }
        true
    }
    fn quiet_begin(&mut self) {
        self.quiet.on = true;
        self.halt(tr!("En pausa por pantalla completa"));
        events::pause(events::Pause::Quiet);
        self.pill.hide();
        self.menu.hide(false);
        visible(self.dock, false);
        for h in self.bars() {
            visible(h, false)
        }
        // Lo único que sigue: la alarma del temporizador, si hay una.
        self.tempo_wait()
    }
    /// Vuelve todo. También antes de atender un atajo: quien lo pulsa quiere ver algo.
    pub fn quiet_end(&mut self) {
        if !std::mem::take(&mut self.quiet).on {
            return;
        }
        // Lo que se abrió mientras tanto no lo vio nadie: se pregunta de nuevo.
        let running = shell::running(&self.pins, self.c.group_windows);
        self.apps = crate::icons::named(running, &self.c);
        self.layout();
        self.full = false;
        if !self.dodge.hidden() {
            self.dock_in.set(true, motion::allowed(&self.c));
            visible(self.dock, true)
        }
        self.look_again();
        self.wake();
        self.render();
        // Sin esperar al próximo pulso: la barra vuelve junto con el dock.
        self.edge_again();
        if let Some(text) = self.short.late.take() {
            self.tell("\u{e916}", &text, None)
        }
    }
    /// Suelta los hilos y apaga los relojes. Lo comparten el bloqueo de la sesión y la calma.
    pub fn halt(&mut self, why: &str) {
        self.stop_typing(false);
        self.desk.rest();
        self.dismiss(false);
        self.close_editor(false);
        self.stop_dropper();
        self.peek.hide();
        self.hide_hint();
        self.player = None;
        self.stop_control();
        self.sampler = None;
        self.tray = None;
        self.stage.trial = None;
        self.stage.stop_looking();
        self.stage.close(why);
        unsafe {
            let own = [
                crate::backdrop::TICK,
                crate::backdrop::SAID,
                view::HELD,
                view::LATE,
                crate::desk::TICK,
                crate::desk::SAVE,
                rest::TICK,
                osd::TICK,
                control::LATE,
                spaces::TICK,
                crate::corners::TICK,
                short::TEMPO,
            ];
            for id in [1, 2, 4, 5, 6, 7, 8, 10].into_iter().chain(own) {
                KillTimer(self.dock, id);
            }
            if self.animating {
                timeEndPeriod(1);
            }
        }
        self.animating = false;
        self.queued = false;
        self.island_changed()
    }
    pub fn wake(&mut self) {
        events::pause(events::Pause::No);
        self.sampler = Some(monitor::Sampler::new(self.dock as isize));
        self.media = Default::default();
        self.sync_player();
        self.start_control();
        self.sync_music();
        let fast = if self.dodge.hidden() { 25 } else { 500 };
        unsafe {
            SetTimer(self.dock, 1, 2000, None);
            SetTimer(self.dock, 5, fast, None);
        }
        self.short_notes();
        self.refresh();
        self.desk_sync();
        self.topbar();
        self.animate();
        self.schedule_clock();
        self.tempo_wait();
        self.watch_corners();
        self.island_changed();
        self.look_at_bin()
    }
    fn bars(&self) -> Vec<windows_sys::Win32::Foundation::HWND> {
        let own = [self.top, self.fold];
        let extra = self.extra.iter().flat_map(|e| [e.hwnd, e.fold]);
        own.into_iter().chain(extra).collect()
    }
    /// Aplicación elegida para callar aunque esté en ventana.
    pub fn quiet_picked(&mut self, key: String) {
        let mut c: Config = self.c.clone();
        if !key.is_empty() && !c.quiet.apps.contains(&key) && c.quiet.apps.len() < MOST {
            c.quiet.apps.push(key);
            self.save(c)
        }
    }
    /// Vuelve a mirar sin ella.
    pub fn unquiet(&mut self, i: usize) {
        let mut c = self.c.clone();
        if i < c.quiet.apps.len() {
            c.quiet.apps.remove(i);
            self.save(c)
        }
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn who_asks_for_silence() {
        let mut q = Quiet::default();
        assert!(!wanted(&q, false, r"c:\editor.exe", || 5));
        assert!(wanted(&q, true, "", || 5));
        // 3 es un juego en exclusiva; 4, una presentación. Ocupado (2) no alcanza.
        assert!(wanted(&q, false, "", || 3) && wanted(&q, false, "", || 4));
        assert!(!wanted(&q, false, "", || 2) && !wanted(&q, false, "", || 0));
        q.apps.push(r"c:\editor.exe".into());
        assert!(wanted(&q, false, r"c:\editor.exe", || 5) && q.valid());
        assert!(!wanted(&q, false, r"c:\otro.exe", || 5));
        q.on = false;
        assert!(!wanted(&q, true, r"c:\editor.exe", || 3))
    }
    #[test]
    fn waits_before_going_quiet() {
        let mut c = Calm::default();
        let start = Instant::now();
        assert!(!c.step(true, start) && !c.step(true, start + WAIT / 2));
        // Una pasada breve por pantalla completa vuelve a empezar.
        assert!(!c.step(false, start + WAIT / 2) && !c.step(true, start + WAIT));
        assert!(c.step(true, start + WAIT * 2))
    }
}
