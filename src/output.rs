//! Por dónde suena y por dónde se habla. Windows deja leerlo, pero no da una forma pública de
//! elegirlo: se usa la misma interna que otros programas de sonido y se comprueba leyendo de nuevo.
use std::{
    ffi::c_void,
    ptr::null_mut,
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::Duration,
};
use windows::{
    core::{interface, IUnknown, IUnknown_Vtbl, Result, BSTR, GUID, HRESULT, PCWSTR, PWSTR},
    Win32::{
        Foundation::PROPERTYKEY,
        Media::{Audio::*, KernelStreaming::*},
        System::Com::{StructuredStorage::PROPVARIANT, *},
    },
};

const NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};
/// Une las partes de un mismo aparato.
const CONTAINER: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c),
    pid: 2,
};
const CHOOSER: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
/// Solo se usa la última; las otras ocupan su lugar en la tabla.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn mix_format(&self) -> HRESULT;
    unsafe fn device_format(&self) -> HRESULT;
    unsafe fn reset_format(&self) -> HRESULT;
    unsafe fn set_format(&self) -> HRESULT;
    unsafe fn period(&self) -> HRESULT;
    unsafe fn set_period(&self) -> HRESULT;
    unsafe fn share_mode(&self) -> HRESULT;
    unsafe fn set_share_mode(&self) -> HRESULT;
    unsafe fn value(&self) -> HRESULT;
    unsafe fn set_value(&self) -> HRESULT;
    unsafe fn set_default(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
/// Una salida o un micrófono.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct End {
    pub id: String,
    pub name: String,
    pub chosen: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub outputs: Vec<End>,
    pub inputs: Vec<End>,
    /// El que Windows no quiso poner.
    pub refused: Option<String>,
}
unsafe fn devices() -> Result<IMMDeviceEnumerator> {
    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)
}
unsafe fn take(text: PWSTR) -> String {
    let out = text.to_string().unwrap_or_default();
    CoTaskMemFree(Some(text.0 as *const c_void));
    out
}
unsafe fn property(d: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    let value: PROPVARIANT = d.OpenPropertyStore(STGM_READ).ok()?.GetValue(key).ok()?;
    Some(BSTR::try_from(&value).ok()?.to_string()).filter(|s| !s.is_empty())
}
unsafe fn list(all: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Vec<End>> {
    let chosen = all.GetDefaultAudioEndpoint(flow, eMultimedia);
    let chosen = chosen.and_then(|d| Ok(take(d.GetId()?))).ok();
    let found = all.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
    let mut out = vec![];
    for i in 0..found.GetCount()? {
        let d = found.Item(i)?;
        let id = take(d.GetId()?);
        out.push(End {
            chosen: chosen.as_ref() == Some(&id),
            name: property(&d, &NAME).unwrap_or_else(|| tr!("Sin nombre").into()),
            id,
        })
    }
    Ok(out)
}
unsafe fn read() -> Result<State> {
    let all = devices()?;
    Ok(State {
        outputs: list(&all, eRender)?,
        inputs: list(&all, eCapture)?,
        refused: None,
    })
}
/// Nombre de la salida en uso.
pub fn current() -> Option<String> {
    unsafe {
        let d = devices()
            .and_then(|all| all.GetDefaultAudioEndpoint(eRender, eMultimedia))
            .ok()?;
        property(&d, &NAME)
    }
}
/// Si la salida en uso son auriculares.
pub fn worn() -> bool {
    const FORM: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
        pid: 0,
    };
    let form = || unsafe {
        let d = devices()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        u32::try_from(&d.OpenPropertyStore(STGM_READ)?.GetValue(&FORM)?)
    };
    let kinds = [Headphones, Headset].map(|k| k.0 as u32);
    form().is_ok_and(|v| kinds.contains(&v))
}
unsafe fn choose(id: &str) -> Result<()> {
    let own: IPolicyConfig = CoCreateInstance(&CHOOSER, None, CLSCTX_ALL)?;
    let id = crate::wide(id);
    for role in [eConsole, eMultimedia, eCommunications] {
        own.set_default(PCWSTR(id.as_ptr()), role).ok()?
    }
    Ok(())
}
/// Las partes de sonido de un aparato Bluetooth: música, llamadas y micrófono van aparte.
unsafe fn parts(container: &str, address: &str) -> Result<Vec<IKsControl>> {
    let own = |s: &str| s.trim_matches(['{', '}']).to_uppercase();
    let container = own(container);
    let all = devices()?;
    let found = all.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
    let one = |i| -> Result<Option<IKsControl>> {
        let d = found.Item(i)?;
        let shape: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?;
        let far = take(shape.GetConnector(0)?.GetDeviceIdConnectedTo()?);
        let name = far.to_uppercase();
        let same = property(&d, &CONTAINER).is_some_and(|c| own(&c) == container);
        if !name.contains("BTH") || !same && !name.contains(address) {
            return Ok(None);
        }
        let far = crate::wide(&far);
        let part = all.GetDevice(PCWSTR(far.as_ptr()))?;
        Ok(Some(part.Activate(CLSCTX_ALL, None)?))
    };
    Ok((0..found.GetCount()?)
        .filter_map(|i| one(i).ok().flatten())
        .collect())
}
/// Le pide a un aparato Bluetooth de sonido que se conecte o se desconecte. Devuelve cuántas de sus
/// partes lo aceptaron: ninguna es que Windows no lo tiene como aparato de sonido.
pub fn link(container: &str, address: &str, on: bool) -> Result<usize> {
    let what = if on {
        KSPROPERTY_ONESHOT_RECONNECT
    } else {
        KSPROPERTY_ONESHOT_DISCONNECT
    };
    let order = KSIDENTIFIER {
        Anonymous: KSIDENTIFIER_0 {
            Anonymous: KSIDENTIFIER_0_0 {
                Set: KSPROPSETID_BtAudio,
                Id: what.0 as u32,
                Flags: KSPROPERTY_TYPE_GET,
            },
        },
    };
    let size = size_of::<KSIDENTIFIER>() as u32;
    unsafe {
        let ask = |p: &IKsControl| p.KsProperty(&order, size, null_mut(), 0, &mut 0);
        let parts = parts(container, address)?;
        Ok(parts.iter().filter(|p| ask(p).is_ok()).count())
    }
}
/// Cuántas partes tiene, sin pedirles nada.
#[cfg(test)]
pub fn count(container: &str, address: &str) -> usize {
    unsafe { parts(container, address) }.map_or(0, |p| p.len())
}
/// La lista con su página abierta. Al soltarla deja de leer.
pub struct Watch {
    orders: Sender<String>,
    state: Arc<Mutex<State>>,
}
impl Watch {
    pub fn new(dock: isize) -> Self {
        let (orders, work) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let out = state.clone();
        std::thread::spawn(move || unsafe {
            let ready = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            Self::run(&work, &out, dock);
            if ready {
                CoUninitialize()
            }
        });
        Self { orders, state }
    }
    unsafe fn run(work: &Receiver<String>, out: &Mutex<State>, dock: isize) {
        let mut refused = None;
        loop {
            let mut now = read().unwrap_or_default();
            now.refused.clone_from(&refused);
            let mut last = out.lock().unwrap_or_else(|e| e.into_inner());
            let fresh = *last != now;
            *last = now;
            drop(last);
            if fresh {
                crate::events::ready(dock)
            }
            match work.recv_timeout(Duration::from_secs(1)) {
                Ok(id) => {
                    let id = work.try_iter().last().unwrap_or(id);
                    let _ = choose(&id);
                    // Lo que vale es lo que Windows dice después.
                    let now = read().unwrap_or_default();
                    let mut all = now.outputs.iter().chain(&now.inputs);
                    refused = all
                        .find(|e| e.id == id && !e.chosen)
                        .map(|e| e.name.clone())
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
    pub fn choose(&self, id: &str) {
        if crate::paths::tame() {
            return;
        }
        let _ = self.orders.send(id.into());
    }
    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
}
/// Datos inventados para las vistas previas y las pruebas.
pub fn sample() -> State {
    let one = |name: &str, chosen| End {
        id: name.into(),
        name: name.into(),
        chosen,
    };
    State {
        outputs: vec![
            one(tr!("Parlantes (Realtek Audio)"), false),
            one(tr!("Auriculares (Estéreo)"), true),
            one("Monitor (HDMI)", false),
        ],
        inputs: vec![
            one(tr!("Micrófono (Realtek Audio)"), true),
            one(tr!("Micrófono de los auriculares"), false),
        ],
        refused: None,
    }
}
#[cfg(test)]
mod test {
    use super::*;
    /// Poner la que ya está puesta no cambia nada en el equipo, y prueba la interna de verdad.
    #[test]
    #[ignore = "habla con el sonido del equipo"]
    fn chooses_the_one_in_use() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let before = read().unwrap();
            println!("{before:#?}");
            for e in before.outputs.iter().chain(&before.inputs) {
                if e.chosen {
                    choose(&e.id).unwrap()
                }
            }
            assert_eq!(read().unwrap(), before);
        }
    }
}
