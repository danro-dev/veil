//! Aparatos Bluetooth: los vinculados, los que hay cerca y lo que se les pide. Un hilo habla con
//! Windows y deja el estado a la vista; la página solo lo dibuja.
use crate::{output, quick::radios};
use std::{
    collections::BTreeMap,
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, Ref, Result, HSTRING},
    Devices::{
        Bluetooth::{BluetoothDevice, BluetoothLEDevice},
        Enumeration::*,
    },
    Foundation::{Deferral, IPropertyValue, PropertyType, TypedEventHandler},
};
use windows_collections::IIterable;

const ANY: &str = r#"(System.Devices.Aep.ProtocolId:="{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}" OR System.Devices.Aep.ProtocolId:="{bb7bb05e-5972-42b5-94fc-76eaa7084d49}")"#;
const PAIRED: &str = "System.Devices.Aep.IsPaired";
const CONNECTED: &str = "System.Devices.Aep.IsConnected";
const CONTAINER: &str = "System.Devices.Aep.ContainerId";
const MAJOR: &str = "System.Devices.Aep.Bluetooth.Cod.Major";
const LOOKS: &str = "System.Devices.Aep.Bluetooth.Le.Appearance.Category";
/// Lo que se busca antes de parar solo: buscar le quita aire a los auriculares.
const SEARCH: Duration = Duration::from_secs(40);
/// Lo que se espera a que un aparato conteste.
const ANSWER: Duration = Duration::from_secs(12);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    Audio,
    Input,
    Phone,
    Computer,
    #[default]
    Other,
}
impl Kind {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Audio => "\u{e7f6}",
            Self::Input => "\u{e765}",
            Self::Phone => "\u{e8ea}",
            Self::Computer => "\u{e977}",
            Self::Other => "\u{e702}",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thing {
    pub name: String,
    /// Uno por protocolo: el mismo aparato aparece como clásico y como de bajo consumo.
    pub ids: Vec<String>,
    pub paired: bool,
    pub connected: bool,
    pub battery: Option<u8>,
    pub kind: Kind,
    container: String,
}
impl Thing {
    pub fn id(&self) -> &str {
        self.ids.first().map_or("", String::as_str)
    }
}
/// Lo que está pasando con un aparato.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work {
    Join,
    Leave,
    Pair,
    Forget,
}
impl Work {
    pub fn text(self) -> &'static str {
        match self {
            Self::Join => tr!("Conectando…"),
            Self::Leave => tr!("Desconectando…"),
            Self::Pair => tr!("Vinculando…"),
            Self::Forget => tr!("Olvidando…"),
        }
    }
}
/// Un número que hay que comparar, o escribir en el aparato.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub name: String,
    pub digits: String,
    pub compare: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub things: Vec<Thing>,
    pub searching: bool,
    pub busy: Option<(String, Work)>,
    pub pin: Option<Pin>,
    pub said: String,
    /// Ya llegó la primera lista.
    pub known: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Search(bool),
    Ask(String, Work),
}
#[derive(Default)]
struct Shared {
    state: State,
    /// Lo que se ve al buscar, por identificador.
    near: BTreeMap<String, DeviceInformation>,
    /// La vinculación que espera un sí.
    waiting: Option<(DevicePairingRequestedEventArgs, Deferral)>,
    gone: bool,
}
type Common = Arc<Mutex<Shared>>;
fn hold(c: &Common) -> MutexGuard<'_, Shared> {
    c.lock().unwrap_or_else(|e| e.into_inner())
}
fn wanted() -> IIterable<HSTRING> {
    let all = [PAIRED, CONNECTED, CONTAINER, MAJOR, LOOKS];
    all.map(HSTRING::from).to_vec().into()
}
fn property(d: &DeviceInformation, key: &str) -> Option<IPropertyValue> {
    d.Properties().ok()?.Lookup(&key.into()).ok()?.cast().ok()
}
fn flag(d: &DeviceInformation, key: &str) -> bool {
    property(d, key).is_some_and(|v| v.GetBoolean().unwrap_or(false))
}
/// Windows cambia el ancho del número según la versión.
fn number(d: &DeviceInformation, key: &str) -> Option<u32> {
    let v = property(d, key)?;
    match v.Type().ok()? {
        PropertyType::UInt8 => v.GetUInt8().ok().map(u32::from),
        PropertyType::UInt16 => v.GetUInt16().ok().map(u32::from),
        _ => v.GetUInt32().ok(),
    }
}
/// Clase de aparato de la norma: la mayor de los clásicos o la apariencia de los de bajo consumo.
fn kind(major: Option<u32>, looks: Option<u32>) -> Kind {
    match (major, looks) {
        (Some(1), _) | (_, Some(2)) => Kind::Computer,
        (Some(2), _) | (_, Some(1)) => Kind::Phone,
        (Some(4), _) | (_, Some(33 | 34 | 37)) => Kind::Audio,
        (Some(5), _) | (_, Some(15)) => Kind::Input,
        _ => Kind::Other,
    }
}
fn thing(d: &DeviceInformation) -> Option<Thing> {
    let name = d.Name().ok()?.to_string().trim().to_owned();
    // Sin nombre no se puede elegir. Cuando lo diga, aparece.
    if name.is_empty() {
        return None;
    }
    let container = property(d, CONTAINER).and_then(|v| v.GetGuid().ok());
    Some(Thing {
        name,
        ids: vec![d.Id().ok()?.to_string()],
        paired: flag(d, PAIRED),
        connected: flag(d, CONNECTED),
        battery: None,
        kind: kind(number(d, MAJOR), number(d, LOOKS)),
        container: container.map_or(String::new(), |g| format!("{g:?}")),
    })
}
fn classic(id: &str) -> bool {
    id.starts_with("Bluetooth#")
}
/// Junta las dos caras de un mismo aparato y ordena: conectados, vinculados y los de cerca.
fn join(all: Vec<Thing>) -> Vec<Thing> {
    let mut out: Vec<Thing> = vec![];
    for t in all {
        let twin = out.iter_mut().find(|o| {
            let new = |id: &String| !o.ids.iter().any(|own| classic(own) == classic(id));
            o.name == t.name && t.ids.iter().all(new)
        });
        let Some(o) = twin else {
            out.push(t);
            continue;
        };
        // La cara sin vincular de uno vinculado no suma nada.
        if o.paired && !t.paired {
            continue;
        }
        if t.paired && !o.paired {
            *o = t;
            continue;
        }
        o.connected |= t.connected;
        o.battery = o.battery.or(t.battery);
        if o.kind == Kind::Other {
            o.kind = t.kind
        }
        if o.container.is_empty() {
            o.container = t.container
        }
        o.ids.extend(t.ids);
        o.ids.sort_by_key(|id| !classic(id))
    }
    out.sort_by_key(|t| (!t.connected, !t.paired, t.name.to_lowercase()));
    out
}
fn paired() -> Result<Vec<Thing>> {
    let mut out: Vec<Thing> = vec![];
    // Los selectores de Windows no salen a buscar: una consulta propia tarda medio minuto.
    for query in [
        BluetoothDevice::GetDeviceSelectorFromPairingState(true)?,
        BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?,
    ] {
        let all =
            DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&query, &wanted())?;
        out.extend(all.join()?.into_iter().filter_map(|d| thing(&d)))
    }
    out.retain(|t| t.paired);
    for t in out.iter_mut().filter(|t| t.connected) {
        t.battery = radios::address(t.id()).and_then(|a| radios::battery(&a))
    }
    Ok(out)
}
/// La búsqueda en marcha. Al soltarla para.
struct Search {
    watcher: DeviceWatcher,
    since: Instant,
}
impl Search {
    fn new(common: &Common) -> Result<Self> {
        let kind = DeviceInformationKind::AssociationEndpoint;
        let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
            &ANY.into(),
            &wanted(),
            kind,
        )?;
        let own = common.clone();
        watcher.Added(&TypedEventHandler::new(move |_, d| {
            let d: Ref<DeviceInformation> = d;
            if let Some(d) = d.as_ref() {
                hold(&own).near.insert(d.Id()?.to_string(), d.clone());
            }
            Ok(())
        }))?;
        let own = common.clone();
        watcher.Updated(&TypedEventHandler::new(move |_, u| {
            let u: Ref<DeviceInformationUpdate> = u;
            if let Some(u) = u.as_ref() {
                if let Some(d) = hold(&own).near.get(&u.Id()?.to_string()) {
                    d.Update(u)?
                }
            }
            Ok(())
        }))?;
        let own = common.clone();
        watcher.Removed(&TypedEventHandler::new(move |_, u| {
            let u: Ref<DeviceInformationUpdate> = u;
            if let Some(u) = u.as_ref() {
                hold(&own).near.remove(&u.Id()?.to_string());
            }
            Ok(())
        }))?;
        watcher.Start()?;
        Ok(Self {
            watcher,
            since: Instant::now(),
        })
    }
}
impl Drop for Search {
    fn drop(&mut self) {
        let _ = self.watcher.Stop();
    }
}
struct Hand {
    common: Common,
    dock: isize,
    search: Option<Search>,
}
impl Hand {
    fn tell(&self, change: impl FnOnce(&mut State)) {
        let mut own = hold(&self.common);
        let old = own.state.clone();
        change(&mut own.state);
        let fresh = own.state != old;
        drop(own);
        if fresh {
            crate::events::ready(self.dock)
        }
    }
    fn read(&mut self) {
        if self
            .search
            .as_ref()
            .is_some_and(|s| s.since.elapsed() > SEARCH)
        {
            self.search = None
        }
        let mut all = paired().unwrap_or_default();
        let near: Vec<Thing> = {
            let own = hold(&self.common);
            own.near.values().filter_map(thing).collect()
        };
        all.extend(near.into_iter().filter(|t| !t.paired));
        let things = join(all);
        let searching = self.search.is_some();
        self.tell(|s| {
            s.things = things;
            s.searching = searching;
            s.known = true
        })
    }
    fn find(&self, id: &str) -> Option<Thing> {
        let own = hold(&self.common);
        let all = &own.state.things;
        all.iter().find(|t| t.ids.iter().any(|i| i == id)).cloned()
    }
    fn obey(&mut self, order: Order) {
        match order {
            Order::Search(on) => {
                hold(&self.common).near.clear();
                self.search = on.then(|| Search::new(&self.common).ok()).flatten();
                let failed = on && self.search.is_none();
                self.tell(|s| {
                    s.said = if failed {
                        tr!("Windows no dejó buscar. Fijate que el Bluetooth esté encendido").into()
                    } else {
                        String::new()
                    }
                })
            }
            Order::Ask(id, what) => {
                let Some(t) = self.find(&id) else { return };
                self.tell(|s| {
                    s.busy = Some((id.clone(), what));
                    s.said.clear()
                });
                let said = match what {
                    Work::Join | Work::Leave => self.link(&t, what == Work::Join),
                    Work::Pair => self.pair(&t),
                    Work::Forget => forget(&t),
                };
                if what == Work::Pair {
                    // Ya no está entre los nuevos.
                    hold(&self.common).near.retain(|id, _| !t.ids.contains(id))
                }
                self.read();
                self.tell(|s| {
                    s.busy = None;
                    s.pin = None;
                    s.said = said
                })
            }
        }
    }
    fn link(&mut self, t: &Thing, on: bool) -> String {
        let addresses = t.ids.iter().filter_map(|id| radios::address(id));
        let done = addresses
            .filter_map(|a| output::link(&t.container, &a, on).ok())
            .sum::<usize>();
        if done == 0 {
            return say!(
                "Windows no tiene a «{}» como aparato de sonido",
                "Windows doesn’t list “{}” as an audio device",
                t.name
            );
        }
        let end = Instant::now() + ANSWER;
        while Instant::now() < end && !hold(&self.common).gone {
            std::thread::sleep(Duration::from_millis(400));
            let now = paired().unwrap_or_default();
            if now
                .iter()
                .any(|n| t.ids.contains(&n.ids[0]) && n.connected == on)
            {
                let word = if on { "conectado" } else { "desconectado" };
                return say!("«{}»: {word}", "“{}”: {word}", t.name);
            }
        }
        if on {
            say!(
                "«{}» no contesta. Fijate que esté encendido y cerca",
                "“{}” isn’t answering. Check that it’s on and nearby",
                t.name
            )
        } else {
            say!("«{}» sigue conectado", "“{}” is still connected", t.name)
        }
    }
    fn pair(&mut self, t: &Thing) -> String {
        let run = || -> Result<DevicePairingResultStatus> {
            let info = DeviceInformation::CreateFromIdAsync(&t.id().into())?.join()?;
            let custom = info.Pairing()?.Custom()?;
            let (common, dock, name) = (self.common.clone(), self.dock, t.name.clone());
            custom.PairingRequested(&TypedEventHandler::new(move |_, args| {
                let args: Ref<DevicePairingRequestedEventArgs> = args;
                let args = args.ok()?;
                let kind = args.PairingKind()?;
                let pin = Pin {
                    name: name.clone(),
                    digits: args.Pin().map(|p| p.to_string()).unwrap_or_default(),
                    compare: kind == DevicePairingKinds::ConfirmPinMatch,
                };
                let mut own = hold(&common);
                if pin.compare {
                    if own.gone {
                        return Ok(());
                    }
                    own.waiting = Some((args.clone(), args.GetDeferral()?));
                    own.state.pin = Some(pin)
                } else {
                    // Pedirlo desde el panel ya es la confirmación.
                    args.Accept()?;
                    if kind == DevicePairingKinds::DisplayPin {
                        own.state.pin = Some(pin)
                    }
                }
                drop(own);
                crate::events::ready(dock);
                Ok(())
            }))?;
            let kinds = DevicePairingKinds::ConfirmOnly
                | DevicePairingKinds::DisplayPin
                | DevicePairingKinds::ConfirmPinMatch;
            custom.PairAsync(kinds)?.join()?.Status()
        };
        use DevicePairingResultStatus as S;
        let name = &t.name;
        match run() {
            Ok(S::Paired | S::AlreadyPaired) => {
                say!("«{name}» quedó vinculado", "“{name}” is now paired")
            }
            Ok(S::PairingCanceled | S::RejectedByHandler) => tr!("Vinculación cancelada").into(),
            Ok(S::NoSupportedProfiles) => say!(
                "Windows no sabe usar «{name}»",
                "Windows doesn’t know how to use “{name}”"
            ),
            Ok(S::RequiredHandlerNotRegistered) => {
                say!(
                    "«{name}» pide un código. Vinculalo desde Windows",
                    "“{name}” asks for a code. Pair it from Windows"
                )
            }
            _ => say!(
                "«{name}» no aceptó. Ponelo en modo de vinculación y probá de nuevo",
                "“{name}” didn’t accept. Put it in pairing mode and try again"
            ),
        }
    }
}
fn forget(t: &Thing) -> String {
    let one = |id: &String| -> Result<bool> {
        let info = DeviceInformation::CreateFromIdAsync(&id.into())?.join()?;
        let status = info.Pairing()?.UnpairAsync()?.join()?.Status()?;
        Ok(matches!(
            status,
            DeviceUnpairingResultStatus::Unpaired | DeviceUnpairingResultStatus::AlreadyUnpaired
        ))
    };
    // Las dos caras, aunque la primera falle.
    let done: Vec<bool> = t.ids.iter().map(|id| one(id).unwrap_or(false)).collect();
    if done.contains(&true) {
        say!(
            "«{}» ya no está vinculado",
            "“{}” is no longer paired",
            t.name
        )
    } else {
        say!(
            "Windows no pudo olvidar a «{}»",
            "Windows couldn’t remove “{}”",
            t.name
        )
    }
}
/// Bluetooth con su página abierta.
pub struct Blue {
    orders: Sender<Order>,
    common: Common,
}
impl Blue {
    pub fn new(dock: isize) -> Self {
        let (orders, work) = channel();
        let common = Common::default();
        let own = common.clone();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::*;
            let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            let mut hand = Hand {
                common: own,
                dock,
                search: None,
            };
            hand.serve(&work);
            drop(hand);
            if ready {
                unsafe { CoUninitialize() }
            }
        });
        Self { orders, common }
    }
    pub fn send(&self, order: Order) {
        if crate::paths::tame() {
            return;
        }
        let _ = self.orders.send(order);
    }
    pub fn state(&self) -> State {
        hold(&self.common).state.clone()
    }
    /// Contesta si los números coinciden. Decir que no es dejar que venza sin aceptar.
    pub fn answer(&self, yes: bool) {
        answer(&mut hold(&self.common), yes)
    }
}
fn answer(own: &mut Shared, yes: bool) {
    own.state.pin = None;
    if let Some((args, wait)) = own.waiting.take() {
        if yes {
            let _ = args.Accept();
        }
        let _ = wait.Complete();
    }
}
impl Drop for Blue {
    fn drop(&mut self) {
        let mut own = hold(&self.common);
        own.gone = true;
        answer(&mut own, false)
    }
}
impl Hand {
    fn serve(&mut self, work: &Receiver<Order>) {
        loop {
            self.read();
            match work.recv_timeout(Duration::from_millis(1500)) {
                Ok(order) => self.obey(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}
/// Datos inventados para las vistas previas y las pruebas.
pub fn sample() -> State {
    let one = |name: &str, paired, connected, battery, kind| Thing {
        name: name.into(),
        ids: vec![format!("Bluetooth#{name}")],
        paired,
        connected,
        battery,
        kind,
        container: String::new(),
    };
    State {
        things: vec![
            one(tr!("Auriculares"), true, true, Some(80), Kind::Audio),
            one(tr!("Parlante de la cocina"), true, false, None, Kind::Audio),
            one(tr!("Teclado"), true, false, None, Kind::Input),
            one(tr!("Teléfono"), false, false, None, Kind::Phone),
        ],
        searching: true,
        known: true,
        ..Default::default()
    }
}
#[cfg(test)]
mod test {
    use super::*;
    fn one(name: &str, id: &str, paired: bool, connected: bool) -> Thing {
        Thing {
            name: name.into(),
            ids: vec![id.into()],
            paired,
            connected,
            ..Default::default()
        }
    }
    #[test]
    fn both_sides_of_a_device_are_one() {
        let all = join(vec![
            one("Auriculares", "BluetoothLE#1", true, false),
            one("Auriculares", "Bluetooth#1", true, true),
            one("Nuevo", "BluetoothLE#2", false, false),
            one("Auriculares", "BluetoothLE#3", false, false),
        ]);
        let names: Vec<_> = all.iter().map(|t| (t.name.as_str(), t.paired)).collect();
        assert_eq!(all[0].ids, ["Bluetooth#1", "BluetoothLE#1"]);
        assert!(all[0].connected);
        // El tercero se llama igual pero es otro aparato: no se esconde.
        assert_eq!(
            names,
            [
                ("Auriculares", true),
                ("Auriculares", false),
                ("Nuevo", false)
            ]
        );
        // La cara nueva de uno ya vinculado no se ofrece otra vez.
        for flip in [false, true] {
            let mut pair = vec![
                one("Ratón", "Bluetooth#1", true, false),
                one("Ratón", "BluetoothLE#1", false, false),
            ];
            if flip {
                pair.reverse()
            }
            let all = join(pair);
            assert_eq!((all.len(), all[0].id()), (1, "Bluetooth#1"));
        }
    }
    #[test]
    fn kinds() {
        assert_eq!(kind(Some(4), None), Kind::Audio);
        assert_eq!(kind(None, Some(15)), Kind::Input);
        assert_eq!(kind(Some(31), None), Kind::Other);
        assert_eq!(kind(None, None), Kind::Other);
    }
    /// Solo lee: no busca, no conecta ni vincula.
    #[test]
    #[ignore = "habla con el Bluetooth del equipo"]
    fn reads_the_real_ones() {
        let start = Instant::now();
        let all = join(paired().unwrap());
        println!("{:?}", start.elapsed());
        for t in all {
            let address = radios::address(t.id()).unwrap();
            let parts = output::count(&t.container, &address);
            assert!(t.kind != Kind::Audio || parts > 0);
            println!("{:?}, conectado: {}, partes: {parts}", t.kind, t.connected)
        }
    }
}
