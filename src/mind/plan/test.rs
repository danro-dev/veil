//! Entrar, renovar, fallar y salir, contra un OpenAI de mentira en este equipo.
use super::{fake::*, *};
use crate::{mind::client::Who, net::mock, vault};
use serde_json::json;
use std::sync::mpsc::Receiver;

#[test]
fn papers_are_checked() {
    let own = seal::Signer::new();
    let all = keys(&own);
    let good = claims("https://x", "n");
    let read = |c: &Value, by: &seal::Signer| {
        identity(&paper(by, c), &all, "https://x", ISSUED, "n", now())
    };
    let who = Some(("user-1".to_owned(), "vera@example.com".to_owned()));
    assert_eq!(read(&good, &own), who);
    let mut many = good.clone();
    many["aud"] = json!([ISSUED, "otro"]);
    assert_eq!(read(&many, &own), None);
    many["azp"] = ISSUED.into();
    assert_eq!(read(&many, &own), who);
    for (key, bad) in [
        ("iss", json!("https://y")),
        ("aud", json!("otro")),
        ("azp", json!("otro")),
        ("nonce", json!("viejo")),
        ("nonce", Value::Null),
        ("sub", json!("")),
        ("exp", json!(now() - 3600)),
        ("exp", Value::Null),
        ("iat", json!(now() + 3600)),
    ] {
        let mut c = good.clone();
        c[key] = bad;
        assert_eq!(read(&c, &own), None, "{key}")
    }
    assert_eq!(read(&good, &seal::Signer::new()), None);
    // Sin firma, o diciendo que no hace falta, no vale.
    let text = paper(&own, &good);
    let body = text.split('.').nth(1).unwrap();
    let none = seal::encode(br#"{"alg":"none","kid":"k1"}"#);
    for bad in [
        format!("{none}.{body}."),
        format!("{none}.{body}"),
        String::new(),
        "a.b.c.d".into(),
    ] {
        assert_eq!(identity(&bad, &all, "https://x", ISSUED, "n", now()), None)
    }
}
#[test]
fn it_presents_itself_right() {
    let site = Site::real();
    let once = Once {
        verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".into(),
        state: "s".into(),
        nonce: "n".into(),
    };
    let mut own = Account {
        host: fresh().unwrap(),
        ..Default::default()
    };
    assert!(
        own.host.len() == 45 && own.host.as_bytes()[23] == b'4',
        "{}",
        own.host
    );
    let back = "http://127.0.0.1:50000/auth/callback";
    let url = address(&site, &own, &once, back).unwrap();
    assert!(url.starts_with(
        "https://auth.openai.com/api/accounts/authorize?client_id=dynamic_agent_client&"
    ));
    for part in [
        "redirect_uri=http%3A%2F%2F127.0.0.1%3A50000%2Fauth%2Fcallback",
        "code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
        "code_challenge_method=S256",
        "agent_name_hint=VEIL",
        "chatgpt.tokens.use.direct",
        "resource=https%3A%2F%2Fapi.openai.com%2Fv1",
    ] {
        assert!(url.contains(part), "{part}")
    }
    // Windows no abre direcciones más largas, y lo secreto no va.
    assert!(url.len() < 2000 && !url.contains(&once.verifier));
    own.client = ISSUED.into();
    let url = address(&site, &own, &once, back).unwrap();
    assert!(url.contains("client_id=oaiapp_prueba&") && !url.contains("agent_name_hint"));
}
fn no(status: u16, code: &str) -> String {
    let body = json!({ "error": code });
    mock::reply(status, "application/json", &body.to_string())
}
/// Lo que se mandó, por nombre.
fn sent(seen: &Receiver<String>) -> (String, Vec<(String, String)>) {
    let text = seen.recv().unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    let pairs = body.split('&').filter_map(|p| p.split_once('='));
    let pairs = pairs.map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
    (head.lines().next().unwrap().to_owned(), pairs)
}
fn get<'a>(all: &'a [(String, String)], key: &str) -> &'a str {
    all.iter().find(|p| p.0 == key).map_or("", |p| &p.1)
}
#[test]
fn a_whole_life() {
    let _one = vault::ALONE.lock();
    vault::forget_all();
    let signer = std::sync::Arc::new(seal::Signer::new());
    let halt = Halt::default();
    // Dijo que no: queda el número de esta copia y nada más.
    let site = Site::pretend("http://127.0.0.1:9");
    let open = browser(|_| "error=access_denied".into());
    assert_eq!(enter(&site, &halt, &open), Err(Fault::Declined));
    let host = Account::load().unwrap().host;
    assert!(host.starts_with("urn:uuid:") && account().is_none());
    assert_eq!(token(&site, None), Err(Fault::Login));

    // Entra. El papel lleva el secreto de esta vuelta: el servidor se arma cuando se abre la página.
    let life = |scope: &'static str, nonce: Option<&'static str>| {
        let own = signer.clone();
        let (url, tell, seen) = later(move |sent, base| {
            let id = paper(&own, &claims(base, nonce.unwrap_or(sent)));
            vec![grant("a1", "r1", scope, &id), ok(keys(&own)), ok(json!({}))]
        });
        (Site::pretend(&url), tell, seen)
    };
    // Un permiso que no alcanza se devuelve en vez de quedar abierto.
    for (scope, nonce, why) in [
        ("openid", None, Fault::Consent),
        (SCOPES, Some("viejo"), Fault::Odd),
    ] {
        let (site, tell, seen) = life(scope, nonce);
        assert_eq!(enter(&site, &halt, &accepts(tell)), Err(why));
        assert_eq!(get(&sent(&seen).1, "code"), "c1");
        if nonce.is_some() {
            assert!(sent(&seen).0.starts_with("GET /.well-known/jwks.json"))
        }
        assert!(account().is_none());
    }
    let (site, tell, seen) = life(SCOPES, None);
    let own = enter(&site, &halt, &accepts(tell)).unwrap();
    assert_eq!(
        (own.email.as_str(), own.host == host),
        ("vera@example.com", true)
    );
    let (first, all) = sent(&seen);
    assert_eq!(first, "POST /api/accounts/oauth/token HTTP/1.1");
    assert_eq!(get(&all, "client_id"), ISSUED);
    assert!(
        get(&all, "code_verifier").len() == 43 && get(&all, "redirect_uri").contains("127.0.0.1")
    );
    assert_eq!(account(), Some(own.clone()));
    // Lo guardado no se muestra ni por accidente.
    assert!(!format!("{own:?}").contains("a1") && !format!("{own:?}").contains("vera"));
    // Vale todavía: no se pide nada.
    let away = Site::pretend("http://127.0.0.1:9");
    assert_eq!(token(&away, None).as_deref(), Ok("a1"));

    // Rechazado antes de tiempo: se renueva, y lo que renueva cambia.
    let (url, seen) = mock::serve(vec![grant("a2", "r2", SCOPES, "")]);
    assert_eq!(token(&Site::pretend(&url), Some("a1")).as_deref(), Ok("a2"));
    let all = sent(&seen).1;
    assert_eq!(
        (get(&all, "refresh_token"), get(&all, "grant_type")),
        ("r1", "refresh_token")
    );
    assert_eq!(account().unwrap().refresh, "r2");
    // Dos a la vez renuevan una sola vez.
    let mut old = account().unwrap();
    old.until = now();
    assert!(old.save());
    let (url, seen) = mock::serve(vec![grant("a3", "r3", SCOPES, "")]);
    let two = [0, 1].map(|_| {
        let site = Site::pretend(&url);
        std::thread::spawn(move || token(&site, None))
    });
    for t in two {
        assert_eq!(t.join().unwrap().as_deref(), Ok("a3"))
    }
    assert_eq!(get(&sent(&seen).1, "refresh_token"), "r2");
    // Sin red la sesión sigue.
    assert!(matches!(token(&away, Some("a3")), Err(Fault::Net(_))) && account().is_some());
    let (url, _) = mock::serve(vec![no(503, "")]);
    assert_eq!(token(&Site::pretend(&url), Some("a3")), Err(Fault::Down));
    assert_eq!(account().unwrap().refresh, "r3");
    // Terminada: se olvida lo que ya no sirve y se recuerda de quién era.
    told();
    let (url, _) = mock::serve(vec![no(400, "refresh_token_reused")]);
    assert_eq!(token(&Site::pretend(&url), Some("a3")), Err(Fault::Again));
    let own = Account::load().unwrap();
    assert!(own.access.is_empty() && own.refresh.is_empty() && own.told && !own.live());
    assert_eq!(
        (own.email.as_str(), own.client.as_str()),
        ("vera@example.com", ISSUED)
    );
    assert_eq!(token(&away, None), Err(Fault::Again));

    // Salir borra acá aunque OpenAI no conteste, y avisa si contestó.
    let live = Account {
        access: "a4".into(),
        refresh: "r4".into(),
        ..own
    };
    assert!(live.save() && !leave(&away) && account().is_none());
    assert_eq!(token(&away, None), Err(Fault::Login));
    assert!(live.save());
    let (url, seen) = mock::serve(vec![ok(json!({}))]);
    assert!(leave(&Site::pretend(&url)));
    let (first, all) = sent(&seen);
    assert!(first.starts_with("POST /api/accounts/oauth/revoke") && get(&all, "token") == "r4");
    assert_eq!(Account::load().unwrap().client, ISSUED);
    // Con el número guardado, uno distinto no se acepta; y si falla, la próxima se presenta de nuevo.
    let open = browser(|_| "code=c&client_id=oaiapp_otra".into());
    assert_eq!(enter(&away, &halt, &open), Err(Fault::Odd));
    let own = Account::load().unwrap();
    assert!(own.client.is_empty() && own.host == host);
    vault::forget_all();
    assert_eq!(Account::load(), None);
}
/// Cancelar, borrar todo y volver a entrar mientras otro hilo está a mitad de camino.
#[test]
fn whoever_comes_last_does_not_win() {
    let _one = vault::ALONE.lock();
    let live = |refresh: &str| Account {
        host: "h".into(),
        client: ISSUED.into(),
        subject: "user-1".into(),
        email: "vera@example.com".into(),
        access: "a".into(),
        refresh: refresh.into(),
        ..Default::default()
    };
    // El navegador ya volvió y recién ahí se cancela, o se borra todo: no queda nada, y lo que se
    // había entregado se devuelve.
    for wiped in [false, true] {
        vault::forget_all();
        let own = live("").bare();
        assert!(own.save());
        let once = Once {
            verifier: "v".into(),
            state: "s".into(),
            nonce: "n".into(),
        };
        let (url, tell, seen) = later(|nonce, base| {
            let own = seal::Signer::new();
            let id = paper(&own, &claims(base, nonce));
            vec![
                grant("a1", "r1", SCOPES, &id),
                ok(keys(&own)),
                ok(json!({})),
            ]
        });
        tell.send(once.nonce.clone()).unwrap();
        let halt = Halt::default();
        halt.raise();
        if wiped {
            assert!(wipe().is_none())
        }
        let said = door::Back {
            code: "c1".into(),
            client: Some(ISSUED.into()),
            ..Default::default()
        };
        let done = trade(&Site::pretend(&url), &halt, &own, &once, "http://x", said);
        assert_eq!(done, Err(Fault::Net(net::Error::Stopped)));
        assert_eq!(Account::load(), (!wiped).then_some(own));
        let _ = (sent(&seen), seen.recv().unwrap());
        let (first, all) = sent(&seen);
        assert!(first.contains("/oauth/revoke") && get(&all, "token") == "r1")
    }
    vault::forget_all();
    // Una vuelta que falla no toca la sesión que abrió otra, ni revive lo borrado.
    for other in [Some(live("r9")), None] {
        let old = live("").bare();
        assert!(old.save());
        let next = other.clone();
        let open = browser(move |_| {
            vault::forget_all();
            assert!(next.as_ref().is_none_or(Account::save));
            "error=access_denied".into()
        });
        let site = Site::pretend("http://127.0.0.1:9");
        assert_eq!(enter(&site, &Halt::default(), &open), Err(Fault::Declined));
        assert_eq!(Account::load(), other);
        vault::forget_all()
    }
    // Borrar todo mientras se renueva: ni el «no» ni el permiso nuevo la traen de vuelta.
    for (answer, back) in [
        (no(400, "invalid_grant"), None),
        (grant("a2", "r2", SCOPES, ""), Some("r2")),
    ] {
        assert!(live("r1").save());
        let (url, seen) = mock::serve_when(move |_| {
            assert!(wipe().is_some());
            vec![answer, ok(json!({}))]
        });
        // El servidor borra antes de contestar, con el pedido ya en camino.
        let site = Site::pretend(&url);
        let done = refreshed(&site, &live("r1"));
        assert_eq!((done, Account::load()), (Err(Fault::Login), None));
        let _ = sent(&seen);
        if let Some(back) = back {
            assert_eq!(get(&sent(&seen).1, "token"), back)
        }
    }
    vault::forget_all()
}
#[test]
fn it_survives_a_bad_store() {
    let _one = vault::ALONE.lock();
    vault::forget_all();
    let long = Account {
        host: "h".into(),
        client: ISSUED.into(),
        email: "ñandú@example.com".into(),
        access: "a".repeat(9000),
        refresh: "r".repeat(400),
        ..Default::default()
    };
    assert!(long.save());
    assert_eq!(Account::load(), Some(long.clone()));
    // Lo que no entra no pisa lo que había.
    let huge = Account {
        access: "a".repeat(60_000),
        ..long.clone()
    };
    assert!(!huge.save());
    assert_eq!(Account::load(), Some(long.clone()));
    for n in 0..5 {
        let next = Account {
            until: n,
            ..long.clone()
        };
        assert!(next.save() && Account::load() == Some(next))
    }
    // Una parte cambiada desde afuera no vale.
    let turn = &vault::get("chatgpt").unwrap()[..1];
    assert!(vault::set(&format!("chatgpt/{turn}1"), "otra cosa"));
    assert_eq!(Account::load(), None);
    vault::forget_all()
}
#[test]
fn errors_say_what_to_do() {
    let refusal = |s, c: &str| Refusal::Said(s, c.into());
    assert!(refusal(400, "invalid_grant").over() && !refusal(401, "invalid_client").over());
    assert!(!Refusal::Net(net::Error::Slow).over());
    assert_eq!(refusal(500, "x").fault(), Fault::Down);
    assert_eq!(refusal(400, "a<b>").fault(), Fault::Bad(String::new()));
    for why in [Fault::Login, Fault::Again, Fault::Consent, Fault::Plan] {
        assert!(why.fixed_there() && !why.text(Who::Plan).is_empty())
    }
    assert!(!Fault::Spent.fixed_there());
}
