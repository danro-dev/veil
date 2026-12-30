# How to make a scene

A scene is a web page drawn behind the desktop icons. It lives in a folder, needs no library, and VEIL builds its controls for you.

**The short way:** Wallpapers → Scenes → **Create one**. VEIL copies a commented template to `escenas/`, opens `index.html` in Notepad and shows the scene in a window that reloads every time you save.

## The folder

```text
my-scene/
  escena.toml    description
  index.html     the page
  vista.jpg      640 × 360 thumbnail, required to share it
```

Allowed files: `html`, `js`, `mjs`, `css`, `json`, `txt`, `svg`, `png`, `jpg`, `jpeg`, `webp`, `gif`, `avif`, `woff`, `woff2`, `ttf`, `otf`, `mp4`, `webm`, `mp3`, `ogg`, `wav`, `glsl` and `wasm`. Up to 200 MB in total, with no shortcuts or links to other folders.

## The description

```toml
format = 1
id = "my-scene"           # lowercase, numbers and hyphens
name = "My scene"
author = "Your name"
version = "1.0"
entry = "index.html"      # index.html if missing
permissions = ["theme", "mouse"]
fps = 30                  # 15, 30 or 60

[[option]]
id = "strength"
label = "Rain strength"
kind = "range"
min = 0
max = 100
step = 1
value = 40
```

| `kind` | Control | What it takes |
|---|---|---|
| `range` | Slider | `min`, `max`, `step` and `value` |
| `toggle` | Switch | `value = true` or `false` |
| `choice` | Buttons | `items = [{ value = "thin", label = "Thin" }, …]` and `value` |
| `color` | Color field | `value = "#8fb8ff"` |
| `text` | Text field | `value`, up to 200 characters |
| `image`, `video` | File picker | `value = ""`. The page gets an address, never the path |

| Permission | What the page receives |
|---|---|
| `mouse` | Pointer moves over the desktop, as `pointermove` |
| `clicks` | Clicks. The person also has to turn them on, because the icons receive them too |
| `theme` | VEIL’s colors and whether it’s light or dark |
| `media` | What’s playing: title, artist, progress and cover |
| `system` | CPU, memory and battery |
| `spectrum` | 32 bars that follow the sound. The person turns this on too |

People see this list before turning the scene on. Ask only for what you use.

## What the page receives

VEIL adds the `veil` object before your code runs. Its names are in Spanish:

```js
veil.on('opcion',  o => {})  // an option changed: { id, value }
veil.on('tema',    t => {})  // theme: { fondo: background, texto: text, acento: accent, oscuro: dark }
veil.on('musica',  m => {})  // music: { titulo, artista, sonando: playing, avance: position, duracion, portada: cover }
veil.on('sistema', s => {})  // system: { cpu, memoria, bateria }, every 2 s
veil.on('ritmo',   r => {})  // rhythm: { bandas: 32 numbers from 0 to 1 }, 30 times a second
veil.on('pausa',   p => {})  // paused: { si: true or false }
veil.quieto                  // the person asked for less motion
veil.idioma                  // VEIL's language: 'en' or 'es'
veil.cuadros                 // current frames per second
```

You get the latest value of each as soon as you subscribe: there’s nothing to request.

- Use `requestAnimationFrame`. VEIL sets the frame limit and may lower it on battery.
- If `veil.quieto` is true, draw once and only draw again when something changes.
- Write song titles with `textContent`, never `innerHTML`: they come from other apps.
- A full-screen canvas costs per pixel. On a large display, draw at a lower resolution.

## What it can’t do

There’s no network permission. Anything outside your folder is refused: other pages, `file://`, new windows, downloads, dialogs, camera, microphone and location. It never receives the keyboard either.

The scene runs in `veil-scene.exe`, a separate process with a memory limit. If it stops responding for 8 seconds or goes over the limit, it’s closed. The third time within a minute it stays off and the Windows wallpaper shows. The bar and the dock keep working.

VEIL pauses it when a window covers the display. It closes it if it stays covered for a minute, with a full-screen game or video, when the session is locked, over a remote connection or on battery saver. Keep anything you want to save in `localStorage`.

## Share it

Pass on the folder. The other person uses **Bring in a folder…**; VEIL checks it and copies it. If they already had one with the same `id`, the old one goes to the Recycle Bin. There’s no online catalog.
