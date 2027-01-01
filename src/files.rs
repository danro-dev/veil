//! Búsqueda de archivos con el índice de Windows. Solo lectura y en su propio hilo.
use crate::events;
use std::{
    path::Path,
    sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};
use windows::{
    core::{w, Result, BSTR, GUID, HSTRING, PCWSTR},
    Win32::{
        System::{Com::*, Variant::VARIANT},
        UI::Shell::{
            ILClone, ILFindLastID, ILFree, SHFileOperationW, SHOpenFolderAndSelectItems,
            SHParseDisplayName, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
            FO_DELETE, SHFILEOPSTRUCTW,
        },
    },
};

const LCID: u32 = 0x0400;
/// Se busca cuando se deja de escribir este tiempo.
const REST: Duration = Duration::from_millis(120);
/// A partir de acá conviene decir que se sigue buscando.
pub const SLOW: Duration = Duration::from_millis(300);
const SHOWN: usize = 20;

pub fn call(o: &IDispatch, name: &str, kind: DISPATCH_FLAGS, args: &[VARIANT]) -> Result<VARIANT> {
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
pub fn object(v: &VARIANT) -> Result<IDispatch> {
    IDispatch::try_from(v)
}
/// Letras, números, espacio, punto y guion. Es una lista de lo permitido: nada que cierre la
/// cadena ni sea comodín.
fn clean(s: &str) -> String {
    let kept: String = s
        .chars()
        .map(|c| if c == '_' { ' ' } else { c })
        .filter(|c| c.is_alphanumeric() || " .-".contains(*c))
        .take(64)
        .collect();
    kept.trim().into()
}
/// La consulta de un texto, o nada si es demasiado corto.
fn sql(text: &str, inside: bool) -> Option<String> {
    let text = clean(text);
    // Un signo suelto no es una palabra para el índice.
    let words: Vec<_> = text
        .split_whitespace()
        .filter(|w| w.contains(char::is_alphanumeric))
        .collect();
    if text.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
        return None;
    }
    let all = words
        .iter()
        .map(|w| format!("\"{w}*\""))
        .collect::<Vec<_>>()
        .join(" AND ");
    let place = if inside {
        "System.Search.Contents"
    } else {
        "System.FileName"
    };
    Some(format!(
        "SELECT TOP 80 System.ItemPathDisplay FROM SystemIndex WHERE SCOPE='file:' \
         AND CONTAINS({place}, '{all}') ORDER BY System.DateModified DESC"
    ))
}
fn find(db: &IDispatch, sql: String) -> Result<Vec<String>> {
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
        let value = call(&field, "Value", DISPATCH_PROPERTYGET, &[])?;
        if let Ok(path) = BSTR::try_from(&value) {
            out.push(path.to_string())
        }
        call(&rows, "MoveNext", DISPATCH_METHOD, &[])?;
    }
    Ok(out)
}
fn connect() -> Result<IDispatch> {
    let db: IDispatch =
        unsafe { CoCreateInstance(&CLSIDFromProgID(w!("ADODB.Connection"))?, None, CLSCTX_ALL)? };
    let to = "Provider=Search.CollatorDSO;Extended Properties='Application=Windows';";
    call(&db, "Open", DISPATCH_METHOD, &[BSTR::from(to).into()])?;
    Ok(db)
}
/// Si está dentro de una carpeta excluida. Compara por partes: `C:\Ab` no incluye `C:\Abc`.
fn skipped(path: &str, skip: &[String]) -> bool {
    let lower = |s: &str| s.to_lowercase();
    let path = lower(path);
    skip.iter()
        .any(|s| Path::new(&path).starts_with(lower(s.trim_end_matches('\\'))))
}
/// Lo que ya estaba conserva su lugar y lo nuevo va al final.
pub fn settle(old: &[String], new: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = old.iter().filter(|p| new.contains(p)).cloned().collect();
    out.extend(new.into_iter().filter(|p| !old.contains(p)));
    out
}

struct Ask {
    number: u64,
    text: String,
    inside: bool,
    skip: Vec<String>,
}
/// Las rutas encontradas, o nada si el servicio de Windows no responde.
type Answer = (u64, Option<Vec<String>>);
#[derive(Default)]
pub struct Files {
    ask: Option<(Sender<Ask>, Receiver<Answer>)>,
    number: u64,
    since: Option<Instant>,
    query: (String, bool),
    pub rows: Vec<String>,
    /// La búsqueda de Windows está apagada o falló.
    pub off: bool,
}
impl Files {
    /// Pide una búsqueda. Mientras llega se conserva lo que todavía coincide.
    pub fn seek(&mut self, text: &str, inside: bool, skip: &[String], dock: isize) {
        if self.query == (text.to_owned(), inside) {
            return;
        }
        self.query = (text.into(), inside);
        let words = crate::rank::fold(&clean(text));
        self.rows.retain(|path| {
            let name = Path::new(path).file_name().unwrap_or_default();
            let name = crate::rank::fold(&name.to_string_lossy());
            !words.is_empty() && !inside && words.split_whitespace().all(|w| name.contains(w))
        });
        self.number += 1;
        self.since = None;
        if sql(text, inside).is_none() {
            return;
        }
        self.since = Some(Instant::now());
        let (send, _) = self.ask.get_or_insert_with(|| start(dock));
        let _ = send.send(Ask {
            number: self.number,
            text: text.into(),
            inside,
            skip: skip.to_vec(),
        });
    }
    /// Cierra la conexión y olvida lo encontrado.
    pub fn stop(&mut self) {
        *self = Self {
            number: self.number,
            ..Default::default()
        }
    }
    pub fn waiting(&self) -> bool {
        self.since.is_some()
    }
    pub fn slow(&self) -> bool {
        self.since.is_some_and(|t| t.elapsed() >= SLOW)
    }
    /// Toma la última respuesta. Devuelve si cambió algo.
    pub fn settle(&mut self) -> bool {
        let Some((_, answers)) = &self.ask else {
            return false;
        };
        let last = answers.try_iter().filter(|a| a.0 == self.number).last();
        let Some((_, found)) = last else {
            return false;
        };
        self.since = None;
        self.off = found.is_none();
        self.rows = settle(&self.rows, found.unwrap_or_default());
        true
    }
}
fn start(dock: isize) -> (Sender<Ask>, Receiver<Answer>) {
    let (send, asks) = channel::<Ask>();
    let (reply, answers) = channel();
    std::thread::spawn(move || unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let mut db = None;
        while let Ok(mut ask) = asks.recv() {
            // Solo importa lo último que se escribió.
            loop {
                match asks.recv_timeout(REST) {
                    Ok(newer) => ask = newer,
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            let found = search(&mut db, &ask);
            if reply.send((ask.number, found)).is_err() {
                break;
            }
            events::ready(dock)
        }
        if let Some(db) = db.take() {
            let _ = call(&db, "Close", DISPATCH_METHOD, &[]);
        }
        if ready {
            CoUninitialize()
        }
    });
    (send, answers)
}
fn search(db: &mut Option<IDispatch>, ask: &Ask) -> Option<Vec<String>> {
    // Una conexión vieja puede haber quedado cortada: se prueba una vez más con otra.
    for _ in 0..2 {
        if db.is_none() {
            *db = Some(connect().ok()?)
        }
        match find(db.as_ref()?, sql(&ask.text, ask.inside)?) {
            Ok(mut list) => {
                list.retain(|p| !skipped(p, &ask.skip));
                list.truncate(SHOWN);
                return Some(list);
            }
            Err(_) => *db = None,
        }
    }
    None
}
/// Abrirlo ejecuta algo: se pide confirmar.
pub fn runs(path: &str) -> bool {
    let kind = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    matches!(
        kind.as_deref(),
        Some(
            "exe"
                | "com"
                | "bat"
                | "cmd"
                | "ps1"
                | "msi"
                | "msix"
                | "vbs"
                | "vbe"
                | "js"
                | "jse"
                | "wsf"
                | "hta"
                | "scr"
                | "reg"
                | "lnk"
                | "url"
                | "jar"
                | "py"
                | "pyw"
        )
    )
}
/// Manda una carpeta a la Papelera. Devuelve si se pudo; nunca borra de verdad.
pub fn recycle(path: &Path) -> bool {
    if crate::paths::tame() {
        return false;
    }
    // Termina en dos ceros: la Shell espera una lista.
    let mut from = crate::wide(&path.to_string_lossy());
    from.push(0);
    let mut order = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut order) == 0 && !order.fAnyOperationsAborted.as_bool() }
}
/// Muestra el archivo elegido dentro de su carpeta.
pub fn reveal(path: &str) {
    let path = path.to_owned();
    std::thread::spawn(move || unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let text = crate::wide(&path);
        let mut item = std::ptr::null_mut();
        if SHParseDisplayName(PCWSTR(text.as_ptr()), None, &mut item, 0, None).is_ok() {
            // Con la carpeta sola se abre y nada más; con el elemento, queda seleccionado.
            let folder = ILClone(item);
            let last = ILFindLastID(item);
            (*ILFindLastID(folder)).mkid.cb = 0;
            let _ = SHOpenFolderAndSelectItems(folder, Some(&[last.cast_const()]), 0);
            ILFree(Some(folder));
            ILFree(Some(item))
        }
        if ready {
            CoUninitialize()
        }
    });
}
#[test]
fn text_never_reaches_the_query_raw() {
    for (text, words) in [
        ("informe", r#""informe*""#),
        ("a'; x%", r#""a*" AND "x*""#),
        ("mi_nota-1.txt", r#""mi*" AND "nota-1.txt*""#),
        (r#"" OR 1=1 --"#, r#""OR*" AND "11*""#),
        ("año nuevo", r#""año*" AND "nuevo*""#),
    ] {
        let sql = sql(text, false).unwrap();
        assert!(
            sql.contains(&format!("CONTAINS(System.FileName, '{words}')")),
            "{sql}"
        );
        assert_eq!(sql.matches('\'').count(), 4, "{sql}");
    }
    for short in ["", "a", "'", "%%%", "- . -", "a -"] {
        assert_eq!(sql(short, false), None, "{short}");
    }
    assert!(sql("informe", true).unwrap().contains("Contents"));
    assert!(sql(&"x".repeat(500), false).unwrap().len() < 300);
}
#[test]
fn excluded_folders_and_order() {
    let skip = [r"C:\Trabajo\".to_owned(), r"D:\Fotos".to_owned()];
    assert!(skipped(r"c:\trabajo\nota.txt", &skip) && skipped(r"D:\Fotos\2024\a.jpg", &skip));
    assert!(!skipped(r"C:\Trabajos\nota.txt", &skip) && !skipped(r"D:\Foto.txt", &skip));
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let old = list(&["b", "x", "a"]);
    // Lo que estaba no se mueve; lo que ya no coincide se va y lo nuevo va abajo.
    assert_eq!(settle(&old, list(&["a", "b", "c"])), ["b", "a", "c"]);
    assert!(runs(r"C:\a.EXE") && runs(r"C:\a.lnk") && !runs(r"C:\a.pdf") && !runs(r"C:\exe"));
}
#[test]
#[ignore = "Consulta el índice de Windows y solo imprime recuentos y tiempos"]
fn index_times() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let start = Instant::now();
    let db = connect().unwrap();
    println!("conexión: {:?}", start.elapsed());
    for (text, inside) in [
        ("doc", false),
        ("re", false),
        ("in fo", false),
        ("veil", true),
    ] {
        let start = Instant::now();
        let found = find(&db, sql(text, inside).unwrap());
        println!(
            "{text}: {:?} en {:?}",
            found.map(|v| v.len()),
            start.elapsed()
        );
    }
    drop(db);
}
