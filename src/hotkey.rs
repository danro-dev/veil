use windows_sys::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

pub fn default_binding() -> String {
    "Ctrl+Alt+O".into()
}

pub fn parse(value: &str) -> Result<Option<(u32, u32)>, String> {
    let value = value.trim().to_ascii_uppercase();
    if value.is_empty() {
        return Ok(None);
    }
    let error = || "Atajo inválido. Ejemplo: Ctrl+Alt+O".to_owned();
    let mut parts = value.split('+').map(str::trim);
    let key = match parts.next_back().ok_or_else(error)? {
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
        let new_id = if self.id == 1 { 2 } else { 1 };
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
            "Atajo ocupado · usar la flor".into()
        } else if self.conflict {
            format!("Atajo ocupado · sigue {}", self.current)
        } else if self.id == 0 {
            "Sin atajo global".into()
        } else {
            self.current.clone()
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
    for invalid in ["A", "Shift+Z", "Win+Tab", "Alt+Alt+Q", "Ctrl+", "Alt+F12"] {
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
