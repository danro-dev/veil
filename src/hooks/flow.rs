//! Lo que VEIL pide a pedido de la persona: correr una automatización suya y mirar los flujos de
//! n8n. Todo bloquea: corre en un hilo propio.
use super::post::tidy;
use crate::net::{self, Halt, Request};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Las que se pueden tener: cada una suma una fila y una acción.
pub const MOST: usize = 24;
const SMALL: usize = 256 << 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Flow {
    /// Corto y al azar. Su clave se guarda con él en el almacén de Windows.
    pub id: String,
    pub name: String,
    pub icon: String,
    pub url: String,
    /// `post` o `get`.
    pub method: String,
    /// Lo que se manda. JSON si lo parece; vacío, un objeto vacío.
    pub body: String,
    /// Nombre de la cabecera que lleva la clave.
    pub header: String,
}
impl Default for Flow {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            icon: "bolt".into(),
            url: String::new(),
            method: "post".into(),
            body: String::new(),
            header: "Authorization".into(),
        }
    }
}
impl Flow {
    pub fn valid(&self) -> bool {
        let id =
            (1..=16).contains(&self.id.len()) && self.id.bytes().all(|b| b.is_ascii_alphanumeric());
        let name =
            (1..=40).contains(&self.name.chars().count()) && !self.name.contains(char::is_control);
        let header = self
            .header
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && (1..=60).contains(&self.header.len());
        id && name
            && header
            && matches!(self.method.as_str(), "post" | "get")
            && self.body.len() <= 4000
            && (self.url.is_empty() || net::check(&self.url).is_ok())
    }
    /// A dónde va, para mostrarlo.
    pub fn site(&self) -> Option<String> {
        Some(net::Address::parse(&self.url)?.host)
    }
    pub fn vault(&self) -> String {
        format!("automatizacion/{}", self.id)
    }
}
/// Corre una automatización. Devuelve lo que contestó, en un renglón.
pub fn run(f: &Flow, secret: Option<&str>, halt: &Halt) -> Result<String, String> {
    if f.url.is_empty() {
        return Err(tr!("Falta la dirección").into());
    }
    let body = f.body.trim();
    let json = body.is_empty() || serde_json::from_str::<Value>(body).is_ok();
    let mut r = if f.method == "get" {
        Request::get(&f.url).with("Accept", "application/json, text/plain")
    } else {
        let kind = if json {
            "application/json"
        } else {
            "text/plain; charset=utf-8"
        };
        let body = if body.is_empty() { "{}" } else { body };
        Request::post(&f.url, body).with("Content-Type", kind)
    };
    if let Some(s) = secret {
        r = r.with(&f.header, s)
    }
    let reply = r
        .halt(halt)
        .wait(60)
        .limit(SMALL)
        .send()
        .map_err(|e| e.text())?;
    let said = reply.json().and_then(|v| told(&v)).unwrap_or_else(|| {
        let text = reply.text();
        // Una página web entera no es una respuesta para mostrar.
        if text.trim_start().starts_with(['<', '{', '[']) {
            String::new()
        } else {
            tidy(&text, 160)
        }
    });
    if reply.ok() {
        return Ok(said);
    }
    Err(match reply.status {
        401 | 403 => tr!("No aceptó la clave").into(),
        404 | 410 => tr!("Esa dirección no existe. En n8n, el flujo tiene que estar activo").into(),
        300..=399 => tr!("La dirección cambió de lugar: copiala de nuevo").into(),
        429 => tr!("Recibió demasiados pedidos").into(),
        code if said.is_empty() => say!(
            "Contestó con un error ({code})",
            "It answered with an error ({code})"
        ),
        code => format!("Error {code}: {said}"),
    })
}
/// Lo que se entiende de una respuesta en JSON.
fn told(v: &Value) -> Option<String> {
    let v = v.get(0).unwrap_or(v);
    ["message", "text", "title", "result", "status", "error"]
        .iter()
        .find_map(|k| Some(super::post::text(&v[*k], 160)).filter(|s| !s.is_empty()))
        .or_else(|| Some(super::post::text(v, 160)).filter(|s| !s.is_empty()))
}
/// Una vez que corrió un flujo de n8n.
#[derive(Clone, Debug, PartialEq)]
pub struct Passed {
    pub id: String,
    pub flow: String,
    /// `success`, `error`, `running`…
    pub status: String,
    /// Segundos desde 1970, si se entiende.
    pub at: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Flujos activos.
    pub flows: Vec<(String, String)>,
    pub runs: Vec<Passed>,
    pub failed: Vec<Passed>,
}
pub struct Eight {
    pub base: String,
    pub key: String,
}
/// La raíz de una dirección de n8n, venga con lo que venga detrás.
pub fn base(address: &str) -> Result<String, String> {
    let text = address.trim();
    if text.is_empty() {
        return Err(tr!("Falta la dirección de n8n").into());
    }
    let a = net::check(text).map_err(|e| e.text())?;
    let text = text.split(['?', '#']).next().unwrap_or(text);
    let text = text.trim_end_matches('/');
    let cut = ["/api/v1", "/home", "/workflow", "/projects"]
        .iter()
        .filter_map(|p| text.find(p))
        .filter(|at| *at > a.host.len() + 6)
        .min();
    Ok(text[..cut.unwrap_or(text.len())].into())
}
impl Eight {
    fn get(&self, path: &str, halt: &Halt) -> Result<Vec<Value>, String> {
        let r = Request::get(&format!("{}/api/v1/{path}", self.base))
            .with("X-N8N-API-KEY", &self.key)
            .with("Accept", "application/json")
            .halt(halt)
            .wait(20)
            .send()
            .map_err(|e| e.text())?;
        match r.status {
            200 => {}
            401 => return Err(tr!("n8n no aceptó la clave. Revisá que no haya vencido").into()),
            403 => return Err(tr!("La clave de n8n no tiene permiso para esto").into()),
            404 => return Err(tr!("Ahí no contesta la API de n8n. Revisá la dirección").into()),
            code => {
                return Err(say!(
                    "n8n contestó con un error ({code})",
                    "n8n answered with an error ({code})"
                ))
            }
        }
        let odd = || tr!("Ahí no contesta la API de n8n. Revisá la dirección").to_owned();
        let v = r.json().ok_or_else(odd)?;
        v["data"].as_array().cloned().ok_or_else(odd)
    }
    pub fn look(&self, halt: &Halt) -> Result<Seen, String> {
        let id = |v: &Value| super::post::text(v, 60);
        let flows: Vec<_> = self
            .get("workflows?active=true&limit=100", halt)?
            .iter()
            .map(|w| (id(&w["id"]), tidy(w["name"].as_str().unwrap_or("?"), 60)))
            .collect();
        let runs = |all: Vec<Value>| -> Vec<Passed> {
            all.iter()
                .map(|e| {
                    let own = id(&e["workflowId"]);
                    let name = flows.iter().find(|f| f.0 == own).map(|f| f.1.clone());
                    // Uno que ya no está activo no viene en la lista.
                    let name = name.unwrap_or_else(|| say!("Flujo {own}", "Workflow {own}"));
                    Passed {
                        id: id(&e["id"]),
                        flow: name,
                        status: id(&e["status"]),
                        at: when(e["stoppedAt"].as_str().or(e["startedAt"].as_str())),
                    }
                })
                .collect()
        };
        let last = runs(self.get("executions?limit=8", halt)?);
        let failed = runs(self.get("executions?status=error&limit=20", halt)?);
        Ok(Seen {
            flows: flows.clone(),
            runs: last,
            failed,
        })
    }
}
/// «2026-12-30T05:10:00.000Z» en segundos.
fn when(text: Option<&str>) -> Option<i64> {
    let text = text?;
    let day = crate::desk::day(text.get(..10)?)? as i64;
    let epoch = crate::desk::day("1970-01-01")? as i64;
    let part = |a: usize| text.get(a..a + 2)?.parse::<i64>().ok();
    let utc = text.ends_with('Z') || text.ends_with("+00:00");
    utc.then_some((day - epoch) * 86400 + part(11)? * 3600 + part(14)? * 60 + part(17)?)
}
/// Las que fallaron desde la última vez. La primera mirada no avisa: son viejas.
pub fn fresh(known: &mut Option<Vec<String>>, failed: &[Passed]) -> Vec<Passed> {
    let ids: Vec<_> = failed.iter().map(|p| p.id.clone()).collect();
    let old = known.replace(ids);
    let Some(old) = old else {
        return vec![];
    };
    let number = |s: &str| s.parse::<u64>().ok();
    let top = old.iter().filter_map(|s| number(s)).max();
    failed
        .iter()
        .filter(|p| !old.contains(&p.id))
        // Las que asoman porque se borró una más nueva también son viejas.
        .filter(|p| match (number(&p.id), top) {
            (Some(n), Some(t)) => n > t,
            _ => true,
        })
        .cloned()
        .collect()
}
#[cfg(test)]
mod test {
    use super::*;
    use crate::net::mock;
    use serde_json::json;

    fn flow(url: &str) -> Flow {
        Flow {
            id: "a1".into(),
            name: "Luces".into(),
            url: url.into(),
            ..Default::default()
        }
    }
    #[test]
    fn runs_and_tells() {
        let halt = Halt::default();
        let ok = |body: &str| mock::reply(200, "application/json", body);
        let (url, seen) = mock::serve(vec![
            ok(r#"{"message":"Workflow was\n started"}"#),
            ok("[{\"text\": \"tres\"}]"),
            mock::reply(200, "text/html", "<html>x</html>"),
            mock::reply(200, "text/plain", "hecho"),
            mock::reply(404, "application/json", r#"{"message":"not registered"}"#),
            mock::reply(500, "application/json", r#"{"message":"se rompió"}"#),
            "HTTP/1.1 302 Found\r\nLocation: https://malo.example/\r\nContent-Length: 0\r\n\r\n"
                .into(),
        ]);
        let mut f = flow(&format!("{url}/webhook/x"));
        assert_eq!(
            run(&f, Some("Bearer s3creto"), &halt),
            Ok("Workflow was started".into())
        );
        let one = seen.recv().unwrap();
        assert!(
            one.starts_with("POST /webhook/x ")
                && one.contains("Authorization: Bearer s3creto\r\n")
        );
        assert!(one.contains("Content-Type: application/json") && one.ends_with("{}"));
        f.body = "hola {".into();
        assert_eq!(run(&f, None, &halt), Ok("tres".into()));
        let two = seen.recv().unwrap();
        assert!(two.contains("text/plain") && !two.contains("Authorization"));
        assert_eq!(run(&f, None, &halt), Ok(String::new()));
        f.method = "get".into();
        assert_eq!(run(&f, None, &halt), Ok("hecho".into()));
        assert!(run(&f, None, &halt).unwrap_err().contains("n8n"));
        assert_eq!(run(&f, None, &halt), Err("Error 500: se rompió".into()));
        // No sigue a otro lado con la clave en la mano.
        assert!(run(&f, Some("s3creto"), &halt)
            .unwrap_err()
            .contains("lugar"));
        f.url.clear();
        assert!(run(&f, None, &halt).is_err());
    }
    #[test]
    fn what_is_allowed() {
        assert!(flow("https://a.com/x").valid() && flow("").valid());
        assert!(flow("http://192.168.0.4:8123/api/webhook/x").valid());
        assert!(!flow("http://a.com/x").valid() && !flow("file:///c:/x").valid());
        let bad = |f: &dyn Fn(&mut Flow)| {
            let mut own = flow("");
            f(&mut own);
            !own.valid()
        };
        assert!(bad(&|f| f.id = "../x".into()) && bad(&|f| f.id.clear()));
        assert!(bad(&|f| f.name = "a\nb".into()) && bad(&|f| f.header = "X: y\r\nZ".into()));
        assert!(bad(&|f| f.method = "delete".into()) && bad(&|f| f.body = "a".repeat(5000)));
    }
    #[test]
    fn n8n_flows() {
        let list =
            json!({"data":[{"id":"7","name":"Copia diaria","active":true}],"nextCursor":null});
        let runs = json!({"data":[{"id":12,"status":"success","workflowId":"7","startedAt":"2026-12-30T05:10:00.000Z","stoppedAt":"2026-12-30T05:10:09.000Z"}]});
        let bad = json!({"data":[{"id":"11","status":"error","workflowId":"9","stoppedAt":null}]});
        let ok = |v: &Value| mock::reply(200, "application/json", &v.to_string());
        let (url, seen) = mock::serve(vec![
            ok(&list),
            ok(&runs),
            ok(&bad),
            mock::reply(401, "application/json", "{}"),
            mock::reply(200, "text/html", "<html>"),
        ]);
        let e = Eight {
            base: base(&format!("{url}/home/workflows")).unwrap(),
            key: "k".into(),
        };
        let halt = Halt::default();
        let got = e.look(&halt).unwrap();
        assert_eq!(got.flows, [("7".into(), "Copia diaria".into())]);
        assert_eq!(
            (got.runs[0].flow.as_str(), got.runs[0].at),
            ("Copia diaria", Some(1_798_607_409))
        );
        assert_eq!(
            (got.failed[0].flow.as_str(), got.failed[0].at),
            ("Flujo 9", None)
        );
        let one = seen.recv().unwrap();
        assert!(
            one.starts_with("GET /api/v1/workflows?active=true")
                && one.contains("X-N8N-API-KEY: k")
        );
        assert!(e.look(&halt).unwrap_err().contains("clave"));
        assert!(e.look(&halt).unwrap_err().contains("API"));
        for (typed, want) in [
            ("https://n8n.ejemplo.com/", "https://n8n.ejemplo.com"),
            (
                "https://yo.app.n8n.cloud/api/v1/",
                "https://yo.app.n8n.cloud",
            ),
            (
                "http://localhost:5678/workflow/3?x=1",
                "http://localhost:5678",
            ),
            ("https://ejemplo.com/n8n", "https://ejemplo.com/n8n"),
        ] {
            assert_eq!(base(typed).as_deref(), Ok(want))
        }
        assert!(base("").is_err() && base("http://ejemplo.com").is_err());
    }
    #[test]
    fn warns_once() {
        let p = |id: &str| Passed {
            id: id.into(),
            flow: "x".into(),
            status: "error".into(),
            at: None,
        };
        let mut known = None;
        assert!(fresh(&mut known, &[p("9"), p("8")]).is_empty());
        assert_eq!(fresh(&mut known, &[p("10"), p("9")]), [p("10")]);
        assert!(fresh(&mut known, &[p("10"), p("9"), p("7")]).is_empty());
        assert!(fresh(&mut known, &[]).is_empty());
        assert_eq!(fresh(&mut known, &[p("11")]), [p("11")]);
    }
}
