# Testing Vela

## Automated checks

Run these before every milestone report (same list as the build plan):

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run build
```

`npm run build` runs `tsc --noEmit` and `vite build` for the UI. UI unit
tests: `npm test` (Vitest, separate from the Rust tests).

Where the automated tests live:

| Area | File | Covers |
| --- | --- | --- |
| Host protocol | `crates/protocol/src/lib.rs` | Message round-trip, 1 MB limit, token constant-time match, command/event shapes |
| Pause policy | `src-tauri/src/policy.rs` | Full policy matrix: user, lock, remote, battery, fullscreen per display, every toggle |
| Playlists | `src-tauri/src/playlist.rs` | Interval bounds, name/items validation, wrap-around, single-item loop, shuffle never repeats current |
| Manifest gate | `src-tauri/src/core/manifest.rs` | Schema, entry safety, network hosts, property bounds, value clamping, defaults, unknown keys kept |
| Database | `src-tauri/src/db/mod.rs` | Migrations, foreign keys, wallpaper/property round-trip, assignments, settings, playlist order |
| Settings | `src-tauri/src/settings.rs` | Defaults, patch merge, invalid FPS fallback, volume clamp |
| Library pipeline | `src-tauri/tests/library.rs` | Import folder/zip/media, traversal and limits, dedup, export and re-import, missing file |
| Host helpers | `crates/host/src/surface.rs` | MIME types, query parsing, percent encoding, relative path traversal |
| Core + fake host | `src-tauri/tests/core.rs` | Apply and errors, consent gate, missing file, property validation, playlists apply/next/wrap/delete, audio exclusivity, display options, settings flow, master pause |
| UI helpers | `apps/desktop/src/lib/*.test.ts` | Filtering, validation, formatting, mock API behaviour |

## What CI can verify

The GitHub Actions workflow `.github/workflows/release.yml` runs on
`windows-latest` for every push and pull request: format, Clippy with
`-D warnings`, workspace tests, UI typecheck and build. On a `v*` tag it also
builds the host, builds the NSIS installer, generates `LICENSE_REPORT.md` and
`SHA256SUMS.txt`, and creates a GitHub Release with the notes, the checksums,
the notices and the installer.

## What CI cannot verify

CI has no interactive desktop. Nobody can see the WorkerW window, the
WebView2 surfaces or the tray there. A person must run the smoke checklist
below on a real Windows 10 and Windows 11 PC before a release.

## Manual Windows smoke checklist

Use a clean Windows 10 22H2 or Windows 11 x64 PC (or a fresh user account).
Record the result in `docs/SMOKE_TEST.md`.

### M0 — shell

1. `npm run tauri dev` (or install the NSIS build). The dark window opens at
   1440 x 900, minimum 1040 x 680, centered.
2. The tray icon shows the Vela mark. Right-click shows Open Vela, Pause or
   resume, Next wallpaper, Quit.
3. Starting Vela a second time focuses the first window.

### M1 — desktop vertical slice

1. Apply a sample pack on Display 1. It appears **behind the desktop icons**.
2. Desktop icons can be selected, right-click opens the desktop menu, the
   taskbar works, Win+D still shows the wallpaper host correctly.
3. Open a fullscreen game or video on that display. The wallpaper pauses
   within 1 second. Close it: the wallpaper resumes.
4. Lock the PC (Win+L) and unlock: paused while locked, resumes after.
5. Unplug the power cable on a laptop: paused; plug in: resumes. (Toggle in
   Settings must change this.)
6. Remote Desktop into the PC: paused.
7. Restart Explorer (Task Manager → Windows Explorer → Restart). The
   wallpaper comes back within 2 seconds or after re-probing.
8. Change the primary display resolution or arrangement. Surfaces follow the
   monitor rectangles.
9. Tray → Quit. The surfaces stay until Explorer repaints; `vela-host.exe` is
   gone from Task Manager.
10. Kill `vela-host.exe` in Task Manager. Within 3 seconds a new host starts
    and the wallpaper returns.

### M2 — library

1. Import a mixed batch of 10 files (MP4, WebM, GIF, WebP, PNG, JPG, a
   `.vela` pack, a broken file). Valid files show previews and survive an
   app restart; the broken file gives one clear error.
2. Search, filter by kind, filter favorites, sort. Rename, favorite, export
   a pack, re-import it (duplicate is detected), remove with and without
   deleting files.
3. Delete a wallpaper file on disk, restart. The card shows the missing
   state. Locate re-links it.

### M3 — web packs and properties

1. Import the sample `.vela` export of `aurora-drift` as a non-bundled pack,
   apply it: the consent sheet appears first. Allow: the pack runs with its
   declared properties in the inspector; changes apply live.
2. Deny: nothing is applied.
3. A pack with a network host in `permissions.network` loads only that host;
   a pack without it cannot reach the network.

### M4 — playlists and displays

1. Create two playlists with 1-minute rotation, one shuffled, one sequential.
   Apply one to Display 1 and another to Display 2. Both rotate on time.
2. Set audio on Display 1 only. Display 2 has no audio.
3. Next wallpaper from the tray advances. Pause or resume from the tray
   pauses both.
4. Unplug a monitor: its surface is removed without error. Reconnect and
   Detect: it returns.

### M5 — settings, onboarding, autostart

1. First run shows the welcome tour. It applies a sample pack and sets the
   power-saving defaults.
2. Turn off each pause rule and confirm the pause no longer happens. Restore
   defaults brings them back.
3. Frame-rate cap 15 / 30 / 60 changes smoothly; GPU use drops at 15.
4. Start with Windows: off by default. Turn on → registry
   `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` has a Vela value;
   after logon Vela starts hidden to the tray. Turn off removes it.
5. Mute and volume apply live to the display with audio.

### M6 — packaging

1. Run `Vela_<version>_x64-setup.exe` as a normal user (no admin prompt).
   Installation completes; Vela starts; the sidecar `vela-host.exe` is next
   to `vela.exe` in the install folder.
2. `SHA256SUMS.txt` matches the installer (`Get-FileHash -Algorithm SHA256`).
3. Uninstall: app and autostart entry are removed, the wizard asks whether to
   keep the library.

## Real desktop behaviour that only a person can confirm

- WorkerW attach order: behind icons (`WorkerW`), then `Progman`, then
  bottom-most window. Visible only on a real desktop.
- Fullscreen auto-pause timing (must be under 1 second).
- Lock, battery, remote desktop pause toggles.
- Explorer restart recovery.
- Audio from one display only.
- Tray icon and menu appearance.
- SmartScreen warning on an unsigned installer.
- NSIS uninstall prompt about keeping the library.

Do not claim any of these from a headless or mock run.
