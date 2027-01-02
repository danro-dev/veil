//! El asistente a un costado de la pantalla: dónde va, y qué pasa mientras se lo deja abierto.
//! Fijado convive con lo demás: no se cierra al mirar otra ventana, y si otra página ocupa su
//! lugar, vuelve cuando esa se cierra.
use crate::{active, displays, dock::Edge, panel::Page, shell, voice::Phase, Display, Ui};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::*,
};

/// Lo mínimo de alto para que entre todo lo de la página; con menos se achica la letra.
pub const SHORT: i32 = 560;
/// Aire contra los bordes, la barra y el dock.
pub const GAP: f32 = 10.;

/// Dónde estaba el panel fijado, para volver.
#[derive(Default)]
pub struct Side {
    /// Otra cosa ocupó su lugar.
    pub away: bool,
    /// La pantalla donde se lo abrió. Vacío es la del dock.
    screen: Option<isize>,
    /// El lugar que tuvo la última vez que se acomodó.
    area: [i32; 4],
    /// El icono de la barra está encendido.
    pub lit: bool,
}
/// La tira libre de un costado: de la barra hasta abajo, o hasta el dock si está en el camino.
fn strip(
    work: RECT,
    bar: i32,
    dock: Option<(RECT, Edge)>,
    right: bool,
    wide: i32,
    gap: i32,
) -> RECT {
    let mut r = RECT {
        left: work.left + gap,
        top: work.top + bar + gap,
        right: work.right - gap,
        bottom: work.bottom - gap,
    };
    let Some((dock, edge)) = dock else {
        return r;
    };
    match edge {
        Edge::Left => r.left = r.left.max(dock.right + gap),
        Edge::Right => r.right = r.right.min(dock.left - gap),
        Edge::Top | Edge::Bottom => {
            // El dock crece al recorrerlo: hace falta algo más que no tocarse.
            let near = 3 * gap;
            let hit = if right {
                r.right - wide - near < dock.right
            } else {
                r.left + wide + near > dock.left
            };
            if hit && edge == Edge::Top {
                r.top = r.top.max(dock.bottom + gap)
            } else if hit {
                r.bottom = r.bottom.min(dock.top - gap)
            }
        }
    }
    r
}
impl Ui {
    /// Si el asistente va a un costado: `true` es a la derecha.
    pub fn mind_edge(&self) -> Option<bool> {
        match self.c.mind.side.as_str() {
            "left" => Some(false),
            "right" => Some(true),
            _ => None,
        }
    }
    /// Está a la vista y a un costado.
    pub fn mind_docked(&self) -> bool {
        self.mind_edge().is_some() && self.on_page(Page::Mind)
    }
    /// Está a la vista y la persona pidió dejarlo abierto.
    pub fn pinned(&self) -> bool {
        self.c.mind.pin && self.mind_docked()
    }
    /// Hay algo abierto que tapa o espera. El asistente fijado no cuenta.
    pub fn over(&self) -> bool {
        self.floating() && !self.pinned()
    }
    /// Lo abierto tiene el teclado: la ventana de la persona sigue siendo la de antes.
    pub fn taken(&self) -> bool {
        self.floating() && !(self.pinned() && active() != self.float as isize)
    }
    /// Lo que se abre afuera cierra el panel, salvo que el asistente esté fijado.
    pub fn give_way(&mut self, restore: bool) {
        if !self.pinned() {
            self.dismiss(restore)
        } else if restore {
            self.mind_unfocus()
        }
    }
    /// Devuelve el teclado a la ventana de antes sin cerrar nada.
    pub fn mind_unfocus(&self) {
        if active() != self.float as isize {
            return;
        }
        match self.origin.filter(|id| id.valid()) {
            Some(id) => shell::focus(id, false),
            None => unsafe {
                SetForegroundWindow(GetShellWindow());
            },
        }
    }
    /// La persona cerró lo que miraba. Cerrar el asistente lo suelta hasta que lo abra de nuevo.
    pub fn close(&mut self) {
        let own = self.on_page(Page::Mind);
        self.dismiss(true);
        if own {
            self.mind.side.away = false
        }
        self.mind_return()
    }
    /// Otra cosa va a ocupar su lugar, o hay que guardarlo un rato.
    pub fn mind_hold(&mut self) {
        if self.pinned() {
            self.mind.side.away = true;
            self.mind.side.screen = self.on(false, |ui| ui.panel_screen)
        }
    }
    /// Vuelve a mostrarlo cuando no queda nada abierto, sin llevarse el teclado.
    pub fn mind_return(&mut self) {
        let side = &mut self.mind.side;
        if !side.away {
            return;
        }
        if !self.c.mind.pin || self.c.mind.side == "center" {
            side.away = false;
            return;
        }
        let busy = self.floating()
            || self.menu.opened()
            || self.island.open
            || self.rest.open()
            || self.quiet.on()
            || self.invalid
            || self.editor.is_some()
            || self.dropper.is_some()
            || self.desk.edit.is_some()
            || self.reach.is_some();
        if busy || self.mind_covered() {
            return;
        }
        self.swap_to(false);
        self.panel_screen = self.mind.side.screen;
        self.open_as(Page::Mind, false)
    }
    /// Un juego o un video a pantalla completa, donde está el panel.
    fn mind_covered(&self) -> bool {
        let id = self.mind.side.screen.unwrap_or(self.screen.0);
        let screen = displays().into_iter().find(|d| d.id == id);
        screen.is_some_and(|d| self.fills(d.bounds))
    }
    /// De tanto en tanto: se aparta de lo que está a pantalla completa, sigue a la barra y al dock,
    /// y vuelve si estaba esperando.
    pub fn mind_tick(&mut self) {
        if self.pinned() {
            self.mind.side.screen = self.panel_screen;
            if self.mind_covered() {
                return self.dismiss(false);
            }
        }
        if self.mind_docked() && self.sliding.is_none() {
            self.on(false, |ui| {
                let before = ui.mind.side.area;
                ui.card_layout();
                if before != ui.mind.side.area {
                    ui.panel()
                }
            })
        }
        self.mind_return();
        self.mind_front()
    }
    /// El cursor del campo se ve solo con el teclado puesto ahí.
    pub fn mind_front(&mut self) {
        let away = self.pinned() && active() != self.float as isize;
        if self.panel.talk.idle != away {
            self.panel.talk.idle = away;
            if self.on_page(Page::Mind) {
                self.panel()
            }
        }
    }
    /// El icono de la barra se enciende mientras el asistente está abierto, escucha o contesta.
    pub fn mind_light(&mut self) {
        self.mind_door();
        self.pet_wake();
        let on = self.on_page(Page::Mind) || self.mind.busy || self.voice.show.phase != Phase::Off;
        if std::mem::replace(&mut self.mind.side.lit, on) != on {
            self.topbar()
        }
    }
    /// Lugar libre para el panel del costado, en píxeles.
    pub fn mind_strip(&self, screen: Option<&Display>, work: RECT, scale: f32) -> RECT {
        let own = screen.is_none_or(|d| d.id == self.screen.0);
        let bar = self.c.bar && !self.c.reserve_bar && (own || self.c.all_displays);
        let bar = if bar {
            let scale = screen.map_or(self.scale, |d| d.scale);
            self.metrics(scale).reserve()
        } else {
            0
        };
        let dock = own.then(|| (self.dock_rest(), self.l.edge));
        let wide = (self.c.mind.wide as f32 * scale) as i32;
        let gap = (GAP * scale).round() as i32;
        strip(work, bar, dock, self.mind_edge() == Some(true), wide, gap)
    }
    /// Anota dónde quedó, para saber si hay que moverlo.
    pub fn mind_placed(&mut self) {
        self.mind.side.area = [self.pos.x, self.pos.y, self.card.w, self.card.h]
    }
    /// Una ventana ajena ocupa todo ese rectángulo.
    pub fn fills(&self, b: RECT) -> bool {
        let fg = active();
        let mut r = RECT::default();
        let read = unsafe { GetWindowRect(fg as HWND, &mut r) } != 0;
        read && (r.left, r.top, r.right, r.bottom) == (b.left, b.top, b.right, b.bottom)
            && self.someones(fg)
    }
}
#[test]
fn the_strip_avoids_the_bar_and_the_dock() {
    let at = |r: RECT| [r.left, r.top, r.right, r.bottom];
    let rect = |left, top, right, bottom| RECT {
        left,
        top,
        right,
        bottom,
    };
    let work = rect(0, 0, 1920, 1080);
    let free = |dock, right| at(strip(work, 30, dock, right, 460, 10));
    assert_eq!(free(None, false), [10, 40, 1910, 1070]);
    // Un dock corto en el medio no molesta; uno largo corta la tira arriba de él.
    let short = rect(700, 1000, 1220, 1070);
    assert_eq!(free(Some((short, Edge::Bottom)), false)[3], 1070);
    let long = rect(300, 1000, 1620, 1070);
    for right in [false, true] {
        assert_eq!(free(Some((long, Edge::Bottom)), right)[3], 990)
    }
    // Pegado a la izquierda corta solo de ese lado.
    let corner = rect(0, 1000, 500, 1070);
    assert_eq!(free(Some((corner, Edge::Bottom)), false)[3], 990);
    assert_eq!(free(Some((corner, Edge::Bottom)), true)[3], 1070);
    assert_eq!(
        free(Some((rect(300, 0, 1620, 70), Edge::Top)), false)[1],
        80
    );
    // Al costado, el panel va a su lado y conserva todo el alto.
    let tall = rect(5, 200, 75, 900);
    assert_eq!(free(Some((tall, Edge::Left)), false), [85, 40, 1910, 1070]);
    let tall = rect(1845, 200, 1915, 900);
    assert_eq!(free(Some((tall, Edge::Right)), true), [10, 40, 1835, 1070]);
}
