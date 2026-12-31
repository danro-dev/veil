# VEIL help

## I can’t find Safely eject USB or Processes

Right-click an empty spot on the bar and choose **Edit bar**. Drag the available modules onto the bar and save. If space is limited, search for them by name. Wait for Windows to confirm before unplugging a device.

## How do I quit an app from Processes?

Open **Processes**, right-click the app icon and choose **Exit** if available. Windows only shows hidden tray icons here. If an app is missing, right-click **Processes** to access Task Manager.

## My wallpaper videos won’t play

Open **Wallpapers → Videos**. If it says it’s paused, the reason is right there: a window covering it, the battery, a remote session. If a file is listed as one that couldn’t be played, it also says why. When a codec is missing, install the one it names from the Microsoft Store (HEVC, AV1 or VP9) or convert the file to H.264. VEIL must stay open.

## I want the Windows taskbar back

VEIL doesn’t touch your Windows taskbar until you choose to hide it. Any of these brings it back:

1. **Ctrl + Alt + Shift + T**. It works even if VEIL isn’t responding.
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
| `voz` | The speech recognizer, if you downloaded it |
| `cache` | Thumbnails and lists that can be made again |
| `veil.log` | Errors, if there were any |

VEIL has no account, sends no statistics and doesn’t connect to the internet out of the box. Weather, calendar subscriptions, the assistant and automations do, only if you turn them on. The speech recognizer is downloaded once, if you ask for it, and then works offline. **Personalization → Privacy** lists each thing it reads, lets you turn it off, and deletes what was saved.

## Something is wrong

- **I want another language.** **Personalization → Home → Language · Idioma**: English or Español. It changes right away.
- **It won’t open.** Open it again from the Start menu. After a second failure within a minute it enters safe mode, with factory settings and without touching yours. After the third it stops trying.
- **A change went wrong.** Press `Ctrl + Z` in Personalization. If the settings file was damaged, the logo shows **!**: click it to recover the last valid copy.
- **The logo shows ! after a Windows update.** A part of Windows changed and VEIL stopped using it. **Personalization → Advanced** says which one and what it uses instead.
- **I can’t see the dock.** With **Hide when covered** it steps aside when a window takes its place: move the pointer to the bottom edge and leave it there for a moment. Opening VEIL again also shows it for a few seconds.
- **I opened a new version.** It replaces the one that was open. **About VEIL** tells you which one you have.
- **A Windows shortcut takes a while to open.** If another app is holding down Alt, Ctrl, Shift or Windows, as some dictation programs do, VEIL waits until it lets go and tells you.
- **Music, notifications or the tray don’t show up.** Check their switch in **Personalization → Privacy**. Some apps don’t publish what they play.
- **The assistant says it can’t search the internet.** On a work account, the admin may have it turned off; with a key, check the service’s page. With Ollama or another address it only searches Wikipedia: no news or prices.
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

- **Update:** run the new installer on top. Your settings are kept. For the portable copy, replace `veil.exe` and `veil-scene.exe` while VEIL is closed.
- **Uninstall:** Windows Settings → Apps → Installed apps → VEIL. The Windows taskbar comes back first. Your settings are kept unless you say otherwise. To remove the portable copy, exit VEIL and delete its folder.

VEIL isn’t signed. If you downloaded it, Windows may say it doesn’t recognize the program: check that the file matches `SHA256.txt`.
