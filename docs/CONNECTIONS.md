# VEIL connections

[Guide](GUIDE.md) · [En español](CONEXIONES.md)

All of this comes turned off. Turn it on in **Personalization → Connections**. Keys and the inbox token stay in Windows Credential Manager, never in VEIL's files.

## n8n

**Let n8n tell VEIL things.** Your n8n has to run on this computer. Docker works too.

1. Turn on **Receive alerts from other programs**. VEIL only listens on `127.0.0.1:47600`.
2. Under **Copy the recipe for**, choose **n8n**. The steps for the node are copied: HTTP Request, `POST`, `http://127.0.0.1:47600/v1/news`, header authentication and a JSON body. From Docker the address is `http://host.docker.internal:47600/v1/news`.
3. **Test alert → Send one** takes the same path, so you know whether VEIL is receiving.

n8n Cloud can't reach your computer. Have it publish to an ntfy topic and ask VEIL to listen to it.

**Let VEIL run a workflow.** In n8n, make a Webhook node with the workflow active and copy the “Production URL”. In VEIL, **Another automation → Add**, paste it, choose a name and an icon, and try **Run now**.

**Let VEIL watch your workflows.** In n8n, Settings → n8n API, create a key that can read workflows and executions. In VEIL enter the address and the key, and turn on **Watch n8n workflows**. It looks every two minutes and tells you about new failures.

## What the inbox understands

Every request carries the header `Authorization: Bearer <token>`. It answers `{"ok":true}` or `{"ok":false,"error":"…"}`.

| Request | What it carries |
|---|---|
| `GET /v1/ping` | Nothing. Use it to test the token |
| `POST /v1/news` | An alert: `title` or `text`, and optionally `from`, `icon`, `color` (`#RRGGBB`), `link` (`https` only), `key` (replaces the previous one with the same key) and `stays` |
| `POST /v1/live` | Something in progress: `key`, `title`, `detail`, `progress`, `icon`, `color`, and `done` to finish. It goes away after 15 minutes without news |
| `POST /v1/claude` | Whatever a Claude Code hook sends, as is |

Icons: `bolt`, `bell`, `check`, `warning`, `error`, `info`, `code`, `mail`, `home`, `light`, `sync`, `download`, `calendar`, `music`, `star` and `cloud`.

From PowerShell, with the token saved in `VEIL_TOKEN`:

```powershell
$alert = @{ title = "Backup finished"; from = "Backup"; icon = "check" } | ConvertTo-Json
Invoke-RestMethod http://127.0.0.1:47600/v1/news -Method Post -ContentType "application/json; charset=utf-8" -Headers @{ Authorization = "Bearer $env:VEIL_TOKEN" } -Body ([Text.Encoding]::UTF8.GetBytes($alert))
```

It accepts up to 64 KB per request and 60 alerts per minute. What arrives is shown and nothing else: VEIL doesn't run what it receives, and a link only opens if you click it.

## What leaves your computer

| What | Where | When |
|---|---|---|
| What you ask, that conversation and what you attach. If you let it do things in VEIL, also the time and the names of your themes, wallpapers and automations | The AI service you chose. With Ollama, nowhere | When you ask |
| The request to your automation | The address you pasted | When you run it |
| Your n8n key, to read workflows and executions | Your n8n | Every two minutes, if you turned it on |
| The name of the topic | The ntfy server | While it is on |
