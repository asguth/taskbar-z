# Contributing to Taskbar Z

Thanks for wanting to help! Bug reports, ideas, translations and pull requests are all welcome.
Issues and pull requests can be written in **English or Portuguese**.

## Reporting a bug

- In the app, **Preferences → About → Report a bug** opens a new issue with your Taskbar Z version, Windows version and number of monitors already filled in. Nothing is sent until you submit it.
- Or [open an issue](https://github.com/asguth/taskbar-z/issues/new) by hand. Please include:
  - what you did, what you expected and what happened;
  - your monitors (how many, resolution, scale) and dock/menu bar settings, if it is about layout;
  - the end of the log, `%AppData%\TaskbarZ\log.txt`.
- An antivirus flagged a release? Open an issue with the antivirus name and the detection name, so it can be reported to the vendor as a false positive.

## Building

Requirements: **Windows 11**, [Rust](https://rustup.rs) stable (edition 2024) and the MSVC toolchain (Visual Studio Build Tools with "Desktop development with C++").

```powershell
cargo build --release
cargo test --bin TaskbarZ
```

| Command | What it does |
|---|---|
| `.\target\release\TaskbarZ.exe` | Runs the shell (menu bar + dock) |
| `.\target\release\TaskbarZ.exe --config` | Opens Preferences |
| `.\target\release\TaskbarZ.exe --sair` | Quits and gives the Windows taskbar back |
| `.\target\release\TaskbarZ.exe --restaurar` | Emergency: restores the Windows taskbar and cursor |
| `.\empacotar.ps1` | Builds the installer in `dist\` |

### Testing without breaking your desktop

- Only one shell runs per session. If you have Taskbar Z installed, quit it first (`TaskbarZ.exe --sair` from the installed copy) and then run your build.
- If you installed the **Windows service** from a build in `target\`, the service keeps reopening that exe. Install the service only from the installed copy, or build tests into another folder: `cargo build --release --target-dir target\teste`.
- Window animations turn off the Windows minimize/maximize animation **for the session only**. If your build crashes, it comes back at the next sign-in, or run `--restaurar`.

## Code

- The code, comments and identifiers are in **Portuguese** (`src/shell/dock.rs`, `janelas`, `desenhar`...). Please keep it that way so the project reads as one piece. Commit messages too.
- Win32 goes through `windows-sys`; COM/WinRT through the `windows` crate. Drawing is software (tiny-skia + fontdue) on layered windows; the blur comes from DWM.
- Keep it light: the shell sleeps when nothing moves and animations run in step with the monitor (`DwmFlush`). If you add an animation, check the fps line it writes to the log (`efeito ...: N fps`).
- Don't add a dependency for a few lines of code.
- New non-trivial logic gets a small test next to it (`#[cfg(test)] mod testes`).

### UI rules

- Sizes, radii and padding in multiples of 8.
- Nested shapes are concentric: inner radius = outer radius − gap.
- Toggles, buttons and value capsules are pills (radius = half the height).
- Preferences traffic lights have no ×/−/+ symbols, only a glow on hover.

### Translations

The Portuguese text is the key. A new string in the UI needs:

1. an entry in `TABELA` in `src/i18n.rs` with English and Spanish;
2. the next number at the end of `src/i18n/chaves.txt` (append only, never renumber);
3. a line `number<TAB>translation` in each of `src/i18n/{de,fr,ja,ko,ru,th,zh-CN,zh-TW}.txt`.

`cargo test --bin TaskbarZ` fails if any language is missing a string or a `{}`. Fixing a translation is a one-line pull request: edit the line in the language file.

## Pull requests

1. Fork, create a branch from `main` and keep the change focused on one thing.
2. `cargo build --release` with no new warnings and `cargo test --bin TaskbarZ` passing.
3. Try it on the real desktop (see above), ideally with more than one monitor if you touched the bar or the dock.
4. Describe what changed and how you tested it; screenshots help a lot for visual changes.

Pull requests are reviewed by a committer before merging (see the code signing policy in the [README](README.md#code-signing-policy)).

## Releases

Releases are made only by the maintainer, by pushing a tag. GitHub Actions builds the installer on a clean machine, checks the tag against `Cargo.toml`, scans it on VirusTotal and publishes it with its SHA-256. Tags with `rc` go out as pre-releases for the test channel. Nobody builds or uploads a release by hand.

## Code from other projects

Taskbar Z is GPL-3.0. Only bring in code whose license allows it, and say where it came from. Projects we recommend (Arke, Argus) are AGPL-3.0: their logos are included unchanged with a note in `assets/`, but their code is not copied into Taskbar Z.

## License

By contributing, you agree that your contribution is licensed under the [GNU GPL v3](LICENSE).
