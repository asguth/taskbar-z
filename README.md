<p align="right"><b>English</b> · <a href="README.pt-BR.md">Português</a></p>

<p align="center">
  <img src="assets/readme/cover.png" alt="Taskbar Z on Windows 11: Liquid Glass menu bar, Z menu, calendar and dock" width="100%">
</p>

<h1 align="center">Taskbar Z</h1>

<p align="center">
  <b>A Liquid Glass menu bar and dock for Windows 11.</b><br>
  A free, open-source replacement for the Windows 11 taskbar, inspired by macOS and built for multiple monitors.
</p>

<p align="center">
  <a href="https://github.com/asguth/taskbar-z/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/asguth/taskbar-z?include_prereleases&style=for-the-badge&color=0A84FF"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078D4?style=for-the-badge&logo=windows11&logoColor=white">
  <img alt="Made with Rust" src="https://img.shields.io/badge/Rust-2024-B7410E?style=for-the-badge&logo=rust&logoColor=white">
  <a href="LICENSE"><img alt="License GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-34C759?style=for-the-badge"></a>
  <a href="https://github.com/asguth/taskbar-z/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/asguth/taskbar-z/total?style=for-the-badge&color=8E8E93"></a>
</p>

<p align="center">
  <a href="https://github.com/asguth/taskbar-z/releases/latest"><b>Download for Windows 11</b></a> ·
  <a href="#what-it-does">Features</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="https://github.com/asguth/taskbar-z/issues/new">Report a bug</a>
</p>

---

## What it does

Taskbar Z replaces the Windows 11 taskbar with a menu bar at the top and a dock at the bottom (or on either side), on the monitors you choose. It is a native Rust app: no Electron, no browser running behind it, no Windhawk or mod loader.

Quit it and the Windows taskbar and cursor go back to normal, even after a crash.

### Liquid Glass

Menu bar, dock, menus, thumbnails and Preferences share one glass material. Windows blurs what is behind the window, and Taskbar Z draws a lens on top: thinner at the edges, lit from above, with a slight color split on the rim. Transparency, blur, rim light and tint are sliders in **Preferences → Appearance**, in light or dark.

Windows only hands apps an already blurred background, so the glass doesn't bend what is behind it the way Apple's does.

### Menu bar

- The focused app's name and menus. Classic Win32 apps show their own native menus.
- Status icons you can drag to reorder: network, Bluetooth, displays (DDC/CI brightness per monitor), power, sound, tray and keyboard language.
- Control Center with Wi-Fi, Bluetooth, hotspot, Do Not Disturb, brightness, volume, microphone and now playing.
- Calendar on the clock, and a Z menu with system settings, sleep, restart and shut down.

### Dock

- Pinned and open apps, magnification, live window thumbnails and the Recycle Bin.
- Drag to reorder, drag out to unpin, drop a file to pin it. Separators are in the right-click menu.
- Fixed, auto-hide or overlay. It hides by itself for full-screen apps.
- Each monitor's dock can show only the windows on that monitor.

### Window animations

- Minimize with **Genie** or **Scale**, drawn on the GPU from the window's real image. Restoring from the dock plays it backwards.
- Apps opened from the dock come out of their icon, which can bounce, pulse, shake, blink or rise.
- Maximizing and closing stay instant. The Windows minimize animation is turned off only while Taskbar Z is running with its own.

### Everything else

- **Mouse Hider** (off by default) hides the idle cursor and has a global shortcut.
- **11 languages**: English, Português, Español, Deutsch, Français, Русский, 日本語, 한국어, 简体中文, 繁體中文 and ไทย.
- **Automatic updates** from GitHub releases, with an optional test channel (RC).
- **Settings backup** before every update, plus export and import.
- An optional **Windows service** reopens Taskbar Z at sign-in and after a crash.

<p align="center">
  <img src="assets/readme/preferences.png" alt="Taskbar Z Preferences window made of Liquid Glass, with language, startup and Windows service settings" width="760">
</p>

### Goes well with

Two separate open-source projects, also in Rust:

- **[Arke](https://github.com/Koimsurai/Arke)**, a file manager with tabs, quick look, themes and instant search. Taskbar Z doesn't touch File Explorer.
- **[Argus](https://github.com/Ray-lea/Argus)**, a task manager with 30 days of usage history. If it replaces Task Manager, the Z menu opens it too.

## Performance

When nothing moves, Taskbar Z sleeps until Windows sends it a message. Animations follow the monitor's refresh rate and stop when they end.

Measured on 0.4.0 with 3 monitors (2560×1080, 1366×768 and 900×1440), on 2026-12-22, with the PC in normal use:

| | Usage |
|---|---|
| CPU, bar and dock on all 3 monitors, both on auto-hide | **0.05% to 0.16%** of the CPU (0.6% to 1.9% of one core) |
| Drawing the dock's glass | ~0.08 ms (0.73 ms in 0.3.2) |
| Window animations | ~60 fps on a 60 Hz monitor, ~0.2 ms of work per frame |
| Memory (private) | **~150 MB** with window animations on, since they keep pictures of recent windows |
| Preferences, only while open | ~120 MB |
| App size | 9.4 MB |

<sub>AMD Ryzen 5 1600 (12 threads), 24 GB of RAM, Windows 11. Memory grows with the number and resolution of the monitors.</sub>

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

Taskbar Z is built for **Windows 11**. It relies on the Windows 11 compositor for the background blur.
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

Every release installer is uploaded to [VirusTotal](https://www.virustotal.com) automatically by the [release workflow](.github/workflows/release.yml). If any antivirus flags it, the release is held as a draft until it has been reviewed; known false positives are listed in the table. Compare the SHA-256 below (also in the release notes) with `Get-FileHash TaskbarZ-Setup.exe` in PowerShell.

> **Known false positives in 0.4.0-beta:** APEX (`Malicious`) and Bkav (`W32.Malware.754985B1`), 2 of 70 engines. Both names are generic, which is common for new, unsigned programs. The installer is built on GitHub from the public code, so you can check the build log and the SHA-256 yourself.

<!-- VT:LINHAS -->
| Version | Date | SHA-256 | VirusTotal |
|---|---|---|---|
| [0.4.0-beta](https://github.com/asguth/taskbar-z/releases/tag/v0.4.0-beta) | 2026-12-22 | `ebe4dc43c01b3a7e893b89af96637a1ddd5f5ff55722d5976e666233f2da2448` | [2 / 70 · View report](https://www.virustotal.com/gui/file/ebe4dc43c01b3a7e893b89af96637a1ddd5f5ff55722d5976e666233f2da2448) (false positives from APEX and Bkav) |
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

<sub>Keywords: Windows 11 taskbar replacement, macOS menu bar for Windows, macOS dock for Windows 11, Liquid Glass for Windows, transparent taskbar, multi-monitor taskbar, Rust desktop app, open source.</sub>
