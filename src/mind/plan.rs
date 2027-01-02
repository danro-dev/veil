//! Usar el plan de ChatGPT sin una clave: se entra en el navegador, en la página de OpenAI, y VEIL
//! recibe un permiso para preguntar con ese plan. La contraseña nunca pasa por acá. Es la vía que
//! OpenAI da a los programas de código abierto: sin registro previo ni secreto en el programa.
//! Lo que llega vive en el almacén de Windows y no se muestra, no se anota y no va en una dirección.
pub(super) mod door;
mod keep;
use super::client::Fault;
use crate::{
    net::{self, encode, Halt, Request},
    seal,
};
use keep::hold;
pub use keep::Account;
use serde_json::Value;
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// Con este nombre se presenta quien todavía no tiene número.
const NEW: &str = "dynamic_agent_client";
/// Preguntar con el plan de quien entró. Sin esto lo demás no sirve.
const USE: &str = "chatgpt.tokens.use.direct";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
/// Dónde se ve cuánto queda del plan.
pub const USAGE: &str = "https://chatgpt.com/settings/usage";
/// Cuánto se espera a que la persona entre.
pub(super) const PATIENCE: Duration = Duration::from_secs(600);
/// Se renueva un poco antes de que venza, en segundos.
const EARLY: u64 = 120;
/// Lo que pueden diferir dos relojes, en segundos.
const SKEW: u64 = 60;

/// Las direcciones de OpenAI. Una prueba pone las suyas.
#[derive(Clone)]
pub struct Site {
    issuer: String,
    accounts: String,
    pub api: String,
    /// La de OpenRouter, que tiene su propia entrada.
    pub router: String,
}
impl Site {
    #[cfg(any(test, debug_assertions))]
    pub fn pretend(base: &str) -> Self {
        Self {
            issuer: base.into(),
            accounts: format!("{base}/api/accounts"),
            api: format!("{base}/v1"),
            router: base.into(),
        }
    }
    fn real() -> Self {
        Self {
            issuer: "https://auth.openai.com".into(),
            accounts: "https://auth.openai.com/api/accounts".into(),
            api: "https://api.openai.com/v1".into(),
            router: "https://openrouter.ai".into(),
        }
    }
}
/// Un OpenAI de mentira y quién hace de navegador.
#[cfg(debug_assertions)]
type Fake = (Site, Box<dyn Fn(&str) + Send>);
#[cfg(debug_assertions)]
static FAKE: Mutex<Option<Fake>> = Mutex::new(None);
/// Que toda VEIL hable con un servidor de mentira, sin abrir el navegador.
#[cfg(debug_assertions)]
pub fn point(site: Site, browser: impl Fn(&str) + Send + 'static) {
    *FAKE.lock().unwrap_or_else(PoisonError::into_inner) = Some((site, Box::new(browser)))
}
pub fn site() -> Site {
    #[cfg(debug_assertions)]
    if let Some((s, _)) = &*FAKE.lock().unwrap_or_else(PoisonError::into_inner) {
        return s.clone();
    }
    Site::real()
}
/// Abre la página del servicio en el navegador de la persona.
pub fn browse(url: &str) {
    #[cfg(debug_assertions)]
    if let Some((_, open)) = &*FAKE.lock().unwrap_or_else(PoisonError::into_inner) {
        return open(url);
    }
    crate::shell::launch(url)
}
/// Cada permiso para renovar sirve una sola vez: dos hilos a la vez dejarían afuera a la persona.
static TURN: Mutex<()> = Mutex::new(());
fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}
fn now() -> u64 {
    let t = std::time::UNIX_EPOCH.elapsed();
    t.map_or(0, |t| t.as_secs())
}
/// Quién está conectado, si hay alguien.
pub fn account() -> Option<Account> {
    Account::load().filter(Account::live)
}
/// De quién era una sesión que terminó.
pub fn ended() -> Option<String> {
    let own = Account::load().filter(|a| !a.live())?;
    (!own.subject.is_empty()).then_some(own.email)
}
pub(super) fn form(pairs: &[(&str, &str)]) -> String {
    let one = |(k, v): &(&str, &str)| format!("{k}={}", encode(v));
    pairs.iter().map(one).collect::<Vec<_>>().join("&")
}
/// Un pedido a la parte de cuentas. No se corta a mitad de camino: lo que se entrega ahí no vuelve.
fn post(url: &str, pairs: &[(&str, &str)], wait: u64) -> Result<Value, Refusal> {
    let r = Request::post(url, form(pairs))
        .with("Content-Type", "application/x-www-form-urlencoded")
        .with("Accept", "application/json");
    let r = r.wait(wait).limit(256 << 10).send().map_err(Refusal::Net)?;
    let v = r.json().unwrap_or_default();
    if r.ok() {
        return Ok(v);
    }
    let code = [&v["error"], &v["error"]["code"], &v["code"]];
    let code = code.iter().find_map(|c| c.as_str()).unwrap_or_default();
    Err(Refusal::Said(r.status, code.into()))
}
#[derive(Debug, PartialEq)]
enum Refusal {
    Net(net::Error),
    /// El número y el código, que no lleva nada de la persona.
    Said(u16, String),
}
impl Refusal {
    /// Ya no sirve lo que hay guardado: hay que volver a entrar.
    fn over(&self) -> bool {
        const OVER: [&str; 6] = [
            "invalid_grant",
            "invalid_refresh_token",
            "token_expired",
            "refresh_token_expired",
            "refresh_token_invalidated",
            "refresh_token_reused",
        ];
        matches!(self, Refusal::Said(_, code) if OVER.contains(&code.as_str()))
    }
    fn fault(self) -> Fault {
        match self {
            Refusal::Net(e) => Fault::Net(e),
            Refusal::Said(429, _) => Fault::Busy,
            Refusal::Said(500.., _) => Fault::Down,
            Refusal::Said(_, code) => Fault::Bad(word(&code)),
        }
    }
}
/// Un código ajeno, solo si parece un código.
fn word(text: &str) -> String {
    let fine = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    if text.len() <= 80 && text.chars().all(fine) {
        text.into()
    } else {
        String::new()
    }
}
/// Lo que entrega OpenAI al entrar o al renovar.
struct Given {
    access: String,
    refresh: String,
    id: String,
    until: u64,
    scopes: String,
}
impl Given {
    fn read(v: &Value) -> Option<Self> {
        let get = |k: &str| {
            let s = v[k].as_str().unwrap_or_default();
            // Va en una cabecera: nada que no sea una letra visible.
            (s.len() <= 16_000 && s.bytes().all(|b| b.is_ascii_graphic())).then(|| s.to_owned())
        };
        let bearer = v["token_type"].as_str().unwrap_or("bearer");
        let out = Self {
            access: get("access_token")?,
            refresh: get("refresh_token")?,
            id: get("id_token").unwrap_or_default(),
            until: now() + v["expires_in"].as_u64().unwrap_or(3600).min(30 * 86_400),
            scopes: v["scope"].as_str().unwrap_or_default().into(),
        };
        (!out.access.is_empty() && bearer.eq_ignore_ascii_case("bearer")).then_some(out)
    }
}
/// Lo que se inventa para una sola vuelta.
struct Once {
    verifier: String,
    state: String,
    nonce: String,
}
fn address(site: &Site, own: &Account, once: &Once, back: &str) -> Option<String> {
    let challenge = seal::encode(&seal::sha256(once.verifier.as_bytes())?);
    let first = own.client.is_empty();
    let client = if first { NEW } else { &own.client };
    let mut pairs = vec![
        ("client_id", client),
        ("response_type", "code"),
        ("redirect_uri", back),
        ("scope", SCOPES),
        ("resource", &site.api),
        ("ext_agent_host_id", &own.host),
        ("state", &once.state),
        ("nonce", &once.nonce),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ];
    if first {
        pairs.push(("agent_name_hint", "VEIL"))
    }
    Some(format!("{}/authorize?{}", site.accounts, form(&pairs)))
}
/// Un número al azar con la forma que pide OpenAI (UUID versión 4).
fn fresh() -> Option<String> {
    let mut b = seal::random()?;
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let hex: String = b[..16].iter().map(|b| format!("{b:02x}")).collect();
    let cut = [
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..],
    ];
    Some(format!("urn:uuid:{}", cut.join("-")))
}
/// Entra: abre el navegador con `open`, espera a la persona y guarda la sesión.
pub fn enter(site: &Site, halt: &Halt, open: &dyn Fn(&str)) -> Result<Account, Fault> {
    let own = {
        let _hold = hold();
        let mut own = Account::load().unwrap_or_default();
        if own.host.is_empty() {
            own.host = fresh().ok_or(Fault::Odd)?;
            // Guardarlo antes de salir evita presentarse como otra copia si la vuelta no termina.
            if !own.save() {
                return Err(Fault::Store);
            }
        }
        own
    };
    let known = !own.client.is_empty();
    let done = go_in(site, halt, open, &own);
    // OpenAI pudo olvidar el número de esta copia. Sin una sesión viva no hay nada que perder: la
    // próxima vuelta se presenta de nuevo.
    // Se mira lo que hay ahora: mientras tanto pudo entrar otra vuelta, o borrarse todo.
    if done.is_err() && known {
        let _hold = hold();
        let old = Account::load().filter(|a| !a.live() && a.client == own.client);
        if let Some(mut old) = old {
            old.client.clear();
            old.save();
        }
    }
    done
}
fn go_in(site: &Site, halt: &Halt, open: &dyn Fn(&str), own: &Account) -> Result<Account, Fault> {
    let door = door::Door::open().map_err(|_| Fault::Port)?;
    let secret = || seal::secret().ok_or(Fault::Odd);
    let once = Once {
        verifier: secret()?,
        state: secret()?,
        nonce: secret()?,
    };
    let back = door.url();
    open(&address(site, own, &once, &back).ok_or(Fault::Odd)?);
    let (said, page) = door.wait(&once.state, PATIENCE, halt)?;
    let done = trade(site, halt, own, &once, &back, said);
    match &done {
        Ok(_) => page.close(
            tr!("VEIL está conectado"),
            tr!("Ya podés cerrar esta pestaña y volver a VEIL."),
        ),
        Err(why) => page.close(
            tr!("No se pudo conectar"),
            &escape(&why.text(super::client::Who::Plan)),
        ),
    }
    done
}
pub(super) fn escape(text: &str) -> String {
    let text = text.replace('&', "&amp;");
    text.replace('<', "&lt;").replace('>', "&gt;")
}
/// Cambia el código que trajo el navegador por la sesión, y revisa que sea de quien dice.
fn trade(
    site: &Site,
    halt: &Halt,
    own: &Account,
    once: &Once,
    back: &str,
    said: door::Back,
) -> Result<Account, Fault> {
    if said.issuer.is_some_and(|i| i != site.issuer) {
        return Err(Fault::Odd);
    }
    if let Some(error) = said.error {
        return Err(match error.as_str() {
            "access_denied" => Fault::Declined,
            other => Fault::Bad(word(other)),
        });
    }
    let client = match (said.client, own.client.is_empty()) {
        (Some(c), true) if !word(&c).is_empty() && c != NEW => c,
        (Some(c), false) if c != own.client => return Err(Fault::Odd),
        (_, false) => own.client.clone(),
        _ => return Err(Fault::Odd),
    };
    let v = post(
        &format!("{}/oauth/token", site.accounts),
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &client),
            ("code", &said.code),
            ("code_verifier", &once.verifier),
            ("redirect_uri", back),
            ("resource", &site.api),
        ],
        30,
    )
    .map_err(Refusal::fault)?;
    let given = Given::read(&v).ok_or(Fault::Odd)?;
    let whole = || {
        if given.refresh.is_empty() || !given.scopes.split(' ').any(|s| s == USE) {
            return Err(Fault::Consent);
        }
        let r = Request::get(&format!("{}/.well-known/jwks.json", site.issuer));
        let r = r
            .with("Accept", "application/json")
            .wait(20)
            .halt(&Halt::default());
        let keys = r.send().map_err(Fault::Net)?.json().unwrap_or_default();
        let who = identity(&given.id, &keys, &site.issuer, &client, &once.nonce, now());
        let (subject, email) = who.ok_or(Fault::Odd)?;
        let new = Account {
            client: client.clone(),
            subject,
            email,
            access: given.access.clone(),
            refresh: given.refresh.clone(),
            until: given.until,
            ..own.clone()
        };
        let _hold = hold();
        // Cancelar o borrar todo valen aunque el navegador ya haya vuelto.
        if halt.raised() {
            return Err(Fault::Net(net::Error::Stopped));
        }
        if new.save() {
            Ok(new)
        } else {
            Err(Fault::Store)
        }
    };
    let done = whole();
    // Un permiso que no se va a usar no se deja abierto.
    if done.is_err() && !given.refresh.is_empty() {
        revoke(site, &client, &given.refresh, 10);
    }
    done
}
/// Quién entró, si el papel lo firmó OpenAI, es para esta copia, de esta vuelta y no venció.
fn identity(
    token: &str,
    keys: &Value,
    issuer: &str,
    client: &str,
    nonce: &str,
    now: u64,
) -> Option<(String, String)> {
    let mut parts = token.split('.');
    let (head, body, signature) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let read = |s: &str| serde_json::from_slice::<Value>(&seal::decode(s)?).ok();
    let (top, claims) = (read(head)?, read(body)?);
    if top["alg"] != "RS256" {
        return None;
    }
    let id = top["kid"].as_str()?;
    let key = keys["keys"].as_array()?.iter().find(|k| {
        k["kid"] == id && k["kty"] == "RSA" && k["use"].as_str().unwrap_or("sig") == "sig"
    })?;
    let bytes = |k: &str| seal::decode(key[k].as_str()?);
    let data = &token[..head.len() + 1 + body.len()];
    let (n, e) = (bytes("n")?, bytes("e")?);
    if !seal::signed(data.as_bytes(), &seal::decode(signature)?, &n, &e) {
        return None;
    }
    let mine = match &claims["aud"] {
        Value::String(s) => s == client,
        // Si es para varios, tiene que decir a quién se le entregó.
        Value::Array(all) => {
            all.iter().any(|a| a == client) && (all.len() == 1 || claims["azp"] == client)
        }
        _ => false,
    };
    let azp = claims["azp"].as_str().is_none_or(|a| a == client);
    let time = |k: &str| claims[k].as_u64();
    let fresh = time("exp")? + SKEW > now && time("iat")? <= now + SKEW;
    let same = claims["nonce"]
        .as_str()
        .is_some_and(|n| seal::same(n, nonce));
    if !mine || !azp || !fresh || !same || claims["iss"] != issuer {
        return None;
    }
    let subject = claims["sub"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 255)?;
    let email = claims["email"].as_str().unwrap_or_default();
    let shown = email.len() <= 254 && !email.contains(char::is_control);
    Some((
        subject.into(),
        if shown { email.into() } else { String::new() },
    ))
}
/// El permiso para un pedido, renovado si hace falta. `stale` es uno que OpenAI acaba de rechazar.
pub fn token(site: &Site, stale: Option<&str>) -> Result<String, Fault> {
    let _one = turn();
    let own = Account::load().ok_or(Fault::Login)?;
    if !own.live() {
        // Si se sabe de quién era, la sesión existió y terminó.
        return Err(if own.subject.is_empty() {
            Fault::Login
        } else {
            Fault::Again
        });
    }
    if own.until > now() + EARLY && stale != Some(&own.access) {
        return Ok(own.access);
    }
    refreshed(site, &own)
}
/// Cambia el permiso por uno nuevo. De a uno: con `turn` tomado.
fn refreshed(site: &Site, own: &Account) -> Result<String, Fault> {
    let v = post(
        &format!("{}/oauth/token", site.accounts),
        &[
            ("grant_type", "refresh_token"),
            ("client_id", &own.client),
            ("refresh_token", &own.refresh),
            ("resource", &site.api),
        ],
        30,
    );
    let v = match v {
        Ok(v) => v,
        Err(why) if why.over() => {
            let _hold = hold();
            let Some(now) = kept(own) else {
                return Err(Fault::Login);
            };
            Account {
                email: now.email.clone(),
                subject: now.subject.clone(),
                ..now.bare()
            }
            .save();
            return Err(Fault::Again);
        }
        Err(why) => return Err(why.fault()),
    };
    let given = Given::read(&v).ok_or(Fault::Odd)?;
    let refresh = if given.refresh.is_empty() {
        own.refresh.clone()
    } else {
        given.refresh
    };
    {
        let _hold = hold();
        // Mientras se renovaba pudieron desconectarla o borrar todo: eso manda.
        if let Some(now) = kept(own) {
            let new = Account {
                access: given.access.clone(),
                refresh,
                until: given.until,
                ..now
            };
            return if new.save() || new.save() {
                Ok(given.access)
            } else {
                Err(Fault::Store)
            };
        }
    }
    revoke(site, &own.client, &refresh, 10);
    Err(Fault::Login)
}
/// Lo guardado, si sigue siendo la misma sesión. Con `hold` tomado.
fn kept(own: &Account) -> Option<Account> {
    Account::load().filter(|a| a.refresh == own.refresh)
}
/// Le dice a OpenAI que ese permiso ya no vale. Devuelve si lo confirmó.
fn revoke(site: &Site, client: &str, refresh: &str, wait: u64) -> bool {
    let pairs = [
        ("token", refresh),
        ("token_type_hint", "refresh_token"),
        ("client_id", client),
    ];
    post(&format!("{}/oauth/revoke", site.accounts), &pairs, wait).is_ok()
}
/// Sale de la cuenta. Acá se borra siempre; devuelve si OpenAI también lo confirmó.
pub fn leave(site: &Site) -> bool {
    let _one = turn();
    let own = {
        let _hold = hold();
        let Some(own) = Account::load() else {
            return true;
        };
        own.bare().save();
        own
    };
    !own.live() || revoke(site, &own.client, &own.refresh, 15)
}
/// Borra todas las claves de VEIL, también esta sesión. Devuelve cómo avisarle a OpenAI, para
/// hacerlo aparte. Si se estaba entrando, hay que dejar de esperar antes.
pub fn wipe() -> Option<impl FnOnce() + Send> {
    let _hold = hold();
    let own = account();
    crate::vault::forget_all();
    let (own, site) = (own?, site());
    Some(move || {
        revoke(&site, &own.client, &own.refresh, 8);
    })
}
/// Ya leyó que usa su plan.
pub fn told() {
    let _hold = hold();
    if let Some(own) = Account::load().filter(|a| !a.told) {
        Account { told: true, ..own }.save();
    }
}
#[cfg(any(test, debug_assertions))]
pub mod fake;
#[cfg(debug_assertions)]
mod trial;
#[cfg(debug_assertions)]
pub use trial::trial;
#[cfg(test)]
mod test;
