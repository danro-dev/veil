//! La prueba con una cuenta de verdad, sin ventanas: `--probar-chatgpt --aislado <carpeta>` con
//! `VEIL_RED` puesta. Entra una persona, en su navegador. Con `--salir` desconecta la cuenta y con
//! `--modelo <cuál>` pregunta a ese. Escribe qué anduvo; nunca un permiso ni el correo.
use super::*;
use crate::mind::{
    client::{Ask, Service, Who},
    wire::{Answer, Step, Tool},
};
use serde_json::json;
use std::time::Instant;

pub fn trial() {
    let (site, halt) = (site(), Halt::default());
    let words = |why: &Fault| why.text(Who::Plan);
    if std::env::args().any(|a| a == "--salir") {
        println!("Desconectar: confirmado por OpenAI = {}", leave(&site));
        return println!("Queda una sesión guardada: {}", account().is_some());
    }
    if let Some(own) = account() {
        println!(
            "Ya estaba conectada; vence en {} s",
            own.until.saturating_sub(now())
        )
    } else {
        println!("Abriendo el navegador. Entrá con tu cuenta; espero diez minutos.");
        let open = |url: &str| {
            println!("La dirección tiene {} letras", url.len());
            crate::shell::launch(url)
        };
        match enter(&site, &halt, &open) {
            Ok(own) => println!(
                "Entró: con correo = {}, número propio = {}, permiso de {} letras, renovación de {}, vence en {} s",
                !own.email.is_empty(),
                own.client.starts_with("oaiapp_"),
                own.access.len(),
                own.refresh.len(),
                own.until.saturating_sub(now())
            ),
            Err(why) => return println!("No entró: {}", words(&why)),
        }
    }
    let service = |model: &str| Service::new(Who::Plan, "", None, model);
    let models = match service("").and_then(|s| s.models(&halt)) {
        Ok(all) => all,
        Err(why) => return println!("Modelos: {}", words(&why)),
    };
    for m in &models {
        println!("Modelo: {} ({})", m.id, m.name)
    }
    let asked = std::env::args().skip_while(|a| a != "--modelo").nth(1);
    let Some(model) = asked.or(models.first().map(|m| m.id.clone())) else {
        return println!("No ofrece ninguno");
    };
    println!("Con {model}:");
    let Ok(service) = service(&model) else {
        return println!("Se perdió la sesión");
    };
    let tools = [Tool {
        name: "set_timer",
        about: "Starts a countdown timer.",
        schema: json!({"type":"object","properties":{"minutes":{"type":"integer"}},
            "required":["minutes"],"additionalProperties":false}),
    }];
    let old = [crate::mind::wire::Old {
        ask: "Me llamo Vera".into(),
        answer: "Hola, Vera".into(),
        ..Default::default()
    }];
    for (name, text, before, tools) in [
        (
            "Pregunta",
            "¿Cómo me llamo? Contestá en una frase",
            &old[..],
            &[][..],
        ),
        (
            "Herramienta",
            "Poné un temporizador de 5 minutos",
            &[][..],
            &tools[..],
        ),
    ] {
        let (start, mut first) = (Instant::now(), None);
        let (mut said, mut asked) = (String::new(), 0);
        let ask = Ask {
            system: "Answer briefly, in the language of the question.",
            before,
            text,
            pics: &[],
            tools,
        };
        let end = service.talk(
            &ask,
            &halt,
            &mut |step| {
                if let Step::Text(t) = step {
                    first.get_or_insert(start.elapsed().as_millis());
                    said.push_str(&t)
                }
                true
            },
            &mut |calls| {
                asked += calls.len();
                let one = |c: crate::mind::wire::Call| {
                    println!("  pidió {} con {:?}", c.name, c.input);
                    Answer {
                        id: c.id,
                        text: "The timer is running: 5 minutes.".into(),
                        bad: false,
                    }
                };
                Some(calls.into_iter().map(one).collect())
            },
        );
        println!(
            "{name}: {}, {asked} pedidos, primera letra a los {:?} ms, todo en {} ms\n  «{said}»",
            end.map_or_else(|why| words(&why), |e| format!("{e:?}")),
            first,
            start.elapsed().as_millis()
        )
    }
    let old = account().map(|a| (a.access, a.refresh));
    let done = token(&site, old.as_ref().map(|o| o.0.as_str()));
    let new = account().map(|a| (a.access, a.refresh));
    println!(
        "Renovar: {}; cambió el permiso = {}, cambió la renovación = {}",
        done.map_or_else(|why| words(&why), |_| "anduvo".into()),
        old.as_ref().map(|o| &o.0) != new.as_ref().map(|n| &n.0),
        old.as_ref().map(|o| &o.1) != new.as_ref().map(|n| &n.1)
    );
    println!(
        "Otra vez con el nuevo: {:?}",
        service.probe(&halt).map_err(|w| words(&w))
    )
}
