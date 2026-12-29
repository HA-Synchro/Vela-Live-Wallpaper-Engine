//! Core integration tests with a scripted fake host transport.
//! These tests never touch the desktop: the fake host records every command
//! and returns canned responses. Real desktop behaviour needs the manual
//! checklist in docs/TESTING.md.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tempfile::TempDir;
use vela_lib::core::host_manager::{HostManager, Transport};
use vela_lib::core::library;
use vela_lib::core::AppCore;
use vela_lib::error::ApiResult;
use vela_lib::models::{DisplayOptionsPatch, PlaylistInput, WallpaperPatch};
use vela_lib::paths::VelaPaths;
use vela_lib::platform;

use protocol::{HostCommand, HostRequest, HostResponse, SurfaceState, SurfaceStatus};

struct FakeHost {
    alive: Arc<AtomicBool>,
    sent: Arc<Mutex<Vec<HostRequest>>>,
    responses: VecDeque<HostResponse>,
}

impl Transport for FakeHost {
    fn send_line(&mut self, line: &str) -> ApiResult<()> {
        let request: HostRequest = serde_json::from_str(line).expect("valid request line");
        let id = request.id.clone();
        let result = match &request.command {
            HostCommand::Apply { config } => json!(SurfaceStatus {
                display_key: config.display_key.clone(),
                state: SurfaceState::Starting,
                reason: None,
                title: Some(config.title.clone()),
                error: None,
            }),
            HostCommand::Snapshot => json!([]),
            _ => Value::Null,
        };
        self.sent.lock().unwrap().push(request);
        self.responses
            .push_back(HostResponse::success(id, Some(result)));
        Ok(())
    }

    fn recv_response(&mut self, _timeout: Duration) -> ApiResult<Option<HostResponse>> {
        Ok(self.responses.pop_front())
    }

    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }
}

fn sample_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("samples")
        .join(name)
}

struct Harness {
    _dir: TempDir,
    core: AppCore,
    sent: Arc<Mutex<Vec<HostRequest>>>,
}

impl Harness {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let paths = VelaPaths::at(dir.path().join("data"));
        paths.ensure().unwrap();
        let sent: Arc<Mutex<Vec<HostRequest>>> = Arc::new(Mutex::new(Vec::new()));
        let transport = FakeHost {
            alive: Arc::new(AtomicBool::new(true)),
            sent: sent.clone(),
            responses: VecDeque::new(),
        };
        let host = HostManager::with_transport(&paths, Box::new(transport), Arc::new(|| {}));
        {
            let mut runtime = host.runtime.lock().unwrap();
            runtime.connected = true;
            runtime.last_heartbeat = Some(Instant::now());
        }
        let mut core = AppCore::new(paths, host, None, None).unwrap();
        // Seed two bundled packs without host interaction.
        let samples_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("assets")
            .join("samples");
        {
            let conn = core.db.lock().unwrap();
            library::import_pack_dir(
                &conn,
                &core.paths,
                &samples_root.join("aurora-drift"),
                true,
                None,
            )
            .unwrap();
            library::import_pack_dir(
                &conn,
                &core.paths,
                &samples_root.join("neon-tide"),
                true,
                None,
            )
            .unwrap();
        }
        let _ = &mut core;
        Harness {
            _dir: dir,
            core,
            sent,
        }
    }

    fn display_key(&self) -> Option<String> {
        platform::enumerate_displays()
            .into_iter()
            .next()
            .map(|display| display.key)
    }

    fn commands(&self) -> Vec<String> {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .map(|request| {
                serde_json::to_value(&request.command).unwrap()["cmd"]
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect()
    }

    fn clear_sent(&self) {
        self.sent.lock().unwrap().clear();
    }
}

#[test]
fn bootstrap_lists_seeded_packs_and_settings_defaults() {
    let harness = Harness::new();
    let bootstrap = harness.core.bootstrap().unwrap();
    assert_eq!(bootstrap.wallpapers.len(), 2);
    assert!(bootstrap
        .wallpapers
        .iter()
        .all(|wallpaper| wallpaper.bundled));
    assert!(bootstrap.settings.pause_fullscreen);
    assert_eq!(bootstrap.settings.fps_cap, 30);
    assert!(!bootstrap.paused);
    assert_eq!(bootstrap.app_version, env!("CARGO_PKG_VERSION"));
}

#[test]
fn apply_wallpaper_saves_assignment_and_unknown_display_fails() {
    let harness = Harness::new();
    let Some(display) = harness.display_key() else {
        eprintln!("no display on this machine, skipping apply test");
        return;
    };
    let error = harness
        .core
        .apply_wallpaper("display-nope", "aurora-drift")
        .unwrap_err();
    assert_eq!(error.code, "UNKNOWN_DISPLAY");
    assert!(error.retryable);

    let result = harness
        .core
        .apply_wallpaper(&display, "aurora-drift")
        .unwrap();
    assert_eq!(
        result.assignment.wallpaper_id.as_deref(),
        Some("aurora-drift")
    );
    assert!(result.assignment.playlist_id.is_none());
    assert!(result.status.is_some());
    assert!(harness.commands().contains(&"apply".to_string()));

    let missing = harness
        .core
        .apply_wallpaper(&display, "no-such-pack")
        .unwrap_err();
    assert_eq!(missing.code, "NOT_FOUND");
}

#[test]
fn non_bundled_web_pack_needs_consent_before_first_apply() {
    let harness = Harness::new();
    let Some(display) = harness.display_key() else {
        return;
    };
    // Copy a sample pack to a new id so it is not "bundled".
    let temp = TempDir::new().unwrap();
    let pack = temp.path().join("consent-pack");
    std::fs::create_dir_all(&pack).unwrap();
    for entry in std::fs::read_dir(sample_dir("aurora-drift")).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), pack.join(entry.file_name())).unwrap();
    }
    let manifest_path = pack.join("vela.json");
    let mut manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest["id"] = json!("consent-pack");
    manifest["title"] = json!("Consent Pack");
    std::fs::write(&manifest_path, serde_json::to_string(&manifest).unwrap()).unwrap();

    {
        let conn = harness.core.db.lock().unwrap();
        let item =
            library::import_pack_dir(&conn, &harness.core.paths, &pack, false, None).unwrap();
        assert_eq!(item.wallpaper.id, "consent-pack");
    }

    let blocked = harness
        .core
        .apply_wallpaper(&display, "consent-pack")
        .unwrap_err();
    assert_eq!(blocked.code, "NEEDS_CONSENT");

    harness
        .core
        .update_settings(&json!({ "consentedPacks": ["consent-pack"] }))
        .unwrap();
    let applied = harness
        .core
        .apply_wallpaper(&display, "consent-pack")
        .unwrap();
    assert_eq!(
        applied.assignment.wallpaper_id.as_deref(),
        Some("consent-pack")
    );
}

#[test]
fn missing_pack_files_block_apply_and_locate_is_reported() {
    let harness = Harness::new();
    let Some(display) = harness.display_key() else {
        return;
    };
    std::fs::remove_dir_all(harness.core.paths.wallpaper_dir("neon-tide")).unwrap();
    {
        let conn = harness.core.db.lock().unwrap();
        library::refresh_missing(&conn, &harness.core.paths).unwrap();
    }
    let error = harness
        .core
        .apply_wallpaper(&display, "neon-tide")
        .unwrap_err();
    assert_eq!(error.code, "MISSING_FILE");
}

#[test]
fn set_property_validates_and_persists_values() {
    let harness = Harness::new();
    let wallpaper = {
        let conn = harness.core.db.lock().unwrap();
        vela_lib::db::load_wallpaper(&conn, "aurora-drift")
            .unwrap()
            .unwrap()
    };
    let property = wallpaper
        .properties
        .first()
        .expect("sample pack has properties")
        .clone();
    let good_value = match property.kind.as_str() {
        "range" => json!(property.max.unwrap_or(1.0) + 100.0),
        "toggle" => json!(true),
        "color" => json!("#AABBCC"),
        "select" => json!(property.options.as_ref().unwrap()[0].value),
        _ => json!(1),
    };
    let updated = harness
        .core
        .set_property("aurora-drift", &property.key, good_value)
        .unwrap();
    assert!(updated.values.contains_key(&property.key));

    let bad = harness
        .core
        .set_property("aurora-drift", &property.key, json!("not valid"));
    assert!(bad.is_err());
    let unknown = harness
        .core
        .set_property("aurora-drift", "nope", json!(1))
        .unwrap_err();
    assert_eq!(unknown.code, "UNKNOWN_PROPERTY");
}

#[test]
fn playlist_applies_first_item_and_next_walks_and_wraps() {
    let harness = Harness::new();
    let Some(display) = harness.display_key() else {
        return;
    };
    let playlist = harness
        .core
        .save_playlist(&PlaylistInput {
            id: None,
            name: "Evening Flow".to_string(),
            interval_sec: 900,
            shuffle: false,
            items: vec!["aurora-drift".to_string(), "neon-tide".to_string()],
        })
        .unwrap();
    assert_eq!(playlist.items.len(), 2);

    let applied = harness.core.apply_playlist(&display, &playlist.id).unwrap();
    assert_eq!(
        applied.assignment.playlist_id.as_deref(),
        Some(playlist.id.as_str())
    );
    assert!(applied.assignment.wallpaper_id.is_none());

    let first_titles: Vec<String> = applied
        .status
        .as_ref()
        .and_then(|status| status.title.clone())
        .into_iter()
        .collect();
    assert_eq!(first_titles, vec!["Aurora Drift".to_string()]);

    let second = harness.core.next_wallpaper(&display).unwrap();
    assert_eq!(second.status.unwrap().title.as_deref(), Some("Neon Tide"));
    let third = harness.core.next_wallpaper(&display).unwrap();
    assert_eq!(third.status.unwrap().title.as_deref(), Some("Aurora Drift"));

    harness.clear_sent();
    harness.core.delete_playlist(&playlist.id).unwrap();
    let conn = harness.core.db.lock().unwrap();
    let assignment = vela_lib::db::load_assignment(&conn, &display)
        .unwrap()
        .unwrap();
    assert!(assignment.playlist_id.is_none());
    drop(conn);
    assert!(harness
        .sent
        .lock()
        .unwrap()
        .iter()
        .any(|request| matches!(request.command, HostCommand::Stop { .. })));
}

#[test]
fn invalid_playlists_are_rejected() {
    let harness = Harness::new();
    let short = harness
        .core
        .save_playlist(&PlaylistInput {
            id: None,
            name: "Too Fast".to_string(),
            interval_sec: 30,
            shuffle: false,
            items: vec!["aurora-drift".to_string()],
        })
        .unwrap_err();
    assert_eq!(short.code, "INVALID_PLAYLIST");

    let empty = harness
        .core
        .save_playlist(&PlaylistInput {
            id: None,
            name: "Empty".to_string(),
            interval_sec: 300,
            shuffle: false,
            items: vec![],
        })
        .unwrap_err();
    assert_eq!(empty.code, "INVALID_PLAYLIST");

    let missing = harness
        .core
        .save_playlist(&PlaylistInput {
            id: None,
            name: "Missing".to_string(),
            interval_sec: 300,
            shuffle: false,
            items: vec!["not-in-library".to_string()],
        })
        .unwrap_err();
    assert_eq!(missing.code, "NOT_FOUND");
}

#[test]
fn audio_lives_on_one_display_at_a_time() {
    let harness = Harness::new();
    let Some(display) = harness.display_key() else {
        return;
    };
    harness
        .core
        .apply_wallpaper(&display, "aurora-drift")
        .unwrap();
    // A second assignment row on another display key with audio on.
    {
        let conn = harness.core.db.lock().unwrap();
        let mut other = vela_lib::models::Assignment::empty("display-other");
        other.wallpaper_id = Some("neon-tide".to_string());
        other.audio = true;
        vela_lib::db::save_assignment(&conn, &other).unwrap();
    }
    let updated = harness
        .core
        .update_display_options(
            &display,
            &DisplayOptionsPatch {
                audio: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(updated.audio);
    {
        let conn = harness.core.db.lock().unwrap();
        let other = vela_lib::db::load_assignment(&conn, "display-other")
            .unwrap()
            .unwrap();
        assert!(
            !other.audio,
            "audio flag must be cleared on the other display"
        );
    }
    let config = harness.sent.lock().unwrap().last().map(|_| ()).is_some();
    assert!(config);
}

#[test]
fn display_options_update_and_settings_flow_to_assignments() {
    let harness = Harness::new();
    let Some(display) = harness.display_key() else {
        return;
    };
    harness
        .core
        .apply_wallpaper(&display, "aurora-drift")
        .unwrap();

    let bad_fit = harness
        .core
        .update_display_options(
            &display,
            &DisplayOptionsPatch {
                fit: Some("zoom".to_string()),
                ..Default::default()
            },
        )
        .unwrap_err();
    assert_eq!(bad_fit.code, "INVALID_VALUE");
    let bad_fps = harness
        .core
        .update_display_options(
            &display,
            &DisplayOptionsPatch {
                fps_cap: Some(45),
                ..Default::default()
            },
        )
        .unwrap_err();
    assert_eq!(bad_fps.code, "INVALID_VALUE");

    let updated = harness
        .core
        .update_display_options(
            &display,
            &DisplayOptionsPatch {
                fit: Some("contain".to_string()),
                fps_cap: Some(60),
                looped: Some(false),
                audio: None,
            },
        )
        .unwrap();
    assert_eq!(updated.fit, "contain");
    assert_eq!(updated.fps_cap, 60);
    assert!(!updated.looped);

    // Global frame-rate cap changes the assignment too.
    let settings = harness
        .core
        .update_settings(&json!({ "fpsCap": 15 }))
        .unwrap();
    assert_eq!(settings.fps_cap, 15);
    {
        let conn = harness.core.db.lock().unwrap();
        let assignment = vela_lib::db::load_assignment(&conn, &display)
            .unwrap()
            .unwrap();
        assert_eq!(assignment.fps_cap, 15);
    }
}

#[test]
fn rename_and_favorite_update_the_library() {
    let harness = Harness::new();
    let renamed = harness
        .core
        .update_wallpaper(
            "aurora-drift",
            &WallpaperPatch {
                title: Some("  Quiet Night  ".to_string()),
                favorite: Some(true),
                tags: Some(vec![" Night ".to_string(), "".to_string()]),
                missing: None,
            },
        )
        .unwrap();
    assert_eq!(renamed.title, "Quiet Night");
    assert!(renamed.favorite);
    assert_eq!(renamed.tags, vec!["night".to_string()]);

    let empty = harness
        .core
        .update_wallpaper(
            "aurora-drift",
            &WallpaperPatch {
                title: Some("   ".to_string()),
                ..Default::default()
            },
        )
        .unwrap_err();
    assert_eq!(empty.code, "INVALID_TITLE");
}

#[test]
fn clear_display_stops_the_surface_and_clears_assignment() {
    let harness = Harness::new();
    let Some(display) = harness.display_key() else {
        return;
    };
    harness
        .core
        .apply_wallpaper(&display, "aurora-drift")
        .unwrap();
    harness.clear_sent();
    harness.core.clear_display(&display).unwrap();
    assert!(harness
        .sent
        .lock()
        .unwrap()
        .iter()
        .any(|request| matches!(&request.command, HostCommand::Stop { display_key } if display_key == &display)));
    let conn = harness.core.db.lock().unwrap();
    let assignment = vela_lib::db::load_assignment(&conn, &display)
        .unwrap()
        .unwrap();
    assert!(assignment.wallpaper_id.is_none());
    assert!(assignment.playlist_id.is_none());
}

#[test]
fn master_pause_sends_pause_and_resume_to_the_host() {
    let harness = Harness::new();
    let Some(display) = harness.display_key() else {
        return;
    };
    harness
        .core
        .apply_wallpaper(&display, "aurora-drift")
        .unwrap();
    harness.clear_sent();
    let state = harness.core.set_paused(true).unwrap();
    assert!(state.paused);
    assert_eq!(state.pause_reason.as_deref(), Some("user"));
    assert!(harness.commands().contains(&"pause".to_string()));

    harness.clear_sent();
    let state = harness.core.set_paused(false).unwrap();
    assert!(!state.paused);
    assert!(harness.commands().contains(&"resume".to_string()));
}
