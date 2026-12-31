use windows_sys::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

pub fn default_binding() -> String {
    "Ctrl+Alt+O".into()
}

pub fn parse(value: &str) -> Result<Option<(u32, u32)>, String> {
    let value = value.trim().to_uppercase();
    if value.is_empty() {
        return Ok(None);
    }
    let error = || tr!("Atajo inválido. Ejemplo: Ctrl+Alt+O").to_owned();
    let mut parts = value.split('+').map(str::trim);
    let key = match parts.next_back().ok_or_else(error)? {
        s if s.starts_with('F') && s[1..].parse::<u16>().is_ok_and(|v| (1..=24).contains(&v)) => {
            u32::from(VK_F1 + s[1..].parse::<u16>().unwrap() - 1)
        }
        "IZQUIERDA" | "LEFT" => VK_LEFT.into(),
        "DERECHA" | "RIGHT" => VK_RIGHT.into(),
        "ARRIBA" | "UP" => VK_UP.into(),
        "ABAJO" | "DOWN" => VK_DOWN.into(),
        "/" => VK_OEM_2.into(),
        "," => VK_OEM_COMMA.into(),
        "." => VK_OEM_PERIOD.into(),
        "-" => VK_OEM_MINUS.into(),
        "MÁS" | "MAS" | "PLUS" => VK_OEM_PLUS.into(),
        "SPACE" | "ESPACIO" => u32::from(VK_SPACE),
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => u32::from(s.as_bytes()[0]),
        _ => return Err(error()),
    };
    let mut flags = 0;
    for part in parts {
        let flag = match part {
            "CTRL" => MOD_CONTROL,
            "ALT" => MOD_ALT,
            "SHIFT" => MOD_SHIFT,
            _ => return Err(error()),
        };
        if flags & flag != 0 {
            return Err(error());
        }
        flags |= flag;
    }
    if flags & (MOD_CONTROL | MOD_ALT) == 0 {
        return Err(error());
    }
    Ok(Some((flags | MOD_NOREPEAT, key)))
}

#[derive(Default)]
pub struct Binding {
    base: i32,
    owner: HWND,
    id: i32,
    current: String,
    pub conflict: bool,
}
impl Binding {
    pub fn update(&mut self, owner: HWND, value: &str) {
        self.conflict = false;
        let next = parse(value);
        if parse(&self.current) == next {
            return;
        }
        let new_id = self.base + if self.id == self.base + 1 { 2 } else { 1 };
        // Register before releasing the old binding. A conflict must not lock the user out.
        if let Ok(Some((flags, key))) = next {
            if unsafe { RegisterHotKey(owner, new_id, flags, key) } == 0 {
                self.conflict = true;
                return;
            }
        } else if next.is_err() {
            self.conflict = true;
            return;
        }
        self.release();
        self.owner = owner;
        self.current = value.trim().into();
        self.id = if self.current.is_empty() { 0 } else { new_id };
    }
    pub fn matches(&self, id: usize) -> bool {
        self.id != 0 && self.id as usize == id
    }
    pub fn label(&self) -> String {
        if self.conflict && self.id == 0 {
            tr!("Atajo ocupado · usar el logo").into()
        } else if self.conflict {
            say!(
                "Atajo ocupado · sigue {}",
                "Shortcut taken · {} still works",
                shown(&self.current)
            )
        } else if self.id == 0 {
            tr!("Sin atajo global").into()
        } else {
            say!("Buscar · {}", "Search · {}", shown(&self.current))
        }
    }
    fn release(&self) {
        if self.id != 0 {
            unsafe {
                UnregisterHotKey(self.owner, self.id);
            }
        }
    }
}
impl Drop for Binding {
    fn drop(&mut self) {
        self.release()
    }
}

#[test]
fn bindings() {
    assert_eq!(parse(" ctrl + alt + o "), parse(&default_binding()));
    assert_eq!(parse("Ctrl+Alt+Espacio"), parse("Ctrl+Alt+Space"));
    assert!(parse("").unwrap().is_none());
    for invalid in ["A", "Shift+Z", "Win+Tab", "Alt+Alt+Q", "Ctrl+", "Alt+F25"] {
        assert!(parse(invalid).is_err());
    }
}

#[test]
fn register_and_keep_previous_on_conflict() {
    // Use thread-owned shortcuts only during this test. Never synthesize keyboard input.
    let mut blocked = Binding::default();
    let owner = std::ptr::null_mut();
    let (ready, registered) = std::sync::mpsc::channel();
    let (release, done) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        let mut other = Binding::default();
        other.update(std::ptr::null_mut(), "Ctrl+Alt+Shift+8");
        ready.send(!other.conflict).unwrap();
        let _ = done.recv();
    });
    assert!(registered.recv().unwrap());
    blocked.update(owner, "Ctrl+Alt+Shift+9");
    assert!(!blocked.conflict);
    blocked.update(owner, "Ctrl+Alt+Shift+8");
    assert!(blocked.conflict && blocked.matches(1));
    assert_eq!(blocked.current, "Ctrl+Alt+Shift+9");
    release.send(()).unwrap();
    holder.join().unwrap();
    blocked.update(owner, "Ctrl+Alt+Shift+8");
    assert!(!blocked.conflict && blocked.matches(2));
}
pub type Map = std::collections::BTreeMap<String, String>;
pub fn defaults() -> Map {
    [
        ("vista.general".into(), default_binding()),
        ("veil.atajos".into(), "Ctrl+Alt+/".into()),
        (ENTER.into(), "Ctrl+Alt+F6".into()),
        (ISLAND.into(), "Ctrl+Alt+I".into()),
        (SPEAK.into(), "Ctrl+Alt+H".into()),
    ]
    .into()
}
/// Entrar en la barra y el dock con el teclado.
pub const ENTER: &str = "veil.entrar";
/// Abrir la isla.
pub const ISLAND: &str = "isla.abrir";
/// Hablarle al asistente.
pub const SPEAK: &str = "asistente.hablar";
/// No existían desde el principio. Se agregan una vez, si la persona no usa la combinación en otra
/// cosa; quien las quita deja la clave vacía.
pub fn renew(map: &mut Map) {
    for id in [ENTER, ISLAND, SPEAK] {
        let own = &defaults()[id];
        let taken = |v: &String| parse(v).is_ok_and(|v| Ok(v) == parse(own));
        if !map.contains_key(id) && !map.values().any(taken) {
            map.insert(id.into(), own.clone());
        }
    }
}
pub fn validate(map: &Map) -> Result<(), String> {
    let catalog = crate::catalog::all();
    let mut used = std::collections::HashSet::new();
    for (id, value) in map {
        if !catalog.iter().any(|item| item.id == id) {
            return Err(say!(
                "Acción de atajo desconocida: {id}",
                "Unknown shortcut action: {id}"
            ));
        }
        if let Some(combo) = parse(value)? {
            if !used.insert(combo) {
                return Err(say!(
                    "Atajo repetido: {value}",
                    "Repeated shortcut: {value}"
                ));
            }
        }
    }
    Ok(())
}
#[derive(Default)]
pub struct Bindings {
    rows: Vec<(String, Binding)>,
    pub conflict: bool,
}
impl Bindings {
    pub fn update(&mut self, owner: HWND, map: &Map) {
        for (id, key) in &mut self.rows {
            if !map.contains_key(id) {
                key.update(owner, "")
            }
        }
        self.conflict = false;
        for (id, value) in map {
            let i = self
                .rows
                .iter()
                .position(|(name, _)| name == id)
                .unwrap_or_else(|| {
                    let n = self.rows.len();
                    self.rows.push((
                        id.clone(),
                        Binding {
                            base: n as i32 * 2,
                            owner: std::ptr::null_mut(),
                            id: 0,
                            current: String::new(),
                            conflict: false,
                        },
                    ));
                    n
                });
            let key = &mut self.rows[i].1;
            key.update(owner, value);
            self.conflict |= key.conflict;
        }
    }
    /// Las acciones cuya combinación ya usa otro programa.
    pub fn taken(&self) -> impl Iterator<Item = &str> {
        self.rows
            .iter()
            .filter(|(_, key)| key.conflict)
            .map(|(id, _)| id.as_str())
    }
    pub fn active(&self) -> Map {
        self.rows
            .iter()
            .filter(|(_, key)| key.id != 0)
            .map(|(id, key)| (id.clone(), key.current.clone()))
            .collect()
    }
    pub fn action(&self, id: usize) -> Option<crate::Action> {
        let (name, _) = self.rows.iter().find(|(_, key)| key.matches(id))?;
        crate::catalog::all()
            .into_iter()
            .find(|item| item.id == name)
            .map(|item| item.action)
    }
    pub fn label(&self) -> String {
        if self.conflict {
            return tr!("Atajo ocupado · revisá Atajos").into();
        }
        self.rows
            .iter()
            .find(|(id, _)| id == "vista.general")
            .map_or_else(|| tr!("Sin atajo global").into(), |(_, b)| b.label())
    }
}
/// Un atajo guardado, con el nombre de su tecla en el idioma elegido.
pub fn shown(value: &str) -> String {
    let (before, key) = value.rsplit_once('+').unwrap_or(("", value));
    let name = match key.trim().to_uppercase().as_str() {
        "SPACE" | "ESPACIO" => tr!("Espacio"),
        "LEFT" | "IZQUIERDA" => tr!("Izquierda"),
        "RIGHT" | "DERECHA" => tr!("Derecha"),
        "UP" | "ARRIBA" => tr!("Arriba"),
        "DOWN" | "ABAJO" => tr!("Abajo"),
        "PLUS" | "MAS" | "MÁS" => tr!("Más"),
        _ => return value.into(),
    };
    if before.is_empty() {
        name.into()
    } else {
        format!("{before}+{name}")
    }
}
pub fn capture(key: u16) -> Option<String> {
    let down = |k| unsafe { GetKeyState(i32::from(k)) < 0 };
    if down(VK_LWIN) || down(VK_RWIN) {
        return None;
    }
    let mut parts = String::new();
    for (vk, name) in [
        (VK_CONTROL, "Ctrl+"),
        (VK_MENU, "Alt+"),
        (VK_SHIFT, "Shift+"),
    ] {
        if down(vk) {
            parts.push_str(name)
        }
    }
    let name = match key {
        VK_F1..=VK_F24 => format!("F{}", key - VK_F1 + 1),
        48..=57 | 65..=90 => (key as u8 as char).to_string(),
        VK_SPACE => tr!("Espacio").into(),
        VK_LEFT => tr!("Izquierda").into(),
        VK_RIGHT => tr!("Derecha").into(),
        VK_UP => tr!("Arriba").into(),
        VK_DOWN => tr!("Abajo").into(),
        VK_OEM_PLUS => tr!("Más").into(),
        VK_OEM_MINUS => "-".into(),
        VK_OEM_PERIOD => ".".into(),
        VK_OEM_COMMA => ",".into(),
        VK_OEM_2 => "/".into(),
        _ => return None,
    };
    parts.push_str(&name);
    parse(&parts).ok().map(|_| parts)
}
#[test]
fn multiple() {
    let mut map = defaults();
    assert!(validate(&map).is_ok());
    map.insert("veil.atajos".into(), "Alt+Ctrl+O".into());
    assert!(validate(&map).is_err());
    for v in [
        "Ctrl+F1",
        "Alt+F24",
        "Alt+F12",
        "Alt+Izquierda",
        "Ctrl+Alt+/",
        "Ctrl+Más",
    ] {
        assert!(parse(v).is_ok(), "{v}")
    }
    // En los dos idiomas se lee y se guarda igual.
    crate::lang::set("en");
    for (saved, now) in [
        ("Alt+Izquierda", "Alt+Left"),
        ("Ctrl+Alt+Space", "Ctrl+Alt+Space"),
        ("Ctrl+Alt+O", "Ctrl+Alt+O"),
        ("Ctrl+Más", "Ctrl+Plus"),
        ("", ""),
    ] {
        assert_eq!(shown(saved), now);
        assert_eq!(parse(&shown(saved)), parse(saved), "{saved}");
        crate::lang::set("es");
        assert_eq!(parse(&shown(saved)), parse(saved), "{saved}");
        crate::lang::set("en");
    }
    crate::lang::set("es");
    let owner = std::ptr::null_mut();
    let mut bindings = Bindings::default();
    let mut map = Map::from([
        ("vista.general".into(), "Ctrl+Alt+Shift+4".into()),
        ("veil.atajos".into(), "Ctrl+Alt+Shift+5".into()),
    ]);
    bindings.update(owner, &map);
    assert_eq!(bindings.active(), map);
    assert!(bindings.action(1).is_some() && bindings.action(3).is_some());
    let old = map.remove("vista.general").unwrap();
    bindings.update(owner, &map);
    assert_eq!(bindings.active(), map);
    map.insert("vista.general".into(), old);
    bindings.update(owner, &map);
    assert_eq!(bindings.active(), map)
}
