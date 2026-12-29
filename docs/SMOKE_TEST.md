# Smoke-test report — Vela 1.0.0

Date: 2026-12-29
Machine: Windows (Git Bash), x64. Rust 1.101.0 MSVC, Node 26.15.1,
WebView2 Runtime 159.0.4402.78, Visual Studio 2022 Build Tools.

This report separates what was **seen** in this build session from what still
needs a person on a real Windows desktop.

## Automated checks — run and passed

| Check | Command | Result |
| --- | --- | --- |
| Format | `cargo fmt --all --check` | Pass (exit 0) |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | Pass (exit 0) |
| Rust tests | `cargo test --workspace` | Pass, exit 0 |
| UI typecheck + build | `npm run build` | Pass, exit 0 |
| UI unit tests | `npm test` | 4 files, 38 tests passed |
| Host sidecar | `node scripts/build-host.mjs` | Pass; `src-tauri/binaries/vela-host-x86_64-pc-windows-msvc.exe` and `target/debug/vela-host.exe` written |
| Installer | `npm run tauri build` | Pass; `target/release/bundle/nsis/Vela_1.0.0_x64-setup.exe` (2,248,071 bytes) |
| License report | `node scripts/license-report.mjs LICENSE_REPORT.md` | Written: 656 lines covering Cargo.lock crates, npm packages and sample packs; 14 other-platform crates point to crates.io |
| Checksums | `node scripts/checksums.mjs release ...` | `release/SHA256SUMS.txt` written |

Rust test totals: 9 protocol + 46 core unit + 12 core integration (fake host
transport) + 7 library integration + 4 host helper = 78 passed, 0 failed.

The NSIS script (`target/release/nsis/x64/installer.nsi`) includes
`vela.exe`, the sidecar `vela-host.exe` and all 8 sample packs under
`_up_\assets\samples\`.

## Checksum of this build

```
d0c684c2be9c81f5a7cc7c9722afe75a122bbce826ee4cc4c8b1f2132e334e3b  Vela_1.0.0_x64-setup.exe
```

## UI preview — browser with mock Core (no Windows desktop)

Seen on `npm run dev:ui` (Vite on 127.0.0.1:5173) in the preview browser:

- Library screen: sidebar, hero, 8 sample cards, inspector with properties
  for the selected pack.
- Explore screen: feature grid and pack list. No console errors.
- Displays screen: two mock displays, selected display panel with fit,
  audio and fullscreen-pause controls.
- Playlists screen: playlist list, editor with ordered items, rotation and
  apply controls.
- Settings screen: tabs render; About tab shows the Licenses list.

This preview uses the browser mock (`mockApi.ts`), not Core. It does not
show real host or database behaviour.

## Not tested — needs a person on a real Windows desktop

These items were **not** run in this session. They are listed in
`docs/TESTING.md` and must be done on real Windows 10 and Windows 11 before
a release:

- WorkerW attach behind desktop icons, icon and taskbar interaction.
- Fullscreen auto-pause timing (under 1 second), lock, battery and remote
  desktop pause.
- Explorer restart recovery and host crash restart on the real desktop.
- Audio playback on the real surface.
- Tray icon and menu appearance and behaviour.
- Real `vela.exe` launch, first-run sample seeding, real import dialogs.
- Running the NSIS installer and uninstaller on a clean PC, SmartScreen
  behaviour, and the keep-library prompt.

No desktop behaviour is claimed from the headless or fake-host runs.
