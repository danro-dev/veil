//! Aviva los colores que deja ver el cristal. La composición acepta un efecto de Direct2D descripto
//! por un objeto COM: este dice «saturación, tanto, sobre lo que hay detrás».
//!
//! Las interfaces van escritas acá porque la biblioteca las trae apagadas. Las que heredan de
//! `IInspectable` declaran sus tres primeros métodos a mano: la tabla queda igual.
use std::ffi::c_void;
use windows::{
    core::{
        implement, interface, IUnknown, IUnknown_Vtbl, Interface, Result, GUID, HRESULT, HSTRING,
        PCWSTR,
    },
    Foundation::{IPropertyValue, PropertyValue},
    Win32::{
        Foundation::{E_BOUNDS, E_INVALIDARG, S_OK},
        System::WinRT::RoGetActivationFactory,
    },
    UI::Composition::{CompositionBrush, CompositionEffectFactory, Compositor},
};

const SATURATION: GUID = GUID::from_u128(0x5cb2d9cf_327d_459f_a0ce_40c0b2086bf7);
/// Nombre con el que el efecto pide lo que hay detrás.
const BEHIND: &str = "detras";

#[interface("2d8f9ddc-4339-4eb9-9216-f9deb75658a2")]
unsafe trait IEffectSource: IUnknown {
    unsafe fn source_iids(&self, count: *mut u32, out: *mut *mut GUID) -> HRESULT;
    unsafe fn source_class(&self, out: *mut *mut c_void) -> HRESULT;
    unsafe fn source_trust(&self, out: *mut i32) -> HRESULT;
}
#[interface("cb51c0ce-8fe6-4636-b202-861faa07d8f3")]
unsafe trait IEffect: IUnknown {
    unsafe fn effect_iids(&self, count: *mut u32, out: *mut *mut GUID) -> HRESULT;
    unsafe fn effect_class(&self, out: *mut *mut c_void) -> HRESULT;
    unsafe fn effect_trust(&self, out: *mut i32) -> HRESULT;
    unsafe fn title(&self, out: *mut *mut c_void) -> HRESULT;
    unsafe fn set_name(&self, name: *mut c_void) -> HRESULT;
}
#[interface("2fc57384-a068-44d7-a331-30982fcf7177")]
unsafe trait IEffectDetail: IUnknown {
    unsafe fn get_effect_id(&self, id: *mut GUID) -> HRESULT;
    unsafe fn get_named_property_mapping(
        &self,
        name: PCWSTR,
        index: *mut u32,
        mapping: *mut i32,
    ) -> HRESULT;
    unsafe fn get_property_count(&self, count: *mut u32) -> HRESULT;
    unsafe fn get_property(&self, index: u32, value: *mut *mut c_void) -> HRESULT;
    unsafe fn get_source(&self, index: u32, source: *mut *mut c_void) -> HRESULT;
    unsafe fn get_source_count(&self, count: *mut u32) -> HRESULT;
}
#[interface("b3d9f276-aba3-4724-acf3-d0397464db1c")]
unsafe trait ISourceFactory: IUnknown {
    unsafe fn factory_iids(&self, count: *mut u32, out: *mut *mut GUID) -> HRESULT;
    unsafe fn factory_class(&self, out: *mut *mut c_void) -> HRESULT;
    unsafe fn factory_trust(&self, out: *mut i32) -> HRESULT;
    unsafe fn create(&self, name: *mut c_void, out: *mut *mut c_void) -> HRESULT;
}
/// El comienzo de `ICompositor`, hasta lo único que hace falta.
#[interface("b403ca50-7f8c-4e83-985f-cc45060036d8")]
unsafe trait IWorkshop: IUnknown {
    unsafe fn shop_iids(&self, count: *mut u32, out: *mut *mut GUID) -> HRESULT;
    unsafe fn shop_class(&self, out: *mut *mut c_void) -> HRESULT;
    unsafe fn shop_trust(&self, out: *mut i32) -> HRESULT;
    unsafe fn color_key_frame_animation(&self) -> HRESULT;
    unsafe fn color_brush(&self) -> HRESULT;
    unsafe fn color_brush_with_color(&self) -> HRESULT;
    unsafe fn container_visual(&self) -> HRESULT;
    unsafe fn cubic_bezier_easing_function(&self) -> HRESULT;
    unsafe fn create_effect_factory(&self, effect: *mut c_void, out: *mut *mut c_void) -> HRESULT;
}
#[implement(IEffect, IEffectSource, IEffectDetail)]
struct Vivid {
    amount: f32,
    source: IEffectSource,
}
/// Lo que contesta cualquier objeto que no quiere contar nada de sí.
unsafe fn nothing(count: *mut u32, out: *mut *mut GUID) -> HRESULT {
    if count.is_null() || out.is_null() {
        return E_INVALIDARG;
    }
    (*count, *out) = (0, std::ptr::null_mut());
    S_OK
}
unsafe fn put<T>(to: *mut T, value: T) -> HRESULT {
    if to.is_null() {
        return E_INVALIDARG;
    }
    to.write(value);
    S_OK
}
impl IEffectSource_Impl for Vivid_Impl {
    unsafe fn source_iids(&self, count: *mut u32, out: *mut *mut GUID) -> HRESULT {
        nothing(count, out)
    }
    unsafe fn source_class(&self, out: *mut *mut c_void) -> HRESULT {
        put(out, std::ptr::null_mut())
    }
    unsafe fn source_trust(&self, out: *mut i32) -> HRESULT {
        put(out, 0)
    }
}
impl IEffect_Impl for Vivid_Impl {
    unsafe fn effect_iids(&self, count: *mut u32, out: *mut *mut GUID) -> HRESULT {
        nothing(count, out)
    }
    unsafe fn effect_class(&self, out: *mut *mut c_void) -> HRESULT {
        put(out, std::ptr::null_mut())
    }
    unsafe fn effect_trust(&self, out: *mut i32) -> HRESULT {
        put(out, 0)
    }
    unsafe fn title(&self, out: *mut *mut c_void) -> HRESULT {
        // Un texto vacío de WinRT es un puntero nulo.
        put(out, std::ptr::null_mut())
    }
    unsafe fn set_name(&self, _: *mut c_void) -> HRESULT {
        S_OK
    }
}
impl IEffectDetail_Impl for Vivid_Impl {
    unsafe fn get_effect_id(&self, id: *mut GUID) -> HRESULT {
        put(id, SATURATION)
    }
    unsafe fn get_named_property_mapping(
        &self,
        _: PCWSTR,
        index: *mut u32,
        mapping: *mut i32,
    ) -> HRESULT {
        // Una sola propiedad, que se pasa tal cual.
        match put(index, 0) {
            S_OK => put(mapping, 1),
            e => e,
        }
    }
    unsafe fn get_property_count(&self, count: *mut u32) -> HRESULT {
        put(count, 1)
    }
    unsafe fn get_property(&self, index: u32, value: *mut *mut c_void) -> HRESULT {
        if index != 0 {
            return E_BOUNDS;
        }
        let made = PropertyValue::CreateSingle(self.amount);
        match made.and_then(|v| v.cast::<IPropertyValue>()) {
            Ok(v) => put(value, v.into_raw()),
            Err(e) => e.code(),
        }
    }
    unsafe fn get_source(&self, index: u32, source: *mut *mut c_void) -> HRESULT {
        if index != 0 {
            return E_BOUNDS;
        }
        put(source, self.source.clone().into_raw())
    }
    unsafe fn get_source_count(&self, count: *mut u32) -> HRESULT {
        put(count, 1)
    }
}
/// Un pincel con lo que hay detrás de la ventana, más vivo.
pub fn brush(c: &Compositor, amount: f32) -> Result<CompositionBrush> {
    unsafe {
        let class = HSTRING::from("Windows.UI.Composition.CompositionEffectSourceParameter");
        let factory: ISourceFactory = RoGetActivationFactory(&class)?;
        let name = HSTRING::from(BEHIND);
        let mut out = std::ptr::null_mut();
        // El texto se presta por lo que dura la llamada.
        factory
            .create(std::mem::transmute_copy(&name), &mut out)
            .ok()?;
        let source = IUnknown::from_raw(out).cast::<IEffectSource>()?;
        let effect: IEffect = Vivid {
            amount: amount.clamp(0., 2.),
            source,
        }
        .into();
        let shop: IWorkshop = c.cast()?;
        let mut out = std::ptr::null_mut();
        shop.create_effect_factory(effect.as_raw(), &mut out).ok()?;
        let made: CompositionEffectFactory = IUnknown::from_raw(out).cast()?;
        let brush = made.CreateBrush()?;
        brush.SetSourceParameter(&name, &c.CreateHostBackdropBrush()?)?;
        brush.cast()
    }
}
