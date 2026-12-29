# Vela architecture

Vela is one repository with two sides that cannot drift apart:

- **Core** (Rust): `src-tauri/` (the Tauri app `vela.exe`), sharing the wire
  types in `crates/protocol/` with the sidecar.
- **UI** (React + TypeScript + Vite): `apps/desktop/`. It renders read models
  and sends typed commands. It owns no rule.

```
┌──────────────────────────────┐        typed Tauri commands         ┌──────────────────────────────────┐
│  UI  apps/desktop (React)    │ ──────────────────────────────────► │  Core  src-tauri (Rust)          │
│  screens, inspector, store   │ ◄────────────────────────────────── │  AppCore: rules, DB, policy,     │
│  browser mock for dev:ui     │   events: library/playlist/display/ │  playlists, host lifecycle       │
└──────────────────────────────┘   state/settings-changed, toast     └──────┬───────────┬───────────────┘
                                                                             │           │
                                                            SQLite (rusqlite)│           │ named pipe, token,
                                                            %LOCALAPPDATA%   │           │ JSON lines, ≤ 1 MB
                                                                             ▼           ▼
                                                                  ┌──────────────────────────────┐
                                                                  │ vela-host.exe (sidecar)      │
                                                                  │ pipe.rs · desktop_host.rs ·  │
                                                                  │ surface.rs · runtime/        │
                                                                  │ WorkerW + WebView2 surfaces  │
                                                                  └──────────────────────────────┘
```

## Process model

| Process | Role |
| --- | --- |
| `vela.exe` | The Tauri app window, tray, single instance, Core, SQLite, policy loop, playlist timers, file work |
| `vela-host.exe` | Sidecar started by Core. It owns no database and makes no rules. It attaches WebView2 surfaces behind desktop icons and plays what Core tells it |
| WebView2 Runtime | Microsoft runtime that renders each surface (video, GIF, image, web pack) |

Core is the only writer of state. The host holds only a copy of the last
configuration per display (`desired`), which Core re-applies after any restart.

## Shared protocol (`crates/protocol`)

- Line-delimited JSON over a per-user Windows named pipe (`\\.\pipe\vela-host-<hash>`,
  FNV-1a hash of the user name). No localhost server, no TCP port.
- Every request is `{ id, command }`. The first command must be
  `hello { token, protocol }`. The token is 64 random hex characters created
  by Core for each host start, compared in constant time, never logged, never
  sent to the UI, never stored in the database.
- Messages over 1 MB (`MAX_MESSAGE_BYTES`) are rejected on both sides before
  parsing.
- Commands: `hello`, `apply`, `pause`, `resume`, `setConfig`, `snapshot`,
  `stop`, `stopAll`, `shutdown`. Responses echo `id` with `ok`, `result` or
  `error`. Events: `state` (surface changed) and `heartbeat { seq }`.
- `SurfaceConfig` is shared by both sides: display key, title, source
  (`Web { packId, entry, properties, network }` or `Media { path, kind }`),
  fit, fps cap, looped, muted, volume. `SurfacePatch` carries live changes.

## Core layout (`src-tauri/src`)

| Module | Responsibility |
| --- | --- |
| `commands/` | 19 Tauri commands. Each is a thin async wrapper around one `AppCore` method |
| `core/mod.rs` | `AppCore`: bootstrap, import, update, set property, apply, playlists, settings, export, policy tick, playlist rotation, logs |
| `core/host_manager.rs` | Spawn `vela-host.exe`, pipe handshake, request/response with ids, restart on 3 missed heartbeats (3 s), re-apply desired config, one automatic retry, `shutdown` |
| `core/library.rs` | Import pipeline: validate, copy, hash (SHA-256), deduplicate, preview, store; remove, locate, export; seeded samples |
| `core/manifest.rs` | `vela.json` parsing and validation gate, property value validation, defaults |
| `core/tray.rs` | Tray menu: Open Vela, Pause or resume, Next wallpaper, Quit |
| `db/` | SQLite schema v1, migrations with `PRAGMA user_version`, queries. WAL mode, foreign keys on |
| `platform/windows.rs` | Displays (`EnumDisplayMonitors`, DPI, friendly name), environment sample (fullscreen foreground window, battery, lock/display off, remote session), autostart (`HKCU\...\Run`), open folder |
| `policy.rs` | Pure pause policy function |
| `playlist.rs` | Pure playlist rules: interval bounds, name, items, next index with shuffle |
| `settings.rs` | Settings defaults, validation, JSON patch merge |
| `models.rs` | Read models sent to the UI (camelCase) |
| `paths.rs` | `%LOCALAPPDATA%\Vela` layout |
| `error.rs` | One error shape: `{ code, message, detail, retryable }` |

### Events from Core

`library-changed`, `playlist-changed`, `display-changed`, `state-changed`,
`settings-changed`, `toast`. The UI refetches the affected read model on an
event; it never guesses.

### Policy loop

A background thread calls `AppCore::policy_tick()` every 500 ms:

1. Sample the environment (fullscreen foreground app per display, battery,
   lock / display off, remote session) through `platform::sample_environment`.
2. `host.maintain()`: if the host missed three heartbeats (3 s) it is killed,
   restarted and the desired configuration is re-applied.
3. For each display with content, `policy::evaluate` returns Running or
   Paused{reason}. Core sends `pause`/`resume` only when the decision changes.
   Rules: user pause > lock > remote > battery > fullscreen (that display only).
   Every rule is a toggle in Settings.
4. Playlist rotation: when the per-display timer is due, `next_wallpaper`
   loads the next item and applies it.

A pause or resume finishes in under one second because the tick is 500 ms and
the host pauses the WebView2 surface directly.

### Host lifecycle

- Core resolves `vela-host.exe` next to `vela.exe` (installed) or
  `target/debug/vela-host.exe` (development), or `VELA_HOST_EXE`.
- Start: `vela-host.exe --pipe <name> --token <token> --library <dir>`.
  Core waits up to 6 s for the pipe, sends `hello` with a 4 s timeout. A
  failed start is not retried more than once every 2 s (no spawn storm).
- Crash: the reader thread sees EOF, sets `connected = false`, emits
  `state-changed`. The policy loop restarts the host and re-applies the last
  configuration per display.
- Quit: `shutdown` (host stops surfaces and exits), 2 s grace, then kill.

## Host layout (`crates/host`)

| Module | Responsibility |
| --- | --- |
| `main.rs` | Parse args, create pipe, message loop, dispatch commands, heartbeat every 1 s, shutdown on pipe EOF |
| `pipe.rs` | Named-pipe server: token check in constant time, 1 MB line limit, writer thread |
| `desktop_host.rs` | WorkerW probe order: `WorkerW` behind icons (`FindWindowEx` on `Progman`/`SHELLDLL_DefView`), then `Progman`, then bottom-most window. Handles Explorer restart (re-probe when `WorkerW` disappears) |
| `surface.rs` | One wry/WebView2 child webview per display, placed on the desktop host at the monitor rectangle; pause/resume, fit, FPS cap, loop, mute/volume, apply patch |
| `runtime/media.html` + `media.js` + `media.css` | Media surface: video/image/GIF, fit, loop, volume, requestVideoFrameCallback frame skip for the FPS cap |
| `runtime/runtime.js` | Web pack surface: loads the pack entry from the custom protocol, passes properties, applies `data-vela-paused` and property changes, shows a clear error card on load failure |

### Web pack security

Every pack is untrusted code, including bundled samples.

- `vela.json` is a gate: schema 1, id slug, title, type `web` or `media`,
  relative `entry` and `preview` inside the pack, exact HTTPS host list
  (`permissions.network`), at most 64 properties with validated definitions.
  Unknown keys and unknown property types are preserved, not rejected.
- Archives (`.vela`, `.zip`) are checked before any byte is written: max
  512 MB archive, max 2 GB extracted, max 2000 entries, max depth 8, no
  absolute paths, no `..`, no drive letters, no symlinks, known extensions
  only.
- Folders: max depth 8, same extension allowlist, reparse points skipped.
- Web packs are served from the `vela-wallpaper://` custom scheme. On Windows
  wry maps it to `http://vela-wallpaper.<first-segment>/...`; the host serves
  only `library\<packId>\<entry dir>` with no traversal and no directory
  listing.
- CSP has no network by default. Only the exact hosts listed in
  `permissions.network` are added to the surface CSP, as `https://<host>`.
  No inline script, no `eval`, no `unsafe-eval`.
- First apply of a non-bundled web pack requires consent. Core rejects
  `apply_wallpaper` / `apply_playlist` with `NEEDS_CONSENT` until the id is
  in `settings.consentedPacks`. Bundled samples skip the sheet.
- No `shell-open`, no filesystem plugin for the UI. Core does all file work.

### Media surface

- The media file is loaded from `http://vela-wallpaper.media/media.html?...`
  only after the host validated the request came from the app's own scheme
  and the path is inside the library folder.
- Fit: `cover` (default), `contain`, `stretch`. Loop toggle. Mute and volume
  from Core (`muted = settings.muted || !assignment.audio`).
- FPS cap 15 / 30 / 60: video pauses frame updates with
  `requestVideoFrameCallback` + a timer; CSS/canvas web packs get a
  `data-vela-fps` hint and the runtime skips animation frames.

## Data model (SQLite, schema v1)

| Table | Columns |
| --- | --- |
| `wallpapers` | id PK, title, kind (`video`/`gif`/`image`/`web`), dir, entry, preview, source_sha256 UNIQUE, width, height, duration_ms, license, author, favorite, missing, tags (JSON), bundled, manifest (JSON), created_at, updated_at |
| `properties` | wallpaper_id + key PK, value_json |
| `playlists` | id PK, name, interval_sec, shuffle, created_at |
| `playlist_items` | playlist_id + position PK, wallpaper_id |
| `assignments` | display_key PK, wallpaper_id, playlist_id, audio, fit, fps_cap, looped, updated_at |
| `settings` | key PK, value_json (one row per setting field) |

- An assignment points at either a wallpaper or a playlist, never both
  (enforced by Core; applying one clears the other).
- Audio on one display at a time: setting `audio = true` for one display
  clears it on all others and mutes their surfaces.
- Deleting a wallpaper clears assignments that point at it and cascades its
  playlist items and property values.
- Missing-file state: on bootstrap and locate, Core checks that each
  wallpaper's entry file still exists and marks `missing` when it does not.
  Applying a missing wallpaper fails with `MISSING_FILE`; the UI offers
  Locate or Remove.
- Property definitions are re-derived from the stored `manifest` JSON; values
  live in `properties`. Setting a property validates the value against the
  definition and pushes a live `setConfig` to the host for displays showing
  that wallpaper.

## Library pipeline

1. Input: file, folder, `.vela` or `.zip`.
2. Media files: extension + magic bytes (MP4/WebM `ftyp`/EBML, GIF, PNG, JPG,
   WebP), HEVC hint (`UNSUPPORTED_CODEC`), SHA-256 dedup, copy into
   `library\<id>\<file>`, title from file name.
3. Packs (folder or archive): entry/extraction checks, `vela.json` gate,
   copy files, hash the canonical tree, stable id from the manifest id
   (unique suffix on collision), store defaults for properties.
4. Sample packs: on first run only (`.samples-seeded` marker), copied from
   the resource folder `assets/samples/*` into the library with `bundled = 1`.
5. Export: `.vela` zip with the manifest (from the pack's `vela.json` or a
   generated one), entry, preview if present, and `CREDITS.txt`.

## Preview protocol

`vela-preview://` (Windows: `http://vela-preview.localhost/<id>/<path>`)
serves read-only files from `library\<id>\` to the UI for previews and
thumbnails. It validates the id and relative path, rejects traversal, and
checks that the canonical path is inside the pack folder.

## Security and privacy notes

- No network calls at runtime. No telemetry, no analytics, no crash upload.
- No admin rights, no service, no driver, no firewall rule, no listening
  socket. Only a named pipe in the user's session.
- Log file `logs\vela.log` (5 MB x 3 rotation) records lifecycle and errors.
  Session tokens and user file contents are never logged.
- Autostart is a per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
  entry, off by default.

## Design choices beyond the plan

- **wry instead of webview2-com directly**: the host embeds WebView2 child
  webviews through `wry 0.58` (the same wrapper Tauri uses) and uses the
  `windows` crate for all Win32 window, WorkerW, monitor and power calls.
- **Schema extensions**: `wallpapers.tags`, `wallpapers.bundled`,
  `wallpapers.manifest`; `assignments.looped`; settings as key/value rows.
  Extra host command `stop { displayKey }`. Extra Tauri command
  `update_display_options`.
- **All eight sample packs are web packs** (canvas/DOM), not two video loops:
  they keep the installer small and need no codec or ffmpeg during the build.
  Each has a generated `preview.webp`.
- **Session master pause lives in Core** (`master_paused`), not in the
  database: it resets on restart as "session" implies. Automatic pause
  reasons per display are kept in memory and shown as `reason` on surfaces.
- **First-run onboarding**: real build shows the welcome tour
  (`settings.onboardingDone = false` default); the browser mock defaults to
  done so `npm run dev:ui` opens the main screens directly.
