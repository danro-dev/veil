//! Hablar con el servicio elegido. Todo bloquea: corre en un hilo propio.
use super::wire::{self, Answer, Call, End, Extras, Kind, Reader, Round, Step, Tool};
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
    OpenAi,
    /// Otra dirección que hable como OpenAI.
    Other,
    /// En este equipo.
    Ollama,
}
impl Who {
    pub const ALL: [(&'static str, Who); 4] = [
        ("claude", Who::Claude),
        ("openai", Who::OpenAi),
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
            Who::OpenAi => "OpenAI",
            Who::Other => tr!("Tu servicio"),
            Who::Ollama => "Ollama",
        }
    }
    fn kind(self) -> Kind {
        if self == Who::Claude {
            Kind::Claude
        } else {
            Kind::Chat
        }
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
    Net(net::Error),
}
impl Fault {
    pub fn text(&self, who: Who) -> String {
        let name = who.name();
        match self {
            Fault::NoKey => say!(
                "Falta la clave de {name}. Se escribe en Personalización → Conexiones",
                "The {name} key is missing. Add it in Personalization → Connections"
            ),
            Fault::NoModel => tr!("Falta elegir un modelo en Personalización → Conexiones").into(),
            Fault::NoAddress => {
                tr!("Falta la dirección del servicio en Personalización → Conexiones").into()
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
            Fault::Odd => say!(
                "{name} contestó algo que VEIL no entiende. Revisá la dirección",
                "{name} answered something VEIL can’t read. Check the address"
            ),
            Fault::Closed => {
                tr!("Ollama no está abierto en este equipo. Abrilo y probá de nuevo").into()
            }
            Fault::Net(e) => e.text(),
        }
    }
}
/// Lo que dijo el servicio, para mostrarlo: corto, en un renglón y sin nada que parezca una clave.
fn clean(text: &str, key: Option<&str>) -> String {
    let secret = |w: &str| {
        w.contains("sk-")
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
    let said = e.as_str().unwrap_or(get("message"));
    let low = said.to_lowercase();
    let detail = e["details"]["error_code"].as_str().unwrap_or_default();
    let marks = [get("type"), get("code"), detail];
    let mark = |m: &str| marks.iter().any(|k| k.contains(m));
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
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// Lo corre otro equipo aunque lo pida un programa de este.
    pub away: bool,
}
#[derive(Clone)]
pub struct Service {
    pub who: Who,
    /// Hasta antes de `/messages` o `/chat/completions`.
    pub base: String,
    pub key: Option<String>,
    pub model: String,
}
impl Service {
    pub fn new(who: Who, address: &str, key: Option<String>, model: &str) -> Result<Self, Fault> {
        let base = match who {
            Who::Claude => "https://api.anthropic.com/v1".into(),
            Who::OpenAi => "https://api.openai.com/v1".into(),
            Who::Other => root(address)?,
            Who::Ollama => root(address)?,
        };
        if key.is_none() && matches!(who, Who::Claude | Who::OpenAi) {
            return Err(Fault::NoKey);
        }
        Ok(Self {
            who,
            base,
            key,
            model: model.trim().into(),
        })
    }
    fn dress(&self, r: Request) -> Request {
        let r = match (&self.key, self.who) {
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
        let r = self.dress(Request::get(url)).halt(halt).limit(LARGE);
        let r = r.wait(20).send().map_err(|e| self.lost(e))?;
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
                            name: String::new(),
                            away: m["remote_host"].as_str().is_some_and(|h| !h.is_empty()),
                        })
                    })
                    .collect()
            }
            Who::Claude => {
                let v = self.look(&format!("{}/models?limit=100", self.base), halt)?;
                named(&v, "display_name").ok_or(Fault::Odd)?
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
        list.truncate(400);
        for m in &mut list {
            if !fine(&m.name) || m.name == m.id {
                m.name.clear()
            }
        }
        Ok(list)
    }
    fn once(
        &self,
        body: &Value,
        halt: &Halt,
        each: &mut dyn FnMut(Step) -> bool,
    ) -> Result<Option<Round>, (u16, Value, Fault)> {
        let kind = self.who.kind();
        let end = match kind {
            Kind::Claude => "messages",
            Kind::Chat => "chat/completions",
        };
        let mut request = self.dress(Request::json(&format!("{}/{end}", self.base), body));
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
        if self.model.is_empty() {
            return Err(Fault::NoModel);
        }
        let kind = self.who.kind();
        let mut messages = vec![];
        for (question, answer) in ask.before {
            messages.push(wire::user(question));
            messages.push(wire::own(answer))
        }
        messages.push(wire::user(ask.text));
        let mut with = self.extras(!ask.tools.is_empty());
        for _ in 0..ROUNDS {
            let round = loop {
                let body = wire::body(kind, &self.model, ask.system, &messages, ask.tools, with);
                match self.once(&body, halt, each) {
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
                    messages.push(round.message);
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
            tools: &[],
        };
        self.talk(&ask, halt, &mut |_| false, &mut |_| None)?;
        Ok(self.model.clone())
    }
}
/// Una pregunta con lo que la rodea.
pub struct Ask<'a> {
    pub system: &'a str,
    pub before: &'a [(String, String)],
    pub text: &'a str,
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
            away: false,
        })
    };
    Some(all.iter().filter_map(one).collect())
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
        let before = [("antes".to_string(), "sí".to_string())];
        let ask = Ask {
            system: "s",
            before: &before,
            text: "hola",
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
