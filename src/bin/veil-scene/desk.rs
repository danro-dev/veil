//! Dónde se apoya la ventana de una escena: debajo de los iconos, al fondo o encima de todo.
use windows::{
    core::{w, BOOL, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::MapWindowPoints,
        System::Variant::VARIANT,
        UI::{
            Accessibility::{AccessibleObjectFromPoint, ROLE_SYSTEM_LISTITEM},
            WindowsAndMessaging::*,
        },
    },
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse as keys;

/// Está en otra parte de Windows, que VEIL no compila.
pub const WM_MOUSELEAVE: u32 = 0x02a3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Hija del escritorio, justo debajo de los iconos. Windows no lo ofrece oficialmente.
    Icons,
    /// Al fondo del orden, tapando los iconos.
    Bottom,
    /// Ventana común, para mirar una escena.
    Window,
    /// Encima de todo.
    Over,
    /// Justo debajo de esta ventana de VEIL, que dibuja encima.
    Under(isize),
}
impl Place {
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "icons" => Self::Icons,
            "bottom" => Self::Bottom,
            "window" => Self::Window,
            "over" => Self::Over,
            _ => Self::Under(text.strip_prefix("under:")?.parse().ok()?),
        })
    }
}
pub fn class(h: HWND) -> String {
    let mut text = [0; 64];
    let n = unsafe { GetClassNameW(h, &mut text) };
    String::from_utf16_lossy(&text[..n.max(0) as usize])
}
unsafe fn child(parent: HWND, after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
    FindWindowExW(Some(parent), after, class, None)
        .ok()
        .filter(|h| !h.is_invalid())
}
/// Ventana que hace de escritorio y, si comparte el lugar con los iconos, después de cuál ir.
fn slot() -> Option<(HWND, Option<HWND>)> {
    unsafe {
        let desk = FindWindowW(w!("Progman"), None).ok()?;
        // Desde las compilaciones 24H2 los iconos cuelgan de Progman y el fondo va detrás.
        if let Some(icons) = child(desk, None, w!("SHELLDLL_DefView")) {
            if child(desk, None, w!("WorkerW")).is_some() {
                return Some((desk, Some(icons)));
            }
        }
        // Antes: pedirle al escritorio que separe los iconos del fondo.
        let mut answer = 0;
        SendMessageTimeoutW(
            desk,
            0x052c,
            WPARAM(0xd),
            LPARAM(1),
            SMTO_NORMAL,
            1000,
            Some(&mut answer),
        );
        if let Some(icons) = child(desk, None, w!("SHELLDLL_DefView")) {
            return Some((desk, Some(icons)));
        }
        unsafe extern "system" fn look(h: HWND, out: LPARAM) -> BOOL {
            if child(h, None, w!("SHELLDLL_DefView")).is_none() {
                return true.into();
            }
            // El fondo es el WorkerW que sigue al de los iconos.
            if let Ok(back) = FindWindowExW(None, Some(h), w!("WorkerW"), None) {
                *(out.0 as *mut HWND) = back
            }
            false.into()
        }
        let mut back = HWND::default();
        let _ = EnumWindows(Some(look), LPARAM(&mut back as *mut HWND as isize));
        (!back.is_invalid()).then_some((back, None))
    }
}
/// Coloca la ventana. Devuelve si quedó donde se pidió.
pub fn put(h: HWND, place: Place, [x, y, w, height]: [i32; 4]) -> bool {
    unsafe {
        let show = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let at = |after: Option<HWND>, x, y| SetWindowPos(h, after, x, y, w, height, show).is_ok();
        match place {
            Place::Icons => {
                let Some((parent, after)) = slot() else {
                    return false;
                };
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
                let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
                let style = style & !WS_POPUP.0 | WS_CHILD.0;
                SetWindowLongPtrW(h, GWL_STYLE, style as isize);
                if SetParent(h, Some(parent)).is_err() {
                    return false;
                }
                let mut corner = [POINT { x, y }];
                MapWindowPoints(None, Some(parent), &mut corner);
                at(after.or(Some(HWND_TOP)), corner[0].x, corner[0].y)
            }
            Place::Bottom => at(Some(HWND_BOTTOM), x, y),
            Place::Window => at(None, x, y),
            Place::Over => at(Some(HWND_TOPMOST), x, y),
            Place::Under(above) => at(Some(HWND(above as *mut _)), x, y),
        }
    }
}
/// En un `WM_WINDOWPOSCHANGING`: ninguna ventana la levanta, vive al fondo.
///
/// # Safety
/// `l` tiene que ser el de ese mensaje.
pub unsafe fn pin(place: Place, l: LPARAM) {
    let after = match place {
        Place::Bottom => HWND_BOTTOM,
        Place::Under(above) => HWND(above as *mut _),
        _ => return,
    };
    (*(l.0 as *mut WINDOWPOS)).hwndInsertAfter = after
}
/// Si bajo este punto está el escritorio, o la escena, y no otra cosa. Se mira también la de más afuera:
/// muchos programas tienen listas de la misma clase que la de los iconos, y otros cuelgan lo suyo del
/// escritorio.
pub fn bare(p: POINT, own: impl Fn(HWND) -> bool) -> bool {
    let (at, root) = unsafe {
        let at = WindowFromPoint(p);
        (at, GetAncestor(at, GA_ROOT))
    };
    own(root)
        || matches!(class(root).as_str(), "WorkerW" | "Progman")
            && matches!(
                class(at).as_str(),
                "SysListView32" | "SHELLDLL_DefView" | "WorkerW" | "Progman" | "VeilScene"
            )
}
/// Si en este punto del escritorio hay un icono. Lo contesta la lista de iconos por accesibilidad, sin
/// entrar en la memoria de Explorer. Cuesta más que mirar la ventana: solo se pregunta al hacer clic.
pub fn icon(p: POINT) -> bool {
    if class(unsafe { WindowFromPoint(p) }) != "SysListView32" {
        return false;
    }
    let (mut list, mut child) = (None, VARIANT::default());
    unsafe {
        let found = AccessibleObjectFromPoint(p, &mut list, &mut child).is_ok();
        let role = list
            .filter(|_| found)
            .and_then(|l| l.get_accRole(&child).ok());
        role.and_then(|r| i32::try_from(&r).ok()) == Some(ROLE_SYSTEM_LISTITEM as i32)
    }
}
/// Un clic le daría el teclado al navegador: lo que la persona escriba después iría a la página. Una
/// ventana desactivada no lo puede tomar, y el ratón no lo necesita porque llega por otro lado.
pub fn mute(h: HWND) {
    unsafe extern "system" fn off(child: HWND, _: LPARAM) -> BOOL {
        keys::EnableWindow(child.0.cast(), 0);
        true.into()
    }
    unsafe {
        let _ = EnumChildWindows(Some(h), Some(off), LPARAM(0));
    }
}
pub fn control() -> bool {
    unsafe { keys::GetAsyncKeyState(i32::from(keys::VK_CONTROL)) < 0 }
}
/// Un punto de la pantalla, contado desde la esquina de la ventana.
pub fn within(h: HWND, p: POINT) -> POINT {
    let mut at = [p];
    unsafe {
        MapWindowPoints(None, Some(h), &mut at);
    }
    at[0]
}
/// Pide el aviso de que el puntero salió y, con un botón apretado, también lo que pase afuera.
pub fn follow(h: HWND, held: bool) {
    unsafe {
        let mut track = keys::TRACKMOUSEEVENT {
            cbSize: size_of::<keys::TRACKMOUSEEVENT>() as u32,
            dwFlags: keys::TME_LEAVE,
            hwndTrack: h.0.cast(),
            dwHoverTime: 0,
        };
        keys::TrackMouseEvent(&mut track);
        if held {
            keys::SetCapture(h.0.cast());
        } else if keys::GetCapture() == h.0.cast() {
            keys::ReleaseCapture();
        }
    }
}
