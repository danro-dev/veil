//! Volumen general. Un hilo guarda el control de Core Audio y Windows le avisa cada cambio.
use crate::events;
use std::sync::{
    mpsc::{channel, Sender},
    Arc, Mutex,
};
use windows::{
    core::{implement, Result, GUID, PCWSTR},
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{Endpoints::*, *},
        System::Com::*,
    },
};

/// Marca los cambios hechos desde VEIL para distinguirlos de los del teclado o de otra aplicación.
const OWN: GUID = GUID::from_u128(0x5645494c_0815_4c56_8f2d_4e1d3a6b7c90);
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Set(u8),
    Step(i32),
    Mute,
    /// Cambió la salida predeterminada.
    Again,
    End,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub value: u8,
    pub muted: bool,
}
#[derive(Default)]
struct Shared {
    now: Option<Sound>,
    /// Hubo un cambio sin mirar y si lo hizo VEIL.
    fresh: Option<bool>,
    /// Pasó a sonar por otro lado: su nombre y si son auriculares.
    moved: Option<(String, bool)>,
}
type Latest = Arc<Mutex<Shared>>;
fn put(latest: &Latest, now: Option<Sound>, own: Option<bool>, dock: isize) {
    if let Ok(mut s) = latest.lock() {
        if s.now == now {
            return;
        }
        s.now = now;
        if let Some(own) = own {
            // Varios cambios juntos: alcanza con que uno sea propio.
            s.fresh = Some(own || s.fresh == Some(true))
        }
    }
    events::ready(dock)
}
#[implement(IAudioEndpointVolumeCallback)]
struct Ear {
    latest: Latest,
    dock: isize,
}
impl IAudioEndpointVolumeCallback_Impl for Ear_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { data.as_ref() } {
            let now = Sound {
                value: (d.fMasterVolume * 100.).round() as u8,
                muted: d.bMuted.as_bool(),
            };
            let own = d.guidEventContext == OWN;
            put(&self.latest, Some(now), Some(own), self.dock)
        }
        Ok(())
    }
}
/// Avisa cuando se elige otra salida, para seguir a la nueva.
#[implement(IMMNotificationClient)]
struct Outputs(Sender<Order>);
impl IMMNotificationClient_Impl for Outputs_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia {
            let _ = self.0.send(Order::Again);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
/// La salida predeterminada con el aviso puesto. Al soltarla lo quita.
struct Output {
    volume: IAudioEndpointVolume,
    ear: IAudioEndpointVolumeCallback,
}
impl Output {
    unsafe fn open(all: &IMMDeviceEnumerator, latest: &Latest, dock: isize) -> Result<Self> {
        let volume: IAudioEndpointVolume = all
            .GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)?;
        let latest = latest.clone();
        let ear: IAudioEndpointVolumeCallback = Ear { latest, dock }.into();
        volume.RegisterControlChangeNotify(&ear)?;
        Ok(Self { volume, ear })
    }
    unsafe fn read(&self) -> Result<Sound> {
        Ok(Sound {
            value: (self.volume.GetMasterVolumeLevelScalar()? * 100.).round() as u8,
            muted: self.volume.GetMute()?.as_bool(),
        })
    }
    unsafe fn obey(&self, order: Order) -> Result<()> {
        let v = &self.volume;
        match order {
            Order::Mute => v.SetMute(!v.GetMute()?.as_bool(), &OWN),
            Order::Set(n) => v.SetMasterVolumeLevelScalar(n.min(100) as f32 / 100., &OWN),
            Order::Step(n) => {
                let to = v.GetMasterVolumeLevelScalar()? + n as f32 / 100.;
                v.SetMasterVolumeLevelScalar(to.clamp(0., 1.), &OWN)
            }
            Order::Again | Order::End => Ok(()),
        }
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.ear);
        }
    }
}
pub struct Audio {
    orders: Sender<Order>,
    latest: Latest,
}
impl Audio {
    pub fn new(dock: isize) -> Self {
        let (orders, work) = channel();
        let latest = Latest::default();
        let (own, back) = (latest.clone(), orders.clone());
        std::thread::spawn(move || unsafe {
            let ready = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let _: Result<()> = (|| {
                let all: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
                let watch: IMMNotificationClient = Outputs(back).into();
                all.RegisterEndpointNotificationCallback(&watch)?;
                let mut out = Output::open(&all, &own, dock).ok();
                let tell = |out: &Option<Output>| {
                    let now = out.as_ref().and_then(|o| o.read().ok());
                    put(&own, now, None, dock)
                };
                tell(&out);
                while let Ok(order) = work.recv() {
                    match order {
                        Order::End => break,
                        Order::Again => {
                            drop(out.take());
                            out = Output::open(&all, &own, dock).ok();
                            tell(&out);
                            let name = crate::output::current();
                            if let (Some(name), Ok(mut s)) = (name, own.lock()) {
                                s.moved = Some((name, crate::output::worn()))
                            }
                            events::ready(dock)
                        }
                        order => {
                            if let Some(o) = &out {
                                let _ = o.obey(order);
                            }
                        }
                    }
                }
                drop(out);
                all.UnregisterEndpointNotificationCallback(&watch)
            })();
            if ready {
                CoUninitialize()
            }
        });
        Self { orders, latest }
    }
    pub fn send(&self, order: Order) {
        if crate::paths::tame() && order != Order::End {
            return;
        }
        let _ = self.orders.send(order);
    }
    pub fn now(&self) -> Option<Sound> {
        self.latest.lock().ok()?.now
    }
    /// La salida a la que se pasó desde la última vez.
    pub fn moved(&self) -> Option<(String, bool)> {
        self.latest.lock().ok()?.moved.take()
    }
    /// Si hubo un cambio desde la última vez y si lo hizo VEIL.
    pub fn fresh(&self) -> Option<bool> {
        self.latest.lock().ok()?.fresh.take()
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        // El propio hilo guarda un canal para los avisos: cerrarlo no alcanza.
        self.send(Order::End)
    }
}
