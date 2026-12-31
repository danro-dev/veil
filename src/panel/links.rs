//! Personalización → Conexiones: el asistente y las automatizaciones, cómo anda cada una y qué sale
//! del equipo.
use super::{
    settings::{Kind, Row, TOP},
    *,
};
use crate::{
    hooks::{
        flow,
        post::{glyph, ICONS},
        recipe::Recipe,
        Do, Health, Mood,
    },
    mind::{
        client::{Model, Who},
        Do as Ask,
    },
    net,
};

/// Lo que se escribe a mano en esta sección. Una clave no está acá: esa no se puede volver a leer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Model,
    Address,
    Ollama,
    Port,
    Flows,
    Server,
    Topic,
    Name(usize),
    Url(usize),
    Body(usize),
    Header(usize),
}
/// Lo que se sabe de cada conexión mientras la sección está a la vista.
#[derive(Default)]
pub struct Web {
    /// Las claves guardadas, por su nombre, y cómo terminan.
    pub keys: Vec<(String, String)>,
    pub mind: Health,
    pub models: Vec<Model>,
    /// La cuenta de ChatGPT conectada: su correo.
    pub account: Option<String>,
    /// Hubo una, pero OpenAI terminó la sesión.
    pub ended: bool,
    /// Se espera que entre en el navegador.
    pub entering: bool,
    /// Hablarle: cómo va, si ya está el reconocedor, la voz elegida y cuántas hay en ese idioma.
    pub voice: crate::voice::Show,
    pub heard: bool,
    pub tone: Option<String>,
    pub tones: usize,
    /// Todavía no leyó que usa su plan.
    pub fresh: bool,
    pub mail: Health,
    pub last: Option<(String, u32)>,
    pub flows: Health,
    pub seen: flow::Seen,
    pub topic: Health,
    pub results: Vec<(String, Health)>,
}
impl Web {
    pub fn key(&self, name: &str) -> Option<&str> {
        let found = self.keys.iter().find(|k| k.0 == name)?;
        Some(&found.1)
    }
}
fn address(text: &str) -> Result<String, &'static str> {
    match net::check(text) {
        _ if text.is_empty() => Ok(String::new()),
        Ok(_) => Ok(text.into()),
        Err(net::Error::Open) => Err(tr!(
            "Esa dirección no es segura: tiene que empezar con https"
        )),
        Err(_) => Err(tr!("Escribí la dirección entera, como https://ejemplo.com")),
    }
}
impl Slot {
    pub fn read(self, c: &Config) -> String {
        let flow = |i: usize, f: fn(&crate::hooks::Flow) -> &String| {
            c.hooks
                .list
                .get(i)
                .map(|v| f(v).clone())
                .unwrap_or_default()
        };
        match self {
            Self::Model => c.mind.model().into(),
            Self::Address => c.mind.address.clone(),
            Self::Ollama => c.mind.ollama_at.clone(),
            Self::Port => c.hooks.port.to_string(),
            Self::Flows => c.hooks.flows_at.clone(),
            Self::Server => c.hooks.topics_at.clone(),
            Self::Topic => c.hooks.topic.clone(),
            Self::Name(i) => flow(i, |f| &f.name),
            Self::Url(i) => flow(i, |f| &f.url),
            Self::Body(i) => flow(i, |f| &f.body),
            Self::Header(i) => flow(i, |f| &f.header),
        }
    }
    pub fn write(self, text: &str, c: &mut Config) -> Result<(), &'static str> {
        let text = text.trim();
        let usual = crate::hooks::Hooks::default();
        match self {
            Self::Model => c.mind.choose(text),
            Self::Address => c.mind.address = address(text)?,
            Self::Ollama => {
                c.mind.ollama_at = if text.is_empty() {
                    crate::mind::Mind::default().ollama_at
                } else {
                    address(text)?
                }
            }
            Self::Port => {
                let port = text.parse().ok().filter(|p| *p >= 1024);
                c.hooks.port = port.ok_or(tr!("Escribí un número entre 1024 y 65535"))?
            }
            Self::Flows => c.hooks.flows_at = address(text)?,
            Self::Server => {
                c.hooks.topics_at = if text.is_empty() {
                    usual.topics_at
                } else {
                    address(text)?
                }
            }
            Self::Topic => {
                if !text.is_empty() && !crate::hooks::ntfy::topic(text) {
                    return Err(tr!("Un tema lleva solo letras sin tilde, números, - y _"));
                }
                c.hooks.topic = text.into()
            }
            Self::Name(i) | Self::Url(i) | Self::Body(i) | Self::Header(i) => {
                let Some(old) = c.hooks.list.get(i) else {
                    return Ok(());
                };
                let mut f = old.clone();
                match self {
                    Self::Name(_) if text.is_empty() => {}
                    Self::Name(_) => f.name = text.chars().take(40).collect(),
                    Self::Url(_) => f.url = address(text)?,
                    Self::Body(_) => f.body = text.into(),
                    _ if text.is_empty() => f.header = "Authorization".into(),
                    _ => f.header = text.into(),
                }
                if !f.valid() {
                    return Err(tr!("Una cabecera lleva solo letras sin tilde, números y -"));
                }
                c.hooks.list[i] = f
            }
        }
        Ok(())
    }
    /// Letras que entran.
    pub fn most(self) -> usize {
        match self {
            Self::Body(_) => 2000,
            Self::Address | Self::Ollama | Self::Flows | Self::Server | Self::Url(_) => 1000,
            Self::Model => 200,
            Self::Topic => 64,
            Self::Port => 5,
            Self::Name(_) => 40,
            Self::Header(_) => 60,
        }
    }
    /// Qué se ve cuando está vacío.
    pub fn hint(self) -> Option<&'static str> {
        Some(match self {
            Self::Address => "https://openrouter.ai/api/v1",
            Self::Flows => crate::lang::pick("https://n8n.ejemplo.com", "https://n8n.example.com"),
            Self::Url(_) => "https://…/webhook/…",
            Self::Body(_) => "{ }",
            _ => return None,
        })
    }
}
fn label(icon: &str) -> &'static str {
    match icon {
        "bolt" => tr!("Rayo"),
        "bell" => tr!("Campana"),
        "check" => tr!("Tilde"),
        "warning" => tr!("Advertencia"),
        "error" => "Error",
        "info" => tr!("Información"),
        "code" => tr!("Código"),
        "mail" => tr!("Sobre"),
        "home" => tr!("Casa"),
        "light" => tr!("Lámpara"),
        "sync" => tr!("Vueltas"),
        "download" => tr!("Flecha abajo"),
        "calendar" => tr!("Calendario"),
        "music" => tr!("Música"),
        "star" => tr!("Estrella"),
        _ => tr!("Nube"),
    }
}
fn key(label: &str, name: &str) -> Row {
    Row::new(label, "", Kind::Input(Field::Key(name.into())))
}
fn write(label: &str, slot: Slot) -> Row {
    Row::new(label, "", Kind::Input(Field::Link(slot)))
}
impl Panel {
    fn state(&self, h: &Health, idle: &str) -> Row {
        let mut h = h.clone();
        if h.mood == Mood::Idle {
            h.text = idle.into()
        }
        if let Some(at) = h.at {
            h.text = format!("{} · {}", h.text, crate::ambient::clock(at))
        }
        Row::new(&h.text, "", Kind::State(h.mood))
    }
    /// La clave guardada se puede borrar sin escribir otra.
    fn stored(&self, name: &str, whose: &str) -> Option<Row> {
        let hint = self.web.key(name)?;
        let label = if whose.is_empty() {
            say!("Clave guardada: {hint}", "Saved key: {hint}")
        } else {
            say!(
                "Clave guardada ({whose}): {hint}",
                "Saved key ({whose}): {hint}"
            )
        };
        let go = Action::Hook(Do::Forget(name.into()));
        Some(Row::button(&label, tr!("Borrar clave"), go))
    }
    pub(super) fn link_rows(&self, c: &Config) -> Vec<Row> {
        let mut rows = self.mind_rows(c);
        rows.extend(self.mail_rows(c));
        rows.extend(self.flow_list(c));
        rows.extend(self.n8n_rows(c));
        rows.extend(self.ntfy_rows(c));
        rows
    }
    fn mind_rows(&self, c: &Config) -> Vec<Row> {
        let who = c.mind.who();
        let list = Who::ALL.map(|(id, w)| {
            let name = match w {
                Who::Other => tr!("Otro"),
                Who::Ollama => "Ollama",
                w => w.name(),
            };
            (name, Action::Set("mind.provider", id), w == who)
        });
        let mut service = Row::new(
            tr!("Servicio"),
            "mind.provider",
            Kind::Choice(list.to_vec()),
        );
        service.keys.extend(["mind.address", "mind.ollama_at"]);
        let mut rows = vec![
            Row::title(tr!("Asistente")),
            Row::toggle(Toggle::Mind, c).words(tr!(
                "ia inteligencia artificial claude openai chat gpt ollama"
            )),
            service.words(tr!(
                "ia inteligencia artificial claude openai chat gpt ollama"
            )),
        ];
        match who {
            Who::Other => rows.push(write(tr!("Dirección del servicio"), Slot::Address)),
            Who::Ollama => rows.push(write(tr!("Dirección de Ollama"), Slot::Ollama)),
            _ => {}
        }
        if who == Who::Plan {
            rows.extend(self.plan_rows())
        } else if who != Who::Ollama {
            rows.push(key(tr!("Tu clave de API"), who.id()));
            rows.extend(self.stored(who.id(), who.name()))
        }
        // Sin una cuenta no hay modelos que elegir ni nada que probar.
        let bare = who == Who::Plan && self.web.account.is_none();
        let mut model = write(tr!("Modelo"), Slot::Model);
        model.keys = vec![
            "mind.claude",
            "mind.chatgpt",
            "mind.openai",
            "mind.compatible",
            "mind.ollama",
        ];
        if !bare {
            rows.push(model);
            rows.push(Row::pair(
                tr!("Comprobar"),
                (tr!("Probar"), Action::Mind(Ask::Probe)),
                (tr!("Ver los modelos…"), Action::Mind(Ask::Models)),
            ))
        }
        if !bare || self.web.mind.mood != Mood::Idle {
            rows.push(self.state(&self.web.mind, tr!("Todavía no se probó")))
        }
        rows.push(Row::toggle(Toggle::MindTools, c));
        if c.mind.tools {
            rows.push(Row::toggle(Toggle::MindWeb, c));
            rows.push(Row::toggle(Toggle::MindMachine, c));
            rows.push(Row::toggle(Toggle::MindNotes, c));
            rows.push(Row::toggle(Toggle::MindAgenda, c))
        }
        let mut note = match who {
            Who::Ollama if !c.mind.away() => {
                tr!("El modelo corre en tu equipo: lo que preguntes no sale de acá. Un modelo de Ollama en la nube sí manda lo tuyo a internet.").to_owned()
            }
            Who::Plan => {
                tr!("Solo cuando preguntás, viajan a OpenAI tu pregunta, esa conversación y el texto que sumes. No se cobra aparte: gasta del uso que incluye tu plan, el mismo que usás en ChatGPT.").to_owned()
            }
            _ if !c.mind.away() => {
                tr!("Ese servicio está en tu equipo. Lo que haga después con lo que recibe depende de él.").to_owned()
            }
            _ => {
                let at = c.mind.place();
                say!(
                    "Solo cuando preguntás, viajan a {at} tu pregunta, esa conversación y el texto que sumes. Lo cobra el servicio en tu cuenta.",
                    "Only when you ask, your question, that conversation and any text you add go to {at}. The service bills your account."
                )
            }
        };
        if who == Who::Claude && c.mind.claude == "claude-opus-5-6" {
            note += &format!(
                " {}",
                tr!("Anthropic guarda 30 días lo que recibe este modelo.")
            )
        }
        if c.mind.tools {
            note += &format!(" {}", tr!("Para poder actuar, también recibe la hora, cómo se ve VEIL y los nombres de tus temas, fondos y automatizaciones."));
            note += &format!(" {}", match who {
                Who::Plan => tr!("Lo que busque en internet lo busca ChatGPT, con tu plan."),
                w if w.seeks() => tr!("Lo que busque en internet lo busca el servicio, que cobra aparte cada búsqueda."),
                _ => tr!("Tu servicio no busca en internet: lo que busque se le pregunta a Wikipedia."),
            })
        }
        let lines = note.chars().count().div_ceil(96) as i32;
        rows.push(Row::note(&note, lines));
        let side = [
            (tr!("Izquierda"), "left"),
            (tr!("Derecha"), "right"),
            (tr!("En el medio"), "center"),
        ];
        let side = side.map(|(n, id)| (n, Action::Set("mind.side", id), c.mind.side == id));
        rows.push(
            Row::new(
                tr!("Dónde se abre"),
                "mind.side",
                Kind::Choice(side.to_vec()),
            )
            .words(tr!("panel lateral costado barra")),
        );
        let why = tr!("Solo a un costado");
        rows.push(Row::toggle(Toggle::MindPin, c).unless(c.mind.side == "center", why));
        rows.extend(self.voice_rows(c));
        rows
    }
    /// Hablarle: el reconocedor, el idioma, si contesta en voz y con cuál.
    fn voice_rows(&self, c: &Config) -> Vec<Row> {
        use crate::voice::{pack, Do as Voice};
        let act = |what| Action::Mind(Ask::Voice(what));
        let web = &self.web;
        let words = tr!("hablar voz micrófono dictar escuchar tinyasr");
        let name = tr!("Reconocedor de voz");
        let size = |n: u64| n / 1_000_000;
        let own = match web.voice.getting {
            Some(part) => {
                let n = (part * 100.) as i32;
                let label = say!(
                    "Bajando el reconocedor · {n} %",
                    "Downloading the recognizer · {n}%"
                );
                Row::button(&label, tr!("Cancelar"), act(Voice::Quit))
            }
            None if web.heard => {
                let label = format!("{name} · {} MB", size(pack::ROOM));
                Row::button(&label, tr!("Borrar"), act(Voice::Forget))
            }
            None => {
                let n = size(pack::BYTES);
                let text = say!("Bajar ({n} MB)", "Download ({n} MB)");
                Row::button(name, &text, act(Voice::Get))
            }
        };
        let mut rows = vec![Row::title(tr!("Hablarle al asistente")), own.words(words)];
        if let Some(why) = &web.voice.fault {
            rows.push(Row::new(why, "", Kind::State(Mood::Bad)))
        }
        let now = c.mind.hear.as_str();
        let tongues = [
            ("Auto", "auto"),
            ("English", "en"),
            ("Español", "es"),
            ("Italiano", "it"),
            ("Português", "pt"),
        ];
        let tongues = tongues.map(|(n, id)| (n, Action::Set("mind.hear", id), now == id));
        rows.push(Row::new(
            tr!("Idioma en que le hablás"),
            "mind.hear",
            Kind::Choice(tongues.to_vec()),
        ));
        rows.push(Row::new(
            tr!("Atajo para hablarle"),
            "",
            Kind::Key(crate::hotkey::SPEAK),
        ));
        rows.push(Row::toggle(Toggle::MindSpeak, c));
        let why = tr!("Con las respuestas en voz");
        rows.push(Row::toggle(Toggle::MindTalk, c).unless(!c.mind.speak, why));
        rows.push(
            match &web.tone {
                Some(tone) => {
                    let label = say!("Voz · {tone}", "Voice · {tone}");
                    let hear = (tr!("Escuchar"), act(Voice::Try));
                    if web.tones > 1 {
                        Row::pair(&label, (tr!("Otra voz"), act(Voice::Next)), hear)
                    } else {
                        Row::button(&label, hear.0, hear.1)
                    }
                }
                None => {
                    let label = tr!("Windows no tiene una voz en ese idioma");
                    Row::button(label, tr!("Agregar en Windows"), act(Voice::Tones))
                }
            }
            .with("mind.tone"),
        );
        let note = tr!("Lo que decís se entiende en este equipo: ningún audio sale ni se guarda. Al asistente le llega el texto. El micrófono se abre con su botón o con el atajo, y mientras escucha se ve en pantalla.");
        rows.push(Row::note(note, note.chars().count().div_ceil(96) as i32));
        rows
    }
    /// La cuenta de ChatGPT: entrar, salir y cuánto queda del plan. No hay clave que mostrar.
    fn plan_rows(&self) -> Vec<Row> {
        let web = &self.web;
        let words = tr!("cuenta plan suscripción iniciar sesión login plus pro codex");
        if web.entering {
            let label = tr!("Terminá de entrar en el navegador");
            return vec![Row::button(label, tr!("Cancelar"), Action::Mind(Ask::Quit)).words(words)];
        }
        let Some(mail) = &web.account else {
            let label = if web.ended {
                tr!("La sesión de ChatGPT terminó")
            } else {
                tr!("Usá tu plan de ChatGPT, sin una clave")
            };
            let enter = tr!("Continuar con ChatGPT");
            return vec![Row::button(label, enter, Action::Mind(Ask::Enter)).words(words)];
        };
        let label = if mail.is_empty() {
            tr!("Cuenta conectada").into()
        } else {
            say!("Conectado como {mail}", "Connected as {mail}")
        };
        let usage = (tr!("Ver uso"), Action::Mind(Ask::Usage));
        vec![
            Row::button(&label, tr!("Desconectar"), Action::Mind(Ask::Leave)).words(words),
            // La primera vez se avisa; después queda a la vista.
            if web.fresh {
                let text = tr!("Ahora VEIL usa tu plan de ChatGPT");
                Row::pair(text, (tr!("Entendido"), Action::Mind(Ask::Told)), usage)
            } else {
                Row::button(tr!("Usando tu plan de ChatGPT"), usage.0, usage.1)
            },
        ]
    }
    fn mail_rows(&self, c: &Config) -> Vec<Row> {
        let off = !c.hooks.on;
        let why = tr!("Está apagado");
        let mut port = write(tr!("Puerto"), Slot::Port).words(tr!("servidor local"));
        port.keys = vec!["hooks.port"];
        let copy = |r| Action::Hook(Do::Copy(r));
        let recipes = Recipe::ALL.map(|r| (r.name().to_owned(), copy(r), false));
        let mut rows = vec![
            Row::title(tr!("Avisos de otros programas")),
            Row::toggle(Toggle::Hooks, c)
                .words(tr!("claude code codex n8n script webhook recibir")),
            self.state(&self.web.mail, tr!("Apagado: no hay nada escuchando")),
        ];
        if let Some((from, at)) = &self.web.last {
            let at = crate::ambient::clock(*at);
            rows.push(Row::note(
                &say!("Último aviso: {from}, {at}", "Last alert: {from}, {at}"),
                1,
            ))
        }
        rows.extend([
            port,
            Row::pair(
                tr!("Ficha secreta"),
                (tr!("Copiar para PowerShell"), copy(Recipe::Token)),
                (tr!("Hacer otra"), Action::Hook(Do::Renew)),
            )
            .unless(off, why),
            Row::new(tr!("Copiar la receta para"), "", Kind::Names(recipes.to_vec()))
                .words(tr!("claude code codex n8n script webhook recibir")),
            Row::button(tr!("Aviso de prueba"), tr!("Mandar uno"), Action::Hook(Do::Try))
                .unless(off, why),
            Row::note(
                tr!("Un programa de este equipo puede mostrar un aviso en la isla. Solo entra con la ficha, nunca desde otra máquina ni desde una página web, y VEIL no ejecuta nada de lo que recibe."),
                2,
            ),
        ]);
        rows
    }
    fn flow_list(&self, c: &Config) -> Vec<Row> {
        let mut rows = vec![Row::title(tr!("Automatizaciones")).with("hooks.list")];
        for (i, f) in c.hooks.list.iter().enumerate() {
            let kind = Kind::Pair(
                tr!("Correr").into(),
                Action::Hook(Do::Run(f.id.clone())),
                tr!("Editar").into(),
                Action::Hook(Do::Edit(i)),
            );
            rows.push(Row::new(&f.name, "", kind).words(tr!("webhook automatización")));
            if let Some((_, h)) = self.web.results.iter().find(|r| r.0 == f.id) {
                rows.push(self.state(h, ""))
            }
        }
        rows.push(
            Row::button(
                tr!("Otra automatización"),
                tr!("Agregar"),
                Action::Hook(Do::New),
            )
            .words(tr!("webhook make zapier home assistant n8n")),
        );
        rows.push(Row::note(
            tr!("Una dirección de n8n, Make, Zapier o Home Assistant que VEIL llama cuando se lo pedís: desde la isla, el buscador, un atajo, un menú, el dock o una regla."),
            2,
        ));
        rows
    }
    fn n8n_rows(&self, c: &Config) -> Vec<Row> {
        let mut rows = vec![
            Row::title("n8n"),
            Row::toggle(Toggle::Flows, c).words(tr!("flujos ejecuciones fallas")),
            write(tr!("Dirección de tu n8n"), Slot::Flows).with("hooks.flows_at"),
            key(tr!("Clave de API de n8n"), "n8n"),
        ];
        rows.extend(self.stored("n8n", "n8n"));
        rows.push(
            Row::button(
                tr!("Probar n8n"),
                tr!("Mirar ahora"),
                Action::Hook(Do::Look),
            )
            .unless(!c.hooks.flows, tr!("Está apagado")),
        );
        rows.push(self.state(&self.web.flows, tr!("Apagado: no se conecta")));
        for p in self.web.seen.runs.iter().take(5) {
            let mood = match p.status.as_str() {
                "success" => Mood::Good,
                "error" | "crashed" => Mood::Bad,
                _ => Mood::Busy,
            };
            let how = match p.status.as_str() {
                "success" => tr!("bien"),
                "error" | "crashed" => tr!("falló"),
                "canceled" => tr!("cancelada"),
                "waiting" => tr!("esperando"),
                _ => tr!("en curso"),
            };
            let when =
                p.at.map(|t| format!(" · {}", crate::notices::ago(crate::ambient::unix() - t)))
                    .unwrap_or_default();
            let text = format!("{}: {how}{when}", p.flow);
            rows.push(Row::new(&text, "", Kind::State(mood)))
        }
        rows.push(Row::note(
            tr!("Cada dos minutos le pregunta a tu n8n qué flujos están activos y si alguna ejecución falló, y te avisa. Solo lee: no cambia ni corre nada."),
            2,
        ));
        rows
    }
    fn ntfy_rows(&self, c: &Config) -> Vec<Row> {
        let mut rows = vec![
            Row::title("ntfy"),
            Row::toggle(Toggle::Topics, c).words(tr!("celular teléfono avisos suscripción")),
            write(tr!("Servidor"), Slot::Server).with("hooks.topics_at"),
            write(tr!("Tema"), Slot::Topic).with("hooks.topic"),
            key(tr!("Clave, si el tema la pide"), "ntfy"),
        ];
        rows.extend(self.stored("ntfy", "ntfy"));
        rows.push(
            Row::button(
                tr!("Probar ntfy"),
                tr!("Conectar de nuevo"),
                Action::Hook(Do::Topic),
            )
            .unless(!c.hooks.topics, tr!("Está apagado")),
        );
        rows.push(self.state(&self.web.topic, tr!("Apagado: no se conecta")));
        rows.push(Row::note(
            tr!("Deja una conexión abierta con ese servidor y muestra lo que llegue al tema. En ntfy.sh cualquiera que sepa el nombre puede leerlo y escribirle: elegí uno difícil de adivinar."),
            2,
        ));
        rows
    }
    pub(super) fn flow_rows(&self, i: usize, c: &Config) -> Vec<Row> {
        let Some(f) = c.hooks.list.get(i) else {
            return vec![];
        };
        let method = |id| Action::Hook(Do::Method(i, id));
        let get = f.method == "get";
        let mut rows = vec![
            write(tr!("Nombre"), Slot::Name(i)),
            Row::new(tr!("Icono"), "", Kind::Glyphs(i)),
            write(tr!("Dirección del webhook"), Slot::Url(i)),
            Row::new(
                tr!("Cómo la llama"),
                "",
                Kind::Choice(vec![
                    ("POST", method("post"), !get),
                    ("GET", method("get"), get),
                ]),
            ),
        ];
        if !get {
            rows.push(write(tr!("Qué manda, si hace falta"), Slot::Body(i)))
        }
        rows.push(key(tr!("Clave, si la pide"), &f.vault()));
        // En su página no hay otra con la que confundirla.
        rows.extend(self.stored(&f.vault(), ""));
        if self.web.key(&f.vault()).is_some() {
            rows.push(write(tr!("En qué cabecera va"), Slot::Header(i)))
        }
        rows.push(Row::button(
            tr!("Probar"),
            tr!("Correr ahora"),
            Action::Hook(Do::Run(f.id.clone())),
        ));
        if let Some((_, h)) = self.web.results.iter().find(|r| r.0 == f.id) {
            rows.push(self.state(h, ""))
        }
        rows.push(Row::note(
            tr!("La dirección queda en config.toml y la clave en el almacén de Windows. Se manda lo que está escrito acá y nada más."),
            2,
        ));
        rows.push(Row::button(
            tr!("Ya no la quiero"),
            tr!("Quitar automatización"),
            Action::Hook(Do::Drop(i)),
        ));
        rows
    }
    pub(super) fn model_choices(&self) -> Vec<(String, String, &'static str)> {
        let all = self.web.models.iter();
        all.map(|m| {
            let detail = if m.away { tr!("Corre en la nube") } else { "" };
            (m.id.clone(), m.name.clone(), detail)
        })
        .collect()
    }
}
impl Painter<'_> {
    pub(super) fn flow(&mut self, i: usize, unit: i32, c: &Config) {
        let name = c.hooks.list.get(i).map(|f| f.name.clone());
        self.heading(&name.unwrap_or(tr!("Esa automatización ya no está").into()));
        let rows = self.p.flow_rows(i, c);
        self.rows_list(rows, TOP + 42, unit, c)
    }
    pub(super) fn glyphs(&mut self, y: i32, i: usize, now: &str) {
        for (n, (id, _)) in ICONS.into_iter().enumerate() {
            let (col, row) = ((n % 8) as i32, (n / 8) as i32);
            let area = [
                super::settings::CONTROL + col * 45,
                y + 3 + row * 40,
                40,
                36,
            ];
            let name = say!("Icono: {}", "Icon: {}", label(id));
            let act = Action::Hook(Do::Icon(i, id));
            self.icon(area, glyph(id), &name, act, id == now);
            self.option(true, id == now)
        }
    }
    /// Cómo anda una conexión: un punto de color y lo que pasó, en palabras.
    pub(super) fn health(&self, mood: Mood, text: &str, [x, y, w, h]: Area, lines: i32) {
        let (b, t) = (self.b, self.t);
        let col = match mood {
            Mood::Good => t.accent,
            Mood::Bad => t.alert,
            _ => t.muted,
        };
        let mid = y + if lines > 1 { 15 } else { h / 2 };
        if mood == Mood::Idle || mood == Mood::Busy {
            b.stroke([x + 1, mid - 4, 8, 8], 4, 1.5, col)
        } else {
            b.rect(x, mid - 5, 10, 10, 5, col)
        }
        // El color no es lo único que lo dice: el texto alcanza solo.
        let tone = if mood == Mood::Idle { t.muted } else { t.fg };
        if lines > 1 {
            b.paragraph(text, [x + 20, y + 5, w - 20, h - 5], lines, 13, tone)
        } else {
            b.text(text, [x + 20, y, w - 20, h], 13, tone, false, false)
        }
    }
}
/// Renglones que ocupa el estado de una conexión.
pub(super) fn state_lines(text: &str) -> i32 {
    text.chars().count().div_ceil(92).clamp(1, 3) as i32
}
impl Panel {
    /// La cuenta de ChatGPT sin conectar, entrando y recién conectada.
    #[cfg(debug_assertions)]
    pub fn show_plan(&mut self, c: &mut Config, case: usize) {
        c.mind.provider = Who::Plan.id().into();
        c.mind.chatgpt = if case == 2 { "gpt-6.2-sol" } else { "" }.into();
        let web = &mut self.web;
        web.entering = case == 1;
        web.models.clear();
        web.mind = match case {
            0 => Health::default(),
            1 => Health::busy(tr!("Esperando a OpenAI…")),
            _ => Health::good(say!(
                "Conectado · {n} modelos disponibles",
                "Connected · {n} models available",
                n = 5
            )),
        };
        if case < 2 {
            web.account = None
        }
    }
    /// Datos inventados para dibujar la sección sin conectarse a nada.
    #[cfg(debug_assertions)]
    pub fn show_links(&mut self, c: &mut Config, bad: bool) {
        let at = Some(14 * 60 + 32);
        let state = |mood, text: &str| Health {
            mood,
            text: text.into(),
            at,
        };
        let es = crate::lang::spanish();
        let pick = |a: &'static str, b: &'static str| if es { a } else { b };
        c.mind.on = true;
        c.hooks.on = true;
        c.hooks.flows = true;
        c.hooks.flows_at = pick("https://n8n.ejemplo.com", "https://n8n.example.com").into();
        c.hooks.topics = true;
        c.hooks.topic = pick("mi-tema-secreto", "my-secret-topic").into();
        c.hooks.list = [
            (pick("Luces del estudio", "Studio lights"), "light"),
            (pick("Copia de seguridad", "Backup"), "sync"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, icon))| crate::hooks::Flow {
            id: format!("f{i}"),
            name: name.into(),
            icon: icon.into(),
            url: "https://n8n.example.com/webhook/lights".into(),
            ..Default::default()
        })
        .collect();
        self.web = Web {
            keys: ["claude", "n8n", "automatizacion/f0"]
                .map(|k| (k.to_owned(), "•••• 4f2a".to_owned()))
                .into(),
            heard: true,
            tone: Some("Laura".into()),
            tones: 3,
            voice: Default::default(),
            mind: state(
                Mood::Good,
                &say!("Contestó con {}", "Answered with {}", "claude-opus-5-6"),
            ),
            models: ["claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5"]
                .map(|m| Model {
                    id: m.into(),
                    name: m.into(),
                    away: false,
                })
                .into(),
            mail: state(
                Mood::Good,
                &say!(
                    "Escuchando en 127.0.0.1:{}, solo este equipo",
                    "Listening on 127.0.0.1:{}, this computer only",
                    47600
                ),
            ),
            account: Some("vera@example.com".into()),
            ended: false,
            entering: false,
            fresh: true,
            last: Some(("Claude Code".into(), 14 * 60 + 20)),
            flows: state(
                Mood::Good,
                &say!(
                    "Conectado · {} flujos activos",
                    "Connected · {} active workflows",
                    3
                ),
            ),
            seen: flow::Seen::default(),
            topic: state(
                Mood::Good,
                &say!("Escuchando «{}»", "Listening to “{}”", c.hooks.topic),
            ),
            results: vec![("f0".into(), state(Mood::Good, tr!("Funcionó")))],
        };
        self.web.seen.runs = [
            (pick("Copia diaria", "Daily backup"), "success"),
            (pick("Facturas", "Invoices"), "error"),
        ]
        .map(|(name, status)| flow::Passed {
            id: "1".into(),
            flow: name.into(),
            status: status.into(),
            at: None,
        })
        .into();
        if bad {
            let who = Who::Claude;
            self.web.mind = state(Mood::Bad, &crate::mind::client::Fault::Key.text(who));
            self.web.mail = state(
                Mood::Bad,
                &say!(
                    "Otro programa usa el puerto {}. Elegí otro",
                    "Another program is using port {}. Choose another",
                    47600
                ),
            );
            self.web.flows = state(
                Mood::Bad,
                tr!("n8n no aceptó la clave. Revisá que no haya vencido"),
            );
            self.web.topic = state(
                Mood::Bad,
                tr!("El servidor pide una clave para ese tema, o no aceptó la tuya"),
            );
            self.web.results = vec![(
                "f0".into(),
                state(
                    Mood::Bad,
                    tr!("Esa dirección no existe. En n8n, el flujo tiene que estar activo"),
                ),
            )];
        }
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn what_is_written_is_checked() {
        let mut c = Config::factory();
        c.hooks.list.push(crate::hooks::Flow {
            id: "a".into(),
            name: "x".into(),
            ..Default::default()
        });
        for (slot, bad) in [
            (Slot::Address, "http://ejemplo.com"),
            (Slot::Address, "ejemplo"),
            (Slot::Port, "80"),
            (Slot::Port, "70000"),
            (Slot::Topic, "a/b"),
            (Slot::Url(0), "file:///c:/x"),
            (Slot::Header(0), "X: a"),
        ] {
            let before = c.clone();
            assert!(slot.write(bad, &mut c).is_err(), "{slot:?} {bad}");
            assert!(c == before);
        }
        for (slot, good) in [
            (Slot::Address, "https://openrouter.ai/api/v1"),
            (Slot::Ollama, "http://192.168.0.7:11434"),
            (Slot::Port, "50000"),
            (Slot::Topic, "mi_tema"),
            (
                Slot::Url(0),
                "http://homeassistant.local:8123/api/webhook/x",
            ),
            (Slot::Header(0), "X-Clave"),
            (Slot::Name(0), "Luces"),
        ] {
            assert_eq!(slot.write(good, &mut c), Ok(()), "{slot:?}");
            assert_eq!(slot.read(&c), good);
        }
        // Vacío vuelve a lo de fábrica donde hace falta algo.
        Slot::Ollama.write("", &mut c).unwrap();
        Slot::Server.write(" ", &mut c).unwrap();
        assert_eq!(c.mind.ollama_at, "http://localhost:11434");
        assert_eq!(c.hooks.topics_at, "https://ntfy.sh");
        assert!(c.mind.valid() && c.hooks.valid())
    }
    /// Una clave no se puede leer desde la configuración, ni queda en lo que ve un lector.
    #[test]
    fn a_key_is_never_shown() {
        crate::draw::init();
        let mut c = Config::factory();
        let mut p = Panel::default();
        p.show_links(&mut c, false);
        p.section = section::LINKS;
        let field = Field::Key("claude".into());
        assert_eq!(field.read(&c), "");
        p.editing = Some((field.clone(), String::new()));
        for ch in "sk-ant-zorzal-1234".chars() {
            assert!(p.type_char(ch))
        }
        let before = toml::to_string(&c).unwrap();
        let b = Canvas::new(880, 680);
        p.paint(&b, &Theme::new(&c, ""), &c);
        for i in 0..p.hits.len() {
            assert!(!format!("{:?}", p.told(i)).contains("zorzal"));
        }
        assert!(!p.labels.iter().any(|l| l.contains("zorzal")));
        // Ni aunque alguien intentara guardarla como un ajuste.
        assert!(field.write("sk-ant-zorzal-1234", &mut c).is_ok());
        assert_eq!(toml::to_string(&c).unwrap(), before);
    }
}
