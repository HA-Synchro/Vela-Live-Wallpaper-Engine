//! Vela Core library: Tauri app setup, preview protocol, tray, policy loop.
//!
//! Layering: React UI -> Tauri commands -> AppCore -> DB, platform, host.
//! Core owns every rule. The UI renders read models and sends intent.

pub mod commands;
pub mod core;
pub mod db;
pub mod error;
pub mod models;
pub mod paths;
pub mod platform;
pub mod playlist;
pub mod policy;
pub mod settings;

use std::borrow::Cow;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tauri::http::{Request, Response, StatusCode};
use tauri::Manager;

use crate::core::host_manager::{HostManager, StateCallback};
use crate::core::manifest;
use crate::core::AppCore;
use crate::paths::VelaPaths;

/// Find the bundled sample packs: installed resource dir first, then the
/// repository folder during development.
fn resolve_samples_dir(app: &tauri::App) -> Option<PathBuf> {
    if let Ok(resource_dir) = app.path().resource_dir() {
        for candidate in [
            resource_dir.join("assets").join("samples"),
            resource_dir.join("samples"),
            resource_dir.join("_up_").join("assets").join("samples"),
        ] {
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("samples");
    if dev.is_dir() {
        return Some(dev);
    }
    None
}

fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("webp") => "image/webp",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/x-icon",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("txt") | Some("md") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                output.push((high * 16 + low) as u8);
                index += 3;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).into_owned()
}

fn plain(status: StatusCode, message: &str) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(Cow::Owned(message.as_bytes().to_vec()))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b"error"[..])))
}

/// Answer preview requests in chunks so video cards can show their first
/// frame without loading a whole multi-gigabyte file into memory.
const MAX_PREVIEW_RANGE_BYTES: u64 = 16 * 1024 * 1024;

/// Parse `Range: bytes=...` against a file of `len` bytes.
fn preview_range(header: &str, len: u64) -> Option<(u64, u64)> {
    if len == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    let (start_text, end_text) = spec.split_once('-')?;
    let start_text = start_text.trim();
    let end_text = end_text.trim();
    if start_text.is_empty() {
        let suffix: u64 = end_text.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        return Some((len.saturating_sub(suffix), len - 1));
    }
    let start: u64 = start_text.parse().ok()?;
    if start >= len {
        return None;
    }
    let end = if end_text.is_empty() {
        len - 1
    } else {
        end_text.parse::<u64>().ok()?.min(len - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn preview_read_range(path: &Path, start: u64, count: u64) -> std::io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(start))?;
    let size = usize::try_from(count).unwrap_or(usize::MAX);
    let mut buffer = vec![0u8; size];
    let mut filled = 0;
    while filled < buffer.len() {
        let read = file.read(&mut buffer[filled..])?;
        if read == 0 {
            break;
        }
        filled += read;
    }
    buffer.truncate(filled);
    Ok(buffer)
}

/// Serve `library/<id>/<relative path>` to the UI for previews and thumbnails.
/// Read-only, no directory listing, no path traversal, no symlink escape.
fn preview_response(
    app: &tauri::AppHandle,
    request: &Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let core = app.state::<Arc<AppCore>>();
    let raw_path = request.uri().path();
    let decoded = percent_decode(raw_path.trim_start_matches('/'));
    let mut parts = decoded.splitn(2, '/');
    let id = parts.next().unwrap_or_default();
    let relative = parts.next().unwrap_or_default();
    if id.is_empty() || relative.is_empty() || !manifest::is_safe_relative_file(relative) {
        return plain(StatusCode::BAD_REQUEST, "Bad request");
    }
    let library_root = &core.paths.library;
    let pack_dir = library_root.join(id);
    if !pack_dir.is_dir() {
        return plain(StatusCode::NOT_FOUND, "Not found");
    }
    let candidate = pack_dir.join(relative);
    if !paths::is_inside(&pack_dir, &candidate) {
        return plain(StatusCode::FORBIDDEN, "Forbidden");
    }
    let Ok(metadata) = std::fs::metadata(&candidate) else {
        return plain(StatusCode::NOT_FOUND, "Not found");
    };
    if !metadata.is_file() {
        return plain(StatusCode::NOT_FOUND, "Not found");
    }
    let len = metadata.len();
    let content_type = mime_for(&candidate);
    let range_header = request
        .headers()
        .get("range")
        .and_then(|value| value.to_str().ok());

    if let Some(header) = range_header {
        let Some((start, requested_end)) = preview_range(header, len) else {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header("Content-Type", "text/plain; charset=utf-8")
                .header("Content-Range", format!("bytes */{len}"))
                .body(Cow::Borrowed(b"Range not satisfiable".as_slice()))
                .unwrap_or_else(|_| {
                    plain(StatusCode::RANGE_NOT_SATISFIABLE, "Range not satisfiable")
                });
        };
        let count = (requested_end - start + 1).min(MAX_PREVIEW_RANGE_BYTES);
        let end = start + count - 1;
        return match preview_read_range(&candidate, start, count) {
            Ok(bytes) => Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header("Content-Type", content_type)
                .header("Accept-Ranges", "bytes")
                .header("Content-Length", bytes.len().to_string())
                .header("Content-Range", format!("bytes {start}-{end}/{len}"))
                .header("Cache-Control", "no-cache")
                .header("X-Content-Type-Options", "nosniff")
                .body(Cow::Owned(bytes))
                .unwrap_or_else(|_| plain(StatusCode::INTERNAL_SERVER_ERROR, "Read failed")),
            Err(_) => plain(StatusCode::NOT_FOUND, "Not found"),
        };
    }

    match std::fs::read(&candidate) {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", content_type)
            .header("Accept-Ranges", "bytes")
            .header("Content-Length", bytes.len().to_string())
            .header("Cache-Control", "no-cache")
            .header("X-Content-Type-Options", "nosniff")
            .body(Cow::Owned(bytes))
            .unwrap_or_else(|_| plain(StatusCode::INTERNAL_SERVER_ERROR, "Read failed")),
        Err(_) => plain(StatusCode::NOT_FOUND, "Not found"),
    }
}

pub fn run() {
    let paths = VelaPaths::default();
    if let Err(error) = paths.ensure() {
        eprintln!("Vela could not create its data folders: {error}");
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            crate::core::tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("vela-preview", |ctx, request| {
            preview_response(ctx.app_handle(), &request)
        })
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // The host reader thread calls this when state events arrive.
            let on_change: StateCallback = {
                let handle = app_handle.clone();
                Arc::new(move || {
                    use tauri::Emitter;
                    let _ = handle.emit("state-changed", serde_json::json!({}));
                })
            };

            let host = HostManager::new(&paths, on_change);
            let samples_dir = resolve_samples_dir(app);
            let core = AppCore::new(paths.clone(), host, Some(app_handle.clone()), samples_dir)?;
            core.log(&format!(
                "Vela started, data folder {}",
                paths.root.display()
            ));
            let core = Arc::new(core);
            app.manage(core.clone());

            crate::core::tray::create_tray(&app_handle)
                .map_err(|error| std::io::Error::other(format!("tray failed: {error}")))?;

            // Policy, health and playlist loop: every 500 ms.
            let loop_core = core.clone();
            std::thread::Builder::new()
                .name("vela-policy".to_string())
                .spawn(move || loop {
                    std::thread::sleep(Duration::from_millis(500));
                    loop_core.policy_tick();
                })?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Close hides to the tray. Quit lives in the tray menu.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::list_wallpapers,
            commands::import_paths,
            commands::remove_wallpaper,
            commands::update_wallpaper,
            commands::set_property,
            commands::apply_wallpaper,
            commands::apply_playlist,
            commands::next_wallpaper,
            commands::clear_display,
            commands::update_display_options,
            commands::save_playlist,
            commands::delete_playlist,
            commands::update_settings,
            commands::set_paused,
            commands::export_pack,
            commands::detect_displays,
            commands::locate_wallpaper,
            commands::open_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Vela");
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn preview_ranges_are_parsed() {
        assert_eq!(preview_range("bytes=0-", 100), Some((0, 99)));
        assert_eq!(preview_range("bytes=10-19", 100), Some((10, 19)));
        assert_eq!(preview_range("bytes=90-500", 100), Some((90, 99)));
        assert_eq!(preview_range("bytes=-10", 100), Some((90, 99)));
        assert_eq!(preview_range("bytes=100-", 100), None);
        assert_eq!(preview_range("bytes=20-10", 100), None);
        assert_eq!(preview_range("items=0-5", 100), None);
    }
}
