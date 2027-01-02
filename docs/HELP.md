# VEIL help

## I can’t find Safely eject USB or Processes

Right-click an empty spot on the bar and choose **Edit bar**. Drag the available modules onto the bar and save. If space is limited, search for them by name.

## A USB stick says it’s in use

Some program has a file from it open, and pulling it out like that can damage it. VEIL shows which one when Windows tells. Save, close it and press **Retry**. If no name shows up, also close any Explorer windows that are on that device and wait a few seconds: sometimes it’s the antivirus checking it.

If it isn’t in the list, Windows doesn’t treat it as a drive you can remove. Phones, keyboards and mice aren’t there: just unplug them.

## How do I mute from the bar?

Right-click the volume → **Mute**. If you’d rather have a click mute, as before, open **Personalization → Bar**, press the clicks button in the **Sound** row and choose **Mute or unmute sound** under **Left click**.

## How do I quit an app from Processes?

Open **Processes**, right-click the app icon and choose **Exit** if available. Windows only shows hidden tray icons here. If an app is missing, right-click **Processes** to access Task Manager.

## An HTML wallpaper looks broken or doesn’t respond

Open **Wallpapers → Scenes** and choose the wallpaper. If its page shows **What it’s missing**, it’s asking for files it doesn’t have. Files from the internet never arrive, because scenes have no network: download them, save them in the scene’s folder and replace each address in the page with the file’s name.

If it doesn’t follow the mouse or take clicks, check **Interactive** on the same page. Clicks only arrive from the empty desktop. With animations off, you see a still picture.

## My wallpaper videos won’t play

Open **Wallpapers → Videos**. If it says it’s paused, the reason is right there: a window covering it, the battery, a remote session. If a file is listed as one that couldn’t be played, it also says why. When a codec is missing, install the one it names from the Microsoft Store (HEVC, AV1 or VP9) or convert the file to H.264. VEIL must stay open.

## I still see the Windows taskbar

Right-click the logo → **Bar → Hide the Windows taskbar**. VEIL doesn’t hide it until you ask.

If you already did and it’s still there, open **Personalization → Advanced**: it tells you why it couldn’t, and **Try again** gives it another go. VEIL retries several times by itself, and your choice is never lost.

## There’s a gap under the dock

That’s the dock’s own distance. In **Personalization → Dock → Against the edge**, choose **Attached**. If the gap is as tall as the Windows taskbar, copy the diagnostics from **Advanced** and [open an issue](https://github.com/danro-dev/veil/issues).

## VEIL doesn’t open when I turn on the computer

Turn on **Personalization → Advanced → Open VEIL with Windows**. VEIL opens as soon as you sign in, with a Windows task that belongs to your user only. It isn’t listed in the Startup tab of Task Manager: the same switch turns it off.

## I want the Windows taskbar back

VEIL doesn’t touch your Windows taskbar until you choose to hide it. Any of these brings it back:

1. **Ctrl + Alt + Shift + T**. It works even if VEIL isn’t responding. If another app already uses that shortcut, it’s **Ctrl + Alt + Shift + B**; Advanced tells you which one you got.
2. Right-click the logo → **Bar → Show it again**.
3. Double-click `Restore taskbar.cmd` in the program folder.
4. Quit VEIL: the taskbar comes back on its own.

If VEIL closes because of an error, a second process brings the taskbar back right away. If both close at once, it comes back when you open VEIL or run `Restore taskbar.cmd`.

If the taskbar hides by itself and you don’t want that: Windows Settings → Personalization → Taskbar → Taskbar behaviors → **Automatically hide the taskbar**.

## Where my data is

| Copy | Program | Settings and data |
|---|---|---|
| Installed | `%LOCALAPPDATA%\Programs\VEIL` | `%LOCALAPPDATA%\VEIL` |
| Portable | The folder where you extracted it | The same folder |

Paste that path into File Explorer to open it.

| File or folder | What it holds |
|---|---|
| `config.toml` | All your settings |
| `copias` | Earlier versions of your settings |
| `temas`, `perfiles`, `escenas`, `iconos` | The themes, profiles, scenes and icons you made or added |
| `notas` | Notes and tasks from the widgets, as plain text |
| `uso.toml` | Which apps you open most, to sort the search |
| `charlas` | Your conversations with the assistant, encrypted, if you chose to save them |
| `voz` | The speech recognizer and the natural voices, if you downloaded them |
| `cache` | Thumbnails and lists that can be made again |
| `veil.log` | Errors, if there were any |

VEIL has no account and sends no statistics. Out of the box it connects for one thing only: asking GitHub, once a day, whether there’s a new version. It sends nothing of yours, and you can turn it off in **Personalization → Advanced**. Weather, calendar subscriptions, the assistant and automations connect only if you turn them on. The speech recognizer and the natural voices are downloaded once, if you ask for them, and then work offline. **Personalization → Privacy** lists each thing it reads, lets you turn it off, and deletes what was saved.

## Something is wrong

- **I want another language.** **Personalization → Home → Language · Idioma**: English or Español. It changes right away.
- **It won’t open.** Open it again from the Start menu. After a second failure within a minute it enters safe mode, with factory settings and without touching yours. After the third it stops trying.
- **A change went wrong.** Press `Ctrl + Z` in Personalization. If the settings file was damaged, the logo shows **!**: click it to recover the last valid copy.
- **I can’t find the Personalization window.** Click **VEIL** in the dock or the gear in the bar: it comes back even if it was minimized. If you left it on a display that’s no longer connected, it opens on another one.
- **The logo shows ! after a Windows update.** A part of Windows changed and VEIL stopped using it. **Personalization → Advanced** says which one and what it uses instead.
- **I can’t see the dock.** With **Hide when covered** it steps aside when a window takes its place: move the pointer to the bottom edge and leave it there for a moment. Opening VEIL again also shows it for a few seconds.
- **I opened a new version.** It replaces the one that was open. **About VEIL** tells you which one you have.
- **A Windows shortcut takes a while to open.** If another app is holding down Alt, Ctrl, Shift or Windows, as some dictation programs do, VEIL waits until it lets go and tells you.
- **Music, notifications or the tray don’t show up.** Check their switch in **Personalization → Privacy**. Some apps don’t publish what they play.
- **The assistant says it can’t search the internet.** On a work account, the admin may have it turned off; with a key, check the service’s page. With Ollama or another address it only searches Wikipedia: no news or prices.
- **The assistant says the free requests ran out.** OpenRouter gives you 50 a day with the free models. They come back the next day. Until then, you can choose another service in **Personalization → Connections**.
- **A free answer is slow or fails.** Free models get crowded. Ask again with the arrows, or press the model’s name and choose another.
- **With NVIDIA it can’t read my notes or my calendar.** That’s on purpose: it’s a trial key, and its terms forbid personal data.
- **I can’t open the page it made.** It needs WebView2, which Windows 11 already includes. If it’s missing, VEIL says so.
- **I don’t want the mascot.** In **Personalization → Connections → Who helps you**, choose the logo or an icon.
- **The assistant doesn’t hear me.** Check that Windows allows the microphone: **Settings → Privacy & security → Microphone**, with desktop apps allowed. VEIL uses the default microphone, which you choose in **Output and microphone**.
- **I want to tell someone what happened.** **Advanced → Diagnostics** shows the text before copying it. Nothing is sent on its own.
- **I want to start over.** Quit VEIL and rename `config.toml`. The welcome comes back the next time you open it.

## Using it with the keyboard or a screen reader

- **Ctrl + Alt + F6** enters the bar. Press it again, or Tab, to go to the dock. Arrow keys to move, Enter to use, the Menu key for options and Esc to go back to your window.
- **Ctrl + Alt + O** opens the search. Type and choose with the arrow keys.
- **Tab** goes through the controls of a panel. Change a slider with its − and + buttons, or by typing the number.
- **Ctrl + Alt + /** shows every shortcut. You can change them in **Personalization → Shortcuts**.
- Text size is in **Personalization → Appearance**. VEIL respects the high contrast, animation and transparency settings in Windows.

## Update and uninstall

- **Update:** VEIL does it by itself. Once a day it looks for a new version, downloads it and installs it while you’re not using the computer: it closes and comes back in a few seconds, with your settings. It waits if there’s a timer, a conversation with the assistant or something half edited. To do it right away, **Personalization → Advanced → New version**; the switch next to it turns it off. On a metered connection it downloads nothing unless you ask.
- **If the new version doesn’t open,** VEIL goes back to the one you had, tells you why in **Advanced**, and doesn’t install it again on its own.
- **Update by hand:** run the new installer on top. For the portable copy, replace `veil.exe` and `veil-scene.exe` while VEIL is closed. You need to do this once if you have 1.3.0 or earlier, which don’t update themselves.
- **Uninstall:** Windows Settings → Apps → Installed apps → VEIL. The Windows taskbar comes back first. Your settings are kept unless you say otherwise. To remove the portable copy, exit VEIL and delete its folder.

VEIL isn’t signed. If you downloaded it, Windows may say it doesn’t recognize the program: check that the file matches `SHA256.txt`.
