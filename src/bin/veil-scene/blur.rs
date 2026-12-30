//! Desenfoque de Direct2D para la composición de Windows.
//!
//! La biblioteca `windows` tiene estas interfaces detrás de una función que VEIL no enciende:
//! recompilarla entera pide varios gigas. Acá está lo justo para describir un solo efecto.
#![allow(non_snake_case, non_camel_case_types)]
use windows::{
    core::{implement, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR},
    Foundation::{IPropertyValue, PropertyValue},
    Win32::{
        Foundation::{E_BOUNDS, E_INVALIDARG},
        System::WinRT::{
            Graphics::Direct2D::{
                GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
            },
            RoGetActivationFactory,
        },
    },
    UI::Composition::{
        CompositionBrush, CompositionEffectBrush, CompositionEffectFactory, Compositor,
    },
};
use windows_collections::IIterable;
use windows_core::imp::{define_interface, interface_hierarchy};
use windows_core::{IInspectable, IInspectable_Vtbl, IUnknown, IUnknownImpl, IUnknown_Vtbl};

type Raw = *mut std::ffi::c_void;

define_interface!(Effect, Effect_Vtbl, 0xcb51c0ce_8fe6_4636_b202_861faa07d8f3);
interface_hierarchy!(Effect, IUnknown, IInspectable);
define_interface!(Source, Source_Vtbl, 0x2d8f9ddc_4339_4eb9_9216_f9deb75658a2);
interface_hierarchy!(Source, IUnknown, IInspectable);
define_interface!(
    Interop,
    Interop_Vtbl,
    0x2fc57384_a068_44d7_a331_30982fcf7177
);
interface_hierarchy!(Interop, IUnknown);
// Fabrica el nombre con el que un efecto se refiere a lo que va a desenfocar.
define_interface!(Naming, Naming_Vtbl, 0xb3d9f276_aba3_4724_acf3_d0397464db1c);
interface_hierarchy!(Naming, IUnknown, IInspectable);
impl windows_core::RuntimeName for Effect {
    const NAME: &'static str = "Windows.Graphics.Effects.IGraphicsEffect";
}
impl windows_core::RuntimeName for Source {
    const NAME: &'static str = "Windows.Graphics.Effects.IGraphicsEffectSource";
}
impl windows_core::RuntimeName for Interop {}

#[repr(C)]
pub struct Effect_Vtbl {
    base__: IInspectable_Vtbl,
    Name: unsafe extern "system" fn(Raw, *mut Raw) -> HRESULT,
    SetName: unsafe extern "system" fn(Raw, Raw) -> HRESULT,
}
#[repr(C)]
pub struct Source_Vtbl {
    base__: IInspectable_Vtbl,
}
#[repr(C)]
pub struct Naming_Vtbl {
    base__: IInspectable_Vtbl,
    Create: unsafe extern "system" fn(Raw, Raw, *mut Raw) -> HRESULT,
}
#[repr(C)]
pub struct Interop_Vtbl {
    base__: IUnknown_Vtbl,
    GetEffectId: unsafe extern "system" fn(Raw, *mut GUID) -> HRESULT,
    GetNamedPropertyMapping: unsafe extern "system" fn(
        Raw,
        PCWSTR,
        *mut u32,
        *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> HRESULT,
    GetPropertyCount: unsafe extern "system" fn(Raw, *mut u32) -> HRESULT,
    GetProperty: unsafe extern "system" fn(Raw, u32, *mut Raw) -> HRESULT,
    GetSource: unsafe extern "system" fn(Raw, u32, *mut Raw) -> HRESULT,
    GetSourceCount: unsafe extern "system" fn(Raw, *mut u32) -> HRESULT,
}
/// Lo que las tres interfaces le preguntan al efecto.
pub trait Effect_Impl: IUnknownImpl {
    fn name(&self) -> HSTRING;
}
pub trait Source_Impl: IUnknownImpl {}
pub trait Interop_Impl: IUnknownImpl {
    fn id(&self) -> GUID;
    fn index(&self, name: &str) -> Option<u32>;
    fn count(&self) -> u32;
    fn property(&self, i: u32) -> Result<IPropertyValue>;
    fn source(&self) -> Source;
}
unsafe fn own<'a, T, const OFFSET: isize>(this: Raw) -> &'a T {
    &*((this as *const *const ()).offset(OFFSET) as *const T)
}
impl Effect_Vtbl {
    pub const fn new<T: Effect_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn Name<T: Effect_Impl, const OFFSET: isize>(
            this: Raw,
            out: *mut Raw,
        ) -> HRESULT {
            out.write(std::mem::transmute::<HSTRING, Raw>(
                own::<T, OFFSET>(this).name(),
            ));
            HRESULT(0)
        }
        unsafe extern "system" fn SetName(_: Raw, _: Raw) -> HRESULT {
            HRESULT(0)
        }
        Self {
            base__: IInspectable_Vtbl::new::<T, Effect, OFFSET>(),
            Name: Name::<T, OFFSET>,
            SetName,
        }
    }
    pub fn matches(iid: &GUID) -> bool {
        iid == &Effect::IID
    }
}
impl Source_Vtbl {
    pub const fn new<T: Source_Impl, const OFFSET: isize>() -> Self {
        Self {
            base__: IInspectable_Vtbl::new::<T, Source, OFFSET>(),
        }
    }
    pub fn matches(iid: &GUID) -> bool {
        iid == &Source::IID
    }
}
impl Interop_Vtbl {
    pub const fn new<T: Interop_Impl, const OFFSET: isize>() -> Self {
        unsafe extern "system" fn GetEffectId<T: Interop_Impl, const OFFSET: isize>(
            this: Raw,
            out: *mut GUID,
        ) -> HRESULT {
            out.write(own::<T, OFFSET>(this).id());
            HRESULT(0)
        }
        unsafe extern "system" fn GetNamedPropertyMapping<T: Interop_Impl, const OFFSET: isize>(
            this: Raw,
            name: PCWSTR,
            index: *mut u32,
            mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
        ) -> HRESULT {
            let name = name.to_string().unwrap_or_default();
            let Some(i) = own::<T, OFFSET>(this).index(&name) else {
                return E_INVALIDARG;
            };
            index.write(i);
            mapping.write(GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT);
            HRESULT(0)
        }
        unsafe extern "system" fn GetPropertyCount<T: Interop_Impl, const OFFSET: isize>(
            this: Raw,
            out: *mut u32,
        ) -> HRESULT {
            out.write(own::<T, OFFSET>(this).count());
            HRESULT(0)
        }
        unsafe extern "system" fn GetProperty<T: Interop_Impl, const OFFSET: isize>(
            this: Raw,
            i: u32,
            out: *mut Raw,
        ) -> HRESULT {
            match own::<T, OFFSET>(this).property(i) {
                Ok(v) => {
                    out.write(v.into_raw());
                    HRESULT(0)
                }
                Err(e) => e.code(),
            }
        }
        unsafe extern "system" fn GetSource<T: Interop_Impl, const OFFSET: isize>(
            this: Raw,
            _: u32,
            out: *mut Raw,
        ) -> HRESULT {
            out.write(own::<T, OFFSET>(this).source().into_raw());
            HRESULT(0)
        }
        unsafe extern "system" fn GetSourceCount(_: Raw, out: *mut u32) -> HRESULT {
            out.write(1);
            HRESULT(0)
        }
        Self {
            base__: IUnknown_Vtbl::new::<T, OFFSET>(),
            GetEffectId: GetEffectId::<T, OFFSET>,
            GetNamedPropertyMapping: GetNamedPropertyMapping::<T, OFFSET>,
            GetPropertyCount: GetPropertyCount::<T, OFFSET>,
            GetProperty: GetProperty::<T, OFFSET>,
            GetSource: GetSource::<T, OFFSET>,
            GetSourceCount,
        }
    }
    pub fn matches(iid: &GUID) -> bool {
        iid == &Interop::IID
    }
}

#[implement(Effect, Source, Interop)]
struct Gaussian {
    source: Source,
}
impl Effect_Impl for Gaussian_Impl {
    fn name(&self) -> HSTRING {
        "veil".into()
    }
}
impl Source_Impl for Gaussian_Impl {}
impl Interop_Impl for Gaussian_Impl {
    fn id(&self) -> GUID {
        GUID::from_u128(0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5)
    }
    fn index(&self, name: &str) -> Option<u32> {
        (name == "Radio").then_some(0)
    }
    fn count(&self) -> u32 {
        3
    }
    fn property(&self, i: u32) -> Result<IPropertyValue> {
        match i {
            0 => PropertyValue::CreateSingle(0.),
            // Equilibrado: el fino cuesta el doble y no se nota sobre un video.
            1 => PropertyValue::CreateUInt32(1),
            // Borde duro: si no, los bordes de la pantalla quedan transparentes.
            2 => PropertyValue::CreateUInt32(1),
            _ => return Err(E_BOUNDS.into()),
        }?
        .cast()
    }
    fn source(&self) -> Source {
        self.source.clone()
    }
}
/// Fabrica pinceles desenfocados a partir de otro.
pub struct Studio(CompositionEffectFactory);
fn named(name: &HSTRING) -> Result<Source> {
    let class = HSTRING::from("Windows.UI.Composition.CompositionEffectSourceParameter");
    unsafe {
        let make: Naming = RoGetActivationFactory(&class)?;
        let mut out = std::ptr::null_mut();
        let text = std::mem::transmute_copy::<HSTRING, Raw>(name);
        (make.vtable().Create)(make.as_raw(), text, &mut out).ok()?;
        IInspectable::from_raw(out).cast()
    }
}
impl Studio {
    pub fn new(c: &Compositor) -> Result<Self> {
        let effect: Effect = Gaussian {
            source: named(&"fondo".into())?,
        }
        .into();
        let free = IIterable::<HSTRING>::from(vec![HSTRING::from("veil.Radio")]);
        // `CreateEffectFactoryWithProperties` es el séptimo método de `ICompositor`.
        type Make = unsafe extern "system" fn(Raw, Raw, Raw, *mut Raw) -> HRESULT;
        #[repr(C)]
        struct Head {
            base: IInspectable_Vtbl,
            before: [usize; 6],
            make: Make,
        }
        unsafe {
            let this = c.as_raw();
            let head = &**(this as *const *const Head);
            let mut out = std::ptr::null_mut();
            (head.make)(this, effect.as_raw(), free.as_raw(), &mut out).ok()?;
            Ok(Self(CompositionEffectFactory::from_raw(out)))
        }
    }
    pub fn brush(&self, over: &CompositionBrush, radius: f32) -> Result<CompositionEffectBrush> {
        let brush = self.0.CreateBrush()?;
        brush.SetSourceParameter(&"fondo".into(), over)?;
        set(&brush, radius)?;
        Ok(brush)
    }
}
/// Cambia el radio de un pincel ya puesto.
pub fn set(brush: &CompositionEffectBrush, radius: f32) -> Result<()> {
    brush
        .Properties()?
        .InsertScalar(&"veil.Radio".into(), radius)
}
