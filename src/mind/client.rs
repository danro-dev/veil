//! Hablar con el servicio elegido. Todo bloquea: corre en un hilo propio.
use super::{
    plan,
    web::{self, Found},
    wire::{self, Answer, Call, End, Extras, Kind, Reader, Round, Step, Tool},
};
use crate::net::{self, Halt, Request};
use serde_json::{json, Value};

/// Una conversación entera, con lo que hizo en el medio, no pasa de acá.
const ROUNDS: usize = 8;
const LARGE: usize = 4 << 20;
/// Lo que se lee de un error.
const SMALL: usize = 64 << 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Who {
    Claude,
    /// El plan de ChatGPT de quien usa VEIL, sin clave.
    Plan,
    /// Muchos modelos con una sola cuenta, y algunos gratis.
    Router,
    OpenAi,
    /// Los modelos que NVIDIA deja probar.
    Nvidia,
    /// Otra dirección que hable como OpenAI.
    Other,
    /// En este equipo.
    Ollama,
}
impl Who {
    pub const ALL: [(&'static str, Who); 7] = [
        ("claude", Who::Claude),
        ("chatgpt", Who::Plan),
        ("openrouter", Who::Router),
        ("openai", Who::OpenAi),
        ("nvidia", Who::Nvidia),
        ("compatible", Who::Other),
        ("ollama", Who::Ollama),
    ];
    pub fn of(id: &str) -> Self {
        Self::ALL
            .iter()
            .find(|w| w.0 == id)
            .map_or(Who::Claude, |w| w.1)
    }
    /// También es el nombre de su clave en el almacén.
    pub fn id(self) -> &'static str {
        Self::ALL.iter().find(|w| w.1 == self).map_or("", |w| w.0)
    }
    pub fn name(self) -> &'static str {
        match self {
            Who::Claude => "Claude",
            Who::Plan => "ChatGPT",
            Who::Router => "OpenRouter",
            Who::OpenAi => "OpenAI",
            Who::Nvidia => "NVIDIA",
            Who::Other => tr!("Tu servicio"),
            Who::Ollama => "Ollama",
        }
    }
    fn kind(self) -> Kind {
        match self {
            Who::Claude => Kind::Claude,
            Who::Plan => Kind::Plan,
            _ => Kind::Chat,
        }
    }
    /// Si busca en internet por su cuenta. Los demás se arreglan con Wikipedia.
    pub fn seeks(self) -> bool {
        matches!(self, Who::Claude | Who::Plan | Who::OpenAi)
    }
    /// Se entra en el navegador, sin copiar una clave.
    pub fn enters(self) -> bool {
        matches!(self, Who::Plan | Who::Router)
    }
    /// Sus condiciones prohíben mandarle datos personales: no lee notas, calendario ni equipo.
    pub fn trial(self) -> bool {
        self == Who::Nvidia
    }
}
/// Por qué no contestó, en palabras y con qué hacer.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    NoKey,
    NoModel,
    NoAddress,
    Key,
    Money,
    Permit,
    Country,
    Model(String),
    Long,
    Busy,
    Down,
    /// Rechazó lo que se le mandó, y lo que dijo.
    Bad(String),
    Cut,
    Refused,
    /// Contestó algo que no se entiende.
    Odd,
    Closed,
    /// Falta entrar con la cuenta, o la sesión se terminó.
    Login,
    Again,
    /// Se terminó lo que incluye el plan por ahora.
    Spent,
    /// Se terminaron los pedidos gratis del día.
    Free,
    /// La cuenta no deja usar a quienes corren ese modelo.
    Policy,
    /// Esa cuenta no puede usar su plan desde otro programa.
    Plan,
    /// No dio permiso para usar el plan, o no quiso entrar.
    Consent,
    Declined,
    /// Esa cuenta o ese modelo no buscan en internet.
    NoWeb,
    /// Nadie entró a tiempo.
    Late,
    /// Este equipo no dejó esperar al navegador, o guardar la sesión.
    Port,
    Store,
    Net(net::Error),
}
impl Fault {
    pub fn text(&self, who: Who) -> String {
        let name = who.name();
        match self {
            Fault::NoKey if who == Who::Router => {
                tr!("Falta conectar OpenRouter en Personalización → Conexiones").into()
            }
            Fault::NoKey => say!(
                "Falta la clave de {name}. Se escribe en Personalización → Conexiones",
                "The {name} key is missing. Add it in Personalization → Connections"
            ),
            Fault::NoModel => tr!("Falta elegir un modelo en Personalización → Conexiones").into(),
            Fault::NoAddress => {
                tr!("Falta la dirección del servicio en Personalización → Conexiones").into()
            }
            Fault::Key if who == Who::Plan => Fault::Again.text(who),
            Fault::Permit if who == Who::Plan => Fault::Consent.text(who),
            Fault::Key if who == Who::Router => {
                tr!("OpenRouter no aceptó la clave. Volvé a conectar la cuenta en Personalización → Conexiones").into()
            }
            Fault::Key => say!(
                "{name} no aceptó la clave. Revisá que esté entera y que siga activa",
                "{name} didn’t accept the key. Check that it’s complete and still active"
            ),
            Fault::Money => say!(
                "La cuenta de {name} se quedó sin saldo o llegó a su tope de gasto",
                "The {name} account is out of credit or reached its spending limit"
            ),
            Fault::Permit => say!(
                "La clave de {name} no tiene permiso para esto",
                "The {name} key isn’t allowed to do this"
            ),
            Fault::Country => say!(
                "{name} no atiende desde este país",
                "{name} isn’t available in this country"
            ),
            Fault::Model(m) if who == Who::Ollama => say!(
                "Ollama no tiene el modelo «{m}». Elegí uno de los instalados",
                "Ollama doesn’t have the model “{m}”. Choose one that’s installed"
            ),
            Fault::Model(m) => say!(
                "{name} no conoce el modelo «{m}», o tu cuenta no lo tiene",
                "{name} doesn’t know the model “{m}”, or your account can’t use it"
            ),
            Fault::Long => {
                tr!("Es demasiado texto para este modelo. Empezá otra conversación o mandá menos")
                    .into()
            }
            Fault::Busy => say!(
                "{name} recibió demasiados pedidos. Probá de nuevo en un rato",
                "{name} got too many requests. Try again in a while"
            ),
            Fault::Down => say!(
                "{name} está con problemas. Probá de nuevo en un rato",
                "{name} is having problems. Try again in a while"
            ),
            Fault::Bad(why) if why.is_empty() => {
                say!("{name} rechazó el pedido", "{name} rejected the request")
            }
            Fault::Bad(why) => say!(
                "{name} rechazó el pedido: {why}",
                "{name} rejected the request: {why}"
            ),
            Fault::Cut => tr!("La respuesta se cortó antes del final").into(),
            Fault::Refused => say!(
                "{name} no quiso contestar esto",
                "{name} declined to answer this"
            ),
            Fault::Odd if who == Who::Plan => tr!("OpenAI contestó algo que VEIL no entiende. Revisá que la hora de Windows esté bien y probá de nuevo").into(),
            Fault::Odd => say!(
                "{name} contestó algo que VEIL no entiende. Revisá la dirección",
                "{name} answered something VEIL can’t read. Check the address"
            ),
            Fault::Closed => {
                tr!("Ollama no está abierto en este equipo. Abrilo y probá de nuevo").into()
            }
            Fault::Login => {
                tr!("Falta conectar tu cuenta de ChatGPT en Personalización → Conexiones").into()
            }
            Fault::Again => {
                tr!("La sesión de ChatGPT terminó. Volvé a conectarla en Personalización → Conexiones")
                    .into()
            }
            Fault::Spent => {
                tr!("Llegaste al límite de uso de tu plan de ChatGPT. Se comparte con todo lo que usa tu cuenta").into()
            }
            Fault::Free => {
                tr!("Se terminaron los pedidos gratis de hoy en OpenRouter. Vuelven mañana; con 10 créditos comprados alguna vez, son 1000 por día").into()
            }
            Fault::Policy => {
                tr!("Con los ajustes de privacidad de tu cuenta, en OpenRouter nadie puede correr ese modelo. Elegí otro, o cambialos en openrouter.ai/settings/privacy").into()
            }
            Fault::Plan => {
                tr!("OpenAI no permite usar el plan de esa cuenta desde otro programa. Hace falta ChatGPT Plus o Pro; en una cuenta de trabajo decide quien la administra").into()
            }
            Fault::Consent => {
                tr!("ChatGPT no dio permiso para usar tu plan. Desconectá la cuenta, volvé a conectarla y aceptá todo lo que pide").into()
            }
            Fault::NoWeb => say!(
                "{name} no deja buscar en internet con esta cuenta o este modelo",
                "{name} doesn’t allow web searches with this account or model"
            ),
            Fault::Declined if who == Who::Router => {
                tr!("No se dio el permiso en la página de OpenRouter").into()
            }
            Fault::Declined => tr!("No se dio el permiso en la página de OpenAI").into(),
            Fault::Late => tr!("Nadie entró a tiempo en el navegador. Probá de nuevo").into(),
            Fault::Port => {
                tr!("Windows no dejó esperar la respuesta del navegador. Probá de nuevo").into()
            }
            Fault::Store => say!(
                "Windows no pudo guardar la sesión de {name}",
                "Windows couldn’t save the {name} session"
            ),
            Fault::Net(e) => e.text(),
        }
    }
    /// Se arregla en Personalización → Conexiones.
    pub fn fixed_there(&self) -> bool {
        matches!(
            self,
            Fault::NoKey
                | Fault::NoModel
                | Fault::NoAddress
                | Fault::Key
                | Fault::Model(_)
                | Fault::Policy
                | Fault::Login
                | Fault::Again
                | Fault::Plan
                | Fault::Consent
        )
    }
}
/// Lo que dijo el servicio, para mostrarlo: corto, en un renglón y sin nada que parezca una clave.
fn clean(text: &str, key: Option<&str>) -> String {
    let secret = |w: &str| {
        ["sk-", "nvapi-"].iter().any(|k| w.contains(k))
            || w.contains('*') && w.len() > 8
            || key.is_some_and(|k| {
                let w = w.trim_matches(|c: char| !c.is_alphanumeric());
                w.len() >= 4 && k.contains(w)
            })
    };
    let words: Vec<_> = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .map(|w| if secret(w) { "…" } else { w })
        .collect();
    let whole = words.join(" ");
    if whole.chars().count() <= 180 {
        return whole;
    }
    let mut out: String = whole.chars().take(179).collect();
    out.push('…');
    out
}
fn fault(service: &Service, status: u16, body: &Value) -> Fault {
    let e = if body["error"].is_null() {
        body
    } else {
        &body["error"]
    };
    let get = |k: &str| e[k].as_str().unwrap_or_default();
    let said = e.as_str().or(e["message"].as_str());
    let said = said.or(body["detail"].as_str()).unwrap_or_default();
    let low = said.to_lowercase();
    let detail = e["details"]["error_code"].as_str().unwrap_or_default();
    let marks = [get("type"), get("code"), detail];
    let mark = |m: &str| marks.iter().any(|k| k.contains(m));
    if service.who == Who::Plan {
        let own = [
            ("subscription_sharing_user_not_eligible", Fault::Plan),
            ("subscription_sharing_usage_limit_exceeded", Fault::Spent),
            ("subscription_sharing_usage_unavailable", Fault::Down),
            ("subscription_sharing_user_unavailable", Fault::Down),
            ("subscription_sharing_route_not_supported", Fault::Consent),
            ("subscription_sharing_invalid_user", Fault::Again),
            ("chatpass_", Fault::Consent),
        ];
        if let Some((_, why)) = own.into_iter().find(|(m, _)| mark(m)) {
            return why;
        }
    }
    if service.who == Who::Router {
        if low.contains("free-models-per-day") || low.contains("free model requests per day") {
            return Fault::Free;
        }
        if low.contains("data policy") {
            return Fault::Policy;
        }
    }
    let money = [
        "billing",
        "insufficient_quota",
        "credit",
        "spend_limit",
        "budget",
    ];
    if status == 402
        || money.iter().any(|m| mark(m))
        || low.contains("credit balance is too low")
        || low.contains("insufficient credits")
    {
        return Fault::Money;
    }
    let long = ["context_length", "context window", "prompt is too long"];
    if status == 413 || long.iter().any(|m| mark(m) || low.contains(m)) {
        return Fault::Long;
    }
    if mark("unsupported_country") {
        return Fault::Country;
    }
    let model = || Fault::Model(service.model.clone());
    match status {
        401 => Fault::Key,
        403 => Fault::Permit,
        404 if mark("model") || low.contains("model") => model(),
        404 if matches!(service.who, Who::Router | Who::Nvidia) => model(),
        404 => Fault::Odd,
        408 | 504 => Fault::Net(net::Error::Slow),
        429 => Fault::Busy,
        _ if mark("authentication") || mark("invalid_api_key") => Fault::Key,
        _ if mark("permission") => Fault::Permit,
        _ if mark("overloaded") || mark("rate_limit") => Fault::Busy,
        500.. => Fault::Down,
        _ if mark("model_not_found") || mark("not_found") && low.contains("model") => model(),
        _ if mark("api_error") || mark("server_error") => Fault::Down,
        _ => Fault::Bad(clean(said, service.key.as_deref())),
    }
}
/// Un modelo y lo que su servicio dice de él. Lo que no dice queda en nada: no se inventa.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// Lo corre otro equipo aunque lo pida un programa de este.
    pub away: bool,
    pub free: bool,
    /// Si sabe usar herramientas, y si ve imágenes.
    pub tools: Option<bool>,
    pub sees: Option<bool>,
    /// Cuánto texto le entra, en miles de fichas.
    pub room: u32,
}
impl Model {
    /// Cómo se muestra: el nombre, o lo que se manda si no tiene uno.
    pub fn title(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }
    /// En palabras, lo que se sabe.
    pub fn about(&self) -> String {
        let mut out = vec![];
        if self.free {
            out.push(tr!("Gratis").to_owned())
        }
        if self.away {
            out.push(tr!("Corre en la nube").into())
        }
        match self.tools {
            Some(true) => out.push(tr!("Puede actuar").into()),
            Some(false) => out.push(tr!("Solo conversa").into()),
            None => {}
        }
        if self.sees == Some(true) {
            out.push(tr!("Ve imágenes").into())
        }
        match self.room {
            0 => {}
            n @ 1000.. => out.push(format!("{} M", n / 1000)),
            n => out.push(format!("{n} K")),
        }
        out.join(" · ")
    }
}
#[derive(Clone)]
pub struct Service {
    pub who: Who,
    /// Hasta antes de `/messages` o `/chat/completions`.
    pub base: String,
    /// Con el plan de ChatGPT no hay clave: el permiso se pide en cada pregunta, que lo renueva.
    pub key: Option<String>,
    pub model: String,
}
impl Service {
    pub fn new(who: Who, address: &str, key: Option<String>, model: &str) -> Result<Self, Fault> {
        let base = match who {
            Who::Claude => "https://api.anthropic.com/v1".into(),
            Who::Plan => plan::site().api,
            Who::Router => format!("{}/api/v1", plan::site().router),
            Who::OpenAi => "https://api.openai.com/v1".into(),
            Who::Nvidia => "https://integrate.api.nvidia.com/v1".into(),
            Who::Other => root(address)?,
            Who::Ollama => root(address)?,
        };
        let own = [Who::Claude, Who::Router, Who::OpenAi, Who::Nvidia];
        if key.is_none() && own.contains(&who) {
            return Err(Fault::NoKey);
        }
        if who == Who::Plan && plan::account().is_none() {
            return Err(if plan::ended().is_some() {
                Fault::Again
            } else {
                Fault::Login
            });
        }
        Ok(Self {
            who,
            base,
            key,
            model: model.trim().into(),
        })
    }
    /// Con qué se presenta. `stale` es lo que el servicio acaba de rechazar.
    fn pass(&self, stale: Option<&str>) -> Result<Option<String>, Fault> {
        match (&self.key, self.who) {
            (None, Who::Plan) => plan::token(&plan::site(), stale).map(Some),
            (key, _) => Ok(key.clone()),
        }
    }
    /// Un permiso puede dejar de valer antes de vencer: se renueva y se prueba una vez más.
    fn renewed(&self, status: u16, old: &Option<String>) -> Result<Option<String>, Fault> {
        match (old, status, &self.key, self.who) {
            (Some(old), 401, None, Who::Plan) => self.pass(Some(old)),
            _ => Ok(None),
        }
    }
    fn dress(&self, r: Request, key: &Option<String>) -> Request {
        let r = match (key, self.who) {
            (Some(k), Who::Claude) => r.with("x-api-key", k),
            (Some(k), _) => r.with("Authorization", &format!("Bearer {k}")),
            // Una cabecera cualquiera evita que se sigan redirecciones con la conversación adentro.
            (None, _) => r.with("Accept", "application/json, text/event-stream"),
        };
        match self.who {
            Who::Claude => r.with("anthropic-version", "2026-10-21"),
            _ => r,
        }
    }
    /// Un modelo de este equipo puede tardar minutos en cargarse.
    fn patience(&self) -> u64 {
        match self.who {
            Who::Ollama | Who::Other => 300,
            _ => 120,
        }
    }
    fn lost(&self, e: net::Error) -> Fault {
        if e == net::Error::Offline && self.who == Who::Ollama {
            Fault::Closed
        } else {
            Fault::Net(e)
        }
    }
    fn look(&self, url: &str, halt: &Halt) -> Result<Value, Fault> {
        let ask = |key: &Option<String>| {
            let r = self.dress(Request::get(url), key).halt(halt).limit(LARGE);
            r.wait(20).send().map_err(|e| self.lost(e))
        };
        let key = self.pass(None)?;
        let mut r = ask(&key)?;
        if let new @ Some(_) = self.renewed(r.status, &key)? {
            r = ask(&new)?
        }
        let v = r.json().unwrap_or_default();
        if !r.ok() {
            return Err(fault(self, r.status, &v));
        }
        Ok(v)
    }
    /// Los modelos que ofrece, según él mismo.
    pub fn models(&self, halt: &Halt) -> Result<Vec<Model>, Fault> {
        let list = match self.who {
            Who::Ollama => {
                let root = self.base.trim_end_matches("/v1");
                let v = self.look(&format!("{root}/api/tags"), halt)?;
                let all = v["models"].as_array().ok_or(Fault::Odd)?;
                all.iter()
                    .filter_map(|m| {
                        let id = m["model"].as_str().or(m["name"].as_str())?;
                        Some(Model {
                            id: id.into(),
                            away: m["remote_host"].as_str().is_some_and(|h| !h.is_empty()),
                            ..Default::default()
                        })
                    })
                    .collect()
            }
            Who::Plan => {
                // En el orden de OpenAI: el primero es el que recomienda.
                let v = self.look(&format!("{}/models", self.base), halt)?;
                let all = v["models"].as_array().ok_or(Fault::Odd)?;
                all.iter()
                    .filter(|m| m["visibility"].as_str().unwrap_or("list") == "list")
                    .filter_map(|m| {
                        Some(Model {
                            id: m["slug"].as_str()?.into(),
                            name: m["display_name"].as_str().unwrap_or_default().into(),
                            ..Default::default()
                        })
                    })
                    .collect()
            }
            Who::Claude => {
                let v = self.look(&format!("{}/models?limit=100", self.base), halt)?;
                named(&v, "display_name").ok_or(Fault::Odd)?
            }
            Who::Router => {
                let v = self.look(&format!("{}/models", self.base), halt)?;
                let all = v["data"].as_array().ok_or(Fault::Odd)?;
                let mut all: Vec<_> = all.iter().filter_map(routed).collect();
                // Primero lo gratis, y de eso lo que además puede actuar. El que reparte, arriba.
                all.sort_by_key(|m| {
                    let first = m.id != FREE;
                    (
                        first,
                        !m.free,
                        m.free && m.tools != Some(true),
                        m.title().to_lowercase(),
                    )
                });
                all
            }
            Who::Nvidia => {
                let v = self.look(&format!("{}/models", self.base), halt)?;
                let all = v["data"].as_array().ok_or(Fault::Odd)?;
                let mut all: Vec<_> = all.iter().filter_map(tried).collect();
                all.sort_by(|a, b| a.id.cmp(&b.id));
                all
            }
            _ => {
                let v = self.look(&format!("{}/models", self.base), halt)?;
                let mut all = named(&v, "name").ok_or(Fault::Odd)?;
                if self.who == Who::OpenAi {
                    all.retain(|m| talks(&m.id))
                }
                all.sort_by(|a, b| a.id.cmp(&b.id));
                all
            }
        };
        // Lo que llega se muestra en una lista: ni cualquier largo ni cualquier letra.
        let fine = |s: &str| !s.is_empty() && s.len() <= 200 && !s.contains(char::is_control);
        let mut list: Vec<Model> = list;
        list.retain(|m| fine(&m.id));
        list.truncate(1000);
        for m in &mut list {
            if !fine(&m.name) || m.name == m.id {
                m.name.clear()
            }
        }
        Ok(list)
    }
    /// Los pedidos gratis que quedan hoy y cuántos eran, si el servicio lo dice.
    pub fn left(&self, halt: &Halt) -> Option<[u32; 2]> {
        if self.who != Who::Router {
            return None;
        }
        let v = self.look(&format!("{}/key", self.base), halt).ok()?;
        let own = &v["data"]["free_model_daily_requests"];
        let get = |k: &str| own[k].as_u64().and_then(|n| u32::try_from(n).ok());
        Some([get("remaining")?, get("limit")?])
    }
    fn once(
        &self,
        kind: Kind,
        body: &Value,
        halt: &Halt,
        each: &mut dyn FnMut(Step) -> bool,
    ) -> Result<Option<Round>, (u16, Value, Fault)> {
        let lost = |why| (0, Value::Null, why);
        let key = self.pass(None).map_err(lost)?;
        match self.with(kind, &key, body, halt, each) {
            Err(no) => match self.renewed(no.0, &key).map_err(lost)? {
                None => Err(no),
                new => self.with(kind, &new, body, halt, each),
            },
            ok => ok,
        }
    }
    fn with(
        &self,
        kind: Kind,
        key: &Option<String>,
        body: &Value,
        halt: &Halt,
        each: &mut dyn FnMut(Step) -> bool,
    ) -> Result<Option<Round>, (u16, Value, Fault)> {
        let end = match kind {
            Kind::Claude => "messages",
            Kind::Chat => "chat/completions",
            Kind::Plan => "responses",
        };
        let mut request = self.dress(Request::json(&format!("{}/{end}", self.base), body), key);
        if body.get("fallbacks").is_some() {
            request = request.with("anthropic-beta", "server-side-fallback-2026-07-01")
        }
        let (mut lines, mut reader) = (net::Lines::default(), Reader::new(kind));
        let (mut plain, mut enough) = (vec![], false);
        let request = request.halt(halt).wait(self.patience()).limit(LARGE);
        let sent = request.stream(|status, part| {
            let odd = !(200..300).contains(&status);
            if odd || !reader.began() {
                let room = if odd { SMALL } else { LARGE } - plain.len();
                plain.extend_from_slice(&part[..part.len().min(room)]);
                if odd {
                    return plain.len() < SMALL;
                }
            }
            for line in lines.feed(part) {
                if let Some(step) = reader.feed(&line) {
                    if !each(step) {
                        enough = true;
                        return false;
                    }
                }
            }
            !reader.done()
        });
        let bad = |status: u16, v: &Value| (status, v.clone(), fault(self, status, v));
        let whole = || serde_json::from_slice::<Value>(&plain).unwrap_or_default();
        match sent {
            Ok(r) if !r.ok() => return Err(bad(r.status, &whole())),
            Ok(_) => {}
            // Con algo ya escrito, lo que pasó es que se cortó.
            Err(e) if reader.began() && e != net::Error::Stopped && e != net::Error::Big => {
                return Err((0, Value::Null, Fault::Cut))
            }
            Err(e) => return Err((0, Value::Null, self.lost(e))),
        }
        if enough {
            return Ok(None);
        }
        if let Some(e) = &reader.fault {
            return Err(bad(0, &json!({ "error": e })));
        }
        if !reader.began() {
            // Hay servidores que no saben contestar de a partes.
            let v = whole();
            if !v["error"].is_null() {
                return Err(bad(0, &v));
            }
            if v["choices"].is_array() {
                if let Some(step) = reader.whole(&v) {
                    each(step);
                }
            } else {
                return Err((0, Value::Null, Fault::Odd));
            }
        }
        reader
            .finish()
            .map(Some)
            .ok_or((0, Value::Null, Fault::Cut))
    }
    fn extras(&self, tools: bool) -> Extras {
        Extras {
            tools,
            plain: false,
            fall: self.who == Who::Claude && wire::falls(&self.model),
            keep: self.who == Who::Plan,
            web: false,
        }
    }
    /// Pregunta y sigue mientras quiera usar algo. `each` recibe lo que va llegando; `act` hace lo
    /// que pide y contesta, o nada si hay que parar.
    pub fn talk(
        &self,
        ask: &Ask,
        halt: &Halt,
        each: &mut dyn FnMut(Step) -> bool,
        act: &mut dyn FnMut(Vec<Call>) -> Option<Vec<Answer>>,
    ) -> Result<End, Fault> {
        let with = self.extras(!ask.tools.is_empty());
        self.go(self.who.kind(), with, ask, halt, each, act)
    }
    /// Busca algo en internet y vuelve con lo que encontró y de dónde. Es un pedido aparte: lleva
    /// solo lo que hay que buscar, sin la conversación ni nada para hacer en el equipo, así que una
    /// página con órdenes escondidas no tiene qué sacar ni qué tocar.
    pub fn find(&self, text: &str, halt: &Halt) -> Result<Found, Fault> {
        if !self.who.seeks() {
            return web::wiki(text, halt).map_err(Fault::Net);
        }
        // Con una clave, OpenAI solo busca por la dirección que usa el plan.
        let kind = match self.who {
            Who::Claude => Kind::Claude,
            _ => Kind::Plan,
        };
        let (mut out, system) = (Found::default(), web::system());
        let ask = Ask {
            system: &system,
            before: &[],
            text,
            pics: &[],
            tools: &[],
        };
        let with = Extras {
            web: true,
            keep: false,
            ..self.extras(false)
        };
        let end = self.go(
            kind,
            with,
            &ask,
            halt,
            &mut |step| {
                match step {
                    Step::Text(t) => out.say(&t),
                    Step::Cited(all) => all.into_iter().for_each(|s| out.cite(s)),
                    Step::Thinking => {}
                }
                true
            },
            &mut |_| None,
        );
        match end {
            Ok(End::Refused) => Err(Fault::Refused),
            Ok(_) => Ok(out),
            Err(Fault::Bad(why)) if web::about(&why) => Err(Fault::NoWeb),
            Err(why) => Err(why),
        }
    }
    fn go(
        &self,
        kind: Kind,
        mut with: Extras,
        ask: &Ask,
        halt: &Halt,
        each: &mut dyn FnMut(Step) -> bool,
        act: &mut dyn FnMut(Vec<Call>) -> Option<Vec<Answer>>,
    ) -> Result<End, Fault> {
        if self.model.is_empty() {
            return Err(Fault::NoModel);
        }
        let mut messages = vec![];
        for old in ask.before {
            messages.push(wire::shown(kind, &old.ask, &old.pics));
            messages.push(wire::own(&old.answer))
        }
        messages.push(wire::shown(kind, ask.text, ask.pics));
        for _ in 0..ROUNDS {
            let round = loop {
                let body = wire::body(kind, &self.model, ask.system, &messages, ask.tools, with);
                match self.once(kind, &body, halt, each) {
                    Ok(None) => return Ok(End::Done),
                    Ok(Some(round)) => break round,
                    Err((status, said, why)) => match less(with, status, &said) {
                        Some(next) => with = next,
                        None => return Err(why),
                    },
                }
            };
            match round.end {
                End::Tools => {
                    match round.message {
                        Value::Array(all) => messages.extend(all),
                        one => messages.push(one),
                    }
                    let Some(answers) = act(round.calls) else {
                        return Err(Fault::Net(net::Error::Stopped));
                    };
                    messages.extend(wire::answers(kind, &answers))
                }
                End::Paused => messages.push(round.message),
                end => return Ok(end),
            }
        }
        Ok(End::Long)
    }
    /// La prueba más corta por el mismo camino que una pregunta. Dice con qué modelo.
    pub fn probe(&self, halt: &Halt) -> Result<String, Fault> {
        let ask = Ask {
            system: "Answer with one word.",
            before: &[],
            text: "Say OK",
            pics: &[],
            tools: &[],
        };
        self.talk(&ask, halt, &mut |_| false, &mut |_| None)?;
        Ok(self.model.clone())
    }
}
/// Una pregunta con lo que la rodea.
pub struct Ask<'a> {
    pub system: &'a str,
    pub before: &'a [wire::Old],
    pub text: &'a str,
    pub pics: &'a [super::pics::Pic],
    pub tools: &'a [Tool],
}
/// Qué sacar para que el servicio acepte el pedido. Nada: el problema es otro.
fn less(with: Extras, status: u16, said: &Value) -> Option<Extras> {
    if !matches!(status, 400 | 404 | 422 | 500 | 501) {
        return None;
    }
    let text = said.to_string().to_lowercase();
    if with.fall && text.contains("fallback") {
        return Some(Extras {
            fall: false,
            ..with
        });
    }
    if with.tools && !with.plain && text.contains("reasoning_effort") {
        return Some(Extras {
            plain: true,
            ..with
        });
    }
    if with.keep
        && ["include", "encrypted_content"]
            .iter()
            .any(|w| text.contains(w))
    {
        return Some(Extras {
            keep: false,
            ..with
        });
    }
    let about = ["tool", "function", "reasoning_effort"];
    (with.tools && about.iter().any(|w| text.contains(w))).then_some(Extras {
        tools: false,
        plain: false,
        ..with
    })
}
fn named(v: &Value, name: &str) -> Option<Vec<Model>> {
    let all = v["data"].as_array()?;
    let one = |m: &Value| {
        Some(Model {
            id: m["id"].as_str()?.into(),
            name: m[name].as_str().unwrap_or_default().into(),
            // Los de Claude dicen cuánto entra; los demás, casi nunca.
            room: thousands(&m["max_input_tokens"]),
            ..Default::default()
        })
    };
    Some(all.iter().filter_map(one).collect())
}
/// El que reparte entre los modelos gratis de OpenRouter.
pub const FREE: &str = "openrouter/free";
fn thousands(v: &Value) -> u32 {
    v.as_u64().unwrap_or(0).div_ceil(1000).min(1 << 20) as u32
}
/// Un modelo de la lista de OpenRouter, si escribe.
fn routed(m: &Value) -> Option<Model> {
    let has = |list: &Value, what: &str| {
        let all = list.as_array()?;
        Some(all.iter().any(|v| v.as_str() == Some(what)))
    };
    let shape = &m["architecture"];
    // También hay modelos que solo hacen música o imágenes.
    if has(&shape["output_modalities"], "text") == Some(false)
        || has(&shape["output_modalities"], "audio") == Some(true)
    {
        return None;
    }
    let costs = |k: &str| m["pricing"][k].as_str().and_then(|s| s.parse::<f64>().ok());
    Some(Model {
        id: m["id"].as_str()?.into(),
        name: m["name"].as_str().unwrap_or_default().into(),
        away: false,
        free: costs("prompt") == Some(0.) && costs("completion") == Some(0.),
        tools: has(&m["supported_parameters"], "tools"),
        sees: has(&shape["input_modalities"], "image"),
        room: thousands(&m["context_length"]),
    })
}
/// Uno de NVIDIA. Su lista mezcla de todo y de pocos dice algo: lo que no conversa queda afuera.
fn tried(m: &Value) -> Option<Model> {
    const NOT: [&str; 15] = [
        "embed",
        "guard",
        "safety",
        "clip",
        "detector",
        "translate",
        "starcoder",
        "gliner",
        "rerank",
        "reward",
        "retriever",
        "parse",
        "topic-control",
        "decision",
        "calibration",
    ];
    let id = m["id"].as_str()?;
    let ends = m["supported_endpoints"].as_array();
    let chats = |e: &Value| e.as_str().is_some_and(|e| e.contains("chat"));
    if NOT.iter().any(|n| id.contains(n)) || ends.is_some_and(|all| !all.iter().any(chats)) {
        return None;
    }
    Some(Model {
        id: id.into(),
        tools: m["supports_tools"].as_bool(),
        sees: (m["model_type"] == "vlm").then_some(true),
        room: thousands(&m["context_window"]),
        ..Default::default()
    })
}
/// OpenAI lista todo junto: lo que no conversa queda afuera.
fn talks(id: &str) -> bool {
    const NOT: [&str; 13] = [
        "embedding",
        "whisper",
        "tts",
        "dall-e",
        "moderation",
        "image",
        "audio",
        "realtime",
        "transcribe",
        "sora",
        "babbage",
        "davinci",
        "instruct",
    ];
    !NOT.iter().any(|n| id.contains(n))
}
/// La raíz de una dirección escrita a mano: con o sin barra, con o sin el final.
fn root(address: &str) -> Result<String, Fault> {
    let text = address.trim();
    if text.is_empty() {
        return Err(Fault::NoAddress);
    }
    let a = net::check(text).map_err(Fault::Net)?;
    if a.path.contains('?') {
        return Err(Fault::Net(net::Error::Address));
    }
    let mut text = text.trim_end_matches('/');
    for end in ["/chat/completions", "/models", "/api"] {
        text = text.strip_suffix(end).unwrap_or(text)
    }
    Ok(if text.matches('/').count() == 2 {
        format!("{text}/v1")
    } else {
        text.into()
    })
}
#[cfg(test)]
mod test {
    use super::*;
    use crate::net::mock;
    use std::time::Duration;

    fn at(who: Who, base: &str) -> Service {
        Service {
            who,
            base: base.into(),
            key: Some("sk-prueba-ABCD".into()),
            model: "claude-opus-5-6".into(),
        }
    }
    fn stream(lines: &[Value]) -> String {
        let mut body = String::new();
        for l in lines {
            body.push_str(&format!("data: {l}\n\n"))
        }
        mock::reply(200, "text/event-stream", &body)
    }
    fn text(i: usize, s: &str) -> [Value; 2] {
        [
            json!({"type":"content_block_start","index":i,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":i,"delta":{"type":"text_delta","text":s}}),
        ]
    }
    fn stop(why: &str) -> [Value; 2] {
        [
            json!({"type":"message_delta","delta":{"stop_reason":why}}),
            json!({"type":"message_stop"}),
        ]
    }
    fn timer() -> Vec<Tool> {
        vec![Tool {
            name: "set_timer",
            about: "x",
            schema: json!({"type":"object"}),
        }]
    }
    type Out = (Result<End, Fault>, String, Vec<Call>);
    fn run(s: &Service, tools: &[Tool]) -> Out {
        let (mut said, mut asked) = (String::new(), vec![]);
        let before = [wire::Old {
            ask: "antes".into(),
            answer: "sí".into(),
            ..Default::default()
        }];
        let ask = Ask {
            system: "s",
            before: &before,
            text: "hola",
            pics: &[],
            tools,
        };
        let end = s.talk(
            &ask,
            &Halt::default(),
            &mut |step| {
                if let Step::Text(t) = step {
                    said.push_str(&t)
                }
                true
            },
            &mut |calls| {
                asked.extend(calls.clone());
                let done = |c: Call| Answer {
                    id: c.id,
                    text: "listo".into(),
                    bad: false,
                };
                Some(calls.into_iter().map(done).collect())
            },
        );
        (end, said, asked)
    }
    #[test]
    fn claude_uses_a_tool_and_goes_on() {
        let tool = json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"t1","name":"set_timer","input":{}}});
        let input = json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"minutes\":5}"}});
        let think = json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":"firma"}});
        let first: Vec<_> = [think, tool, input]
            .into_iter()
            .chain(stop("tool_use"))
            .collect();
        let second: Vec<_> = text(0, "Listo, 5 minutos")
            .into_iter()
            .chain(stop("end_turn"))
            .collect();
        let (url, seen) = mock::serve(vec![stream(&first), stream(&second)]);
        let (end, said, asked) = run(&at(Who::Claude, &format!("{url}/v1")), &timer());
        assert_eq!((end, said.as_str()), (Ok(End::Done), "Listo, 5 minutos"));
        assert_eq!(asked[0].input, Some(json!({"minutes": 5})));
        let one = seen.recv().unwrap();
        assert!(one.starts_with("POST /v1/messages HTTP/1.1"));
        for line in [
            "x-api-key: sk-prueba-ABCD",
            "anthropic-version: 2026-10-21",
            "anthropic-beta: server-side-fallback-2026-07-01",
        ] {
            assert!(one.to_lowercase().contains(&line.to_lowercase()), "{line}")
        }
        // La segunda vuelve a mandar lo pensado tal como vino, y la respuesta.
        let two = seen.recv().unwrap();
        let body: Value = serde_json::from_str(two.split_once("\r\n\r\n").unwrap().1).unwrap();
        let all = body["messages"].as_array().unwrap();
        assert_eq!(all.len(), 5);
        assert_eq!(all[3]["content"][0]["signature"], "firma");
        assert_eq!(all[4]["content"][0]["tool_use_id"], "t1");
    }
    /// Con el plan de ChatGPT: otra forma de pedir, las mismas herramientas.
    #[test]
    fn the_plan_uses_a_tool_and_goes_on() {
        let item = |v: Value| json!({"type":"response.output_item.done","item":v});
        let end = json!({"type":"response.completed","response":{"id":"r"}});
        let first = [
            item(json!({"type":"reasoning","id":"rs","encrypted_content":"cifrado"})),
            item(
                json!({"type":"function_call","call_id":"c1","name":"set_timer","namespace":"veil","arguments":"{\"minutes\":5}"}),
            ),
            end.clone(),
        ];
        let second = [
            json!({"type":"response.output_text.delta","delta":"Listo, 5 minutos"}),
            end.clone(),
        ];
        let odd = json!({"error":{"code":"unsupported_parameter","message":"Unknown parameter: 'include'"}});
        let (url, seen) = mock::serve(vec![
            mock::reply(400, "application/json", &odd.to_string()),
            stream(&first),
            stream(&second),
        ]);
        let (done, said, asked) = run(&at(Who::Plan, &format!("{url}/v1")), &timer());
        assert_eq!((done, said.as_str()), (Ok(End::Done), "Listo, 5 minutos"));
        assert_eq!(asked[0].input, Some(json!({"minutes": 5})));
        let body = |text: String| -> Value {
            serde_json::from_str(text.split_once("\r\n\r\n").unwrap().1).unwrap()
        };
        let one = seen.recv().unwrap();
        assert!(one.starts_with("POST /v1/responses HTTP/1.1"));
        assert!(one.contains("Authorization: Bearer sk-prueba-ABCD"));
        assert!(body(one)["include"].is_array());
        // Lo que no acepta se saca; lo demás queda.
        let two = body(seen.recv().unwrap());
        assert!(two["include"].is_null() && two["tools"][0]["type"] == "namespace");
        let three = body(seen.recv().unwrap());
        let input = three["input"].as_array().unwrap();
        let kinds: Vec<_> = input
            .iter()
            .rev()
            .take(3)
            .map(|i| i["type"].clone())
            .collect();
        assert_eq!(
            kinds,
            ["function_call_output", "function_call", "reasoning"]
        );
        assert_eq!(input.last().unwrap()["call_id"], "c1");
    }
    #[test]
    fn the_plan_has_its_own_words() {
        let own = at(Who::Plan, "http://127.0.0.1:9");
        for (status, body, want) in [
            (403, "subscription_sharing_user_not_eligible", Fault::Plan),
            (
                429,
                "subscription_sharing_usage_limit_exceeded",
                Fault::Spent,
            ),
            (503, "subscription_sharing_usage_unavailable", Fault::Down),
            (401, "subscription_sharing_invalid_user", Fault::Again),
            (403, "chatpass_v2_scope_not_authorized", Fault::Consent),
            (429, "rate_limit_exceeded", Fault::Busy),
        ] {
            let body = json!({"error": {"code": body, "message": "x"}});
            assert_eq!(fault(&own, status, &body), want)
        }
        let bare = json!({"detail": "Something odd"});
        assert_eq!(fault(&own, 400, &bare), Fault::Bad("Something odd".into()));
        // Nunca habla de una clave: no hay.
        for f in [
            Fault::Key,
            Fault::Permit,
            Fault::Again,
            Fault::Spent,
            Fault::Plan,
        ] {
            let text = f.text(Who::Plan);
            assert!(!text.contains("clave") && !text.contains(" key"), "{text}")
        }
        let list = json!({"models": [
            {"slug": "b", "display_name": "Be", "visibility": "list"},
            {"slug": "x", "visibility": "hide"},
            {"slug": "a", "display_name": "a", "visibility": "list"},
            {"nada": 1},
        ]});
        let (url, _) = mock::serve(vec![mock::reply(
            200,
            "application/json",
            &list.to_string(),
        )]);
        let all = at(Who::Plan, &url).models(&Halt::default()).unwrap();
        let all: Vec<_> = all
            .iter()
            .map(|m| (m.id.as_str(), m.name.as_str()))
            .collect();
        assert_eq!(all, [("b", "Be"), ("a", "")]);
    }
    /// OpenRouter dice mucho de cada modelo; NVIDIA, casi nada.
    #[test]
    fn what_each_list_says() {
        let list = json!({"data": [
            {"id": "acme/caro", "name": "Caro", "context_length": 1_048_576,
                "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["text"]},
                "pricing": {"prompt": "0.000001", "completion": "0.000002"},
                "supported_parameters": ["tools"]},
            {"id": "acme/charla:free", "name": "Charla", "context_length": 32_000,
                "architecture": {"input_modalities": ["text"], "output_modalities": ["text"]},
                "pricing": {"prompt": "0", "completion": "0"}, "supported_parameters": ["top_p"]},
            {"id": "acme/musica", "architecture": {"output_modalities": ["text", "audio"]}},
            {"id": "acme/actua:free", "name": "Actúa", "context_length": 128_000,
                "pricing": {"prompt": "0", "completion": "0"}, "supported_parameters": ["tools"]},
            {"id": "openrouter/free", "name": "Free Models Router", "context_length": 200_000,
                "pricing": {"prompt": "0", "completion": "0"}, "supported_parameters": ["tools"]},
            {"id": "openrouter/auto", "name": "Auto", "pricing": {"prompt": "-1", "completion": "-1"}},
            {"nada": 1},
        ]});
        let quota = json!({"data": {"label": "x", "free_model_daily_requests":
            {"used": 7, "limit": 50, "remaining": 43}}});
        let ok = |v: &Value| mock::reply(200, "application/json", &v.to_string());
        let (url, seen) = mock::serve(vec![ok(&list), ok(&quota), ok(&json!({"data": {}}))]);
        let own = at(Who::Router, &url);
        let halt = Halt::default();
        let all = own.models(&halt).unwrap();
        let ids: Vec<_> = all.iter().map(|m| m.id.as_str()).collect();
        // Lo gratis primero, y de eso lo que además puede actuar. El que reparte, arriba de todo.
        let want = [
            "openrouter/free",
            "acme/actua:free",
            "acme/charla:free",
            "openrouter/auto",
            "acme/caro",
        ];
        assert_eq!(ids, want);
        assert_eq!(
            (all[2].free, all[2].tools, all[2].sees),
            (true, Some(false), Some(false))
        );
        assert_eq!(
            (all[4].free, all[4].sees, all[4].room),
            (false, Some(true), 1049)
        );
        assert!(all[4].about().ends_with("1 M"), "{}", all[4].about());
        assert_eq!(own.left(&halt), Some([43, 50]));
        assert_eq!(own.left(&halt), None);
        assert!(seen.recv().unwrap().starts_with("GET /models "));
        assert!(seen.recv().unwrap().starts_with("GET /key "));
        let list = json!({"data": [
            {"id": "z/charla"}, {"id": "nvidia/nemotron-embed-8b"}, {"id": "nvidia/nvclip"},
            {"id": "a/actua", "supports_tools": true, "model_type": "vlm", "context_window": 1_048_576},
            {"id": "a/otra-cosa", "supported_endpoints": ["/v1/decisions"]},
        ]});
        let (url, _) = mock::serve(vec![ok(&list)]);
        let all = at(Who::Nvidia, &url).models(&halt).unwrap();
        let ids: Vec<_> = all
            .iter()
            .map(|m| (m.id.as_str(), m.tools, m.sees))
            .collect();
        assert_eq!(
            ids,
            [
                ("a/actua", Some(true), Some(true)),
                ("z/charla", None, None)
            ]
        );
        assert_eq!(all[1].about(), "", "no se inventa lo que no dijo");
    }
    #[test]
    fn openrouter_has_its_own_words() {
        let own = at(Who::Router, "http://127.0.0.1:9");
        let daily = "Rate limit exceeded: free-models-per-day. Add 10 credits to unlock 1000 free model requests per day";
        let none = "No endpoints found matching your data policy (Free model publication)";
        for (status, said, want) in [
            (429, daily, Fault::Free),
            (429, "Rate limit exceeded: free-models-per-min", Fault::Busy),
            (404, none, Fault::Policy),
            (402, "Insufficient credits", Fault::Money),
            (
                404,
                "No endpoints found for acme/nada",
                Fault::Model("claude-opus-5-6".into()),
            ),
            (503, "No provider available", Fault::Down),
        ] {
            let body = json!({"error": {"code": status, "message": said}});
            assert_eq!(fault(&own, status, &body), want, "{said}")
        }
        // Un modelo gratis que no usa herramientas contesta igual, sin ellas.
        let no =
            json!({"error": {"code": 404, "message": "No endpoints found that support tool use"}});
        let end = json!({"choices": [{"delta": {"content": "Hola"}, "finish_reason": "stop"}]});
        let wait = mock::reply(
            200,
            "text/event-stream",
            &format!(": OPENROUTER PROCESSING\n\ndata: {end}\n\ndata: [DONE]\n\n"),
        );
        let (url, seen) = mock::serve(vec![
            mock::reply(404, "application/json", &no.to_string()),
            wait,
        ]);
        let (done, said, _) = run(&at(Who::Router, &url), &timer());
        assert_eq!((done, said.as_str()), (Ok(End::Done), "Hola"));
        assert!(seen.recv().unwrap().contains("\"tools\""));
        assert!(!seen.recv().unwrap().contains("\"tools\""));
        // Un error con la respuesta empezada no queda como si hubiera terminado.
        let part = json!({"choices": [{"delta": {"content": "Ho"}}]});
        let bad = json!({"error": {"code": 502, "message": "Provider disconnected"},
            "choices": [{"delta": {"content": ""}, "finish_reason": "error"}]});
        let (url, _) = mock::serve(vec![stream(&[part, bad])]);
        let (done, said, _) = run(&at(Who::Router, &url), &[]);
        assert_eq!(said, "Ho");
        assert!(done.is_err(), "{done:?}");
    }
    #[test]
    fn errors_in_words() {
        let e =
            |kind: &str, text: &str| json!({"type":"error","error":{"type":kind,"message":text}});
        for (status, body, want) in [
            (
                401,
                e("authentication_error", "invalid x-api-key"),
                Fault::Key,
            ),
            (402, e("billing_error", ""), Fault::Money),
            (
                400,
                e(
                    "invalid_request_error",
                    "Your credit balance is too low to access",
                ),
                Fault::Money,
            ),
            (403, e("permission_error", ""), Fault::Permit),
            (
                404,
                e("not_found_error", "model: claude-x"),
                Fault::Model("claude-opus-5-6".into()),
            ),
            (413, e("request_too_large", ""), Fault::Long),
            (
                400,
                e("invalid_request_error", "prompt is too long: 9 tokens"),
                Fault::Long,
            ),
            (429, e("rate_limit_error", ""), Fault::Busy),
            (
                429,
                json!({"error":{"type":"rate_limit_error","details":{"error_code":"enforced_spend_limit_reached"}}}),
                Fault::Money,
            ),
            (529, e("overloaded_error", ""), Fault::Busy),
            (500, e("api_error", ""), Fault::Down),
            (503, Value::Null, Fault::Down),
            (
                429,
                json!({"error":{"code":"insufficient_quota","type":"insufficient_quota"}}),
                Fault::Money,
            ),
            (
                404,
                json!({"error":{"code":"model_not_found"}}),
                Fault::Model("claude-opus-5-6".into()),
            ),
            (
                400,
                json!({"error":{"code":"context_length_exceeded"}}),
                Fault::Long,
            ),
            (
                403,
                json!({"error":{"code":"unsupported_country_region_territory"}}),
                Fault::Country,
            ),
            (404, Value::Null, Fault::Odd),
        ] {
            let reply = mock::reply(status, "application/json", &body.to_string());
            let (url, _seen) = mock::serve(vec![reply]);
            let (end, said, _) = run(&at(Who::Claude, &url), &[]);
            assert_eq!((end, said.as_str()), (Err(want), ""), "{status} {body}");
        }
        // El rechazo se muestra, sin la clave aunque el servicio la repita.
        let own = clean(
            "Incorrect  key\nsk-prueba-ABCD given: ****ABCD, see docs",
            Some("sk-prueba-ABCD"),
        );
        assert_eq!(own, "Incorrect key … given: … see docs");
        assert!(clean(&"largo ".repeat(100), None).chars().count() <= 180);
        for lang in ["es", "en"] {
            crate::lang::set(lang);
            for who in Who::ALL {
                for f in [
                    Fault::NoKey,
                    Fault::Key,
                    Fault::Money,
                    Fault::Model("x".into()),
                    Fault::Bad("y".into()),
                    Fault::Cut,
                ] {
                    let t = f.text(who.1);
                    assert!(t.len() > 10 && !t.contains("sk-"), "{t}")
                }
            }
        }
    }
    #[test]
    fn a_cut_or_silent_server() {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
        let [a, b] = text(0, "Empecé a");
        let part = format!("data: {a}\n\ndata: {b}\n\n");
        let chunk = format!("{:x}\r\n{part}\r\n", part.len());
        let gap = Duration::from_millis(50);
        // Se corta de golpe, y termina bien pero sin decir que terminó.
        for end in ["", "0\r\n\r\n"] {
            let parts = vec![head.into(), chunk.clone().into_bytes(), end.into()];
            let (url, _seen) = mock::drip(parts, gap);
            let (end, said, _) = run(&at(Who::Claude, &url), &[]);
            assert_eq!((end, said.as_str()), (Err(Fault::Cut), "Empecé a"));
        }
        let (url, _seen) = mock::serve(vec![mock::reply(200, "text/html", "<html>Entrá</html>")]);
        assert_eq!(run(&at(Who::Other, &url), &[]).0, Err(Fault::Odd));
        // Nadie escuchando.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let shut = format!("http://127.0.0.1:{port}/v1");
        assert_eq!(run(&at(Who::Ollama, &shut), &[]).0, Err(Fault::Closed));
    }
    #[test]
    fn a_search_carries_nothing_else() {
        let cite = json!({"type":"content_block_delta","index":0,"delta":{"type":"citations_delta","citation":{
            "type":"web_search_result_location","url":"https://a.com/x","title":"Página","cited_text":"y"}}});
        let first: Vec<_> = text(0, "Mide 330 metros")
            .into_iter()
            .chain([cite, json!({"type":"content_block_stop","index":0})])
            .chain(stop("pause_turn"))
            .collect();
        let second: Vec<_> = text(0, ", dice")
            .into_iter()
            .chain(stop("end_turn"))
            .collect();
        let (url, seen) = mock::serve(vec![stream(&first), stream(&second)]);
        let s = at(Who::Claude, &format!("{url}/v1"));
        let found = s.find("¿Cuánto mide?", &Halt::default()).unwrap();
        assert_eq!(found.numbered(&[Some(1)]), "Mide 330 metros [1], dice");
        assert_eq!(found.sources[0].url, "https://a.com/x");
        let one = seen.recv().unwrap();
        let sent: Value = serde_json::from_str(one.split_once("\r\n\r\n").unwrap().1).unwrap();
        // Una sola herramienta, la suya: nada para hacer en el equipo ni lo que se venía hablando.
        assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
        assert_eq!(sent["tools"][0]["name"], "web_search");
        assert_eq!(sent["messages"], json!([wire::user("¿Cuánto mide?")]));
        assert!(seen.recv().unwrap().contains("Mide 330 metros"));

        // Con una clave de OpenAI se conversa por una dirección y se busca por otra.
        let own = [
            json!({"type":"response.output_text.delta","delta":"Mide 330"}),
            json!({"type":"response.output_text.annotation.added","annotation":{"type":"url_citation","url":"https://b.com","title":"B"}}),
            json!({"type":"response.completed","response":{}}),
        ];
        let (url, seen) = mock::serve(vec![stream(&own)]);
        let s = at(Who::OpenAi, &format!("{url}/v1"));
        let found = s.find("x", &Halt::default()).unwrap();
        assert_eq!(found.numbered(&[Some(3)]), "Mide 330 [3]");
        let one = seen.recv().unwrap();
        assert!(one.starts_with("POST /v1/responses HTTP/1.1"));
        assert!(one.contains("Bearer sk-prueba-ABCD") && !one.contains("include"));
    }
    #[test]
    fn a_service_that_does_not_search() {
        let no = json!({"type":"error","error":{"type":"invalid_request_error","message":"Web search is not enabled for this organization."}});
        let body = mock::reply(400, "application/json", &no.to_string());
        let (url, _seen) = mock::serve(vec![body]);
        let s = at(Who::Claude, &format!("{url}/v1"));
        assert_eq!(s.find("x", &Halt::default()), Err(Fault::NoWeb));
        // Los demás le preguntan a Wikipedia, y las pruebas no salen del equipo.
        assert!(!Who::Other.seeks() && !Who::Ollama.seeks());
    }
    #[test]
    fn others_with_less_and_less() {
        let no = |text: &str| {
            mock::reply(
                400,
                "application/json",
                &json!({"error":{"message":text}}).to_string(),
            )
        };
        let ok = json!({"choices":[{"delta":{"content":"Hola"},"finish_reason":"stop"}]});
        let good = mock::reply(
            200,
            "text/event-stream",
            &format!("data: {ok}\n\ndata: [DONE]\n\n"),
        );
        let replies = vec![
            no("Function tools with reasoning_effort are not supported"),
            no("this model does not support tools"),
            good.clone(),
        ];
        let (url, seen) = mock::serve(replies);
        let (end, said, _) = run(&at(Who::Other, &url), &timer());
        assert_eq!((end, said.as_str()), (Ok(End::Done), "Hola"));
        let bodies: Vec<Value> = seen
            .iter()
            .take(3)
            .map(|r| serde_json::from_str(r.split_once("\r\n\r\n").unwrap().1).unwrap())
            .collect();
        assert!(bodies[0].get("tools").is_some() && bodies[0].get("reasoning_effort").is_none());
        assert!(bodies[1].get("tools").is_some() && bodies[1]["reasoning_effort"] == "none");
        assert!(bodies[2].get("tools").is_none() && bodies[2].get("reasoning_effort").is_none());
        // Un error que no tiene que ver no se insiste.
        let (url, _seen) = mock::serve(vec![no("bad things")]);
        let end = run(&at(Who::Other, &url), &timer()).0;
        assert_eq!(end, Err(Fault::Bad("bad things".into())));
        // Un servidor que no sabe contestar de a partes.
        let whole = json!({"choices":[{"message":{"content":"Entera"},"finish_reason":"stop"}]});
        let (url, _seen) = mock::serve(vec![mock::reply(
            200,
            "application/json",
            &whole.to_string(),
        )]);
        assert_eq!(run(&at(Who::Other, &url), &[]).1, "Entera");
    }
    #[test]
    fn lists_what_there_is() {
        let halt = Halt::default();
        let tags = json!({"models":[
            {"name":"llama3.2:latest","model":"llama3.2:latest","size":9},
            {"name":"nube:cloud","model":"nube:cloud","remote_host":"https://ollama.com:443"},
        ]});
        let (url, seen) = mock::serve(vec![mock::reply(
            200,
            "application/json",
            &tags.to_string(),
        )]);
        let list = at(Who::Ollama, &format!("{url}/v1")).models(&halt).unwrap();
        assert!(seen.recv().unwrap().starts_with("GET /api/tags "));
        assert_eq!((list.len(), list[0].away, list[1].away), (2, false, true));
        let open =
            json!({"data":[{"id":"gpt-9"},{"id":"whisper-1"},{"id":"a\u{7}b"},{"id":"gpt-8"}]});
        let (url, _seen) = mock::serve(vec![mock::reply(
            200,
            "application/json",
            &open.to_string(),
        )]);
        let list = at(Who::OpenAi, &url).models(&halt).unwrap();
        assert_eq!(
            list.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["gpt-8", "gpt-9"]
        );
        let claude = json!({"data":[{"id":"claude-opus-5-6","display_name":"Claude Opus 5.6"}],"has_more":false});
        let (url, _seen) = mock::serve(vec![mock::reply(
            200,
            "application/json",
            &claude.to_string(),
        )]);
        assert_eq!(
            at(Who::Claude, &url).models(&halt).unwrap()[0].name,
            "Claude Opus 5.6"
        );
        let (url, _seen) = mock::serve(vec![mock::reply(200, "text/html", "<html>")]);
        assert_eq!(at(Who::Other, &url).models(&halt), Err(Fault::Odd));
        // Probar corta apenas llega algo bueno.
        let ok: Vec<_> = text(0, "OK").into_iter().collect();
        let (url, _seen) = mock::serve(vec![stream(&ok)]);
        assert_eq!(
            at(Who::Claude, &url).probe(&halt),
            Ok("claude-opus-5-6".into())
        );
    }
    #[test]
    fn addresses_by_hand() {
        for (typed, want) in [
            (
                "https://openrouter.ai/api/v1/",
                "https://openrouter.ai/api/v1",
            ),
            (
                "https://api.groq.com/openai/v1/chat/completions",
                "https://api.groq.com/openai/v1",
            ),
            ("http://localhost:1234", "http://localhost:1234/v1"),
            ("http://localhost:11434/", "http://localhost:11434/v1"),
            ("http://localhost:11434/api", "http://localhost:11434/v1"),
        ] {
            assert_eq!(root(typed), Ok(want.into()), "{typed}");
        }
        assert_eq!(root(" "), Err(Fault::NoAddress));
        assert_eq!(
            root("http://ejemplo.com/v1"),
            Err(Fault::Net(net::Error::Open))
        );
        assert_eq!(root("ftp://x"), Err(Fault::Net(net::Error::Address)));
        assert!(Service::new(Who::Claude, "", None, "m").is_err_and(|f| f == Fault::NoKey));
        assert!(Service::new(Who::Ollama, "http://localhost:11434", None, "").is_ok());
    }
}
