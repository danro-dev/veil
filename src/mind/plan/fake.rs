//! Un OpenAI de mentira para las pruebas: firma papeles como los suyos y hace de navegador.
use super::*;
use crate::net::mock;
use serde_json::json;
use std::sync::mpsc::{channel, Receiver, Sender};

/// El número que «da» la primera vez.
pub const ISSUED: &str = "oaiapp_prueba";

pub fn paper(own: &seal::Signer, claims: &Value) -> String {
    let head = json!({"alg": "RS256", "kid": "k1", "typ": "JWT"});
    let text = [&head, claims].map(|v| seal::encode(v.to_string().as_bytes()));
    let text = text.join(".");
    format!("{text}.{}", seal::encode(&own.sign(text.as_bytes())))
}
pub fn keys(own: &seal::Signer) -> Value {
    json!({"keys": [
        {"kty": "RSA", "kid": "otra", "n": "AQAB", "e": "AQAB"},
        {"kty": "RSA", "kid": "k1", "use": "sig", "alg": "RS256",
            "n": seal::encode(&own.modulus), "e": seal::encode(&own.exponent)},
    ]})
}
pub fn claims(issuer: &str, nonce: &str) -> Value {
    json!({"iss": issuer, "aud": ISSUED, "sub": "user-1", "email": "vera@example.com",
        "nonce": nonce, "iat": now(), "exp": now() + 3600})
}
pub fn ok(v: Value) -> String {
    mock::reply(200, "application/json", &v.to_string())
}
/// Lo que entrega al entrar o al renovar.
pub fn grant(access: &str, refresh: &str, scope: &str, id: &str) -> String {
    ok(
        json!({"access_token": access, "refresh_token": refresh, "id_token": id,
            "token_type": "Bearer", "expires_in": 3600, "scope": scope}),
    )
}
/// Un servidor que arma sus respuestas recién cuando el navegador trae el secreto de la vuelta.
/// `make` recibe ese secreto y la dirección del servidor.
pub fn later(
    make: impl FnOnce(&str, &str) -> Vec<String> + Send + 'static,
) -> (String, Sender<String>, Receiver<String>) {
    let (tell, nonce) = channel::<String>();
    let (url, seen) = mock::serve_when(move |base| {
        let nonce = nonce.recv().unwrap_or_default();
        make(&nonce, base)
    });
    (url, tell, seen)
}
/// Entra bien y después contesta `more`.
pub fn enters(more: Vec<String>) -> (String, Sender<String>, Receiver<String>) {
    later(move |nonce, base| {
        let own = seal::Signer::new();
        let id = paper(&own, &claims(base, nonce));
        let first = [grant("permiso-1", "renovar-1", SCOPES, &id), ok(keys(&own))];
        first.into_iter().chain(more).collect()
    })
}
/// El navegador de quien acepta: avisa el secreto y vuelve con un código.
pub fn accepts(tell: Sender<String>) -> impl Fn(&str) {
    browser(move |nonce| {
        let _ = tell.send(nonce.into());
        format!("code=c1&client_id={ISSUED}&scope=x")
    })
}
/// Un navegador que vuelve con lo que diga `with`, que recibe el secreto que va en el papel.
pub fn browser(with: impl Fn(&str) -> String + Send + 'static) -> impl Fn(&str) {
    move |url: &str| {
        let part = |k: &str| {
            let at = url.find(&format!("{k}=")).expect("falta una parte") + k.len() + 1;
            url[at..].split('&').next().unwrap_or_default().to_owned()
        };
        let back = part("redirect_uri").replace("%3A", ":").replace("%2F", "/");
        let to = format!("{back}?state={}&{}", part("state"), with(&part("nonce")));
        std::thread::spawn(move || {
            let _ = Request::get(&to).send();
        });
    }
}
