//! ONNX Runtime, el programa de Microsoft que hace andar el modelo. Se abre recién cuando hace falta,
//! desde la carpeta donde se bajó, y solo en el proceso que habla. De su tabla de funciones se
//! declaran a mano las que se usan: los lugares no cambian de una versión a otra, solo se agregan.
use std::{
    ffi::{c_char, c_int, c_void, CStr},
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::GetLastError,
    System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
        LOAD_LIBRARY_SEARCH_SYSTEM32,
    },
};

/// La forma de hablarle que se pide: la entienden esa versión y todas las que siguen.
const VERSION: u32 = 17;
/// Lugares en la tabla.
mod at {
    pub const MESSAGE: usize = 2;
    pub const ENV: usize = 3;
    pub const SILENT: usize = 6;
    pub const SESSION: usize = 7;
    pub const RUN: usize = 9;
    pub const OPTIONS: usize = 10;
    pub const NO_ARENA: usize = 19;
    pub const LEVEL: usize = 23;
    pub const THREADS: usize = 24;
    pub const BETWEEN: usize = 25;
    pub const RUN_OPTIONS: usize = 39;
    pub const STOP: usize = 46;
    pub const GO: usize = 47;
    pub const TENSOR: usize = 49;
    pub const DATA: usize = 51;
    pub const COUNT: usize = 64;
    pub const SHAPE: usize = 65;
    pub const MEMORY: usize = 69;
    pub const DROP_ENV: usize = 92;
    pub const DROP_STATUS: usize = 93;
    pub const DROP_MEMORY: usize = 94;
    pub const DROP_SESSION: usize = 95;
    pub const DROP_VALUE: usize = 96;
    pub const DROP_RUN: usize = 97;
    pub const DROP_SHAPE: usize = 99;
    pub const DROP_OPTIONS: usize = 100;
    pub const ENTRY: usize = 130;
}
type Raw = *mut c_void;
type Status = Raw;
#[repr(C)]
struct Base {
    api: unsafe extern "system" fn(u32) -> *const [usize; 131],
    version: unsafe extern "system" fn() -> *const c_char,
}
/// La tabla. No se cierra nunca: el proceso que la abre vive poco.
#[derive(Clone, Copy)]
struct Api(&'static [usize; 131]);
/// La función de ese lugar, con su forma.
macro_rules! call {
    ($api:expr, $at:ident ( $($v:expr => $t:ty),* $(,)? )) => {
        std::mem::transmute::<usize, unsafe extern "system" fn($($t),*) -> Status>($api.0[at::$at])($($v),*)
    };
}
impl Api {
    unsafe fn free(self, place: usize, what: Raw) {
        if !what.is_null() {
            std::mem::transmute::<usize, unsafe extern "system" fn(Raw)>(self.0[place])(what)
        }
    }
    /// Lo que devolvió una función: nada es que anduvo.
    unsafe fn check(self, s: Status) -> Result<(), String> {
        if s.is_null() {
            return Ok(());
        }
        let text = std::mem::transmute::<usize, unsafe extern "system" fn(Raw) -> *const c_char>(
            self.0[at::MESSAGE],
        )(s);
        let why = CStr::from_ptr(text).to_string_lossy().into_owned();
        self.free(at::DROP_STATUS, s);
        Err(why)
    }
}
/// Algo de la biblioteca que se suelta solo.
struct Own(Api, usize, Raw);
impl Drop for Own {
    fn drop(&mut self) {
        unsafe { self.0.free(self.1, self.2) }
    }
}
// Cada uno se usa desde un hilo por vez, salvo el freno, que la biblioteca deja tocar desde otro.
unsafe impl Send for Own {}
unsafe impl Sync for Own {}

/// Corta desde otro hilo lo que se está calculando.
#[derive(Clone)]
pub struct Brake(Arc<Own>);
impl Brake {
    fn new(api: Api) -> Result<Self, String> {
        let mut out = null_mut();
        unsafe { api.check(call!(api, RUN_OPTIONS(&mut out => *mut Raw)))? }
        Ok(Self(Arc::new(Own(api, at::DROP_RUN, out))))
    }
    pub fn pull(&self) {
        let _ = unsafe { self.0 .0.check(call!(self.0.0, STOP(self.0.2 => Raw))) };
    }
    pub fn release(&self) {
        let _ = unsafe { self.0 .0.check(call!(self.0.0, GO(self.0.2 => Raw))) };
    }
}
/// La biblioteca abierta.
pub struct Runtime {
    api: Api,
    env: Own,
    memory: Own,
    pub brake: Brake,
}
impl Runtime {
    /// `Err` lleva el número con que Windows no la abrió, o lo que dijo ella.
    pub fn open(file: &Path) -> Result<Self, String> {
        let name: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            // Windows trae otra más vieja: se abre esta, con su dirección entera, y lo que ella pida
            // sale de su carpeta o de la de Windows.
            let how = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
            let lib = LoadLibraryExW(name.as_ptr(), null_mut(), how);
            if lib.is_null() {
                return Err(format!("onnxruntime.dll, Windows {}", GetLastError()));
            }
            let get = GetProcAddress(lib, c"OrtGetApiBase".as_ptr().cast());
            let get = get.ok_or("onnxruntime.dll, OrtGetApiBase")?;
            let get: unsafe extern "system" fn() -> *const Base = std::mem::transmute(get);
            let base = get().as_ref().ok_or("onnxruntime.dll")?;
            let version = CStr::from_ptr((base.version)())
                .to_string_lossy()
                .into_owned();
            let api = (base.api)(VERSION).as_ref();
            let api = Api(api.ok_or_else(|| format!("onnxruntime.dll {version}"))?);
            let mut env = null_mut();
            // Solo lo grave, que de todos modos no lo lee nadie.
            api.check(call!(api, ENV(4 => c_int, c"veil".as_ptr() => *const c_char, &mut env => *mut Raw)))?;
            let env = Own(api, at::DROP_ENV, env);
            // De fábrica le cuenta a Windows cómo se la usa. Acá no.
            api.check(call!(api, SILENT(env.2 => Raw)))?;
            let mut memory = null_mut();
            api.check(call!(api, MEMORY(0 => c_int, 0 => c_int, &mut memory => *mut Raw)))?;
            Ok(Self {
                api,
                env,
                memory: Own(api, at::DROP_MEMORY, memory),
                brake: Brake::new(api)?,
            })
        }
    }
    /// Abre una parte del modelo.
    pub fn load(&self, file: &Path, threads: i32) -> Result<Net, String> {
        let api = self.api;
        let name: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        let fault = |why: String| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            // «Load model from <la dirección entera> failed:<por qué>»: alcanza con lo último.
            let why = why.rsplit_once("failed:").map_or(&*why, |p| p.1);
            format!("{name}: {}", why.trim().trim_end_matches('.'))
        };
        unsafe {
            let mut options = null_mut();
            api.check(call!(api, OPTIONS(&mut options => *mut Raw)))?;
            let options = Own(api, at::DROP_OPTIONS, options);
            let o = options.2;
            api.check(call!(api, THREADS(o => Raw, threads => c_int)))?;
            api.check(call!(api, BETWEEN(o => Raw, 1 => c_int)))?;
            api.check(call!(api, LEVEL(o => Raw, 99 => c_int)))?;
            // Guardarse memoria para la próxima no la hace más rápida, y crece con cada frase.
            api.check(call!(api, NO_ARENA(o => Raw)))?;
            // Entre una cuenta y otra, los hilos descansan en vez de dar vueltas.
            let (key, off) = (c"session.intra_op.allow_spinning", c"0");
            api.check(call!(api, ENTRY(o => Raw, key.as_ptr() => *const c_char, off.as_ptr() => *const c_char)))?;
            let mut session = null_mut();
            let done = call!(api, SESSION(self.env.2 => Raw, name.as_ptr() => *const u16, o => Raw, &mut session => *mut Raw));
            api.check(done).map_err(fault)?;
            Ok(Net {
                session: Own(api, at::DROP_SESSION, session),
                brake: self.brake.clone(),
            })
        }
    }
}
/// Lo que entra: su nombre, su forma y sus números.
pub enum Data<'a> {
    Floats(&'a [f32]),
    Longs(&'a [i64]),
}
pub type Input<'a> = (&'static CStr, &'a [i64], Data<'a>);
/// Una parte del modelo, lista para usar. Necesita que la biblioteca siga abierta.
pub struct Net {
    session: Own,
    brake: Brake,
}
impl Net {
    /// La primera salida, con ese nombre.
    pub fn run(
        &self,
        runtime: &Runtime,
        inputs: &[Input],
        output: &CStr,
    ) -> Result<Vec<f32>, String> {
        let api = self.session.0;
        let mut values = Vec::with_capacity(inputs.len());
        unsafe {
            for (_, shape, data) in inputs {
                let (from, size, count, kind): (*const c_void, usize, usize, c_int) = match data {
                    Data::Floats(v) => (v.as_ptr().cast(), size_of_val(*v), v.len(), 1),
                    Data::Longs(v) => (v.as_ptr().cast(), size_of_val(*v), v.len(), 7),
                };
                if shape.iter().product::<i64>() != count as i64 {
                    return Err("forma".into());
                }
                let mut value = null_mut();
                // No escribe en lo que entra: lo toma prestado mientras dura la cuenta.
                api.check(call!(api, TENSOR(
                    runtime.memory.2 => Raw, from.cast_mut() => Raw, size => usize,
                    shape.as_ptr() => *const i64, shape.len() => usize, kind => c_int,
                    &mut value => *mut Raw
                )))?;
                values.push(Own(api, at::DROP_VALUE, value))
            }
            let names: Vec<_> = inputs.iter().map(|i| i.0.as_ptr()).collect();
            let raw: Vec<_> = values.iter().map(|v| v.2).collect();
            let (wanted, mut out) = ([output.as_ptr()], null_mut());
            let done = call!(api, RUN(
                self.session.2 => Raw, self.brake.0.2 => Raw,
                names.as_ptr() => *const *const c_char, raw.as_ptr() => *const Raw, raw.len() => usize,
                wanted.as_ptr() => *const *const c_char, 1usize => usize, &mut out => *mut Raw
            ));
            api.check(done)?;
            let out = Own(api, at::DROP_VALUE, out);
            let (mut shape, mut count, mut data) = (null_mut(), 0usize, null::<f32>());
            api.check(call!(api, SHAPE(out.2 => Raw, &mut shape => *mut Raw)))?;
            let shape = Own(api, at::DROP_SHAPE, shape);
            api.check(call!(api, COUNT(shape.2 => Raw, &mut count => *mut usize)))?;
            api.check(call!(api, DATA(out.2 => Raw, &mut data => *mut *const f32)))?;
            if data.is_null() || count == 0 {
                return Err("vacío".into());
            }
            Ok(std::slice::from_raw_parts(data, count).to_vec())
        }
    }
}
