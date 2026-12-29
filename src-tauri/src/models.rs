//! Read models for the UI. Field names are camelCase for the TypeScript app.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::manifest::PropertyDef;
use crate::platform::DisplayInfo;
use crate::settings::Settings;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Wallpaper {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub dir: String,
    pub entry: Option<String>,
    pub preview: Option<String>,
    pub source_sha256: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    pub license: Option<String>,
    pub author: Option<String>,
    pub favorite: bool,
    pub missing: bool,
    pub tags: Vec<String>,
    pub bundled: bool,
    pub properties: Vec<PropertyDef>,
    pub values: BTreeMap<String, Value>,
    pub network: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistItem {
    pub wallpaper_id: String,
    pub position: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub interval_sec: i64,
    pub shuffle: bool,
    pub items: Vec<PlaylistItem>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub display_key: String,
    pub wallpaper_id: Option<String>,
    pub playlist_id: Option<String>,
    pub audio: bool,
    pub fit: String,
    pub fps_cap: u32,
    pub looped: bool,
    pub updated_at: i64,
}

impl Assignment {
    pub fn empty(display_key: &str) -> Self {
        Self {
            display_key: display_key.to_string(),
            wallpaper_id: None,
            playlist_id: None,
            audio: false,
            fit: "cover".to_string(),
            fps_cap: 30,
            looped: true,
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HostState {
    pub connected: bool,
    pub paused: bool,
    pub pause_reason: Option<String>,
    pub surfaces: Vec<protocol::SurfaceStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<protocol::HostError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub wallpapers: Vec<Wallpaper>,
    pub displays: Vec<DisplayInfo>,
    pub playlists: Vec<Playlist>,
    pub assignments: Vec<Assignment>,
    pub settings: Settings,
    pub host: HostState,
    pub app_version: String,
    pub paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WallpaperQuery {
    pub text: Option<String>,
    pub kind: Option<String>,
    pub favorite_only: bool,
    pub sort: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WallpaperPatch {
    pub title: Option<String>,
    pub favorite: Option<bool>,
    pub tags: Option<Vec<String>>,
    pub missing: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub interval_sec: i64,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportedItem {
    pub wallpaper: Wallpaper,
    pub duplicate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportErrorInfo {
    pub path: String,
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl ImportErrorInfo {
    pub fn from_error(path: &str, error: &crate::error::ApiError) -> Self {
        Self {
            path: path.to_string(),
            code: error.code.clone(),
            message: error.message.clone(),
            detail: error.detail.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported: Vec<ImportedItem>,
    pub errors: Vec<ImportErrorInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub assignment: Assignment,
    pub status: Option<protocol::SurfaceStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplayOptionsPatch {
    pub audio: Option<bool>,
    pub fit: Option<String>,
    pub fps_cap: Option<u32>,
    pub looped: Option<bool>,
}

pub fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
