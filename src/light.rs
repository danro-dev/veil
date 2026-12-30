//! Brillo de las pantallas: el panel propio por WMI y los monitores externos por DDC/CI.
//! Los dos tardan: solo desde un hilo aparte.
use crate::wide;
use windows::{
    core::{Result, BSTR, HSTRING, PCWSTR},
    Win32::System::{Com::*, Variant::VARIANT, Wmi::*},
};
use windows_sys::Win32::{Devices::Display::*, Graphics::Gdi::HMONITOR};

/// Identificador del panel propio. Los externos llevan el de su monitor.
const PANEL: &str = "panel";
/// Código de brillo en la norma de los monitores.
const LUMINANCE: u8 = 0x10;
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub id: String,
    pub name: String,
    pub value: u8,
}
pub fn service() -> Result<IWbemServices> {
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let none = BSTR::new();
        let s = locator.ConnectServer(
            &BSTR::from(r"root\WMI"),
            &none,
            &none,
            &none,
            0,
            &none,
            None,
        )?;
        // 10 y 0: autenticación de Windows, sin autorización aparte.
        CoSetProxyBlanket(
            &s,
            10,
            0,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        Ok(s)
    }
}
/// La primera fila de una consulta.
fn first(s: &IWbemServices, query: &str) -> Option<IWbemClassObject> {
    unsafe {
        let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
        let rows = s
            .ExecQuery(&BSTR::from("WQL"), &BSTR::from(query), flags, None)
            .ok()?;
        let (mut row, mut n) = ([None], 0);
        let _ = rows.Next(2000, &mut row, &mut n);
        row[0].take().filter(|_| n > 0)
    }
}
pub fn field(row: &IWbemClassObject, name: &str) -> Option<VARIANT> {
    let mut v = VARIANT::default();
    unsafe { row.Get(&HSTRING::from(name), 0, &mut v, None, None) }.ok()?;
    Some(v)
}
pub fn percent(v: &VARIANT) -> Option<u8> {
    let n = u32::try_from(v).ok()?;
    Some(n.min(100) as u8)
}
fn panel(s: &IWbemServices) -> Option<u8> {
    let query = "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active = TRUE";
    percent(&field(&first(s, query)?, "CurrentBrightness")?)
}
fn set_panel(s: &IWbemServices, value: u8) -> Result<()> {
    unsafe {
        let gone = || windows::core::Error::from(windows::Win32::Foundation::E_FAIL);
        let query = "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active = TRUE";
        let row = first(s, query).ok_or_else(gone)?;
        let path = BSTR::try_from(&field(&row, "__PATH").ok_or_else(gone)?)?;
        let mut class = None;
        let name = BSTR::from("WmiMonitorBrightnessMethods");
        s.GetObject(
            &name,
            WBEM_GENERIC_FLAG_TYPE(0),
            None,
            Some(&mut class),
            None,
        )?;
        let method = wide("WmiSetBrightness");
        let mut input = None;
        let class = class.ok_or_else(gone)?;
        class.GetMethod(PCWSTR(method.as_ptr()), 0, &mut input, std::ptr::null_mut())?;
        let input = input.ok_or_else(gone)?.SpawnInstance(0)?;
        // En segundos: cero lo cambia enseguida.
        for (name, v) in [("Timeout", 0i32), ("Brightness", value.min(100) as i32)] {
            input.Put(&HSTRING::from(name), 0, &VARIANT::from(v), 0)?
        }
        let method = BSTR::from("WmiSetBrightness");
        s.ExecMethod(
            &path,
            &method,
            WBEM_GENERIC_FLAG_TYPE(0),
            None,
            &input,
            None,
            None,
        )
    }
}
/// Recorre los monitores físicos de cada pantalla mientras `f` devuelva verdadero.
fn monitors(mut f: impl FnMut(String, String, windows_sys::Win32::Foundation::HANDLE) -> bool) {
    for (i, d) in crate::displays().into_iter().enumerate() {
        unsafe {
            let (h, mut n) = (d.id as HMONITOR, 0);
            if GetNumberOfPhysicalMonitorsFromHMONITOR(h, &mut n) == 0 || n == 0 {
                continue;
            }
            let mut list = vec![PHYSICAL_MONITOR::default(); n as usize];
            if GetPhysicalMonitorsFromHMONITOR(h, n, list.as_mut_ptr()) == 0 {
                continue;
            }
            let more = list.iter().enumerate().all(|(j, m)| {
                let id = format!("{}#{j}", crate::monitor_key(d.id));
                f(
                    id,
                    say!("Pantalla {}", "Display {}", i + 1),
                    m.hPhysicalMonitor,
                )
            });
            DestroyPhysicalMonitors(n, list.as_ptr());
            if !more {
                return;
            }
        }
    }
}
/// Brillo y máximo de un monitor. Nada si no responde: muchos no lo hacen.
unsafe fn external(h: windows_sys::Win32::Foundation::HANDLE) -> Option<(u32, u32)> {
    let (mut kind, mut now, mut max) = (0, 0, 0);
    let done = GetVCPFeatureAndVCPFeatureReply(h, LUMINANCE, &mut kind, &mut now, &mut max);
    (done != 0 && max > 0).then_some((now.min(max), max))
}
#[derive(Default)]
pub struct Lights {
    wmi: Option<IWbemServices>,
    outside: Vec<Light>,
}
impl Lights {
    /// `deep` vuelve a preguntar a los monitores externos, que es lo lento.
    pub fn read(&mut self, deep: bool) -> Vec<Light> {
        if self.wmi.is_none() {
            self.wmi = service().ok()
        }
        let own = self.wmi.as_ref().and_then(panel).map(|value| Light {
            id: PANEL.into(),
            name: tr!("Brillo").into(),
            value,
        });
        if deep {
            let mut found = vec![];
            monitors(|id, name, h| {
                if let Some((now, max)) = unsafe { external(h) } {
                    let value = (now * 100 / max) as u8;
                    found.push(Light { id, name, value })
                }
                true
            });
            self.outside = found
        }
        own.into_iter()
            .chain(self.outside.iter().cloned())
            .collect()
    }
    pub fn set(&mut self, id: &str, value: u8) -> bool {
        if id == PANEL {
            return self
                .wmi
                .as_ref()
                .is_some_and(|s| set_panel(s, value).is_ok());
        }
        let mut done = false;
        monitors(|other, _, h| {
            if other != id {
                return true;
            }
            unsafe {
                if let Some((_, max)) = external(h) {
                    done = SetVCPFeature(h, LUMINANCE, value.min(100) as u32 * max / 100) != 0
                }
            }
            false
        });
        if let Some(l) = self.outside.iter_mut().find(|l| l.id == id && done) {
            l.value = value
        }
        done
    }
}
/// Avisa cada cambio de brillo del panel, lo haya hecho quien lo haya hecho, hasta que `stop`
/// devuelva verdadero. No consulta: espera el aviso de Windows.
pub fn listen(stop: impl Fn() -> bool, tell: impl Fn(u8)) {
    unsafe {
        let Ok(s) = service() else { return };
        let query = BSTR::from("SELECT * FROM WmiMonitorBrightnessEvent");
        let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
        let Ok(events) = s.ExecNotificationQuery(&BSTR::from("WQL"), &query, flags, None) else {
            return;
        };
        while !stop() {
            let (mut row, mut n) = ([None], 0);
            let _ = events.Next(5000, &mut row, &mut n);
            if let Some(v) = row[0].take().and_then(|r| field(&r, "Brightness")) {
                if let Some(v) = percent(&v) {
                    tell(v)
                }
            }
        }
    }
}
