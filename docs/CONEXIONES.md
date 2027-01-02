# Conexiones de VEIL

[Guía](GUIA.md) · [In English](CONNECTIONS.md)

Todo esto viene apagado y se enciende en **Personalización → Conexiones**. Las claves, la sesión de ChatGPT y la ficha del buzón quedan en el Administrador de credenciales de Windows, nunca en los archivos de VEIL.

## ChatGPT con tu plan

El asistente puede usar el ChatGPT que ya pagás, sin crear una clave ni pagar aparte.

1. En **Servicio** elegí **ChatGPT** y pulsá **Continuar con ChatGPT**. También está el botón en la página del asistente.
2. Se abre la página de OpenAI en tu navegador. Entrá con tu cuenta y aceptá lo que pide. Tu contraseña no pasa por VEIL.
3. Volvé a VEIL. Queda elegido el primer modelo de tu plan; con **Ver los modelos…** cambiás a otro.

- **Qué cuentas sirven.** ChatGPT Plus y Pro. En una cuenta de trabajo decide quien la administra. OpenAI ofrece esta conexión como vista previa y puede cambiarla.
- **Cuánto gasta.** Sale del uso que incluye tu plan, el mismo que gastan ChatGPT y los demás programas que conectes. Si se termina, VEIL lo dice y **Ver uso** abre la página donde se ve cuánto queda.
- **Qué guarda VEIL.** El permiso que da OpenAI y tu correo, para mostrarte con qué cuenta estás. El permiso se renueva solo; tras un mes sin usarlo, hay que volver a entrar.
- **Cómo se sale.** **Desconectar** lo borra de este equipo y le avisa a OpenAI. También podés quitar a VEIL desde los ajustes de ChatGPT.

## OpenRouter, con modelos gratis

Una cuenta gratis alcanza para empezar. OpenRouter junta modelos de muchas empresas y algunos no cuestan nada.

1. En **Servicio** elegí **OpenRouter** y pulsá **Continuar con OpenRouter**. También está el botón en la página del asistente.
2. Entrá o creá tu cuenta en su página y aceptá. No hay que copiar ninguna clave.
3. Volvé a VEIL. Queda elegido **Free Models Router**, que usa el modelo gratis que esté libre. Con **Elegir el modelo** pasás a otro.

- **Cuánto entra gratis.** Hasta 20 pedidos por minuto y 50 por día; 1000 por día si alguna vez compraste 10 créditos. Cuando se terminan, VEIL lo dice. [Los límites de OpenRouter](https://openrouter.ai/docs/api-reference/limits).
- **Qué pasa con lo que escribís.** Lo atiende la empresa de cada modelo, y las de los gratis pueden guardarlo para entrenar. Para algo privado, usá otro servicio.
- **Los que se pagan** salen de tu saldo en OpenRouter.

## NVIDIA

NVIDIA deja probar sus modelos con una clave gratis. Creala en [build.nvidia.com](https://build.nvidia.com) y pegala en **Personalización → Conexiones**.

Es una prueba: sus condiciones permiten solo evaluar, prohíben los datos personales y dicen que lo que escribas se usa para mejorar sus productos. Por eso con NVIDIA el asistente no puede leer tus notas, tu calendario ni tu equipo.

## Elegir el modelo

Tocá el nombre del modelo, arriba de la conversación, o entrá en **Personalización → Conexiones → Elegir el modelo**. La lista viene del servicio. Escribí «gratis» o «imágenes» para ver solo esos, o el nombre exacto de uno que no figure.

## Lo que guarda la conversación

- **De fábrica, nada.** Se va al cerrar VEIL.
- **Si encendés Guardar las conversaciones**, quedan las últimas cien en la carpeta `charlas` de tus datos, cifradas: solo se abren con tu cuenta de Windows. Apagarlo las borra.
- **Las imágenes** viajan al servicio más chicas y sin el lugar ni la fecha en que se sacaron.
- **Las páginas que escribe** se abren sin internet, en un proceso aparte. Necesitan WebView2, que Windows 11 ya trae.

## Buscar en internet y mirar el equipo

Son dos permisos aparte y vienen apagados. El asistente los pide la primera vez que hacen falta, o los encendés en **Personalización → Conexiones**. Si cambiás a otro servicio de internet, los vuelve a pedir.

**Buscar en internet**

| Con | Busca | Cuánto cuesta |
|---|---|---|
| ChatGPT con tu plan | ChatGPT | Gasta del uso de tu plan. En una cuenta de trabajo puede estar apagado |
| Tu clave de Claude o de OpenAI | El servicio | Cada búsqueda se cobra aparte de lo que preguntás. Mirá los precios de [Claude](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool) o de [OpenAI](https://developers.openai.com/api/docs/guides/tools-web-search) |
| Ollama u otra dirección | VEIL, en Wikipedia | Nada. No sirve para noticias ni precios |

- **Qué sale.** Solo lo que se busca, sin la conversación. Con Ollama u otra dirección, eso va a wikipedia.org.
- **Si antes leyó algo tuyo o del equipo**, te muestra el texto exacto de cada búsqueda y espera tu sí.
- **Las fuentes** quedan debajo de la respuesta. Una IA puede leer mal una página: si el dato importa, abrila.

**Mirar el equipo**

- **Qué lee.** La versión de Windows, el procesador, la memoria, los discos, las pantallas, la batería, si hay red y los programas que más gastan.
- **Qué no lee.** Tus archivos, los títulos de las ventanas, tu nombre, el del equipo, el de tu red o el de tus discos, ni direcciones.
- **Qué no hace.** Nada: no cierra programas, no borra y no cambia ajustes de Windows.
- **A dónde va.** Al servicio que elegiste. Con Ollama en este equipo, no sale.

## Hablarle al asistente

Necesita el asistente encendido, un micrófono y el reconocedor de voz, que se descarga una sola vez desde **Personalización → Conexiones → Hablarle al asistente**.

- **Tu voz no sale del equipo.** La entiende [TinyASR](https://github.com/dkaraush/tinyasr) acá mismo, sin internet. El audio está en la memoria mientras hablás y se descarta: no se guarda en ningún archivo. Al servicio que elegiste le llega el texto, igual que si lo hubieras escrito.
- **Cuándo oye.** Solo desde que pulsás el micrófono o `Ctrl + Alt + H` hasta que terminás la frase, y siempre se ve en pantalla. Cerrar la página o la isla, o bloquear el equipo, corta el micrófono. No hay una palabra que lo despierte. Con **Volver a escuchar después de contestar**, también oye después de cada respuesta; si no decís nada, se cierra.
- **Contestar un pedido hablando.** Si tiene que preguntarte algo y las respuestas en voz están encendidas, lo lee y podés decir «sí» o «no». Cualquier otra cosa no acepta nada.
- **La descarga.** Son 34 MB desde Hugging Face, de una versión fija que VEIL comprueba antes de guardar. Ocupa 39 MB en la carpeta `voz` de tus datos y se borra desde el mismo lugar.
- **La voz que contesta** la elegís en **Quién te contesta**, con un botón para escuchar cada una. De fábrica es la primera de Windows en tu idioma; si no hay, se agrega en **Configuración → Hora e idioma → Voz**.
- **Si no te oye**, revisá que Windows deje usar el micrófono: **Configuración → Privacidad y seguridad → Micrófono → Permitir que las aplicaciones de escritorio accedan al micrófono**.

### Voces naturales

Diez voces que suenan más a persona, cinco femeninas y cinco masculinas. No vienen con VEIL: se bajan desde **Personalización → Conexiones → Voces naturales**.

- **Qué se baja.** 498 MB, una sola vez: [Supertonic 3](https://huggingface.co/Supertone/supertonic-3), de Supertone, desde Hugging Face, y [ONNX Runtime](https://github.com/microsoft/onnxruntime/releases/tag/v1.32.0), de Microsoft, desde GitHub. Ocupan 417 MB en la carpeta `voz` de tus datos. VEIL comprueba cada archivo. Podés cancelar y seguir otro día desde donde quedó.
- **Cómo funcionan.** En tu equipo y sin internet: lo que dicen no sale de ahí. Hablan español, inglés, italiano, portugués y 27 idiomas más. Usan unos 500 MB de memoria mientras hablan, y la sueltan después.
- **Si tu equipo alcanza.** Al terminar la descarga, VEIL prepara unas frases sin que suenen y te dice si son para este equipo. Si es lento, te conviene una de Windows. **Medir de nuevo** repite la prueba.
- **Si algo falla**, contesta la voz de Windows y ves el motivo. Para volver a probar, elegí la natural otra vez. Necesitan Microsoft Visual C++, que casi todos los equipos tienen; si falta, aparece el botón para ir a su página.
- **La licencia.** Son gratis, también para trabajar, con [usos prohibidos](https://huggingface.co/Supertone/supertonic-3/blob/main/LICENSE) que figuran en el anexo A: por ejemplo, hacerse pasar por otra persona sin su permiso o difundir mentiras para dañar a alguien.
- **Borrarlas.** Con **Borrar**, en el mismo lugar.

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
| Lo que preguntás, esa conversación y lo que adjuntás. Si lo dejás hacer cosas en VEIL, también la hora, cómo se ve VEIL y los nombres de tus temas, fondos y automatizaciones | Al servicio de IA que elegiste. Con Ollama, a ningún lado | Al preguntar |
| Tus notas y tareas, tu calendario o cómo está este equipo, cada cosa con su permiso | Al mismo servicio. Con Ollama, a ningún lado | Cuando le hacen falta para contestarte |
| Lo que busca en internet, sin la conversación | Al mismo servicio, o a wikipedia.org con Ollama u otra dirección | Al buscar, si lo permitiste |
| Con ChatGPT, el permiso para usar tu plan y un número al azar que identifica a esta copia de VEIL | A OpenAI | Al conectar, al preguntar y al desconectar |
| El pedido a tu automatización | A la dirección que pegaste | Al correrla |
| La clave de n8n, para leer flujos y ejecuciones | A tu n8n | Cada dos minutos, si lo encendiste |
| El nombre del tema | Al servidor de ntfy | Mientras esté encendido |
