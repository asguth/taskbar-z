<p align="right"><b>English</b> · <a href="README.pt-BR.md">Português</a></p>

<p align="center">
  <img src="assets/readme/cover.png" alt="Taskbar Z — macOS-style Liquid Glass menu bar and dock replacing the Windows 11 taskbar" width="100%">
</p>

<h1 align="center">Taskbar Z</h1>

<p align="center">
  <b>A Liquid Glass menu bar and dock for Windows 11.</b><br>
  A free, open-source Windows 11 taskbar replacement with a macOS-style top menu bar and an animated dock, built for multi-monitor setups.
</p>

<p align="center">
  <a href="https://github.com/asguth/taskbar-z/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/asguth/taskbar-z?include_prereleases&style=for-the-badge&color=0A84FF"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078D4?style=for-the-badge&logo=windows11&logoColor=white">
  <img alt="Made with Rust" src="https://img.shields.io/badge/Rust-2024-B7410E?style=for-the-badge&logo=rust&logoColor=white">
  <a href="LICENSE"><img alt="License GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-34C759?style=for-the-badge"></a>
  <a href="https://github.com/asguth/taskbar-z/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/asguth/taskbar-z/total?style=for-the-badge&color=8E8E93"></a>
</p>

<p align="center">
  <a href="https://github.com/asguth/taskbar-z/releases/latest"><b>⬇ Download for Windows 11</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="https://github.com/asguth/taskbar-z/issues/new">Report a bug</a>
</p>

---

## Why Taskbar Z?

Taskbar Z is a **Windows 11 taskbar replacement** inspired by the macOS menu bar and dock and with **glass** surfaces: real DWM blur under a dark smoky body, a soft light on top and a thin bright rim (inspired by [Glass Dock](https://github.com/Nixouuu/glass-dock)). It runs as a native Rust app with no Electron and no background browser, and it doesn't depend on Windhawk or any mod loader.

- 🪟 **Menu bar on top**, with the focused app's real menus, status icons and a calendar on the clock.
- 🚀 **Dock at the bottom** (or on the left or right), with magnification, live window thumbnails and drag-and-drop pinning.
- 🪄 **macOS-style window animations**: windows minimize into the dock with the Genie effect and come back the same way, drawn from the window's real image at full resolution and the monitor's refresh rate.
- 🗂 **Want a modern File Explorer too?** Pair it with [Arke](https://github.com/Koimsurai/Arke) (see [below](#file-explorer-arke)).
- 📈 **And a better Task Manager?** We recommend [Argus](https://github.com/Ray-lea/Argus) (see [below](#task-manager-argus)).
- 🖥 **Multi-monitor first**: choose which displays get the bar and the dock, and give each dock its own windows.
- 🌎 **11 languages**: English, Português, Español, Deutsch, Français, Русский, 日本語, 한국어, 简体中文, 繁體中文 and ไทย, or follow the Windows display language.
- 🔒 **Always reversible**: quit Taskbar Z and the Windows taskbar and cursor go back to factory defaults, even after a crash.

## Features

### Menu bar
- **Z menu**: About This PC, System Settings, Microsoft Store, Task Manager, Sleep, Restart, Shut Down, Lock and Sign Out.
- **Focused app name and menus** (File, Edit, View, Window, Help). Classic Win32 apps show their **real native menus**.
- **Status icons**:
  - Network, with an on/off switch.
  - Displays, with per-monitor DDC/CI brightness, projection mode and dark mode.
  - Power, with power plans and battery.
  - Sound, with volume, mute and output device. Scroll the wheel over the icon to change the volume.
  - Bluetooth, with paired and nearby devices; the Network menu lists Wi-Fi networks on PCs with Wi-Fi.
  - Notification area (including File Explorer icons such as Bluetooth Devices), keyboard language and Mouse Hider.
  - Drag them to reorder in Preferences → Menu Bar.
- **Animated icons**: state changes morph and each icon has its own touch (the Z spins, the tray arrow flips, network sends waves, sound beats).
- **Control Center**: Wi-Fi, Bluetooth, Hotspot, Do Not Disturb, brightness, volume, microphone and now playing.
- **Calendar**: rest the mouse on the clock to see it. With a menu open, hovering another item switches menus, just like macOS.

### Dock
- Start button, pinned apps, open apps with indicators, and the Recycle Bin.
- **Magnification**, the app name on hover and **live window thumbnails**.
- **Pinning and order**:
  - Drag to reorder, or drag out to unpin.
  - Drop files from File Explorer to pin them.
  - Add separators from the right-click menu.
- Context menu: Run Again, Run as Administrator, Options, the program's own menu, Keep in Dock and Quit.
- Position: bottom, left or right. Behavior: **Fixed** (reserves space), **Auto-hide** (with show/hide delays) or **Overlay**. It hides automatically for full-screen apps.
- **Launch animations**: Bounce (macOS), Pulse, Shake, Blink, Rise or None (Preferences → Animations).

### Window animations
Inspired by macOS, drawn from the window's real image at full resolution, with smooth edges, at the monitor's refresh rate (**Preferences → Animations**, with a live preview of each option):
- **Minimize**: **Genie** (the window bends and drains into its dock icon, using the window's real image) or **Scale**.
- **Restore from the dock**: the Genie in reverse, coming out of the icon.
- **Open from the dock**: the app's first window comes out of its icon.

Maximizing and closing stay instant, like Windows does: Taskbar Z never draws over a window that is already open.

While it's on, the Windows minimize/maximize animation is turned off for the session only; it comes back when you pick None or quit Taskbar Z.

### File Explorer: Arke
Taskbar Z doesn't touch File Explorer. For a modern, fast and good-looking file manager that fits right in with the menu bar and the dock, we recommend **[Arke](https://github.com/Koimsurai/Arke)**, a separate open-source project built in Rust: tabs, quick look, themes and instant search.

<p>
  <a href="https://github.com/Koimsurai/Arke/releases/latest"><b>⬇ Get Arke</b></a> · <a href="https://github.com/Koimsurai/Arke">github.com/Koimsurai/Arke</a>
</p>

On a fresh install, the Taskbar Z installer offers to open Arke's page, and **Preferences → Arke** has a link to it too.

### Task manager: Argus
For a fast, modern Task Manager we recommend **[Argus](https://github.com/Ray-lea/Argus)**, a separate open-source project built in Rust: it opens in under a second, keeps 30 days of usage history, shows which process is locking a file, lists ports and connections, and reads CPU temperature and disk health. It can replace Task Manager (Ctrl+Shift+Esc), and then the Task Manager item in the Z menu opens it too.

<p>
  <a href="https://github.com/Ray-lea/Argus/releases/latest"><b>⬇ Get Argus</b></a> · <a href="https://github.com/Ray-lea/Argus">github.com/Ray-lea/Argus</a>
</p>

**Preferences → Argus** has the details and the link.

### And more
- **Mouse Hider** built in (off by default): hides the idle cursor, with a global shortcut to hide it instantly.
- **Adjustable background blur**, from sharp to fully blurred (Preferences → Appearance).
- **Preferences** in a glass window with a live preview: the dock and the menu bar show up while you move the sliders.
- **First-run tutorial**, which you can replay from General.
- **Settings backup**: automatic copies before every update, plus export and import.
- **Automatic updates** from GitHub releases, plus an optional **test channel (RC)** to get release candidates early (Preferences → About).
- An optional **Windows service** that reopens Taskbar Z at every sign-in and after a crash.

<p align="center">
  <img src="assets/readme/preferences.png" alt="Taskbar Z Preferences window in English with language, startup and Windows service settings" width="720">
</p>

## Performance

Taskbar Z is a native Rust app. There's no Electron, no web view and no runtime to load: it draws its own glass with [tiny-skia](https://github.com/linebender/tiny-skia) and lets the Windows compositor (DWM) do the blur. When nothing is moving, it sleeps until Windows sends it a message. Animations run in step with the monitor's refresh rate and stop as soon as they end.

Measured on version 0.3.2 with 3 monitors (2560×1080 + 1366×768 + 900×1440), on 2026-12-15:

| | Usage |
|---|---|
| CPU, idle (menu bar + dock on all 3 monitors, both on auto-hide), 60 s | **~0.065%** of the CPU (0.8% of one core) |
| CPU with the mouse resting on the dock | ~0.03% of the CPU |
| Window animations (Genie, Scale, open from the dock) | **at the monitor's refresh rate** (55–60 fps on 60 Hz), drawn on the GPU at full resolution, ~0.2 ms of work per frame |
| Memory (private) | **~150 MB** with window animations on (they keep a picture of recent and minimized windows, ~10 MB each on a large window); ~70 MB with them off |
| Preferences window (only while open) | ~120 MB, 0.17% CPU |
| Windows service (optional) | ~2 MB, 0% CPU |
| Download | 9.6 MB installer (app 9.3 MB) |

<sub>Test machine: AMD Ryzen 5 1600 (6 cores / 12 threads), 24 GB RAM, Windows 11. Memory grows with the number and resolution of monitors, since each bar and dock keeps its own image.</sub>

## Installation

1. Download **[`TaskbarZ-Setup.exe`](https://github.com/asguth/taskbar-z/releases/latest/download/TaskbarZ-Setup.exe)** (always the latest version, also on the [releases page](https://github.com/asguth/taskbar-z/releases/latest)).
2. Run it. It installs per user (no administrator needed) to `%LocalAppData%\Programs\TaskbarZ`, adds a Start menu shortcut and starts with Windows.
3. Taskbar Z opens with a short tutorial. You can skip it.
4. Optional: get [Arke](https://github.com/Koimsurai/Arke) for a modern File Explorer.

**Updates** install by themselves in the background (Preferences → General → Update automatically).
**Uninstall:** Settings → Apps → Installed apps → Taskbar Z → Uninstall.
**Get the Windows taskbar back at any time:** right-click the menu bar → **Quit Taskbar Z**.

### Requirements
- **Windows 11** (22H2 or newer).
- 64-bit (x64).

## FAQ

<details>
<summary><b>Does it work on Windows 10?</b></summary>

Taskbar Z is built for **Windows 11**. It relies on Windows 11 DWM materials (Mica, acrylic backdrops, rounded corners).
</details>

<details>
<summary><b>Is it safe? My antivirus flagged it.</b></summary>

Taskbar Z is open source under GPL-3.0, and every release is built from this repository on GitHub Actions. It doesn't inject anything into other programs. New, unsigned programs sometimes trip generic machine-learning heuristics; if yours raises a false positive, please [open an issue](https://github.com/asguth/taskbar-z/issues/new) with the antivirus name so we can report it to the vendor.
</details>

<details>
<summary><b>How do I restore the original Windows taskbar?</b></summary>

Quit Taskbar Z (right-click the bar → Quit Taskbar Z). The Windows taskbar and the cursor return to their defaults automatically. In an emergency, run `TaskbarZ.exe --restaurar`.
</details>

<details>
<summary><b>Will an update erase my settings?</b></summary>

No. Settings live in `%AppData%\TaskbarZ`, outside the program folder. Before a new version writes the configuration, a copy of the old one goes to `%AppData%\TaskbarZ\backups`. You can also export and import your settings in Preferences → General.
</details>

<details>
<summary><b>Which languages are available?</b></summary>

English, Português (Brasil), Español, Deutsch, Français, Русский, 日本語, 한국어, 简体中文, 繁體中文 and ไทย. By default, Taskbar Z follows the Windows display language; you can change it in Preferences → General → Language.
</details>

## VirusTotal

Every release installer is uploaded to [VirusTotal](https://www.virustotal.com) automatically by the [release workflow](.github/workflows/release.yml). If any antivirus flags it, the release is held as a draft and never published. Compare the SHA-256 below (also in the release notes) with `Get-FileHash TaskbarZ-Setup.exe` in PowerShell.

> New, unsigned programs sometimes get generic machine-learning detections (names ending in `!ml`, such as `Wacatac.B!ml`). These are false positives and are reported to the vendor whenever they show up.

<!-- VT:LINHAS -->
| Version | Date | SHA-256 | VirusTotal |
|---|---|---|---|
| [0.3.2-beta](https://github.com/asguth/taskbar-z/releases/tag/v0.3.2-beta) | 2026-12-15 | `662866af9f6273ed00130c9ce0d0c188aa0e08329fef14244bde54f8e58fad08` | [2 / 69 · View report](https://www.virustotal.com/gui/file/662866af9f6273ed00130c9ce0d0c188aa0e08329fef14244bde54f8e58fad08) (APEX and Microsoft ML false positives) |
| [0.2.5-beta](https://github.com/asguth/taskbar-z/releases/tag/v0.2.5-beta) | 2026-12-15 | `d9a2b3a875fdb7d22c137206ea8f1b550ebf71ec4b9ceae30779c65d759fbbcb` | [1 / 69 · View report](https://www.virustotal.com/gui/file/d9a2b3a875fdb7d22c137206ea8f1b550ebf71ec4b9ceae30779c65d759fbbcb) (APEX ML false positive) |

## Building from source

```powershell
# Requires Rust (stable, edition 2024) and the MSVC toolchain
cargo build --release
.\target\release\TaskbarZ.exe              # the shell (menu bar + dock)
.\target\release\TaskbarZ.exe --config     # Preferences
.\target\release\TaskbarZ.exe --sair       # quit and restore the Windows taskbar
.\empacotar.ps1                            # builds dist\TaskbarZ-Setup-<version>.exe
```

**Releases are built by GitHub Actions**, on a clean Windows machine, straight from the tagged commit ([workflow](.github/workflows/release.yml)). Each release links its build log and lists the installer's SHA-256 so you can check that what you downloaded is exactly what was built from this code.

Settings and logs: `%AppData%\TaskbarZ\`. The app icon is generated from the logo drawn in code: `TaskbarZ.exe --makeicon assets/TaskbarZ.ico`.

### Project layout
| Path | What it is |
|---|---|
| `src/shell` | Menu bar, dock, menus and thumbnails (Win32 + tiny-skia) |
| `src/preferencias.rs` | Preferences window (egui) |
| `src/i18n.rs`, `src/i18n/` | Languages (pt-BR source + 10 translations) |
| `src/shell/efeitos.rs`, `src/shell/gpu.rs` | Window animations (Genie, Scale) drawn with Direct3D 11 + DirectComposition |
| `instalador` | Per-user installer with auto-update |
| `src/atualizacao.rs` | Automatic updates from GitHub releases |

## Known limitations
- Brightness control only works on displays with DDC/CI (usually external monitors).
- Wi-Fi and Bluetooth toggles depend on the Windows radio API and show "Unavailable" without permission.

## Code signing policy

Taskbar Z is not code-signed yet. Once it is, Windows releases will be signed using a free code signing certificate provided by the [SignPath Foundation](https://signpath.org), with the certificate issued by [SignPath.io](https://signpath.io).

- Only builds made by the [GitHub Actions release workflow](.github/workflows/release.yml) from a tag in this repository are signed — never a build made on a personal machine. Each release lists the commit it was built from and the SHA-256 of the installer.
- What gets signed: `TaskbarZ.exe` and the installer `TaskbarZ-Setup.exe`.

**Team roles**

| Role | Members |
|---|---|
| Committers and reviewers | [asguth](https://github.com/asguth) |
| Approvers (approve each signing request) | [asguth](https://github.com/asguth) |

Contributions from others come in through pull requests, reviewed by a committer before they are merged. All members use multi-factor authentication on GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

What Taskbar Z does over the network, and how to turn it off:

- **Updates.** With **Preferences → Update automatically** on (it can be turned off), Taskbar Z asks GitHub for the latest release (`api.github.com/repos/asguth/taskbar-z/releases/latest`) 30 seconds after starting and every 6 hours, and downloads the new installer from GitHub when there is one. **Check for updates** does the same once, when you click it. These requests are plain HTTPS downloads made with the `curl.exe` that comes with Windows: they send no personal data, settings or identifiers. GitHub sees the request like any visit to a web page ([GitHub's privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)).
- **Report a bug.** **Preferences → About → Report a bug** only opens a new GitHub issue in your browser, pre-filled with your Taskbar Z version, Windows version and build, and number of monitors. Nothing is sent until you submit the issue yourself.

There is no telemetry, analytics, crash reporting or account. Settings (`config.json`) and the log (`log.txt`) stay on your PC, in `%APPDATA%\TaskbarZ`.

## Contributing

Bug reports, ideas, translations and pull requests are welcome. See **[CONTRIBUTING.md](CONTRIBUTING.md)** for how to build, test and send changes. In the app, **Preferences → About → Report a bug** fills in your Taskbar Z and Windows versions for you.

## License

[GNU GPL v3](LICENSE). Icons by [Phosphor](https://phosphoricons.com) (MIT, `assets/icones/LICENSE-phosphor`). The Arke and Argus logos belong to their projects (AGPL-3.0, see `assets/arke` and `assets/argus`).

<sub>Keywords: Windows 11 taskbar replacement, macOS menu bar for Windows, macOS dock for Windows 11, Liquid Glass Windows theme, Mica, transparent taskbar, multi-monitor taskbar, Rust desktop app, open source.</sub>
