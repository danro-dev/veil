//! Lo que hay que pegar en otro programa para que le avise a VEIL. VEIL no toca la configuración de
//! nadie: solo la copia. La ficha no va escrita: se lee de una variable, para que no termine en un
//! repositorio.
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Recipe {
    /// Guarda la ficha en una variable de Windows.
    Token,
    Claude,
    Codex,
    Curl,
    PowerShell,
    N8n,
}
pub const VARIABLE: &str = "VEIL_TOKEN";
impl Recipe {
    pub const ALL: [Recipe; 5] = [
        Recipe::Claude,
        Recipe::Codex,
        Recipe::N8n,
        Recipe::PowerShell,
        Recipe::Curl,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Recipe::Token => "VEIL_TOKEN",
            Recipe::Claude => "Claude Code",
            Recipe::Codex => "Codex",
            Recipe::Curl => "curl",
            Recipe::PowerShell => "PowerShell",
            Recipe::N8n => "n8n",
        }
    }
    /// Qué hacer con lo copiado.
    pub fn how(self) -> &'static str {
        match self {
            Recipe::Token => tr!("Ficha copiada. Pegala en PowerShell una vez y volvé a abrir los programas que la usen"),
            Recipe::Claude => tr!("Copiado. Va en settings.json, dentro de la carpeta .claude de tu usuario"),
            Recipe::Codex => tr!("Copiado. Adentro dice qué guardar y qué renglón sumar a config.toml de Codex"),
            Recipe::Curl => tr!("Copiado. Es para Git Bash u otra terminal con curl"),
            Recipe::PowerShell => tr!("Copiado. Pegalo en PowerShell o en tu programa"),
            Recipe::N8n => tr!("Copiado. Son los pasos para armar el nodo"),
        }
    }
    pub fn text(self, port: u16, token: &str) -> String {
        let at = |path: &str| format!("http://127.0.0.1:{port}/v1/{path}");
        let (title, body) = (tr!("Terminó la copia"), tr!("Sin errores"));
        match self {
            Recipe::Token => format!("[Environment]::SetEnvironmentVariable('{VARIABLE}', '{token}', 'User')"),
            Recipe::Claude => {
                let hook = json!([{"hooks": [{
                    "type": "http",
                    "url": at("claude"),
                    "timeout": 5,
                    "headers": {"Authorization": format!("Bearer ${VARIABLE}")},
                    "allowedEnvVars": [VARIABLE],
                }]}]);
                let all = json!({"hooks": {"Notification": hook, "Stop": hook}});
                serde_json::to_string_pretty(&all).unwrap_or_default()
            }
            Recipe::Codex => {
                let steps = [
                    tr!("1. Guardá esto como veil-codex.ps1 en tu carpeta .codex:"),
                    tr!("2. Sumá este renglón al principio de config.toml, en la misma carpeta, con tu usuario:"),
                ];
                format!(
                    "# {}\r\n$e = $args[0] | ConvertFrom-Json\r\n$text = [string]$e.'last-assistant-message'\r\nif ($text.Length -gt 300) {{ $text = $text.Substring(0, 300) }}\r\n$body = @{{ from = 'Codex'; title = '{}'; text = $text; icon = 'code'; key = 'codex' }} | ConvertTo-Json\r\nInvoke-RestMethod -Method Post -Uri '{}' -Headers @{{ Authorization = \"Bearer $env:{VARIABLE}\" }} -ContentType 'application/json; charset=utf-8' -Body ([Text.Encoding]::UTF8.GetBytes($body))\r\n\r\n# {}\r\nnotify = [\"powershell\", \"-NoProfile\", \"-ExecutionPolicy\", \"RemoteSigned\", \"-File\", \"C:\\\\Users\\\\USER\\\\.codex\\\\veil-codex.ps1\"]\r\n",
                    steps[0], tr!("Codex listo"), at("news"), steps[1]
                )
            }
            Recipe::Curl => {
                let data = json!({"title": title, "text": body, "from": "curl", "icon": "check"});
                // Las comillas simples valen igual en Git Bash, WSL y Linux.
                format!("curl -X POST {} -H \"Authorization: Bearer ${VARIABLE}\" -H \"Content-Type: application/json\" -d '{data}'", at("news"))
            }
            Recipe::PowerShell => format!(
                "$body = @{{ title = '{title}'; text = '{body}'; from = 'PowerShell'; icon = 'check' }} | ConvertTo-Json\r\nInvoke-RestMethod -Method Post -Uri '{}' -Headers @{{ Authorization = \"Bearer $env:{VARIABLE}\" }} -ContentType 'application/json; charset=utf-8' -Body ([Text.Encoding]::UTF8.GetBytes($body))\r\n",
                at("news")
            ),
            Recipe::N8n => {
                let own = at("news");
                let dock = own.replace("127.0.0.1", "host.docker.internal");
                let data = json!({"title": title, "text": "{{ $workflow.name }}", "from": "n8n", "icon": "check"});
                say!(
                    "1. Agregá un nodo «HTTP Request» al final del flujo.\r\n2. Method: POST\r\n3. URL: {own}\r\n   Si n8n corre en Docker en este equipo: {dock}\r\n4. Authentication: Generic Credential Type → Header Auth. Name: Authorization. Value: Bearer y, después de un espacio, la ficha de VEIL.\r\n5. Send Body: JSON → Using JSON:\r\n{data}\r\n\r\nn8n en la nube no llega a este equipo: usá ntfy.\r\n",
                    "1. Add an “HTTP Request” node at the end of the workflow.\r\n2. Method: POST\r\n3. URL: {own}\r\n   If n8n runs in Docker on this computer: {dock}\r\n4. Authentication: Generic Credential Type → Header Auth. Name: Authorization. Value: Bearer and, after a space, VEIL’s token.\r\n5. Send Body: JSON → Using JSON:\r\n{data}\r\n\r\nn8n Cloud can’t reach this computer: use ntfy.\r\n"
                )
            }
        }
    }
}
#[test]
fn recipes_do_not_carry_the_token() {
    for lang in ["es", "en"] {
        crate::lang::set(lang);
        for r in Recipe::ALL {
            let text = r.text(47600, "veil_secreta");
            assert!(!text.contains("veil_secreta"), "{r:?}");
            assert!(text.contains(":47600/v1/"), "{r:?}: {text}");
            assert!(r == Recipe::N8n || text.contains(VARIABLE), "{r:?}")
        }
        assert!(Recipe::Token
            .text(1, "veil_secreta")
            .contains("veil_secreta"));
        let v: serde_json::Value = serde_json::from_str(&Recipe::Claude.text(47600, "")).unwrap();
        let own = &v["hooks"]["Stop"][0]["hooks"][0];
        assert_eq!(own["headers"]["Authorization"], "Bearer $VEIL_TOKEN");
        assert_eq!(own["url"], "http://127.0.0.1:47600/v1/claude");
        // Lo que manda la receta es lo que el buzón entiende.
        let curl = Recipe::Curl.text(47600, "");
        let data = curl.split('\'').nth(1).unwrap();
        assert!(super::post::news(&serde_json::from_str(data).unwrap()).is_ok());
    }
}
