use crate::{
    panel::{Action, Page},
    shell::{self, Entry, WindowId},
};
use std::{collections::HashSet, path::PathBuf};

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Scope {
    #[default]
    All,
    Windows,
    Apps,
    Commands,
}
pub const SCOPES: [(Scope, &str); 4] = [
    (Scope::All, "Todo"),
    (Scope::Windows, "Ventanas"),
    (Scope::Apps, "Aplicaciones"),
    (Scope::Commands, "Acciones"),
];

pub struct Row {
    pub title: String,
    pub detail: String,
    pub icon: String,
    pub action: Action,
    pub minimized: bool,
    pub monitor: Option<usize>,
}
impl Row {
    pub fn verb(&self) -> &str {
        match self.action {
            Action::Focus(_) => "Cambiar a",
            Action::Launch(_) => "Abrir",
            _ => "Acción",
        }
    }
}

#[derive(Default)]
pub struct Search {
    pub query: String,
    pub scope: Scope,
    pub rows: Vec<Row>,
    pub selected: Option<usize>,
    pub offset: usize,
    pub lost: bool,
    pub origin: Option<WindowId>,
    pub monitors: Vec<isize>,
    before_query: Option<Action>,
    links: Vec<(String, String)>,
}

pub fn catalog() -> Vec<(String, String)> {
    let mut paths = vec![];
    for root in ["APPDATA", "ProgramData"] {
        if let Some(dir) = std::env::var_os(root) {
            shell::links(
                &PathBuf::from(dir).join(r"Microsoft\Windows\Start Menu\Programs"),
                4,
                &mut paths,
            );
        }
    }
    paths
        .into_iter()
        .map(|p| {
            let s = p.to_string_lossy().into_owned();
            (shell::stem(&s), s)
        })
        .collect()
}

fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            _ => c,
        })
        .collect()
}
impl Search {
    pub fn open(&mut self, origin: Option<WindowId>, apps: &[Entry], scope: Scope) {
        let links = std::mem::take(&mut self.links);
        let monitors = std::mem::take(&mut self.monitors);
        *self = Self {
            origin,
            scope,
            links,
            monitors,
            ..Default::default()
        };
        self.rebuild(apps, true);
    }
    pub fn set_links(&mut self, links: Vec<(String, String)>) {
        self.links = links
    }
    pub fn filter(&mut self, scope: Scope, apps: &[Entry]) {
        self.before_query = None;
        self.scope = scope;
        self.rebuild(apps, true);
    }
    pub fn grid(&self) -> bool {
        self.query.is_empty() && matches!(self.scope, Scope::All | Scope::Windows)
    }
    pub fn current(&self) -> Option<Action> {
        self.rows.get(self.selected?).map(|r| r.action.clone())
    }
    pub fn select(&mut self, index: usize) {
        if self.rows.is_empty() {
            self.selected = None;
            self.offset = 0;
            return;
        }
        let i = index.min(self.rows.len() - 1);
        self.selected = Some(i);
        self.lost = false;
        self.offset = if self.grid() {
            i / 6 * 6
        } else {
            self.offset.min(i).max(i.saturating_sub(5))
        };
    }
    pub fn step(&mut self, delta: i32) {
        let i = self
            .selected
            .map_or(self.offset as i32, |i| i as i32 + delta);
        self.select(i.max(0) as usize)
    }
    pub fn edit(&mut self, ch: char, apps: &[Entry]) {
        if self.query.is_empty() {
            self.before_query = self.current()
        }
        if ch == '\u{8}' {
            self.query.pop();
        } else if !ch.is_control() && self.query.len() < 256 {
            self.query.push(ch)
        } else {
            return;
        }
        self.rebuild(apps, true);
        if self.query.is_empty() {
            if let Some(a) = self.before_query.take() {
                self.restore(&a)
            }
        }
    }
    fn restore(&mut self, action: &Action) {
        if let Some(i) = self.rows.iter().position(|r| r.action == *action) {
            self.select(i)
        } else {
            // Never let Enter target the row that inherited a closed window's position.
            self.selected = None;
            self.lost = true;
            self.offset = 0;
        }
    }
    pub fn rebuild(&mut self, apps: &[Entry], reset: bool) {
        let previous = self.current();
        let mut rows = vec![];
        let query = fold(&self.query);
        let matches = |name: &str| {
            let s = fold(name);
            query.split_whitespace().all(|w| s.contains(w))
        };
        if matches!(self.scope, Scope::All | Scope::Windows) {
            for app in apps {
                for w in &app.windows {
                    if !matches(&format!("{} {}", app.name, w.title)) {
                        continue;
                    }
                    let monitor = self
                        .monitors
                        .iter()
                        .position(|id| *id == w.monitor)
                        .map(|i| i + 1);
                    rows.push(Row {
                        title: w.title.clone(),
                        detail: app.name.clone(),
                        monitor,
                        icon: app.path.clone(),
                        action: Action::Focus(w.id),
                        minimized: w.minimized,
                    });
                }
            }
            rows.sort_by_key(|r| {
                (
                    Some(r.action.clone()) != self.origin.map(Action::Focus),
                    r.monitor,
                    r.minimized,
                )
            });
        }
        if !self.grid() && matches!(self.scope, Scope::All | Scope::Apps) {
            let mut seen = HashSet::new();
            let mut launch = vec![];
            let pinned = apps
                .iter()
                .filter(|app| app.pinned)
                .map(|a| (&a.name, &a.path));
            for (name, path) in pinned.chain(self.links.iter().map(|(n, p)| (n, p))) {
                if !matches(name) || !seen.insert(path.to_lowercase()) {
                    continue;
                }
                let folder = std::path::Path::new(path)
                    .parent()
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Aplicación".into());
                launch.push(Row {
                    title: name.clone(),
                    monitor: None,
                    detail: if folder == "TaskBar" {
                        "Anclada".into()
                    } else {
                        folder
                    },
                    icon: path.clone(),
                    action: Action::Launch(path.clone()),
                    minimized: false,
                });
            }
            launch.sort_by_cached_key(|row| {
                let s = fold(&row.title);
                (!s.starts_with(&query), s)
            });
            rows.extend(launch);
        }
        if !self.grid() && matches!(self.scope, Scope::All | Scope::Commands) {
            for (label, action) in [
                ("Ajustes de VEIL", Action::Page(Page::Settings)),
                ("Bandeja y menús de aplicaciones", Action::Page(Page::Tray)),
                ("Calendario", Action::Page(Page::Calendar)),
                ("Sistema y escritorio", Action::Page(Page::System)),
                ("Centro de controles", Action::Page(Page::Controls)),
                ("Internet y redes Wi-Fi", Action::Page(Page::Network)),
                ("Accesos rápidos", Action::Page(Page::Sidebar)),
                ("Editar configuración", Action::Edit),
                ("Mostrar u ocultar barra superior", Action::Set("bar")),
                ("Agrupar o separar ventanas del dock", Action::Set("group")),
                ("Alternar tamaño táctil del dock", Action::Set("touch")),
                ("Dispositivos USB", Action::Launch("ms-settings:usb".into())),
                (
                    "Privacidad del micrófono",
                    Action::Launch("ms-settings:privacy-microphone".into()),
                ),
                (
                    "Permisos de ubicación",
                    Action::Launch("ms-settings:privacy-location".into()),
                ),
                (
                    "Modo avión",
                    Action::Launch("ms-settings:network-airplanemode".into()),
                ),
                (
                    "Preferencias de lápiz",
                    Action::Launch("ms-settings:pen".into()),
                ),
                (
                    "No molestar y notificaciones",
                    Action::Launch("ms-settings:notifications".into()),
                ),
                (
                    "Reservar espacio para la barra superior",
                    Action::Set("reserve"),
                ),
                (
                    "Barra superior en todas las pantallas",
                    Action::Set("displays"),
                ),
                ("Cambiar alineación del dock", Action::Set("align")),
                ("Mostrar u ocultar segundos", Action::Set("seconds")),
                ("Mostrar u ocultar acceso a Widgets", Action::Set("widgets")),
                ("Alternar modo oscuro", Action::Set("dark")),
                ("Activar o desactivar autoocultamiento", Action::Set("hide")),
                ("Silenciar o activar sonido", Action::Media(173)),
                ("Pausar o reanudar reproducción", Action::Media(179)),
            ]
            .into_iter()
            .chain(crate::system::LINKS.map(|(label, key)| (label, Action::System(key))))
            {
                if matches(label) {
                    rows.push(Row {
                        title: label.into(),
                        detail: "VEIL".into(),
                        icon: String::new(),
                        action,
                        minimized: false,
                        monitor: None,
                    })
                }
            }
        }
        self.rows = rows;
        if reset {
            self.offset = 0;
            self.lost = false;
            self.select(0);
        } else if let Some(a) = previous {
            self.restore(&a)
        } else if !self.lost {
            self.select(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::Window;
    fn chrome() -> Entry {
        Entry {
            name: "Chrome".into(),
            path: "Chrome.lnk".into(),
            pinned: true,
            windows: [1, 2]
                .map(|hwnd| Window {
                    id: WindowId {
                        hwnd,
                        pid: 11,
                        thread: 2,
                    },
                    title: format!("Documento {hwnd}"),
                    monitor: 1,
                    minimized: false,
                })
                .to_vec(),
            ..Default::default()
        }
    }
    #[test]
    fn search_then_return() {
        let apps = [chrome()];
        let mut s = Search::default();
        s.open(None, &apps, Scope::All);
        s.step(1);
        let prior = s.current();
        for c in "chrome".chars() {
            s.edit(c, &apps)
        }
        assert_eq!(s.rows.len(), 3);
        assert_eq!(
            s.rows.iter().map(Row::verb).collect::<Vec<_>>(),
            ["Cambiar a", "Cambiar a", "Abrir"]
        );
        for _ in 0..6 {
            s.edit('\u{8}', &apps)
        }
        assert_eq!(s.current(), prior);
    }
    #[test]
    fn closing_or_reusing_handle_never_selects_another_row() {
        let mut apps = [chrome()];
        let mut s = Search::default();
        s.open(None, &apps, Scope::All);
        let initial = s.current();
        apps[0].windows.reverse();
        s.rebuild(&apps, false);
        assert_eq!(s.current(), initial);
        apps[0].windows[1].id.pid = 42;
        s.rebuild(&apps, false);
        assert!(s.lost && s.current().is_none());
        s.rebuild(&apps, false);
        assert!(s.current().is_none());
        s.step(1);
        assert!(s.current().is_some());
        apps[0].windows.remove(0);
        s.rebuild(&apps, false);
        assert!(s.lost && s.current().is_none());
    }
    #[test]
    fn commands_and_no_match() {
        let mut s = Search::default();
        s.open(None, &[], Scope::All);
        for c in "configuracion".chars() {
            s.edit(c, &[])
        }
        assert_eq!(s.current(), Some(Action::Edit));
        s.edit('z', &[]);
        assert_eq!(s.current(), None);
    }

    #[test]
    fn filter_and_page_selection() {
        let apps = [chrome()];
        let mut s = Search::default();
        s.set_links(
            (0..10)
                .map(|i| ("Chrome".into(), format!("ruta{i}.lnk")))
                .collect(),
        );
        s.open(None, &apps, Scope::All);
        s.edit('c', &apps);
        s.filter(Scope::Apps, &apps);
        s.edit('\u{8}', &apps);
        assert!(!s.lost);
        assert_eq!(s.rows.len(), 11);
        s.step(8);
        let selected = s.current();
        assert!(s.offset > 0);
        s.rebuild(&apps, false);
        assert_eq!(s.current(), selected);
    }
}
