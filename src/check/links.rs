//! Las conexiones de punta a punta, contra servidores de este mismo proceso: el buzón, el asistente,
//! una automatización, n8n y ntfy. Ninguna clave es de verdad y nada sale de 127.0.0.1.
use super::*;
use crate::{
    hooks::{self, Mood},
    mind::{self, tools::Want},
    net::{mock, Request},
    paths, vault,
};
use serde_json::json;
use std::{
    net::{TcpListener, TcpStream, UdpSocket},
    time::{Duration, Instant},
};

const KEY: &str = "clave-de-prueba-que-no-existe-7731";

/// Una vuelta del servicio: lo que se dice, de a partes, y con qué termina.
pub(super) fn said(parts: &[serde_json::Value], end: &str) -> String {
    let line = |v: serde_json::Value| format!("data: {v}\n\n");
    let all: String = parts
        .iter()
        .map(|d| line(json!({"choices": [{"index": 0, "delta": d}]})))
        .collect();
    let end = line(json!({"choices": [{"index": 0, "delta": {}, "finish_reason": end}]}));
    mock::reply(
        200,
        "text/event-stream",
        &format!("{all}{end}data: [DONE]\n\n"),
    )
}
/// Los archivos de la prueba que tienen adentro ese texto.
pub(super) fn holding(dir: &std::path::Path, text: &str, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        if path.is_dir() {
            holding(&path, text, out)
        } else if std::fs::read(&path).is_ok_and(|d| {
            let find = text.as_bytes();
            d.windows(find.len()).any(|w| w == find)
        }) {
            out.push(path)
        }
    }
}
fn status(r: Request) -> u16 {
    r.wait(30).send().map_or(0, |r| r.status)
}
impl Ui {
    pub(super) fn keep_shot(&mut self, name: &str) {
        self.panel();
        let to = paths::root().join(format!("vivo-{name}.png"));
        self.card.export(&to).unwrap()
    }
    pub(super) fn write_in(&mut self, text: &str) {
        for unit in text.encode_utf16() {
            self.send(self.popup, WM_CHAR, unit.into());
        }
    }
    pub fn check_links(&mut self) {
        assert!(paths::isolated(), "hace falta --aislado");
        vault::forget_all();
        POINTER.set(Some((900, 500)));
        self.apps.clear();
        self.dock_in.set(true, false);
        self.layout();
        self.render();
        visible(self.dock, true);
        self.hooks_changed();
        assert_eq!(self.hooks.mail.mood, Mood::Idle, "de fábrica no escucha");
        assert!(!self.c.mind.on && !self.c.hooks.on && vault::get("buzon").is_none());
        self.check_mail();
        self.check_mind();
        self.check_chat();
        self.check_hands();
        self.check_web();
        self.check_plan();
        self.check_router();
        self.check_flows();
        self.shut();
        self.hooks_stop();
        self.hooks_forget();
        assert!(["buzon", "compatible", "n8n", "ntfy"].iter().all(|n| {
            // Con el buzón encendido hay otra ficha; las claves de la persona, no.
            *n == "buzon" || !vault::has(n)
        }));
        self.hooks_stop();
        vault::forget_all();
        // Una clave no puede quedar en ningún archivo: ni ajustes, ni copias, ni registro.
        let mut found = vec![];
        holding(paths::root(), KEY, &mut found);
        assert!(found.is_empty(), "la clave quedó en {found:?}");
        POINTER.set(None);
        println!("Conexiones comprobadas")
    }
    fn check_mail(&mut self) {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut c = self.c.clone();
        c.hooks.on = true;
        c.hooks.port = port;
        self.save(c);
        assert_eq!(self.hooks.mail.mood, Mood::Good, "{}", self.hooks.mail.text);
        let base = format!("http://127.0.0.1:{port}");
        // La dirección de este equipo en su red: ahí no contesta nadie. No se manda nada para saberla.
        let own = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
            s.connect("192.0.2.1:9")?;
            s.local_addr()
        });
        if let Ok(at) = own.map(|a| std::net::SocketAddr::new(a.ip(), port)) {
            if !at.ip().is_loopback() {
                let open = TcpStream::connect_timeout(&at, Duration::from_secs(2)).is_ok();
                assert!(!open, "el buzón contesta en la red");
                println!("Desde la red no se llega al buzón")
            }
        }
        let token = vault::get("buzon").expect("la ficha se hace sola");
        let auth = format!("Bearer {token}");
        let news = json!({"title": "Compilación lista", "text": "Sin errores", "from": "Prueba", "icon": "check"});
        let post =
            |path: &str, body: &serde_json::Value| Request::json(&format!("{base}{path}"), body);
        assert_eq!(status(post("/v1/news", &news)), 401);
        assert_eq!(
            status(post("/v1/news", &news).with("Authorization", "Bearer otra")),
            401
        );
        let web = post("/v1/news", &news).with("Authorization", &auth);
        assert_eq!(status(web.with("Origin", "https://malo.example")), 403);
        self.turn(Duration::from_millis(200), |_| false);
        assert!(self.hooks.last.is_none(), "entró sin permiso");
        assert_eq!(
            status(Request::get(&format!("{base}/v1/ping")).with("Authorization", &auth)),
            200
        );
        assert_eq!(
            status(post("/v1/news", &news).with("Authorization", &auth)),
            200
        );
        self.wait("Aviso de otro programa", 30, |ui| {
            ui.hooks.last.as_ref().is_some_and(|l| l.0 == "Prueba")
        });
        // Algo en marcha aparece, cambia en su lugar y se va.
        let step = |n: f32, done: bool| json!({"key": "copia", "title": "Copia", "progress": n, "done": done});
        assert_eq!(
            status(post("/v1/live", &step(0.2, false)).with("Authorization", &auth)),
            200
        );
        self.wait("Algo en marcha", 30, |ui| {
            ui.island.live.iter().any(|l| l.0 == "buzon.1")
        });
        assert_eq!(
            status(post("/v1/live", &step(0.8, false)).with("Authorization", &auth)),
            200
        );
        self.wait("Avanzó", 30, |ui| {
            let part = |l: &(&str, crate::island::Live)| l.1.part.is_some_and(|p| p > 0.7);
            ui.island
                .live
                .iter()
                .filter(|l| l.0.starts_with("buzon"))
                .all(part)
        });
        assert_eq!(
            status(post("/v1/live", &step(1., true)).with("Authorization", &auth)),
            200
        );
        self.wait("Terminó", 30, |ui| ui.island.live.is_empty());
        // El gancho de Claude Code, tal como lo manda.
        let hook = json!({"hook_event_name": "Stop", "session_id": "x", "cwd": "C:\\proyecto", "transcript_path": "x"});
        assert_eq!(
            status(post("/v1/claude", &hook).with("Authorization", &auth)),
            200
        );
        self.wait("Claude Code terminó", 30, |ui| {
            ui.hooks.last.as_ref().is_some_and(|l| l.0 == "Claude Code")
        });
        self.hook(hooks::Do::Try);
        self.wait("Aviso de prueba", 30, |ui| {
            ui.hooks.last.as_ref().is_some_and(|l| l.0 == "VEIL")
        });
        self.hook(hooks::Do::Renew);
        assert_eq!(
            status(post("/v1/news", &news).with("Authorization", &auth)),
            401
        );
        self.action(crate::Action::Settings(section::LINKS));
        self.keep_shot("conexiones");
        // Apagado, el puerto queda libre.
        let mut c = self.c.clone();
        c.hooks.on = false;
        self.save(c);
        let free = move |_: &Ui| TcpListener::bind(("127.0.0.1", port)).is_ok();
        self.wait("El puerto quedó libre", 30, free)
    }
    fn check_mind(&mut self) {
        let call = json!({"tool_calls": [{"index": 0, "id": "c1", "type": "function",
            "function": {"name": "set_timer", "arguments": "{\"minutes\": 25}"}}]});
        let event = json!({"tool_calls": [{"index": 0, "id": "c2", "type": "function",
            "function": {"name": "create_event", "arguments": "{\"title\": \"Cena\", \"date\": \"2027-01-08\", \"time\": \"21:00\"}"}}]});
        // Al guardar la clave se busca la lista sola.
        let list = json!({"data": [{"id": "modelo-de-prueba"}, {"id": "otro"}]});
        let (url, seen) = mock::serve(vec![
            mock::reply(200, "application/json", &list.to_string()),
            said(&[call], "tool_calls"),
            said(
                &[
                    json!({"content": "Listo: **25 min"}),
                    json!({"content": "utos**.\n\n```sh\necho hola\n```"}),
                ],
                "stop",
            ),
            said(&[event], "tool_calls"),
            said(&[json!({"content": "No lo agrego."})], "stop"),
            mock::reply(
                401,
                "application/json",
                r#"{"error":{"message":"Incorrect API key"}}"#,
            ),
        ]);
        let mut c = self.c.clone();
        c.mind.on = true;
        c.mind.provider = "compatible".into();
        c.mind.address = url;
        c.mind.compatible = "modelo-de-prueba".into();
        self.save(c);
        self.keep_key("compatible", KEY);
        self.wait("Trajo los modelos", 30, |ui| ui.mind.models.len() == 2);
        let list = seen.recv().unwrap();
        assert!(
            list.starts_with("GET /") && list.contains("/models ") && list.contains(KEY),
            "{list}"
        );
        self.open(Page::Mind);
        assert!(
            self.panel.talk.lacks.is_none(),
            "{:?}",
            self.panel.talk.lacks
        );
        // Escrito y mandado con el teclado, con un renglón de más.
        self.write_in("Poné 25 minutos ✓");
        assert_eq!(self.panel.talk.field.get(), "Poné 25 minutos ✓");
        // Quien usa el equipo puede tener Mayúsculas apretada: con esa tecla, Enter es otro renglón.
        unsafe { SetKeyboardState([0u8; 256].as_ptr()) };
        self.send(self.popup, WM_KEYDOWN, VK_RETURN as usize);
        assert!(self.mind.busy && self.panel.talk.field.get().is_empty());
        self.wait("Contestó", 30, |ui| !ui.mind.busy);
        let turn = self.mind.chat.last().unwrap();
        assert_eq!(turn.error, None);
        assert!(
            turn.answer.starts_with("Listo: **25 minutos**."),
            "{}",
            turn.answer
        );
        assert_eq!(turn.did.len(), 1);
        assert!(self.short.count.is_some(), "el temporizador no arrancó");
        let one = seen.recv().unwrap();
        assert!(one.contains(&format!("Bearer {KEY}")) && one.contains("modelo-de-prueba"));
        assert!(
            seen.recv().unwrap().contains("25 minutes"),
            "no supo cómo salió"
        );
        self.keep_shot("asistente");
        self.short(crate::short::Do::Stop);
        // Un evento espera un sí. Con un no, no se hace nada.
        self.write_in("Agendá una cena");
        self.send(self.popup, WM_KEYDOWN, VK_RETURN as usize);
        self.wait("Pide permiso", 30, |ui| !ui.mind.cards.is_empty());
        assert!(matches!(self.mind.cards[0].want, Want::Event(_)));
        self.keep_shot("permiso");
        let id = self.mind.cards[0].wish.id;
        self.think(mind::Do::No(id));
        self.wait("Siguió sin hacerlo", 30, |ui| !ui.mind.busy);
        assert!(self.mind.chat.last().unwrap().did.is_empty());
        let after = [seen.recv().unwrap(), seen.recv().unwrap()];
        assert!(after[1].contains("said no"));
        let kept =
            |t: &str| crate::agenda::with(|b| !b.search(t, crate::agenda::now(), 9).is_empty());
        assert!(!kept("cena"), "se agregó sin permiso");
        // Una clave que no vale se dice en palabras, y se puede ir a arreglarla.
        self.think(mind::Do::Suggest("¿Hola?".into()));
        self.wait("Clave rechazada", 30, |ui| !ui.mind.busy);
        let turn = self.mind.chat.last().unwrap();
        assert!(turn.fix && turn.error.is_some() && !turn.error.as_ref().unwrap().contains(KEY));
        self.keep_shot("error");
        // Parar corta en el momento, no cuando el servicio termine.
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
        let part = format!(
            "data: {}\n\n",
            json!({"choices": [{"delta": {"content": "Había una vez"}}]})
        );
        let part = format!("{:x}\r\n{part}\r\n", part.len());
        let (url, _slow) = mock::drip(vec![head.into(), part.into()], Duration::from_secs(20));
        let mut c = self.c.clone();
        c.mind.address = url;
        self.save(c);
        self.think(mind::Do::Suggest("Contame un cuento".into()));
        // El segundo trozo tarda: se para mientras piensa.
        self.turn(Duration::from_millis(600), |_| false);
        assert!(self.mind.busy && !self.island.live.is_empty());
        let start = Instant::now();
        self.think(mind::Do::Stop);
        assert!(!self.mind.busy && self.island.live.is_empty());
        println!("Paró en {} ms", start.elapsed().as_millis());
        // El servicio tarda 20 s en seguir: no se lo esperó.
        assert!(start.elapsed().as_secs() < 10);
        // Lo que se le dijo a un servicio no viaja al siguiente si cambia el lugar; borrar vacía todo.
        self.think(mind::Do::New);
        assert!(self.mind.chat.is_empty())
    }
    /// La cuenta de OpenRouter: entra, elige un modelo de la lista, se le terminan los pedidos
    /// gratis y sale sin dejar nada.
    fn check_router(&mut self) {
        use mind::{client::Who, plan, router};
        let key = "sk-or-v1-prueba-que-no-sale";
        let ok = |v: serde_json::Value| mock::reply(200, "application/json", &v.to_string());
        let one = |id: &str, name: &str, price: &str| {
            json!({"id": id, "name": name, "context_length": 128_000,
                "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["text"]},
                "pricing": {"prompt": price, "completion": price}, "supported_parameters": ["tools"]})
        };
        let list = json!({"data": [
            one("acme/caro", "Acme: Caro", "0.000001"),
            one("openrouter/free", "Free Models Router", "0"),
            one("acme/chico:free", "Acme: Chico (free)", "0"),
        ]});
        let daily =
            json!({"error": {"code": 429, "message": "Rate limit exceeded: free-models-per-day"}});
        let (url, seen) = mock::serve(vec![
            ok(json!({"key": key})),
            ok(list),
            ok(
                json!({"data": {"free_model_daily_requests": {"used": 8, "limit": 50, "remaining": 42}}}),
            ),
            said(
                &[json!({"content": "Hola desde un modelo gratis."})],
                "stop",
            ),
            mock::reply(429, "application/json", &daily.to_string()),
        ]);
        plan::point(
            plan::Site::pretend(&url),
            router::browser(|state| format!("code=c1&state={state}")),
        );
        let mut c = self.c.clone();
        (c.mind.on, c.mind.provider) = (false, "claude".into());
        self.save(c);
        self.open(Page::Mind);
        assert!(self.panel.talk.enter && self.panel.talk.lacks.is_some());
        self.action(crate::Action::Mind(mind::Do::Enter(Who::Router)));
        self.keep_shot("openrouter-entrando");
        self.wait("Entró a OpenRouter", 40, |ui| ui.mind.entering.is_none());
        let own = &self.c.mind;
        assert_eq!(
            (own.on, own.provider.as_str(), own.openrouter.as_str()),
            (true, "openrouter", "openrouter/free"),
            "{}",
            self.mind.health.text
        );
        assert_eq!(self.mind.left, Some([42, 50]));
        assert!(self.panel.talk.lacks.is_none());
        let get = || seen.recv().unwrap();
        assert!(get().starts_with("POST /api/v1/auth/keys "));
        let list = get();
        assert!(list.starts_with("GET /api/v1/models ") && list.contains(key));
        assert!(get().starts_with("GET /api/v1/key "));
        self.action(crate::Action::Settings(section::LINKS));
        self.keep_shot("openrouter-conectado");
        // La lista ya está: abrirla no pide nada, y se elige el segundo de los gratis.
        self.action(crate::Action::Pick(crate::panel::Pick::Model));
        assert!(self.mind_shelf_idle());
        self.keep_shot("openrouter-modelos");
        let to = crate::Action::Picked("acme/chico:free".into());
        assert!(self.panel.hits.iter().any(|h| h.1 == to));
        self.action(to);
        assert_eq!(self.c.mind.openrouter, "acme/chico:free");
        self.open(Page::Mind);
        assert_eq!(self.panel.talk.model, "Acme: Chico (free)");
        let ask = |ui: &mut Ui, text: &str| {
            ui.think(mind::Do::Suggest(text.into()));
            ui.wait("Contestó OpenRouter", 30, |ui| !ui.mind.busy);
            ui.mind.chat.last().unwrap().clone()
        };
        let turn = ask(self, "Hola");
        assert_eq!(
            (turn.answer.as_str(), turn.error),
            ("Hola desde un modelo gratis.", None)
        );
        let sent = get();
        assert!(
            sent.starts_with("POST /api/v1/chat/completions ") && sent.contains("acme/chico:free")
        );
        let turn = ask(self, "Otra");
        assert!(turn.error.is_some_and(|e| e.contains("1000")) && !turn.fix);
        self.keep_shot("openrouter-sin-pedidos");
        self.think(mind::Do::Leave);
        assert!(crate::vault::get("openrouter").is_none());
        self.wait("Se ve desconectado", 30, |ui| ui.panel.talk.lacks.is_some());
        let mut found = vec![];
        holding(paths::root(), key, &mut found);
        assert!(found.is_empty(), "la clave quedó en {found:?}");
        self.think(mind::Do::New)
    }
    /// La cuenta de ChatGPT: entra, usa el plan, renueva la sesión, se le termina y sale.
    fn check_plan(&mut self) {
        use mind::plan::{self, fake};
        let line = |v: serde_json::Value| format!("data: {v}\n\n");
        let stream = |items: &[serde_json::Value], text: &str| {
            let more = json!({"type": "response.output_text.delta", "delta": text});
            let items = items
                .iter()
                .map(|i| line(json!({"type": "response.output_item.done", "item": i})));
            let end = line(json!({"type": "response.completed", "response": {}}));
            let all = line(more) + &items.collect::<String>() + &end;
            mock::reply(200, "text/event-stream", &all)
        };
        let think = json!({"type": "reasoning", "id": "rs_1", "encrypted_content": "cifrado"});
        let timer = json!({"type": "function_call", "call_id": "c1", "name": "set_timer",
            "namespace": "veil", "arguments": "{\"minutes\": 25}"});
        let bad = |status, code: &str| {
            let body = json!({"error": {"code": code, "message": "no"}});
            mock::reply(status, "application/json", &body.to_string())
        };
        let (url, tell, seen) = fake::enters(vec![
            fake::ok(json!({"models": [
                {"slug": "oculto", "visibility": "hide"},
                {"slug": "gpt-uno", "display_name": "GPT Uno", "visibility": "list"},
                {"slug": "gpt-dos", "display_name": "GPT Dos", "visibility": "list"},
            ]})),
            stream(&[think, timer], ""),
            stream(&[], "Listo, 25 minutos."),
            bad(401, "token_expired"),
            fake::grant("permiso-2", "renovar-2", "", ""),
            stream(&[], "Hola de nuevo."),
            bad(429, "subscription_sharing_usage_limit_exceeded"),
            fake::ok(json!({})),
        ]);
        plan::point(plan::Site::pretend(&url), fake::accepts(tell));
        let mut c = self.c.clone();
        (c.mind.on, c.mind.provider) = (false, "claude".into());
        self.save(c);
        self.open(Page::Mind);
        assert!(self.panel.talk.enter && self.panel.talk.lacks.is_some());
        let plan = mind::client::Who::Plan;
        self.action(crate::Action::Mind(mind::Do::Enter(plan)));
        assert!(self.mind.entering == Some(plan) && self.panel.talk.entering == Some(plan));
        self.keep_shot("chatgpt-entrando");
        self.wait("Entró a ChatGPT", 40, |ui| ui.mind.entering.is_none());
        let own = &self.c.mind;
        assert_eq!(
            (own.on, own.provider.as_str(), own.chatgpt.as_str()),
            (true, "chatgpt", "gpt-uno"),
            "{}",
            self.mind.health.text
        );
        assert!(self.panel.talk.lacks.is_none() && self.panel.talk.plan);
        let get = || seen.recv().unwrap();
        assert!(get().starts_with("POST /api/accounts/oauth/token "));
        assert!(get().starts_with("GET /.well-known/jwks.json "));
        let list = get();
        assert!(list.starts_with("GET /v1/models ") && list.contains("Bearer permiso-1"));
        self.action(crate::Action::Settings(section::LINKS));
        assert_eq!(self.panel.web.account.as_deref(), Some("vera@example.com"));
        assert!(self.panel.web.fresh);
        self.keep_shot("chatgpt-conectado");
        self.open(Page::Mind);
        let ask = |ui: &mut Ui, text: &str| {
            ui.think(mind::Do::Suggest(text.into()));
            ui.wait("Contestó con el plan", 30, |ui| !ui.mind.busy);
            ui.mind.chat.last().unwrap().clone()
        };
        let turn = ask(self, "Poné 25 minutos");
        assert_eq!(
            (turn.answer.as_str(), turn.did.len()),
            ("Listo, 25 minutos.", 1),
            "{:?}",
            turn.error
        );
        self.short(crate::short::Do::Stop);
        let (one, two) = (get(), get());
        assert!(one.starts_with("POST /v1/responses ") && one.contains("\"namespace\""));
        assert!(two.contains("function_call_output") && two.contains("cifrado"));
        // El permiso dejó de valer antes de tiempo: se renueva solo y la pregunta sale igual.
        let turn = ask(self, "Hola");
        assert_eq!((turn.answer.as_str(), turn.error), ("Hola de nuevo.", None));
        assert!(get().contains("Bearer permiso-1") && get().contains("renovar-1"));
        assert!(get().contains("Bearer permiso-2"));
        self.keep_shot("chatgpt-conversacion");
        let turn = ask(self, "Una más");
        assert!(turn.spent && !turn.fix && turn.error.is_some());
        self.keep_shot("chatgpt-gastado");
        self.think(mind::Do::Leave);
        self.wait("Salió de ChatGPT", 30, |_| plan::account().is_none());
        let _ = get();
        assert!(get().contains("renovar-2"), "no avisó que salió");
        self.wait("Se ve desconectado", 30, |ui| ui.panel.talk.lacks.is_some());
        let mut found = vec![];
        for part in ["permiso-", "renovar-", "vera@example.com"] {
            holding(paths::root(), part, &mut found)
        }
        assert!(found.is_empty(), "la sesión quedó en {found:?}");
        self.think(mind::Do::New)
    }
    fn check_flows(&mut self) {
        let json = |v: serde_json::Value| mock::reply(200, "application/json", &v.to_string());
        let (url, seen) = mock::serve(vec![json(json!({"message": "Luces apagadas"}))]);
        self.hook(hooks::Do::New);
        let mut c = self.c.clone();
        c.hooks.list[0].url = format!("{url}/webhook/luces");
        c.hooks.list[0].name = "Luces".into();
        let (id, own) = (c.hooks.list[0].id.clone(), c.hooks.list[0].vault());
        self.save(c);
        self.keep_key(&own, KEY);
        // Como la corre la isla.
        let run = self.automations().remove(0);
        assert_eq!(
            (run.name.as_str(), run.running, run.last.mood),
            ("Luces", false, Mood::Idle)
        );
        assert_eq!(run.act, crate::Action::Hook(hooks::Do::Run(id)));
        self.action(run.act);
        assert!(self.automations()[0].running);
        self.wait("Automatización corrida", 30, |ui| {
            let now = ui.automations().remove(0);
            !now.running && now.last.mood == Mood::Good
        });
        let got = seen.recv().unwrap();
        assert!(got.starts_with("POST /webhook/luces ") && got.contains(KEY));
        assert_eq!(self.hooks.results[0].1.text, "Luces apagadas");
        self.keep_shot("automatizacion");
        let (url, _seen) = mock::serve(vec![
            json(json!({"data": [{"id": "1", "name": "Copia", "active": true}]})),
            json(
                json!({"data": [{"id": "9", "workflowId": "1", "status": "success", "stoppedAt": "2026-12-30T05:10:09.000Z"}]}),
            ),
            json(json!({"data": []})),
        ]);
        self.keep_key("n8n", KEY);
        let mut c = self.c.clone();
        c.hooks.flows = true;
        c.hooks.flows_at = url;
        self.save(c);
        self.wait("n8n conectado", 30, |ui| ui.hooks.flows.mood == Mood::Good);
        assert_eq!(self.hooks.seen.runs.len(), 1);
        let lines = "{\"id\":\"a\",\"time\":1,\"event\":\"open\"}\n{\"id\":\"b\",\"time\":2,\"event\":\"message\",\"title\":\"Timbre\",\"message\":\"Llegó alguien\"}\n";
        let head = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
        let part = format!("{:x}\r\n{lines}\r\n", lines.len());
        let (url, _open) = mock::drip(
            vec![format!("{head}{part}").into()],
            Duration::from_secs(30),
        );
        let mut c = self.c.clone();
        c.hooks.topics = true;
        c.hooks.topics_at = url;
        c.hooks.topic = "casa".into();
        self.save(c);
        self.wait("ntfy conectado", 30, |ui| ui.hooks.topic.mood == Mood::Good);
        self.action(crate::Action::Settings(section::LINKS));
        self.keep_shot("conectado");
        // Quitarla se lleva su clave.
        self.hook(hooks::Do::Drop(0));
        assert!(!vault::has(&own))
    }
}
