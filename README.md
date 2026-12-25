<h1 align="center">
  <img src="assets/icons/svg/app.svg" alt="WinRust:RE logo" width="72" valign="middle"> WinRust:RE
</h1>

<p align="center">
  <img alt="Windows 10 and 11, x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-14b8a6?style=flat-square&logo=windows&logoColor=white&labelColor=0f172a">
  <img alt="Written in Rust, 2024 edition" src="https://img.shields.io/badge/Rust-2024%20edition-14b8a6?style=flat-square&logo=rust&logoColor=white&labelColor=0f172a">
  <img alt="License: MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-14b8a6?style=flat-square&labelColor=0f172a">
  <a href="https://github.com/limeflash/winrust-re/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/limeflash/winrust-re?style=flat-square&label=release&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/releases"><img alt="Downloads of every release" src="https://img.shields.io/github/downloads/limeflash/winrust-re/total?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/limeflash/winrust-re?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
</p>

<p align="center">
  <sub>English · <a href="README.ru.md">Русский</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a></sub>
</p>

<h2 align="center">Your Windows desktop, rebuilt in Rust.</h2>

<p align="center">
  The taskbar, Start, File Explorer, Settings, Task Manager and Windows Search, redone as small native programs drawn on the GPU, plus a terminal of our own and six optional Windows tools. No .NET, no WebView: every window opens in tens of milliseconds, all of them share one design in light or dark, and whatever the installer changes comes back with one button.
</p>

<h3 align="center"><a href="https://github.com/limeflash/winrust-re/releases/latest"><ins>Download WinRust:RE</ins></a> &nbsp;·&nbsp; <a href="#install"><ins>Install</ins></a> &nbsp;·&nbsp; <a href="#features"><ins>Take the tour →</ins></a></h3>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/hero-light.webp">
    <img src="docs/screenshots/hero.webp" width="960" alt="The WinRust:RE Start launcher covering the screen: three desktops in a row at the top, the search field, tabs of apps, a grid of apps with folders among them, the files opened last, and the bar along the bottom">
  </picture>
</p>

<p align="center"><sub>Every picture on this page is drawn by the programs themselves, headless, from their demo data (<a href="scripts/readme-shots.py">scripts/readme-shots.py</a>), and follows your GitHub theme.</sub></p>

<p align="center">Started as a fork of WinRust, today a project of its own. <a href="#winrustre-and-winrust">How the two relate →</a></p>

> [!WARNING]
> WinRust:RE turns off Windows Search, hides the taskbar and can take Explorer's place as the shell. The exe is not code-signed, so SmartScreen will warn you. A restore point is made before install if System Protection is on, and every change is undone on uninstall, but try it on a spare machine or a VM first.
>
> **Download only from [GitHub Releases](https://github.com/limeflash/winrust-re/releases).** WinRust:RE has no website: `winrust.com` is not ours.

## Features

<table>
<tr>
<td width="50%" valign="middle">

### Start, the whole screen

Press Win and Start fills the screen: your desktops along the top, a search for apps, files and settings, and tabs of apps you make yourself. Drop one app on another for a folder.

[Source →](plugins/topbar/src/ui/start_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-light.webp"><img src="docs/screenshots/start.webp" width="100%" alt="The Start launcher while you choose the apps of a tab called Craft: a grid of app tiles, eight of them ticked, the search field above and a Done button"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Or a compact Start

The same apps, tabs and search in a card over the bar, one switch in the bar's settings. The list of all apps can keep the folders of Windows' own Start menu, in both sizes.

[Source →](plugins/topbar/src/ui/start_panel/compact.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-compact-light.webp"><img src="docs/screenshots/start-compact.webp" width="100%" alt="The compact Start as a card above the bar: the search field, tabs of apps, a grid of apps with folders among them, the files opened last and the account"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### A bar your way

Pick Classic, Floating or Dock, on the bottom, left or right edge of every monitor, and drag pins into order. Over a fullscreen video, rest the pointer at the edge and it slides out. An optional Dynamic Island shows what is playing, the clock and your next reminder, and beside a maximized window it folds to a thin line. Apps that do not fit get smaller icons, then go under "+N"; drop files on an app's button to open them in it. Windows snapped beside each other come back together from an app's preview, and you choose what is in the bar's right-click menu. The bar's settings show what a switch does before you look at the bar, find any setting by its name, and put a page back to its defaults with an undo.

[Source →](plugins/topbar)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/bar-light.webp"><img src="docs/screenshots/bar.webp" width="100%" alt="The bar's settings above the bar, on What to show: sections with icons on the left, tabs above, a live strip of the bar to click icons on, and switches for search, task view and the PC load meters"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### A glass bar

Switch it on and the desktop shows through the bar, blurred: three densities, four icon sizes on the dock, icons that rise under the pointer, a search field if you want one. It turns solid in a remote session, with Windows' transparency off and, if you like, on battery.

[Source →](plugins/topbar/src/glass.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/glass-light.webp"><img src="docs/screenshots/glass.webp" width="100%" alt="The Glass page of the bar's settings over a glass dock on a sea wallpaper: a live picture of the dock, the glass switch, density, tint, lit edge and no blur on battery"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Quick settings

Wi-Fi, Bluetooth, night light, sound, what is playing and the battery are one click away on the bar. Drag a tile to where you want it; the panel remembers the order. Bluetooth has a page of its own with each device's charge, and a VPN, the night light's strength and the volume mixer are there too.

[Source →](plugins/topbar/src/ui/quick_popup.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/quick-light.webp"><img src="docs/screenshots/quick.webp" width="100%" alt="Quick settings above the right end of the bar, with the Dark style tile lifted and carried towards the second slot while the other tiles dim"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Calendars next to the clock

Paste the iCal address of a Google, iCloud or Outlook calendar, or any .ics feed, and the day's events stand beside your reminders. Read only; the addresses are kept encrypted on your PC.

[Source →](plugins/topbar/src/calendars.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/calendar-light.webp"><img src="docs/screenshots/calendar.webp" width="100%" alt="The calendar panel over the clock: a month with marks on the days, today's events from a work and a family calendar, and a field to add a reminder"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Clipboard history

Without Explorer as the shell, Win+V opens up to 25 texts, links, code and pictures. Pin what you want to keep, paste with a click. It stays in memory, and copies that a program marks as private are skipped.

[Source →](plugins/topbar/src/ui/clip_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/clipboard-light.webp"><img src="docs/screenshots/clipboard.webp" width="100%" alt="The clipboard card with three entries: a link, a picture of 1920 by 1080 and a note, and a Clear all button"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### A terminal in blocks

Each command comes back as a block with its folder, branch, exit status and a "Did you mean" fix. Split the window into panes, find in output, and reach every action from the palette (Ctrl+Shift+P).

[Source →](plugins/rust-term)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/terminal-light.webp"><img src="docs/screenshots/terminal.webp" width="100%" alt="The Terminal split into two panes: on the left, blocks for git status, a cargo build with one warning and a failed command with a Did you mean cargo test suggestion; on the right, htop running in a pane of its own"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### File manager

Browse in tabs with a preview pane, open a .zip like a folder, and copy thousands of small files about seven times faster than Explorer's engine. A rename, copy or move does not take another file's place unasked. It can draw your desktop too. The folders you pin are a group of their own in the sidebar.

[Numbers →](#numbers)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-light.webp"><img src="docs/screenshots/explorer.webp" width="100%" alt="The file manager in the Pictures folder, with drives and their free space on the left and a preview of the selected photo on the right"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Search and undo

Search runs in the background, takes * and ?, and looks in this folder, its drive or the whole PC. Ctrl+Z and Ctrl+Y undo and redo renames, moves, copies and deletes to the Recycle Bin.

[Source →](plugins/rust-explorer)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-search-light.webp"><img src="docs/screenshots/explorer-search.webp" width="100%" alt="Search results in the file manager with the This folder, Drive C: and This PC chips above them"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Copies you can pause

A copy shows its file, speed, time left and queue, with Pause and Cancel. What failed stays listed with the reason, and Retry copies only what did not arrive.

[Source →](plugins/rust-explorer/src/fm/jobview.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-copy-light.webp"><img src="docs/screenshots/explorer-copy.webp" width="100%" alt="The file manager copying a folder: a panel at the bottom with the current file, 315 of 684 files, the speed, the time left and Pause and Cancel buttons"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Settings

Change resolution, scale, brightness and HDR, switch sound devices and set each app's loudness, join Wi-Fi and pair Bluetooth, comparing the code before anything connects. A change of resolution or scale goes back after 15 seconds unless you keep it. Many pages go back to what Windows starts with in one click, and that can be undone.

[Source →](plugins/rust-settings)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/settings-light.webp"><img src="docs/screenshots/settings.webp" width="100%" alt="The Bluetooth page of Settings: sections on the left, tabs for Network and Bluetooth, and cards for paired headphones, a mouse and a keyboard, two of them with their charge"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Your own keys

Change, switch off or put back the shortcuts of WinRust on one page. A combination that Windows needs or another action has is refused, with the reason.

[Source →](common/src/keys.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shortcuts-light.webp"><img src="docs/screenshots/shortcuts.webp" width="100%" alt="The Shortcuts page of Settings: a list of actions, each with its key combination and a Change button"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Live wallpapers

A video of your own behind the desktop icons, another one on each display. It stands still under a full-screen window, on a locked screen and in battery saver. With Wallpaper Engine installed, its wallpapers can be picked here too.

[Source →](plugins/rs-wallpaper)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/wallpapers-light.webp"><img src="docs/screenshots/wallpapers.webp" width="100%" alt="The Personalization page of Settings: a live wallpaper called Northern lights over the bay plays on display 1, with its size, volume and speed"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Security at a glance

What Windows Security reports, Defender's quick, full and folder scans, the threat history and restore from quarantine. The page never turns protection off.

[Source →](plugins/rust-settings/src/security.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/security-light.webp"><img src="docs/screenshots/security.webp" width="100%" alt="The Security page of Settings: Protected, antivirus, firewall and real-time protection on, and buttons for quick, full and folder scans"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Task Manager

See processes grouped by app with CPU, memory, disk, network and GPU, end a whole tree, and find which startup app slowed your boot, and by how much. Programs with a window come first, and the list keeps its order while the pointer is over it. Ctrl+Shift+Esc opens it. A priority rule makes a program start at the priority you set, every time.

[Source →](plugins/rtaskmgr-win32)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-light.webp"><img src="docs/screenshots/taskmgr.webp" width="100%" alt="Task Manager's Processes page: apps grouped with their CPU, memory, disk, network and GPU use, and a warning about an unsigned process above the list"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Speed

Switch to Game or Work and the background services you don't need stop, then start again when you switch back. Every tweak is opt-in, and uninstalling undoes it.

[What it changes →](#what-it-changes-in-windows)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-speed-light.webp"><img src="docs/screenshots/taskmgr-speed.webp" width="100%" alt="The Speed page of Task Manager: the Normal, Game and Work profiles, the memory bar with a Clear cache button, and a list of tweaks, each with its own switch"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Windows tools, redone

Notepad, Calculator, Event Viewer, Device Manager, Registry Editor and Disk Management, each optional and each opening in place of Windows' own. Remove one and Windows' program is back.

[What it changes →](#what-it-changes-in-windows)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/events-light.webp"><img src="docs/screenshots/events.webp" width="100%" alt="The Event Viewer on the System log: the logs with their error counts on the left, the events grouped by day with a Windows Search service error selected in the middle, and its details on the right"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Screenshots and recording

Press Win+Shift+S to snip a region, a window or the whole screen, or Win+Shift+R to record it as MP4, your microphone included if you like. The picker never shows up in the recording. Mark a region up with a pen, boxes, arrows and blur before you take it, pin it on top of the windows, or copy the text in it.

[Source →](plugins/topbar/src/snip.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/capture-light.webp"><img src="docs/screenshots/capture.webp" width="100%" alt="The screenshot picker over a dimmed desktop: a selected region with its size, marked up with a red box, a yellow arrow, a blue line and a blurred spot, the Region, Window and Full screen choices at the top, and Copy and Done next to the selection"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Screenshots your way

Choose the key, the clipboard, a file or both, the folder, a name template and PNG, JPG or WebP. Uploading to a server of your own is possible and off by default.

[Source →](plugins/topbar/src/ui/settings_panel/shot_page.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shot-settings-light.webp"><img src="docs/screenshots/shot-settings.webp" width="100%" alt="The Screenshots page of the bar's settings: the screenshot key, where the picture goes, the folder and the name template"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### WinRust Disk

See what fills a drive as a map of rectangles, read straight from the NTFS master file table in seconds, then delete what you don't need. System folders are refused.

[Source →](plugins/winrust-disk)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/disk-light.webp"><img src="docs/screenshots/disk.webp" width="100%" alt="WinRust Disk showing drive C as a treemap of folders in colour by kind, with the drive's totals and biggest folders in a column on the right"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Disk Management

Disks and volumes drawn to scale. Resize, new volume, letter, label and format are there; the volumes Windows runs from are locked, and deleting or resizing asks you to type the drive letter.

[Source →](plugins/rs-diskmgmt)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/diskmgmt-light.webp"><img src="docs/screenshots/diskmgmt.webp" width="100%" alt="Disk Management with two disks drawn to scale: their volumes as coloured bars, the list of volumes with free space under them, and on the right the selected volume Data (D:) with Extend, Resize, Change letter, Change label, Format and Delete volume"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Photo viewer

Open a picture in about 47 milliseconds: it decodes while the window is still being made. Step through the film strip, read the details, set it as your wallpaper.

[Source →](plugins/photoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/photos-light.webp"><img src="docs/screenshots/photos.webp" width="100%" alt="The photo viewer with a glowing abstract wallpaper, a film strip under it and the picture's size, colours and a Set as wallpaper button on the right"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Video player

A small player on Windows' own codecs: previews as you seek, subtitles, speed, the folder as a queue, a mini player. HEVC and AV1 need the Store extensions; an optional mpv engine is planned.

[Source →](plugins/videoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/video-light.webp"><img src="docs/screenshots/video.webp" width="100%" alt="The video player paused on an aurora with a subtitle, the seek bar in chapters and the buttons under it, and the folder's queue of five videos on the right"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### An installer that undoes

Switch on the programs you want, with a live preview of each, in one of five languages. Remove all puts Windows back as it was, every saved value restored. Update refreshes everything installed or only the modules you pick.

[Install →](#install)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/installer-light.webp"><img src="docs/screenshots/installer.webp" width="100%" alt="The installer with its Windows tools group in view: rs-notepad, rs-calc, rs-regedit, rs-events, rs-devices and rs-diskmgmt with switches, a preview of Notepad on the right, and Remove all, Update and Install buttons at the bottom"></picture>
</td>
</tr>
</table>

**The Windows tools** (the installer's "Windows tools" group, off until you switch them on):

- **Notepad** (rs-notepad): tabs, find and replace, go to line, keeps the encoding a file was read in, opens a 50 MB file in half a second, keeps unsaved tabs as drafts.
- **Calculator** (rs-calc): standard, scientific, programmer and converter, with 64-digit decimal math, so 0.1 + 0.2 is 0.3.
- **Event Viewer** (rs-events): every Windows log, filters, details of an event; the first rows of System in a few milliseconds.
- **Device Manager** (rs-devices): the device tree, properties, enable, disable, uninstall and driver actions; devices Windows needs cannot be disabled or uninstalled.
- **Registry Editor** (rs-regedit): editors for every value type, find, .reg import and export; every delete, rename and import is backed up first and restored from the Backups page. Without administrator rights it changes only HKEY_CURRENT_USER.
- **Disk Management** (rs-diskmgmt): disks and volumes as a map; resize, new volume, delete, letter, label, format. The volumes Windows runs from and the system partitions are locked; deleting or resizing asks for the drive letter to be typed.

**Also in the box:**

- **Search in milliseconds**: Alt+Space searches every NTFS drive from its master file table, kept current through the change journal. Pin a result from its right-click menu and it comes first; Settings has a Search page for the folders to skip. Among equal matches, what you open from search more often comes first. `*.mp3` finds by extension, and Win+R starts an app by its name. Type `text:phrase *.rs C:\folder` to search inside files (plain text, PDF and Office documents; the extensions and the folder are optional): nothing is indexed in the background, so the first search reads the files and can take a while.
- **Notifications and the calendar**: a notification centre above the calendar for WinRust's own notices and the tray icons' balloons, with Do not disturb. Add a reminder to any day of the calendar and the bar tells you when it is due.
- **On the bar**: marks under running apps, a colour per app; badges programs put on their icons, Discord's unread count and a dot when an app asks for attention; the network's speed and, if you switch it on, the GPU beside the load, each with a card of details.
- **Emoji and symbols**: Win+. or Win+; opens a picker with skin tones, symbols, search and recent picks, and inserts into the window you were typing in, with no Explorer needed.
- **Windows at hand**: Task view with every window as a live picture, Alt+Tab, jump lists and previews on the bar's buttons, Win+X, Win+1..9, and without Explorer Win+arrows, Win+M and Win+Home. Dragging a window to a screen edge or corner shows where it will land.
- **Keys of our own**: Win+T or Ctrl+Alt+T opens the Terminal (so does "Open in Terminal" in the file manager), Ctrl+Alt+W tiles the open windows, ` in the file manager opens a terminal in that folder, and without Explorer three fingers on a touchpad open search, show the desktop or switch windows.
- **Your look**: Light, Dark or Auto, five accents or any colour, the bar's opacity and size, auto-hide, templates that save a whole look, animations full, reduced or off, five languages switched live, and icons of our own for every program and for Windows' tools on the bar.
- **Signed updates**: a scheduled task checks this repository's releases, verifies an ed25519-signed manifest and every file's SHA-256, and never installs an older build.
- **A shell without Explorer**: rs-shell keeps the session (desktop, autostart, sign-in) and reshell keeps Win+D, Win+E and Win+I working and, if the bar ever crashes, brings the taskbar back and starts the bar again.
- **Clean-up tools**: rs-du clears caches into a 30-day quarantine; on the command line, debloat turns off telemetry, Copilot, Recall and ads (reversible) and purge removes the bundled Store apps (irreversible, it lists first).

---

## Install

1. Download `WinRust.exe` from the [latest release](https://github.com/limeflash/winrust-re/releases/latest) (Windows 10 or 11, x64), or [build it](#build).
2. Run it as administrator. SmartScreen warns about an unsigned exe: **More info → Run anyway**.
3. The window opens with the recommended programs switched on: the bar, search, Task Manager, Settings, the Terminal, WinRust Disk, the photo viewer and the video player, with Explorer left in place. Switch on rust-explorer to make it the shell, switch off what you don't want, and press **Install**. Components go in the right order; one that fails does not stop the others, and the last page lists each with its result. The Windows tools (Notepad, Calculator and the rest) are in a group of their own and stay off until you switch them on.

If UAC asks for another administrator's password, your own settings still go to the user who is signed in; if the installer cannot tell who that is, it stops before changing anything.

**Updates.** A `WinRust-update` scheduled task checks for a new release at boot and once a day. A running program switches to the new version the next time it starts. To turn it off, run `plugin-launcher autoupdate off` (`on` brings it back; the choice is kept in `HKLM\...\Uninstall\WinRust\AutoUpdate` and survives a re-install); to update by hand, run a newer `WinRust.exe` and press **Update**. Log: `%ProgramData%\plugin-launcher\install.log`.

**Remove.** **Remove all** in the installer, or **Settings → Apps → Installed apps → WinRust → Uninstall**, brings back Windows Search, the taskbar, Explorer and the services. One component: `plugin-launcher uninstall <name>`. Left without a taskbar or a desktop? Ctrl+Alt+Del → Task Manager → Run new task → `explorer.exe`, then run the installer and press Remove all.

### What it changes in Windows

| Component | Changes |
|---|---|
| rust-search | Turns off the Windows Search service, blocks SearchHost.exe, hides the taskbar's search box |
| rtaskmgr | `taskmgr.exe` is redirected to it (the system file is untouched); installs rs-du; the Speed page's switches are opt-in and undone on uninstall |
| topbar | Hides the stock taskbar; installs reshell, rs-du and an optional PowerShell profile block (`zoxide`, `rg`, `eza`, `bat`, idle if missing) |
| rust-explorer | Folders open in it; Explorer stops being the shell (and comes back if the bar fails); on fresh installs adjusts InventorySvc, DoSvc and the svchost split threshold when their values can be backed up. Requires topbar |
| Settings, Terminal, Disk, Photo viewer, Video player | Nothing but their files and a Start shortcut, and for the viewer and the player an "Open with" entry; while a live wallpaper is chosen, its player starts at sign-in |
| Windows tools: Notepad, Calculator, Registry Editor, Event Viewer, Device Manager, Disk Management (optional) | Each in a folder of its own with a Start shortcut. `notepad.exe`, `calc.exe`, `regedit.exe` and `eventvwr.exe` are redirected to them (the system files are untouched), and Event Viewer, Device Manager and Disk Management also open from their `.msc` files: while one of them is installed, a small rs-mmc stands in for `mmc.exe` and hands every other console to the real one. A redirect is written only after the new exe has started once, and uninstalling puts the earlier value back |
| debloat (command line) | Services and policies; old values saved and restored on uninstall |
| purge (command line) | **Irreversible.** Removes the bundled apps for all users and from the image; `purge.exe` alone only lists |

Original values live under `HKLM\SOFTWARE\plugin-launcher\<component>`; system files are bypassed, never deleted.

---

## How it's built

1. **One drawing layer for every program.** `ui/` (`winrust-ui`) is ours: Direct2D and DirectWrite, DirectComposition for the bar and its panels, a window frame with Snap layouts, and widgets whose logic is tested without a window.
2. **Pictures you can test.** Every window draws itself into a PNG with no window (`--render`), goes through all its states in both themes (`--render-all`), checks itself against the live path (`--selftest`) and times its frames (`--bench`).
3. **A shell without Explorer.** With rust-explorer as the shell, `rs-shell` keeps the session. Windows pages that only open under Explorer get it lent for as long as they are open, with your normal rights.
4. **Normal rights for what you start.** The bar may run elevated; what it starts gets the session's own token, so your apps never inherit administrator rights.
5. **Events, not polling.** The bar follows window events instead of listing windows on a timer, folders are watched, and nothing is drawn while nothing changes.
6. **Everything can be undone.** Each original value is saved before it is changed and put back on uninstall; if the bar dies, reshell brings the taskbar back.

```mermaid
flowchart LR
  installer["WinRust.exe<br/>installer · updater · undo"]
  subgraph shell["The shell"]
    bar["topbar<br/>bar · Start · panels"]
    rsshell["rs-shell<br/>session keeper"]
    reshell["reshell<br/>hotkeys · watchdog"]
    explorer["rust-explorer<br/>file manager · desktop"]
  end
  subgraph apps["Apps"]
    term["rs-term<br/>Terminal"]
    settings["rust-settings"]
    taskmgr["rtaskmgr"]
    search["rust-search"]
    disk["WinRust Disk"]
    photos["Photo viewer"]
    video["Video player"]
    tools["Windows tools<br/>Notepad · Calculator · Event Viewer<br/>Device Manager · Registry · Disks"]
  end
  ui[("winrust-ui<br/>Direct2D · DirectComposition · widgets")]
  installer -- "installs, saves the originals" --> shell
  installer --> apps
  reshell -- "brings the taskbar back" --> bar
  rsshell -- "keeps the desktop, lends Explorer" --> explorer
  shell --> ui
  apps --> ui
```

## Numbers

One machine (Windows 11, Ryzen laptop, NTFS SSD); orders of magnitude, not lab results.

| What | Windows | WinRust:RE | |
|---|---|---|---|
| Find a file anywhere on C: (rust-search vs `dir /s` over one folder) | 8,340 ms | 45 ms | **185× faster** |
| Copy 5,000 small files, ~160 MB (own copier vs IFileOperation) | 16.3 s | 2.3 s | **7× faster** |
| Pack the same files into a ZIP (vs `Compress-Archive`) | 48.4 s | 0.75 s | **64× faster** |
| Copy one 1 GB file | 0.58 s | 0.60 s | the same |
| File manager exe | 3,280 KB (explorer.exe) | 2,512 KB | 23% smaller |
| Task Manager exe | 5,791 KB (Taskmgr.exe) | 2,020 KB | 65% smaller |

The search reads a ready-made MFT index (about 50 MB of memory) while `dir` walks the disk. The copier and ZIP figures come from `cargo test -p rust-explorer --release bench -- --ignored`.

---

## For developers

```
src/          the installer (plugin-launcher.exe, shipped as WinRust.exe): PLUGINS table, install/, update/, ui/
common/       winrust-common: languages (t!/tf!), styles and palettes, registry, processes, MFT reader
ui/           winrust-ui: window host, Direct2D/DirectComposition renderer, widgets, --render/--selftest/--bench
plugins/      one crate per program: topbar, rust-explorer, rs-shell, rust-settings, rs-wallpaper, rtaskmgr-win32, winrust-disk, photoview,
              videoview, rust-term, rust-search (own workspace), rs-du, debloat, purge,
              rs-notepad, rs-calc, rs-events, rs-devices, rs-regedit, rs-diskmgmt, rs-mmc (the Windows tools)
ReShell/      reshell: desktop hotkeys and the bar's watchdog
scripts/      build, update one plugin, release, the icons, the README pictures
```

### Build

Windows x64, Rust 1.100+ with the MSVC toolchain.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1   # plugins -> payload\ -> target\release\plugin-launcher.exe
cargo test --workspace --release                                   # and: cd plugins\rust-search; cargo test --release
```

`build-plugins.ps1` builds the plugins only, `update-plugin.ps1 <plugin>` rebuilds and reinstalls one, `user-mode.ps1` runs the shell parts on top of Explorer without admin, `readme-shots.py` draws this page's pictures.

### See a window without running it

```powershell
target\release\topbar.exe --render-panel out.png start state=picker scale=1.5
target\release\rs-term.exe --render out.png state=blocks light
target\release\rtaskmgr-win32.exe --render-all shots\        # every state, dark and light, 1x and 1.5x
```

### Command line (administrator)

```
plugin-launcher list
plugin-launcher install <plugin>... --yes     (or `all`; without --yes it only prints the warnings)
plugin-launcher install <plugin>... --dry-run --json   (the JSON of what install would do, in order; changes nothing; both flags required)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes                (remove everything)
plugin-launcher autoupdate                    (one update check now)
plugin-launcher autoupdate now                (check, also with auto-update off; asks before installing)
plugin-launcher autoupdate on|off            (the auto-update switch)
```

Adding a plugin: a crate in `plugins/`, a line in `payload.txt`, an install/uninstall pair in `src/install/` that saves the originals first, an entry in `PLUGINS`.

---

## WinRust:RE and WinRust

WinRust:RE started in November 2026 as a fork of [WinRust](https://github.com/HuhDept/WinRust). Today it is a project of its own.

| | |
|---|---|
| **Code** | About 280,000 lines of Rust. The fork began with 45,000, and more than half of those are gone. |
| **Design** | Our own look, the same in every window, on a drawing layer of our own. |
| **Decisions** | Our own plans, code structure, releases and version numbers. |
| **License and rules** | [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as they stand in this repository. If WinRust changes its license, notices or policies, ours stay the same. |

When an idea or a fix of theirs suits us, we take it and note it in the code. Bugs and ideas for WinRust:RE go to [our issues](https://github.com/limeflash/winrust-re/issues).

## Credits

WinRust:RE grew out of [WinRust](https://github.com/HuhDept/WinRust) by Lemxy and HuhDept. The installer's foundations, rust-search, the file copier and much of the early system work come from that project and its [contributors](CONTRIBUTORS.md). Thank you!

## License

Either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
