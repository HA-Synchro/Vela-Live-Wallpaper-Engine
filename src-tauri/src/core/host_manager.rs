//! Core side of the host contract: spawn vela-host.exe, talk over a named
//! pipe, keep the runtime state, restart on crash and re-apply the last
//! known configuration.
//!
//! Hard limits: the session token is never logged, messages over 1 MB are
//! rejected by the protocol layer, and a host that misses three heartbeats
//! is killed and restarted.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use protocol::{
    encode_line, parse_event, parse_response, FitMode, HostCommand, HostError, HostEvent,
    HostRequest, HostResponse, SurfaceConfig, SurfacePatch, SurfaceSource, SurfaceState,
    SurfaceStatus, PROTOCOL_VERSION,
};

use crate::error::{ApiError, ApiResult};
use crate::paths::VelaPaths;

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
pub const HEARTBEAT_LIMIT: Duration = Duration::from_secs(3);

/// Live state reported by the host.
#[derive(Debug, Default)]
pub struct RuntimeState {
    pub connected: bool,
    pub surfaces: Vec<SurfaceStatus>,
    pub last_error: Option<HostError>,
    pub last_heartbeat: Option<Instant>,
    pub heartbeat_seq: u64,
}

impl RuntimeState {
    pub fn apply_status(&mut self, status: SurfaceStatus) {
        if status.state == SurfaceState::Idle {
            self.surfaces
                .retain(|s| s.display_key != status.display_key);
        } else if let Some(existing) = self
            .surfaces
            .iter_mut()
            .find(|s| s.display_key == status.display_key)
        {
            *existing = status;
        } else {
            self.surfaces.push(status);
        }
    }

    pub fn apply_event(&mut self, event: HostEvent) {
        match event {
            HostEvent::Heartbeat { seq } => {
                self.heartbeat_seq = seq;
                self.last_heartbeat = Some(Instant::now());
            }
            HostEvent::State {
                display_key,
                state,
                reason,
                title,
                error,
            } => {
                self.apply_status(SurfaceStatus {
                    display_key,
                    state,
                    reason,
                    title,
                    error,
                });
            }
        }
    }

    pub fn snapshot(&self) -> Vec<SurfaceStatus> {
        self.surfaces.clone()
    }
}

pub type StateCallback = Arc<dyn Fn() + Send + Sync>;

/// Transport between Core and Host. The real one is a Windows named pipe; the
/// tests use a scripted fake.
pub trait Transport: Send {
    fn send_line(&mut self, line: &str) -> ApiResult<()>;
    fn recv_response(&mut self, timeout: Duration) -> ApiResult<Option<HostResponse>>;
    fn is_alive(&self) -> bool;
}

struct PipeTransport {
    writer: File,
    responses: Receiver<HostResponse>,
    alive: Arc<AtomicBool>,
}

impl Transport for PipeTransport {
    fn send_line(&mut self, line: &str) -> ApiResult<()> {
        self.writer
            .write_all(line.as_bytes())
            .and_then(|_| self.writer.write_all(b"\n"))
            .and_then(|_| self.writer.flush())
            .map_err(|error| {
                ApiError::new(
                    "HOST_IO",
                    format!("Could not write to the renderer: {error}"),
                )
                .retryable()
            })
    }

    fn recv_response(&mut self, timeout: Duration) -> ApiResult<Option<HostResponse>> {
        match self.responses.recv_timeout(timeout) {
            Ok(response) => Ok(Some(response)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Ok(None),
        }
    }

    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }
}

fn spawn_reader(
    pipe: File,
    runtime: Arc<Mutex<RuntimeState>>,
    responses: Sender<HostResponse>,
    alive: Arc<AtomicBool>,
    on_change: StateCallback,
) {
    thread::spawn(move || {
        let reader = BufReader::new(pipe);
        for line in reader.lines() {
            let Ok(text) = line else { break };
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            if let Ok(response) = parse_response(text) {
                let _ = responses.send(response);
                continue;
            }
            if let Ok(event) = parse_event(text) {
                if let Ok(mut guard) = runtime.lock() {
                    guard.apply_event(event);
                }
                on_change();
            }
        }
        alive.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = runtime.lock() {
            guard.connected = false;
        }
        on_change();
    });
}

/// FNV-1a hash of the user name. One pipe per signed-in user.
pub fn pipe_name_for_user(user: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in user.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("\\\\.\\pipe\\vela-host-{hash:016x}")
}

/// Per-user pipe name with a random nonce for this Core process. The nonce
/// keeps a new Core from colliding with a renderer that did not exit cleanly.
fn current_pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".to_string());
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    format!("{}-{}", pipe_name_for_user(&user), &nonce[..12])
}

fn fresh_token() -> String {
    let first = uuid::Uuid::new_v4();
    let second = uuid::Uuid::new_v4();
    format!("{}{}", first.simple(), second.simple())
}

const HOST_NAMES: [&str; 2] = ["vela-host.exe", "vela-host-x86_64-pc-windows-msvc.exe"];

/// Find vela-host.exe next to the app, or the name with the target triple that
/// Tauri uses for sidecars in development.
pub fn resolve_host_exe() -> PathBuf {
    if let Some(path) = std::env::var_os("VELA_HOST_EXE") {
        return PathBuf::from(path);
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    resolve_host_exe_near(&exe_dir)
}

/// Look in the app folder, then in each parent folder. Tauri dev runs the app
/// from `target/debug/build/vela/<hash>/out`, while the renderer is copied to
/// `target/debug`.
fn resolve_host_exe_near(exe_dir: &Path) -> PathBuf {
    for dir in exe_dir.ancestors().take(6) {
        for name in HOST_NAMES {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    exe_dir.join("vela-host.exe")
}

fn open_pipe(name: &str) -> std::io::Result<File> {
    OpenOptions::new().read(true).write(true).open(name)
}

pub struct HostManager {
    paths: VelaPaths,
    exe: PathBuf,
    pipe_name: String,
    token: String,
    child: Option<Child>,
    transport: Option<Box<dyn Transport>>,
    next_id: u64,
    pub runtime: Arc<Mutex<RuntimeState>>,
    on_change: StateCallback,
    /// Last configuration per display. Re-applied after a restart.
    desired: HashMap<String, SurfaceConfig>,
    last_start_attempt: Option<Instant>,
    last_start_error: Option<ApiError>,
}

impl HostManager {
    pub fn new(paths: &VelaPaths, on_change: StateCallback) -> Self {
        Self {
            paths: paths.clone(),
            exe: resolve_host_exe(),
            pipe_name: current_pipe_name(),
            token: fresh_token(),
            child: None,
            transport: None,
            next_id: 0,
            runtime: Arc::new(Mutex::new(RuntimeState::default())),
            on_change,
            desired: HashMap::new(),
            last_start_attempt: None,
            last_start_error: None,
        }
    }

    /// Test entry point: inject a fake transport and no child process.
    pub fn with_transport(
        paths: &VelaPaths,
        transport: Box<dyn Transport>,
        on_change: StateCallback,
    ) -> Self {
        let mut manager = Self::new(paths, on_change);
        manager.transport = Some(transport);
        manager
    }

    pub fn runtime_snapshot(&self) -> Vec<SurfaceStatus> {
        self.runtime
            .lock()
            .map(|guard| guard.snapshot())
            .unwrap_or_default()
    }

    pub fn is_connected(&self) -> bool {
        self.transport
            .as_ref()
            .is_some_and(|transport| transport.is_alive())
            && self
                .runtime
                .lock()
                .map(|guard| guard.connected)
                .unwrap_or(false)
    }

    /// Make sure the host process is running and the handshake is done.
    pub fn ensure_started(&mut self) -> ApiResult<()> {
        if self.is_connected() {
            return Ok(());
        }
        // Avoid a spawn storm when the exe is missing or broken.
        if let Some(last) = self.last_start_attempt {
            if last.elapsed() < Duration::from_secs(2) {
                if let Some(error) = &self.last_start_error {
                    return Err(error.clone());
                }
            }
        }
        self.last_start_attempt = Some(Instant::now());
        match self.start_process() {
            Ok(()) => {
                self.last_start_error = None;
                Ok(())
            }
            Err(error) => {
                self.last_start_error = Some(error.clone());
                Err(error)
            }
        }
    }

    fn start_process(&mut self) -> ApiResult<()> {
        self.terminate_host();
        if !self.exe.exists() {
            return Err(ApiError::new(
                "HOST_MISSING",
                "The Vela renderer (vela-host.exe) is missing.",
            )
            .detail(format!("Expected it at {}.", self.exe.display()))
            .retryable());
        }

        let child = Command::new(&self.exe)
            .arg("--pipe")
            .arg(&self.pipe_name)
            .arg("--token")
            .arg(&self.token)
            .arg("--library")
            .arg(&self.paths.library)
            .arg("--parent-pid")
            .arg(std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| {
                ApiError::new(
                    "HOST_UNAVAILABLE",
                    format!("Could not start the renderer: {error}"),
                )
                .retryable()
            })?;
        self.child = Some(child);

        // Wait for the pipe to appear. The host creates it as soon as it starts.
        let deadline = Instant::now() + Duration::from_secs(6);
        let mut last_error: Option<ApiError> = None;
        while Instant::now() < deadline {
            match open_pipe(&self.pipe_name) {
                Ok(file) => {
                    let writer = file.try_clone().map_err(|error| {
                        ApiError::new(
                            "HOST_IO",
                            format!("Could not open the renderer pipe: {error}"),
                        )
                        .retryable()
                    })?;
                    let (tx, rx) = mpsc::channel();
                    let alive = Arc::new(AtomicBool::new(true));
                    spawn_reader(
                        file,
                        self.runtime.clone(),
                        tx,
                        alive.clone(),
                        self.on_change.clone(),
                    );
                    self.transport = Some(Box::new(PipeTransport {
                        writer,
                        responses: rx,
                        alive,
                    }));

                    let hello = HostCommand::Hello {
                        token: self.token.clone(),
                        protocol: PROTOCOL_VERSION,
                    };
                    match self.request(hello, Duration::from_secs(4)) {
                        Ok(_) => {
                            if let Ok(mut guard) = self.runtime.lock() {
                                guard.connected = true;
                                guard.last_heartbeat = Some(Instant::now());
                                guard.last_error = None;
                            }
                            (self.on_change)();
                            return Ok(());
                        }
                        Err(error) => {
                            last_error = Some(error);
                            break;
                        }
                    }
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(100));
                    // If the child already died, no point waiting the full deadline.
                    if let Some(child) = self.child.as_mut() {
                        if let Ok(Some(status)) = child.try_wait() {
                            last_error = Some(
                                ApiError::new(
                                    "HOST_UNAVAILABLE",
                                    format!("The renderer exited during startup ({status})."),
                                )
                                .retryable(),
                            );
                            break;
                        }
                    }
                }
            }
        }

        self.terminate_host();
        Err(last_error.unwrap_or_else(|| {
            ApiError::new("HOST_UNAVAILABLE", "The renderer did not start in time.").retryable()
        }))
    }

    /// Kill the host process and drop the transport.
    fn terminate_host(&mut self) {
        self.transport = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Ok(mut guard) = self.runtime.lock() {
            guard.connected = false;
            guard.surfaces.clear();
            guard.last_heartbeat = None;
        }
    }

    /// Clean shutdown: stop surfaces, wait up to 2 seconds, then terminate.
    pub fn shutdown(&mut self) {
        if self
            .transport
            .as_ref()
            .is_some_and(|transport| transport.is_alive())
        {
            let _ = self.request(HostCommand::Shutdown, Duration::from_secs(1));
        }
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(50))
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }
        self.transport = None;
        self.desired.clear();
        if let Ok(mut guard) = self.runtime.lock() {
            guard.connected = false;
            guard.surfaces.clear();
        }
    }

    fn next_request(&mut self) -> String {
        self.next_id = self.next_id.wrapping_add(1);
        format!("vela-{}", self.next_id)
    }

    /// Send one request and wait for the response with the same id.
    fn request(&mut self, command: HostCommand, timeout: Duration) -> ApiResult<HostResponse> {
        let id = self.next_request();
        let request = HostRequest {
            id: id.clone(),
            command,
        };
        let line = encode_line(&request).map_err(|error| {
            ApiError::new(
                "HOST_PROTOCOL",
                format!("Could not encode the request: {error}"),
            )
        })?;

        let Some(transport) = self.transport.as_mut() else {
            return Err(
                ApiError::new("HOST_DISCONNECTED", "The renderer is not connected.").retryable(),
            );
        };
        transport.send_line(&line)?;

        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(
                    ApiError::new("HOST_TIMEOUT", "The renderer did not answer in time.")
                        .retryable(),
                );
            }
            let Some(transport) = self.transport.as_mut() else {
                return Err(
                    ApiError::new("HOST_DISCONNECTED", "The renderer is not connected.")
                        .retryable(),
                );
            };
            if !transport.is_alive() {
                return Err(ApiError::new("HOST_DISCONNECTED", "The renderer stopped.").retryable());
            }
            match transport.recv_response(remaining)? {
                Some(response) if response.id == id => {
                    if response.ok {
                        return Ok(response);
                    }
                    let error = response.error.unwrap_or_else(|| {
                        HostError::new("HOST_ERROR", "The renderer reported an error.", true)
                    });
                    return Err(ApiError {
                        code: error.code,
                        message: error.message,
                        detail: error.detail,
                        retryable: error.retryable,
                    });
                }
                Some(_stale) => continue,
                None => continue,
            }
        }
    }

    /// Request with one automatic restart: if the host died, start it again,
    /// re-apply the desired configuration, then retry the request.
    fn command(&mut self, command: HostCommand) -> ApiResult<HostResponse> {
        self.ensure_started()?;
        match self.request(command.clone(), REQUEST_TIMEOUT) {
            Ok(response) => Ok(response),
            Err(error) if error.retryable => {
                self.terminate_host();
                self.ensure_started()?;
                self.reapply()?;
                self.request(command, REQUEST_TIMEOUT)
            }
            Err(error) => Err(error),
        }
    }

    /// Re-apply every desired surface on a fresh host.
    fn reapply(&mut self) -> ApiResult<()> {
        let configs: Vec<SurfaceConfig> = self.desired.values().cloned().collect();
        for config in configs {
            if let Ok(response) = self.request(HostCommand::Apply { config }, REQUEST_TIMEOUT) {
                if let Some(status) = response
                    .result
                    .and_then(|value| serde_json::from_value::<SurfaceStatus>(value).ok())
                {
                    if let Ok(mut guard) = self.runtime.lock() {
                        guard.apply_status(status);
                    }
                }
            }
        }
        Ok(())
    }

    /// Called by the policy loop: detect a dead or silent host and restart it.
    /// Returns true when the host was restarted and the desired configuration
    /// was re-applied.
    pub fn maintain(&mut self) -> ApiResult<bool> {
        let alive = self
            .transport
            .as_ref()
            .is_some_and(|transport| transport.is_alive());
        if alive {
            let stale = self
                .runtime
                .lock()
                .ok()
                .and_then(|guard| {
                    guard
                        .last_heartbeat
                        .map(|beat| beat.elapsed() > HEARTBEAT_LIMIT)
                })
                .unwrap_or(false);
            if !stale {
                return Ok(false);
            }
            // Three missed heartbeats: kill and restart below.
            self.terminate_host();
        } else if self.transport.is_some() || self.child.is_some() {
            self.terminate_host();
        }
        self.ensure_started()?;
        self.reapply()?;
        Ok(true)
    }

    /// Number of surfaces Core wants on the host.
    pub fn desired_count(&self) -> usize {
        self.desired.len()
    }

    pub fn set_last_error(&mut self, error: Option<HostError>) {
        if let Ok(mut guard) = self.runtime.lock() {
            guard.last_error = error;
        }
    }

    // ------------------------------------------------------------ operations

    pub fn apply(&mut self, config: SurfaceConfig) -> ApiResult<SurfaceStatus> {
        let key = config.display_key.clone();
        self.desired.insert(key.clone(), config.clone());
        let response = self.command(HostCommand::Apply { config })?;
        let status = response
            .result
            .and_then(|value| serde_json::from_value::<SurfaceStatus>(value).ok())
            .unwrap_or(SurfaceStatus {
                display_key: key,
                state: SurfaceState::Starting,
                reason: None,
                title: None,
                error: None,
            });
        if let Ok(mut guard) = self.runtime.lock() {
            guard.apply_status(status.clone());
        }
        (self.on_change)();
        Ok(status)
    }

    pub fn pause(&mut self, display_key: Option<&str>) -> ApiResult<()> {
        self.ensure_started()?;
        self.request(
            HostCommand::Pause {
                display_key: display_key.map(str::to_string),
            },
            REQUEST_TIMEOUT,
        )?;
        Ok(())
    }

    pub fn resume(&mut self, display_key: Option<&str>) -> ApiResult<()> {
        self.ensure_started()?;
        self.request(
            HostCommand::Resume {
                display_key: display_key.map(str::to_string),
            },
            REQUEST_TIMEOUT,
        )?;
        Ok(())
    }

    pub fn set_config(&mut self, display_key: &str, patch: SurfacePatch) -> ApiResult<()> {
        if let Some(config) = self.desired.get_mut(display_key) {
            apply_patch_to_config(config, &patch);
        }
        self.command(HostCommand::SetConfig {
            display_key: display_key.to_string(),
            patch,
        })?;
        Ok(())
    }

    pub fn stop(&mut self, display_key: &str) -> ApiResult<()> {
        self.desired.remove(display_key);
        self.command(HostCommand::Stop {
            display_key: display_key.to_string(),
        })?;
        Ok(())
    }

    pub fn stop_all(&mut self) -> ApiResult<()> {
        self.desired.clear();
        if self.is_connected() {
            let _ = self.request(HostCommand::StopAll, REQUEST_TIMEOUT);
        }
        Ok(())
    }
}

fn apply_patch_to_config(config: &mut SurfaceConfig, patch: &SurfacePatch) {
    if let Some(fit) = patch.fit {
        config.fit = fit;
    }
    if let Some(fps_cap) = patch.fps_cap {
        config.fps_cap = fps_cap.clamp(1, 120);
    }
    if let Some(looped) = patch.looped {
        config.looped = looped;
    }
    if let Some(muted) = patch.muted {
        config.muted = muted;
    }
    if let Some(volume) = patch.volume {
        config.volume = volume.clamp(0.0, 1.0);
    }
    if let Some(properties) = &patch.properties {
        if let SurfaceSource::Web {
            properties: current,
            ..
        } = &mut config.source
        {
            for (key, value) in properties {
                current.insert(key.clone(), value.clone());
            }
        }
    }
}

/// Build a SurfaceConfig from the library data. Shared by apply commands.
#[allow(clippy::too_many_arguments)]
pub fn build_surface_config(
    display_key: &str,
    pack_id: &str,
    title: &str,
    kind: &str,
    entry: Option<&str>,
    library_dir: &Path,
    properties: &serde_json::Map<String, serde_json::Value>,
    network: &[String],
    muted: bool,
    fit: &str,
    fps_cap: u32,
    looped: bool,
    volume: f32,
) -> ApiResult<SurfaceConfig> {
    let fit_mode = match fit {
        "contain" => FitMode::Contain,
        "stretch" => FitMode::Stretch,
        _ => FitMode::Cover,
    };

    let source = if kind == "web" {
        SurfaceSource::Web {
            pack_id: pack_id.to_string(),
            entry: entry.unwrap_or("index.html").to_string(),
            properties: properties.clone().into_iter().collect(),
            network: network.to_vec(),
        }
    } else {
        let entry = entry
            .ok_or_else(|| ApiError::new("MISSING_ENTRY", "This wallpaper has no file to play."))?;
        // Each wallpaper lives in its own folder: library/<id>/<entry>.
        let path = library_dir.join(pack_id).join(entry);
        let media_kind = match kind {
            "video" => protocol::MediaKind::Video,
            "gif" => protocol::MediaKind::Gif,
            _ => protocol::MediaKind::Image,
        };
        SurfaceSource::Media {
            path: path.display().to_string(),
            kind: media_kind,
        }
    };

    Ok(SurfaceConfig {
        display_key: display_key.to_string(),
        title: title.to_string(),
        source,
        fit: fit_mode,
        fps_cap,
        looped,
        muted,
        volume,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_host_in_parent_of_tauri_dev_out_dir() {
        let temp = tempfile::tempdir().expect("temp dir");
        let out_dir = temp
            .path()
            .join("target")
            .join("debug")
            .join("build")
            .join("vela")
            .join("858ee59e00e68244")
            .join("out");
        std::fs::create_dir_all(&out_dir).expect("out dir");
        let host = temp
            .path()
            .join("target")
            .join("debug")
            .join("vela-host.exe");
        std::fs::write(&host, b"").expect("host file");
        assert_eq!(resolve_host_exe_near(&out_dir), host);
    }

    #[test]
    fn media_source_points_inside_the_wallpaper_folder() {
        let library = Path::new("C:\\data\\library");
        let config = build_surface_config(
            "display-1",
            "clip-73e4af",
            "Clip",
            "video",
            Some("clip.webm"),
            library,
            &serde_json::Map::new(),
            &[],
            true,
            "cover",
            60,
            true,
            1.0,
        )
        .expect("media config");
        match config.source {
            SurfaceSource::Media { path, .. } => {
                assert_eq!(
                    Path::new(&path),
                    &library.join("clip-73e4af").join("clip.webm")
                );
            }
            other => panic!("expected a media source, got {other:?}"),
        }
    }

    #[test]
    fn each_core_process_gets_its_own_pipe_name() {
        let first = current_pipe_name();
        let second = current_pipe_name();
        assert_ne!(first, second);
        assert!(first.starts_with("\\\\.\\pipe\\vela-host-"));
    }

    #[test]
    fn prefers_host_next_to_the_app() {
        let temp = tempfile::tempdir().expect("temp dir");
        let near = temp.path().join("vela-host.exe");
        std::fs::write(&near, b"").expect("host file");
        let far = temp
            .path()
            .join("target")
            .join("debug")
            .join("vela-host.exe");
        std::fs::create_dir_all(far.parent().expect("parent")).expect("debug dir");
        std::fs::write(&far, b"").expect("host file");
        assert_eq!(resolve_host_exe_near(temp.path()), near);
    }
}
