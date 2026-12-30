//! Lo que se le manda a cada servicio y cómo se entiende lo que contesta. Acá no hay red: todo se
//! prueba con texto. Lo que llega es ajeno: nada se da por bueno sin mirarlo.
use serde_json::{json, Value};

/// Los dos idiomas que se hablan: el de Claude y el que comparten los demás.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Claude,
    Chat,
}
/// Tope de una respuesta para Claude, que exige decir uno.
const MOST: u32 = 16_000;
/// Piezas de una misma respuesta. Un servicio sano no se acerca.
const PIECES: usize = 400;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Text(String),
    Thinking,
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
    /// Para mandársela de vuelta tal como vino.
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
    };
    if !tools.is_empty() {
        out["tools"] = tools
            .iter()
            .map(|t| match kind {
                Kind::Claude => {
                    json!({"name": t.name, "description": t.about, "input_schema": t.schema})
                }
                Kind::Chat => json!({"type": "function", "function":
                    {"name": t.name, "description": t.about, "parameters": t.schema}}),
            })
            .collect()
    }
    if with.plain {
        out["reasoning_effort"] = "none".into()
    }
    if with.fall {
        out["fallbacks"] = "default".into()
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
    }
}
/// Las últimas vueltas que entran en un tope de letras, de la más vieja a la más nueva.
pub fn recent(turns: &[(String, String)], most: usize) -> &[(String, String)] {
    let mut left = most;
    let mut from = turns.len();
    for (i, (ask, answer)) in turns.iter().enumerate().rev() {
        let own = ask.len() + answer.len();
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
                    _ => None,
                }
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
                Step::Thinking => None,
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
        let turn = |n: usize| ("a".repeat(n), String::new());
        let all = [turn(50), turn(30), turn(20)];
        assert_eq!(recent(&all, 60).len(), 2);
        assert_eq!(recent(&all, 10).len(), 0);
        assert_eq!(recent(&all, 100).len(), 3);
    }
}
