//! Escribe el icono, los datos y el manifiesto de cada ejecutable en un `.res`, que es lo que
//! entiende el enlazador. Así no hace falta `rc.exe` ni otra dependencia.
use std::{env, fs, path::Path};

const NEUTRAL: u16 = 0;
/// Español de Argentina y Unicode, como los pide `VarFileInfo`.
const LANGUAGE: u16 = 0x2c0a;
const UNICODE: u16 = 1200;

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
fn align(out: &mut Vec<u8>) {
    while !out.len().is_multiple_of(4) {
        out.push(0)
    }
}
fn resource(out: &mut Vec<u8>, kind: u16, id: u16, language: u16, data: &[u8]) {
    align(out);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for v in [0xffff, kind, 0xffff, id, 0, 0, 0x1030, language, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes())
    }
    out.extend(data)
}
/// Cada imagen va aparte y el grupo dice cuál es cuál.
fn icon(out: &mut Vec<u8>, ico: &[u8]) {
    let number = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;
    let mut group = ico[..6].to_vec();
    for i in 0..ico[4] as usize {
        let at = 6 + 16 * i;
        let (size, from) = (number(at + 8), number(at + 12));
        let id = i as u16 + 1;
        resource(out, 3, id, NEUTRAL, &ico[from..from + size]);
        group.extend(&ico[at..at + 12]);
        group.extend(id.to_le_bytes());
    }
    resource(out, 14, 1, NEUTRAL, &group)
}
/// Bloque de `VS_VERSIONINFO`: largo, largo del valor, si es texto, nombre, valor y lo de adentro.
fn block(name: &str, value: &[u8], text: bool, inside: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    let long = if text { value.len() / 2 } else { value.len() };
    out.extend((long as u16).to_le_bytes());
    out.extend((text as u16).to_le_bytes());
    out.extend(wide(name));
    align(&mut out);
    out.extend(value);
    for part in inside {
        align(&mut out);
        out.extend(part)
    }
    let long = (out.len() as u16).to_le_bytes();
    out[..2].copy_from_slice(&long);
    out
}
fn version(number: &str, title: &str, exe: &str) -> Vec<u8> {
    let mut parts = number
        .split(['.', '-'])
        .map(|v| v.parse::<u32>().unwrap_or(0));
    let [a, b, c] = [(); 3].map(|_| parts.next().unwrap_or(0));
    let mut fixed = vec![];
    for v in [
        0xfeef04bdu32,
        0x10000,
        a << 16 | b,
        c << 16,
        a << 16 | b,
        c << 16,
        0x3f,
        0,
        0x40004,
        1,
        0,
        0,
        0,
    ] {
        fixed.extend(v.to_le_bytes())
    }
    let strings = [
        ("ProductName", "VEIL"),
        ("ProductVersion", number),
        ("FileDescription", title),
        ("FileVersion", number),
        ("InternalName", exe),
        ("OriginalFilename", &format!("{exe}.exe")),
    ];
    let strings = strings.map(|(k, v)| block(k, &wide(v), true, &[]));
    let table = block(&format!("{LANGUAGE:04x}{UNICODE:04x}"), &[], true, &strings);
    let mut pair = LANGUAGE.to_le_bytes().to_vec();
    pair.extend(UNICODE.to_le_bytes());
    let words = block("StringFileInfo", &[], true, &[table]);
    let known = block("Translation", &pair, false, &[]);
    let known = block("VarFileInfo", &[], true, &[known]);
    block("VS_VERSION_INFO", &fixed, false, &[words, known])
}
fn manifest(exe: &str, number: &str) -> String {
    let numbers = number.split('-').next().unwrap_or(number);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="{exe}" version="{numbers}.0"/>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
  </windowsSettings></application>
</assembly>
"#
    )
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/veil.ico");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    // VCRUNTIME140.dll no viene con Windows: en un equipo recién instalado VEIL no abriría. Se pone
    // adentro solo esa parte. El resto de las bibliotecas de C ya lo trae Windows desde el 10.
    if env::var("PROFILE").as_deref() == Ok("release") {
        for lib in ["msvcrt", "vcruntime", "libucrt"] {
            println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:{lib}.lib");
        }
        for lib in ["libcmt", "libvcruntime", "ucrt"] {
            println!("cargo:rustc-link-arg-bins=/DEFAULTLIB:{lib}.lib");
        }
    }
    let ico = fs::read("assets/veil.ico").expect("falta assets/veil.ico");
    let number = env::var("CARGO_PKG_VERSION").unwrap();
    let about = env::var("CARGO_PKG_DESCRIPTION").unwrap();
    let folder = env::var("OUT_DIR").unwrap();
    for (exe, title) in [
        ("veil", about.as_str()),
        ("veil-scene", "VEIL · Escena"),
        ("veil-instalar", "Instalador de VEIL"),
    ] {
        // El primer recurso de un `.res` de 32 bits siempre va vacío.
        let mut out = vec![0, 0, 0, 0, 32, 0, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0];
        out.extend([0; 16]);
        icon(&mut out, &ico);
        resource(&mut out, 16, 1, LANGUAGE, &version(&number, title, exe));
        resource(&mut out, 24, 1, NEUTRAL, manifest(exe, &number).as_bytes());
        align(&mut out);
        let path = Path::new(&folder).join(format!("{exe}.res"));
        fs::write(&path, out).unwrap();
        println!("cargo:rustc-link-arg-bin={exe}={}", path.display());
    }
}
