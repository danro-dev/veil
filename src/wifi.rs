//! Sólo se consultan las redes al abrir el panel. Las claves quedan en Windows.
use crate::shell::{string, wide};
use std::ptr::{null, null_mut};
use windows_sys::{
    core::GUID,
    Win32::{Foundation::HANDLE, NetworkManagement::WiFi::*},
};

pub struct Network {
    pub ssid: String,
    pub quality: u32,
    pub connected: bool,
    pub saved: bool,
    profile: String,
    interface: GUID,
}
struct Client(HANDLE);
impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, null());
        }
    }
}
fn client() -> Result<Client, u32> {
    let mut h = null_mut();
    let code = unsafe { WlanOpenHandle(2, null(), &mut 0, &mut h) };
    if code == 0 {
        Ok(Client(h))
    } else {
        Err(code)
    }
}
pub type Networks = Result<Vec<Network>, u32>;
pub fn example() -> Vec<Network> {
    [tr!("Wi-Fi de casa"), tr!("Estudio"), tr!("Invitados")]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Network {
            ssid: name.into(),
            quality: 96 - i as u32 * 24,
            connected: i == 0,
            saved: i < 2,
            profile: String::new(),
            interface: GUID::from_u128(0),
        })
        .collect()
}
pub fn list() -> Networks {
    let h = client()?;
    let mut rows = vec![];
    unsafe {
        let mut interfaces = null_mut();
        let code = WlanEnumInterfaces(h.0, null(), &mut interfaces);
        if code != 0 {
            return Err(code);
        }
        let mut error = 0;
        for i in 0..(*interfaces).dwNumberOfItems as usize {
            let interface = (*std::ptr::addr_of!((*interfaces).InterfaceInfo)
                .cast::<WLAN_INTERFACE_INFO>()
                .add(i))
            .InterfaceGuid;
            let mut networks = null_mut();
            let code = WlanGetAvailableNetworkList(h.0, &interface, 0, null(), &mut networks);
            if code != 0 {
                error = code;
                continue;
            }
            for j in 0..(*networks).dwNumberOfItems as usize {
                let n = &*std::ptr::addr_of!((*networks).Network)
                    .cast::<WLAN_AVAILABLE_NETWORK>()
                    .add(j);
                let bytes = &n.dot11Ssid.ucSSID[..n.dot11Ssid.uSSIDLength.min(32) as usize];
                if bytes.is_empty() {
                    continue;
                }
                let profile = string(&n.strProfileName);
                rows.push(Network {
                    ssid: String::from_utf8_lossy(bytes).replace(char::is_control, " "),
                    quality: n.wlanSignalQuality.min(100),
                    connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                    saved: !profile.is_empty() && n.bNetworkConnectable != 0,
                    profile,
                    interface,
                });
            }
            WlanFreeMemory(networks.cast());
        }
        WlanFreeMemory(interfaces.cast());
        if rows.is_empty() && error != 0 {
            return Err(error);
        }
    }
    rows.sort_by_key(|n| (!n.connected, !n.saved, 100 - n.quality));
    Ok(rows)
}
pub fn connect(n: &Network) -> Result<(), u32> {
    if !n.saved || n.connected || crate::paths::tame() {
        return Err(87);
    }
    let h = client()?;
    let name = wide(&n.profile);
    let p = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: wlan_connection_mode_profile,
        strProfile: name.as_ptr(),
        dot11BssType: dot11_BSS_type_any,
        ..Default::default()
    };
    let code = unsafe { WlanConnect(h.0, &n.interface, &p, null()) };
    if code == 0 {
        Ok(())
    } else {
        Err(code)
    }
}
