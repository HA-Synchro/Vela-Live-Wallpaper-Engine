//! User settings. Persisted in the `settings` table as one row per field.
//! Toggles apply at once to the running host.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const FPS_CAPS: [u32; 3] = [15, 30, 60];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub pause_fullscreen: bool,
    pub pause_on_battery: bool,
    pub pause_locked: bool,
    pub pause_remote: bool,
    pub fps_cap: u32,
    pub autostart: bool,
    pub muted: bool,
    pub volume: f32,
    pub onboarding_done: bool,
    pub consented_packs: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pause_fullscreen: true,
            pause_on_battery: true,
            pause_locked: true,
            pause_remote: true,
            fps_cap: 30,
            autostart: false,
            muted: false,
            volume: 1.0,
            onboarding_done: false,
            consented_packs: Vec::new(),
        }
    }
}

impl Settings {
    /// Clamp values to what the host accepts.
    pub fn validated(mut self) -> Self {
        if !FPS_CAPS.contains(&self.fps_cap) {
            self.fps_cap = 30;
        }
        if !self.volume.is_finite() {
            self.volume = 1.0;
        }
        self.volume = self.volume.clamp(0.0, 1.0);
        self
    }
}

/// Field names accepted from the UI in `update_settings(patch)`.
pub const KNOWN_KEYS: &[&str] = &[
    "pauseFullscreen",
    "pauseOnBattery",
    "pauseLocked",
    "pauseRemote",
    "fpsCap",
    "autostart",
    "muted",
    "volume",
    "onboardingDone",
    "consentedPacks",
];

/// Merge a JSON object patch into settings. Unknown keys are ignored so a
/// newer UI cannot break an older Core.
pub fn apply_patch(current: &Settings, patch: &Value) -> Settings {
    let mut base = serde_json::to_value(current).unwrap_or(Value::Null);
    let Some(object) = patch.as_object() else {
        return current.clone();
    };
    if let Some(map) = base.as_object_mut() {
        for (key, value) in object {
            if KNOWN_KEYS.contains(&key.as_str()) {
                map.insert(key.clone(), value.clone());
            }
        }
    }
    serde_json::from_value::<Settings>(base)
        .unwrap_or_else(|_| current.clone())
        .validated()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_match_the_plan() {
        let settings = Settings::default();
        assert!(settings.pause_fullscreen);
        assert!(settings.pause_on_battery);
        assert!(settings.pause_locked);
        assert!(settings.pause_remote);
        assert_eq!(settings.fps_cap, 30);
        assert!(!settings.autostart);
        assert!(!settings.onboarding_done);
    }

    #[test]
    fn patch_changes_known_keys_only() {
        let current = Settings::default();
        let patched = apply_patch(
            &current,
            &json!({ "fpsCap": 60, "pauseOnBattery": false, "unknownKey": 1 }),
        );
        assert_eq!(patched.fps_cap, 60);
        assert!(!patched.pause_on_battery);
        assert!(patched.pause_fullscreen);
    }

    #[test]
    fn invalid_fps_falls_back_to_30() {
        let patched = apply_patch(&Settings::default(), &json!({ "fpsCap": 45 }));
        assert_eq!(patched.fps_cap, 30);
    }

    #[test]
    fn volume_is_clamped() {
        let high = apply_patch(&Settings::default(), &json!({ "volume": 4.2 }));
        assert_eq!(high.volume, 1.0);
        let low = apply_patch(&Settings::default(), &json!({ "volume": -1 }));
        assert_eq!(low.volume, 0.0);
    }

    #[test]
    fn non_object_patch_is_ignored() {
        let current = Settings::default();
        assert_eq!(apply_patch(&current, &json!("nope")), current);
    }
}
