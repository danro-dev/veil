# VEIL connections

[Guide](GUIDE.md) · [En español](CONEXIONES.md)

All of this comes turned off. Turn it on in **Personalization → Connections**. Keys, the ChatGPT session and the inbox token stay in Windows Credential Manager, never in VEIL's files.

## ChatGPT with your plan

The assistant can use the ChatGPT you already pay for, without creating a key or paying extra.

1. In **Service**, choose **ChatGPT** and press **Continue with ChatGPT**. The button is on the assistant page too.
2. The OpenAI page opens in your browser. Sign in to your account and accept what it asks for. Your password never goes through VEIL.
3. Go back to VEIL. The first model in your plan is already chosen; **See the models…** switches to another one.

- **Which accounts work.** ChatGPT Plus and Pro. On a work account, the admin decides. OpenAI offers this connection as a preview and may change it.
- **What it uses.** It counts toward your plan's usage, the same one ChatGPT and any other app you connect use. If it runs out, VEIL says so and **Manage usage** opens the page that shows how much is left.
- **What VEIL keeps.** The permission OpenAI gives and your email, to show which account you're on. The permission renews itself; after a month without using it, you sign in again.
- **How to leave.** **Disconnect** deletes it from this computer and tells OpenAI. You can also remove VEIL in ChatGPT's settings.

## Search the internet and check the computer

These are two separate permissions, both off by default. The assistant asks the first time it needs them, or you can turn them on in **Personalization → Connections**. If you switch to another internet service, it asks again.

**Search the internet**

| With | Who searches | What it costs |
|---|---|---|
| ChatGPT with your plan | ChatGPT | It counts toward your plan’s usage. On a work account it may be turned off |
| Your Claude or OpenAI key | The service | Each search is billed on top of what you ask. See the prices for [Claude](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool) or [OpenAI](https://developers.openai.com/api/docs/guides/tools-web-search) |
| Ollama or another address | VEIL, on Wikipedia | Nothing. It’s no use for news or prices |

- **What it sends.** Only what is being searched, without the conversation. With Ollama or another address, that goes to wikipedia.org.
- **If it has already read something of yours or about the computer**, it shows you the exact text of each search and waits for your yes.
- **The sources** stay below the answer. An AI can misread a page: if the fact matters, open it.

**Check the computer**

- **What it reads.** The Windows version, processor, memory, disks, displays, battery, whether there’s a network, and the programs using the most.
- **What it doesn’t read.** Your files, window titles, your name, or the names of your computer, network or disks, or any addresses.
- **What it doesn’t do.** Anything: it doesn’t close programs, delete or change Windows settings.
- **Where it goes.** To the service you chose. With Ollama on this computer, it stays here.

## Talk to the assistant

It needs the assistant turned on, a microphone and the speech recognizer, which is downloaded once from **Personalization → Connections → Talk to the assistant**.

- **Your voice never leaves the computer.** [TinyASR](https://github.com/dkaraush/tinyasr) understands it right here, offline. The audio stays in memory while you speak and is discarded: it is never saved to a file. The service you chose gets the text, just as if you had typed it.
- **When it hears.** Only from the moment you press the microphone or `Ctrl + Alt + H` until you finish the sentence, and you can always see it on screen. Closing the page or the island, or locking the computer, cuts the microphone. There is no wake word. With **Listen again after answering**, it also hears after each answer; if you say nothing, it closes.
- **Answering a request by voice.** If it has to ask you something and spoken answers are on, it reads it and you can say “yes” or “no”. Anything else accepts nothing.
- **The download.** 34 MB from Hugging Face, from a fixed version that VEIL checks before saving. It takes 39 MB in the `voz` folder of your data, and you can delete it from the same place.
- **The voice that answers** comes from Windows. If there is none in your language, add one in **Settings → Time & language → Speech**.
- **If it doesn’t hear you**, check that Windows allows the microphone: **Settings → Privacy & security → Microphone → Let desktop apps access your microphone**.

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
| What you ask, that conversation and what you attach. If you let it do things in VEIL, also the time, how VEIL looks and the names of your themes, wallpapers and automations | The AI service you chose. With Ollama, nowhere | When you ask |
| Your notes and tasks, your calendar, or how this computer is doing, each with its own permission | The same service. With Ollama, nowhere | When it needs them to answer you |
| What it searches the internet for, without the conversation | The same service, or wikipedia.org with Ollama or another address | When it searches, if you allowed it |
| With ChatGPT, the permission to use your plan and a random number that identifies this copy of VEIL | OpenAI | When you connect, ask and disconnect |
| The request to your automation | The address you pasted | When you run it |
| Your n8n key, to read workflows and executions | Your n8n | Every two minutes, if you turned it on |
| The name of the topic | The ntfy server | While it is on |
