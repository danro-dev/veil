//! Lo que ven el Narrador y otros lectores: cada ventana de VEIL como una lista de controles con
//! nombre, tipo, estado y lugar. El hilo de ventanas publica una copia de lo que dibujó; los
//! lectores preguntan desde otros hilos y sus pedidos vuelven por la cola de mensajes. Así nadie
//! espera a nadie.
use std::{
    collections::HashMap,
    fmt::Write,
    hash::{Hash, Hasher},
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
        mpsc::{channel, Sender},
        Arc, Condvar, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{implement, Error, IUnknown, Interface, Result, BOOL, BSTR, HRESULT, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::{
            Com::{CoInitializeEx, COINIT_MULTITHREADED, SAFEARRAY},
            Ole::{SafeArrayCreateVector, SafeArrayPutElement},
            Variant::{VARIANT, VT_I4},
        },
        UI::Accessibility::*,
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IsWindowVisible, KillTimer, PostMessageW, SetTimer, WM_APP, WM_GETOBJECT,
};

/// Un lector pidió algo: hay que publicar o cumplir pedidos.
pub const ASKED: u32 = WM_APP + 15;
/// Temporizador que publica lo que se volvió a dibujar.
pub const TICK: usize = 27;
pub const PANEL: u32 = 1;
pub const BAR: u32 = 2;
pub const DOCK: u32 = 4;
pub const MENU: u32 = 8;
pub const VIEW: u32 = 16;
pub const EDITOR: u32 = 32;
pub const DESK: u32 = 64;
pub const ISLAND: u32 = 128;
pub const ALL: u32 = 255;
/// Lo máximo que espera un lector a que VEIL publique por primera vez.
const PATIENCE: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Button,
    Check,
    Radio,
    Slider,
    Edit,
    Item,
    Tab,
    MenuItem,
    Text,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Plain,
    Toggle(bool),
    Chosen(bool),
    /// Valor, mínimo, máximo y paso.
    Range([f64; 4]),
    Text(String),
    /// Abre algo, y si ya está abierto.
    Open(bool),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    id: i32,
    pub name: String,
    pub help: String,
    pub kind: Kind,
    pub state: State,
    /// En píxeles de la pantalla.
    pub area: [i32; 4],
    pub focus: bool,
    /// Se puede llegar con el teclado.
    pub stop: bool,
    pub off: bool,
    /// Está en la lista pero fuera de la parte visible.
    pub away: bool,
    /// Con qué lo reconoce quien lo publicó.
    pub source: usize,
}
impl Node {
    pub fn new(kind: Kind, name: impl Into<String>, area: [i32; 4], source: usize) -> Self {
        Self {
            kind,
            name: name.into(),
            area,
            source,
            stop: kind != Kind::Text,
            ..Default::default()
        }
    }
}
/// Una ventana de VEIL.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub name: String,
    pub menu: bool,
    pub nodes: Vec<Node>,
    seen: HashMap<i32, i32>,
}
impl Surface {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }
    pub fn find(self, id: i32) -> Option<Node> {
        self.nodes.into_iter().find(|n| n.id == id)
    }
    /// `what` identifica al control aunque cambie de lugar o de nombre.
    pub fn add(&mut self, what: impl Hash, mut node: Node) {
        // Un módulo sin nada que mostrar sigue estando, pero no se ve.
        node.away |= node.area[2] <= 0 || node.area[3] <= 0;
        let mut hash = std::hash::DefaultHasher::new();
        what.hash(&mut hash);
        let base = (hash.finish() & 0x7fff_ffff) as i32;
        let times = self.seen.entry(base).or_default();
        node.id = base.wrapping_add(*times * 7919) & 0x7fff_ffff;
        *times += 1;
        self.nodes.push(node)
    }
}
/// Hash de cualquier cosa que se pueda describir, sin guardar el texto.
pub fn mark(what: &impl std::fmt::Debug) -> u64 {
    struct Feed(std::hash::DefaultHasher);
    impl Write for Feed {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.write(s.as_bytes());
            Ok(())
        }
    }
    let mut feed = Feed(std::hash::DefaultHasher::new());
    let _ = write!(feed, "{what:?}");
    feed.0.finish()
}
/// Lo que pidió un lector.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Press,
    Set(f64),
    Write(String),
    /// Abrir o cerrar.
    Open(bool),
    Focus,
}
#[derive(Clone, Debug)]
pub struct Order {
    pub hwnd: isize,
    pub id: i32,
    pub what: Do,
}
static LIVE: AtomicBool = AtomicBool::new(false);
static OWNER_WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Hilo de ventanas: nunca espera.
static OWNER: AtomicU32 = AtomicU32::new(0);
static READY: Condvar = Condvar::new();
static ORDERS: Mutex<Vec<Order>> = Mutex::new(vec![]);
static DIRTY: AtomicU32 = AtomicU32::new(0);
/// Ventanas con controles propios. Del resto se encarga Windows.
static OWN: Mutex<Vec<isize>> = Mutex::new(vec![]);
static LAST: Mutex<(isize, i32)> = Mutex::new((0, 0));
fn surfaces() -> &'static Mutex<HashMap<isize, Arc<Surface>>> {
    static ALL: OnceLock<Mutex<HashMap<isize, Arc<Surface>>>> = OnceLock::new();
    ALL.get_or_init(Default::default)
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
/// Alguien está leyendo la pantalla. Hasta entonces no se publica nada.
pub fn live() -> bool {
    LIVE.load(Ordering::Relaxed)
}
pub fn start(dock: isize) {
    OWNER_WINDOW.store(dock, Ordering::Relaxed);
    let id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    OWNER.store(id, Ordering::Relaxed)
}
pub fn own(hwnd: isize) {
    lock(&OWN).push(hwnd)
}
/// Algo se volvió a dibujar. Se publica junto con lo demás en unos milisegundos.
pub fn touch(what: u32) {
    if live() && DIRTY.fetch_or(what, Ordering::Relaxed) == 0 {
        unsafe {
            SetTimer(OWNER_WINDOW.load(Ordering::Relaxed) as _, TICK, 30, None);
        }
    }
}
pub fn dirty() -> u32 {
    unsafe {
        KillTimer(OWNER_WINDOW.load(Ordering::Relaxed) as _, TICK);
    }
    DIRTY.swap(0, Ordering::Relaxed)
}
fn wake() {
    unsafe {
        PostMessageW(OWNER_WINDOW.load(Ordering::Relaxed) as _, ASKED, 0, 0);
    }
}
fn here() -> bool {
    let id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    OWNER.load(Ordering::Relaxed) == id
}
/// La copia más nueva de una ventana. La primera vez espera a que se publique.
fn surface(hwnd: isize) -> Option<Arc<Surface>> {
    let start = Instant::now();
    let mut all = lock(surfaces());
    loop {
        if let Some(s) = all.get(&hwnd) {
            return Some(s.clone());
        }
        let left = PATIENCE.checked_sub(start.elapsed())?;
        if here() || unsafe { IsWindowVisible(hwnd as _) } == 0 {
            return None;
        }
        all = match READY.wait_timeout(all, left) {
            Ok(v) => v.0,
            Err(e) => e.into_inner().0,
        }
    }
}
/// La ventana se ocultó.
pub fn forget(hwnd: isize) {
    lock(surfaces()).remove(&hwnd);
    let mut last = lock(&LAST);
    if last.0 == hwnd {
        *last = (0, 0)
    }
}
/// La ventana ya no existe.
pub fn gone_window(hwnd: isize) {
    forget(hwnd);
    lock(&OWN).retain(|h| *h != hwnd);
    if live() {
        unsafe {
            UiaReturnRawElementProvider(HWND(hwnd as _), WPARAM(0), LPARAM(0), None);
        }
    }
}
pub fn orders() -> Vec<Order> {
    std::mem::take(&mut *lock(&ORDERS))
}
/// Dónde está ahora un control publicado.
pub fn find(hwnd: isize, id: i32) -> Option<Node> {
    let all = lock(surfaces());
    let s = all.get(&hwnd)?;
    s.nodes.iter().find(|n| n.id == id).cloned()
}
enum Event {
    Focus(isize, i32),
    Value(isize, i32, UIA_PROPERTY_ID, VARIANT),
    Children(isize),
    Say(isize, String),
}
// Los valores que viajan son números, lógicos y textos propios.
unsafe impl Send for Event {}
/// Los avisos salen de un hilo aparte: algunos lectores tardan en atenderlos.
fn tell(e: Event) {
    static LINE: OnceLock<Mutex<Sender<Event>>> = OnceLock::new();
    let line = LINE.get_or_init(|| {
        let (send, all) = channel::<Event>();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            for e in all {
                let _ = raise(e);
            }
        });
        Mutex::new(send)
    });
    let _ = lock(line).send(e);
}
fn raise(e: Event) -> Result<()> {
    unsafe {
        match e {
            Event::Focus(hwnd, id) => {
                UiaRaiseAutomationEvent(&part(hwnd, id), UIA_AutomationFocusChangedEventId)
            }
            Event::Value(hwnd, id, what, new) => UiaRaiseAutomationPropertyChangedEvent(
                &part(hwnd, id),
                what,
                &VARIANT::default(),
                &new,
            ),
            Event::Children(hwnd) => {
                let mut id = [UiaAppendRuntimeId as i32, 0];
                UiaRaiseStructureChangedEvent(
                    &root(hwnd),
                    StructureChangeType_ChildrenInvalidated,
                    id.as_mut_ptr(),
                    2,
                )
            }
            Event::Say(hwnd, text) => UiaRaiseNotificationEvent(
                &root(hwnd),
                NotificationKind_ActionCompleted,
                NotificationProcessing_MostRecent,
                &text.into(),
                &"veil".into(),
            ),
        }
    }
}
/// Dice algo que no está en ningún control: cuántos resultados hay.
pub fn say(hwnd: isize, text: impl Into<String>) {
    if live() && unsafe { UiaClientsAreListening() }.as_bool() {
        tell(Event::Say(hwnd, text.into()))
    }
}
fn changed(old: &Node, new: &Node) -> Option<(UIA_PROPERTY_ID, VARIANT)> {
    if old.state != new.state {
        return Some(match &new.state {
            State::Plain => return None,
            State::Toggle(on) => (UIA_ToggleToggleStatePropertyId, (*on as i32).into()),
            State::Chosen(on) => (UIA_SelectionItemIsSelectedPropertyId, (*on).into()),
            State::Range([v, ..]) => (UIA_RangeValueValuePropertyId, (*v).into()),
            State::Text(v) => (UIA_ValueValuePropertyId, v.as_str().into()),
            State::Open(on) => (
                UIA_ExpandCollapseExpandCollapseStatePropertyId,
                (*on as i32).into(),
            ),
        });
    }
    (old.name != new.name).then(|| (UIA_NamePropertyId, new.name.as_str().into()))
}
/// Reemplaza lo que había de una ventana y avisa qué cambió. `front`: tiene el teclado.
pub fn publish(hwnd: isize, s: Surface, front: bool) {
    let old = lock(surfaces()).insert(hwnd, Arc::new(s));
    READY.notify_all();
    if !unsafe { UiaClientsAreListening() }.as_bool() {
        return;
    }
    let Some(new) = lock(surfaces()).get(&hwnd).cloned() else {
        return;
    };
    let ids = |s: &Surface| s.nodes.iter().map(|n| n.id).collect::<Vec<_>>();
    match &old {
        Some(old) if ids(old) == ids(&new) => {
            for (a, b) in old.nodes.iter().zip(&new.nodes) {
                if let Some((what, v)) = changed(a, b) {
                    tell(Event::Value(hwnd, b.id, what, v))
                }
            }
        }
        _ => tell(Event::Children(hwnd)),
    }
    let focus = new.nodes.iter().find(|n| n.focus).filter(|_| front);
    if let Some(n) = focus {
        let mut last = lock(&LAST);
        if *last != (hwnd, n.id) {
            *last = (hwnd, n.id);
            tell(Event::Focus(hwnd, n.id))
        }
    }
}
/// `WM_GETOBJECT`: un lector pregunta por una ventana.
pub fn answer(hwnd: isize, w: usize, l: isize) -> Option<isize> {
    if l as i32 != UiaRootObjectId || !lock(&OWN).contains(&hwnd) {
        return None;
    }
    if !LIVE.swap(true, Ordering::Relaxed) || !lock(surfaces()).contains_key(&hwnd) {
        wake()
    }
    let r =
        unsafe { UiaReturnRawElementProvider(HWND(hwnd as _), WPARAM(w), LPARAM(l), &root(hwnd)) };
    Some(r.0)
}
pub const MESSAGE: u32 = WM_GETOBJECT;

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot
)]
struct Root(isize);
#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    IRangeValueProvider,
    IValueProvider,
    IExpandCollapseProvider,
    ISelectionItemProvider
)]
struct Part {
    hwnd: isize,
    id: i32,
}
fn root(hwnd: isize) -> IRawElementProviderSimple {
    Root(hwnd).into()
}
fn part(hwnd: isize, id: i32) -> IRawElementProviderSimple {
    Part { hwnd, id }.into()
}
fn fragment(hwnd: isize, node: Option<&Node>) -> Result<IRawElementProviderFragment> {
    node.map(|n| Part { hwnd, id: n.id }.into())
        .ok_or(nothing())
}
/// Respuesta vacía sin que sea un error.
fn nothing() -> Error {
    Error::empty()
}
fn gone() -> Error {
    HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into()
}
fn rect(r: [i32; 4]) -> UiaRect {
    let [left, top, width, height] = r.map(f64::from);
    UiaRect {
        left,
        top,
        width,
        height,
    }
}
#[allow(non_snake_case, non_upper_case_globals)]
impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        Err(nothing())
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let s = surface(self.0);
        Ok(match id {
            UIA_NamePropertyId => match s {
                Some(s) => s.name.as_str().into(),
                None => return Err(nothing()),
            },
            UIA_ControlTypePropertyId if s.is_some_and(|s| s.menu) => {
                UIA_MenuControlTypeId.0.into()
            }
            UIA_ControlTypePropertyId => UIA_WindowControlTypeId.0.into(),
            UIA_IsKeyboardFocusablePropertyId | UIA_IsControlElementPropertyId => true.into(),
            _ => return Err(nothing()),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(HWND(self.0 as _)) }
    }
}
#[allow(non_snake_case, non_upper_case_globals)]
impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, way: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let s = surface(self.0).ok_or(nothing())?;
        match way {
            NavigateDirection_FirstChild => fragment(self.0, s.nodes.first()),
            NavigateDirection_LastChild => fragment(self.0, s.nodes.last()),
            _ => Err(nothing()),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Err(nothing())
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let mut r = windows_sys::Win32::Foundation::RECT::default();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(self.0 as _, &mut r);
        }
        // Editar la barra también lee los módulos, que se dibujan en otra ventana.
        for n in surface(self.0).iter().flat_map(|s| &s.nodes) {
            let [x, y, w, h] = n.area;
            if !n.away {
                (r.left, r.top) = (r.left.min(x), r.top.min(y));
                (r.right, r.bottom) = (r.right.max(x + w), r.bottom.max(y + h))
            }
        }
        Ok(rect([r.left, r.top, r.right - r.left, r.bottom - r.top]))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Err(nothing())
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root(self.0).into())
    }
}
#[allow(non_snake_case)]
impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let s = surface(self.0).ok_or(nothing())?;
        let (x, y) = (x as i32, y as i32);
        let node = s.nodes.iter().rev().find(|n| {
            let [l, t, w, h] = n.area;
            !n.away && (l..l + w).contains(&x) && (t..t + h).contains(&y)
        });
        fragment(self.0, node)
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let s = surface(self.0).ok_or(nothing())?;
        fragment(self.0, s.nodes.iter().find(|n| n.focus))
    }
}
impl Part {
    fn node(&self) -> Result<Node> {
        find(self.hwnd, self.id).ok_or_else(gone)
    }
    fn ask(&self, what: Do) -> Result<()> {
        if self.node()?.off {
            return Err(HRESULT(UIA_E_ELEMENTNOTENABLED as i32).into());
        }
        lock(&ORDERS).push(Order {
            hwnd: self.hwnd,
            id: self.id,
            what,
        });
        wake();
        Ok(())
    }
}
#[allow(non_snake_case, non_upper_case_globals)]
impl IRawElementProviderSimple_Impl for Part_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        let n = self.node()?;
        let own = match (&n.state, id) {
            (State::Toggle(_), UIA_TogglePatternId)
            | (State::Chosen(_), UIA_SelectionItemPatternId)
            | (State::Range(_), UIA_RangeValuePatternId)
            | (State::Text(_), UIA_ValuePatternId)
            | (State::Open(_), UIA_ExpandCollapsePatternId) => true,
            // Lo que se enciende o se elige ya tiene su patrón: repetirlo confunde a los lectores.
            (State::Plain | State::Open(_), UIA_InvokePatternId) => n.kind != Kind::Text,
            _ => false,
        };
        if !own {
            return Err(nothing());
        }
        let me = Part {
            hwnd: self.hwnd,
            id: self.id,
        };
        IRawElementProviderSimple::from(me).cast()
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let n = self.node()?;
        Ok(match id {
            UIA_NamePropertyId => n.name.as_str().into(),
            UIA_HelpTextPropertyId if !n.help.is_empty() => n.help.as_str().into(),
            UIA_ControlTypePropertyId => match n.kind {
                Kind::Button => UIA_ButtonControlTypeId,
                Kind::Check => UIA_CheckBoxControlTypeId,
                Kind::Radio => UIA_RadioButtonControlTypeId,
                Kind::Slider => UIA_SliderControlTypeId,
                Kind::Edit => UIA_EditControlTypeId,
                Kind::Item => UIA_ListItemControlTypeId,
                Kind::Tab => UIA_TabItemControlTypeId,
                Kind::MenuItem => UIA_MenuItemControlTypeId,
                Kind::Text => UIA_TextControlTypeId,
            }
            .0
            .into(),
            UIA_AutomationIdPropertyId => n.id.to_string().as_str().into(),
            UIA_IsEnabledPropertyId => (!n.off).into(),
            UIA_IsKeyboardFocusablePropertyId => (n.stop && !n.off).into(),
            UIA_HasKeyboardFocusPropertyId => n.focus.into(),
            UIA_IsOffscreenPropertyId => n.away.into(),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            _ => return Err(nothing()),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        Err(nothing())
    }
}
#[allow(non_snake_case, non_upper_case_globals)]
impl IRawElementProviderFragment_Impl for Part_Impl {
    fn Navigate(&self, way: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let s = surface(self.hwnd).ok_or_else(gone)?;
        let i = s.nodes.iter().position(|n| n.id == self.id);
        let i = i.ok_or_else(gone)?;
        match way {
            NavigateDirection_Parent => Ok(Root(self.hwnd).into()),
            NavigateDirection_NextSibling => fragment(self.hwnd, s.nodes.get(i + 1)),
            NavigateDirection_PreviousSibling => {
                fragment(self.hwnd, i.checked_sub(1).and_then(|i| s.nodes.get(i)))
            }
            _ => Err(nothing()),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            let list = SafeArrayCreateVector(VT_I4, 0, 2);
            if list.is_null() {
                return Err(windows::Win32::Foundation::E_OUTOFMEMORY.into());
            }
            for (i, v) in [UiaAppendRuntimeId as i32, self.id].iter().enumerate() {
                SafeArrayPutElement(list, &(i as i32), (v as *const i32).cast())?
            }
            Ok(list)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(rect(self.node()?.area))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Err(nothing())
    }
    fn SetFocus(&self) -> Result<()> {
        self.ask(Do::Focus)
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root(self.hwnd).into())
    }
}
#[allow(non_snake_case)]
impl IInvokeProvider_Impl for Part_Impl {
    fn Invoke(&self) -> Result<()> {
        self.ask(Do::Press)
    }
}
#[allow(non_snake_case)]
impl IToggleProvider_Impl for Part_Impl {
    fn Toggle(&self) -> Result<()> {
        self.ask(Do::Press)
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        match self.node()?.state {
            State::Toggle(true) => Ok(ToggleState_On),
            _ => Ok(ToggleState_Off),
        }
    }
}
impl Part {
    fn range(&self) -> Result<[f64; 4]> {
        match self.node()?.state {
            State::Range(v) => Ok(v),
            _ => Err(gone()),
        }
    }
}
#[allow(non_snake_case)]
impl IRangeValueProvider_Impl for Part_Impl {
    fn SetValue(&self, v: f64) -> Result<()> {
        let [_, min, max, _] = self.range()?;
        if !(min..=max).contains(&v) {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        self.ask(Do::Set(v))
    }
    fn Value(&self) -> Result<f64> {
        Ok(self.range()?[0])
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(self.node()?.off.into())
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(self.range()?[2])
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(self.range()?[1])
    }
    fn LargeChange(&self) -> Result<f64> {
        let [_, min, max, step] = self.range()?;
        Ok(((max - min) / 10.).max(step))
    }
    fn SmallChange(&self) -> Result<f64> {
        Ok(self.range()?[3])
    }
}
#[allow(non_snake_case)]
impl IValueProvider_Impl for Part_Impl {
    fn SetValue(&self, v: &PCWSTR) -> Result<()> {
        let text = unsafe { v.to_string() }.unwrap_or_default();
        self.ask(Do::Write(text))
    }
    fn Value(&self) -> Result<BSTR> {
        match self.node()?.state {
            State::Text(v) => Ok(v.into()),
            _ => Err(nothing()),
        }
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(self.node()?.off.into())
    }
}
#[allow(non_snake_case)]
impl IExpandCollapseProvider_Impl for Part_Impl {
    fn Expand(&self) -> Result<()> {
        self.ask(Do::Open(true))
    }
    fn Collapse(&self) -> Result<()> {
        self.ask(Do::Open(false))
    }
    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> {
        match self.node()?.state {
            State::Open(true) => Ok(ExpandCollapseState_Expanded),
            _ => Ok(ExpandCollapseState_Collapsed),
        }
    }
}
#[allow(non_snake_case)]
impl ISelectionItemProvider_Impl for Part_Impl {
    fn Select(&self) -> Result<()> {
        self.ask(Do::Press)
    }
    fn AddToSelection(&self) -> Result<()> {
        self.Select()
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        Ok(())
    }
    fn IsSelected(&self) -> Result<BOOL> {
        Ok((self.node()?.state == State::Chosen(true)).into())
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        Ok(root(self.hwnd))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_control_keeps_its_identity() {
        let node = |name: &str, x| Node::new(Kind::Button, name, [x, 0, 10, 10], 0);
        let build = |names: [&str; 3]| {
            let mut s = Surface::new("prueba");
            for (i, (what, name)) in [("a", names[0]), ("b", names[1]), ("a", names[2])]
                .into_iter()
                .enumerate()
            {
                s.add(what, node(name, i as i32 * 10))
            }
            s
        };
        let (a, b) = (build(["1", "2", "3"]), build(["uno", "dos", "tres"]));
        let ids = |s: &Surface| s.nodes.iter().map(|n| n.id).collect::<Vec<_>>();
        assert_eq!(ids(&a), ids(&b));
        // Dos botones que hacen lo mismo siguen siendo dos.
        assert_ne!(a.nodes[0].id, a.nodes[2].id);
        assert!(ids(&a).iter().all(|id| *id >= 0));
    }
    #[test]
    fn only_what_changed_is_told() {
        let mut a = Node::new(Kind::Check, "Desenfoque", [0; 4], 0);
        a.state = State::Toggle(false);
        let mut b = a.clone();
        assert!(changed(&a, &b).is_none());
        b.area = [5; 4];
        assert!(changed(&a, &b).is_none());
        b.state = State::Toggle(true);
        assert_eq!(changed(&a, &b).unwrap().0, UIA_ToggleToggleStatePropertyId);
    }
}
