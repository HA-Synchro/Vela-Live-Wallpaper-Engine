//! Tauri commands. Thin wrappers: every command calls exactly one AppCore
//! method, returns its read model or its error, and emits its own events.
//! Async so slow pipe or disk calls do not block the window.

use std::sync::Arc;

use serde_json::Value;
use tauri::State;

use crate::core::AppCore;
use crate::error::ApiError;
use crate::models::{
    ApplyResult, Assignment, Bootstrap, DisplayOptionsPatch, HostState, ImportResult, Playlist,
    PlaylistInput, Wallpaper, WallpaperPatch, WallpaperQuery,
};
use crate::platform::DisplayInfo;

type Core<'a> = State<'a, Arc<AppCore>>;

#[tauri::command]
pub async fn bootstrap(core: Core<'_>) -> Result<Bootstrap, ApiError> {
    core.bootstrap()
}

#[tauri::command]
pub async fn list_wallpapers(
    core: Core<'_>,
    query: WallpaperQuery,
) -> Result<Vec<Wallpaper>, ApiError> {
    core.list_wallpapers(&query)
}

#[tauri::command]
pub async fn import_paths(core: Core<'_>, paths: Vec<String>) -> Result<ImportResult, ApiError> {
    core.import_paths(&paths)
}

#[tauri::command]
pub async fn remove_wallpaper(
    core: Core<'_>,
    id: String,
    delete_files: bool,
) -> Result<(), ApiError> {
    core.remove_wallpaper(&id, delete_files)
}

#[tauri::command]
pub async fn update_wallpaper(
    core: Core<'_>,
    id: String,
    patch: WallpaperPatch,
) -> Result<Wallpaper, ApiError> {
    core.update_wallpaper(&id, &patch)
}

#[tauri::command]
pub async fn set_property(
    core: Core<'_>,
    id: String,
    key: String,
    value: Value,
) -> Result<Wallpaper, ApiError> {
    core.set_property(&id, &key, value)
}

#[tauri::command]
pub async fn apply_wallpaper(
    core: Core<'_>,
    display_key: String,
    id: String,
) -> Result<ApplyResult, ApiError> {
    core.apply_wallpaper(&display_key, &id)
}

#[tauri::command]
pub async fn apply_playlist(
    core: Core<'_>,
    display_key: String,
    playlist_id: String,
) -> Result<ApplyResult, ApiError> {
    core.apply_playlist(&display_key, &playlist_id)
}

#[tauri::command]
pub async fn next_wallpaper(core: Core<'_>, display_key: String) -> Result<ApplyResult, ApiError> {
    core.next_wallpaper(&display_key)
}

#[tauri::command]
pub async fn clear_display(core: Core<'_>, display_key: String) -> Result<(), ApiError> {
    core.clear_display(&display_key)
}

#[tauri::command]
pub async fn update_display_options(
    core: Core<'_>,
    display_key: String,
    patch: DisplayOptionsPatch,
) -> Result<Assignment, ApiError> {
    core.update_display_options(&display_key, &patch)
}

#[tauri::command]
pub async fn save_playlist(core: Core<'_>, input: PlaylistInput) -> Result<Playlist, ApiError> {
    core.save_playlist(&input)
}

#[tauri::command]
pub async fn delete_playlist(core: Core<'_>, id: String) -> Result<(), ApiError> {
    core.delete_playlist(&id)
}

#[tauri::command]
pub async fn update_settings(
    core: Core<'_>,
    patch: Value,
) -> Result<crate::settings::Settings, ApiError> {
    core.update_settings(&patch)
}

#[tauri::command]
pub async fn set_paused(core: Core<'_>, paused: bool) -> Result<HostState, ApiError> {
    core.set_paused(paused)
}

#[tauri::command]
pub async fn export_pack(core: Core<'_>, id: String, dest: String) -> Result<String, ApiError> {
    core.export_pack(&id, &dest)
}

#[tauri::command]
pub async fn detect_displays(core: Core<'_>) -> Result<Vec<DisplayInfo>, ApiError> {
    Ok(core.detect_displays())
}

#[tauri::command]
pub async fn locate_wallpaper(
    core: Core<'_>,
    id: String,
    path: String,
) -> Result<Wallpaper, ApiError> {
    core.locate_wallpaper(&id, &path)
}

#[tauri::command]
pub async fn open_logs(core: Core<'_>) -> Result<(), ApiError> {
    core.open_logs()
}
