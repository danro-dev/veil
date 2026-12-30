# Conexiones de VEIL

[Guía](GUIA.md) · [In English](CONNECTIONS.md)

Todo esto viene apagado y se enciende en **Personalización → Conexiones**. Las claves y la ficha del buzón quedan en el Administrador de credenciales de Windows, nunca en los archivos de VEIL.

## n8n

**Que n8n le avise a VEIL.** Tu n8n tiene que correr en este equipo, también en Docker.

1. Encendé **Recibir avisos de otros programas**. VEIL escucha solo en `127.0.0.1:47600`.
2. En **Copiar la receta para**, elegí **n8n**. Quedan copiados los pasos del nodo: HTTP Request, `POST`, `http://127.0.0.1:47600/v1/news`, autenticación por cabecera y un cuerpo JSON. Desde Docker la dirección es `http://host.docker.internal:47600/v1/news`.
3. **Aviso de prueba → Mandar uno** hace el mismo recorrido, para saber si VEIL recibe.

n8n en la nube no llega a tu equipo. Hacé que publique en un tema de ntfy y pedile a VEIL que lo escuche.

**Que VEIL corra un flujo.** Armá en n8n un nodo Webhook con el flujo activo y copiá la «Production URL». En VEIL, **Otra automatización → Agregar**, pegala, poné nombre e icono y probá con **Correr ahora**.

**Que VEIL mire tus flujos.** En n8n, Settings → n8n API, creá una clave que pueda leer flujos y ejecuciones. En VEIL poné la dirección, la clave y encendé **Mirar los flujos de n8n**. Mira cada dos minutos y avisa las fallas nuevas.

## Lo que entiende el buzón

Cada pedido lleva la cabecera `Authorization: Bearer <ficha>`. Contesta `{"ok":true}` o `{"ok":false,"error":"…"}`.

| Pedido | Qué lleva |
|---|---|
| `GET /v1/ping` | Nada. Sirve para probar la ficha |
| `POST /v1/news` | Un aviso: `title` o `text`, y si querés `from`, `icon`, `color` (`#RRGGBB`), `link` (solo `https`), `key` (reemplaza al anterior con la misma) y `stays` |
| `POST /v1/live` | Algo en marcha: `key`, `title`, `detail`, `progress`, `icon`, `color` y `done` para terminar. Se saca solo a los 15 minutos sin novedades |
| `POST /v1/claude` | Lo que manda un gancho de Claude Code, tal cual |

Iconos: `bolt`, `bell`, `check`, `warning`, `error`, `info`, `code`, `mail`, `home`, `light`, `sync`, `download`, `calendar`, `music`, `star` y `cloud`.

Desde PowerShell, con la ficha guardada en `VEIL_TOKEN`:

```powershell
$aviso = @{ title = "Terminó la copia"; from = "Respaldo"; icon = "check" } | ConvertTo-Json
Invoke-RestMethod http://127.0.0.1:47600/v1/news -Method Post -ContentType "application/json; charset=utf-8" -Headers @{ Authorization = "Bearer $env:VEIL_TOKEN" } -Body ([Text.Encoding]::UTF8.GetBytes($aviso))
```

Acepta hasta 64 KB por pedido y 60 avisos por minuto. Lo que llega se muestra y nada más: VEIL no ejecuta lo que recibe y un enlace se abre solo si lo tocás.

## Qué sale de tu equipo

| Qué | A dónde | Cuándo |
|---|---|---|
| Lo que preguntás, esa conversación y lo que adjuntás. Si lo dejás hacer cosas en VEIL, también la hora y los nombres de tus temas, fondos y automatizaciones | Al servicio de IA que elegiste. Con Ollama, a ningún lado | Al preguntar |
| El pedido a tu automatización | A la dirección que pegaste | Al correrla |
| La clave de n8n, para leer flujos y ejecuciones | A tu n8n | Cada dos minutos, si lo encendiste |
| El nombre del tema | Al servidor de ntfy | Mientras esté encendido |
