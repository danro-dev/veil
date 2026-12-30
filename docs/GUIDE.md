# VEIL guide

Everything you can do, with its gestures and shortcuts. If something fails, start with [Help](HELP.md).

[Basics](#basics) · [Launcher and search](#launcher-and-search) · [Personalization](#personalization) · [Wallpapers and scenes](#wallpapers-and-scenes) · [Widgets and idle view](#widgets-and-idle-view) · [Controls, spaces and rules](#controls-spaces-and-rules) · [Top bar and getting Windows back](#top-bar-and-getting-windows-back)

## Basics

**Ctrl + Alt + O** opens the overview on the display of the active window, even if the dock is hidden. Just type to mix windows, apps and actions. “Switch to” focuses a window that’s already open and “Open” starts the app.

**Ctrl + Alt + F6** enters the bar with the keyboard and, pressed again, the dock. Arrow keys to move, Enter to use, the Menu key for options and Esc to go back. The bar, the dock, the menus, the panels and the widgets tell Narrator their name and state.

**Music** appears in the bar when an app publishes what it’s playing to Windows. Click the cover to see the controls and jump ten seconds back or forward. The wheel over the song changes that app’s volume. Choose Automatic, Always or Never in Personalization → Music. In automatic, videos that were already paused when VEIL opened stay hidden.

| Gesture | Result |
|---|---|
| Click the logo / right-click it | Launcher / menu with Personalization, search, Windows tasks, power and exit |
| Right-click the ends or the separator of the dock | Dock menu, with icon size |
| Right-click an empty spot on the bar | Bar menu: height, shape, modules and Edit bar |
| Ctrl + wheel over the dock / Shift + wheel | Icon size / move the dock up or down |
| Ctrl + wheel over the top bar / Shift + wheel | Bar height / size of its icons |
| Click Search | Overview |
| Click the clock / right-click it | Calendar / seconds, format, date, second time zone, timer and keep awake |
| Ctrl + K in any panel | Search VEIL’s actions |
| Click an app | Open, minimize, focus or switch between its windows |
| Right-click an app | Open windows, recent files, new window, folder, display, pin and close |
| Shift + click or middle click | Ask for another instance; the app decides whether it allows it |
| Ctrl + Shift + click | Ask to open it as administrator, with the Windows verb `runas` |
| Ctrl + click | Go through grouped windows |
| Hold the pointer over an app | Thumbnails of the group. Wheel to page, × to ask it to close |
| F6 in a panel or the overview | Open a native menu with the names of the actions and results |
| Drag between pinned apps | Reorder, in VEIL only |
| Wheel over the dock | Go through the icons when they don’t fit |
| Tab / Shift + Tab | Change category in the search |
| → or Ctrl + Enter on a result | More actions: administrator, folder, pin, copy path, close or move to another display |
| Arrow keys, wheel, Page Up / Page Down | Go through results or pages of six thumbnails |
| Enter / Esc | Confirm / cancel and go back to the window you came from |
| Clear the search | Go back to the earlier selection if it’s still there |

## Launcher and search

**Clicking the logo** opens the launcher with every installed app, the pinned ones and the ones you use most. Type at any time to search; clear it to go back to the same tile. Drop an app on another to make a folder, or on the dock to pin it. `Alt` with a letter jumps to that letter. If you’d rather have the logo open the overview or Personalization, change it in **Personalization → Search**, along with the style, the columns and the size.

The search understands initials (`vsc`), skipped letters and typos (`spotfi`), and sorts by what you open most. A sign at the start changes what it does:

| You type | Result |
|---|---|
| `=200 + 10%`, `=5 km to mi` | Math and conversions. Enter copies the result |
| `>` | VEIL and Windows actions |
| `/report`, `//text` | Files by name or by content, using the Windows index |
| `@` | Windows by display, with a thumbnail |
| `:heart` | Emoji and symbols |
| `?` | Search the web, only once you confirm |

**Clipboard** and the **window switcher** are off by default. The first keeps in memory the last 50 texts you copied, skips what apps mark as private, and is erased when you lock the session or exit. The second uses `Alt + Space`, held down. `Win + V` and `Alt + Tab` still belong to Windows.

To record a combination, open Personalization → Shortcuts and press Record. Use Ctrl or Alt with a letter, a number, F1–F24, an arrow key or a sign. Shift is optional. Esc cancels. Ctrl + Alt + / shows the current combinations. The [hotkeys] table accepts identifiers from the catalog and keeps the earlier combination if Windows rejects the change.

Settings are saved in `config.toml`, with copies in the `copias` folder. If the file is damaged, open Personalization to see the error or recover the last valid copy. In Advanced you can review the diagnostics before copying them. Safe mode starts after the second failure within a minute, and the third stops the automatic restart.

To measure for a minute, use the argument --medir 60 --aislado target/prueba. The medicion.toml report has CPU, private memory, graphics resources and drawing times. Percentiles are included only if there were samples. While measuring, widgets are drawn even when a window covers them, to count the worst case.

## Personalization

**Right-click the logo → Personalization**, or the gear in the bar, opens thirteen sections and a search. Type “glass”, “borders” or “clock” and Enter takes you to the setting. Sliders show the change while you drag them and save when you let go; **Esc** cancels. The − and + buttons take exact steps, and the wheel works over every slider too.

A dot marks what you changed; click it to go back to the factory value. **Ctrl + Z** undoes and **Ctrl + Y** redoes the last 20 changes.

- **Home**: language, profiles and what’s in use. **Boost**, **Glass**, **Focus** and **Touch** change everything at once without touching pinned apps or shortcuts. You can save your own with a name and switch from the logo’s right-click menu.
- **Appearance**: nine themes including Kawaii · Sakura. Hover to preview and click to select. Choose light or dark by hand, follow Windows or set a schedule. Adjust wallpaper colors, borders, shadow, font and text size. **Export theme** makes a `.veiltema` file to share; when you import one you see the before and after.
- **Dock**: quick sizes, measures that move together, edge of the screen, alignment, reserved space, and the icon and name of each app. Click the number of a measure to type it. With distance 0 the dock touches the edge.
- **Bar**: **Curve**, **Floating** or **Straight** shape, height, icon size, curve and modules. The curve hugs the corners of the screen and lets clicks through to the window under it.
- **Menus**: density, icons, shortcuts, submenu delay and the content of each one. Click a row to hide it, drag it to move it, or add a program of your own.
- **Widgets**: add them, move them, their options and the idle view.
- **Controls**: tiles, volume and brightness indicator, workspaces, notifications, hot corners, games and rules.
- **Privacy**: what VEIL reads, a switch for each thing, **Turn everything off** and deleting your data. What’s saved stays in your folder and nothing leaves the computer.
- **Music**, **Search**, **Shortcuts** and **Displays** hold the rest. **Advanced** has opening VEIL with Windows, the welcome, the diagnostics and **About VEIL**.

**Edit bar** lets you drag the modules between left, center and right. The ones you drop outside stay available, along with a second clock, CPU and memory, separator, space and fixed text. With the keyboard: arrow keys to choose, Alt and arrow keys to move, Delete to remove and Enter to save.

- **Safely eject USB** opens Safely Remove Hardware. Select the device and wait for Windows to confirm before unplugging it. Right-click for USB settings.
- **Processes** shows processes in your session without a visible main window, sorted by working set. Minimized apps still have a window. The list includes helper processes and may differ from Task Manager categories. Press **Update** for a fresh snapshot. A dash means Windows did not report memory usage. Right-click to open Task Manager.

Personalization and Wallpapers stay centered on the same display as you switch between them.

**Blur the background** blurs live what’s behind the dock, the bar and the panels. **Glass tint** sets how much color goes on top: less tint lets more through and takes contrast away from the text. If Windows has **Transparency effects** turned off, is saving battery or uses high contrast, the backgrounds are solid and Dock shows **Opacity** instead.

**Original sizes** resets the sizes without touching colors or pinned apps. Animations can be turned off in Appearance, and they’re off when Windows has animation effects turned off.

## Wallpapers and scenes

**Personalization → Appearance → Wallpapers**, the image icon in the panels, or “wallpapers” in the search.

- **Images.** Add your folders: VEIL only reads them. Click an image and the dock and the panels take its colors so you can see how it looks; the desktop only changes with **Apply**. You can choose the display and the fit, and blur or darken the image.
- **Slideshow.** Pick a folder, interval and order, then press **Start**. If VEIL finds MP4, M4V or WebM files up to three subfolders deep, it cycles through those videos only using WebView2. Confirm the trial behind desktop icons. Otherwise Windows cycles through photos even after VEIL closes. You can also schedule up to four images by time of day.
- **Go back to my previous one** recovers the wallpaper from before the first change.
- **Scenes.** Animated wallpapers that react to the pointer, the music or the theme: Aurora, Constellation, Rain on the window, Clock, Vinyl, Waves, Depth and Video. Each one shows what it receives and how much it uses. **In a window** shows it without touching the desktop. The first time you turn one on, it’s tried for 15 seconds behind the icons and removes itself if you don’t confirm.

Scenes pause when a window covers them and close with games, a locked session or battery saver. They have no network and never receive the keyboard. If you already use LiveWall or another animated wallpaper program, close it first. [How to make your own](SCENES.md).

## Widgets and idle view

The bar calendar follows the first Calendar widget. Its gear opens that widget’s settings or the widget gallery if you haven’t added one yet.

Hover over an icon for a description. Calendar options let you choose the first weekday, show the year, weekday names and adjacent dates, highlight weekends, style today’s marker and resize the numbers.

**Personalization → Widgets**, or right-click the logo → **Widgets**. Click the one you want and it appears on the desktop: clock, calendar, music, system, battery, notes, tasks, quick links, photos, countdown or a scene. **Move and arrange** lets you place them: move them with the mouse or the arrow keys and resize them from the corner. Right-click one for its options.

Widgets stay under your windows and remain visible with `Win + D`. Notes and tasks are text files in the `notas` folder: removing the widget doesn’t delete them.

**Idle view**: the time, the music and whatever you choose, full screen. Open it from the logo’s right-click menu or have it start after a few minutes without use; it doesn’t start on its own by default. A key, a click or moving the mouse closes it. It doesn’t protect your session: if you want Windows to ask for the password when you return, set **Lock** in “On return”. It can also be your screen saver: VEIL prepares the file and you choose it in the Windows panel.

## Controls, spaces and rules

Right-click the sound icon in the bar → **Controls**, or search for “controls”: Wi-Fi, Bluetooth, night light, airplane mode, dark mode, volume and real brightness. The body of each tile changes the state and the arrow opens the details. The ones with **↗** open Windows. **Mixer** shows the volume of each app.

- **Bluetooth.** The arrow on the tile shows your devices. **Connect** and **Disconnect** work for audio devices; the rest connect on their own when you turn them on. **Find new ones** looks for new devices: if they ask for a number, check that it’s the same on both.
- **Output and microphone.** Choose where sound plays and where you’re heard from, in their tile or in the mixer.
- **Workspaces.** Arrange your windows, **Save as a space**, and from then on one button opens and places them the same way. It doesn’t save titles or documents. **Undo** puts each window back in its place. The same page has halves, thirds, quarters and main with stack.
- **Rules.** “When this happens, do that”: a profile at night; no dock on low battery. There are four examples, turned off. When a rule ends, things go back to how they were, and anything you change by hand wins.
- **Notifications.** The ones from Windows, together and by app. They’re off by default; VEIL doesn’t save them or show pop-ups of its own.
- **Folders, Recycle Bin, separators and actions** in the dock: right-click its background → **Add to dock**. A folder opens right there, newest first.
- **Timer**, **pomodoro** and **keep awake**: right-click the clock. Whatever is running shows under the time.
- **Color picker** and **quick note**: from the search, or with the shortcut you give them.
- **Hot corners**: choose what each one does in **Personalization → Controls**.
- **Games and presentations.** VEIL hides and stops drawing in full screen. You can pick apps that trigger this in a window too.

Arranging windows with `Ctrl + Alt` and the arrow keys is off by default, because VS Code and the JetBrains editors use those keys. Windows still shows its own volume indicator: it can’t be turned off.

## Top bar and getting Windows back

The top bar goes from edge to edge. It’s 22 units tall, multiplied by the display scale: 28 pixels at 125%. Leave **Reserve space** on so that maximized apps sit under it. With **Hide when covered**, in the dock menu, the dock steps aside only when a window takes its place, maximized or not, and comes back once it’s free. To see it sooner, move the pointer to the bottom edge and leave it there for a moment.

- **Center**: each icon is a window. Leave the pointer over it to see its title. Click to activate it. Right-click to see them all. The clock opens the calendar.
- **Right**: network opens VEIL’s Wi-Fi panel. For saved networks you can ask Windows to connect. New ones go through Settings. Windows may require location permission to list networks. Wheel over the sound icon to change the volume, click to mute and right-click for the controls. The gear opens the settings; right-click shows the desktop.
- **Hide the Windows taskbar** (`replace_taskbar`, off by default): while VEIL is open, a second process of the same program saves the earlier state in `veil.taskbar.state`, asks for auto-hide and hides the taskbars. Explorer keeps running. This also affects secondary displays.
- **Recovery**: `Ctrl + Alt + Shift + T`, right-click the logo → **Bar → Show it again**, or `Restore taskbar.cmd`. If both processes ended, run the file from the same folder before deleting the state. While VEIL is running, recovery turns the preference off. On a normal exit the taskbar is restored and the preference is kept for next time.
- **Tray** depends on the controls Explorer exposes. If they’re hidden, the panel offers local shortcuts and an option to recover other programs’ icons. [Coverage and limits, in Spanish](desarrollo/BARRA-WINDOWS.md).
- Search for “reserve”, “group”, “alignment”, “seconds”, “touch” or “displays” in the overview to change those settings. Reserved space and multiple displays are experimental and start turned off.

The first time it starts, VEIL creates `config.toml` from the built-in `config.example.toml`. Changes made in the panels are saved in `config.toml` and replace its comments. It’s a local file excluded from Git: it may contain personal paths. The top bar is optional.
