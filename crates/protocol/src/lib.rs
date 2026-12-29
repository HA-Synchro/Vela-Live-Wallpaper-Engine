//! Shared protocol types for Vela.
//!
//! The Core process (`vela.exe`) and the renderer process (`vela-host.exe`)
//! talk over a per-user named pipe using JSON lines with this protocol.
//! Every request carries an `id`; every response repeats it.
//!
//! Keep every type here so the UI commands and host messages cannot drift.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fmt;

/// Protocol version exchanged in the `hello` handshake.
pub const PROTOCOL_VERSION: u32 = 1;

/// Maximum size of one JSON line. Larger messages are rejected.
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

/// Commands the host accepts. Any other command is an error, never ignored.
pub const KNOWN_COMMANDS: &[&str] = &[
    "hello",
    "apply",
    "pause",
    "resume",
    "setConfig",
    "snapshot",
    "stop",
    "stopAll",
    "shutdown",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    TooLarge(usize),
    Malformed(String),
    UnknownCommand(String),
    VersionMismatch(u32),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtocolError::TooLarge(n) => {
                write!(f, "message of {n} bytes is larger than the 1 MB limit")
            }
            ProtocolError::Malformed(m) => write!(f, "malformed protocol message: {m}"),
            ProtocolError::UnknownCommand(c) => write!(f, "unknown host command: {c}"),
            ProtocolError::VersionMismatch(v) => write!(f, "unsupported protocol version: {v}"),
        }
    }
}

impl std::error::Error for ProtocolError {}

// ---------------------------------------------------------------------------
// Surface model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FitMode {
    #[default]
    Cover,
    Contain,
    Stretch,
}

impl FitMode {
    pub fn as_css(self) -> &'static str {
        match self {
            FitMode::Cover => "cover",
            FitMode::Contain => "contain",
            FitMode::Stretch => "fill",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Video,
    Gif,
    Image,
}

impl MediaKind {
    pub fn is_animated(self) -> bool {
        !matches!(self, MediaKind::Image)
    }
}

/// What one surface shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SurfaceSource {
    /// A video, GIF, WebP animation or still image on disk.
    Media { path: String, kind: MediaKind },
    /// A web pack folder with an entry file and live properties.
    Web {
        #[serde(rename = "packId")]
        pack_id: String,
        entry: String,
        #[serde(default)]
        properties: HashMap<String, Value>,
        /// Exact HTTPS hosts the pack may contact. Empty in v1 samples.
        #[serde(default)]
        network: Vec<String>,
    },
}

/// Full configuration for one display surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceConfig {
    pub display_key: String,
    pub title: String,
    pub source: SurfaceSource,
    #[serde(default)]
    pub fit: FitMode,
    #[serde(default = "default_fps_cap")]
    pub fps_cap: u32,
    #[serde(default = "default_true")]
    pub looped: bool,
    #[serde(default = "default_true")]
    pub muted: bool,
    #[serde(default = "default_volume")]
    pub volume: f32,
}

fn default_fps_cap() -> u32 {
    30
}
fn default_true() -> bool {
    true
}
fn default_volume() -> f32 {
    1.0
}

/// Partial live update for a running surface (`setConfig`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SurfacePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fit: Option<FitMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps_cap: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub looped: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<HashMap<String, Value>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceState {
    Idle,
    Starting,
    Playing,
    Paused,
    Error,
}

/// Error carried by a host response or state event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostError {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default)]
    pub retryable: bool,
}

impl HostError {
    pub fn new(code: &str, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            detail: None,
            retryable,
        }
    }
}

/// State of one display surface as reported by the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceStatus {
    pub display_key: String,
    pub state: SurfaceState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<HostError>,
}

// ---------------------------------------------------------------------------
// Commands, requests, responses, events
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
pub enum HostCommand {
    /// First message on a new pipe. The token must match the one Core passed
    /// to the host at launch. The token is never logged.
    Hello { token: String, protocol: u32 },
    /// Create or replace the surface for one display and start it.
    Apply { config: SurfaceConfig },
    /// Pause one display (Some) or every display (None).
    Pause {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        display_key: Option<String>,
    },
    /// Resume one display (Some) or every display (None).
    Resume {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        display_key: Option<String>,
    },
    /// Change fit, speed, audio or pack properties without reloading.
    SetConfig {
        display_key: String,
        patch: SurfacePatch,
    },
    /// Return the status of every surface.
    Snapshot,
    /// Remove one surface (used by `clear_display`).
    Stop { display_key: String },
    /// Remove every surface but keep the host alive.
    StopAll,
    /// Remove every surface and exit the host cleanly.
    Shutdown,
}

/// An envelope that carries a request id plus one command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostRequest {
    pub id: String,
    #[serde(flatten)]
    pub command: HostCommand,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostResponse {
    pub id: String,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<HostError>,
}

impl HostResponse {
    pub fn success(id: impl Into<String>, result: Option<Value>) -> Self {
        Self {
            id: id.into(),
            ok: true,
            result,
            error: None,
        }
    }

    pub fn failure(id: impl Into<String>, error: HostError) -> Self {
        Self {
            id: id.into(),
            ok: false,
            result: None,
            error: Some(error),
        }
    }
}

/// Events the host sends on real transitions, never on a poll.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum HostEvent {
    State {
        display_key: String,
        state: SurfaceState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<HostError>,
    },
    /// Host is alive. Core kills a host that misses three heartbeats.
    Heartbeat { seq: u64 },
}

// ---------------------------------------------------------------------------
// Encoding and parsing
// ---------------------------------------------------------------------------

/// Serialize one message as a single JSON line. Returns the line without a
/// trailing newline. Fails if the message is larger than `MAX_MESSAGE_BYTES`.
pub fn encode_line<T: Serialize>(value: &T) -> Result<String, ProtocolError> {
    let line = serde_json::to_string(value)
        .map_err(|e| ProtocolError::Malformed(format!("cannot encode message: {e}")))?;
    if line.len() > MAX_MESSAGE_BYTES {
        return Err(ProtocolError::TooLarge(line.len()));
    }
    Ok(line)
}

fn check_size(line: &str) -> Result<(), ProtocolError> {
    let size = line.len();
    if size > MAX_MESSAGE_BYTES {
        return Err(ProtocolError::TooLarge(size));
    }
    Ok(())
}

/// Parse a request line. Unknown commands give `ProtocolError::UnknownCommand`.
pub fn parse_request(line: &str) -> Result<HostRequest, ProtocolError> {
    check_size(line)?;
    let value: Value = serde_json::from_str(line)
        .map_err(|e| ProtocolError::Malformed(format!("invalid JSON: {e}")))?;
    let cmd = value
        .get("cmd")
        .and_then(Value::as_str)
        .ok_or_else(|| ProtocolError::Malformed("missing cmd".to_string()))?;
    if !KNOWN_COMMANDS.contains(&cmd) {
        return Err(ProtocolError::UnknownCommand(cmd.to_string()));
    }
    if value.get("id").and_then(Value::as_str).is_none() {
        return Err(ProtocolError::Malformed("missing id".to_string()));
    }
    serde_json::from_value(value)
        .map_err(|e| ProtocolError::Malformed(format!("invalid request: {e}")))
}

pub fn parse_response(line: &str) -> Result<HostResponse, ProtocolError> {
    check_size(line)?;
    decode(line)
}

pub fn parse_event(line: &str) -> Result<HostEvent, ProtocolError> {
    check_size(line)?;
    decode(line)
}

fn decode<T: DeserializeOwned>(line: &str) -> Result<T, ProtocolError> {
    serde_json::from_str(line).map_err(|e| ProtocolError::Malformed(e.to_string()))
}

/// Check a session token without short-circuiting on the first difference.
pub fn token_matches(expected: &str, given: &str) -> bool {
    let a = expected.as_bytes();
    let b = given.as_bytes();
    let mut diff = (a.len() ^ b.len()) as u8;
    let max = a.len().max(b.len());
    for i in 0..max {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_config() -> SurfaceConfig {
        let mut properties = HashMap::new();
        properties.insert("speed".to_string(), Value::from(1.0));
        properties.insert("bloom".to_string(), Value::from(true));
        SurfaceConfig {
            display_key: "displays-1".to_string(),
            title: "Aurora Drift".to_string(),
            source: SurfaceSource::Web {
                pack_id: "aurora-drift".to_string(),
                entry: "index.html".to_string(),
                properties,
                network: vec![],
            },
            fit: FitMode::Cover,
            fps_cap: 30,
            looped: true,
            muted: true,
            volume: 1.0,
        }
    }

    #[test]
    fn request_round_trip_all_commands() {
        let commands = vec![
            HostCommand::Hello {
                token: "secret".into(),
                protocol: PROTOCOL_VERSION,
            },
            HostCommand::Apply {
                config: sample_config(),
            },
            HostCommand::Pause { display_key: None },
            HostCommand::Pause {
                display_key: Some("displays-1".into()),
            },
            HostCommand::Resume { display_key: None },
            HostCommand::SetConfig {
                display_key: "displays-1".into(),
                patch: SurfacePatch {
                    muted: Some(false),
                    ..Default::default()
                },
            },
            HostCommand::Snapshot,
            HostCommand::Stop {
                display_key: "displays-1".into(),
            },
            HostCommand::StopAll,
            HostCommand::Shutdown,
        ];
        for (i, command) in commands.into_iter().enumerate() {
            let request = HostRequest {
                id: format!("req-{i}"),
                command,
            };
            let line = encode_line(&request).expect("encode");
            assert!(!line.contains('\n'));
            let parsed = parse_request(&line).expect("parse");
            assert_eq!(parsed, request);
            let value: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(value["id"], format!("req-{i}"));
        }
    }

    #[test]
    fn command_names_follow_the_contract() {
        let names: Vec<String> = [
            HostCommand::Hello {
                token: String::new(),
                protocol: 1,
            },
            HostCommand::Apply {
                config: sample_config(),
            },
            HostCommand::Pause { display_key: None },
            HostCommand::Resume { display_key: None },
            HostCommand::SetConfig {
                display_key: "d".into(),
                patch: SurfacePatch::default(),
            },
            HostCommand::Snapshot,
            HostCommand::Stop {
                display_key: "d".into(),
            },
            HostCommand::StopAll,
            HostCommand::Shutdown,
        ]
        .iter()
        .map(|c| {
            serde_json::to_value(c).unwrap()["cmd"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
        assert_eq!(
            names,
            vec![
                "hello",
                "apply",
                "pause",
                "resume",
                "setConfig",
                "snapshot",
                "stop",
                "stopAll",
                "shutdown"
            ]
        );
        for name in &names {
            assert!(KNOWN_COMMANDS.contains(&name.as_str()));
        }
    }

    #[test]
    fn response_round_trip() {
        let ok = HostResponse::success("a", Some(serde_json::json!({"surfaces": []})));
        let line = encode_line(&ok).unwrap();
        assert_eq!(parse_response(&line).unwrap(), ok);

        let err = HostResponse::failure(
            "b",
            HostError {
                code: "UNKNOWN_DISPLAY".into(),
                message: "No display with that key.".into(),
                detail: None,
                retryable: false,
            },
        );
        let line = encode_line(&err).unwrap();
        assert_eq!(parse_response(&line).unwrap(), err);
    }

    #[test]
    fn event_round_trip() {
        let event = HostEvent::State {
            display_key: "displays-1".into(),
            state: SurfaceState::Playing,
            reason: None,
            title: Some("Aurora Drift".into()),
            error: None,
        };
        let line = encode_line(&event).unwrap();
        assert_eq!(parse_event(&line).unwrap(), event);

        let beat = HostEvent::Heartbeat { seq: 7 };
        let line = encode_line(&beat).unwrap();
        assert_eq!(parse_event(&line).unwrap(), beat);
    }

    #[test]
    fn unknown_command_is_an_error() {
        let err = parse_request(r#"{"id":"1","cmd":"explode"}"#).unwrap_err();
        assert_eq!(err, ProtocolError::UnknownCommand("explode".into()));
    }

    #[test]
    fn malformed_and_missing_id_are_errors() {
        assert!(matches!(
            parse_request("not json"),
            Err(ProtocolError::Malformed(_))
        ));
        assert!(matches!(
            parse_request(r#"{"cmd":"snapshot"}"#),
            Err(ProtocolError::Malformed(_))
        ));
        assert!(matches!(
            parse_request(r#"{"id":"1","cmd":"apply"}"#),
            Err(ProtocolError::Malformed(_))
        ));
    }

    #[test]
    fn messages_over_one_megabyte_are_rejected() {
        let huge = "a".repeat(MAX_MESSAGE_BYTES + 1);
        let request = HostRequest {
            id: "1".into(),
            command: HostCommand::Hello {
                token: huge.clone(),
                protocol: 1,
            },
        };
        assert!(matches!(
            encode_line(&request),
            Err(ProtocolError::TooLarge(_))
        ));
        let line = format!(
            r#"{{"id":"1","cmd":"hello","token":"{}","protocol":1}}"#,
            huge
        );
        assert!(matches!(
            parse_request(&line),
            Err(ProtocolError::TooLarge(_))
        ));
    }

    #[test]
    fn token_comparison_is_exact() {
        assert!(token_matches("abc123", "abc123"));
        assert!(!token_matches("abc123", "abc124"));
        assert!(!token_matches("abc123", "abc12"));
        assert!(!token_matches("abc123", ""));
    }

    #[test]
    fn surface_source_uses_lowercase_type_tag() {
        let media = SurfaceSource::Media {
            path: "C:/Vela/library/a/clip.mp4".into(),
            kind: MediaKind::Video,
        };
        let v = serde_json::to_value(&media).unwrap();
        assert_eq!(v["type"], "media");
        assert_eq!(v["kind"], "video");
        assert_eq!(v["path"], "C:/Vela/library/a/clip.mp4");
    }
}
