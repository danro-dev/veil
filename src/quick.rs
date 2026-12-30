//! Centro de controles: qué mosaicos hay, qué muestra cada interruptor y el hilo que le pregunta
//! a Windows. Un interruptor enseña el estado leído, nunca el pedido.
use crate::{
    events,
    light::{Light, Lights},
    night, output,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    Wifi,
    Bluetooth,
    Dark,
    Awake,
    Notices,
    Timer,
    Mixer,
    Spaces,
    Airplane,
    Night,
    Output,
    Cast,
    Screen,
    Power,
}
use Tile::*;
/// Qué hace el cuerpo del mosaico.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Cambia un estado. La flecha abre el detalle.
    Switch,
    /// Abre una página de VEIL.
    Page,
    /// No hay forma pública de cambiarlo: abre Windows y lo dice con ↗.
    Windows(&'static str),
}
/// Identificador del archivo, nombre, símbolo y forma de usarlo.
const TABLE: [(Tile, &str, &str, &str, Way); 14] = [
    (Wifi, "wifi", "Wi-Fi", "\u{e701}", Way::Switch),
    (Bluetooth, "bluetooth", "Bluetooth", "\u{e702}", Way::Switch),
    (Dark, "oscuro", "Modo oscuro", "\u{e708}", Way::Switch),
    (Awake, "despierto", "Despierto", "\u{ec32}", Way::Switch),
    (Notices, "avisos", "Avisos", "\u{e91c}", Way::Page),
    (Timer, "temporizador", "Temporizador", "\u{e916}", Way::Page),
    (Mixer, "mezclador", "Mezclador", "\u{e9e9}", Way::Page),
    (Spaces, "espacios", "Espacios", "\u{e737}", Way::Page),
    (Airplane, "avion", "Modo avión", "\u{e709}", Way::Switch),
    (Night, "nocturna", "Luz nocturna", "\u{f08c}", Way::Switch),
    (Output, "salida", "Salida de audio", "\u{e7f5}", Way::Page),
    (
        Cast,
        "transmitir",
        "Transmitir",
        "\u{ec15}",
        Way::Windows("project"),
    ),
    (
        Screen,
        "pantalla",
        "Pantalla",
        "\u{e7f4}",
        Way::Windows("display"),
    ),
    (
        Power,
        "energia",
        "Energía",
        "\u{e83f}",
        Way::Windows("powersleep"),
    ),
];
/// Interruptores que cambian algo del equipo, con su nombre para una frase.
const LIVE: [Tile; 4] = [Wifi, Bluetooth, Airplane, Night];
const SAID: [&str; 4] = [
    "el Wi-Fi",
    "el Bluetooth",
    "el modo avión",
    "la luz nocturna",
];
impl Tile {
    pub const ALL: [Self; 14] = [
        Wifi, Bluetooth, Dark, Awake, Notices, Timer, Mixer, Spaces, Airplane, Night, Output, Cast,
        Screen, Power,
    ];
    fn row(self) -> (Tile, &'static str, &'static str, &'static str, Way) {
        TABLE.into_iter().find(|r| r.0 == self).unwrap()
    }
    pub fn find(id: &str) -> Option<Self> {
        TABLE.into_iter().find(|r| r.1 == id).map(|r| r.0)
    }
    pub fn id(self) -> &'static str {
        self.row().1
    }
    pub fn name(self) -> &'static str {
        tr!(self.row().2)
    }
    pub fn icon(self) -> &'static str {
        self.row().3
    }
    pub fn way(self) -> Way {
        self.row().4
    }
    /// Lugar en `Board::switches` de los que Windows tiene que confirmar.
    fn live(self) -> Option<usize> {
        LIVE.iter().position(|t| *t == self)
    }
    /// El detalle está en Windows, no en VEIL.
    pub fn outside(self) -> bool {
        matches!(self, Airplane | Night) || matches!(self.way(), Way::Windows(_))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quick {
    /// Mosaicos a la vista, en orden.
    pub tiles: Vec<String>,
    /// Los que ocupan el doble.
    pub wide: Vec<String>,
}
impl Default for Quick {
    fn default() -> Self {
        let ids = |list: &[Tile]| list.iter().map(|t| t.id().to_owned()).collect();
        Self {
            tiles: ids(&[
                Wifi, Bluetooth, Dark, Awake, Notices, Timer, Airplane, Night, Output, Cast,
            ]),
            wide: ids(&[Wifi, Bluetooth]),
        }
    }
}
impl Quick {
    /// Mosaicos reconocidos, sin repetir, y si van anchos.
    pub fn list(&self) -> Vec<(Tile, bool)> {
        let mut out: Vec<(Tile, bool)> = vec![];
        for t in self.tiles.iter().filter_map(|id| Tile::find(id)) {
            if !out.iter().any(|v| v.0 == t) {
                out.push((t, self.wide.iter().any(|id| id == t.id())))
            }
        }
        out
    }
    /// Guarda una lista. Lo que escribió otra versión se conserva al final.
    pub fn store(&mut self, list: &[(Tile, bool)]) {
        let strange = |ids: &[String]| -> Vec<String> {
            let unknown = ids.iter().filter(|id| Tile::find(id).is_none());
            unknown.cloned().collect()
        };
        let [more, wide] = [strange(&self.tiles), strange(&self.wide)];
        let ids = |big: bool| {
            list.iter()
                .filter(move |v| v.1 || !big)
                .map(|v| v.0.id().to_owned())
        };
        self.tiles = ids(false).chain(more).collect();
        self.wide = ids(true).chain(wide).collect()
    }
}

/// Lo que se espera a que Windows confirme un cambio.
pub const PATIENCE: Duration = Duration::from_secs(5);
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    Off,
    On,
    /// Pedido y sin confirmar.
    Working,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Switch {
    /// Lo último que dijo Windows. Nada si el equipo no lo tiene.
    read: Option<bool>,
    asked: Option<(bool, Instant)>,
}
impl Switch {
    pub fn exists(&self) -> bool {
        self.read.is_some()
    }
    pub fn on(&self) -> bool {
        self.read == Some(true)
    }
    pub fn shown(&self) -> Shown {
        match (self.asked, self.on()) {
            (Some(_), _) => Shown::Working,
            (None, true) => Shown::On,
            (None, false) => Shown::Off,
        }
    }
    /// Pide el estado contrario y devuelve cuál es. Con un pedido en curso no hace nada.
    pub fn ask(&mut self, now: Instant) -> Option<bool> {
        let wanted = !self.read?;
        if self.asked.is_some() {
            return None;
        }
        self.asked = Some((wanted, now));
        Some(wanted)
    }
    pub fn told(&mut self, read: Option<bool>) {
        self.read = read;
        if read.is_none() || self.asked.is_some_and(|a| Some(a.0) == read) {
            self.asked = None
        }
    }
    /// Deja de esperar. Devuelve lo que no se pudo conseguir.
    pub fn give_up(&mut self, now: Instant) -> Option<bool> {
        let (wanted, since) = self.asked?;
        (now.duration_since(since) >= PATIENCE).then(|| {
            self.asked = None;
            wanted
        })
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub name: String,
    pub battery: Option<u8>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    /// Todas las radios apagadas.
    pub airplane: Option<bool>,
    pub night: Option<bool>,
    /// Nombre de la salida de audio en uso.
    pub output: Option<String>,
    /// Dispositivos Bluetooth conectados ahora.
    pub devices: Vec<Device>,
    pub lights: Vec<Light>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Con el panel a la vista se vuelve a leer cada segundo.
    Watch(bool),
    Turn(Tile, bool),
    Light(String, u8),
    /// Suma al brillo de la primera pantalla.
    Dim(i32),
}
/// De dónde salen los datos. En las pruebas es uno inventado.
pub trait Provider {
    fn read(&mut self, deep: bool) -> Reading;
    fn turn(&mut self, t: Tile, on: bool);
    fn light(&mut self, id: &str, value: u8);
}
/// Atiende pedidos hasta que se cierre el canal. Tras un cambio relee seguido para confirmarlo.
fn serve(p: &mut dyn Provider, work: &Receiver<Order>, mut tell: impl FnMut(Reading)) {
    let mut watching = false;
    let mut settle = Instant::now();
    loop {
        let wait = match (watching, Instant::now() < settle) {
            (_, true) => Duration::from_millis(250),
            (true, false) => Duration::from_secs(1),
            (false, false) => Duration::from_secs(3600),
        };
        let mut orders = match work.recv_timeout(wait) {
            Ok(order) => vec![order],
            Err(RecvTimeoutError::Timeout) => vec![],
            Err(RecvTimeoutError::Disconnected) => return,
        };
        orders.extend(work.try_iter());
        let (mut deep, mut once) = (false, false);
        // Arrastrar el brillo manda muchos valores: solo importa el último de cada pantalla.
        let mut lights = HashMap::new();
        for order in orders {
            match order {
                Order::Watch(on) => {
                    deep |= on && !watching;
                    watching = on
                }
                Order::Turn(t, on) => {
                    p.turn(t, on);
                    settle = Instant::now() + PATIENCE
                }
                Order::Light(id, value) => {
                    lights.insert(id, value);
                }
                Order::Dim(by) => {
                    if let Some(l) = p.read(false).lights.into_iter().next() {
                        let now = lights.get(&l.id).copied().unwrap_or(l.value) as i32;
                        lights.insert(l.id, (now + by).clamp(0, 100) as u8);
                        once = true
                    }
                }
            }
        }
        for (id, value) in lights {
            p.light(&id, value)
        }
        if once || watching || Instant::now() < settle {
            tell(p.read(deep))
        }
    }
}
pub struct Worker {
    orders: Sender<Order>,
    readings: Receiver<Reading>,
}
impl Worker {
    pub fn new(dock: isize) -> Self {
        let (orders, work) = channel();
        let (out, readings) = channel();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::*;
            let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            let mut last = None;
            serve(&mut Windows::default(), &work, |now| {
                if last.as_ref() != Some(&now) {
                    last = Some(now.clone());
                    let _ = out.send(now);
                    events::ready(dock)
                }
            });
            if ready {
                unsafe { CoUninitialize() }
            }
        });
        Self { orders, readings }
    }
    pub fn send(&self, order: Order) {
        if crate::paths::tame() && !matches!(order, Order::Watch(_)) {
            return;
        }
        let _ = self.orders.send(order);
    }
    pub fn take(&self) -> Option<Reading> {
        self.readings.try_iter().last()
    }
}
#[derive(Default)]
struct Windows {
    lights: Lights,
    /// Las radios que apagó el modo avión: al salir vuelven esas y no otras.
    before: Vec<String>,
}
pub mod radios {
    use super::{Airplane, Bluetooth, Device, Tile, Wifi};
    use windows::{
        core::Result,
        Devices::{
            Bluetooth::*,
            Enumeration::DeviceInformation,
            Radios::{Radio, RadioAccessStatus, RadioKind, RadioState},
        },
    };
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    fn all() -> Result<Vec<Radio>> {
        Ok(Radio::GetRadiosAsync()?.join()?.into_iter().collect())
    }
    fn is(r: &Radio, t: Tile) -> bool {
        let kind = match t {
            Wifi => RadioKind::WiFi,
            Bluetooth => RadioKind::Bluetooth,
            // El avión son todas, también la de datos móviles.
            _ => return true,
        };
        r.Kind() == Ok(kind)
    }
    /// Una radio que Windows tiene deshabilitada no se puede cambiar: es como si no estuviera.
    fn on(r: &Radio) -> Option<bool> {
        match r.State().ok()? {
            RadioState::On => Some(true),
            RadioState::Off => Some(false),
            _ => None,
        }
    }
    /// Wi-Fi, Bluetooth y modo avión.
    pub fn states() -> [Option<bool>; 3] {
        let list = all().unwrap_or_default();
        let any = |t| {
            let own = list.iter().filter(|r| is(r, t));
            own.filter_map(on).reduce(|a, b| a || b)
        };
        [any(Wifi), any(Bluetooth), any(Airplane).map(|v| !v)]
    }
    fn allowed() -> Result<bool> {
        Ok(Radio::RequestAccessAsync()?.join()? == RadioAccessStatus::Allowed)
    }
    fn set(r: &Radio, on: bool) -> Result<()> {
        let state = if on { RadioState::On } else { RadioState::Off };
        r.SetStateAsync(state)?.join()?;
        Ok(())
    }
    pub fn turn(t: Tile, on: bool) -> Result<()> {
        if allowed()? {
            for r in all()?.iter().filter(|r| is(r, t)) {
                set(r, on)?
            }
        }
        Ok(())
    }
    /// Apaga todas y recuerda cuáles estaban prendidas, o prende esas. Si no se sabe, todas.
    pub fn fly(up: bool, before: &mut Vec<String>) -> Result<()> {
        if !allowed()? {
            return Ok(());
        }
        let list = all()?;
        let name = |r: &Radio| r.Name().map(|n| n.to_string()).unwrap_or_default();
        if up {
            let lit = list.iter().filter(|r| on(r) == Some(true));
            *before = lit.map(name).collect()
        }
        for r in &list {
            // Que falle una no deja a las otras a medias.
            if up || before.is_empty() || before.contains(&name(r)) {
                let _ = set(r, !up);
            }
        }
        Ok(())
    }
    /// Conectados ahora, clásicos y de bajo consumo. Uno que usa los dos aparece una vez.
    pub fn devices() -> Result<Vec<Device>> {
        let on = BluetoothConnectionStatus::Connected;
        let mut out: Vec<Device> = vec![];
        for query in [
            BluetoothDevice::GetDeviceSelectorFromConnectionStatus(on)?,
            BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(on)?,
        ] {
            for d in DeviceInformation::FindAllAsyncAqsFilter(&query)?.join()? {
                let (name, id) = (d.Name()?.to_string(), d.Id()?.to_string());
                let battery = address(&id).and_then(|a| battery(&a));
                match out.iter_mut().find(|d| d.name == name) {
                    Some(old) => old.battery = old.battery.or(battery),
                    None => out.push(Device { name, battery }),
                }
            }
        }
        Ok(out)
    }
    /// `…-aa:bb:cc:dd:ee:ff` como lo escriben los nodos: `AABBCCDDEEFF`.
    pub fn address(id: &str) -> Option<String> {
        let own = id.rsplit('-').next()?.replace(':', "").to_uppercase();
        (own.len() == 12 && own.chars().all(|c| c.is_ascii_hexdigit())).then_some(own)
    }
    /// La que publica Windows en el nodo del dispositivo. Muchos no la dan.
    pub fn battery(address: &str) -> Option<u8> {
        let key = windows_sys::Win32::Foundation::DEVPROPKEY {
            fmtid: windows_sys::core::GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
            pid: 2,
        };
        ["BTHENUM", "BTHLE", "BTHLEDEVICE"]
            .into_iter()
            .find_map(|kind| unsafe {
                let kind = crate::wide(kind);
                let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
                let mut n = 0;
                if CM_Get_Device_ID_List_SizeW(&mut n, kind.as_ptr(), flags) != CR_SUCCESS {
                    return None;
                }
                let mut list = vec![0u16; n as usize];
                if CM_Get_Device_ID_ListW(kind.as_ptr(), list.as_mut_ptr(), n, flags) != CR_SUCCESS
                {
                    return None;
                }
                list.split(|c| *c == 0)
                    .map(String::from_utf16_lossy)
                    .filter(|id| id.to_uppercase().contains(address))
                    .find_map(|id| {
                        let (id, mut node) = (crate::wide(&id), 0);
                        if CM_Locate_DevNodeW(&mut node, id.as_ptr(), 0) != CR_SUCCESS {
                            return None;
                        }
                        let (mut kind, mut value, mut size) = (0, 0u8, 1);
                        let done = CM_Get_DevNode_PropertyW(
                            node, &key, &mut kind, &mut value, &mut size, 0,
                        );
                        (done == CR_SUCCESS && value <= 100).then_some(value)
                    })
            })
    }
}
impl Provider for Windows {
    fn read(&mut self, deep: bool) -> Reading {
        let [wifi, bluetooth, airplane] = radios::states();
        let devices = if bluetooth == Some(true) {
            radios::devices().unwrap_or_default()
        } else {
            vec![]
        };
        Reading {
            wifi,
            bluetooth,
            airplane,
            night: night::read(),
            output: output::current(),
            devices,
            lights: self.lights.read(deep),
        }
    }
    fn turn(&mut self, t: Tile, on: bool) {
        // Si no se pudo, la lectura que sigue lo dice sola.
        let _ = match t {
            Night => {
                night::set(on);
                Ok(())
            }
            Airplane => radios::fly(on, &mut self.before),
            _ => radios::turn(t, on),
        };
    }
    fn light(&mut self, id: &str, value: u8) {
        self.lights.set(id, value);
    }
}
/// Una pregunta dentro del panel, con lo que se hace si la respuesta es sí.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub text: String,
    pub yes: &'static str,
    pub order: Order,
}
/// Mosaicos que se están acomodando.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub list: Vec<(Tile, bool)>,
}
impl Draft {
    pub fn free(&self) -> Vec<Tile> {
        Tile::ALL
            .into_iter()
            .filter(|t| !self.list.iter().any(|v| v.0 == *t))
            .collect()
    }
    pub fn shift(&mut self, t: Tile, by: i32) {
        if let Some(i) = self.list.iter().position(|v| v.0 == t) {
            let to = (i as i32 + by).clamp(0, self.list.len() as i32 - 1) as usize;
            let tile = self.list.remove(i);
            self.list.insert(to, tile)
        }
    }
}
/// Todo lo que muestra la página de controles.
#[derive(Default)]
pub struct Board {
    /// En el orden de `LIVE`.
    switches: [Switch; 4],
    pub reading: Reading,
    pub sound: Option<crate::audio::Sound>,
    pub ask: Option<Ask>,
    pub draft: Option<Draft>,
    /// Estado de los que no son radios: su presencia es encendido.
    pub notes: HashMap<Tile, String>,
    /// Todavía no llegó la primera lectura.
    pub fresh: bool,
}
pub const COLUMNS: i32 = 4;
pub const W: i32 = 412;
const SIDE: i32 = 18;
const GAP: i32 = 8;
pub const TILE: i32 = 64;
/// Reparte los mosaicos en cuatro columnas. Uno ancho que no entra baja a la fila siguiente.
pub fn place(list: &[(Tile, bool)]) -> (Vec<[i32; 4]>, i32) {
    let col = (W - 2 * SIDE - (COLUMNS - 1) * GAP) / COLUMNS;
    let (mut c, mut y) = (0, 0);
    let mut out = vec![];
    for (_, wide) in list {
        let n = if *wide { 2 } else { 1 };
        if c + n > COLUMNS {
            (c, y) = (0, y + TILE + GAP)
        }
        out.push([SIDE + c * (col + GAP), y, col * n + GAP * (n - 1), TILE]);
        c += n
    }
    let height = if list.is_empty() { 0 } else { y + TILE + GAP };
    (out, height)
}
impl Board {
    fn switch(&mut self, t: Tile) -> Option<&mut Switch> {
        Some(&mut self.switches[t.live()?])
    }
    /// Estado de un interruptor del equipo, si Windows deja cambiarlo.
    pub fn shown(&self, t: Tile) -> Option<Shown> {
        let s = &self.switches[t.live()?];
        s.exists().then(|| s.shown())
    }
    /// Los que se dibujan: un control que el equipo no tiene no ocupa lugar.
    pub fn tiles(&self, c: &Quick) -> Vec<(Tile, bool)> {
        if let Some(d) = &self.draft {
            return d.list.clone();
        }
        let mut list = c.list();
        list.retain(|(t, _)| match t {
            Wifi | Bluetooth | Airplane => self.shown(*t).is_some(),
            _ => true,
        });
        list
    }
    pub fn learn(&mut self, reading: Reading) {
        let read = [
            reading.wifi,
            reading.bluetooth,
            reading.airplane,
            reading.night,
        ];
        for (s, now) in self.switches.iter_mut().zip(read) {
            s.told(now)
        }
        self.reading = reading;
        self.fresh = false
    }
    /// Qué hacer al pulsar un interruptor: pedirlo, o preguntar antes si se está usando.
    pub fn press(&mut self, t: Tile, online: bool, now: Instant) -> Option<Order> {
        let s = self.switch(t)?;
        let (on, exists) = (s.on(), s.exists());
        let linked = !self.reading.devices.is_empty();
        let used = match t {
            Wifi if on && online => Some(tr!(
                "Estás conectado por Wi-Fi. Si lo apagás, te quedás sin red."
            )),
            Bluetooth if on && linked => {
                Some(tr!("Podés quedarte sin teclado, ratón o auriculares."))
            }
            Airplane if exists && !on && (online || linked) => Some(tr!(
                "Apaga el Wi-Fi y el Bluetooth, con todo lo que tengas conectado."
            )),
            _ => None,
        };
        if let Some(why) = used {
            let text = match self.reading.devices.as_slice() {
                [one] if t == Bluetooth => say!(
                    "«{}» está conectado. {why}",
                    "“{}” is connected. {why}",
                    one.name
                ),
                list if t == Bluetooth => {
                    say!(
                        "Hay {} dispositivos conectados. {why}",
                        "{} devices are connected. {why}",
                        list.len()
                    )
                }
                _ => why.to_owned(),
            };
            self.ask = Some(Ask {
                text,
                yes: if t == Airplane {
                    crate::lang::pick("Activar", "Turn on")
                } else {
                    crate::lang::pick("Apagar", "Turn off")
                },
                order: Order::Turn(t, t == Airplane),
            });
            return None;
        }
        self.start(t, now)
    }
    pub fn start(&mut self, t: Tile, now: Instant) -> Option<Order> {
        let wanted = self.switch(t)?.ask(now)?;
        Some(Order::Turn(t, wanted))
    }
    /// Los pedidos que Windows no confirmó a tiempo.
    pub fn late(&mut self, now: Instant) -> Option<String> {
        let mut all = self.switches.iter_mut().zip(SAID);
        all.find_map(|(s, name)| {
            let (wanted, name) = (s.give_up(now)?, tr!(name));
            let verb = if wanted {
                tr!("encendió")
            } else {
                tr!("apagó")
            };
            Some(say!(
                "Windows no {verb} {name}",
                "Windows didn’t {verb} {name}"
            ))
        })
    }
    #[cfg(test)]
    fn working(&self) -> bool {
        self.switches.iter().any(|s| s.shown() == Shown::Working)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    /// Una radio que obedece, tarda o no hace caso.
    struct Fake {
        on: bool,
        /// Lecturas que faltan para obedecer. Negativo es nunca.
        delay: i32,
        wanted: Option<bool>,
        light: Vec<u8>,
    }
    impl Provider for Fake {
        fn read(&mut self, _: bool) -> Reading {
            if self.wanted.is_some() {
                self.delay -= 1;
                if self.delay == 0 {
                    self.on = self.wanted.take().unwrap()
                }
            }
            Reading {
                wifi: Some(self.on),
                ..Default::default()
            }
        }
        fn turn(&mut self, _: Tile, on: bool) {
            self.wanted = Some(on)
        }
        fn light(&mut self, _: &str, value: u8) {
            self.light.push(value)
        }
    }
    fn fake(delay: i32) -> Fake {
        Fake {
            on: true,
            delay,
            wanted: None,
            light: vec![],
        }
    }
    #[test]
    fn a_switch_waits_for_windows() {
        for (delay, end) in [(2, Shown::Off), (-1, Shown::On)] {
            let mut p = fake(delay);
            let mut b = Board::default();
            let start = Instant::now();
            assert!(b.tiles(&Quick::default()).iter().all(|t| t.0 != Wifi));
            b.learn(p.read(false));
            assert!(b.tiles(&Quick::default()).iter().any(|t| t.0 == Wifi));
            assert_eq!(b.shown(Wifi), Some(Shown::On));
            let Some(Order::Turn(t, on)) = b.press(Wifi, false, start) else {
                panic!()
            };
            p.turn(t, on);
            assert!(!on && b.press(Wifi, false, start).is_none());
            for i in 1..3 {
                b.learn(p.read(false));
                let expected = if i == delay { end } else { Shown::Working };
                assert_eq!(b.shown(Wifi), Some(expected));
            }
            assert!(b.late(start + PATIENCE / 2).is_none());
            let said = b.late(start + PATIENCE);
            assert_eq!(said.is_some(), delay < 0);
            assert_eq!(b.shown(Wifi), Some(end));
        }
    }
    #[test]
    fn turning_off_what_is_used_asks_first() {
        let mut b = Board::default();
        let device = |name: &str| Device {
            name: name.into(),
            battery: None,
        };
        b.learn(Reading {
            wifi: Some(true),
            bluetooth: Some(true),
            airplane: Some(false),
            devices: vec![device("Teclado")],
            ..Default::default()
        });
        let now = Instant::now();
        for (t, word) in [
            (Bluetooth, "Teclado"),
            (Wifi, "Wi-Fi"),
            (Airplane, "Bluetooth"),
        ] {
            assert!(b.press(t, true, now).is_none());
            assert!(!b.working());
            let ask = b.ask.take().unwrap();
            assert!(ask.text.contains(word), "{}", ask.text);
            assert_eq!(ask.order, Order::Turn(t, t == Airplane));
        }
        // Encender una radio nunca pregunta, y salir del modo avión tampoco.
        b.learn(Reading {
            wifi: Some(false),
            airplane: Some(true),
            ..Default::default()
        });
        assert_eq!(b.press(Wifi, true, now), Some(Order::Turn(Wifi, true)));
        assert_eq!(
            b.press(Airplane, true, now),
            Some(Order::Turn(Airplane, false))
        );
        // Si este Windows guarda la luz nocturna de otra forma, no hay nada que pedirle.
        assert!(b.press(Night, true, now).is_none() && b.shown(Night).is_none());
        assert!(b.press(Bluetooth, true, now).is_none() && b.ask.is_none());
    }
    #[test]
    fn the_thread_confirms_and_joins_steps() {
        let (orders, work) = channel();
        let mut p = fake(2);
        for v in [10, 20, 30] {
            orders.send(Order::Light("panel".into(), v)).unwrap()
        }
        orders.send(Order::Turn(Wifi, false)).unwrap();
        let mut seen = vec![];
        let mut end = Some(orders);
        serve(&mut p, &work, |r| {
            seen.push(r.wifi);
            if r.wifi == Some(false) {
                end = None
            }
        });
        assert_eq!(seen, [Some(true), Some(false)]);
        assert_eq!(p.light, [30]);
    }
    #[test]
    fn tiles_survive_an_unknown_one() {
        let mut q = Quick {
            tiles: ["wifi", "futuro", "wifi", "avion"].map(String::from).into(),
            wide: vec!["wifi".into()],
        };
        let mut d = Draft { list: q.list() };
        assert_eq!(d.list, [(Wifi, true), (Airplane, false)]);
        assert_eq!(d.free().len(), Tile::ALL.len() - 2);
        d.shift(Wifi, 5);
        q.store(&d.list);
        assert_eq!(q.tiles, ["avion", "wifi", "futuro"]);
        assert_eq!(q.wide, ["wifi"]);
        for (list, rows) in [
            (vec![(Wifi, true), (Bluetooth, true), (Dark, false)], 2),
            (vec![(Dark, false), (Wifi, true), (Bluetooth, true)], 2),
            (vec![], 0),
        ] {
            let (areas, height) = place(&list);
            assert_eq!(height, rows * (TILE + GAP));
            for (i, [x, y, w, _]) in areas.iter().enumerate() {
                assert!(x + w <= W - SIDE);
                let apart = |o: &[i32; 4]| o[1] != *y || o[0] >= x + w || o[0] + o[2] <= *x;
                assert!(areas[..i].iter().all(apart));
            }
        }
        for t in Tile::ALL {
            assert_eq!(Tile::find(t.id()), Some(t))
        }
    }
    #[test]
    fn addresses() {
        let id = "Bluetooth#Bluetooth00:11:22:33:44:55-aa:bb:cc:dd:ee:ff";
        assert_eq!(radios::address(id).as_deref(), Some("AABBCCDDEEFF"));
        assert!(radios::address("Bluetooth#otro").is_none());
    }
}
