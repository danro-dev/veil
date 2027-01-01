//! Pendrives, discos y tarjetas que se pueden sacar. Un hilo los mira mientras su página está abierta
//! y expulsa el que le piden; la página solo los dibuja. Windows no muestra ninguna ventana.
use crate::{paths, shell, wide};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        Foundation::*,
        Storage::FileSystem::*,
        System::{
            Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS},
            IO::DeviceIoControl,
        },
    },
};

/// Cada cuánto se vuelve a mirar con la página abierta.
const PACE: Duration = Duration::from_millis(1500);
/// Un programa que recién cerró su archivo tarda un momento en soltarlo.
const TRIES: usize = 3;
const PAUSE: Duration = Duration::from_millis(500);
/// Lo que Windows puede tardar en dejar de mostrar el que recién salió.
const GRACE: Duration = Duration::from_secs(3);

const DISK: GUID = GUID::from_u128(0x53f56307_b6bf_11d0_94f2_00a0c91efb8b);
const DEVICE_NUMBER: u32 = 0x2d1080;
const QUERY_PROPERTY: u32 = 0x2d1400;
const CHECK_VERIFY: u32 = 0x2d0800;
const MEDIA_REMOVAL: u32 = 0x2d4804;
const EJECT_MEDIA: u32 = 0x2d4808;
const LOCK_VOLUME: u32 = 0x90018;
const DISMOUNT_VOLUME: u32 = 0x90020;
/// Cómo está enchufado un disco, con los números de Windows.
mod bus {
    pub const FIREWIRE: u32 = 4;
    pub const USB: u32 = 7;
    pub const SD: u32 = 12;
    pub const MMC: u32 = 13;
    /// Archivos que se montan como discos y espacios de almacenamiento: no se desenchufan.
    pub const MADE: [u32; 3] = [14, 15, 16];
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Stick,
    Disk,
    Card,
}
impl Kind {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Stick => "\u{e88e}",
            Self::Disk => "\u{eda2}",
            Self::Card => "\u{e7f1}",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Stick => tr!("Pendrive"),
            Self::Disk => tr!("Disco externo"),
            Self::Card => tr!("Tarjeta de memoria"),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Volume {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
}
impl Volume {
    fn shown(&self) -> String {
        if self.label.is_empty() {
            format!("{}:", self.letter)
        } else {
            format!("{} ({}:)", self.label, self.letter)
        }
    }
}
/// Cómo se saca.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Way {
    /// El aparato entero.
    #[default]
    Whole,
    /// Solo la tarjeta: el lector es parte del equipo.
    Media,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    /// Lo que se expulsa, como lo llama Windows.
    pub id: String,
    /// Cómo se presenta el aparato.
    pub name: String,
    pub kind: Kind,
    pub volumes: Vec<Volume>,
    way: Way,
}
impl Drive {
    /// El nombre que le puso la persona, y si no, el del aparato.
    pub fn title(&self) -> String {
        let name = if self.name.is_empty() {
            self.kind.name()
        } else {
            &self.name
        };
        match self.volumes.as_slice() {
            [one] if one.label.is_empty() => format!("{name} ({}:)", one.letter),
            [one] => one.shown(),
            _ => name.into(),
        }
    }
    /// El mismo, ya afuera. `there`: Windows todavía lo ve enchufado.
    pub fn taken(&self, there: bool) -> Out {
        Out {
            id: self.id.clone(),
            title: self.title(),
            there,
            at: Some(Instant::now()),
        }
    }
    pub fn detail(&self) -> String {
        use crate::desk::load::size;
        match self.volumes.as_slice() {
            [] => tr!("Sin unidades a la vista").into(),
            [one] if one.total > 0 => say!(
                "{} libres de {}",
                "{} free of {}",
                size(one.free),
                size(one.total)
            ),
            all => all
                .iter()
                .map(Volume::shown)
                .collect::<Vec<_>>()
                .join(" · "),
        }
    }
}
/// Por qué no se pudo sacar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub id: String,
    /// Los programas que lo usan: llegan como ruta y la interfaz les pone el nombre.
    pub by: Vec<String>,
    /// Windows no deja que lo haga esta persona.
    pub refused: bool,
}
impl Held {
    pub fn text(&self) -> String {
        match self.by.as_slice() {
            _ if self.refused => tr!("Windows no deja expulsarlo").into(),
            [] => tr!("Está en uso").into(),
            [one] => say!("Lo está usando {one}", "{one} is using it"),
            [one, two, ..] => say!("Lo usan {one} y {two}", "{one} and {two} are using it"),
        }
    }
}
/// Uno que ya se puede sacar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Out {
    pub id: String,
    pub title: String,
    /// Windows lo sigue viendo enchufado: cuando deje de verlo, ya lo sacaron.
    there: bool,
    /// Cuándo salió.
    at: Option<Instant>,
}
impl Out {
    fn fresh(&self) -> bool {
        self.at.is_some_and(|t| t.elapsed() < GRACE)
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub drives: Vec<Drive>,
    pub out: Vec<Out>,
    pub busy: Option<String>,
    pub held: Option<Held>,
    /// Ya llegó la primera lista.
    pub known: bool,
}
impl State {
    /// Lo recién leído. Lo que volvió a aparecer ya no está afuera.
    fn learn(&mut self, mut drives: Vec<Drive>, there: impl Fn(&str) -> bool) {
        drives.retain(|d| !self.out.iter().any(|o| o.id == d.id && o.fresh()));
        self.out
            .retain(|o| !drives.iter().any(|d| d.id == o.id) && (!o.there || there(&o.id)));
        if let Some(h) = &self.held {
            if !drives.iter().any(|d| d.id == h.id) {
                self.held = None
            }
        }
        self.drives = drives;
        self.known = true
    }
}
/// Un archivo de Windows que se cierra solo.
struct File(HANDLE);
impl File {
    fn open(path: &str, access: u32) -> Option<Self> {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let h = unsafe {
            CreateFileW(
                wide(path).as_ptr(),
                access,
                share,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        (h != INVALID_HANDLE_VALUE).then_some(Self(h))
    }
    /// Pregunta o pide algo. Devuelve cuánto contestó.
    fn ask(&self, what: u32, given: &[u8], answer: &mut [u8]) -> Option<usize> {
        let mut n = 0;
        let ok = unsafe {
            DeviceIoControl(
                self.0,
                what,
                given.as_ptr().cast(),
                given.len() as u32,
                answer.as_mut_ptr().cast(),
                answer.len() as u32,
                &mut n,
                null_mut(),
            )
        };
        (ok != 0).then_some(n as usize)
    }
    /// Número del disco. Un volumen repartido en varios no tiene.
    fn disk(&self) -> Option<u32> {
        let mut b = [0; 12];
        (self.ask(DEVICE_NUMBER, &[], &mut b)? >= 8).then(|| number(&b, 4))
    }
}
impl Drop for File {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn number(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4)
        .and_then(|v| v.try_into().ok())
        .map_or(0, u32::from_le_bytes)
}
/// Lo que un disco cuenta de sí mismo.
#[derive(Debug, Default, PartialEq)]
struct Facts {
    bus: u32,
    /// Se le saca lo de adentro, como a un lector de tarjetas.
    removable: bool,
    name: String,
}
fn facts(b: &[u8]) -> Facts {
    let text = |at| match number(b, at) as usize {
        0 => String::new(),
        from => {
            let all = b.get(from..).unwrap_or_default();
            let end = all.iter().position(|c| *c == 0).unwrap_or(all.len());
            String::from_utf8_lossy(&all[..end]).trim().to_owned()
        }
    };
    Facts {
        bus: number(b, 28),
        removable: b.get(10) == Some(&1),
        name: format!("{} {}", text(12), text(16)).trim().to_owned(),
    }
}
/// «Kingston DataTraveler 3.0 USB Device» es «Kingston DataTraveler 3.0».
fn clean(name: &str) -> String {
    let mut s = name.trim();
    for end in [" USB Device", " SCSI Disk Device", " SDHC Card", " Device"] {
        s = s.strip_suffix(end).unwrap_or(s).trim_end()
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn disks() -> Vec<String> {
    unsafe {
        let (mut n, all) = (0, CM_GET_DEVICE_INTERFACE_LIST_PRESENT);
        if CM_Get_Device_Interface_List_SizeW(&mut n, &DISK, null(), all) != CR_SUCCESS {
            return vec![];
        }
        // Puede aparecer uno entre una llamada y la otra.
        let mut list = vec![0u16; n as usize + 1024];
        let size = list.len() as u32;
        if CM_Get_Device_Interface_ListW(&DISK, null(), list.as_mut_ptr(), size, all) != CR_SUCCESS
        {
            return vec![];
        }
        list.split(|c| *c == 0)
            .take_while(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }
}
fn node(id: &str) -> Option<u32> {
    let mut n = 0;
    let done = unsafe { CM_Locate_DevNodeW(&mut n, wide(id).as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    (done == CR_SUCCESS).then_some(n)
}
fn told(node: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let (mut kind, mut b, mut n) = (0, vec![0u8; 1024], 1024);
    let done = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, b.as_mut_ptr(), &mut n, 0) };
    b.truncate(n as usize);
    (done == CR_SUCCESS).then_some(b)
}
fn words(b: &[u8]) -> String {
    let all: Vec<u16> = b
        .as_chunks()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    shell::string(&all)
}
/// El aparato del disco: el primero hacia arriba que Windows considera que se puede sacar.
fn whole(from: u32) -> Option<String> {
    let mut at = from;
    for _ in 0..8 {
        let can = told(at, &DEVPKEY_Device_Capabilities).map_or(0, |b| number(&b, 0));
        if can & CM_DEVCAP_REMOVABLE != 0 {
            return told(at, &DEVPKEY_Device_InstanceId).map(|b| words(&b));
        }
        let mut up = 0;
        if unsafe { CM_Get_Parent(&mut up, at, 0) } != CR_SUCCESS {
            return None;
        }
        at = up
    }
    None
}
/// Las letras de los discos, con el número del disco de cada una.
fn letters() -> Vec<(u32, char)> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask >> i & 1 != 0)
        .filter_map(|i| {
            let letter = char::from(b'A' + i);
            let kind = unsafe { GetDriveTypeW(wide(&format!("{letter}:\\")).as_ptr()) };
            // Ni de red, ni discos ópticos, ni de memoria.
            if !matches!(kind, 2 | 3) {
                return None;
            }
            let disk = File::open(&format!("\\\\.\\{letter}:"), 0)?.disk()?;
            Some((disk, letter))
        })
        .collect()
}
fn volume(letter: char) -> Volume {
    let root = wide(&format!("{letter}:\\"));
    let (mut label, mut free, mut total) = ([0u16; 64], 0, 0);
    unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            label.as_mut_ptr(),
            64,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
        );
        GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, null_mut());
    }
    Volume {
        letter,
        label: shell::string(&label).trim().into(),
        free,
        total,
    }
}
/// La letra del disco donde está Windows.
fn home() -> char {
    let mut b = [0u16; 260];
    unsafe {
        windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW(b.as_mut_ptr(), 260);
    }
    shell::string(&b).chars().next().unwrap_or('C')
}
/// Cómo se saca un disco, si se puede.
fn way(f: &Facts, whole: bool, own: bool, loose: bool) -> Option<Way> {
    if bus::MADE.contains(&f.bus) {
        return None;
    }
    let card = matches!(f.bus, bus::SD | bus::MMC);
    let outside = card || matches!(f.bus, bus::USB | bus::FIREWIRE);
    match () {
        // Un lector del equipo no se expulsa: quedaría apagado hasta reiniciar.
        _ if outside && whole && (card || !own) => Some(Way::Whole),
        _ if f.removable => Some(Way::Media),
        // Los discos de un cable rápido se ven como internos: los delata que se pueden soltar.
        _ if whole && loose && !own => Some(Way::Whole),
        _ => None,
    }
}
fn read() -> Vec<Drive> {
    let (letters, home) = (letters(), home());
    let windows = letters.iter().find(|l| l.1 == home).map(|l| l.0);
    let mut out: Vec<Drive> = vec![];
    for path in disks() {
        let Some(d) = look(&path, &letters, windows) else {
            continue;
        };
        // Un aparato con varios discos se saca entero.
        match out.iter_mut().find(|o| o.id == d.id) {
            Some(o) => o.volumes.extend(d.volumes),
            None => out.push(d),
        }
    }
    for d in &mut out {
        d.volumes.sort_by_key(|v| v.letter)
    }
    out.sort_by_key(|d| (d.volumes.first().map_or('~', |v| v.letter), d.name.clone()));
    out
}
fn look(path: &str, letters: &[(u32, char)], windows: Option<u32>) -> Option<Drive> {
    let file = File::open(path, 0)?;
    let disk = file.disk()?;
    if windows.is_none_or(|w| w == disk) {
        return None;
    }
    let mut b = [0; 1024];
    let n = file.ask(QUERY_PROPERTY, &[0; 12], &mut b)?;
    let f = facts(&b[..n]);
    // Un lector sin tarjeta no tiene nada para sacar.
    if f.removable && file.ask(CHECK_VERIFY, &[], &mut []).is_none() {
        return None;
    }
    drop(file);
    let (mut kind, mut id, mut n) = (0, vec![0u8; 1024], 1024);
    let done = unsafe {
        CM_Get_Device_Interface_PropertyW(
            wide(path).as_ptr(),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            id.as_mut_ptr(),
            &mut n,
            0,
        )
    };
    if done != CR_SUCCESS {
        return None;
    }
    let id = words(&id[..n as usize]);
    let own = node(&id)?;
    let whole = whole(own);
    let inside =
        told(own, &DEVPKEY_Device_InLocalMachineContainer).is_some_and(|b| b.first() != Some(&0));
    let loose = told(own, &DEVPKEY_Device_RemovalPolicy).is_some_and(|b| number(&b, 0) > 1);
    let way = way(&f, whole.is_some(), inside, loose)?;
    let name = told(own, &DEVPKEY_Device_FriendlyName).map(|b| words(&b));
    let card = way == Way::Media || matches!(f.bus, bus::SD | bus::MMC);
    Some(Drive {
        id: match way {
            Way::Whole => whole?,
            Way::Media => id,
        },
        name: clean(&name.unwrap_or(f.name)),
        kind: match f.removable {
            _ if card => Kind::Card,
            true => Kind::Stick,
            false => Kind::Disk,
        },
        volumes: letters
            .iter()
            .filter(|l| l.0 == disk)
            .map(|l| volume(l.1))
            .collect(),
        way,
    })
}
#[link(name = "wevtapi", kind = "raw-dylib")]
extern "system" {
    fn EvtQuery(session: isize, path: *const u16, query: *const u16, flags: u32) -> isize;
    fn EvtNext(set: isize, n: u32, out: *mut isize, wait: u32, flags: u32, got: *mut u32) -> i32;
    fn EvtRender(
        context: isize,
        event: isize,
        flags: u32,
        size: u32,
        out: *mut c_void,
        used: *mut u32,
        count: *mut u32,
    ) -> i32;
    fn EvtClose(h: isize) -> i32;
}
/// Lo que Windows anotó de los programas que no dejaron sacar un aparato.
fn notes(within: Duration) -> Vec<String> {
    let ms = within.as_millis();
    let query = format!(
        "*[System[Provider[@Name='Microsoft-Windows-Kernel-PnP'] and EventID=225 and TimeCreated[timediff(@SystemTime) <= {ms}]]]"
    );
    let mut out = vec![];
    unsafe {
        // Por canal, y lo último primero.
        let set = EvtQuery(0, wide("System").as_ptr(), wide(&query).as_ptr(), 0x201);
        if set == 0 {
            return out;
        }
        let (mut event, mut got) = (0, 0);
        while out.len() < 24 && EvtNext(set, 1, &mut event, 500, 0, &mut got) != 0 {
            let (mut text, mut used, mut count) = (vec![0u16; 8192], 0, 0);
            let size = text.len() as u32 * 2;
            let to = text.as_mut_ptr().cast();
            if EvtRender(0, event, 1, size, to, &mut used, &mut count) != 0 {
                out.push(shell::string(&text))
            }
            EvtClose(event);
        }
        EvtClose(set);
    }
    out
}
/// Un dato de la anotación.
fn field(note: &str, name: &str) -> Option<String> {
    let at = ['\'', '"'].iter().find_map(|q| {
        let key = format!("Name={q}{name}{q}>");
        note.find(&key).map(|i| i + key.len())
    })?;
    let rest = &note[at..];
    let text = &rest[..rest.find('<')?];
    Some(text.replace("&amp;", "&"))
}
/// Número y ruta del programa que no dejó sacar `id`.
fn blame(note: &str, id: &str) -> Option<(u32, String)> {
    if !field(note, "DeviceInstance")?.eq_ignore_ascii_case(id) {
        return None;
    }
    let pid = field(note, "ProcessId")?.trim().parse().ok()?;
    Some((pid, field(note, "ProcessName").unwrap_or_default()))
}
/// Las rutas de los programas que lo usan. Los de Windows no se nombran: nadie los abrió.
fn users(id: &str, within: Duration) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (pid, path) in notes(within).iter().filter_map(|n| blame(n, id)) {
        let path = shell::identity(pid).map_or(path, |p| p.0);
        if !quiet(&path) && !out.iter().any(|o| o.eq_ignore_ascii_case(&path)) {
            out.push(path)
        }
    }
    out
}
fn quiet(path: &str) -> bool {
    const OWN: [&str; 6] = [
        "system",
        "dllhost",
        "svchost",
        "searchindexer",
        "searchprotocolhost",
        "msmpeng",
    ];
    let name = shell::stem(path).to_lowercase();
    name.is_empty() || OWN.contains(&name.as_str())
}
/// Saca el aparato entero. Con lugar para el motivo, Windows no abre ninguna ventana.
fn eject_whole(id: &str) -> Result<(), Held> {
    let start = Instant::now();
    let held = |by, refused| Held {
        id: id.into(),
        by,
        refused,
    };
    for turn in 0..TRIES {
        if turn > 0 {
            std::thread::sleep(PAUSE)
        }
        // Ya no está: es lo que se quería.
        let Some(node) = node(id) else { return Ok(()) };
        let (mut why, mut name) = (0, [0u16; 260]);
        let done = unsafe { CM_Request_Device_EjectW(node, &mut why, name.as_mut_ptr(), 260, 0) };
        match done {
            CR_SUCCESS => return Ok(()),
            CR_ACCESS_DENIED => return Err(held(vec![], true)),
            _ if why == PNP_VetoInsufficientRights => return Err(held(vec![], true)),
            _ => {}
        }
    }
    // Windows lo anota un momento después.
    std::thread::sleep(Duration::from_millis(250));
    Err(held(
        users(id, start.elapsed() + Duration::from_millis(500)),
        false,
    ))
}
/// Saca la tarjeta y deja el lector andando.
fn eject_media(d: &Drive) -> Result<(), Held> {
    let held = Held {
        id: d.id.clone(),
        ..Default::default()
    };
    let mut open = vec![];
    for v in &d.volumes {
        let path = format!("\\\\.\\{}:", v.letter);
        let Some(f) = File::open(&path, GENERIC_READ | GENERIC_WRITE) else {
            return Err(Held {
                refused: true,
                ..held
            });
        };
        let locked = (0..TRIES).any(|turn| {
            if turn > 0 {
                std::thread::sleep(PAUSE)
            }
            f.ask(LOCK_VOLUME, &[], &mut []).is_some()
        });
        if !locked {
            return Err(held);
        }
        open.push(f)
    }
    // Recién con todo cerrado: si una parte está en uso, no se desmonta ninguna.
    let mut done = !open.is_empty();
    for f in &open {
        f.ask(DISMOUNT_VOLUME, &[], &mut []);
        f.ask(MEDIA_REMOVAL, &[0], &mut []);
        done &= f.ask(EJECT_MEDIA, &[], &mut []).is_some()
    }
    if done {
        Ok(())
    } else {
        Err(held)
    }
}
type Common = Arc<Mutex<State>>;
fn hold(c: &Common) -> MutexGuard<'_, State> {
    c.lock().unwrap_or_else(|e| e.into_inner())
}
struct Hand {
    common: Common,
    dock: isize,
    /// En una copia aislada no se toca nada de verdad: estos son inventados.
    pretend: Option<Vec<Drive>>,
    asked: usize,
}
impl Hand {
    fn tell(&self, change: impl FnOnce(&mut State)) {
        let mut own = hold(&self.common);
        let old = own.clone();
        change(&mut own);
        let fresh = *own != old;
        drop(own);
        if fresh {
            crate::events::ready(self.dock)
        }
    }
    fn look(&self) {
        let drives = self.pretend.clone().unwrap_or_else(read);
        let real = self.pretend.is_none();
        self.tell(|s| s.learn(drives, |id| !real || node(id).is_some()))
    }
    fn eject(&mut self, id: &str) {
        let found = hold(&self.common)
            .drives
            .iter()
            .find(|d| d.id == id)
            .cloned();
        let Some(d) = found else {
            return self.tell(|s| s.busy = None);
        };
        self.tell(|s| {
            s.busy = Some(id.into());
            s.held = None
        });
        let done = match &mut self.pretend {
            Some(all) => {
                std::thread::sleep(PAUSE);
                self.asked += 1;
                act(all, &d, self.asked)
            }
            None if d.way == Way::Whole => eject_whole(&d.id),
            None => eject_media(&d),
        };
        let there = self.pretend.is_none() && d.way == Way::Whole && node(&d.id).is_some();
        self.tell(|s| {
            s.busy = None;
            match done {
                Ok(()) => {
                    s.drives.retain(|o| o.id != d.id);
                    s.out.retain(|o| o.id != d.id);
                    s.out.push(d.taken(there))
                }
                Err(h) => s.held = Some(h),
            }
        })
    }
    fn serve(&mut self, work: &Receiver<String>, first: Sender<()>) {
        // Sin esto, un lector vacío abre una ventana de Windows que pide un disco.
        unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, null_mut()) };
        self.look();
        let _ = first.send(());
        loop {
            match work.recv_timeout(PACE) {
                Ok(id) => self.eject(&id),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.look()
        }
    }
}
/// De mentira: el segundo está en uso la primera vez que se lo piden.
fn act(all: &mut Vec<Drive>, d: &Drive, asked: usize) -> Result<(), Held> {
    if all.get(1).is_some_and(|o| o.id == d.id) && asked == 1 {
        return Err(Held {
            id: d.id.clone(),
            by: vec![r"C:\VEIL de prueba\Word.exe".into()],
            refused: false,
        });
    }
    all.retain(|o| o.id != d.id);
    Ok(())
}
/// Los dispositivos con su página abierta.
pub struct Drives {
    orders: Sender<String>,
    common: Common,
}
impl Drives {
    /// Espera un momento a la primera lista, que casi siempre llega enseguida: así la página se abre
    /// con su alto definitivo.
    pub fn new(dock: isize) -> Self {
        let (orders, work) = channel();
        let (first, ready) = channel();
        let common = Common::default();
        let own = common.clone();
        std::thread::spawn(move || {
            let mut hand = Hand {
                common: own,
                dock,
                pretend: paths::isolated().then(|| sample().drives),
                asked: 0,
            };
            hand.serve(&work, first)
        });
        let _ = ready.recv_timeout(Duration::from_millis(150));
        Self { orders, common }
    }
    pub fn eject(&self, id: &str) {
        if paths::tame() {
            return;
        }
        // Desde ya, para que la página no lo vea quieto entre el clic y el hilo.
        let mut own = hold(&self.common);
        own.busy = Some(id.into());
        own.held = None;
        drop(own);
        let _ = self.orders.send(id.into());
    }
    pub fn state(&self) -> State {
        hold(&self.common).clone()
    }
}
/// Datos inventados para las vistas previas y las pruebas.
pub fn sample() -> State {
    let one = |id: &str, name: &str, kind, volumes: &[(char, &str, u64, u64)]| Drive {
        id: format!("USB\\{id}"),
        name: name.into(),
        kind,
        volumes: volumes
            .iter()
            .map(|(letter, label, free, total)| Volume {
                letter: *letter,
                label: (*label).into(),
                free: free << 30,
                total: total << 30,
            })
            .collect(),
        way: Way::Whole,
    };
    State {
        drives: vec![
            one(
                "1",
                "Kingston DataTraveler",
                Kind::Stick,
                &[('E', tr!("Fotos"), 12, 58)],
            ),
            one(
                "2",
                "Samsung T7",
                Kind::Disk,
                &[
                    ('F', tr!("Respaldo"), 320, 700),
                    ('G', tr!("Trabajo"), 90, 231),
                ],
            ),
            one("3", "", Kind::Card, &[('H', "", 20, 29)]),
        ],
        known: true,
        ..Default::default()
    }
}
#[cfg(test)]
mod test {
    use super::*;

    /// Lo que Windows anota cuando un programa no deja sacar un disco.
    const NOTE: &str = r"<Event><EventData><Data Name='ProcessId'>41912</Data><Data Name='ProcessNameLength'>52</Data><Data Name='ProcessName'>\Device\HarddiskVolume3\Office\WINWORD.EXE</Data><Data Name='DeviceInstanceLength'>40</Data><Data Name='DeviceInstance'>USB\VID_0BDA&amp;PID_9210\ABC123</Data></EventData></Event>";

    #[test]
    fn says_who_is_using_it() {
        let id = r"USB\Vid_0bda&Pid_9210\ABC123";
        let (pid, path) = blame(NOTE, id).unwrap();
        assert_eq!(pid, 41912);
        assert_eq!(shell::stem(&path), "WINWORD");
        assert_eq!(blame(NOTE, r"USB\VID_0BDA&PID_9210\OTRO"), None);
        let double = NOTE.replace('\'', "\"");
        assert_eq!(blame(&double, id).unwrap().0, 41912);
        assert_eq!(blame("<Event/>", id), None);
        assert!(quiet("System") && quiet(r"C:\Windows\System32\dllhost.exe") && quiet(""));
        assert!(!quiet(&path) && !quiet(r"C:\Windows\explorer.exe"));
    }
    #[test]
    fn a_reader_inside_the_computer_keeps_working() {
        let disk = |bus, removable| Facts {
            bus,
            removable,
            name: String::new(),
        };
        // Un pendrive y un disco USB salen enteros.
        assert_eq!(way(&disk(7, true), true, false, true), Some(Way::Whole));
        assert_eq!(way(&disk(7, false), true, false, true), Some(Way::Whole));
        // De un lector del equipo sale la tarjeta.
        assert_eq!(way(&disk(7, true), true, true, true), Some(Way::Media));
        assert_eq!(way(&disk(12, true), true, true, true), Some(Way::Whole));
        // Lo de adentro no se ofrece, ni lo que no es un aparato.
        assert_eq!(way(&disk(17, false), false, true, false), None);
        assert_eq!(way(&disk(11, false), true, true, true), None);
        assert_eq!(way(&disk(15, false), true, false, true), None);
        // Un disco de Thunderbolt parece interno, pero se suelta.
        assert_eq!(way(&disk(17, false), true, false, true), Some(Way::Whole));
    }
    #[test]
    fn reads_what_a_disk_tells() {
        let mut b = vec![0u8; 64];
        b[10] = 1;
        b[12] = 40;
        b[16] = 50;
        b[28] = 7;
        b[40..48].copy_from_slice(b"Kingston");
        b[50..56].copy_from_slice(b"DT 3.0");
        let f = facts(&b);
        assert_eq!((f.bus, f.removable), (7, true));
        assert_eq!(f.name, "Kingston DT 3.0");
        // Una respuesta cortada no rompe nada.
        assert_eq!(facts(&b[..20]).bus, 0);
        assert_eq!(
            clean("Kingston DataTraveler 3.0 USB Device"),
            "Kingston DataTraveler 3.0"
        );
        assert_eq!(clean("  Realtek  RTL9210B-CG "), "Realtek RTL9210B-CG");
    }
    #[test]
    fn names_and_details() {
        let s = sample();
        assert!(s.drives[0].title().ends_with("(E:)"));
        assert!(s.drives[0].detail().contains("58 GB"));
        assert_eq!(s.drives[1].title(), "Samsung T7");
        assert!(s.drives[1].detail().contains("(F:) · "));
        assert!(s.drives[2].title().ends_with("(H:)"));
        let held = |by: &[&str]| Held {
            by: by.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        assert!(held(&["Word"]).text().contains("Word"));
        assert!(held(&["Word", "Excel"]).text().contains("Excel"));
        assert!(!held(&[]).text().is_empty());
    }
    #[test]
    fn what_was_taken_out_leaves_the_list() {
        let all = sample().drives;
        let mut s = State::default();
        let out = |id: &str, there| Out {
            id: id.into(),
            there,
            ..Default::default()
        };
        s.out = vec![
            out(r"USB\1", true),
            out(r"USB\8", true),
            out(r"USB\9", false),
        ];
        s.held = Some(Held {
            id: r"USB\7".into(),
            ..Default::default()
        });
        s.learn(all, |_| false);
        // El 1 se volvió a enchufar, el 8 ya se sacó y del 9 no se puede saber.
        assert_eq!(s.out, vec![out(r"USB\9", false)]);
        assert!(s.known && s.held.is_none() && s.drives.len() == 3);
        // Recién sacado, Windows todavía puede mostrarlo un momento.
        let first = s.drives[0].clone();
        s.out = vec![first.taken(true)];
        s.learn(sample().drives, |_| true);
        assert!(s.out.len() == 1 && !s.drives.contains(&first));
    }
    /// Con los discos de este equipo. Solo mira.
    #[test]
    fn never_offers_the_windows_disk() {
        let start = Instant::now();
        let all = read();
        println!("{} para sacar, {:?}", all.len(), start.elapsed());
        let home = home();
        for d in &all {
            assert!(!d.id.is_empty() && !d.title().is_empty() && !d.detail().is_empty());
            assert!(d.volumes.iter().all(|v| v.letter != home));
            println!("{:?} {:?}, {} unidades", d.kind, d.way, d.volumes.len());
        }
        assert!(node("USB\\NADA\\1").is_none());
        // Mirar muchas veces no deja nada abierto. Otras pruebas corren a la vez: hay margen.
        let open = || unsafe {
            let mut n = 0;
            GetProcessHandleCount(GetCurrentProcess(), &mut n);
            i64::from(n)
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
        let before = open();
        for _ in 0..300 {
            read();
        }
        assert!(open() - before < 250, "{before} → {}", open());
        println!("{} anotaciones", notes(Duration::from_secs(3600)).len());
    }
}
