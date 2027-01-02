//! Entrar a OpenRouter desde el navegador, sin copiar una clave: la persona acepta en su página y
//! vuelve un código que solo sirve con el secreto que se inventó acá. Lo que se recibe a cambio es
//! una clave de su cuenta, que va al almacén de Windows como cualquier otra.
//! <https://openrouter.ai/docs/guides/overview/auth/oauth>
use super::{
    client::{Fault, Who},
    plan::{self, door, Site},
};
use crate::{
    net::{self, Halt, Request},
    seal, vault,
};
use serde_json::{json, Value};

/// Donde se ven las claves de la cuenta: la que se entregó sigue ahí aunque VEIL la olvide.
pub const KEYS: &str = "https://openrouter.ai/settings/keys";

/// Abre el navegador con `open`, espera a la persona y guarda la clave.
pub fn enter(site: &Site, halt: &Halt, open: &dyn Fn(&str)) -> Result<(), Fault> {
    let mut door = door::Door::open().map_err(|_| Fault::Port)?;
    door.shy = true;
    let secret = || seal::secret().ok_or(Fault::Odd);
    let (verifier, state) = (secret()?, secret()?);
    let challenge = seal::encode(&seal::sha256(verifier.as_bytes()).ok_or(Fault::Odd)?);
    let asked = plan::form(&[
        ("callback_url", &door.named()),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", &state),
        ("key_label", "VEIL"),
    ]);
    open(&format!("{}/auth?{asked}", site.router));
    let (said, page) = door.wait(&state, plan::PATIENCE, halt)?;
    let done = match said.error {
        Some(_) => Err(Fault::Declined),
        None => trade(site, halt, &said.code, &verifier),
    };
    match &done {
        Ok(_) => page.close(
            tr!("VEIL está conectado"),
            tr!("Ya podés cerrar esta pestaña y volver a VEIL."),
        ),
        Err(why) => page.close(
            tr!("No se pudo conectar"),
            &plan::escape(&why.text(Who::Router)),
        ),
    }
    done
}
fn trade(site: &Site, halt: &Halt, code: &str, verifier: &str) -> Result<(), Fault> {
    let body = json!({
        "code": code, "code_verifier": verifier, "code_challenge_method": "S256",
    });
    let to = format!("{}/api/v1/auth/keys", site.router);
    // No se corta a mitad de camino: el código sirve una sola vez.
    let r = Request::json(&to, &body).wait(30).limit(64 << 10).send();
    let r = r.map_err(Fault::Net)?;
    if !r.ok() {
        return Err(match r.status {
            429 => Fault::Busy,
            500.. => Fault::Down,
            // El código venció o no es el que se pidió: empezar de nuevo lo arregla.
            400 | 403 => Fault::Late,
            _ => Fault::Bad(String::new()),
        });
    }
    let v: Value = r.json().unwrap_or_default();
    let key = v["key"].as_str().unwrap_or_default();
    // Va en una cabecera: nada que no sea una letra visible.
    if !(8..=1000).contains(&key.len()) || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Fault::Odd);
    }
    // Cancelar o borrar todo valen aunque el navegador ya haya vuelto.
    if halt.raised() {
        return Err(Fault::Net(net::Error::Stopped));
    }
    if vault::set(Who::Router.id(), key) {
        Ok(())
    } else {
        Err(Fault::Store)
    }
}
/// El navegador de mentira: lee a dónde hay que volver y vuelve con lo que diga `with`.
#[cfg(debug_assertions)]
pub fn browser(with: impl Fn(&str) -> String + Send + 'static) -> impl Fn(&str) + Send {
    move |url: &str| {
        let part = |k: &str| {
            let at = url.find(&format!("{k}=")).expect("falta una parte") + k.len() + 1;
            url[at..].split('&').next().unwrap_or_default().to_owned()
        };
        assert!(url.contains("/auth?") && part("code_challenge_method") == "S256");
        let back = part("callback_url").replace("%3A", ":").replace("%2F", "/");
        assert!(back.starts_with("http://localhost:"), "{back}");
        let to = format!("{}?{}", back, with(&part("state")));
        std::thread::spawn(move || {
            let _ = Request::get(&to).send();
        });
    }
}
#[cfg(test)]
mod test {
    use super::*;
    use crate::net::mock;
    fn reply(status: u16, v: Value) -> String {
        mock::reply(status, "application/json", &v.to_string())
    }
    #[test]
    fn a_key_arrives_and_is_kept() {
        let _one = vault::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let key = "sk-or-v1-prueba0123456789";
        let (url, seen) = mock::serve(vec![reply(200, json!({"key": key, "user_id": "u"}))]);
        let site = Site::pretend(&url);
        let open = browser(|state| format!("code=c-1&state={state}"));
        assert_eq!(enter(&site, &Halt::default(), &open), Ok(()));
        assert_eq!(vault::get("openrouter").as_deref(), Some(key));
        let sent = seen.recv().unwrap();
        assert!(sent.starts_with("POST /api/v1/auth/keys HTTP/1.1"));
        let body: Value = serde_json::from_str(sent.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body["code"], "c-1");
        assert!(body["code_verifier"]
            .as_str()
            .is_some_and(|v| v.len() >= 43));
        vault::forget("openrouter");
    }
    #[test]
    fn what_can_go_wrong() {
        let _one = vault::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        vault::forget("openrouter");
        let no = Halt::default();
        // Dijo que no: OpenRouter no devuelve el secreto.
        let site = Site::pretend("http://127.0.0.1:9");
        let open = browser(|_| "error=access_denied".into());
        assert_eq!(enter(&site, &no, &open), Err(Fault::Declined));
        // El código venció, y una respuesta que no es una clave.
        for (answer, want) in [
            (
                reply(403, json!({"error": {"message": "expired"}})),
                Fault::Late,
            ),
            (reply(503, json!({})), Fault::Down),
            (reply(200, json!({"key": "con espacio y más"})), Fault::Odd),
            (reply(200, json!({"nada": 1})), Fault::Odd),
        ] {
            let (url, _) = mock::serve(vec![answer]);
            let open = browser(|state| format!("code=c&state={state}"));
            assert_eq!(enter(&Site::pretend(&url), &no, &open), Err(want))
        }
        // Un secreto ajeno no corta la espera; cancelar sí, y no queda nada guardado.
        let halt = Halt::default();
        let stop = halt.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            stop.raise()
        });
        let open = browser(|_| "code=c&state=otro".into());
        let end = enter(&site, &halt, &open);
        assert_eq!(end, Err(Fault::Net(net::Error::Stopped)));
        assert_eq!(vault::get("openrouter"), None);
        for why in [
            Fault::NoKey,
            Fault::Key,
            Fault::Free,
            Fault::Policy,
            Fault::Declined,
        ] {
            let text = why.text(Who::Router);
            assert!(text.contains("OpenRouter"), "{text}")
        }
    }
}
