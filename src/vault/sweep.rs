//! Borra de una vez las claves guardadas. Aparte, porque el instalador también desinstala y no lleva
//! lo demás de VEIL.
use std::ptr::null_mut;
use windows_sys::Win32::Security::Credentials::*;

/// Todas las que empiezan así.
pub fn all(prefix: &str) {
    let filter: Vec<u16> = format!("{prefix}*").encode_utf16().chain([0]).collect();
    let (mut count, mut list) = (0, null_mut());
    unsafe {
        if CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut list) == 0 {
            return;
        }
        for i in 0..count as usize {
            let c = *list.add(i);
            if !(*c).TargetName.is_null() && (*c).Type == CRED_TYPE_GENERIC {
                CredDeleteW((*c).TargetName, CRED_TYPE_GENERIC, 0);
            }
        }
        CredFree(list.cast());
    }
}
