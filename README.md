# Vela

Vela is a free live wallpaper studio for Windows 10 and 11 (x64). It puts
video, GIF, image and interactive web wallpapers behind your desktop icons.
No account. No ads. No telemetry. No paid service. GPL-3.0-or-later.

## What Vela does

- **Library**: import MP4, WebM, GIF, WebP, PNG and JPG files, or `.vela` /
  `.zip` web packs. Search, filter, sort, mark favorites, rename, export and
  remove. Vela copies each file into its own library folder and leaves the
  original untouched.
- **Displays**: choose a wallpaper or playlist for each display, set fit
  (cover, contain, stretch), loop, frame-rate cap and audio. Audio plays on
  one display at a time.
- **Playlists**: save a set of wallpapers with a rotation interval of one
  minute to 24 hours, with optional shuffle.
- **Explore**: the eight sample packs that come with Vela, all made for Vela
  and released as CC0. No download and no catalog server are needed.
- **Settings**: pause rules (fullscreen app, battery, lock, remote desktop),
  frame-rate cap, mute and volume, start with Windows, logs, licenses.
- **Tray**: Open Vela, Pause or resume, Next wallpaper, Quit. Closing the
  window hides Vela to the tray; Quit stops the renderer.
- **Web pack controls**: packs can declare properties (range, toggle, color,
  select) that change live while a wallpaper plays. Web packs run without
  network access unless their `vela.json` lists exact HTTPS hosts, and a
  non-bundled pack needs your consent before its first run.

## Install

1. Download `Vela_<version>_x64-setup.exe` from the releases page.
2. Run it. The installer needs no administrator rights (per-user install).
3. Verify the download with `SHA256SUMS.txt` (see below).

Windows 10 22H2 or Windows 11, x64. Vela uses the Microsoft Edge WebView2
Runtime, which is already on Windows 10 and 11. If it is missing, the
installer bootstraps it.

### SmartScreen and checksums

The installer is not code-signed: a code-signing certificate costs money and
the project is free. Windows SmartScreen may show "Windows protected your PC"
on first run. Click **More info**, check the file name, then click **Run
anyway**.

Every release also publishes `SHA256SUMS.txt`. To check your download in
PowerShell:

```powershell
Get-FileHash .\Vela_1.0.0_x64-setup.exe -Algorithm SHA256
```

Compare the output with the line for that file in `SHA256SUMS.txt`. If the
hashes match, the file was not changed after the release build.

## Build from source

Prerequisites, all free:

- Windows 10 22H2 or Windows 11, x64
- Visual Studio Build Tools 2022 with "Desktop development with C++"
- Rust stable (MSVC toolchain)
- Node.js LTS and Git

Commands:

```bash
# install UI dependencies (package-lock.json is committed)
npm install

# fast visual work: browser + mock Core, no Windows desktop needed
npm run dev:ui

# full app: builds the host sidecar, starts Tauri, loads the UI
npm run tauri dev

# checks, run before every milestone report
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run build

# release: host sidecar + NSIS installer in target/release/bundle/nsis/
npm run build:host
npm run tauri build
```

On a fresh machine, run `npm run build:host` once before `npm run tauri dev`
so that `target/debug/vela-host.exe` exists.

Release helpers:

```bash
node scripts/license-report.mjs                       # LICENSE_REPORT.md
node scripts/checksums.mjs release <installer> ...    # SHA256SUMS.txt
```

## Where Vela keeps its files

Everything stays on this PC under `%LOCALAPPDATA%\Vela`:

| Path | Content |
| --- | --- |
| `library.db` | SQLite index: wallpapers, properties, playlists, assignments, settings |
| `library\<id>\` | Copied wallpaper files and packs |
| `cache\previews\` | Preview cache |
| `logs\vela.log` | Log file, 5 MB x 3 files. Session tokens are never logged. |
| `host\` | WebView2 data for the wallpaper renderer |

No admin rights, no Windows service, no driver, no firewall rule, no
background server. Uninstalling removes the app and its autostart entry and
asks whether to keep the library.

## Sample packs

All eight packs are original works made for Vela and released as CC0-1.0
(public domain dedication). Each pack has its own `LICENSE` and `CREDITS.txt`.

| Pack | Title | Kind | Description |
| --- | --- | --- | --- |
| `aurora-drift` | Aurora Drift | Web (canvas) | Slow aurora curtains over a night sky |
| `neon-tide` | Neon Tide | Web (canvas) | Glowing neon waves along a dark horizon |
| `slow-orbit` | Slow Orbit | Web (canvas) | Planets on quiet orbits around a soft star |
| `deep-forest` | Deep Forest | Web (canvas) | Layered fog and fireflies between trees |
| `rain-on-glass` | Rain on Glass | Web (canvas) | Raindrops sliding down a misted pane |
| `paper-kites` | Paper Kites | Web (canvas) | Paper kites fluttering over hills |
| `midnight-clock` | Midnight Clock | Web (DOM + canvas) | A minimal clock with a soft glow |
| `star-dust` | Star Dust | Web (canvas) | Drifting dust and faint constellations |

All eight are self-contained web packs drawn with canvas, CSS and JavaScript.
No third-party files, music, fonts or trademarks are included. Each pack
ships a `preview.webp` still image.

## Project documents

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — processes, layers, data
  model, security rules, design choices.
- [`docs/TESTING.md`](docs/TESTING.md) — automated checks, manual Windows
  smoke checklist, and what CI cannot verify.
- [`docs/SMOKE_TEST.md`](docs/SMOKE_TEST.md) — smoke-test report for this
  build.
- [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) — dependency and sample
  notices.
- [`LICENSE`](LICENSE) — GPL-3.0-or-later.

## Known limits (v1)

- Windows 10/11 x64 only.
- Playback formats are what WebView2 plays: H.264/AAC MP4 and WebM video,
  GIF, animated WebP, WebP, PNG, JPG, plus web packs. HEVC, MKV, MOV and AVI
  are not supported in v1.
- Web packs run without network access unless their manifest lists exact
  HTTPS hosts.
- The installer is unsigned, so SmartScreen can warn on first run.

## License

Vela is free software: you can redistribute it and/or modify it under the
terms of the GNU General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later
version. See `LICENSE`. Vela is an independent clean-room project and is not
affiliated with Wallpaper Engine. It uses no code or assets from Wallpaper
Engine or from other wallpaper apps.
