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

Taskbar Z is a **Windows 11 taskbar replacement** inspired by the macOS menu bar and dock and styled after Apple's **Liquid Glass**: real DWM blur, a clear lens on top and a specular rim on every glass surface. It runs as a native Rust app with no Electron and no background browser, and it doesn't depend on Windhawk or any mod loader.

- 🪟 **Menu bar on top**, with the focused app's real menus, status icons and a calendar on the clock.
- 🚀 **Dock at the bottom** (or on the left or right), with magnification, live window thumbnails and drag-and-drop pinning.
- 🗂 **Want a modern File Explorer too?** Pair it with [Arke](https://github.com/Koimsurai/Arke) (see [below](#file-explorer-arke)).
- 🖥 **Multi-monitor first**: choose which displays get the bar and the dock, and give each dock its own windows.
- 🌎 **English, Português and Español**, or follow the Windows display language.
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
  - Notification area, keyboard language and Mouse Hider.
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
- Position: bottom, left or right. Behavior: **Fixed** (reserves space), **Auto-hide** or **Overlay**. It hides automatically for full-screen apps.

### File Explorer: Arke
Taskbar Z doesn't touch File Explorer. For a modern, fast and good-looking file manager that fits right in with the menu bar and the dock, we recommend **[Arke](https://github.com/Koimsurai/Arke)**, a separate open-source project built in Rust: tabs, quick look, themes and instant search.

<p>
  <a href="https://github.com/Koimsurai/Arke/releases/latest"><b>⬇ Get Arke</b></a> · <a href="https://github.com/Koimsurai/Arke">github.com/Koimsurai/Arke</a>
</p>

The Taskbar Z installer offers to open Arke's page at the end, and **Preferences → Explorer** has a link to it too.

### And more
- **Mouse Hider** built in (off by default): hides the idle cursor, with a global shortcut to hide it instantly.
- **Preferences** in a glass window with a live preview: the dock and the menu bar show up while you move the sliders.
- **First-run tutorial**, which you can replay from General.
- **Settings backup**: automatic copies before every update, plus export and import.
- **Automatic updates** from GitHub releases.
- An optional **Windows service** that reopens Taskbar Z at every sign-in and after a crash.

<p align="center">
  <img src="assets/readme/preferences.png" alt="Taskbar Z Preferences window in English with language, startup and Windows service settings" width="720">
</p>

## Performance

Taskbar Z is a native Rust app. There's no Electron, no web view and no runtime to load: it draws its own glass with [tiny-skia](https://github.com/linebender/tiny-skia) and lets the Windows compositor (DWM) do the blur. When nothing is moving, it sleeps until Windows sends it a message. Animations run in step with the monitor's refresh rate and stop as soon as they end.

Measured on version 0.2.0-beta with 3 monitors (2560×1080 + 1366×768 + 900×1440):

| | Usage |
|---|---|
| CPU, idle (menu bar + dock on all 3 monitors) | **~0.04%** |
| CPU while the bar and dock slide in and out | ~0.4% of the CPU (~5% of one core), only during the animation |
| Drawing one frame | 0.3–2.7 ms |
| Memory (private) | **~60 MB**, with the bar and dock on all 3 monitors |
| Preferences window (only while open) | ~86 MB, 0.05% CPU |
| Windows service (optional) | ~2 MB, 0% CPU |
| Download | 9.4 MB installer (app 8.8 MB) |

<sub>Test machine: AMD Ryzen 5 1600 (6 cores / 12 threads), 24 GB RAM, Windows 11. Memory grows with the number and resolution of monitors, since each bar and dock keeps its own image.</sub>

## Installation

1. Download **[`TaskbarZ-Setup.exe`](https://github.com/asguth/taskbar-z/releases/latest/download/TaskbarZ-Setup.exe)** (always the latest version; each [release](https://github.com/asguth/taskbar-z/releases/latest) also has it as `TaskbarZ-Setup-<version>.exe`, with its `.sha256`).
2. Run it. The setup wizard follows the Windows light or dark theme and installs per user (no administrator needed) to `%LocalAppData%\Programs\TaskbarZ`, with a Start menu shortcut (and, if you want, one on the desktop). It starts with Windows.
3. Taskbar Z opens with a short tutorial. You can skip it.
4. Optional: get [Arke](https://github.com/Koimsurai/Arke) for a modern File Explorer.

**Updates** install by themselves in the background (Preferences → General → Update automatically).
**Uninstall:** Settings → Apps → Installed apps → Taskbar Z → Uninstall. It asks whether to keep your settings for next time.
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

English, Português (Brasil) and Español. By default, Taskbar Z follows the Windows display language; you can change it in Preferences → General → Language.
</details>

## VirusTotal

Every release installer is uploaded to [VirusTotal](https://www.virustotal.com) automatically by the [release workflow](.github/workflows/release.yml). If any antivirus flags it, the release is held as a draft and never published. Compare the SHA-256 below with the `.sha256` file attached to the release, or with `Get-FileHash TaskbarZ-Setup-<version>.exe` in PowerShell.

> New, unsigned programs sometimes get generic machine-learning detections (names ending in `!ml`, such as `Wacatac.B!ml`). These are false positives and are reported to the vendor whenever they show up.

<!-- VT:LINHAS -->
| Version | Date | SHA-256 | VirusTotal |
|---|---|---|---|
| [0.2.3-beta](https://github.com/asguth/taskbar-z/releases/tag/v0.2.3-beta) | 2026-12-11 | `7ffe76a3ba2a1013562e0ac67cfe38fca2e69319285be7b637b26fece4259eb1` | [2 / 69 · View report](https://www.virustotal.com/gui/file/7ffe76a3ba2a1013562e0ac67cfe38fca2e69319285be7b637b26fece4259eb1) (APEX and Tamiza ML false positives) |

## Building from source

```powershell
# Requires Rust (stable, edition 2024) and the MSVC toolchain
cargo build --release
.\target\release\TaskbarZ.exe              # the shell (menu bar + dock)
.\target\release\TaskbarZ.exe --config     # Preferences
.\target\release\TaskbarZ.exe --sair       # quit and restore the Windows taskbar
.\empacotar.ps1                            # builds dist\TaskbarZ-Setup-<version>.exe (needs Inno Setup 6.7.4+)
```

**Releases are built by GitHub Actions**, on a clean Windows machine, straight from the tagged commit ([workflow](.github/workflows/release.yml)). Each release links its build log and lists the installer's SHA-256 so you can check that what you downloaded is exactly what was built from this code.

Settings and logs: `%AppData%\TaskbarZ\`. The app icon is generated from the logo drawn in code: `TaskbarZ.exe --makeicon assets/TaskbarZ.ico`.

### Project layout
| Path | What it is |
|---|---|
| `src/shell` | Menu bar, dock, menus and thumbnails (Win32 + tiny-skia) |
| `src/preferencias.rs` | Preferences window (egui) |
| `src/i18n.rs` | Languages (pt-BR source, English and Spanish) |
| `installer` | Inno Setup script for the per-user installer (`taskbarz.iss`) and its wizard images |
| `src/atualizacao.rs` | Automatic updates from GitHub releases |

## Known limitations
- Brightness control only works on displays with DDC/CI (usually external monitors).
- Wi-Fi and Bluetooth toggles depend on the Windows radio API and show "Unavailable" without permission.

## Code signing policy

Taskbar Z is not code-signed yet. Once it is, Windows releases will be signed using a free code signing certificate provided by the [SignPath Foundation](https://signpath.org), with the certificate issued by [SignPath.io](https://signpath.io).

- Only builds made by the [GitHub Actions release workflow](.github/workflows/release.yml) from a tag in this repository are signed — never a build made on a personal machine. Each release lists the commit it was built from and the SHA-256 of the installer.
- What gets signed: `TaskbarZ.exe` and the installer `TaskbarZ-Setup-<version>.exe`.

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

Bug reports and ideas are welcome: [open an issue](https://github.com/asguth/taskbar-z/issues/new). In the app, **Preferences → About → Report a bug** fills in your Taskbar Z and Windows versions for you.

## License

[GNU GPL v3](LICENSE). Icons by [Phosphor](https://phosphoricons.com) (MIT, `assets/icones/LICENSE-phosphor`).

<sub>Keywords: Windows 11 taskbar replacement, macOS menu bar for Windows, macOS dock for Windows 11, Liquid Glass Windows theme, Mica, transparent taskbar, multi-monitor taskbar, Rust desktop app, open source.</sub>
