//! Receta probada: consulta el índice de Windows por nombre de archivo mediante ADODB.
//! Solo imprime recuentos y tiempos. El texto del usuario se filtra antes de formar la consulta.
use std::time::Instant;
use windows::{
    core::*,
    Win32::System::{Com::*, Variant::*},
};
const LCID: u32 = 0x0400;
fn call(o: &IDispatch, name: &str, kind: DISPATCH_FLAGS, args: &[VARIANT]) -> Result<VARIANT> {
    unsafe {
        let name = HSTRING::from(name);
        let mut id = 0;
        o.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(name.as_ptr()), 1, LCID, &mut id)?;
        // IDispatch recibe los argumentos en orden inverso.
        let mut args: Vec<VARIANT> = args.iter().rev().cloned().collect();
        let p = DISPPARAMS {
            rgvarg: args.as_mut_ptr(),
            cArgs: args.len() as u32,
            ..Default::default()
        };
        let mut out = VARIANT::default();
        o.Invoke(
            id,
            &GUID::zeroed(),
            LCID,
            kind,
            &p,
            Some(&mut out),
            None,
            None,
        )?;
        Ok(out)
    }
}
fn object(v: &VARIANT) -> Result<IDispatch> {
    IDispatch::try_from(v)
}
/// Letras, números, espacio, punto, guion y guion bajo. Nada que cierre la cadena ni sea comodín.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || " .-".contains(*c))
        .take(64)
        .collect()
}
fn find(db: &IDispatch, text: &str) -> Result<Vec<String>> {
    let sql = format!("SELECT TOP 20 System.ItemPathDisplay FROM SystemIndex WHERE SCOPE='file:' AND System.FileName LIKE '{}%'", clean(text));
    let rows = object(&call(
        db,
        "Execute",
        DISPATCH_METHOD,
        &[BSTR::from(sql).into()],
    )?)?;
    let mut out = vec![];
    while !bool::try_from(&call(&rows, "EOF", DISPATCH_PROPERTYGET, &[])?)? {
        let fields = object(&call(&rows, "Fields", DISPATCH_PROPERTYGET, &[])?)?;
        let field = object(&call(
            &fields,
            "Item",
            DISPATCH_PROPERTYGET,
            &[0i32.into()],
        )?)?;
        out.push(BSTR::try_from(&call(&field, "Value", DISPATCH_PROPERTYGET, &[])?)?.to_string());
        call(&rows, "MoveNext", DISPATCH_METHOD, &[])?;
    }
    Ok(out)
}
fn main() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let db: IDispatch =
        unsafe { CoCreateInstance(&CLSIDFromProgID(w!("ADODB.Connection"))?, None, CLSCTX_ALL)? };
    let t = Instant::now();
    call(
        &db,
        "Open",
        DISPATCH_METHOD,
        &[
            BSTR::from("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';")
                .into(),
        ],
    )?;
    println!("abierta en {:?}", t.elapsed());
    for q in ["doc", "re", "a'; x%"] {
        let t = Instant::now();
        println!("{} resultados en {:?}", find(&db, q)?.len(), t.elapsed());
    }
    call(&db, "Close", DISPATCH_METHOD, &[])?;
    Ok(())
}
