//! Que la barra de Windows siga oculta mientras la persona lo quiera. Un fallo nunca cambia su ajuste:
//! se vuelve a intentar y, si no alcanza, se cuenta por qué y se ofrece probar de nuevo.
use crate::{
    compat::Part,
    paths, recovery,
    taskbar::{self, Guard, Why},
    Config, Ui,
};
use std::time::{Duration, Instant};

/// Segundos hasta cada nuevo intento. Después se espera a que Explorer vuelva o a que lo pidan.
const WAITS: [u64; 3] = [2, 10, 60];
/// Un acompañante que duró esto andaba bien: lo que falle después empieza de cero.
const STEADY: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Keeper {
    since: Option<Instant>,
    tries: usize,
    next: Option<Instant>,
    /// El último fallo y a qué hora fue, para el diagnóstico.
    last: Option<(Why, String)>,
    /// Se acabaron los intentos.
    stuck: Option<Why>,
    /// Todavía no lo vio en Avanzado.
    news: bool,
}
impl Keeper {
    fn started(&mut self, now: Instant) {
        (self.since, self.next) = (Some(now), None);
    }
    /// Terminó sin que nadie lo pidiera. Devuelve si hay que contarlo.
    fn fell(&mut self, why: Why, now: Instant, hour: String) -> bool {
        let long = self
            .since
            .take()
            .is_some_and(|t| now.duration_since(t) >= STEADY);
        if long {
            self.tries = 0
        }
        self.last = Some((why, hour));
        let wait = WAITS.get(self.tries).copied();
        let wait = wait.map(|s| if taskbar::hurried() { 1 } else { s });
        self.tries += 1;
        self.next = wait.map(|s| now + Duration::from_secs(s));
        if self.next.is_some() {
            return false;
        }
        self.news = true;
        self.stuck.replace(why) != Some(why)
    }
    fn due(&mut self, now: Instant) -> bool {
        // Anduvo bien un rato: lo que se contó ya no vale.
        if self.since.is_some_and(|t| now.duration_since(t) >= STEADY) {
            (self.tries, self.stuck, self.news) = (0, None, false)
        }
        self.next.is_some_and(|t| now >= t) && self.next.take().is_some()
    }
    /// Cambió algo o lo pidió la persona: se empieza a contar de nuevo.
    fn again(&mut self) {
        (self.tries, self.next) = (0, None);
    }
    pub fn stuck(&self) -> Option<Why> {
        self.stuck
    }
    pub fn marked(&self) -> bool {
        self.stuck.is_some() && self.news
    }
    pub fn seen(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }
    /// «fell 08:12 ×2», o nada si nunca falló.
    pub fn summary(&self) -> Option<String> {
        let (why, hour) = self.last.as_ref()?;
        Some(format!("{} {hour} ×{}", why.id(), self.tries.max(1)))
    }
}
impl Ui {
    pub fn manage_taskbar(&mut self) {
        let wanted = self.c.replace_taskbar && !paths::tame() && !taskbar::barred();
        if !wanted {
            self.guard = None;
            self.keeper = Keeper {
                last: self.keeper.last.take(),
                ..Default::default()
            };
            return;
        }
        // Tras una actualización de Windows se espera la comprobación antes de ocultar nada.
        if !self.compat.good(Part::Taskbar) {
            self.guard = None;
            return;
        }
        if self.guard.is_some() {
            return;
        }
        match Guard::start(self.dock as isize) {
            Ok(guard) => {
                self.guard = Some(guard);
                self.keeper.started(Instant::now())
            }
            Err(_) => self.taskbar_fell(Why::Blocked),
        }
    }
    /// El acompañante terminó: o lo pidió la persona, o hay que volver a empezar.
    pub fn guard_ended(&mut self) -> bool {
        let Some(why) = self.guard.as_mut().and_then(Guard::ended) else {
            return false;
        };
        if why == Why::Asked {
            self.restore_windows()
        } else {
            self.guard = None;
            // Mientras tanto, la de Windows: nadie se queda sin ninguna. Si la maneja otra copia no se
            // le pide que la suelte: lo tomaría como un pedido de la persona.
            if why != Why::Twin {
                taskbar::restore()
            }
            self.taskbar_fell(why)
        }
        true
    }
    fn taskbar_fell(&mut self, why: Why) {
        let hour = crate::dock::time();
        recovery::log(&format!(
            "VEIL {} barra de Windows: {} {hour}",
            env!("CARGO_PKG_VERSION"),
            why.id()
        ));
        if self.keeper.fell(why, Instant::now(), hour) {
            let text = say!(
                "No pude ocultar la barra de Windows. {} Tocá el logo para volver a probar",
                "I couldn’t hide the Windows taskbar. {} Click the logo to try again",
                why.says()
            );
            self.tell("\u{e7ba}", &text, None);
            self.render()
        }
        self.compat_view()
    }
    /// Cada dos segundos.
    pub fn taskbar_tick(&mut self) {
        if self.keeper.due(Instant::now()) {
            self.manage_taskbar()
        }
    }
    /// Explorer volvió a empezar o la persona pidió probar de nuevo.
    pub fn taskbar_again(&mut self) {
        self.keeper.again();
        self.manage_taskbar();
        self.compat_view()
    }
    /// La persona quiere la barra de Windows: esto sí cambia su ajuste.
    pub fn restore_windows(&mut self) {
        self.guard = None;
        self.keeper = Default::default();
        taskbar::restore();
        self.c.replace_taskbar = false;
        // Se cambia lo que hay en el archivo: puede tener algo que todavía no se leyó.
        if let Ok(mut c) = Config::load() {
            if std::mem::take(&mut c.replace_taskbar) {
                let _ = c.save();
            }
        }
        self.panel.status = tr!("Barra de Windows restaurada").into();
        self.compat_view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_insists_and_then_tells_once() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let fell = |k: &mut Keeper, s| k.fell(Why::Stubborn, at(s), "08:12".into());
        let mut k = Keeper::default();
        assert!(!k.due(at(0)) && k.summary().is_none());
        k.started(at(0));
        // Tres intentos más, cada uno más tarde que el anterior.
        let mut now = 10;
        for wait in WAITS {
            assert!(!fell(&mut k, now) && !k.marked());
            assert!(!k.due(at(now + wait - 1)) && k.due(at(now + wait)));
            // Ya se está intentando: no se pide dos veces.
            assert!(!k.due(at(now + wait)));
            k.started(at(now + wait));
            now += wait + 10;
        }
        assert!(fell(&mut k, now) && k.marked());
        assert_eq!(k.stuck(), Some(Why::Stubborn));
        assert_eq!(k.summary().unwrap(), "stubborn 08:12 ×4");
        assert!(!k.due(at(now + 9999)));
        // Explorer volvió y tampoco se pudo: lo mismo no se cuenta dos veces.
        assert!(k.seen() && !k.marked());
        k.again();
        for _ in 0..3 {
            assert!(!fell(&mut k, now))
        }
        assert!(!fell(&mut k, now) && k.stuck().is_some());
    }
    #[test]
    fn a_good_while_starts_over() {
        let start = Instant::now();
        let mut k = Keeper {
            tries: 3,
            stuck: Some(Why::Fell),
            news: true,
            ..Default::default()
        };
        k.started(start);
        assert!(!k.due(start + Duration::from_secs(59)) && k.marked());
        assert!(!k.due(start + STEADY) && k.stuck().is_none());
        // Un fallo de una tarde no gasta los intentos de la mañana.
        k.tries = 3;
        assert!(!k.fell(Why::Fell, start + STEADY, String::new()));
        assert_eq!(k.tries, 1)
    }
}
