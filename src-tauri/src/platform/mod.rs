//! Platform access: displays, power, lock, remote desktop, foreground app.

use serde::{Deserialize, Serialize};

use crate::policy::Environment;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    /// Stable key, e.g. "display-1".
    pub key: String,
    /// Friendly name, e.g. "DELL U2720Q" or "Display 1".
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub scale: f32,
    pub primary: bool,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone)]
pub struct PlatformSample {
    pub environment: Environment,
    /// Display that has a fullscreen foreground app, when there is one.
    pub fullscreen_display: Option<String>,
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod fallback {
    use super::{DisplayInfo, PlatformSample};
    use crate::error::{ApiError, ApiResult};
    use crate::policy::Environment;

    pub fn enumerate_displays() -> Vec<DisplayInfo> {
        Vec::new()
    }
    pub fn sample_environment() -> PlatformSample {
        PlatformSample {
            environment: Environment::default(),
            fullscreen_display: None,
        }
    }
    pub fn set_autostart(_enabled: bool, _exe_path: &str) -> ApiResult<()> {
        Err(ApiError::new(
            "UNSUPPORTED",
            "Autostart is only available on Windows.",
        ))
    }
}

#[cfg(not(windows))]
pub use fallback::*;
