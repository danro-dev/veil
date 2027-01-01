//! Ayudas breves sobre la barra y sobre los botones que solo tienen un icono.
use crate::{
    catalog, cursor, glass,
    glass::Shape,
    menu::{self, Side},
    modules::Module,
    motion, system, visible, Action, Canvas, Ui,
};
use std::time::Instant;
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

/// Control bajo el puntero que tiene algo que contar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Bar(HWND, i32),
    Panel([i32; 4]),
    Desk(HWND, [i32; 4]),
}
impl Ui {
    fn spot(&self) -> Option<Spot> {
        let p = cursor();
        let h = unsafe { WindowFromPoint(p) };
        if h == self.popup {
            let (x, y) = self.local(p);
            return self.panel.tip(x, y).map(|t| Spot::Panel(t.0));
        }
        if let Some((area, _)) = self.desk.tip(h, p) {
            return Some(Spot::Desk(h, area));
        }
        let (targets, x) = self.bar_map(h, p)?;
        targets.slot(x).map(|slot| Spot::Bar(h, slot))
    }
    /// Empieza a contar cuando el puntero llega a un control distinto.
    pub fn queue_hint(&mut self) {
        let now = self.spot();
        if self.hovering.map(|h| h.0) == now {
            return;
        }
        self.hide_hint();
        if let Some(spot) = now {
            self.hovering = Some((spot, Instant::now()));
            unsafe {
                SetTimer(self.dock, 7, 321, None);
            }
        }
    }
    pub fn hide_hint(&mut self) {
        if self.hovering.take().is_some() {
            self.hint_in.set(false, false);
            visible(self.hint, false)
        }
    }
    pub fn present_hint(&self) {
        let (x, y, alpha) = (self.hint_at.x, self.hint_at.y, self.hint_in.alpha());
        let (w, h) = (self.hint_canvas.w, self.hint_canvas.h);
        let r = Shape::Round(h * 9 / 28);
        glass::place(self.hint, [x, y, w, h], [0, 0, w, h], r, alpha);
        self.hint_canvas.present(self.hint, x, y, alpha);
    }
    fn shortcut(&self, a: &Action) -> Option<String> {
        let item = catalog::all().into_iter().find(|item| item.action == *a)?;
        self.c.hotkeys.get(item.id).map(|k| crate::hotkey::shown(k))
    }
    /// Texto, control en pantalla y escala.
    pub fn describe(&self, spot: Spot) -> Option<(String, [i32; 4], f32)> {
        let named = |text: String, a: &Action| match self.shortcut(a) {
            Some(key) => format!("{text}  ·  {key}"),
            None => text,
        };
        match spot {
            Spot::Panel(area) => {
                let (_, name, a) = self.panel.tips.iter().find(|t| t.0 == area)?;
                let k = self.panel_scale;
                let [x, y, w, h] = area.map(|v| (v as f32 * k).round() as i32);
                let at = [self.pos.x + x, self.pos.y + y, w, h];
                Some((named(name.clone(), a), at, k))
            }
            Spot::Desk(hwnd, area) => {
                let (at, name) = self.desk.tip(hwnd, cursor())?;
                let (place, scale) = self.desk.part(hwnd, area).filter(|_| at == area)?;
                Some((name.into(), place, scale))
            }
            Spot::Bar(hwnd, slot) => {
                let (origin, scale) = self.bar_place(hwnd)?;
                let (targets, _) = self.bar_map(hwnd, origin)?;
                let t = targets.list.iter().find(|t| t.x == slot)?;
                let s = &self.panel.system;
                let text = match (t.module, &t.left) {
                    (_, Action::Media(177)) => tr!("Anterior").into(),
                    (_, Action::Media(179)) => tr!("Reproducir o pausar").into(),
                    (_, Action::Media(176)) => tr!("Siguiente").into(),
                    (Module::Music, _) => {
                        let song = self.last_music.as_ref()?;
                        if song.artist.is_empty() {
                            song.title.clone()
                        } else {
                            format!("{} · {}", song.title, song.artist)
                        }
                    }
                    (Module::Windows, Action::Focus(id)) => self
                        .apps
                        .iter()
                        .flat_map(|app| &app.windows)
                        .find(|w| w.id == *id)
                        .map(|w| w.title.clone())?,
                    // Hasta la primera lectura no hay nada que decir del volumen.
                    (Module::Sound, _) if s.sound.is_empty() => t.module.name().into(),
                    (Module::Sound, a) => named(s.sound.clone(), a),
                    (Module::Network, a) => named(say!("Red · {}", "Network · {}", s.net), a),
                    (Module::Battery, _) => say!("Batería · {}", "Battery · {}", s.power),
                    (Module::Load, _) => say!(
                        "CPU {}% · Memoria {}%",
                        "CPU {}% · Memory {}%",
                        s.cpu,
                        s.memory
                    ),
                    (Module::Weather, _) => crate::weather::glance()
                        .map_or_else(|| tr!("Elegir un lugar para el clima").into(), |g| g.label),
                    (Module::Language, _) => tr!("Idioma del teclado").into(),
                    (Module::Event, _) => {
                        let e = self.agenda.coming.as_ref()?;
                        say!("Próximo: {}", "Next: {}", e.text)
                    }
                    (Module::Zone, _) => {
                        system::zone_time(&self.c.second_zone)?;
                        crate::zones::label(&self.c.second_zone)
                    }
                    (m, a) => {
                        let name = catalog::title(a).unwrap_or(m.name());
                        named(name.into(), a)
                    }
                };
                let tall = self.metrics(scale).reserve();
                Some((text, [origin.x + slot, origin.y, t.w, tall], scale))
            }
        }
    }
    pub fn show_hint(&mut self) {
        // El puntero puede estar en la ventana mientras hay otro panel a la vista.
        let window = unsafe { WindowFromPoint(cursor()) } == self.window;
        self.on(window, Self::show_own_hint)
    }
    fn show_own_hint(&mut self) {
        let Some((spot, since)) = self.hovering else {
            return;
        };
        if self.spot() != Some(spot) {
            self.hide_hint();
            return;
        }
        if since.elapsed().as_millis() < 320 || unsafe { IsWindowVisible(self.hint) } != 0 {
            return;
        }
        if let Some((text, anchor, scale)) = self.describe(spot) {
            self.write_hint(&text, anchor, scale)
        }
    }
    /// La ayuda de un control elegido con el teclado: no espera ni mira el puntero.
    pub fn hint_for(&mut self, spot: Spot) {
        if let Some((text, anchor, scale)) = self.describe(spot) {
            self.write_hint(&text, anchor, scale)
        }
    }
    /// Un aviso corto junto al dock, para lo que pasó sin que hubiera nada abierto.
    pub fn announce(&mut self, text: &str) {
        self.hovering = None;
        let rest = self.dock_rest();
        let anchor = [
            rest.left,
            rest.top,
            rest.right - rest.left,
            rest.bottom - rest.top,
        ];
        self.write_hint(text, anchor, self.scale);
        unsafe {
            SetTimer(self.dock, crate::backdrop::SAID, 6000, None);
        }
    }
    pub fn end_announce(&mut self) {
        unsafe {
            KillTimer(self.dock, crate::backdrop::SAID);
        }
        if self.hovering.is_none() {
            self.hint_in.set(false, false);
            visible(self.hint, false)
        }
    }
    fn write_hint(&mut self, text: &str, anchor: [i32; 4], scale: f32) {
        let scale = scale * self.c.text();
        let px = |v: i32| (v as f32 * scale).round() as i32;
        let size = px(12);
        let width = (self.bar.measure(text, size, false) + px(22)).clamp(px(48), px(480));
        let height = px(28);
        let canvas = Canvas::new(width, height);
        let t = &self.t;
        canvas.clear();
        canvas.pane([0, 0, width, height], px(9), t.panel, t, scale);
        let area = [px(8), 0, width - px(16), height];
        canvas.text(text, area, size, t.fg, false, true);
        let center = POINT {
            x: anchor[0] + anchor[2] / 2,
            y: anchor[1] + anchor[3] / 2,
        };
        let screens = crate::displays();
        let inside = |r: &RECT| {
            (r.left..r.right).contains(&center.x) && (r.top..r.bottom).contains(&center.y)
        };
        let d = screens
            .iter()
            .find(|d| inside(&d.bounds))
            .unwrap_or(&screens[0]);
        let gap = px(5);
        let [x, y, w, h] = anchor;
        let ([x, y], _) = menu::place(
            [x, y - gap, w, h + 2 * gap],
            (width, height),
            d.bounds,
            Side::Below,
        );
        self.hint_at = POINT { x, y };
        self.hint_canvas = canvas;
        self.hint_in.restart(motion::allowed(&self.c));
        self.present_hint();
        crate::raise(self.hint);
        visible(self.hint, true);
        self.animate();
    }
}
