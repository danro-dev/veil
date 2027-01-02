//! Cambios hechos desde Personalización: guardar, deshacer, restablecer, escribir y reordenar.
use crate::{
    bar, config,
    menus::{self, Custom},
    modules::{self, Module},
    motion,
    panel::{self, Action, Page, Pick, View},
    profiles, themes, Config, Ui,
};
use std::time::Instant;
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

impl Ui {
    /// Escribe y aplica. Con el archivo dañado o cambiado por fuera no toca nada.
    fn store(&mut self, mut c: Config) -> bool {
        c.protect();
        let own = |c: &Config| self.rules.plain(c);
        let done =
            !self.invalid && Config::load().as_ref() == Ok(&own(&self.c)) && own(&c).save().is_ok();
        if done {
            self.apply(c);
            self.panel.status = tr!("Cambios guardados").into()
        } else {
            self.panel.status = tr!("No se pudo guardar. Revisá config.toml.").into()
        }
        done
    }
    /// Guarda y, si `record`, deja el estado anterior para deshacer.
    pub fn keep(&mut self, c: Config, record: bool) -> bool {
        let before = self.c.clone();
        let done = self.store(c);
        if done && record && before != self.c {
            self.history.push(before)
        }
        if self.opened() {
            self.panel()
        }
        done
    }
    pub fn save(&mut self, c: Config) {
        self.keep(c, true);
    }
    /// Cambio grande: durante unos segundos se ofrece deshacerlo.
    pub fn replace(&mut self, c: Config) {
        if self.keep(c, true) {
            self.panel.notice = Some(Instant::now());
            if self.opened() {
                self.panel()
            }
        }
    }
    fn travel(&mut self, back: bool) {
        let go = |h: &mut config::History, c: &Config, back: bool| {
            if back {
                h.undo(c)
            } else {
                h.redo(c)
            }
        };
        let Some(c) = go(&mut self.history, &self.c, back) else {
            return;
        };
        self.panel.notice = None;
        if self.store(c.clone()) {
            self.panel.status = if back {
                tr!("Deshecho")
            } else {
                tr!("Rehecho")
            }
            .into()
        } else {
            // No se aplicó: la pila vuelve a donde estaba.
            go(&mut self.history, &c, !back);
        }
        if self.opened() {
            self.panel()
        }
    }
    fn restore(&mut self, keys: &[&str]) {
        if let Some(c) = config::copy_keys(&self.panel.factory, &self.c, keys) {
            self.replace(c)
        }
    }
    pub fn show(&mut self, view: View) {
        if view != View::Palette {
            self.keep_draft()
        }
        self.panel.view = view;
        self.panel.find.clear();
        self.panel.scroll = 0;
        self.panel.keyboard = None;
        self.panel()
    }
    fn edited_menu(&self) -> &'static str {
        menus::KINDS[self.panel.menu.min(menus::KINDS.len() - 1)].0
    }
    /// Datos del equipo que muestran las filas.
    pub fn fill_settings(&mut self) {
        self.panel.themes = themes::list();
        self.panel.profiles = profiles::list();
        self.panel.apps = self
            .apps
            .iter()
            .filter(|a| !crate::extras::is(&a.path))
            .map(|a| (a.key.clone(), a.name.clone(), a.path.clone()))
            .collect();
        self.panel.apps.dedup_by(|a, b| a.0 == b.0);
        let own = self.c.icons.keys().chain(self.c.names.keys());
        let own = own.chain(self.c.signs.keys());
        self.panel.dressed = own.cloned().collect();
        self.panel.wall.clone_from(&self.wall);
        self.ask_colors();
        self.ask_hero();
        self.panel.samples.dock = self.dock as isize;
        self.panel.samples.out = Some(self.desk.out.clone());
        self.panel.login = crate::logon::way().is_some();
        self.fill_links();
        self.fill_screens()
    }
    pub fn fill_screens(&mut self) {
        self.panel.screens = crate::displays()
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let (w, h) = (
                    d.bounds.right - d.bounds.left,
                    d.bounds.bottom - d.bounds.top,
                );
                let name = say!("Pantalla {} · {w} × {h}", "Display {} · {w} × {h}", i + 1);
                (crate::monitor_key(d.id), name)
            })
            .collect()
    }
    /// Acciones propias de Personalización. Devuelve la que no le corresponde.
    pub fn adjust(&mut self, act: Action) -> Option<Action> {
        let mut c = self.c.clone();
        match act {
            Action::Settings(i) => {
                self.panel.section = i;
                self.panel.help_keys = false;
                self.open(Page::Settings)
            }
            Action::Section(i) => {
                self.panel.recording = None;
                self.panel.help_keys = false;
                self.panel.section = i;
                self.fill_links();
                self.show(View::Rows)
            }
            Action::Jump(s, row) => {
                self.panel.help_keys = false;
                self.fill_links();
                self.panel.jump(s, row);
                self.panel()
            }
            Action::Find => {
                self.panel.find.clear();
                self.panel.scroll = 0;
                self.panel.keyboard = None;
                self.panel.status = tr!("Escribí para buscar").into();
                self.panel()
            }
            // Salir del editor guarda: lo que se ve es lo que queda. Descartar tiene su botón.
            Action::Back if self.panel.view == View::Palette => {
                return self.dress(Action::Palette(true))
            }
            Action::Back => {
                self.panel.incoming = None;
                self.show(match self.panel.view {
                    View::Pick(Pick::Click(m, _)) => View::Clicks(m),
                    View::Pick(Pick::Widget) => View::Widget,
                    View::Pick(Pick::Rule(i)) => View::Rule(i),
                    _ => View::Rows,
                })
            }
            Action::MenuKind(i) => {
                self.panel.menu = i;
                self.panel()
            }
            Action::Clicks(m) => self.show(View::Clicks(m)),
            Action::About => {
                // También se pide desde el menú del logo, con la ventana cerrada.
                self.settle_on(Page::Settings);
                self.show(View::About)
            }
            Action::RulePick(i, part) => {
                self.panel.rule_part = part;
                self.show(View::Pick(Pick::Rule(i)))
            }
            Action::Pick(pick) => {
                // La zona también se pide desde el menú del reloj, con la ventana cerrada.
                if pick == Pick::Zone {
                    if !self.on_page(Page::Settings) {
                        self.panel.section = crate::panel::section::BAR
                    }
                    self.settle_on(Page::Settings)
                }
                self.panel.zone_screen.clear();
                if matches!(pick, Pick::Menu | Pick::Widget) {
                    let apps = self.view.search.known.iter().map(|k| &k.app);
                    let known = apps.filter(|a| menus::program(&a.path));
                    self.panel.links = known.map(|a| (a.name.clone(), a.path.clone())).collect()
                }
                self.show(View::Pick(pick));
                if pick == Pick::Model {
                    self.mind_shelf()
                }
            }
            Action::Picked(value) => {
                let View::Pick(pick) = self.panel.view else {
                    return None;
                };
                match pick {
                    Pick::App => {
                        self.dress(Action::App(value));
                        return None;
                    }
                    Pick::Widget | Pick::RestScene | Pick::RestNote => {
                        self.desk_picked(pick, value);
                        self.adjust(Action::Back);
                        return None;
                    }
                    Pick::Rule(i) => {
                        self.rule_picked(i, value);
                        self.adjust(Action::Back);
                        return None;
                    }
                    Pick::Extra | Pick::Corner(_) | Pick::Quiet => {
                        match pick {
                            Pick::Extra => self.pin_action(&value),
                            Pick::Corner(i) => self.corner_picked(i, value),
                            _ => self.quiet_picked(value),
                        }
                        self.adjust(Action::Back);
                        return None;
                    }
                    Pick::Model => c.mind.choose(&value),
                    Pick::Zone => {
                        let screen = std::mem::take(&mut self.panel.zone_screen);
                        let mut lists = modules::lists(&c, &screen);
                        let used = lists.iter().flatten().any(|id| id == Module::Zone.id());
                        if used == value.is_empty() {
                            modules::flip(&mut lists, Module::Zone);
                            modules::store(&mut c, &screen, lists)
                        }
                        c.second_zone = value
                    }
                    Pick::Click(m, button) => *button.field(options(&mut c, m)) = value,
                    Pick::Menu => {
                        let list = self.panel.choices(pick, &c);
                        let title = list.into_iter().find(|v| v.0 == value).map(|v| v.1);
                        c.menus.custom.push(Custom {
                            menu: self.edited_menu().into(),
                            title: title.unwrap_or_default(),
                            action: value,
                        })
                    }
                }
                tidy(&mut c);
                self.save(c);
                self.adjust(Action::Back);
            }
            Action::Undo => self.travel(true),
            Action::Redo => self.travel(false),
            Action::Default(keys) => self.restore(&keys),
            Action::DefaultSection => {
                let keys = self.panel.section_keys(&self.c, &self.t);
                self.restore(&keys)
            }
            Action::Reset => {
                c.reset_sizes();
                self.replace(c)
            }
            Action::Set("material", _) => return self.dress(act),
            Action::Set(key, value) => {
                if let Some(mut c) = config::put(&c, key, value) {
                    if key == "island.color" {
                        c.island.clear_up()
                    }
                    self.save(c)
                }
            }
            Action::Monitor(i) => {
                c.monitor = i;
                self.save(c)
            }
            Action::MenuRow(i) => {
                let kind = self.edited_menu();
                if let Some((row, _)) = menus::editable(kind, &c).get(i) {
                    menus::hide(&mut c, kind, row.id)
                }
                if c == self.c {
                    self.panel.status = tr!("Esta fila siempre se ve").into();
                    self.panel()
                } else {
                    self.save(c)
                }
            }
            Action::Forget(i) => {
                if i < c.menus.custom.len() {
                    c.menus.custom.remove(i);
                    self.replace(c)
                }
            }
            Action::Unignore(i) => {
                if i < c.media_ignore.len() {
                    c.media_ignore.remove(i);
                    self.save(c)
                }
            }
            Action::AddFolder => self.ask_file(crate::dialogs::Purpose::SkipFolder),
            Action::DropFolder(i) => {
                if i < c.search.skip_folders.len() {
                    c.search.skip_folders.remove(i);
                    self.save(c)
                }
            }
            Action::HearApp(i) => {
                if i < c.search.skip_apps.len() {
                    c.search.skip_apps.remove(i);
                    self.save(c)
                }
            }
            Action::ShowModule(m) => {
                let mut lists = modules::lists(&c, "");
                modules::flip(&mut lists, m);
                modules::store(&mut c, "", lists);
                self.save(c)
            }
            Action::Look(m, look) => {
                let usual = bar::look(&self.panel.factory, m) == look;
                options(&mut c, m).look = if usual { "" } else { look }.into();
                tidy(&mut c);
                self.save(c)
            }
            Action::OwnBar(id) => {
                if let Some(i) = c.screens.iter().position(|s| s.id == id) {
                    c.screens.remove(i);
                    self.replace(c)
                } else {
                    let [left, center, right] = modules::lists(&c, "");
                    c.screens.push(modules::Screen {
                        id,
                        left,
                        center,
                        right,
                    });
                    self.save(c)
                }
            }
            Action::EditBar => {
                // La barra de la pantalla en la que se lo pidió.
                let own = self.framed.then(|| self.window_spot().0);
                let main = crate::display(self.c.monitor).id;
                self.edit_bar(own.or(self.panel_screen).unwrap_or(main))
            }
            other => return self.dress(other),
        }
        None
    }
    /// Guarda el texto que se estaba escribiendo.
    pub fn commit_text(&mut self) {
        if let Some((field, text)) = self.panel.editing.take() {
            if field != panel::Field::Bar {
                return self.finish_field(field, &text);
            }
            let mut c = self.c.clone();
            c.bar_text = text.trim().into();
            let used = |lists: modules::Lists| {
                let mut ids = lists.into_iter().flatten();
                ids.any(|id| id == Module::Text.id())
            };
            // Escribirlo sin tener el módulo puesto no mostraría nada.
            if !c.bar_text.is_empty() && !used(modules::lists(&c, "")) {
                let mut lists = modules::lists(&c, "");
                modules::flip(&mut lists, Module::Text);
                modules::store(&mut c, "", lists)
            }
            if c != self.c {
                self.save(c)
            }
        }
    }
    fn move_row(&mut self, from: usize, to: usize) {
        let mut c = self.c.clone();
        menus::reorder(&mut c, self.edited_menu(), from, to);
        if c != self.c {
            self.save(c)
        }
    }
    /// Teclas de Personalización. Devuelve si la usó.
    pub fn settings_key(&mut self, msg: &MSG) -> bool {
        if !self.panel.page.writes() || self.panel.error.is_some() {
            return false;
        }
        let key = msg.wParam as u16;
        let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
        let editing = self.panel.editing.is_some();
        if msg.message == WM_SYSKEYDOWN {
            let delta = match key {
                VK_UP => -1,
                VK_DOWN => 1,
                _ => return false,
            };
            let focused = self.panel.keyboard.and_then(|i| self.panel.hits.get(i));
            let Some((_, Action::MenuRow(from))) = focused else {
                return false;
            };
            let (from, count) = (*from, menus::editable(self.edited_menu(), &self.c).len());
            let to = from as i32 + delta;
            if (0..count as i32).contains(&to) {
                self.move_row(from, to as usize);
                let row = Action::MenuRow(to as usize);
                self.panel.keyboard = self.panel.hits.iter().position(|h| h.1 == row);
                self.panel.reveal();
                self.panel()
            }
            return true;
        }
        match key {
            VK_Z if ctrl && !editing => self.travel(true),
            VK_Y if ctrl && !editing => self.travel(false),
            VK_V if ctrl && editing => {
                let text = crate::clips::paste(self.popup).unwrap_or_default();
                for ch in text.trim().chars().take(4096) {
                    self.panel.type_char(ch);
                }
                self.panel()
            }
            VK_ESCAPE if self.panel.moving.is_some() => self.drop_row(false),
            VK_ESCAPE if editing => {
                self.panel.editing = None;
                self.panel()
            }
            VK_ESCAPE if !self.panel.find.is_empty() => {
                self.panel.find.clear();
                self.panel.scroll = 0;
                self.panel()
            }
            VK_ESCAPE if self.panel.page == Page::Backgrounds => return self.back_to_list(),
            VK_ESCAPE if self.panel.view != View::Rows => {
                self.adjust(Action::Back);
            }
            VK_V if ctrl && editing => {
                let text = crate::clips::paste(self.popup).unwrap_or_default();
                // Una clave o una dirección se copian con renglones de más.
                for ch in text.trim().chars().filter(|c| !c.is_control()) {
                    if !self.panel.type_char(ch) {
                        break;
                    }
                }
                self.panel()
            }
            VK_RETURN if editing => self.commit_text(),
            VK_RETURN if self.panel.keyboard.is_none() && !self.panel.find.is_empty() => {
                if let Some(a) = self.panel.first() {
                    self.action(a)
                }
            }
            _ => return false,
        }
        true
    }
    /// Escribir en cualquier momento activa el buscador de ajustes.
    pub fn settings_char(&mut self, ch: char) {
        let page = match self.panel.page {
            Page::Settings => true,
            Page::Welcome => self.panel.welcome.step == 1,
            // Fondos no tiene buscador: solo se escribe en sus campos.
            Page::Backgrounds | Page::Spaces | Page::Weather => self.panel.editing.is_some(),
            _ => false,
        };
        if !page || self.panel.error.is_some() {
            return;
        }
        if self.panel.type_char(ch) {
            if matches!(self.panel.view, View::Clicks(_)) {
                self.panel.view = View::Rows
            }
            if let Some((panel::Field::Place, text)) = self.panel.editing.clone() {
                self.find_place(&text, false)
            }
            self.panel()
        }
    }
    /// El espacio escribe si ya hay un texto empezado; si no, pulsa el botón elegido.
    pub fn typing(&self) -> bool {
        (self.panel.page.writes() || self.panel.page == Page::Welcome)
            && (self.panel.editing.is_some() || !self.panel.find.is_empty())
    }
    pub fn drag_row(&mut self, at: (i32, i32)) {
        if self.panel.page == Page::Controls {
            return self.drag_tile_over(at);
        }
        let y = at.1;
        let Some((from, old)) = self.panel.moving else {
            return;
        };
        // Cerca del borde de la lista, seguir desplazando.
        let edge = self.panel.edge(y);
        if edge != 0 {
            self.panel.scroll_by(edge * 12)
        }
        let to = self.panel.drop_at(y).unwrap_or(old);
        if to != old || edge != 0 {
            self.panel.moving = Some((from, to));
            self.panel()
        }
    }
    pub fn drop_row(&mut self, keep: bool) {
        let Some((from, to)) = self.panel.moving.take() else {
            return;
        };
        unsafe {
            ReleaseCapture();
        }
        if self.panel.page == Page::Controls {
            self.drop_tile_at(from, if keep { to } else { from })
        } else if keep && from != to {
            self.move_row(from, to)
        } else {
            self.panel()
        }
    }
    /// Realce del panel bajo el puntero.
    pub fn hover_panel(&mut self, at: Option<(i32, i32)>, down: bool) {
        let list = at.is_some_and(|(_, y)| self.panel.hover_list(y));
        if self.panel.hover(at, down, motion::allowed(&self.c)) || list {
            self.panel();
            self.animate()
        }
    }
}
fn options(c: &mut Config, m: Module) -> &mut modules::Options {
    c.modules.entry(m.id().into()).or_default()
}
/// Una tabla vacía no se guarda: el módulo queda como viene de fábrica.
fn tidy(c: &mut Config) {
    c.modules.retain(|_, o| *o != modules::Options::default())
}
#[test]
fn module_choices_leave_no_trace() {
    use crate::panel::Button;
    let base = Config::factory();
    let mut c = base.clone();
    *Button::Wheel.field(options(&mut c, Module::Clock)) = "sistema.volumen.subir".into();
    options(&mut c, Module::Sound).look = "both".into();
    tidy(&mut c);
    let back = Config::parse(&toml::to_string(&c).unwrap()).unwrap();
    assert_eq!(back, c);
    assert_eq!(bar::look(&back, Module::Sound), "both");
    options(&mut c, Module::Sound).look.clear();
    Button::Wheel.field(options(&mut c, Module::Clock)).clear();
    tidy(&mut c);
    assert_eq!(c, base);
}
