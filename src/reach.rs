//! Entrar en la barra y en el dock con el teclado: un atajo, flechas, Enter y Esc.
use crate::{active, dock::Hit, hints::Spot, reader, shell, Ui, WindowId};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

impl Ui {
    /// El atajo: entra en la barra, o en el dock si no hay. Otra vez pasa de una a otro.
    pub fn reach_enter(&mut self) {
        if let Some((h, _)) = self.reach {
            return self.reach_other(h as HWND);
        }
        // Con un panel abierto se vuelve a donde se estaba antes de abrirlo.
        let before = self.origin;
        self.give_way(false);
        let fg = active();
        self.reach_from = if self.own_window(fg) || self.is_bar(fg as HWND) {
            before
        } else {
            WindowId::get(fg)
        };
        let near = unsafe {
            use windows_sys::Win32::Graphics::Gdi::*;
            MonitorFromWindow(fg as HWND, MONITOR_DEFAULTTOPRIMARY) as isize
        };
        let shown = |h: &HWND| unsafe { IsWindowVisible(*h) } != 0;
        let bars: Vec<_> = self.all_bars().into_iter().filter(shown).collect();
        let same = bars.iter().find(|h| self.bar_monitor(**h) == near);
        let bar = same.or(bars.first()).copied().filter(|_| self.c.bar);
        self.reach_at(bar.unwrap_or(self.dock), 0)
    }
    fn stops(&self, h: HWND) -> usize {
        if h == self.dock {
            return self.dock_stops().len();
        }
        let place = self.bar_place(h).and_then(|p| self.bar_map(h, p.0));
        place.map_or(0, |m| m.0.list.len())
    }
    fn reach_other(&mut self, h: HWND) {
        let to = if h != self.dock {
            self.dock
        } else if self.c.bar {
            self.top
        } else {
            return;
        };
        if to != self.dock && unsafe { IsWindowVisible(to) } == 0 {
            return;
        }
        self.reach_at(to, 0)
    }
    /// Lleva el teclado a un control de la barra o del dock.
    pub fn reach_at(&mut self, h: HWND, i: usize) {
        let n = self.stops(h);
        if n == 0 {
            return;
        }
        let i = i.min(n - 1);
        self.reach = Some((h as isize, i));
        if h == self.dock {
            // Un dock que se oculta solo asoma mientras se usa.
            self.edge_again();
            if let Some(Hit::App(a)) = self.dock_stops().get(i) {
                let last = self.apps.len().saturating_sub(self.l.count);
                let from = (a + 1).saturating_sub(self.l.count);
                self.m.offset = self.m.offset.clamp(from, *a).min(last)
            }
        }
        if active() != h as isize {
            unsafe {
                SetForegroundWindow(h);
                SetFocus(h);
            }
        }
        self.reach_show()
    }
    /// Dibuja dónde está y dice el nombre de lo que solo tiene un icono.
    fn reach_show(&mut self) {
        let Some((h, i)) = self.reach else { return };
        let h = h as HWND;
        self.hide_hint();
        if h == self.dock {
            let hit = self.dock_stops().get(i).copied().unwrap_or(Hit::None);
            let over = match hit {
                Hit::App(a) => a.checked_sub(self.m.offset).map(|v| v as f32),
                _ => None,
            };
            self.m.hover = over;
            self.wake_dock();
            self.render();
            self.topbar()
        } else {
            self.m.hover = None;
            self.render();
            self.topbar();
            let slot = self.bar_place(h).and_then(|p| {
                let (targets, _) = self.bar_map(h, p.0)?;
                targets.list.get(i).map(|t| t.x)
            });
            if let Some(slot) = slot {
                self.hint_for(Spot::Bar(h, slot))
            }
        }
    }
    /// Deja la barra o el dock. `back` devuelve el teclado a donde estaba.
    pub fn reach_end(&mut self, back: bool) {
        if self.reach.take().is_none() {
            return;
        }
        self.hide_hint();
        self.end_announce();
        self.m.hover = None;
        self.wake_dock();
        self.render();
        self.topbar();
        if back {
            if let Some(id) = self.reach_from.take() {
                shell::focus(id, false)
            }
        }
        self.edge_again()
    }
    /// Otra ventana pasó adelante. Un menú abierto desde acá no cuenta: al cerrarse se vuelve.
    pub fn reach_check(&mut self) {
        let fg = active();
        let still = |h: isize| fg == h || self.menu.opened() || fg == 0;
        if self.reach.is_some_and(|r| !still(r.0)) {
            self.reach_end(false)
        }
    }
    fn reach_area(&self) -> Option<[i32; 4]> {
        let (h, i) = self.reach?;
        let h = h as HWND;
        if h == self.dock {
            return self.dock_area(*self.dock_stops().get(i)?);
        }
        let (at, scale) = self.bar_place(h)?;
        let t = self.bar_map(h, at)?.0.list.get(i)?;
        let tall = self.metrics(scale).reserve();
        Some([at.x + t.x, at.y, t.w, tall])
    }
    pub fn reach_point(&self) -> Option<POINT> {
        self.reach_area().map(|[x, y, w, h]| POINT {
            x: x + w / 2,
            y: y + h / 2,
        })
    }
    /// Lo mismo que un clic, sin mover el puntero.
    pub fn reach_press(&mut self, h: HWND, i: usize, right: bool) {
        self.hide_hint();
        // Lo que se abra vuelve a la ventana de antes, no a la barra.
        self.origin = self.reach_from;
        if h == self.dock {
            if let Some(hit) = self.dock_stops().get(i).copied() {
                self.reach = Some((h as isize, i));
                self.click(hit, right)
            }
        } else if let Some((at, _)) = self.bar_place(h) {
            let target = self.bar_map(h, at).and_then(|m| m.0.list.get(i).cloned());
            let Some(t) = target else { return };
            self.reach = Some((h as isize, i));
            let button = if right { WM_RBUTTONUP } else { WM_LBUTTONUP };
            let p = reader::anchor(self);
            self.bar_click(h, Some(t), button, p)
        }
        if !self.menu.opened() && active() != h as isize {
            // Se abrió un panel o pasó adelante una ventana: el origen queda para cuando se cierre.
            self.reach_end(false)
        }
    }
    pub fn reach_input(&mut self, msg: &MSG) -> bool {
        let Some((h, i)) = self.reach else {
            return false;
        };
        if msg.hwnd as isize != h || !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            return false;
        }
        let h = h as HWND;
        let n = self.stops(h).max(1);
        let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
        match msg.wParam as u16 {
            VK_ESCAPE => self.reach_end(true),
            VK_TAB => self.reach_other(h),
            VK_LEFT | VK_UP => self.reach_at(h, (i + n - 1) % n),
            VK_RIGHT | VK_DOWN => self.reach_at(h, (i + 1) % n),
            VK_HOME => self.reach_at(h, 0),
            VK_END => self.reach_at(h, n - 1),
            VK_RETURN | VK_SPACE => self.reach_press(h, i, false),
            VK_APPS => self.reach_press(h, i, true),
            VK_F10 if shift => self.reach_press(h, i, true),
            _ => return false,
        }
        true
    }
}
