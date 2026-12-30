//! Luz nocturna. Windows no da una forma pública de encenderla: su estado es un valor del registro
//! con un formato propio. Si algo de ese valor no es como se espera, no se lee ni se escribe.
use crate::wide;
use std::{
    ptr::null_mut,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::System::Registry::*;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";
/// Hasta la fecha del cambio, que Windows usa para saber cuál es el valor más nuevo.
const HEAD: [u8; 10] = [0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6];
/// Entre la fecha y el largo de la parte de adentro.
const BODY: [u8; 3] = [0x2a, 0x2b, 0x0e];
const STATE: [u8; 4] = [0x43, 0x42, 1, 0];
/// Está solo cuando la luz está encendida.
const ON: [u8; 2] = [0x10, 0];
const REST: [u8; 5] = [0xd0, 0x0a, 2, 0xc6, 0x14];
const TAIL: [u8; 3] = [0; 3];

/// Un número de siete bits por byte.
fn number(data: &[u8]) -> Option<(u64, &[u8])> {
    let mut value = 0;
    for (i, b) in data.iter().take(9).enumerate() {
        value |= u64::from(b & 127) << (7 * i);
        if b & 128 == 0 {
            return Some((value, &data[i + 1..]));
        }
    }
    None
}
fn put(out: &mut Vec<u8>, mut value: u64) {
    while value > 127 {
        out.push(value as u8 | 128);
        value >>= 7
    }
    out.push(value as u8)
}
/// Si está encendida, cuándo cambió y lo que hay que conservar.
fn split(data: &[u8]) -> Option<(bool, u64, &[u8])> {
    let (time, data) = number(data.strip_prefix(&HEAD)?)?;
    let (size, data) = number(data.strip_prefix(&BODY)?)?;
    let (inner, tail) = data.split_at_checked(size as usize)?;
    let inner = inner.strip_prefix(&STATE)?;
    let on = inner.strip_prefix(&ON);
    let rest = on.unwrap_or(inner);
    (tail == TAIL && rest.starts_with(&REST)).then_some((on.is_some(), time, rest))
}
fn change(data: &[u8], on: bool, now: u64) -> Option<Vec<u8>> {
    let (_, time, rest) = split(data)?;
    let mut inner = STATE.to_vec();
    if on {
        inner.extend(ON)
    }
    inner.extend(rest);
    let mut out = HEAD.to_vec();
    put(&mut out, now.max(time + 1));
    out.extend(BODY);
    put(&mut out, inner.len() as u64);
    out.extend(inner);
    out.extend(TAIL);
    Some(out)
}
fn load() -> Option<Vec<u8>> {
    let (mut data, mut size) = (vec![0u8; 256], 256);
    let done = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(KEY).as_ptr(),
            wide("Data").as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    data.truncate(size as usize);
    (done == 0).then_some(data)
}
/// Nada si este Windows no la tiene, o la guarda de otra forma.
pub fn read() -> Option<bool> {
    split(&load()?).map(|v| v.0)
}
pub fn set(on: bool) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |d| d.as_secs());
    let Some(data) = load().and_then(|d| change(&d, on, now)) else {
        return;
    };
    let (path, mut key) = (wide(KEY), null_mut());
    unsafe {
        // Solo si ya existe: crearlo sería inventarle un estado a Windows.
        if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_SET_VALUE, &mut key) == 0 {
            RegSetValueExW(
                key,
                wide("Data").as_ptr(),
                0,
                REG_BINARY,
                data.as_ptr(),
                data.len() as u32,
            );
            RegCloseKey(key);
        }
    }
}
#[cfg(test)]
mod test {
    use super::*;
    /// Un valor real, apagada.
    const OFF: [u8; 41] = [
        0x43, 0x42, 0x01, 0x00, 0x0a, 0x02, 0x01, 0x00, 0x2a, 0x06, 0xec, 0xb1, 0xbb, 0xd9, 0x06,
        0x2a, 0x2b, 0x0e, 0x13, 0x43, 0x42, 0x01, 0x00, 0xd0, 0x0a, 0x02, 0xc6, 0x14, 0xd9, 0x9e,
        0xc6, 0xe0, 0xaa, 0x96, 0xe5, 0xee, 0x01, 0x00, 0x00, 0x00, 0x00,
    ];
    #[test]
    fn turns_on_and_back() {
        let (on, time, _) = split(&OFF).unwrap();
        assert!(!on);
        let lit = change(&OFF, true, time + 60).unwrap();
        assert_eq!((lit.len(), lit[18], &lit[23..25]), (43, 0x15, &ON[..]));
        let (on, later, _) = split(&lit).unwrap();
        assert!(on && later == time + 60);
        let mut dark = change(&lit, false, time + 90).unwrap();
        dark[10..15].copy_from_slice(&OFF[10..15]);
        assert_eq!(dark, OFF);
        // Con el reloj atrasado igual queda como el más nuevo.
        assert_eq!(split(&change(&OFF, true, 0).unwrap()).unwrap().1, time + 1);
    }
    #[test]
    fn leaves_alone_what_it_does_not_know() {
        for i in (0..10).chain(15..28).chain(38..41) {
            let mut other = OFF;
            other[i] ^= 0x41;
            assert!(change(&other, true, 1).is_none(), "{i}");
        }
        for n in 0..OFF.len() {
            assert!(split(&OFF[..n]).is_none(), "{n}")
        }
    }
}
