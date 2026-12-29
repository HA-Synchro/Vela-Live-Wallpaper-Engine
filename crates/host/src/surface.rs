//! Per-display surfaces: one borderless WebView2 window per monitor, parented
//! behind the desktop icons and kept at the bottom of the z-order.
//!
//! The host owns only rendering. It has no database and no playlist logic.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Once;
use std::time::{Duration, Instant};

use protocol::{
    FitMode, HostError, MediaKind, SurfaceConfig, SurfacePatch, SurfaceSource, SurfaceState,
    SurfaceStatus,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, IsWindow, RegisterClassW, SetParent,
    SetWindowPos, ShowWindow, HWND_BOTTOM, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    WNDCLASSW, WS_CLIPCHILDREN, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};
use wry::dpi::{PhysicalPosition, PhysicalSize, Position, Size};
use wry::http::{Request, Response};
use wry::raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use wry::{Rect, WebView, WebViewBuilder, WebViewId};

use crate::desktop_host::{self, AttachKind, AttachTarget, MonitorInfo};

pub const RUNTIME_JS: &str = include_str!("../runtime/runtime.js");
const MEDIA_HTML: &str = include_str!("../runtime/media.html");
const MEDIA_CSS: &str = include_str!("../runtime/media.css");
const MEDIA_JS: &str = include_str!("../runtime/media.js");

const SURFACE_CLASS: &str = "VelaHostSurfaceWindow";
const READY_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RANGE_BYTES: u64 = 64 * 1024 * 1024;

const MEDIA_CSP: &str =
    "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; media-src 'self'";

/// Message posted by a surface page back to the host.
pub struct IpcMessage {
    pub display_key: String,
    pub body: String,
}

struct Surface {
    config: SurfaceConfig,
    state: SurfaceState,
    reason: Option<String>,
    error: Option<HostError>,
    hwnd: HWND,
    webview: Option<WebView>,
    ready: bool,
    paused_target: bool,
    started_at: Instant,
}

impl Surface {
    fn status(&self) -> SurfaceStatus {
        SurfaceStatus {
            display_key: self.config.display_key.clone(),
            state: self.state,
            reason: self.reason.clone(),
            title: Some(self.config.title.clone()),
            error: self.error.clone(),
        }
    }

    fn evaluate(&self, script: &str) {
        if let Some(webview) = &self.webview {
            let _ = webview.evaluate_script(script);
        }
    }

    fn is_web(&self) -> bool {
        matches!(self.config.source, SurfaceSource::Web { .. })
    }

    fn pause_script(&self) -> &'static str {
        if self.is_web() {
            "window.__velaHost && window.__velaHost.setState('paused');"
        } else {
            "window.__velaMedia && window.__velaMedia.pause();"
        }
    }

    fn resume_script(&self) -> &'static str {
        if self.is_web() {
            "window.__velaHost && window.__velaHost.setState('playing');"
        } else {
            "window.__velaMedia && window.__velaMedia.resume();"
        }
    }
}

pub struct SurfaceManager {
    library_root: PathBuf,
    ipc_tx: Sender<IpcMessage>,
    surfaces: HashMap<String, Surface>,
}

impl SurfaceManager {
    pub fn new(library_root: PathBuf, ipc_tx: Sender<IpcMessage>) -> Self {
        ensure_window_class();
        Self {
            library_root,
            ipc_tx,
            surfaces: HashMap::new(),
        }
    }

    /// Create or replace the surface for one display.
    pub fn apply(&mut self, config: SurfaceConfig) -> Result<Vec<SurfaceStatus>, HostError> {
        if let Some(existing) = self.surfaces.remove(&config.display_key) {
            teardown(existing);
        }
        let display_key = config.display_key.clone();
        let transitions = self.create_surface(config, false)?;
        let _ = display_key;
        Ok(transitions)
    }

    fn create_surface(
        &mut self,
        config: SurfaceConfig,
        paused_target: bool,
    ) -> Result<Vec<SurfaceStatus>, HostError> {
        let monitors = desktop_host::enumerate_monitors();
        let monitor = monitors
            .iter()
            .find(|m| m.key == config.display_key)
            .cloned()
            .ok_or_else(|| {
                HostError::new(
                    "UNKNOWN_DISPLAY",
                    "No display with that key is connected.",
                    true,
                )
            })?;

        let target = desktop_host::find_desktop_host().ok_or_else(|| {
            HostError::new(
                "DESKTOP_ATTACH_FAILED",
                "Vela could not find the desktop window to attach to.",
                true,
            )
        })?;

        let hwnd = create_surface_window(&target, &monitor, &config.title)?;

        let url = match &config.source {
            SurfaceSource::Web { entry, .. } => {
                format!("http://vela-wallpaper.pack/{}", encode_path(entry))
            }
            SurfaceSource::Media { path, kind } => {
                let kind = match kind {
                    MediaKind::Video => "video",
                    MediaKind::Gif => "gif",
                    MediaKind::Image => "image",
                };
                format!(
                    "http://vela-wallpaper.media/media.html?kind={kind}&path={}&fit={}&loop={}&muted={}&volume={}",
                    percent_encode(path),
                    fit_string(config.fit),
                    if config.looped { "1" } else { "0" },
                    if config.muted || config.volume <= 0.0 { "1" } else { "0" },
                    config.volume.clamp(0.0, 1.0),
                )
            }
        };

        let bounds = Rect {
            position: Position::Physical(PhysicalPosition::new(0, 0)),
            size: Size::Physical(PhysicalSize::new(
                monitor.width.max(1) as u32,
                monitor.height.max(1) as u32,
            )),
        };

        let owner = HwndOwner(hwnd);
        let display_key = config.display_key.clone();
        let ipc_tx = self.ipc_tx.clone();
        let handler = build_protocol_handler(&config.source, &self.library_root);

        let mut builder = WebViewBuilder::new()
            .with_url(url)
            .with_bounds(bounds)
            .with_custom_protocol("vela-wallpaper".to_string(), handler)
            .with_ipc_handler(move |request: Request<String>| {
                let _ = ipc_tx.send(IpcMessage {
                    display_key: display_key.clone(),
                    body: request.body().clone(),
                });
            });

        if matches!(config.source, SurfaceSource::Web { .. }) {
            builder = builder.with_initialization_script(RUNTIME_JS);
        }

        let webview = builder.build_as_child(&owner).map_err(|error| {
            HostError::new(
                "SURFACE_FAILED",
                format!("The WebView2 surface could not be created: {error}"),
                true,
            )
        })?;

        let surface = Surface {
            config,
            state: SurfaceState::Starting,
            reason: None,
            error: None,
            hwnd,
            webview: Some(webview),
            ready: false,
            paused_target,
            started_at: Instant::now(),
        };
        let status = surface.status();
        self.surfaces.insert(status.display_key.clone(), surface);
        Ok(vec![status])
    }

    /// Pause one display, or every display when `display_key` is None.
    pub fn pause(&mut self, display_key: Option<&str>) -> Vec<SurfaceStatus> {
        let mut out = Vec::new();
        for (key, surface) in self.surfaces.iter_mut() {
            if display_key.is_some_and(|target| target != key) {
                continue;
            }
            surface.paused_target = true;
            if surface.state == SurfaceState::Playing || surface.state == SurfaceState::Starting {
                surface.state = SurfaceState::Paused;
                surface.reason = None;
                surface.error = None;
                let script = surface.pause_script();
                surface.evaluate(script);
                out.push(surface.status());
            }
        }
        out
    }

    /// Resume one display, or every display when `display_key` is None.
    pub fn resume(&mut self, display_key: Option<&str>) -> Vec<SurfaceStatus> {
        let mut out = Vec::new();
        for (key, surface) in self.surfaces.iter_mut() {
            if display_key.is_some_and(|target| target != key) {
                continue;
            }
            surface.paused_target = false;
            if surface.state == SurfaceState::Paused {
                surface.state = SurfaceState::Playing;
                surface.reason = None;
                let script = surface.resume_script();
                surface.evaluate(script);
                out.push(surface.status());
            }
        }
        out
    }

    /// Apply fit, FPS cap, loop, audio or pack properties without reloading.
    pub fn set_config(
        &mut self,
        display_key: &str,
        patch: SurfacePatch,
    ) -> Result<Vec<SurfaceStatus>, HostError> {
        if patch.properties.is_some()
            && !matches!(
                self.surfaces.get(display_key).map(|s| &s.config.source),
                Some(SurfaceSource::Web { .. })
            )
        {
            if let Some(surface) = self.surfaces.get(display_key) {
                if !matches!(surface.config.source, SurfaceSource::Web { .. }) {
                    return Err(HostError::new(
                        "INVALID_PATCH",
                        "This wallpaper has no properties.",
                        false,
                    ));
                }
            }
        }

        let Some(surface) = self.surfaces.get_mut(display_key) else {
            return Err(HostError::new(
                "NO_SURFACE",
                "No wallpaper is running on that display.",
                false,
            ));
        };

        if let Some(fit) = patch.fit {
            surface.config.fit = fit;
        }
        if let Some(fps_cap) = patch.fps_cap {
            surface.config.fps_cap = fps_cap.clamp(1, 120);
        }
        if let Some(looped) = patch.looped {
            surface.config.looped = looped;
        }
        if let Some(muted) = patch.muted {
            surface.config.muted = muted;
        }
        if let Some(volume) = patch.volume {
            surface.config.volume = volume.clamp(0.0, 1.0);
        }
        if let Some(properties) = patch.properties {
            if let SurfaceSource::Web {
                properties: current,
                ..
            } = &mut surface.config.source
            {
                for (key, value) in properties {
                    current.insert(key, value);
                }
            }
        }

        let script = js_apply_script(&surface.config);
        surface.evaluate(&script);
        Ok(vec![surface.status()])
    }

    /// Remove one surface (used by `clear_display`).
    pub fn stop(&mut self, display_key: &str) -> Vec<SurfaceStatus> {
        if let Some(surface) = self.surfaces.remove(display_key) {
            teardown(surface);
            vec![SurfaceStatus {
                display_key: display_key.to_string(),
                state: SurfaceState::Idle,
                reason: None,
                title: None,
                error: None,
            }]
        } else {
            Vec::new()
        }
    }

    /// Remove every surface but keep the host alive.
    pub fn stop_all(&mut self) -> Vec<SurfaceStatus> {
        let keys: Vec<String> = self.surfaces.keys().cloned().collect();
        let mut out = Vec::new();
        for key in keys {
            out.extend(self.stop(&key));
        }
        out
    }

    pub fn snapshot(&self) -> Vec<SurfaceStatus> {
        self.surfaces.values().map(Surface::status).collect()
    }

    /// Handle a message posted by a surface page.
    pub fn handle_ipc(&mut self, message: IpcMessage) -> Vec<SurfaceStatus> {
        let Some(surface) = self.surfaces.get_mut(&message.display_key) else {
            return Vec::new();
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&message.body) else {
            return Vec::new();
        };
        match value.get("type").and_then(|v| v.as_str()) {
            Some("vela-ready") => {
                if surface.ready {
                    return Vec::new();
                }
                surface.ready = true;
                surface.error = None;
                surface.state = if surface.paused_target {
                    SurfaceState::Paused
                } else {
                    SurfaceState::Playing
                };
                vec![surface.status()]
            }
            Some("vela-error") => {
                let code = value
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("SURFACE_ERROR")
                    .to_string();
                let text = value
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("The wallpaper could not be loaded.")
                    .to_string();
                let retryable = value
                    .get("retryable")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                surface.state = SurfaceState::Error;
                surface.error = Some(HostError {
                    code,
                    message: text,
                    detail: None,
                    retryable,
                });
                vec![surface.status()]
            }
            _ => Vec::new(),
        }
    }

    /// Periodic maintenance: start timeouts and window recovery.
    pub fn tick(&mut self) -> Vec<SurfaceStatus> {
        let mut out = Vec::new();
        let keys: Vec<String> = self.surfaces.keys().cloned().collect();
        for key in keys {
            let (needs_rebuild, timed_out) = match self.surfaces.get(&key) {
                Some(surface) => {
                    let alive = unsafe { IsWindow(Some(surface.hwnd)).as_bool() };
                    let timed_out = !surface.ready
                        && surface.state == SurfaceState::Starting
                        && surface.started_at.elapsed() > READY_TIMEOUT;
                    (!alive, timed_out)
                }
                None => continue,
            };

            if timed_out {
                if let Some(surface) = self.surfaces.get_mut(&key) {
                    surface.state = SurfaceState::Error;
                    surface.error = Some(HostError::new(
                        "SURFACE_TIMEOUT",
                        "The wallpaper did not start in time.",
                        true,
                    ));
                    out.push(surface.status());
                }
                continue;
            }

            if needs_rebuild {
                // The desktop window (or Explorer) was rebuilt. Drop the dead
                // surface and re-apply the last known configuration.
                if let Some(surface) = self.surfaces.remove(&key) {
                    let config = surface.config.clone();
                    let paused_target = surface.paused_target;
                    teardown(surface);
                    match self.create_surface(config, paused_target) {
                        Ok(transitions) => out.extend(transitions),
                        Err(error) => out.push(SurfaceStatus {
                            display_key: key.clone(),
                            state: SurfaceState::Error,
                            reason: None,
                            title: None,
                            error: Some(error),
                        }),
                    }
                }
            }
        }
        out
    }

    /// Monitor layout changed: move windows to their new rects, or drop
    /// surfaces whose display is gone.
    #[allow(dead_code)]
    pub fn relayout(&mut self) -> Vec<SurfaceStatus> {
        let monitors = desktop_host::enumerate_monitors();
        let keys: Vec<String> = self.surfaces.keys().cloned().collect();
        let mut out = Vec::new();
        for key in keys {
            let Some(monitor) = monitors.iter().find(|m| m.key == key).cloned() else {
                out.extend(self.stop(&key));
                continue;
            };
            if let Some(surface) = self.surfaces.get(&key) {
                unsafe {
                    let _ = SetWindowPos(
                        surface.hwnd,
                        Some(HWND_BOTTOM),
                        monitor.x,
                        monitor.y,
                        monitor.width,
                        monitor.height,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
                if let Some(webview) = &surface.webview {
                    let _ = webview.set_bounds(Rect {
                        position: Position::Physical(PhysicalPosition::new(0, 0)),
                        size: Size::Physical(PhysicalSize::new(
                            monitor.width.max(1) as u32,
                            monitor.height.max(1) as u32,
                        )),
                    });
                }
            }
        }
        out
    }
}

fn teardown(mut surface: Surface) {
    // Drop the WebView2 controller before the window it lives in.
    surface.webview.take();
    if !surface.hwnd.0.is_null() {
        unsafe {
            let _ = DestroyWindow(surface.hwnd);
        }
    }
}

fn ensure_window_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class_w = to_wide(SURFACE_CLASS);
        let class = WNDCLASSW {
            lpfnWndProc: Some(surface_window_proc),
            hInstance: instance.into(),
            lpszClassName: PCWSTR(class_w.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&class);
    });
}

unsafe extern "system" fn surface_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, message, wparam, lparam)
}

fn to_wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn create_surface_window(
    target: &AttachTarget,
    monitor: &MonitorInfo,
    title: &str,
) -> Result<HWND, HostError> {
    let parent = if target.kind == AttachKind::Fallback || target.hwnd.0.is_null() {
        None
    } else {
        Some(target.hwnd)
    };
    let instance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let class_w = to_wide(SURFACE_CLASS);
    let title_w = to_wide(title);

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            PCWSTR(class_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN,
            monitor.x,
            monitor.y,
            monitor.width.max(1),
            monitor.height.max(1),
            parent,
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(|error| {
        HostError::new(
            "DESKTOP_ATTACH_FAILED",
            format!("Vela could not create the wallpaper window: {error}"),
            true,
        )
    })?;

    if let Some(parent) = parent {
        unsafe {
            let _ = SetParent(hwnd, Some(parent));
        }
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            monitor.x,
            monitor.y,
            monitor.width.max(1),
            monitor.height.max(1),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(hwnd)
}

struct HwndOwner(HWND);

impl HasWindowHandle for HwndOwner {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = self.0 .0 as isize;
        let handle = std::num::NonZeroIsize::new(raw).ok_or(HandleError::Unavailable)?;
        let window = RawWindowHandle::Win32(Win32WindowHandle::new(handle));
        Ok(unsafe { WindowHandle::borrow_raw(window) })
    }
}

fn fit_string(fit: FitMode) -> &'static str {
    match fit {
        FitMode::Cover => "cover",
        FitMode::Contain => "contain",
        FitMode::Stretch => "stretch",
    }
}

fn js_apply_script(config: &SurfaceConfig) -> String {
    match &config.source {
        SurfaceSource::Web { properties, .. } => {
            let payload = serde_json::json!({
                "fpsCap": config.fps_cap,
                "properties": properties,
            });
            format!("window.__velaHost && window.__velaHost.apply({payload});")
        }
        SurfaceSource::Media { .. } => {
            let payload = serde_json::json!({
                "fit": fit_string(config.fit),
                "looped": config.looped,
                "muted": config.muted,
                "volume": config.volume,
            });
            format!("window.__velaMedia && window.__velaMedia.configure({payload});")
        }
    }
}

// ---------------------------------------------------------------------------
// vela-wallpaper:// server
// ---------------------------------------------------------------------------

type ProtocolHandler =
    Box<dyn Fn(WebViewId, Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> + Send + Sync>;

fn respond(
    status: u16,
    content_type: &str,
    csp: Option<&str>,
    body: Cow<'static, [u8]>,
) -> Response<Cow<'static, [u8]>> {
    let headers: Vec<(&str, String)> = csp
        .map(|value| ("Content-Security-Policy", value.to_string()))
        .into_iter()
        .collect();
    respond_with(status, content_type, &headers, body)
}

fn respond_with(
    status: u16,
    content_type: &str,
    headers: &[(&str, String)],
    body: Cow<'static, [u8]>,
) -> Response<Cow<'static, [u8]>> {
    let mut builder = Response::builder()
        .status(status)
        .header("Content-Type", content_type)
        .header("Cache-Control", "no-store")
        .header("X-Content-Type-Options", "nosniff");
    for (name, value) in headers {
        builder = builder.header(*name, value);
    }
    builder.body(body).unwrap_or_else(|_| {
        let mut fallback = Response::new(Cow::Borrowed(&b""[..]));
        *fallback.status_mut() =
            wry::http::StatusCode::from_u16(500).unwrap_or(wry::http::StatusCode::OK);
        fallback
    })
}

/// Parse a single `Range: bytes=...` header against a file of `len` bytes.
/// Returns the inclusive `(start, end)` pair.
pub fn parse_range(header: &str, len: u64) -> Option<(u64, u64)> {
    if len == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    let (start_text, end_text) = spec.split_once('-')?;
    let start_text = start_text.trim();
    let end_text = end_text.trim();
    if start_text.is_empty() {
        // Suffix range: the last N bytes.
        let suffix: u64 = end_text.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = len.saturating_sub(suffix);
        return Some((start, len - 1));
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

fn read_range(path: &Path, start: u64, count: u64) -> std::io::Result<Vec<u8>> {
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

/// Serve a media file. WebView2 asks for ranges while it plays video, so the
/// answer must support `Range`, `Accept-Ranges` and `Content-Length`.
fn asset_response(
    request: &Request<Vec<u8>>,
    requested: &str,
    canonical_root: &Path,
) -> Response<Cow<'static, [u8]>> {
    let not_found = || {
        respond(
            404,
            "text/plain; charset=utf-8",
            None,
            Cow::Borrowed(b"Not found".as_slice()),
        )
    };
    let Ok(canonical) = std::fs::canonicalize(requested) else {
        return not_found();
    };
    if !canonical.starts_with(canonical_root) {
        return respond(
            403,
            "text/plain; charset=utf-8",
            None,
            Cow::Borrowed(b"Forbidden".as_slice()),
        );
    }
    let Ok(metadata) = std::fs::metadata(&canonical) else {
        return not_found();
    };
    if !metadata.is_file() {
        return not_found();
    }
    let len = metadata.len();
    let content_type = mime_for(&canonical);
    let range_header = request
        .headers()
        .get("range")
        .and_then(|value| value.to_str().ok());

    if let Some(header) = range_header {
        let Some((start, requested_end)) = parse_range(header, len) else {
            return respond_with(
                416,
                "text/plain; charset=utf-8",
                &[("Content-Range", format!("bytes */{len}"))],
                Cow::Borrowed(b"Range not satisfiable".as_slice()),
            );
        };
        // Send at most 64 MB per answer, and keep Content-Range in step.
        let count = (requested_end - start + 1).min(MAX_RANGE_BYTES);
        let end = start + count - 1;
        return match read_range(&canonical, start, count) {
            Ok(bytes) => {
                let headers = [
                    ("Accept-Ranges", "bytes".to_string()),
                    ("Content-Length", bytes.len().to_string()),
                    ("Content-Range", format!("bytes {start}-{end}/{len}")),
                ];
                respond_with(206, content_type, &headers, Cow::Owned(bytes))
            }
            Err(_) => not_found(),
        };
    }

    match std::fs::read(&canonical) {
        Ok(bytes) => {
            let headers = [
                ("Accept-Ranges", "bytes".to_string()),
                ("Content-Length", bytes.len().to_string()),
            ];
            respond_with(200, content_type, &headers, Cow::Owned(bytes))
        }
        Err(_) => not_found(),
    }
}

fn build_protocol_handler(source: &SurfaceSource, library_root: &Path) -> ProtocolHandler {
    match source {
        SurfaceSource::Web {
            pack_id,
            entry,
            network,
            ..
        } => {
            let root = library_root.join(pack_id);
            let canonical_root = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
            let entry = entry.clone();
            let connect = if network.is_empty() {
                "connect-src 'none'".to_string()
            } else {
                let hosts: Vec<String> = network
                    .iter()
                    .map(|host| format!("https://{host}"))
                    .collect();
                format!("connect-src {}", hosts.join(" "))
            };
            let csp = format!(
                "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self'; font-src 'self'; {connect}"
            );
            Box::new(move |_id, request| {
                let relative = safe_relative(request.uri().path()).unwrap_or_default();
                let relative = if relative.is_empty() {
                    entry.clone()
                } else {
                    relative
                };
                let path = root.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
                let Ok(canonical) = std::fs::canonicalize(&path) else {
                    return respond(
                        404,
                        "text/plain; charset=utf-8",
                        Some(&csp),
                        Cow::Borrowed(b"Not found".as_slice()),
                    );
                };
                if !canonical.starts_with(&canonical_root) {
                    return respond(
                        403,
                        "text/plain; charset=utf-8",
                        Some(&csp),
                        Cow::Borrowed(b"Forbidden".as_slice()),
                    );
                }
                match std::fs::read(&canonical) {
                    Ok(bytes) => respond(200, mime_for(&canonical), Some(&csp), Cow::Owned(bytes)),
                    Err(_) => respond(
                        404,
                        "text/plain; charset=utf-8",
                        Some(&csp),
                        Cow::Borrowed(b"Not found".as_slice()),
                    ),
                }
            })
        }
        SurfaceSource::Media { .. } => {
            let canonical_root =
                std::fs::canonicalize(library_root).unwrap_or_else(|_| library_root.to_path_buf());
            Box::new(move |_id, request| {
                let uri = request.uri();
                match uri.path() {
                    "/media.html" => respond(
                        200,
                        "text/html; charset=utf-8",
                        Some(MEDIA_CSP),
                        Cow::Borrowed(MEDIA_HTML.as_bytes()),
                    ),
                    "/media.css" => respond(
                        200,
                        "text/css; charset=utf-8",
                        Some(MEDIA_CSP),
                        Cow::Borrowed(MEDIA_CSS.as_bytes()),
                    ),
                    "/media.js" => respond(
                        200,
                        "text/javascript; charset=utf-8",
                        Some(MEDIA_CSP),
                        Cow::Borrowed(MEDIA_JS.as_bytes()),
                    ),
                    "/runtime.js" => respond(
                        200,
                        "text/javascript; charset=utf-8",
                        Some(MEDIA_CSP),
                        Cow::Borrowed(RUNTIME_JS.as_bytes()),
                    ),
                    "/asset" => {
                        let requested = query_param(uri.query().unwrap_or(""), "path")
                            .map(|value| percent_decode(&value))
                            .unwrap_or_default();
                        asset_response(&request, &requested, &canonical_root)
                    }
                    _ => respond(
                        404,
                        "text/plain; charset=utf-8",
                        Some(MEDIA_CSP),
                        Cow::Borrowed(b"Not found".as_slice()),
                    ),
                }
            })
        }
    }
}

fn query_param(query: &str, name: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            if key == name {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&input[index + 1..index + 3], 16) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn encode_path(path: &str) -> String {
    path.split('/')
        .filter(|part| !part.is_empty())
        .map(percent_encode)
        .collect::<Vec<_>>()
        .join("/")
}

/// Normalize a URL path into a relative file path. Rejects `..`, absolute
/// paths and null bytes.
pub fn safe_relative(input: &str) -> Option<String> {
    let decoded = percent_decode(input);
    if decoded.contains('\0') {
        return None;
    }
    let mut parts = Vec::new();
    for part in decoded.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') {
            return None;
        }
        parts.push(part);
    }
    Some(parts.join("/"))
}

fn mime_for(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .map(|ext| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "webp" => "image/webp",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "woff2" => "font/woff2",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_reject_traversal() {
        assert_eq!(safe_relative("/index.html").as_deref(), Some("index.html"));
        assert_eq!(
            safe_relative("/assets/app.js").as_deref(),
            Some("assets/app.js")
        );
        assert_eq!(safe_relative("/../secret.txt"), None);
        assert_eq!(safe_relative("/assets/../../secret.txt"), None);
        assert_eq!(safe_relative("/C:/Windows/win.ini"), None);
        assert_eq!(safe_relative("/..%2fsecret.txt"), None);
        assert_eq!(safe_relative("/%2e%2e/secret.txt"), None);
        assert_eq!(safe_relative("/a\0b"), None);
    }

    #[test]
    fn percent_encoding_round_trips_paths() {
        let original = "C:\\Users\\zyron\\AppData\\Local\\Vela\\library\\aurora\\clip 1.mp4";
        let encoded = percent_encode(original);
        assert!(!encoded.contains('\\'));
        assert!(!encoded.contains(' '));
        assert_eq!(percent_decode(&encoded), original);
    }

    #[test]
    fn mime_types_cover_v1_formats() {
        assert_eq!(
            mime_for(Path::new("index.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            mime_for(Path::new("app.js")),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(mime_for(Path::new("preview.webp")), "image/webp");
        assert_eq!(mime_for(Path::new("clip.mp4")), "video/mp4");
        assert_eq!(
            mime_for(Path::new("file.unknown")),
            "application/octet-stream"
        );
    }

    #[test]
    fn query_parameters_are_parsed() {
        assert_eq!(
            query_param("kind=video&path=C%3A%5Cclip.mp4&fit=cover", "path").as_deref(),
            Some("C%3A%5Cclip.mp4")
        );
        assert_eq!(query_param("kind=video", "path"), None);
    }

    #[test]
    fn range_headers_are_parsed() {
        assert_eq!(parse_range("bytes=0-", 100), Some((0, 99)));
        assert_eq!(parse_range("bytes=10-19", 100), Some((10, 19)));
        assert_eq!(parse_range("bytes=90-500", 100), Some((90, 99)));
        assert_eq!(parse_range("bytes=-10", 100), Some((90, 99)));
        assert_eq!(parse_range("bytes=-500", 100), Some((0, 99)));
        assert_eq!(parse_range("bytes=100-", 100), None);
        assert_eq!(parse_range("bytes=20-10", 100), None);
        assert_eq!(parse_range("bytes=-0", 100), None);
        assert_eq!(parse_range("items=0-5", 100), None);
        assert_eq!(parse_range("bytes=0-", 0), None);
    }

    #[test]
    fn asset_answers_range_requests_with_206() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path().canonicalize().expect("canonical root");
        let clip = root.join("clip.webm");
        std::fs::write(&clip, b"0123456789").expect("write clip");
        let request = Request::builder()
            .uri("http://vela-wallpaper.media/asset")
            .header("range", "bytes=2-5")
            .body(Vec::new())
            .expect("request");
        let response = asset_response(&request, &clip.to_string_lossy(), &root);
        assert_eq!(response.status(), 206);
        assert_eq!(response.body().as_ref(), b"2345");
        assert_eq!(
            response
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok()),
            Some("bytes 2-5/10")
        );
        assert_eq!(
            response
                .headers()
                .get("accept-ranges")
                .and_then(|v| v.to_str().ok()),
            Some("bytes")
        );
        assert_eq!(
            response
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok()),
            Some("4")
        );

        let plain = Request::builder()
            .uri("http://vela-wallpaper.media/asset")
            .body(Vec::new())
            .expect("request");
        let full = asset_response(&plain, &clip.to_string_lossy(), &root);
        assert_eq!(full.status(), 200);
        assert_eq!(full.body().as_ref(), b"0123456789");
        assert_eq!(
            full.headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok()),
            Some("10")
        );
    }
}
