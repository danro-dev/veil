# VEIL guide

Everything you can do, with its gestures and shortcuts. If something fails, start with [Help](HELP.md).

[Basics](#basics) · [Launcher and search](#launcher-and-search) · [Personalization](#personalization) · [Calendar](#calendar) · [Island](#island) · [Weather, assistant and connections](#weather-assistant-and-connections) · [Wallpapers and scenes](#wallpapers-and-scenes) · [Widgets and idle view](#widgets-and-idle-view) · [Controls, spaces and rules](#controls-spaces-and-rules) · [Top bar and getting Windows back](#top-bar-and-getting-windows-back)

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
| Click the clock / right-click it | Calendar / seconds, format, date, second time zone (search by country, city or “+2”), timer and keep awake |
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

**Right-click the logo → Personalization**, or the gear in the bar, opens sixteen sections and a search. Type “glass”, “borders” or “clock” and Enter takes you to the setting. Sliders show the change while you drag them and save when you let go; **Esc** cancels. The − and + buttons take exact steps, and the wheel works over every slider too.

Personalization is a window like any other. Drag it by the top, stretch it from an edge, minimize it, or maximize it by double-clicking the title. It shows up in the dock as **VEIL** and in the Windows taskbar, stays open while you use something else, and comes back where you left it, at the same size. If you make it narrow, the list of sections turns into icons. When it’s in front, the gear minimizes it.

A dot marks what you changed; click it to go back to the factory value. **Ctrl + Z** undoes and **Ctrl + Y** redoes the last 20 changes.

- **Home**: a view of your desktop as it is now, shortcuts to what people change most, language and profiles. **Boost**, **Glass**, **Focus** and **Touch** change everything at once without touching pinned apps or shortcuts. You can save your own with a name and switch from the logo’s right-click menu.
- **Appearance**: twenty-six themes: glass, soft, light and dark. Hover to preview and click to select; **Surprise me** puts together a combination you can undo. **Duplicate and edit** copies the theme and lets you change its colors and see them right away. Under **Material** you choose the glass, its shine and how vivid the colors behind it look; under **Icons**, the style, shape and color of the plates, and under **Icon and name** you can change a single app. A theme can bring an ornament: bows, hearts, petals, stars or sparkles. You can also set light or dark mode by hand, like Windows or on a schedule, plus borders, shadow and type. **Export theme** makes a `.veiltema` file to share; when you import one you see the before and after.
- **Dock**: quick sizes, measures that move together, edge of the screen, alignment, reserved space, and the icon and name of each app. Click the number of a measure to type it. With distance 0 the dock touches the edge.
- **Bar**: **Curve**, **Floating** or **Straight** shape, height, icon size, curve and modules. The curve hugs the corners of the screen and lets clicks through to the window under it.
- **Menus**: density, header, quick buttons, highlight of the row under the pointer, icon color, shortcuts, submenu delay and the content of each one. Click a row to hide it, drag it to move it, or add a program of your own.
- **Widgets**: add them, move them, their options and the idle view.
- **Island**, **Calendar and weather** and **Connections** are explained further down.
- **Controls**: tiles, volume and brightness indicator, workspaces, notifications, hot corners, games and rules.
- **Privacy**: what VEIL reads, a switch for each thing, **Turn everything off** and deleting your data. What’s saved stays in your folder. Out of the box VEIL uses the internet only to know whether there’s a new version. Weather, subscribed calendars, the assistant and connections use it if you turn them on, and so do the speech recognizer and natural voices downloads, if you ask for them.
- **Music**, **Search**, **Shortcuts** and **Displays** hold the rest. **Advanced** has **Update VEIL automatically**, which you can turn off, opening VEIL with Windows, the welcome, the diagnostics and **About VEIL**.

**Edit bar** lets you drag the modules between left, center and right. The ones you drop outside stay available, along with a second clock, CPU and memory, separator, space and fixed text. With the keyboard: arrow keys to choose, Alt and arrow keys to move, Delete to remove and Enter to save.

- **Safely eject USB** shows your USB sticks, drives and cards, each with its own **Eject** button. When it says “You can unplug it now”, unplug it. If it’s in use, it tells you which program is using it: close it and press **Retry**. Right-click for USB settings.
- **Processes** opens hidden Windows tray icons. Click or double-click an icon to open the app, depending on the app. Right-click its icon for options like **Show** or **Exit** when available. Right-click **Processes** to see processes without a visible main window, their PIDs and working sets, **Update**, and a shortcut to Task Manager.

**Wallpapers** opens in the same window as Personalization.

**Blur the background** blurs live what’s behind the dock, the bar and the panels. **Glass tint** sets how much color goes on top: less tint lets more through and takes contrast away from the text. If Windows has **Transparency effects** turned off, is saving battery or uses high contrast, the backgrounds are solid and Dock shows **Opacity** instead.

**Original sizes** resets the sizes without touching colors or pinned apps. Animations can be turned off in Appearance, and they’re off when Windows has animation effects turned off.

## Calendar

Click the time on the bar to see the month. Click a day to see its events, and **Make larger** to open the full page, with month, week and agenda views.

**Adding an event.** Type it the way you’d say it at the top right: “Dentist tomorrow 3:30pm for an hour at Downtown”, “Gym Monday and Wednesday 7am”, “Ana’s birthday March 12”. VEIL shows what it understood as you type; press Enter to save it. You can also double-click a day or drag across the week. The same works from the search box.

**Keyboard:** arrow keys move between days, `T` today, `N` new, `Q` quick event, `M`, `W` and `A` for Month, Week and Agenda, `Delete` to delete and `Ctrl + Z` to undo.

**Seeing your Google, Outlook or iCloud calendar.** In **Personalization → Calendar and weather → Subscribe to one**, paste the secret address in iCal format. In Google it’s in the calendar’s settings, under “Integrate calendar”. It’s read-only and updates every 15 minutes.

**Your events are yours.** They stay on your computer, in the data folder, as `.ics` files any calendar can open.

## Island

The black shape at the top center shows what is going on: your song, a timer, your next meeting or a task another program is running. When something arrives it grows, tells you, and shrinks back.

Hover to peek and click, or press `Ctrl + Alt + I`, to open it. **Esc** closes it. Inside there are six tabs:

- **Now**: music, timer, next event, weather and quick buttons.
- **Notifications**: what arrived, grouped, with **Do not disturb** for a while or on a schedule.
- **Agenda**: what comes next, with a button to join the meeting.
- **Assistant**: ask without leaving your window.
- **Connections**: run your automations and see how they went.
- **Shelf**: drop files there to keep them at hand and drag them out wherever you need them. They are not copied or moved.

In **Personalization → Island** you choose whether it hangs from the edge or floats, its color, its size, what it shows, what it tells you about and whether it hides when there is nothing to show. You can turn it off there too.

The color can be **Black**, **Like the bar**, which copies its tone and transparency, or **Glass**. With Black and Glass, **Island opacity** decides how much of what is behind shows through. If a word would stop being readable, VEIL uses a little more color than you asked for.

## Weather, assistant and connections

All three come turned off, because they use the internet. Each one says what it sends before you turn it on.

### Weather

In **Personalization → Calendar and weather** type your city and pick it. The weather shows up in the bar, the island and its widget; one click opens the page with the next hours and the week. It can also tell you before it rains. VEIL never finds out where you are: it only uses the city you picked.

### Assistant

**Next to the house.** The assistant icon opens its panel on the left, full height, and another click closes it. Pin it from the top to keep it open while you work in another window; if something goes full screen, it steps aside and comes back afterwards. In **Personalization → Connections → Where it opens** you can move it to the right or the middle. Right-click the icon for its settings. If you don’t want it on the bar, take it out in **Edit bar**.

**With your ChatGPT plan, no key needed.** Press **Continue with ChatGPT**, sign in to your account on the OpenAI page and accept. VEIL never sees your password. It takes ChatGPT Plus or Pro, and what you ask counts toward the same usage as ChatGPT: **Manage usage** shows how much is left. [How it works and how to disconnect](CONNECTIONS.md#chatgpt-with-your-plan).

**Free, with OpenRouter.** Press **Start free with OpenRouter**, sign in on their page and accept. You get up to 50 requests a day with the free models, with no key to copy. [What happens to what you write](CONNECTIONS.md#openrouter-with-free-models).

**With another service.** Your Claude, OpenAI or NVIDIA key, any address that speaks like OpenAI, or a model on your computer with Ollama, with no internet, work too. Choose it in **Personalization → Connections**. The key and the session stay in Windows Credential Manager and never in VEIL's files.

**Vel and Tul.** A robot and a cat. The one you choose lives in the bar and helps you in its panel: it waves, listens, thinks and celebrates. Click it. Change it in **Personalization → Connections → Who helps you**, where you’ll also find the logo and a still icon.

**The conversation.** Answers come with tables, colored code and formulas. Press the model’s name at the top to change it. The pencil edits a question; the arrows ask for another answer, from another model too. Paste or drag a picture to ask about it. The clock at the top opens past conversations, if you choose to save them.

**Something to look at.** “Make me a tip calculator”, “a chart with these numbers”, “a starry background that follows the mouse”. It writes a page: **View** opens it in its own window and **Use as wallpaper** puts it on your desktop.

Ask anything, or ask it to do things: “set 25 minutes”, “do not disturb until 5”, “use a pink theme”. Before changing your calendar or running an automation it shows you what it is about to do and waits for your yes. It does not send messages or run commands.

**How VEIL looks.** “Use glass icons and a bigger dock”, “make the accent orange”, “a see-through island”, “slightly bigger text”. It changes the theme, colors, icons, dock, bar, island and sizes right away. **Undo**, or telling it “undo that”, puts everything back.

**Your notes and tasks.** “Add milk and bread”, “check off the bread”, “save a note with what we discussed”, “what do I still have to do?”. It writes in the same notes and lists as the widgets, and it can put the widget on the desktop if you don’t have it.

**Your calendar.** “What do I have on Friday?”, “schedule Laura on Tuesday at 10 and remind me half an hour before”, “move the dentist to 5”, “cancel this week’s gym”. If something overlaps, it tells you first. Subscribed calendars are read only.

**The internet.** “How tall is the Eiffel Tower?”, “search for what’s new in the latest Windows”. The answer marks where each fact came from, and the sources are listed below for you to open. With ChatGPT, Claude or OpenAI, the service does the searching; with Ollama or another address, it asks Wikipedia. [What it sends and what it costs](CONNECTIONS.md#search-the-internet-and-check-the-computer).

**Your computer.** “Why is it slow?”, “how much space do I have left?”, “what’s using the most memory?”. It reads memory, disks, battery, network and open programs. It only looks: it never closes a program or changes anything.

- **Reading asks for permission the first time**, separately for your notes, your calendar, the computer and the internet, because what it reads goes to the service you chose. Turn it off in **Personalization → Connections**.
- **Undo** stays next to each thing it changed.

**Talk to it.** Press the microphone, on the page or in the island, or `Ctrl + Alt + H`. You see what it understands as you speak, and it is sent when you finish; **Esc** discards it. The first time, VEIL offers to download the recognizer, 34 MB, and from then on it works offline, in English, Spanish, Italian and Portuguese. [What it hears and what it doesn’t](CONNECTIONS.md#talk-to-the-assistant).

**Let it answer out loud.** Off by default: turn on **Answer out loud when you talk to it**. Choose the voice under **Who answers you**, with a button to listen to each: the Windows ones or, if you download them, ten [natural voices](CONNECTIONS.md#natural-voices) that also work offline. You can have it listen again when it finishes, to keep the conversation going hands-free. The speaker under each answer reads it whenever you want.

### Connections

- **Let other programs tell you things.** Turn on the inbox and copy the recipe for **Claude Code**, **Codex**, **n8n**, **PowerShell** or **curl**. The message shows up in the island. It only listens to programs on this computer that have your token.
- **Run your automations.** Paste the address of a webhook from n8n, Make, Zapier or whatever you use. Then run it from the island, search, a shortcut, a menu, the dock or a rule.
- **Watch your n8n workflows.** With the address and a key of your n8n you see which ones finished and which ones failed. [n8n step by step and what the inbox understands](CONNECTIONS.md).
- **Notifications from anywhere.** Subscribe to an ntfy topic. Pick a name that is hard to guess: anyone who knows it can read it.

## Wallpapers and scenes

**Personalization → Appearance → Wallpapers**, the image icon in the panels, or “wallpapers” in the search.

- **Images.** Add your folders: VEIL only reads them. Click an image and the dock and the panels take its colors so you can see how it looks; the desktop only changes with **Apply**. You can choose the display and the fit, and blur or darken the image.
- **Videos.** Add a folder or an MP4, M4V, MOV, MKV or WebM file. Click one to keep it on, or press **Play all** and choose how often it changes. You can fit it, darken it, blur it and give it sound. If one can’t be played, VEIL skips it and tells you why. VEIL must stay open.
- **Slideshow.** Pick a photo folder, interval and order, then press **Start**. Windows cycles through them even after VEIL closes. You can also schedule up to four images by time of day.
- **Go back to my previous one** recovers the wallpaper from before the first change.
- **Scenes.** Twenty animated wallpapers that react to the pointer, the music, the hour or the theme. Each one shows what it receives and how much it uses, and has its own options. **In a window** shows it without touching the desktop. VEIL’s own scenes stay on once you choose them. Ones you add are tried for 15 seconds the first time and remove themselves if you don’t confirm.
  - **With your clock:** Cherry blossom, Living sky, Open sea and Snowy cabin change through the day. Under “Time of day” or “Sky” you can keep the one you like best.
  - **With your music:** Neon and Veil of letters.
  - **With the pointer:** Galaxy, Fireflies, Silk and Liquid glass.
- **An HTML of your own, or a downloaded one.** Under Scenes, **Add an HTML** takes a file or a folder, including Lively Wallpaper ones. Then, in each scene:
  - **Interactive** has three positions: still, follows the mouse, or clicks and wheel. Clicks only arrive from the empty desktop; icons, widgets and windows stay the same. A right click reaches the page and also opens the Windows menu.
  - **Also follow over windows** keeps an eye, for example, looking at you while you work. The page knows where the pointer is and nothing else.
  - **What it’s missing** shows up if the page asks for a file from the internet, which scenes don’t have. It says which one, so you can download it and save it in the scene’s folder.

Scenes pause when a window covers them and close with games, a locked session or battery saver. They have no network and never receive the keyboard. If you already use LiveWall or another animated wallpaper program, close it first. [How to make your own](SCENES.md).

## Widgets and idle view

The bar calendar follows the first Calendar widget. Its gear opens that widget’s settings or the widget gallery if you haven’t added one yet.

Hover over an icon for a description. Calendar options let you choose the first weekday, show the year, weekday names and adjacent dates, highlight weekends, style today’s marker and resize the numbers.

**Personalization → Widgets**, or right-click the logo → **Widgets**. Click the one you want and it appears on the desktop. There are twenty-three, on four shelves:

- **Time**: clock, calendar, countdown, world clocks, moon and pomodoro.
- **The day**: notes, tasks, weather, agenda and habit.
- **The computer**: system, battery, quick links, buttons, volume and recycle bin.
- **Just for fun**: music, photos, scene, quote of the day, pet and ornaments.

Many of them look like real objects: a record player, a wall clock, a sticky note, a kitchen timer. Their options let you choose the design, the material and the color, with a preview; **Flat** goes back to the plain card. **Move and arrange** lets you place them: move them with the mouse or the arrow keys and resize them from the corner. While you drag one, a line shows when it sits exactly in the middle of the screen. Right-click one for its options.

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
- **Right**: network opens VEIL’s Wi-Fi panel. For saved networks you can ask Windows to connect. New ones go through Settings. Windows may require location permission to list networks. Click the volume to open Controls; the wheel over it changes it, and right-click has **Mute**, the mixer and the output. Click the battery for its menu: keep awake, power and battery saver. The gear opens the settings; right-click shows the desktop.
- **Hide the Windows taskbar** (`replace_taskbar`, off by default): while VEIL is open, a second process of the same program saves the earlier state in `veil.taskbar.state`, asks for auto-hide and hides the taskbars. Explorer keeps running. This also affects secondary displays. If it can’t, it tries again after 2, 10 and 60 seconds and every time Explorer restarts; after that, Advanced tells you why. A failure never changes the option.
- **Recovery**: `Ctrl + Alt + Shift + T`, right-click the logo → **Bar → Show it again**, or `Restore taskbar.cmd`. If both processes ended, run the file from the same folder before deleting the state. If another app uses that shortcut, VEIL takes `Ctrl + Alt + Shift + B`. While VEIL is running, recovery turns the preference off. On a normal exit the taskbar is restored and the preference is kept for next time.
- **Tray** depends on the controls Explorer exposes. If they’re hidden, the panel offers local shortcuts and an option to recover other programs’ icons. [Coverage and limits, in Spanish](desarrollo/BARRA-WINDOWS.md).
- Search for “reserve”, “group”, “alignment”, “seconds”, “touch” or “displays” in the overview to change those settings. Reserved space and multiple displays are experimental and start turned off.

The first time it starts, VEIL creates `config.toml` from the built-in `config.example.toml`. Changes made in the panels are saved in `config.toml` and replace its comments. It’s a local file excluded from Git: it may contain personal paths. The top bar is optional.
