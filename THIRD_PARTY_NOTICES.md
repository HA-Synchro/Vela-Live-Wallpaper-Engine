# Third-party notices

Vela's own source code is licensed under GPL-3.0-or-later (see `LICENSE`).
This file lists the third-party software and content that Vela uses or
bundles. Exact versions are pinned in `Cargo.lock` and `package-lock.json`.
A generated, complete version of this list is written to `LICENSE_REPORT.md`
by `node scripts/license-report.mjs` and attached to every release.

## Rust crates (linked into Vela and `vela-host.exe`)

| Crate | License | Use |
| --- | --- | --- |
| tauri | MIT OR Apache-2.0 | App window, IPC, tray, single instance, bundler |
| wry | MIT OR Apache-2.0 | WebView2 child webviews inside `vela-host.exe` |
| tao | Apache-2.0 OR MIT | Window handling used by Tauri and wry |
| windows (windows-rs) | MIT OR Apache-2.0 | WorkerW attach, monitors, power, session, registry |
| rusqlite (bundled SQLite) | MIT (rusqlite), SQLite public domain | Local library database |
| serde, serde_json | MIT OR Apache-2.0 | Protocol and manifest JSON |
| sha2 | MIT OR Apache-2.0 | SHA-256 hashing of imported files |
| hex | MIT OR Apache-2.0 | Hex encoding of hashes and ids |
| uuid | Apache-2.0 OR MIT | Pack ids and session tokens |
| zip | MIT | Reading `.vela` / `.zip` packs and writing exports |
| walkdir | MIT OR Unlicense | Scanning pack folders |
| tauri-plugin-dialog | MIT OR Apache-2.0 | Native open/save dialogs |
| tauri-plugin-single-instance | MIT OR Apache-2.0 | One running Vela per user session |
| raw-window-handle | MIT OR Apache-2.0 | Window handle hand-off to wry |
| webview2-com | MIT OR Apache-2.0 | WebView2 COM bindings used by wry |
| windows-core / windows-sys and other transitive crates | MIT OR Apache-2.0 (see `LICENSE_REPORT.md`) | Runtime support |

Build-time crates (not shipped in the installer) are listed in
`LICENSE_REPORT.md` as well.

## npm packages (UI and build tooling)

| Package | License | Use |
| --- | --- | --- |
| react, react-dom | MIT | UI rendering |
| zustand | MIT | Small UI state store |
| lucide-react | ISC | Icons |
| @tauri-apps/api | MIT OR Apache-2.0 | typed IPC and events from the UI |
| @tauri-apps/plugin-dialog | MIT OR Apache-2.0 | open/save dialogs |
| @tauri-apps/cli (dev) | MIT OR Apache-2.0 | `tauri dev` and `tauri build` |
| vite, @vitejs/plugin-react (dev) | MIT | UI dev server and bundler |
| typescript (dev) | Apache-2.0 | Type checking |
| vitest (dev) | MIT | UI unit tests |

## Runtimes and tools

- **Microsoft Edge WebView2 Runtime** — free Microsoft runtime, included with
  Windows 10 and 11. Vela does not bundle a fixed runtime in v1. The
  installer can bootstrap it when it is missing.
- **NSIS** — zlib license. Used by Tauri to build the NSIS installer and
  uninstaller.
- **Rust toolchain, Node.js, Vite** — build tools only, not redistributed with
  the installer.

## Sample packs and content

The eight bundled sample packs (`assets/samples/*`) were made for Vela and
are released under **CC0-1.0** (public domain dedication). Each pack contains
its own `LICENSE` and `CREDITS.txt`. They contain original code and generated
imagery only: no third-party wallpaper files, music, fonts or trademarks.

No code, assets, previews or scene format from Wallpaper Engine or any other
wallpaper application is used. Vela is a clean-room project with its own
name, icon and code.

## libmpv (not included)

libmpv is not part of v1 and is not linked or shipped. If a later version adds
it, it must be built with `-Dgpl=false`, dynamically linked, and shipped with
its LGPL-2.1+ license text and a source offer.

## License texts

The full text of the GNU General Public License v3.0 is in `LICENSE`. License
texts for the crates and npm packages are in the crates' and packages' own
repositories and in the `LICENSE_REPORT.md` generated for each release. Before
a release, run `cargo deny check licenses` and confirm every dependency is
compatible with GPL-3.0.
