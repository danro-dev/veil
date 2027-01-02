//! Lo que se le manda a cada servicio y cómo se entiende lo que contesta. Acá no hay red: todo se
//! prueba con texto. Lo que llega es ajeno: nada se da por bueno sin mirarlo.
use super::{pics::Pic, web::Source};
use serde_json::{json, Value};

/// Los idiomas que se hablan: el de Claude, el que comparten los demás y el del plan de ChatGPT.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Claude,
    Chat,
    Plan,
}
/// Con el plan de ChatGPT, las herramientas de un programa van en un grupo con su nombre.
const GROUP: &str = "veil";
/// Tope de una respuesta para Claude, que exige decir uno.
const MOST: u32 = 16_000;
/// Búsquedas que puede hacer Claude para contestar una. A las demás no se les puede decir.
const SEARCHES: u32 = 4;
/// Piezas de una misma respuesta. Un servicio sano no se acerca.
const PIECES: usize = 400;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Text(String),
    Thinking,
    /// De dónde salió lo último que escribió.
    Cited(Vec<Source>),
}
/// Lo que el modelo quiere hacer.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    /// Nada: lo que llegó no era JSON.
    pub input: Option<Value>,
}
/// Lo que se le contesta a un pedido suyo.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub id: String,
    pub text: String,
    pub bad: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    Done,
    Tools,
    /// Llegó al tope de largo.
    Long,
    Refused,
    /// Hay que pedirle que siga.
    Paused,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    /// Para mandársela de vuelta tal como vino. Una lista, si vino en varias piezas.
    pub message: Value,
    pub calls: Vec<Call>,
    pub end: End,
}
/// Qué parte de lo opcional se manda: si un servicio no la entiende, se prueba sin ella.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extras {
    pub tools: bool,
    /// Pedirle a OpenAI que no razone: con herramientas, algunos modelos lo exigen.
    pub plain: bool,
    /// Que Claude pase a otro modelo suyo si el elegido no quiere contestar.
    pub fall: bool,
    /// Que mande cifrado lo que pensó: con el plan no guarda nada y hay que devolvérselo.
    pub keep: bool,
    /// Que busque él en internet.
    pub web: bool,
}
pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub schema: Value,
}
/// Los modelos de Claude que saben pasarle la pregunta a otro.
pub fn falls(model: &str) -> bool {
    [
        "claude-opus-5",
        "claude-fable-5",
        "claude-sonnet-5-5",
        "claude-sonnet-5-6",
    ]
    .iter()
    .any(|m| model.starts_with(m))
}
pub fn user(text: &str) -> Value {
    json!({"role": "user", "content": text})
}
/// La pregunta con sus imágenes, como las espera cada uno. Sin ninguna, es solo el texto.
pub fn shown(kind: Kind, text: &str, pics: &[Pic]) -> Value {
    if pics.is_empty() {
        return user(text);
    }
    let link = |p: &Pic| format!("data:image/jpeg;base64,{}", p.coded());
    let mut all: Vec<Value> = pics
        .iter()
        .map(|p| match kind {
            Kind::Claude => json!({"type": "image", "source":
                {"type": "base64", "media_type": "image/jpeg", "data": p.coded()}}),
            Kind::Chat => json!({"type": "image_url", "image_url": {"url": link(p)}}),
            Kind::Plan => json!({"type": "input_image", "image_url": link(p)}),
        })
        .collect();
    let text = match kind {
        Kind::Plan => json!({"type": "input_text", "text": text}),
        _ => json!({"type": "text", "text": text}),
    };
    // Claude lee mejor con la imagen antes; los demás la esperan después.
    match kind {
        Kind::Claude => all.push(text),
        _ => all.insert(0, text),
    }
    json!({"role": "user", "content": all})
}
/// Una vuelta anterior, para que se acuerde.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Old {
    pub ask: String,
    pub pics: Vec<Pic>,
    pub answer: String,
}
pub fn own(text: &str) -> Value {
    json!({"role": "assistant", "content": text})
}
pub fn body(
    kind: Kind,
    model: &str,
    system: &str,
    messages: &[Value],
    tools: &[Tool],
    with: Extras,
) -> Value {
    let tools = if with.tools { tools } else { &[] };
    let mut out = match kind {
        Kind::Claude => json!({
            "model": model,
            "max_tokens": MOST,
            "stream": true,
            "system": system,
            "messages": messages,
        }),
        Kind::Chat => {
            let mut all = vec![json!({"role": "system", "content": system})];
            all.extend_from_slice(messages);
            json!({"model": model, "stream": true, "messages": all})
        }
        Kind::Plan => json!({
            "model": model,
            "stream": true,
            "store": false,
            "instructions": system,
            "input": messages,
        }),
    };
    if !tools.is_empty() {
        let list: Vec<_> = tools
            .iter()
            .map(|t| match kind {
                Kind::Claude => {
                    json!({"name": t.name, "description": t.about, "input_schema": t.schema})
                }
                Kind::Chat => json!({"type": "function", "function":
                    {"name": t.name, "description": t.about, "parameters": t.schema}}),
                Kind::Plan => json!({"type": "function", "name": t.name,
                    "description": t.about, "parameters": t.schema}),
            })
            .collect();
        out["tools"] = if kind == Kind::Plan {
            json!([{"type": "namespace", "name": GROUP,
                "description": "What VEIL can do on this computer", "tools": list}])
        } else {
            list.into()
        }
    }
    if with.web {
        let own = match kind {
            Kind::Claude => json!({"type": "web_search_20250305", "name": "web_search",
                "max_uses": SEARCHES}),
            _ => json!({"type": "web_search"}),
        };
        match &mut out["tools"] {
            Value::Array(all) => all.push(own),
            none => *none = json!([own]),
        }
    }
    if with.plain {
        out["reasoning_effort"] = "none".into()
    }
    if with.fall {
        out["fallbacks"] = "default".into()
    }
    if with.keep {
        out["include"] = json!(["reasoning.encrypted_content"])
    }
    out
}
/// Las respuestas a sus pedidos, en el mensaje o los mensajes que espera cada uno.
pub fn answers(kind: Kind, all: &[Answer]) -> Vec<Value> {
    match kind {
        Kind::Claude => {
            let content: Vec<_> = all
                .iter()
                .map(|a| {
                    json!({"type": "tool_result", "tool_use_id": a.id,
                        "content": a.text, "is_error": a.bad})
                })
                .collect();
            vec![json!({"role": "user", "content": content})]
        }
        Kind::Chat => all
            .iter()
            .map(|a| json!({"role": "tool", "tool_call_id": a.id, "content": a.text}))
            .collect(),
        Kind::Plan => all
            .iter()
            .map(|a| json!({"type": "function_call_output", "call_id": a.id, "output": a.text}))
            .collect(),
    }
}
/// Las últimas vueltas que entran en un tope de letras, de la más vieja a la más nueva.
pub fn recent(turns: &[Old], most: usize) -> &[Old] {
    let mut left = most;
    let mut from = turns.len();
    for (i, t) in turns.iter().enumerate().rev() {
        let own = t.ask.len() + t.answer.len();
        if own > left {
            break;
        }
        left -= own;
        from = i
    }
    &turns[from..]
}
/// Lo que se ve de una respuesta: algunos modelos locales escriben su borrador al principio.
fn visible(text: &str) -> &str {
    const OPEN: &str = "<think>";
    let start = text.trim_start();
    if start.len() < OPEN.len() && OPEN.starts_with(start) {
        return "";
    }
    match start.strip_prefix(OPEN) {
        Some(rest) => rest
            .split_once("</think>")
            .map_or("", |(_, answer)| answer.trim_start()),
        None => text,
    }
}
#[derive(Default)]
struct Asked {
    id: String,
    name: String,
    input: String,
}
/// Lee una respuesta renglón por renglón.
pub struct Reader {
    kind: Kind,
    blocks: Vec<Value>,
    /// Lo que va llegando de cada pedido: es JSON partido en cualquier lado.
    asked: Vec<Asked>,
    text: String,
    told: usize,
    /// Las fuentes de la pieza que está llegando.
    cited: Vec<Source>,
    end: Option<String>,
    done: bool,
    /// Un error que llegó con la respuesta empezada.
    pub fault: Option<Value>,
}
impl Reader {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            blocks: vec![],
            asked: vec![],
            text: String::new(),
            told: 0,
            cited: vec![],
            end: None,
            done: false,
            fault: None,
        }
    }
    pub fn done(&self) -> bool {
        self.done || self.fault.is_some()
    }
    /// Si llegó algo que se entienda.
    pub fn began(&self) -> bool {
        self.done() || !self.blocks.is_empty() || !self.text.is_empty() || !self.asked.is_empty()
    }
    pub fn feed(&mut self, line: &str) -> Option<Step> {
        let data = line.strip_prefix("data:")?.trim();
        if data == "[DONE]" {
            self.done = true;
            return None;
        }
        let v: Value = serde_json::from_str(data).ok()?;
        match self.kind {
            Kind::Claude => self.claude(&v),
            Kind::Chat => self.chat(&v),
            Kind::Plan => self.plan(&v),
        }
    }
    fn say(&mut self, text: &str) -> Option<Step> {
        self.text.push_str(text);
        let seen = visible(&self.text);
        let new = seen.get(self.told..).unwrap_or_default().to_owned();
        self.told = seen.len().max(self.told);
        if new.is_empty() {
            (!text.is_empty()).then_some(Step::Thinking)
        } else {
            Some(Step::Text(new))
        }
    }
    fn claude(&mut self, v: &Value) -> Option<Step> {
        let i = v["index"].as_u64().unwrap_or(0) as usize;
        match v["type"].as_str()? {
            "content_block_start" if i < PIECES => {
                while self.blocks.len() <= i {
                    self.blocks.push(Value::Null);
                    self.asked.push(Asked::default())
                }
                self.blocks[i] = v["content_block"].clone();
                match self.blocks[i]["type"].as_str()? {
                    "text" => {
                        let first = self.blocks[i]["text"].as_str()?.to_owned();
                        self.say(&first)
                    }
                    "thinking" | "redacted_thinking" => Some(Step::Thinking),
                    "server_tool_use" | "web_search_tool_result" => Some(Step::Thinking),
                    _ => None,
                }
            }
            "content_block_delta" => {
                let (block, delta) = (self.blocks.get_mut(i)?, &v["delta"]);
                let mut add = |key: &str, more: &str| {
                    if let Some(Value::String(s)) = block.get_mut(key) {
                        s.push_str(more)
                    } else if block.is_object() {
                        block[key] = more.into()
                    }
                };
                match delta["type"].as_str()? {
                    "text_delta" => {
                        let more = delta["text"].as_str()?;
                        add("text", more);
                        self.say(more)
                    }
                    "thinking_delta" => {
                        add("thinking", delta["thinking"].as_str()?);
                        Some(Step::Thinking)
                    }
                    "signature_delta" => {
                        add("signature", delta["signature"].as_str()?);
                        None
                    }
                    "input_json_delta" => {
                        let more = delta["partial_json"].as_str()?;
                        self.asked[i].input.push_str(more);
                        None
                    }
                    "citations_delta" => {
                        let one = &delta["citation"];
                        match &mut block["citations"] {
                            Value::Array(all) => all.push(one.clone()),
                            none => *none = json!([one]),
                        }
                        self.cited.extend(Source::read(one));
                        None
                    }
                    _ => None,
                }
            }
            "content_block_stop" if !self.cited.is_empty() => {
                Some(Step::Cited(std::mem::take(&mut self.cited)))
            }
            "message_delta" => {
                if let Some(end) = v["delta"]["stop_reason"].as_str() {
                    self.end = Some(end.into())
                }
                None
            }
            "message_stop" => {
                self.done = true;
                None
            }
            "error" => {
                self.fault = Some(v["error"].clone());
                None
            }
            _ => None,
        }
    }
    fn chat(&mut self, v: &Value) -> Option<Step> {
        if v["error"].is_object() || v["error"].is_string() {
            self.fault = Some(v["error"].clone());
            return None;
        }
        let choice = v["choices"].get(0)?;
        if let Some(end) = choice["finish_reason"].as_str() {
            self.end = Some(end.into())
        }
        let delta = &choice["delta"];
        for part in delta["tool_calls"].as_array().into_iter().flatten() {
            let i = part["index"].as_u64().unwrap_or(0) as usize;
            if i >= PIECES {
                continue;
            }
            while self.asked.len() <= i {
                self.asked.push(Asked::default())
            }
            let own = &mut self.asked[i];
            if let Some(id) = part["id"].as_str().filter(|_| own.id.is_empty()) {
                own.id = id.into()
            }
            let f = &part["function"];
            if let Some(name) = f["name"].as_str().filter(|_| own.name.is_empty()) {
                own.name = name.into()
            }
            match &f["arguments"] {
                Value::String(s) => own.input.push_str(s),
                // Algunos servidores los mandan ya armados.
                Value::Object(o) => own.input = Value::Object(o.clone()).to_string(),
                _ => {}
            }
        }
        match delta["content"].as_str().filter(|s| !s.is_empty()) {
            Some(more) => self.say(more),
            None => ["reasoning", "reasoning_content"]
                .iter()
                .any(|k| delta[k].as_str().is_some_and(|s| !s.is_empty()))
                .then_some(Step::Thinking),
        }
    }
    fn plan(&mut self, v: &Value) -> Option<Step> {
        let kind = v["type"].as_str()?;
        match kind {
            // Lo que no quiere hacer también lo dice con palabras.
            "response.output_text.delta" | "response.refusal.delta" => {
                self.say(v["delta"].as_str()?)
            }
            // Puede avisar qué va a hacer y después contestar: son dos mensajes.
            "response.output_item.added" => match v["item"]["type"].as_str()? {
                "message" if !self.text.is_empty() => self.say("\n\n"),
                "reasoning" | "web_search_call" => Some(Step::Thinking),
                _ => None,
            },
            "response.output_item.done" => {
                if self.blocks.len() < PIECES && v["item"].is_object() {
                    self.blocks.push(v["item"].clone())
                }
                None
            }
            "response.output_text.annotation.added" => {
                Source::read(&v["annotation"]).map(|s| Step::Cited(vec![s]))
            }
            // Lo único que dice que terminó bien.
            "response.completed" | "response.incomplete" => {
                let why = v["response"]["incomplete_details"]["reason"].as_str();
                self.end = Some(why.unwrap_or(kind).into());
                self.done = true;
                None
            }
            "response.failed" | "error" => {
                let own = [&v["response"]["error"], &v["error"]];
                let own = own.into_iter().find(|e| !e.is_null());
                self.fault = Some(own.unwrap_or(v).clone());
                None
            }
            k if k.starts_with("response.reasoning") => Some(Step::Thinking),
            _ => None,
        }
    }
    /// Una respuesta que vino entera aunque se la pidió de a partes.
    pub fn whole(&mut self, v: &Value) -> Option<Step> {
        let message = v["choices"].get(0)?;
        let mut one = message.clone();
        one["delta"] = message["message"].clone();
        let step = self.chat(&json!({ "choices": [one] }));
        self.done = true;
        step
    }
    /// Nada si se cortó antes del final.
    pub fn finish(self) -> Option<Round> {
        let whole = self.done || self.kind == Kind::Chat && self.end.is_some();
        if !whole {
            return None;
        }
        Some(match self.kind {
            Kind::Claude => self.claude_round(),
            Kind::Chat => self.chat_round(),
            Kind::Plan => self.plan_round(),
        })
    }
    fn claude_round(mut self) -> Round {
        let end = match self.end.as_deref() {
            Some("tool_use") => End::Tools,
            Some("max_tokens" | "model_context_window_exceeded") => End::Long,
            Some("refusal") => End::Refused,
            Some("pause_turn") => End::Paused,
            _ => End::Done,
        };
        let mut calls = vec![];
        for (block, asked) in self.blocks.iter_mut().zip(&self.asked) {
            // Lo que buscó él mismo no se contesta, pero vuelve entero si hay que pedirle que siga.
            if block["type"] == "server_tool_use" {
                if let Ok(input @ Value::Object(_)) = serde_json::from_str(&asked.input) {
                    block["input"] = input
                }
            }
            if block["type"] == "tool_use" {
                let input = match asked.input.trim() {
                    "" => Some(json!({})),
                    text => serde_json::from_str(text).ok().filter(Value::is_object),
                };
                block["input"] = input.clone().unwrap_or_else(|| json!({}));
                calls.push(Call {
                    id: block["id"].as_str().unwrap_or_default().into(),
                    name: block["name"].as_str().unwrap_or_default().into(),
                    input,
                })
            }
        }
        // Lo que pensó o pidió el modelo que no terminó no vale para el que siguió.
        let last = self.blocks.iter().rposition(|b| b["type"] == "fallback");
        let mut content = vec![];
        for (i, b) in self.blocks.into_iter().enumerate() {
            let kind = b["type"].as_str().unwrap_or_default().to_owned();
            let old = last.is_some_and(|l| i < l)
                && matches!(kind.as_str(), "thinking" | "redacted_thinking" | "tool_use");
            if old {
                calls.retain(|c| b["id"].as_str() != Some(&c.id))
            }
            let empty = kind.is_empty() || kind == "text" && b["text"] == "";
            if !old && !empty {
                content.push(b)
            }
        }
        if end != End::Tools {
            calls.clear()
        }
        Round {
            message: json!({"role": "assistant", "content": content}),
            end: if end == End::Tools && calls.is_empty() {
                End::Done
            } else {
                end
            },
            calls,
        }
    }
    fn plan_round(self) -> Round {
        let mut calls = vec![];
        let mut items = vec![];
        for mut b in self.blocks {
            match b["type"].as_str() {
                Some("function_call") => {
                    let name = b["name"].as_str().unwrap_or_default();
                    let id = b["call_id"].as_str().unwrap_or_default();
                    let input = match b["arguments"].as_str().unwrap_or_default().trim() {
                        "" => Some(json!({})),
                        text => serde_json::from_str(text).ok().filter(Value::is_object),
                    };
                    calls.push(Call {
                        id: id.into(),
                        name: name.into(),
                        input: input.clone(),
                    });
                    // Lo que no era JSON tampoco lo acepta de vuelta.
                    if input.is_none() {
                        b["arguments"] = "{}".into()
                    }
                }
                // OpenAI no la guardó: sin lo cifrado no la reconoce.
                Some("reasoning") if !b["encrypted_content"].is_string() => continue,
                _ => {}
            }
            items.push(b)
        }
        let end = match self.end.as_deref() {
            Some("max_output_tokens" | "response.incomplete") => End::Long,
            Some("content_filter") => End::Refused,
            _ if !calls.is_empty() => End::Tools,
            _ => End::Done,
        };
        if end != End::Tools {
            calls.clear()
        }
        Round {
            message: items.into(),
            calls,
            end,
        }
    }
    fn chat_round(self) -> Round {
        let mut calls = vec![];
        let mut list = vec![];
        for (i, a) in self.asked.into_iter().enumerate() {
            if a.name.is_empty() {
                continue;
            }
            let id = if a.id.is_empty() {
                format!("call_{i}")
            } else {
                a.id
            };
            let input = match a.input.trim() {
                "" => Some(json!({})),
                text => serde_json::from_str(text).ok().filter(Value::is_object),
            };
            let sent = input.clone().unwrap_or_else(|| json!({})).to_string();
            list.push(json!({"id": id, "type": "function",
                "function": {"name": a.name, "arguments": sent}}));
            calls.push(Call {
                id,
                name: a.name,
                input,
            })
        }
        let mut message = own(visible(&self.text));
        let end = match self.end.as_deref() {
            Some("length") => End::Long,
            Some("content_filter") => End::Refused,
            // Ollama y otros dicen «stop» aunque hayan pedido algo.
            _ if !calls.is_empty() => End::Tools,
            _ => End::Done,
        };
        if end == End::Tools {
            message["tool_calls"] = list.into();
            if self.text.is_empty() {
                message["content"] = Value::Null
            }
        } else {
            calls.clear()
        }
        Round {
            message,
            calls,
            end,
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::net::Lines;

    fn read(kind: Kind, all: &str, cut: usize) -> (Vec<Step>, Reader) {
        let (mut lines, mut r, mut out) = (Lines::default(), Reader::new(kind), vec![]);
        for part in all.as_bytes().chunks(cut) {
            for line in lines.feed(part) {
                out.extend(r.feed(&line))
            }
        }
        (out, r)
    }
    fn said(steps: &[Step]) -> String {
        steps
            .iter()
            .filter_map(|s| match s {
                Step::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }
    const CLAUDE: &str = concat!(
        "event: message_start\n",
        "data: {\"type\":\"message_start\",\"message\":{\"id\":\"m\",\"content\":[]}}\n\n",
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"abc\"}}\n\n",
        "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        ": un comentario\n",
        "event: ping\ndata: {\"type\": \"ping\"}\n\n",
        "data: {\"type\":\"algo_nuevo\",\"index\":9}\n\n",
        "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"El ñandú \"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"corre 🙂\"}}\n\n",
        "data: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
        "data: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"set_timer\",\"input\":{}}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"min\"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"utes\\\":5}\"}}\n\n",
        "data: {\"type\":\"content_block_stop\",\"index\":2}\n\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"}}\n\n",
        "data: {\"type\":\"message_stop\"}\n\n",
    );
    #[test]
    fn claude_cut_anywhere() {
        for cut in 1..90 {
            let (steps, r) = read(Kind::Claude, CLAUDE, cut);
            assert_eq!(said(&steps), "El ñandú corre 🙂", "{cut}");
            assert_eq!(steps[0], Step::Thinking);
            let round = r.finish().unwrap();
            assert_eq!(round.end, End::Tools);
            assert_eq!(round.calls[0].input, Some(json!({"minutes": 5})));
            // Lo pensado vuelve con su firma y en su lugar.
            let content = round.message["content"].as_array().unwrap();
            assert_eq!(content.len(), 3);
            assert_eq!(content[0]["signature"], "abc");
            assert_eq!(content[2]["input"]["minutes"], 5);
        }
    }
    #[test]
    fn a_cut_answer_is_not_an_answer() {
        let half = &CLAUDE[..CLAUDE.find("message_delta").unwrap()];
        let (steps, r) = read(Kind::Claude, half, 50);
        assert!(!said(&steps).is_empty());
        assert_eq!(r.finish(), None);
        let (_, r) = read(
            Kind::Claude,
            "data: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\"}}\n",
            7,
        );
        assert!(r.done() && r.fault.unwrap()["type"] == "overloaded_error");
    }
    #[test]
    fn broken_input_and_another_model() {
        let line = |v: Value| format!("data: {v}\n");
        let start = |i: usize, b: Value| {
            line(json!({"type":"content_block_start","index":i,"content_block":b}))
        };
        let tool = |id: &str| json!({"type":"tool_use","id":id,"name":"x","input":{}});
        let text = [
            start(0, json!({"type":"thinking","thinking":"","signature":"viejo"})),
            start(1, tool("viejo")),
            start(2, json!({"type":"fallback"})),
            start(3, tool("nuevo")),
            line(json!({"type":"content_block_delta","index":3,"delta":{"type":"input_json_delta","partial_json":"{\"a\": "}})),
            // Fuera de lugar: no rompe nada.
            line(json!({"type":"content_block_delta","index":77,"delta":{"type":"text_delta","text":"x"}})),
            line(json!({"type":"content_block_start","index":99999999,"content_block":{"type":"text","text":""}})),
            line(json!({"type":"message_delta","delta":{"stop_reason":"tool_use"}})),
            line(json!({"type":"message_stop"})),
        ]
        .concat();
        let round = read(Kind::Claude, &text, 33).1.finish().unwrap();
        assert_eq!(round.calls.len(), 1);
        assert_eq!(
            (round.calls[0].id.as_str(), &round.calls[0].input),
            ("nuevo", &None)
        );
        let kinds: Vec<_> = round.message["content"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["type"].clone())
            .collect();
        assert_eq!(kinds, ["fallback", "tool_use"]);
    }
    #[test]
    fn the_others() {
        let text = concat!(
            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":\"\"}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Ho\"}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"la\"}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"open_app\",\"arguments\":\"\"}}]}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"name\\\":\"}}]}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"Spotify\\\"}\"}}]}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\r\n\r\n",
            "data: {\"choices\":[],\"usage\":{\"total_tokens\":9}}\r\n\r\n",
            "data: [DONE]\r\n\r\n",
        );
        for cut in 1..60 {
            let (steps, r) = read(Kind::Chat, text, cut);
            assert_eq!(said(&steps), "Hola");
            let round = r.finish().unwrap();
            assert_eq!(round.end, End::Tools);
            assert_eq!(round.calls[0].input, Some(json!({"name": "Spotify"})));
            assert_eq!(round.message["tool_calls"][0]["id"], "c1");
        }
        // Sin el final no vale; con `finish_reason`, aunque falte [DONE], sí.
        assert_eq!(read(Kind::Chat, &text[..200], 40).1.finish(), None);
        let (_, mut r) = read(Kind::Chat, "", 1);
        let whole = json!({"choices":[{"message":{"content":"Entera"},"finish_reason":"stop"}]});
        assert_eq!(r.whole(&whole), Some(Step::Text("Entera".into())));
        assert_eq!(r.finish().unwrap().end, End::Done);
    }
    #[test]
    fn the_plan_of_chatgpt() {
        let line = |v: Value| format!("event: x\ndata: {v}\n\n");
        let item = |v: Value| line(json!({"type":"response.output_item.done","item":v}));
        let more = |t: &str| line(json!({"type":"response.output_text.delta","delta":t}));
        let open = |k: &str| line(json!({"type":"response.output_item.added","item":{"type":k}}));
        let text = [
            line(json!({"type":"response.created","response":{"id":"r"}})),
            open("reasoning"),
            line(json!({"type":"response.reasoning_summary_text.delta","delta":"mmm"})),
            item(json!({"type":"reasoning","id":"rs_1","encrypted_content":"cifrado"})),
            item(json!({"type":"reasoning","id":"rs_2","encrypted_content":null})),
            open("message"),
            more("Voy "),
            more("ñandú"),
            item(json!({"type":"message","role":"assistant","content":[]})),
            open("message"),
            more("Listo"),
            item(json!({"type":"function_call","call_id":"c1","name":"set_timer","namespace":"veil","arguments":"{\"minutes\":5}"})),
            item(json!({"type":"function_call","call_id":"c2","name":"x","arguments":"{\"a"})),
            line(json!({"type":"response.completed","response":{"id":"r"}})),
        ]
        .concat();
        for cut in 1..70 {
            let (steps, r) = read(Kind::Plan, &text, cut);
            assert_eq!(said(&steps), "Voy ñandú\n\nListo", "{cut}");
            assert_eq!(steps[0], Step::Thinking);
            let round = r.finish().unwrap();
            assert_eq!((round.end, round.calls.len()), (End::Tools, 2));
            assert_eq!(round.calls[0].input, Some(json!({"minutes": 5})));
            assert_eq!(round.calls[1].input, None);
            let all = round.message.as_array().unwrap();
            // Lo pensado vuelve si vino cifrado; si no, no se manda.
            assert_eq!(all.len(), 4);
            assert_eq!(all[0]["encrypted_content"], "cifrado");
            assert_eq!(all[2]["namespace"], "veil");
            assert_eq!(all[3]["arguments"], "{}");
        }
        // Sin el final no es una respuesta.
        let half = &text[..text.find("response.completed").unwrap() - 20];
        assert_eq!(read(Kind::Plan, half, 50).1.finish(), None);
        let end = |v: Value| read(Kind::Plan, &(more("a") + &line(v)), 9).1;
        let cut = json!({"type":"response.incomplete","response":{"incomplete_details":{"reason":"max_output_tokens"}}});
        assert_eq!(end(cut).finish().unwrap().end, End::Long);
        let no = json!({"type":"response.incomplete","response":{"incomplete_details":{"reason":"content_filter"}}});
        assert_eq!(end(no).finish().unwrap().end, End::Refused);
        let bad = json!({"type":"response.failed","response":{"error":{"code":"server_error"}}});
        assert_eq!(end(bad).fault.unwrap()["code"], "server_error");
        let bad = end(json!({"type":"error","code":"rate_limit","message":"x"}));
        assert!(bad.done() && bad.fault.unwrap()["code"] == "rate_limit");
    }
    #[test]
    fn what_the_plan_accepts() {
        let tool = Tool {
            name: "x",
            about: "y",
            schema: json!({"type": "object"}),
        };
        let with = Extras {
            tools: true,
            plain: false,
            fall: false,
            keep: true,
            web: false,
        };
        let v = body(Kind::Plan, "m", "s", &[user("hola")], &[tool], with);
        let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        // Cualquier otra cosa la rechaza.
        let mut want = [
            "model",
            "stream",
            "store",
            "instructions",
            "input",
            "tools",
            "include",
        ];
        want.sort_unstable();
        let mut keys: Vec<_> = keys.iter().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, want);
        assert!(v["store"] == false && v["stream"] == true && v["instructions"] == "s");
        assert_eq!(v["tools"][0]["type"], "namespace");
        assert_eq!(v["tools"][0]["tools"][0]["parameters"]["type"], "object");
        let one = Answer {
            id: "c1".into(),
            text: "hecho".into(),
            bad: false,
        };
        let a = answers(Kind::Plan, &[one]);
        assert_eq!(
            a[0],
            json!({"type":"function_call_output","call_id":"c1","output":"hecho"})
        );
    }
    #[test]
    fn claude_searches_and_cites() {
        let line = |v: Value| format!("data: {v}\n\n");
        let start = |i: usize, b: Value| {
            line(json!({"type":"content_block_start","index":i,"content_block":b}))
        };
        let more =
            |i: usize, d: Value| line(json!({"type":"content_block_delta","index":i,"delta":d}));
        let stop = |i: usize| line(json!({"type":"content_block_stop","index":i}));
        let from = |url: &str| {
            json!({"type":"citations_delta","citation":{
            "type":"web_search_result_location","url":url,"title":"Una\u{7} página","encrypted_index":"x","cited_text":"y"}})
        };
        let text = [
            start(0, json!({"type":"server_tool_use","id":"s1","name":"web_search","input":{}})),
            more(0, json!({"type":"input_json_delta","partial_json":"{\"query\":"})),
            more(0, json!({"type":"input_json_delta","partial_json":"\"torre\"}"})),
            stop(0),
            start(1, json!({"type":"web_search_tool_result","tool_use_id":"s1","content":[{"type":"web_search_result","url":"https://a.com"}]})),
            stop(1),
            start(2, json!({"type":"text","text":"","citations":[]})),
            more(2, from("https://a.com/x")),
            more(2, json!({"type":"text_delta","text":"Mide 324 metros"})),
            more(2, from("javascript:alert(1)")),
            stop(2),
            line(json!({"type":"message_delta","delta":{"stop_reason":"pause_turn"}})),
            line(json!({"type":"message_stop"})),
        ]
        .concat();
        for cut in [1, 7, 50, 900] {
            let (steps, r) = read(Kind::Claude, &text, cut);
            assert_eq!(said(&steps), "Mide 324 metros");
            let own = Source {
                url: "https://a.com/x".into(),
                title: "Una página".into(),
            };
            assert_eq!(steps.last(), Some(&Step::Cited(vec![own])));
            let round = r.finish().unwrap();
            // Lo suyo no se contesta: se le devuelve igual para que siga.
            assert_eq!((round.end, round.calls.len()), (End::Paused, 0));
            let content = round.message["content"].as_array().unwrap();
            assert_eq!(content[0]["input"]["query"], "torre");
            assert_eq!(content[1]["content"][0]["url"], "https://a.com");
            assert_eq!(content[2]["citations"].as_array().unwrap().len(), 2);
        }
    }
    #[test]
    fn openai_cites_too() {
        let line = |v: Value| format!("data: {v}\n\n");
        let text = [
            line(json!({"type":"response.output_item.added","item":{"type":"web_search_call"}})),
            line(json!({"type":"response.output_text.delta","delta":"Mide 324 metros"})),
            line(json!({"type":"response.output_text.annotation.added","annotation":{"type":"file_citation","filename":"x"}})),
            line(json!({"type":"response.output_text.annotation.added","annotation":{"type":"url_citation","start_index":0,"end_index":4,"url":"https://a.com/x","title":""}})),
            line(json!({"type":"response.completed","response":{}})),
        ]
        .concat();
        let (steps, r) = read(Kind::Plan, &text, 40);
        assert_eq!(steps[0], Step::Thinking);
        // Sin título, el sitio.
        let own = Source {
            url: "https://a.com/x".into(),
            title: "a.com".into(),
        };
        assert_eq!(steps.last(), Some(&Step::Cited(vec![own])));
        assert_eq!(r.finish().unwrap().end, End::Done);
    }
    #[test]
    fn who_searches() {
        let with = Extras {
            tools: false,
            plain: false,
            fall: false,
            keep: false,
            web: true,
        };
        let v = body(Kind::Claude, "m", "s", &[user("hola")], &[], with);
        assert_eq!(v["tools"][0]["name"], "web_search");
        assert_eq!(v["tools"][0]["max_uses"], SEARCHES);
        let v = body(Kind::Plan, "m", "s", &[user("hola")], &[], with);
        assert_eq!(v["tools"], json!([{"type": "web_search"}]));
    }
    #[test]
    fn drafts_stay_hidden() {
        let mut r = Reader::new(Kind::Chat);
        let mut out = String::new();
        for part in ["<th", "ink>uno", " dos</th", "ink>\n\nTr", "es"] {
            let line = json!({"choices":[{"delta":{"content": part}}]});
            if let Some(Step::Text(t)) = r.feed(&format!("data: {line}")) {
                out.push_str(&t)
            }
        }
        assert_eq!(out, "Tres");
        assert_eq!(visible("<b>no"), "<b>no");
    }
    #[test]
    fn what_is_sent() {
        let tool = Tool {
            name: "x",
            about: "y",
            schema: json!({"type": "object"}),
        };
        let all = Extras {
            tools: true,
            plain: false,
            fall: true,
            keep: false,
            web: false,
        };
        let claude = body(Kind::Claude, "m", "s", &[user("hola")], &[tool], all);
        assert_eq!(claude["tools"][0]["input_schema"]["type"], "object");
        assert_eq!(claude["fallbacks"], "default");
        // Los modelos nuevos rechazan estos valores.
        for key in ["temperature", "top_p", "top_k", "thinking"] {
            assert!(claude.get(key).is_none())
        }
        let none = Extras {
            tools: false,
            plain: true,
            fall: false,
            keep: false,
            web: false,
        };
        let chat = body(Kind::Chat, "m", "s", &[user("hola"), own("sí")], &[], none);
        assert_eq!(chat["messages"].as_array().unwrap().len(), 3);
        assert!(chat.get("tools").is_none() && chat["reasoning_effort"] == "none");
        let two = [
            Answer {
                id: "a".into(),
                text: "1".into(),
                bad: false,
            },
            Answer {
                id: "b".into(),
                text: "2".into(),
                bad: true,
            },
        ];
        // Claude los quiere todos juntos.
        let c = answers(Kind::Claude, &two);
        assert!(c.len() == 1 && c[0]["content"][1]["is_error"] == true);
        assert_eq!(answers(Kind::Chat, &two).len(), 2);
        assert!(
            falls("claude-opus-5-6") && !falls("claude-haiku-5-5") && !falls("claude-opus-4-8")
        );
    }
    #[test]
    fn old_turns_are_left_out() {
        let turn = |n: usize| Old {
            ask: "a".repeat(n),
            ..Default::default()
        };
        let all = [turn(50), turn(30), turn(20)];
        assert_eq!(recent(&all, 60).len(), 2);
        assert_eq!(recent(&all, 10).len(), 0);
        assert_eq!(recent(&all, 100).len(), 3);
    }
}
