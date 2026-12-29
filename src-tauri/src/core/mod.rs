//! Core owns all truth: database, assignments, pause policy, playlist timers,
//! validation, host lifecycle, logs and file operations.
//! One command = one transaction or one clear error.

pub mod host_manager;
pub mod library;
pub mod manifest;
pub mod tray;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use protocol::{FitMode, SurfacePatch, SurfaceState, SurfaceStatus};
use rusqlite::Connection;
use serde_json::{json, Value};

use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::models::{
    now_ms, ApplyResult, Assignment, Bootstrap, DisplayOptionsPatch, HostState, ImportResult,
    Playlist, PlaylistInput, Wallpaper, WallpaperPatch, WallpaperQuery,
};
use crate::paths::VelaPaths;
use crate::platform;
use crate::playlist;
use crate::policy::{self, PauseDecision, PauseReason};
use crate::settings::{self, Settings};

use host_manager::HostManager;

#[derive(Debug, Clone)]
pub struct PlaylistState {
    pub playlist_id: String,
    pub current_index: usize,
}

pub struct AppCore {
    pub paths: VelaPaths,
    pub db: Mutex<Connection>,
    pub host: Mutex<HostManager>,
    pub master_paused: AtomicBool,
    pub policy_reason: Mutex<HashMap<String, Option<PauseReason>>>,
    pub playlist_state: Mutex<HashMap<String, PlaylistState>>,
    pub playlist_timers: Mutex<HashMap<String, Instant>>,
    pub app: Mutex<Option<tauri::AppHandle>>,
    action_counter: AtomicU64,
}

impl AppCore {
    pub fn new(
        paths: VelaPaths,
        host: HostManager,
        app: Option<tauri::AppHandle>,
        samples_dir: Option<PathBuf>,
    ) -> ApiResult<Self> {
        paths.ensure()?;
        let conn = db::open(&paths.db_file())?;

        // First run: copy the bundled sample packs into the library once.
        if let Some(dir) = &samples_dir {
            let marker = paths.root.join(".samples-seeded");
            if !marker.exists() && dir.is_dir() {
                let _ = library::seed_samples(&conn, &paths, dir)?;
                let _ = std::fs::write(&marker, b"1\n");
            }
        }
        let _ = library::refresh_missing(&conn, &paths);

        Ok(Self {
            paths,
            db: Mutex::new(conn),
            host: Mutex::new(host),
            master_paused: AtomicBool::new(false),
            policy_reason: Mutex::new(HashMap::new()),
            playlist_state: Mutex::new(HashMap::new()),
            playlist_timers: Mutex::new(HashMap::new()),
            app: Mutex::new(app),
            action_counter: AtomicU64::new(0),
        })
    }

    // ------------------------------------------------------------- helpers

    fn lock_db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    fn lock_host(&self) -> std::sync::MutexGuard<'_, HostManager> {
        self.host
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn lock_policy(&self) -> std::sync::MutexGuard<'_, HashMap<String, Option<PauseReason>>> {
        self.policy_reason
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn lock_timers(&self) -> std::sync::MutexGuard<'_, HashMap<String, Instant>> {
        self.playlist_timers
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn with_db<T>(&self, action: impl FnOnce(&Connection) -> ApiResult<T>) -> ApiResult<T> {
        let guard = self.lock_db();
        action(&guard)
    }

    fn next_random(&self) -> u64 {
        let counter = self.action_counter.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut mixed = nanos ^ counter.wrapping_mul(0x9E3779B97F4A7C15);
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        (mixed ^ (mixed >> 27)).wrapping_mul(0x94D049BB133111EB)
    }

    pub fn emit(&self, event: &str, payload: Value) {
        let app = self.app.lock().ok().and_then(|guard| guard.clone());
        if let Some(app) = app {
            use tauri::Emitter;
            let _ = app.emit(event, payload);
        }
    }

    /// Append one line to logs/vela.log (5 MB x 3 rotation). Never logs tokens.
    pub fn log(&self, message: &str) {
        let path = self.paths.log_file();
        if let Ok(metadata) = std::fs::metadata(&path) {
            if metadata.len() > 5 * 1024 * 1024 {
                let old2 = self.paths.logs.join("vela.2.log");
                let old1 = self.paths.logs.join("vela.1.log");
                let _ = std::fs::rename(&old1, &old2);
                let _ = std::fs::rename(&path, &old1);
            }
        }
        let stamp = now_ms();
        let line = format!("[{stamp}] {message}\n");
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            use std::io::Write;
            let _ = file.write_all(line.as_bytes());
        }
    }

    pub fn host_state(&self) -> HostState {
        let (connected, surfaces, last_error) = {
            let host = self.lock_host();
            let runtime = host
                .runtime
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            (
                runtime.connected,
                runtime.snapshot(),
                runtime.last_error.clone(),
            )
        };
        let reasons = self.lock_policy().clone();
        let surfaces: Vec<SurfaceStatus> = surfaces
            .into_iter()
            .map(|mut surface| {
                if surface.state == SurfaceState::Paused {
                    if let Some(Some(reason)) = reasons.get(&surface.display_key) {
                        surface.reason = Some(reason.as_str().to_string());
                    }
                }
                surface
            })
            .collect();
        let paused = self.master_paused.load(Ordering::SeqCst);
        let pause_reason = if paused {
            Some("user".to_string())
        } else {
            reasons
                .values()
                .flatten()
                .next()
                .map(|reason| reason.as_str().to_string())
        };
        HostState {
            connected,
            paused,
            pause_reason,
            surfaces,
            last_error,
        }
    }

    fn displays(&self) -> Vec<platform::DisplayInfo> {
        platform::enumerate_displays()
    }

    // ----------------------------------------------------------- bootstrap

    pub fn bootstrap(&self) -> ApiResult<Bootstrap> {
        let _ = library::refresh_missing(&self.lock_db(), &self.paths);
        let (wallpapers, playlists, assignments, settings) = self.with_db(|conn| {
            Ok((
                db::load_wallpapers(conn)?,
                db::load_playlists(conn)?,
                db::load_assignments(conn)?,
                db::load_settings(conn)?,
            ))
        })?;
        Ok(Bootstrap {
            wallpapers,
            displays: self.displays(),
            playlists,
            assignments,
            settings,
            host: self.host_state(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            paused: self.master_paused.load(Ordering::SeqCst),
        })
    }

    pub fn list_wallpapers(&self, query: &WallpaperQuery) -> ApiResult<Vec<Wallpaper>> {
        let mut list = self.with_db(db::load_wallpapers)?;
        if let Some(kind) = &query.kind {
            if kind != "all" {
                list.retain(|wallpaper| &wallpaper.kind == kind);
            }
        }
        if query.favorite_only {
            list.retain(|wallpaper| wallpaper.favorite);
        }
        if let Some(text) = &query.text {
            let text = text.trim().to_lowercase();
            if !text.is_empty() {
                let words: Vec<&str> = text.split_whitespace().collect();
                list.retain(|wallpaper| {
                    let haystack = format!(
                        "{} {} {} {}",
                        wallpaper.title,
                        wallpaper.kind,
                        wallpaper.author.clone().unwrap_or_default(),
                        wallpaper.tags.join(" ")
                    )
                    .to_lowercase();
                    words.iter().all(|word| haystack.contains(word))
                });
            }
        }
        match query.sort.as_deref().unwrap_or("recent") {
            "title" => list.sort_by(|a, b| {
                a.title
                    .to_lowercase()
                    .cmp(&b.title.to_lowercase())
                    .then_with(|| a.id.cmp(&b.id))
            }),
            "duration" => list.sort_by(|a, b| {
                b.duration_ms
                    .unwrap_or(0)
                    .cmp(&a.duration_ms.unwrap_or(0))
                    .then_with(|| a.title.cmp(&b.title))
            }),
            _ => list.sort_by(|a, b| {
                b.created_at
                    .cmp(&a.created_at)
                    .then_with(|| a.title.cmp(&b.title))
            }),
        }
        let offset = query.offset.unwrap_or(0) as usize;
        let limit = query
            .limit
            .map(|limit| limit as usize)
            .unwrap_or(usize::MAX);
        Ok(list.into_iter().skip(offset).take(limit).collect())
    }

    // -------------------------------------------------------------- import

    pub fn import_paths(&self, inputs: &[String]) -> ApiResult<ImportResult> {
        let result = self.with_db(|conn| Ok(library::import_paths(conn, &self.paths, inputs)))?;
        if !result.imported.is_empty() {
            self.emit("library-changed", json!({}));
        }
        Ok(result)
    }

    // -------------------------------------------------------------- update

    pub fn update_wallpaper(&self, id: &str, patch: &WallpaperPatch) -> ApiResult<Wallpaper> {
        let now = now_ms();
        let updated = self.with_db(|conn| {
            if db::load_wallpaper(conn, id)?.is_none() {
                return Err(ApiError::new("NOT_FOUND", "Wallpaper not found."));
            }
            if let Some(title) = &patch.title {
                let clean = title.trim();
                if clean.is_empty() {
                    return Err(ApiError::new("INVALID_TITLE", "Give the wallpaper a name."));
                }
                if clean.chars().count() > 80 {
                    return Err(ApiError::new(
                        "INVALID_TITLE",
                        "Keep the name under 80 characters.",
                    ));
                }
                db::set_wallpaper_title(conn, id, clean, now)?;
            }
            if let Some(favorite) = patch.favorite {
                db::set_wallpaper_favorite(conn, id, favorite, now)?;
            }
            if let Some(tags) = &patch.tags {
                let clean: Vec<String> = tags
                    .iter()
                    .map(|tag| tag.trim().to_lowercase())
                    .filter(|tag| !tag.is_empty())
                    .take(12)
                    .collect();
                db::set_wallpaper_tags(conn, id, &clean, now)?;
            }
            if let Some(missing) = patch.missing {
                db::set_wallpaper_missing(conn, id, missing, now)?;
            }
            db::load_wallpaper(conn, id)?
                .ok_or_else(|| ApiError::new("NOT_FOUND", "Wallpaper not found."))
        })?;
        self.emit("library-changed", json!({ "id": id }));
        Ok(updated)
    }

    pub fn set_property(&self, id: &str, key: &str, value: Value) -> ApiResult<Wallpaper> {
        let (wallpaper, clean) = self.with_db(|conn| {
            let wallpaper = db::load_wallpaper(conn, id)?
                .ok_or_else(|| ApiError::new("NOT_FOUND", "Wallpaper not found."))?;
            let property = wallpaper
                .properties
                .iter()
                .find(|property| property.key == key)
                .ok_or_else(|| {
                    ApiError::new("UNKNOWN_PROPERTY", "That control is not part of this pack.")
                })?;
            let clean = manifest::validate_property_value(property, &value)?;
            db::upsert_property_value(conn, id, key, &clean)?;
            db::set_wallpaper_favorite(conn, id, wallpaper.favorite, now_ms())?;
            Ok((wallpaper, clean))
        })?;

        // Push a live setConfig to the host where this wallpaper is visible.
        let targets: Vec<String> = self.with_db(|conn| {
            Ok(db::load_assignments(conn)?
                .into_iter()
                .filter(|assignment| assignment.wallpaper_id.as_deref() == Some(id))
                .map(|assignment| assignment.display_key)
                .collect())
        })?;
        let mut properties = serde_json::Map::new();
        properties.insert(key.to_string(), clean.clone());
        for display_key in targets {
            let surface_visible = {
                let host = self.lock_host();
                host.runtime
                    .lock()
                    .map(|runtime| {
                        runtime.surfaces.iter().any(|surface| {
                            surface.display_key == display_key
                                && surface.state != SurfaceState::Idle
                        })
                    })
                    .unwrap_or(false)
            };
            if surface_visible {
                let patch = SurfacePatch {
                    properties: Some(properties.clone().into_iter().collect()),
                    ..Default::default()
                };
                if let Err(error) = self.lock_host().set_config(&display_key, patch) {
                    self.log(&format!("set_property: host setConfig failed: {error}"));
                }
            }
        }
        let _ = &wallpaper;
        let updated = self.with_db(|conn| {
            db::load_wallpaper(conn, id)?
                .ok_or_else(|| ApiError::new("NOT_FOUND", "Wallpaper not found."))
        })?;
        self.emit("library-changed", json!({ "id": id }));
        Ok(updated)
    }

    fn build_config(
        &self,
        display_key: &str,
        wallpaper: &Wallpaper,
        assignment: &Assignment,
        settings: &Settings,
    ) -> ApiResult<protocol::SurfaceConfig> {
        let properties: serde_json::Map<String, Value> = wallpaper
            .values
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let effective_muted = settings.muted || !assignment.audio;
        host_manager::build_surface_config(
            display_key,
            &wallpaper.id,
            &wallpaper.title,
            &wallpaper.kind,
            wallpaper.entry.as_deref(),
            &self.paths.library,
            &properties,
            &wallpaper.network,
            effective_muted,
            &assignment.fit,
            assignment.fps_cap,
            assignment.looped,
            settings.volume,
        )
    }

    fn ensure_display(&self, display_key: &str) -> ApiResult<()> {
        let displays = self.displays();
        if displays.iter().any(|display| display.key == display_key) {
            Ok(())
        } else {
            Err(
                ApiError::new("UNKNOWN_DISPLAY", "That display is not connected.")
                    .detail("Click Detect again in Displays.")
                    .retryable(),
            )
        }
    }

    fn ensure_consent(&self, wallpaper: &Wallpaper, settings: &Settings) -> ApiResult<()> {
        if wallpaper.kind == "web"
            && !wallpaper.bundled
            && !settings.consented_packs.contains(&wallpaper.id)
        {
            return Err(ApiError::new(
                "NEEDS_CONSENT",
                "This pack needs your consent before it runs.",
            ));
        }
        Ok(())
    }

    fn ensure_not_missing(wallpaper: &Wallpaper) -> ApiResult<()> {
        if wallpaper.missing {
            return Err(ApiError::new(
                "MISSING_FILE",
                format!("The file for \"{}\" is missing.", wallpaper.title),
            )
            .detail("Use Locate to link the files again, or remove the wallpaper."));
        }
        Ok(())
    }

    /// Save an assignment, enforcing "audio on one display" and clearing
    /// playlist state when the display no longer rotates a playlist.
    fn store_assignment(&self, assignment: &Assignment) -> ApiResult<()> {
        self.with_db(|conn| {
            if assignment.audio {
                for mut other in db::load_assignments(conn)? {
                    if other.display_key != assignment.display_key && other.audio {
                        other.audio = false;
                        other.updated_at = now_ms();
                        db::save_assignment(conn, &other)?;
                    }
                }
            }
            db::save_assignment(conn, assignment)?;
            Ok(())
        })?;
        if assignment.audio {
            // Mute every other surface that is playing.
            let others: Vec<String> = self.with_db(|conn| {
                Ok(db::load_assignments(conn)?
                    .into_iter()
                    .filter(|other| other.display_key != assignment.display_key)
                    .filter(|other| other.wallpaper_id.is_some() || other.playlist_id.is_some())
                    .map(|other| other.display_key)
                    .collect())
            })?;
            let settings = self.with_db(db::load_settings)?;
            for key in others {
                let patch = SurfacePatch {
                    muted: Some(true),
                    volume: Some(settings.volume),
                    ..Default::default()
                };
                let _ = self.lock_host().set_config(&key, patch);
            }
        }
        if assignment.playlist_id.is_none() {
            self.lock_timers().remove(&assignment.display_key);
            self.playlist_state
                .lock()
                .map(|mut state| state.remove(&assignment.display_key))
                .ok();
        }
        Ok(())
    }

    fn cleanup_display_runtime(&self, display_key: &str) {
        self.lock_policy().remove(display_key);
        self.lock_timers().remove(display_key);
        if let Ok(mut state) = self.playlist_state.lock() {
            state.remove(display_key);
        }
    }

    // --------------------------------------------------------------- apply

    pub fn apply_wallpaper(&self, display_key: &str, id: &str) -> ApiResult<ApplyResult> {
        self.ensure_display(display_key)?;
        let (wallpaper, settings, previous) = self.with_db(|conn| {
            let wallpaper = db::load_wallpaper(conn, id)?
                .ok_or_else(|| ApiError::new("NOT_FOUND", "Wallpaper not found."))?;
            let settings = db::load_settings(conn)?;
            let previous = db::load_assignment(conn, display_key)?;
            Ok((wallpaper, settings, previous))
        })?;
        Self::ensure_not_missing(&wallpaper)?;
        self.ensure_consent(&wallpaper, &settings)?;

        let mut assignment = previous
            .clone()
            .unwrap_or_else(|| Assignment::empty(display_key));
        assignment.wallpaper_id = Some(wallpaper.id.clone());
        assignment.playlist_id = None;
        assignment.fps_cap = settings.fps_cap;
        assignment.updated_at = now_ms();

        let config = self.build_config(display_key, &wallpaper, &assignment, &settings)?;
        let previous_config = match &previous {
            Some(prev) => prev
                .wallpaper_id
                .as_ref()
                .and_then(|prev_id| {
                    self.with_db(|conn| db::load_wallpaper(conn, prev_id))
                        .ok()
                        .flatten()
                })
                .and_then(|prev_wallpaper| {
                    self.build_config(display_key, &prev_wallpaper, prev, &settings)
                        .ok()
                }),
            None => None,
        };

        let status = match self.lock_host().apply(config) {
            Ok(status) => status,
            Err(error) => {
                // On failure the previous wallpaper keeps playing.
                if let Some(restore) = previous_config {
                    let _ = self.lock_host().apply(restore);
                }
                return Err(error);
            }
        };

        self.store_assignment(&assignment)?;
        self.policy_tick();
        self.emit("display-changed", json!({ "displayKey": display_key }));
        self.emit("state-changed", json!({}));
        Ok(ApplyResult {
            assignment,
            status: Some(status),
        })
    }

    pub fn apply_playlist(&self, display_key: &str, playlist_id: &str) -> ApiResult<ApplyResult> {
        self.ensure_display(display_key)?;
        let (playlist, settings, previous) = self.with_db(|conn| {
            let playlist = db::load_playlists(conn)?
                .into_iter()
                .find(|playlist| playlist.id == playlist_id)
                .ok_or_else(|| ApiError::new("NOT_FOUND", "Playlist not found."))?;
            let settings = db::load_settings(conn)?;
            let previous = db::load_assignment(conn, display_key)?;
            Ok((playlist, settings, previous))
        })?;
        if playlist.items.is_empty() {
            return Err(
                ApiError::new("EMPTY_PLAYLIST", "This playlist has no wallpapers.")
                    .detail("Add at least one wallpaper in Playlists."),
            );
        }

        let start_index = if playlist.shuffle {
            (self.next_random() as usize) % playlist.items.len()
        } else {
            0
        };
        let wallpaper_id = playlist.items[start_index].wallpaper_id.clone();
        let wallpaper = self.with_db(|conn| {
            db::load_wallpaper(conn, &wallpaper_id)?.ok_or_else(|| {
                ApiError::new(
                    "NOT_FOUND",
                    "A wallpaper in this playlist is missing from your library.",
                )
            })
        })?;
        Self::ensure_not_missing(&wallpaper)?;
        self.ensure_consent(&wallpaper, &settings)?;

        let mut assignment = previous
            .clone()
            .unwrap_or_else(|| Assignment::empty(display_key));
        assignment.wallpaper_id = None;
        assignment.playlist_id = Some(playlist.id.clone());
        assignment.fps_cap = settings.fps_cap;
        assignment.updated_at = now_ms();

        let config = self.build_config(display_key, &wallpaper, &assignment, &settings)?;
        let status = self.lock_host().apply(config)?;

        self.store_assignment(&assignment)?;
        if let Ok(mut state) = self.playlist_state.lock() {
            state.insert(
                display_key.to_string(),
                PlaylistState {
                    playlist_id: playlist.id.clone(),
                    current_index: start_index,
                },
            );
        }
        self.reset_timer(display_key, playlist.interval_sec);
        self.policy_tick();
        self.emit("display-changed", json!({ "displayKey": display_key }));
        self.emit("state-changed", json!({}));
        Ok(ApplyResult {
            assignment,
            status: Some(status),
        })
    }

    fn reset_timer(&self, display_key: &str, interval_sec: i64) {
        let seconds = interval_sec.clamp(60, 86_400) as u64;
        self.lock_timers().insert(
            display_key.to_string(),
            Instant::now() + Duration::from_secs(seconds),
        );
    }

    /// Advance a playlist on one display. Used by the rotate timer, the tray
    /// and the UI. Honors shuffle and restarts the timer.
    pub fn next_wallpaper(&self, display_key: &str) -> ApiResult<ApplyResult> {
        let (assignment, playlist, settings) = self.with_db(|conn| {
            let assignment = db::load_assignment(conn, display_key)?
                .filter(|assignment| assignment.playlist_id.is_some())
                .ok_or_else(|| {
                    ApiError::new("NO_PLAYLIST", "No playlist is assigned to this display.")
                        .detail("Apply a playlist in Playlists first.")
                })?;
            let playlist = db::load_playlists(conn)?
                .into_iter()
                .find(|playlist| Some(&playlist.id) == assignment.playlist_id.as_ref())
                .ok_or_else(|| {
                    ApiError::new("NOT_FOUND", "The playlist for this display was deleted.")
                })?;
            let settings = db::load_settings(conn)?;
            Ok((assignment, playlist, settings))
        })?;
        if playlist.items.is_empty() {
            return Err(ApiError::new(
                "EMPTY_PLAYLIST",
                "This playlist has no wallpapers.",
            ));
        }

        let current_index = self
            .playlist_state
            .lock()
            .ok()
            .and_then(|state| state.get(display_key).map(|entry| entry.current_index));
        let next = playlist::next_index(
            playlist.items.len(),
            current_index,
            playlist.shuffle,
            self.next_random(),
        );
        let wallpaper_id = playlist.items[next].wallpaper_id.clone();
        let wallpaper = self.with_db(|conn| {
            db::load_wallpaper(conn, &wallpaper_id)?.ok_or_else(|| {
                ApiError::new(
                    "NOT_FOUND",
                    "The next wallpaper is missing from your library.",
                )
            })
        })?;
        Self::ensure_not_missing(&wallpaper)?;
        self.ensure_consent(&wallpaper, &settings)?;

        let mut updated_assignment = assignment.clone();
        updated_assignment.fps_cap = settings.fps_cap;
        updated_assignment.updated_at = now_ms();
        let config = self.build_config(display_key, &wallpaper, &updated_assignment, &settings)?;
        let status = self.lock_host().apply(config)?;

        self.with_db(|conn| db::save_assignment(conn, &updated_assignment))?;
        if let Ok(mut state) = self.playlist_state.lock() {
            state.insert(
                display_key.to_string(),
                PlaylistState {
                    playlist_id: playlist.id.clone(),
                    current_index: next,
                },
            );
        }
        self.reset_timer(display_key, playlist.interval_sec);
        self.policy_tick();
        self.emit("display-changed", json!({ "displayKey": display_key }));
        self.emit("state-changed", json!({}));
        Ok(ApplyResult {
            assignment: updated_assignment,
            status: Some(status),
        })
    }

    /// Tray "Next wallpaper": advance every display that runs a playlist.
    pub fn advance_all_playlists(&self) {
        let Ok(assignments) = self.with_db(db::load_assignments) else {
            return;
        };
        for assignment in assignments
            .into_iter()
            .filter(|assignment| assignment.playlist_id.is_some())
        {
            if let Err(error) = self.next_wallpaper(&assignment.display_key) {
                self.log(&format!(
                    "tray next failed on {}: {error}",
                    assignment.display_key
                ));
            }
        }
    }

    pub fn clear_display(&self, display_key: &str) -> ApiResult<()> {
        self.with_db(|conn| {
            let mut assignment = db::load_assignment(conn, display_key)?
                .unwrap_or_else(|| Assignment::empty(display_key));
            assignment.wallpaper_id = None;
            assignment.playlist_id = None;
            assignment.updated_at = now_ms();
            db::save_assignment(conn, &assignment)?;
            Ok(())
        })?;
        let _ = self.lock_host().stop(display_key);
        self.cleanup_display_runtime(display_key);
        self.policy_tick();
        self.emit("display-changed", json!({ "displayKey": display_key }));
        self.emit("state-changed", json!({}));
        Ok(())
    }

    pub fn update_display_options(
        &self,
        display_key: &str,
        patch: &DisplayOptionsPatch,
    ) -> ApiResult<Assignment> {
        let (mut assignment, settings) = self.with_db(|conn| {
            let assignment = db::load_assignment(conn, display_key)?.ok_or_else(|| {
                ApiError::new("UNKNOWN_DISPLAY", "That display has no assignment yet.")
            })?;
            let settings = db::load_settings(conn)?;
            Ok((assignment, settings))
        })?;
        if let Some(fit) = &patch.fit {
            if !matches!(fit.as_str(), "cover" | "contain" | "stretch") {
                return Err(ApiError::new("INVALID_VALUE", "Unknown fit mode."));
            }
            assignment.fit = fit.clone();
        }
        if let Some(fps_cap) = patch.fps_cap {
            if !settings::FPS_CAPS.contains(&fps_cap) {
                return Err(ApiError::new(
                    "INVALID_VALUE",
                    "Frame-rate cap must be 15, 30 or 60.",
                ));
            }
            assignment.fps_cap = fps_cap;
        }
        if let Some(audio) = patch.audio {
            assignment.audio = audio;
        }
        if let Some(looped) = patch.looped {
            assignment.looped = looped;
        }
        assignment.updated_at = now_ms();
        self.store_assignment(&assignment)?;
        if let Some(fps_cap) = patch.fps_cap {
            let mut updated_settings = settings.clone();
            updated_settings.fps_cap = fps_cap;
            self.with_db(|conn| db::save_settings(conn, &updated_settings))?;
            self.emit("settings-changed", json!({}));
        }

        let surface_visible = {
            let host = self.lock_host();
            host.runtime
                .lock()
                .map(|runtime| {
                    runtime
                        .surfaces
                        .iter()
                        .any(|surface| surface.display_key == display_key)
                })
                .unwrap_or(false)
        };
        if surface_visible {
            let host_patch = SurfacePatch {
                fit: patch.fit.as_deref().map(|fit| match fit {
                    "contain" => FitMode::Contain,
                    "stretch" => FitMode::Stretch,
                    _ => FitMode::Cover,
                }),
                fps_cap: patch.fps_cap,
                looped: patch.looped,
                muted: Some(settings.muted || !assignment.audio),
                volume: Some(settings.volume),
                properties: None,
            };
            if let Err(error) = self.lock_host().set_config(display_key, host_patch) {
                self.log(&format!(
                    "update_display_options: setConfig failed: {error}"
                ));
            }
        }
        self.policy_tick();
        self.emit("display-changed", json!({ "displayKey": display_key }));
        Ok(assignment)
    }

    pub fn remove_wallpaper(&self, id: &str, delete_files: bool) -> ApiResult<()> {
        let affected =
            self.with_db(|conn| library::remove_wallpaper(conn, &self.paths, id, delete_files))?;
        for display_key in &affected {
            let _ = self.lock_host().stop(display_key);
            self.cleanup_display_runtime(display_key);
        }
        self.emit("library-changed", json!({ "id": id }));
        self.emit("playlist-changed", json!({}));
        for display_key in &affected {
            self.emit("display-changed", json!({ "displayKey": display_key }));
        }
        self.emit("state-changed", json!({}));
        Ok(())
    }

    pub fn locate_wallpaper(&self, id: &str, path: &str) -> ApiResult<Wallpaper> {
        let updated =
            self.with_db(|conn| library::locate_wallpaper(conn, &self.paths, id, path))?;
        self.emit("library-changed", json!({ "id": id }));
        Ok(updated)
    }

    // ----------------------------------------------------------- playlists

    pub fn save_playlist(&self, input: &PlaylistInput) -> ApiResult<Playlist> {
        playlist::validate_name(&input.name)?;
        let name = input.name.trim().to_string();
        playlist::validate_playlist(&name, input.interval_sec, &input.items)?;
        let saved = self.with_db(|conn| {
            for item in &input.items {
                if db::load_wallpaper(conn, item)?.is_none() {
                    return Err(ApiError::new(
                        "NOT_FOUND",
                        "A wallpaper in this playlist is no longer in your library.",
                    ));
                }
            }
            let existing = match &input.id {
                Some(id) => db::load_playlists(conn)?
                    .into_iter()
                    .find(|playlist| &playlist.id == id),
                None => None,
            };
            let id = existing
                .as_ref()
                .map(|playlist| playlist.id.clone())
                .unwrap_or_else(|| {
                    format!("pl-{}", &uuid::Uuid::new_v4().simple().to_string()[..8])
                });
            let created_at = existing
                .as_ref()
                .map(|playlist| playlist.created_at)
                .unwrap_or_else(now_ms);
            let playlist = Playlist {
                id: id.clone(),
                name: name.clone(),
                interval_sec: input.interval_sec,
                shuffle: input.shuffle,
                items: input
                    .items
                    .iter()
                    .enumerate()
                    .map(|(index, wallpaper_id)| crate::models::PlaylistItem {
                        wallpaper_id: wallpaper_id.clone(),
                        position: index as i64,
                    })
                    .collect(),
                created_at,
            };
            db::save_playlist_row(conn, &playlist)?;
            Ok(playlist)
        })?;
        // If this playlist is rotating, restart its timer with the new interval.
        let rotating: Vec<String> = self.with_db(|conn| {
            Ok(db::load_assignments(conn)?
                .into_iter()
                .filter(|assignment| assignment.playlist_id.as_deref() == Some(saved.id.as_str()))
                .map(|assignment| assignment.display_key)
                .collect())
        })?;
        for display_key in rotating {
            self.reset_timer(&display_key, saved.interval_sec);
        }
        self.emit("playlist-changed", json!({ "id": saved.id }));
        Ok(saved)
    }

    pub fn delete_playlist(&self, id: &str) -> ApiResult<()> {
        let affected = self.with_db(|conn| {
            let exists = db::load_playlists(conn)?
                .iter()
                .any(|playlist| playlist.id == id);
            if !exists {
                return Err(ApiError::new("NOT_FOUND", "Playlist not found."));
            }
            db::delete_playlist_row(conn, id)
        })?;
        for display_key in &affected {
            let assignment_has_wallpaper = self
                .with_db(|conn| db::load_assignment(conn, display_key))
                .ok()
                .flatten()
                .is_some_and(|assignment| assignment.wallpaper_id.is_some());
            if !assignment_has_wallpaper {
                let _ = self.lock_host().stop(display_key);
            }
            self.cleanup_display_runtime(display_key);
        }
        self.policy_tick();
        self.emit("playlist-changed", json!({ "id": id }));
        for display_key in &affected {
            self.emit("display-changed", json!({ "displayKey": display_key }));
        }
        self.emit("state-changed", json!({}));
        Ok(())
    }

    // ------------------------------------------------------------ settings

    pub fn update_settings(&self, patch: &Value) -> ApiResult<Settings> {
        let (current, updated) = self.with_db(|conn| {
            let current = db::load_settings(conn)?;
            let updated = settings::apply_patch(&current, patch);
            db::save_settings(conn, &updated)?;
            Ok((current, updated))
        })?;

        if updated.autostart != current.autostart {
            let exe = std::env::current_exe()
                .map(|path| path.display().to_string())
                .unwrap_or_default();
            if let Err(error) = platform::set_autostart(updated.autostart, &exe) {
                let mut reverted = updated.clone();
                reverted.autostart = current.autostart;
                let _ = self.with_db(|conn| db::save_settings(conn, &reverted));
                return Err(error);
            }
        }

        let audio_changed = updated.muted != current.muted
            || (updated.volume - current.volume).abs() > f32::EPSILON;
        let fps_changed = updated.fps_cap != current.fps_cap;
        if audio_changed || fps_changed {
            let assignments = self.with_db(db::load_assignments)?;
            for mut assignment in assignments {
                if assignment.wallpaper_id.is_none() && assignment.playlist_id.is_none() {
                    continue;
                }
                if fps_changed {
                    assignment.fps_cap = updated.fps_cap;
                    self.with_db(|conn| db::save_assignment(conn, &assignment))?;
                }
                let surface_visible = {
                    let host = self.lock_host();
                    host.runtime
                        .lock()
                        .map(|runtime| {
                            runtime
                                .surfaces
                                .iter()
                                .any(|s| s.display_key == assignment.display_key)
                        })
                        .unwrap_or(false)
                };
                if surface_visible {
                    let host_patch = SurfacePatch {
                        fps_cap: if fps_changed {
                            Some(updated.fps_cap)
                        } else {
                            None
                        },
                        muted: if audio_changed {
                            Some(updated.muted || !assignment.audio)
                        } else {
                            None
                        },
                        volume: if audio_changed {
                            Some(updated.volume)
                        } else {
                            None
                        },
                        ..Default::default()
                    };
                    if let Err(error) = self
                        .lock_host()
                        .set_config(&assignment.display_key, host_patch)
                    {
                        self.log(&format!("update_settings: setConfig failed: {error}"));
                    }
                }
            }
            if fps_changed {
                self.emit("display-changed", json!({}));
            }
        }

        self.policy_tick();
        self.emit("settings-changed", json!({}));
        Ok(updated)
    }

    pub fn set_paused(&self, paused: bool) -> ApiResult<HostState> {
        self.master_paused.store(paused, Ordering::SeqCst);
        self.policy_tick();
        self.emit("state-changed", json!({}));
        Ok(self.host_state())
    }

    pub fn export_pack(&self, id: &str, dest: &str) -> ApiResult<String> {
        self.with_db(|conn| library::export_pack(conn, &self.paths, id, std::path::Path::new(dest)))
    }

    pub fn detect_displays(&self) -> Vec<platform::DisplayInfo> {
        let displays = self.displays();
        self.emit("display-changed", json!({}));
        displays
    }

    pub fn open_logs(&self) -> ApiResult<()> {
        platform::open_folder(&self.paths.logs)
    }

    /// Stop the renderer and write the last log line. Called from tray Quit.
    pub fn shutdown(&self) {
        self.log("Vela stopped");
        self.lock_host().shutdown();
    }

    // --------------------------------------------------------- policy loop

    /// Called every 500 ms and after every state change. Sends one target
    /// state per display to the host and rotates playlists whose timer is due.
    pub fn policy_tick(&self) {
        let sample = platform::sample_environment();
        let displays = self.displays();
        let Ok((settings, assignments)) =
            self.with_db(|conn| Ok((db::load_settings(conn)?, db::load_assignments(conn)?)))
        else {
            return;
        };
        let user_paused = self.master_paused.load(Ordering::SeqCst);

        // Keep the host alive. maintain() restarts a dead host and re-applies
        // the last known configuration.
        {
            let mut host = self.lock_host();
            match host.maintain() {
                Ok(_) => host.set_last_error(None),
                Err(error) => {
                    let host_error =
                        protocol::HostError::new(&error.code, &error.message, error.retryable);
                    host.set_last_error(Some(host_error));
                }
            }
        }

        let has_content = |key: &str| {
            assignments.iter().any(|assignment| {
                assignment.display_key == key
                    && (assignment.wallpaper_id.is_some() || assignment.playlist_id.is_some())
            })
        };

        let mut decisions: Vec<(String, Option<PauseReason>)> = Vec::new();
        for display in &displays {
            if !has_content(&display.key) {
                continue;
            }
            let decision =
                policy::evaluate(sample.environment, &settings, user_paused, &display.key);
            let reason = match decision {
                PauseDecision::Running => None,
                PauseDecision::Paused { reason, .. } => Some(reason),
            };
            decisions.push((display.key.clone(), reason));
        }

        let mut changed = false;
        {
            let mut reasons = self.lock_policy();
            for (display_key, reason) in &decisions {
                let previous = reasons.get(display_key).cloned().flatten();
                if previous == *reason {
                    continue;
                }
                reasons.insert(display_key.clone(), *reason);
                changed = true;
                let mut host = self.lock_host();
                let result = if reason.is_some() {
                    host.pause(Some(display_key))
                } else {
                    host.resume(Some(display_key))
                };
                if let Err(error) = result {
                    self.log(&format!("policy: host pause/resume failed: {error}"));
                }
            }
            reasons.retain(|key, _| decisions.iter().any(|(display_key, _)| display_key == key));
        }

        self.rotate_playlists(&assignments);

        if changed {
            self.emit("state-changed", json!({}));
        }
    }

    fn rotate_playlists(&self, assignments: &[Assignment]) {
        let Ok(playlists) = self.with_db(db::load_playlists) else {
            return;
        };
        let now = Instant::now();
        let mut due: Vec<String> = Vec::new();
        {
            let mut timers = self.lock_timers();
            let active: Vec<String> = assignments
                .iter()
                .filter(|assignment| assignment.playlist_id.is_some())
                .map(|assignment| assignment.display_key.clone())
                .collect();
            timers.retain(|key, _| active.contains(key));
            for assignment in assignments
                .iter()
                .filter(|assignment| assignment.playlist_id.is_some())
            {
                let Some(playlist) = playlists
                    .iter()
                    .find(|playlist| Some(&playlist.id) == assignment.playlist_id.as_ref())
                else {
                    continue;
                };
                let interval = Duration::from_secs(playlist.interval_sec.clamp(60, 86_400) as u64);
                match timers.get(&assignment.display_key) {
                    Some(next_at) if now >= *next_at => {
                        due.push(assignment.display_key.clone());
                        timers.insert(assignment.display_key.clone(), now + interval);
                    }
                    Some(_) => {}
                    None => {
                        timers.insert(assignment.display_key.clone(), now + interval);
                    }
                }
            }
        }
        for display_key in due {
            if let Err(error) = self.next_wallpaper(&display_key) {
                self.log(&format!("playlist rotate failed on {display_key}: {error}"));
            }
        }
    }
}
