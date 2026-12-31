//! Desenfoque de lo que hay detrás, con la composición de Windows 11.
//!
//! Las superficies de VEIL se dibujan igual que siempre, con el fondo translúcido. Debajo de cada
//! una va una ventana que solo muestra el escritorio desenfocado con la misma silueta y que no
//! recibe clics. Si algo falla o Windows tiene la transparencia apagada, el fondo es opaco.
mod vivid;
use crate::{shade, wide};
use std::{cell::RefCell, collections::HashMap, ptr::null, ptr::null_mut};
use windows::{
    core::{implement, Interface, Ref, Result},
    Graphics::{IGeometrySource2D, IGeometrySource2D_Impl},
    System::DispatcherQueueController,
    Win32::{
        Foundation::{E_NOTIMPL, HWND as Hwnd},
        Graphics::Direct2D::{Common::*, *},
        System::WinRT::{
            Composition::ICompositorDesktopInterop, CreateDispatcherQueueController,
            DispatcherQueueOptions, Graphics::Direct2D::IGeometrySource2DInterop,
            Graphics::Direct2D::IGeometrySource2DInterop_Impl, DQTAT_COM_NONE,
            DQTYPE_THREAD_CURRENT,
        },
    },
    UI::{
        Composition::{
            CompositionBrush, CompositionPath, Compositor, Desktop::DesktopWindowTarget,
            SpriteVisual,
        },
        ViewManagement::UISettings,
    },
};
use windows_numerics::{Vector2, Vector3};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH},
    System::{
        LibraryLoader::GetModuleHandleW,
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
    },
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Rectángulo con este radio.
    Round(i32),
    /// Franja de este alto cuyas esquinas inferiores se curvan hacia los bordes.
    Hug(i32),
    /// La isla: el radio de abajo y la curva con la que nace del borde de la pantalla.
    Island([f32; 2]),
}
/// Una silueta dentro de la ventana, y con cuánta opacidad va lo que lleva debajo.
pub type Cut = ([i32; 4], Shape, u8);
/// Silueta de Direct2D para la composición.
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Outline(ID2D1Geometry);
impl IGeometrySource2D_Impl for Outline_Impl {}
impl IGeometrySource2DInterop_Impl for Outline_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}
struct Studio {
    compositor: Compositor,
    shapes: ID2D1Factory,
    settings: UISettings,
    _queue: DispatcherQueueController,
}
impl Studio {
    fn new() -> Result<Self> {
        unsafe {
            Ok(Self {
                _queue: CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })?,
                compositor: Compositor::new()?,
                shapes: D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?,
                settings: UISettings::new()?,
            })
        }
    }
    /// Efectos de transparencia encendidos y sin ahorro de energía.
    fn allowed(&self) -> bool {
        let mut power = SYSTEM_POWER_STATUS::default();
        let saving =
            unsafe { GetSystemPowerStatus(&mut power) } != 0 && power.SystemStatusFlag == 1;
        !saving && self.settings.AdvancedEffectsEnabled().unwrap_or(false)
    }
    /// Lo que hay detrás, desenfocado por Windows y con los colores avivados. Si el efecto no se
    /// puede armar queda el desenfoque solo.
    fn brush(&self, vivid: f32) -> Result<CompositionBrush> {
        if vivid > 1.01 {
            if let Ok(brush) = vivid::brush(&self.compositor, vivid) {
                return Ok(brush);
            }
        }
        self.compositor.CreateHostBackdropBrush()?.cast()
    }
    fn hug(&self, w: f32, h: f32, face: f32) -> Result<CompositionPath> {
        let r = h - face;
        let point = |x: f32, y: f32| Vector2 { X: x, Y: y };
        let arc = |x: f32, y: f32| D2D1_ARC_SEGMENT {
            point: point(x, y),
            size: D2D_SIZE_F {
                width: r,
                height: r,
            },
            rotationAngle: 0.,
            sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        };
        unsafe {
            let path = self.shapes.CreatePathGeometry()?;
            let pen = path.Open()?;
            pen.BeginFigure(point(0., 0.), D2D1_FIGURE_BEGIN_FILLED);
            pen.AddLine(point(w, 0.));
            pen.AddLine(point(w, h));
            pen.AddArc(&arc(w - r, face));
            pen.AddLine(point(r, face));
            pen.AddArc(&arc(0., h));
            pen.EndFigure(D2D1_FIGURE_END_CLOSED);
            pen.Close()?;
            let source: IGeometrySource2D = Outline(path.cast()?).into();
            CompositionPath::Create(&source)
        }
    }
}
impl Studio {
    /// Un contorno hecho de puntos.
    fn along(&self, at: &[[f32; 2]]) -> Result<CompositionPath> {
        let at: Vec<_> = at.iter().map(|[x, y]| Vector2 { X: *x, Y: *y }).collect();
        let first = at.first().copied().unwrap_or_default();
        unsafe {
            let path = self.shapes.CreatePathGeometry()?;
            let pen = path.Open()?;
            pen.BeginFigure(first, D2D1_FIGURE_BEGIN_FILLED);
            pen.AddLines(&at);
            pen.EndFigure(D2D1_FIGURE_END_CLOSED);
            pen.Close()?;
            let source: IGeometrySource2D = Outline(path.cast()?).into();
            CompositionPath::Create(&source)
        }
    }
}
struct Pane {
    hwnd: HWND,
    sprite: SpriteVisual,
    _target: DesktopWindowTarget,
    shown: bool,
    place: [i32; 4],
    form: Option<([i32; 4], Shape)>,
    alpha: Option<u8>,
}
impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
impl Pane {
    fn new(s: &Studio, vivid: f32) -> Result<Self> {
        unsafe {
            let hwnd = CreateWindowExW(
                // Las dos últimas marcas dejan pasar los clics a lo que haya debajo.
                WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                wide("VeilNative").as_ptr(),
                wide(tr!("VEIL · Cristal")).as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd.is_null() {
                return Err(windows::core::Error::from_thread());
            }
            let built = (|| {
                let on = 1i32;
                windows::core::HRESULT(DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_HOSTBACKDROPBRUSH as u32,
                    (&on as *const i32).cast(),
                    4,
                ))
                .ok()?;
                let desktop: ICompositorDesktopInterop = s.compositor.cast()?;
                let target = desktop.CreateDesktopWindowTarget(Hwnd(hwnd), false)?;
                let root = s.compositor.CreateContainerVisual()?;
                let sprite = s.compositor.CreateSpriteVisual()?;
                sprite.SetBrush(&s.brush(vivid)?)?;
                root.Children()?.InsertAtTop(&sprite)?;
                target.SetRoot(&root)?;
                Ok((sprite, target))
            })();
            match built {
                Ok((sprite, _target)) => Ok(Self {
                    hwnd,
                    sprite,
                    _target,
                    shown: false,
                    place: [0; 4],
                    form: None,
                    alpha: None,
                }),
                Err(e) => {
                    DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }
    fn form(&mut self, s: &Studio, part: [i32; 4], shape: Shape) -> Result<()> {
        if self.form == Some((part, shape)) {
            return Ok(());
        }
        let [x, y, w, h] = part.map(|v| v as f32);
        self.sprite.SetOffset(Vector3 { X: x, Y: y, Z: 0. })?;
        self.sprite.SetSize(Vector2 { X: w, Y: h })?;
        let c = &s.compositor;
        match shape {
            Shape::Hug(face) if (face as f32) < h => {
                let path = c.CreatePathGeometryWithPath(&s.hug(w, h, face as f32)?)?;
                self.sprite
                    .SetClip(&c.CreateGeometricClipWithGeometry(&path)?)?;
            }
            Shape::Island([r, flare]) if h >= 2. => {
                // Los mismos puntos que se pintan: el desenfoque no asoma ni falta en las curvas.
                let own = w - 2. * flare.ceil();
                let line = crate::island::outline(w / 2., 0., [own, h, r], flare);
                let path = c.CreatePathGeometryWithPath(&s.along(&line)?)?;
                self.sprite
                    .SetClip(&c.CreateGeometricClipWithGeometry(&path)?)?;
            }
            _ => {
                let r = match shape {
                    Shape::Round(r) => (r as f32).min(w / 2.).min(h / 2.),
                    _ => 0.,
                };
                let r = Vector2 { X: r, Y: r };
                self.sprite
                    .SetClip(&c.CreateRectangleClipWithSidesAndRadius(0., 0., w, h, r, r, r, r)?)?;
            }
        }
        self.form = Some((part, shape));
        Ok(())
    }
}
#[derive(Default)]
struct State {
    studio: Option<Studio>,
    /// Un fallo de creación no se reintenta en cada cuadro.
    broken: bool,
    on: bool,
    /// Cuánto se avivan los colores de atrás.
    vivid: f32,
    panes: HashMap<usize, Pane>,
}
thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}
/// Enciende o apaga según la preferencia y lo que permite Windows. Devuelve el resultado.
pub fn refresh(want: bool, vivid: f32) -> bool {
    let want = want && !crate::theme::Theme::contrast();
    STATE.with_borrow_mut(|s| {
        if want && !s.broken && s.studio.is_none() {
            s.studio = Studio::new().ok();
            s.broken = s.studio.is_none();
        }
        s.on = want && !s.broken && s.studio.as_ref().is_some_and(Studio::allowed);
        if !s.on {
            s.panes.clear()
        }
        if s.vivid != vivid {
            s.vivid = vivid;
            if let Some(studio) = &s.studio {
                for pane in s.panes.values() {
                    let _ = studio.brush(vivid).and_then(|b| pane.sprite.SetBrush(&b));
                }
            }
        }
        s.on
    })
}
pub fn active() -> bool {
    STATE.with_borrow(|s| s.on)
}
/// Coloca una ventana y su cristal justo debajo. `part` es la silueta dentro de `area`.
/// Se llama antes de presentar el contenido: las dos se mueven a la vez y ninguna se adelanta.
pub fn place(over: HWND, area: [i32; 4], part: [i32; 4], shape: Shape, alpha: u8) {
    let cut = (part, shape, alpha);
    cast(over, area, cut, Some(cut))
}
/// Lo mismo con una sombra que no sigue la misma silueta, o sin ninguna.
pub fn cast(over: HWND, area: [i32; 4], (part, shape, alpha): Cut, dark: Option<Cut>) {
    let shadow = dark.and_then(|(part, shape, _)| shade::place(over, area, part, shape));
    let pane = blur(over, area, part, shape, alpha, shadow);
    if let (None, Some((hwnd, at))) = (pane, shadow) {
        together(over, area, &[(hwnd, at)])
    }
    let below = pane.unwrap_or(over);
    match dark {
        Some((_, _, alpha)) => shade::present(over, below, alpha),
        None => shade::show(over, below, false),
    }
}
/// Si una ventana tiene cristal debajo, para las comprobaciones.
#[cfg(debug_assertions)]
pub fn under(over: HWND) -> bool {
    STATE.with_borrow(|s| s.panes.contains_key(&(over as usize)))
}
/// Saca el cristal de una ventana que pasó a ser opaca. La sombra queda.
pub fn bare(over: HWND) {
    STATE.with_borrow_mut(|s| s.panes.remove(&(over as usize)));
}
/// Mueve una ventana y lo que lleva debajo en un solo paso.
fn together(over: HWND, [x, y, ..]: [i32; 4], under: &[(HWND, [i32; 2])]) {
    let keep = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOREDRAW;
    unsafe {
        let mut all = BeginDeferWindowPos(1 + under.len() as i32);
        all = DeferWindowPos(all, over, null_mut(), x, y, 0, 0, keep | SWP_NOZORDER);
        let mut above = over;
        for (hwnd, [x, y]) in under {
            all = DeferWindowPos(all, *hwnd, above, *x, *y, 0, 0, keep);
            above = *hwnd
        }
        EndDeferWindowPos(all);
    }
}
/// Coloca el cristal. Devuelve su ventana si está encendido.
fn blur(
    over: HWND,
    area: [i32; 4],
    part: [i32; 4],
    shape: Shape,
    alpha: u8,
    shadow: Option<(HWND, [i32; 2])>,
) -> Option<HWND> {
    STATE.with_borrow_mut(|s| {
        let vivid = s.vivid;
        let studio = s.studio.as_ref().filter(|_| s.on)?;
        let pane = match s.panes.entry(over as usize) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => match Pane::new(studio, vivid) {
                Ok(pane) => {
                    let pane = e.insert(pane);
                    pane.set_shown(over, unsafe { IsWindowVisible(over) } != 0);
                    pane
                }
                Err(_) => {
                    (s.broken, s.on) = (true, false);
                    return None;
                }
            },
        };
        if pane.place != area {
            let [x, y, w, h] = area;
            if [pane.place[2], pane.place[3]] != [w, h] {
                let keep = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER;
                unsafe {
                    SetWindowPos(pane.hwnd, null_mut(), 0, 0, w, h, keep);
                }
            }
            pane.place = area;
            let mut under = vec![(pane.hwnd, [x, y])];
            under.extend(shadow);
            together(over, area, &under)
        }
        let _ = pane.form(studio, part, shape);
        if pane.alpha != Some(alpha) && pane.sprite.SetOpacity(alpha as f32 / 255.).is_ok() {
            pane.alpha = Some(alpha)
        }
        Some(pane.hwnd)
    })
}
impl Pane {
    fn set_shown(&mut self, over: HWND, show: bool) {
        if self.shown != show {
            self.shown = show;
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            let flags = flags | if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            unsafe {
                SetWindowPos(self.hwnd, over, 0, 0, 0, 0, flags);
            }
        }
    }
}
/// Acompaña a su ventana al mostrarse u ocultarse.
pub fn show(over: HWND, show: bool) {
    let pane = STATE.with_borrow_mut(|s| {
        let pane = s.panes.get_mut(&(over as usize))?;
        pane.set_shown(over, show);
        Some(pane.hwnd)
    });
    shade::show(over, pane.unwrap_or(over), show)
}
/// Vuelve a poner el cristal y la sombra debajo de su ventana cuando esta cambió de orden.
pub fn restack(over: HWND) {
    let pane = STATE.with_borrow(|s| s.panes.get(&(over as usize)).map(|p| p.hwnd));
    if let Some(pane) = pane {
        unsafe {
            let keep = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            SetWindowPos(pane, over, 0, 0, 0, 0, keep);
        }
    }
    shade::restack(over, pane.unwrap_or(over))
}
pub fn forget(over: HWND) {
    shade::forget(over);
    STATE.with_borrow_mut(|s| s.panes.remove(&(over as usize)));
}
/// El efecto se arma con lo que Windows tiene: si la composición anda, los colores se avivan.
#[test]
fn colors_behind_come_alive() {
    let Ok(studio) = Studio::new() else { return };
    for amount in [1.4, 2.] {
        let made = vivid::brush(&studio.compositor, amount);
        assert!(made.is_ok(), "{:?}", made.err());
    }
    assert!(studio.brush(1.).is_ok());
}
