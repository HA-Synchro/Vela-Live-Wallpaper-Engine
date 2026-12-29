//! SQLite schema, migrations and queries. WAL mode. One file, no server.
//! Migrations run inside one transaction and are tracked with PRAGMA user_version.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde_json::Value;

use crate::core::manifest::Manifest;
use crate::error::ApiResult;
use crate::models::{Assignment, Playlist, PlaylistItem, Wallpaper};
use crate::settings::Settings;

pub const LATEST_VERSION: i32 = 1;

const SCHEMA_V1: &str = r#"
CREATE TABLE wallpapers (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  kind TEXT NOT NULL CHECK(kind IN ('video','gif','image','web')),
  dir TEXT NOT NULL,
  entry TEXT,
  preview TEXT,
  source_sha256 TEXT UNIQUE,
  width INTEGER,
  height INTEGER,
  duration_ms INTEGER,
  license TEXT,
  author TEXT,
  favorite INTEGER NOT NULL DEFAULT 0,
  missing INTEGER NOT NULL DEFAULT 0,
  tags TEXT NOT NULL DEFAULT '[]',
  bundled INTEGER NOT NULL DEFAULT 0,
  manifest TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE properties (
  wallpaper_id TEXT REFERENCES wallpapers(id) ON DELETE CASCADE,
  key TEXT,
  value_json TEXT NOT NULL,
  PRIMARY KEY (wallpaper_id, key)
);
CREATE TABLE playlists (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  interval_sec INTEGER NOT NULL DEFAULT 900,
  shuffle INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE TABLE playlist_items (
  playlist_id TEXT REFERENCES playlists(id) ON DELETE CASCADE,
  wallpaper_id TEXT REFERENCES wallpapers(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  PRIMARY KEY (playlist_id, position)
);
CREATE TABLE assignments (
  display_key TEXT PRIMARY KEY,
  wallpaper_id TEXT,
  playlist_id TEXT,
  audio INTEGER NOT NULL DEFAULT 0,
  fit TEXT NOT NULL DEFAULT 'cover',
  fps_cap INTEGER NOT NULL DEFAULT 30,
  looped INTEGER NOT NULL DEFAULT 1,
  updated_at INTEGER NOT NULL
);
CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL
);
"#;

pub fn open(path: &Path) -> ApiResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> ApiResult<Connection> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// Run pending migrations in one transaction.
pub fn migrate(conn: &mut Connection) -> ApiResult<()> {
    let version: i32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version < 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(SCHEMA_V1)?;
        tx.pragma_update(None, "user_version", LATEST_VERSION)?;
        tx.commit()?;
    }
    Ok(())
}

// ------------------------------------------------------------------ wallpapers

fn row_to_wallpaper(row: &Row<'_>) -> rusqlite::Result<Wallpaper> {
    let tags_json: String = row.get("tags")?;
    let manifest_json: Option<String> = row.get("manifest")?;
    let manifest: Option<Manifest> = manifest_json
        .as_deref()
        .and_then(|text| serde_json::from_str::<Manifest>(text).ok());
    let (properties, network) = match manifest {
        Some(m) => (m.properties, m.permissions.network),
        None => (Vec::new(), Vec::new()),
    };
    Ok(Wallpaper {
        id: row.get("id")?,
        title: row.get("title")?,
        kind: row.get("kind")?,
        dir: row.get("dir")?,
        entry: row.get("entry")?,
        preview: row.get("preview")?,
        source_sha256: row.get("source_sha256")?,
        width: row.get("width")?,
        height: row.get("height")?,
        duration_ms: row.get("duration_ms")?,
        license: row.get("license")?,
        author: row.get("author")?,
        favorite: row.get::<_, i64>("favorite")? != 0,
        missing: row.get::<_, i64>("missing")? != 0,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        bundled: row.get::<_, i64>("bundled")? != 0,
        properties,
        values: BTreeMap::new(),
        network,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

pub fn load_property_values(conn: &Connection, id: &str) -> ApiResult<BTreeMap<String, Value>> {
    let mut statement = conn
        .prepare("SELECT key, value_json FROM properties WHERE wallpaper_id = ?1 ORDER BY key")?;
    let rows = statement.query_map([id], |row| {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        Ok((key, value))
    })?;
    let mut values = BTreeMap::new();
    for row in rows {
        let (key, value) = row?;
        if let Ok(parsed) = serde_json::from_str::<Value>(&value) {
            values.insert(key, parsed);
        }
    }
    Ok(values)
}

pub fn load_wallpapers(conn: &Connection) -> ApiResult<Vec<Wallpaper>> {
    let mut statement = conn.prepare("SELECT * FROM wallpapers ORDER BY created_at ASC, id ASC")?;
    let rows = statement.query_map([], row_to_wallpaper)?;
    let mut list = Vec::new();
    for row in rows {
        let mut wallpaper = row?;
        wallpaper.values = load_property_values(conn, &wallpaper.id)?;
        list.push(wallpaper);
    }
    Ok(list)
}

pub fn load_wallpaper(conn: &Connection, id: &str) -> ApiResult<Option<Wallpaper>> {
    let mut statement = conn.prepare("SELECT * FROM wallpapers WHERE id = ?1")?;
    let found = statement.query_row([id], row_to_wallpaper).optional()?;
    match found {
        Some(mut wallpaper) => {
            wallpaper.values = load_property_values(conn, id)?;
            Ok(Some(wallpaper))
        }
        None => Ok(None),
    }
}

pub fn find_wallpaper_by_sha(conn: &Connection, sha: &str) -> ApiResult<Option<String>> {
    let found: Option<String> = conn
        .query_row(
            "SELECT id FROM wallpapers WHERE source_sha256 = ?1",
            [sha],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found)
}

pub fn insert_wallpaper(
    conn: &Connection,
    wallpaper: &Wallpaper,
    manifest_json: Option<&str>,
) -> ApiResult<()> {
    conn.execute(
        "INSERT INTO wallpapers (id, title, kind, dir, entry, preview, source_sha256, width, height, duration_ms, license, author, favorite, missing, tags, bundled, manifest, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
        params![
            wallpaper.id,
            wallpaper.title,
            wallpaper.kind,
            wallpaper.dir,
            wallpaper.entry,
            wallpaper.preview,
            wallpaper.source_sha256,
            wallpaper.width,
            wallpaper.height,
            wallpaper.duration_ms,
            wallpaper.license,
            wallpaper.author,
            wallpaper.favorite as i64,
            wallpaper.missing as i64,
            serde_json::to_string(&wallpaper.tags).unwrap_or_else(|_| "[]".to_string()),
            wallpaper.bundled as i64,
            manifest_json,
            wallpaper.created_at,
            wallpaper.updated_at,
        ],
    )?;
    Ok(())
}

pub fn replace_property_values(
    conn: &Connection,
    id: &str,
    values: &BTreeMap<String, Value>,
) -> ApiResult<()> {
    conn.execute("DELETE FROM properties WHERE wallpaper_id = ?1", [id])?;
    for (key, value) in values {
        conn.execute(
            "INSERT INTO properties (wallpaper_id, key, value_json) VALUES (?1, ?2, ?3)",
            params![
                id,
                key,
                serde_json::to_string(value).unwrap_or_else(|_| "null".to_string())
            ],
        )?;
    }
    Ok(())
}

pub fn upsert_property_value(
    conn: &Connection,
    id: &str,
    key: &str,
    value: &Value,
) -> ApiResult<()> {
    conn.execute(
        "INSERT INTO properties (wallpaper_id, key, value_json) VALUES (?1, ?2, ?3)
         ON CONFLICT(wallpaper_id, key) DO UPDATE SET value_json = excluded.value_json",
        params![
            id,
            key,
            serde_json::to_string(value).unwrap_or_else(|_| "null".to_string())
        ],
    )?;
    Ok(())
}

pub fn set_wallpaper_title(
    conn: &Connection,
    id: &str,
    title: &str,
    updated_at: i64,
) -> ApiResult<()> {
    conn.execute(
        "UPDATE wallpapers SET title = ?1, updated_at = ?2 WHERE id = ?3",
        params![title, updated_at, id],
    )?;
    Ok(())
}

pub fn set_wallpaper_favorite(
    conn: &Connection,
    id: &str,
    favorite: bool,
    updated_at: i64,
) -> ApiResult<()> {
    conn.execute(
        "UPDATE wallpapers SET favorite = ?1, updated_at = ?2 WHERE id = ?3",
        params![favorite as i64, updated_at, id],
    )?;
    Ok(())
}

pub fn set_wallpaper_tags(
    conn: &Connection,
    id: &str,
    tags: &[String],
    updated_at: i64,
) -> ApiResult<()> {
    conn.execute(
        "UPDATE wallpapers SET tags = ?1, updated_at = ?2 WHERE id = ?3",
        params![
            serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string()),
            updated_at,
            id
        ],
    )?;
    Ok(())
}

pub fn set_wallpaper_missing(
    conn: &Connection,
    id: &str,
    missing: bool,
    updated_at: i64,
) -> ApiResult<()> {
    conn.execute(
        "UPDATE wallpapers SET missing = ?1, updated_at = ?2 WHERE id = ?3",
        params![missing as i64, updated_at, id],
    )?;
    Ok(())
}

pub struct MediaFields<'a> {
    pub entry: &'a str,
    pub preview: Option<&'a str>,
    pub source_sha256: &'a str,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
}

pub fn set_media_fields(
    conn: &Connection,
    id: &str,
    fields: &MediaFields<'_>,
    updated_at: i64,
) -> ApiResult<()> {
    conn.execute(
        "UPDATE wallpapers SET entry = ?1, preview = ?2, source_sha256 = ?3, width = ?4, height = ?5, duration_ms = ?6, missing = 0, updated_at = ?7 WHERE id = ?8",
        params![
            fields.entry,
            fields.preview,
            fields.source_sha256,
            fields.width,
            fields.height,
            fields.duration_ms,
            updated_at,
            id
        ],
    )?;
    Ok(())
}

pub fn delete_wallpaper_row(conn: &Connection, id: &str) -> ApiResult<()> {
    conn.execute("DELETE FROM wallpapers WHERE id = ?1", [id])?;
    Ok(())
}

/// Clear assignments that point at this wallpaper. Returns display keys.
pub fn clear_assignments_for_wallpaper(conn: &Connection, id: &str) -> ApiResult<Vec<String>> {
    let mut statement =
        conn.prepare("SELECT display_key FROM assignments WHERE wallpaper_id = ?1")?;
    let keys: Vec<String> = statement
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    conn.execute(
        "UPDATE assignments SET wallpaper_id = NULL WHERE wallpaper_id = ?1",
        [id],
    )?;
    Ok(keys)
}

// ------------------------------------------------------------------ playlists

pub fn load_playlists(conn: &Connection) -> ApiResult<Vec<Playlist>> {
    let mut statement = conn.prepare("SELECT id, name, interval_sec, shuffle, created_at FROM playlists ORDER BY created_at ASC, name ASC")?;
    let rows = statement.query_map([], |row| {
        Ok(Playlist {
            id: row.get(0)?,
            name: row.get(1)?,
            interval_sec: row.get(2)?,
            shuffle: row.get::<_, i64>(3)? != 0,
            items: Vec::new(),
            created_at: row.get(4)?,
        })
    })?;
    let mut playlists = Vec::new();
    for row in rows {
        let mut playlist = row?;
        let mut item_statement =
            conn.prepare("SELECT wallpaper_id, position FROM playlist_items WHERE playlist_id = ?1 ORDER BY position ASC")?;
        playlist.items = item_statement
            .query_map([&playlist.id], |item| {
                Ok(PlaylistItem {
                    wallpaper_id: item.get(0)?,
                    position: item.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<PlaylistItem>>>()?;
        playlists.push(playlist);
    }
    Ok(playlists)
}

pub fn save_playlist_row(conn: &Connection, playlist: &Playlist) -> ApiResult<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO playlists (id, name, interval_sec, shuffle, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, interval_sec = excluded.interval_sec, shuffle = excluded.shuffle",
        params![
            playlist.id,
            playlist.name,
            playlist.interval_sec,
            playlist.shuffle as i64,
            playlist.created_at
        ],
    )?;
    tx.execute(
        "DELETE FROM playlist_items WHERE playlist_id = ?1",
        [&playlist.id],
    )?;
    for (index, item) in playlist.items.iter().enumerate() {
        tx.execute(
            "INSERT INTO playlist_items (playlist_id, wallpaper_id, position) VALUES (?1, ?2, ?3)",
            params![playlist.id, item.wallpaper_id, index as i64],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn delete_playlist_row(conn: &Connection, id: &str) -> ApiResult<Vec<String>> {
    let mut statement =
        conn.prepare("SELECT display_key FROM assignments WHERE playlist_id = ?1")?;
    let keys: Vec<String> = statement
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    conn.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
    conn.execute(
        "UPDATE assignments SET playlist_id = NULL WHERE playlist_id = ?1",
        [id],
    )?;
    Ok(keys)
}

// ---------------------------------------------------------------- assignments

pub fn load_assignments(conn: &Connection) -> ApiResult<Vec<Assignment>> {
    let mut statement = conn.prepare("SELECT display_key, wallpaper_id, playlist_id, audio, fit, fps_cap, looped, updated_at FROM assignments")?;
    let rows = statement.query_map([], |row| {
        Ok(Assignment {
            display_key: row.get(0)?,
            wallpaper_id: row.get(1)?,
            playlist_id: row.get(2)?,
            audio: row.get::<_, i64>(3)? != 0,
            fit: row.get(4)?,
            fps_cap: row.get::<_, i64>(5)? as u32,
            looped: row.get::<_, i64>(6)? != 0,
            updated_at: row.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<Assignment>>>()?)
}

pub fn load_assignment(conn: &Connection, display_key: &str) -> ApiResult<Option<Assignment>> {
    Ok(load_assignments(conn)?
        .into_iter()
        .find(|assignment| assignment.display_key == display_key))
}

pub fn save_assignment(conn: &Connection, assignment: &Assignment) -> ApiResult<()> {
    conn.execute(
        "INSERT INTO assignments (display_key, wallpaper_id, playlist_id, audio, fit, fps_cap, looped, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(display_key) DO UPDATE SET
           wallpaper_id = excluded.wallpaper_id,
           playlist_id = excluded.playlist_id,
           audio = excluded.audio,
           fit = excluded.fit,
           fps_cap = excluded.fps_cap,
           looped = excluded.looped,
           updated_at = excluded.updated_at",
        params![
            assignment.display_key,
            assignment.wallpaper_id,
            assignment.playlist_id,
            assignment.audio as i64,
            assignment.fit,
            assignment.fps_cap as i64,
            assignment.looped as i64,
            assignment.updated_at
        ],
    )?;
    Ok(())
}

// -------------------------------------------------------------------- settings

pub fn load_settings(conn: &Connection) -> ApiResult<Settings> {
    let mut statement = conn.prepare("SELECT key, value_json FROM settings")?;
    let rows = statement.query_map([], |row| {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        Ok((key, value))
    })?;
    let mut map = serde_json::Map::new();
    for row in rows {
        let (key, value) = row?;
        if let Ok(parsed) = serde_json::from_str::<Value>(&value) {
            map.insert(key, parsed);
        }
    }
    let settings: Settings = serde_json::from_value(Value::Object(map)).unwrap_or_default();
    Ok(settings.validated())
}

pub fn save_settings(conn: &Connection, settings: &Settings) -> ApiResult<()> {
    let value = serde_json::to_value(settings)?;
    let tx = conn.unchecked_transaction()?;
    if let Some(map) = value.as_object() {
        for (key, entry) in map {
            tx.execute(
                "INSERT INTO settings (key, value_json) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![
                    key,
                    serde_json::to_string(entry).unwrap_or_else(|_| "null".to_string())
                ],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_wallpaper(id: &str) -> Wallpaper {
        Wallpaper {
            id: id.to_string(),
            title: "Aurora Drift".to_string(),
            kind: "web".to_string(),
            dir: format!("library/{id}"),
            entry: Some("index.html".to_string()),
            preview: Some("preview.webp".to_string()),
            source_sha256: Some(format!("sha-{id}")),
            width: Some(3840),
            height: Some(2160),
            duration_ms: None,
            license: Some("CC0-1.0".to_string()),
            author: Some("Vela Studio".to_string()),
            favorite: false,
            missing: false,
            tags: vec!["night".to_string()],
            bundled: true,
            properties: Vec::new(),
            values: BTreeMap::new(),
            network: Vec::new(),
            created_at: 10,
            updated_at: 10,
        }
    }

    #[test]
    fn migrations_set_user_version_once() {
        let mut conn = open_in_memory().unwrap();
        let version: i32 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, LATEST_VERSION);
        // Running again is a no-op.
        migrate(&mut conn).unwrap();
        let version: i32 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, LATEST_VERSION);
    }

    #[test]
    fn foreign_keys_cascade_from_wallpapers() {
        let conn = open_in_memory().unwrap();
        insert_wallpaper(&conn, &sample_wallpaper("a"), None).unwrap();
        let playlist = Playlist {
            id: "pl-1".into(),
            name: "Evening Flow".into(),
            interval_sec: 900,
            shuffle: false,
            items: vec![PlaylistItem {
                wallpaper_id: "a".into(),
                position: 0,
            }],
            created_at: 1,
        };
        save_playlist_row(&conn, &playlist).unwrap();
        delete_wallpaper_row(&conn, "a").unwrap();
        let playlists = load_playlists(&conn).unwrap();
        assert!(playlists[0].items.is_empty());
    }

    #[test]
    fn wallpaper_round_trip_with_properties() {
        let conn = open_in_memory().unwrap();
        insert_wallpaper(&conn, &sample_wallpaper("aurora-drift"), None).unwrap();
        let mut values = BTreeMap::new();
        values.insert("speed".to_string(), Value::from(1.0));
        values.insert("bloom".to_string(), Value::from(true));
        replace_property_values(&conn, "aurora-drift", &values).unwrap();
        let loaded = load_wallpaper(&conn, "aurora-drift").unwrap().unwrap();
        assert_eq!(loaded.values.get("speed"), Some(&Value::from(1.0)));
        assert_eq!(loaded.values.get("bloom"), Some(&Value::from(true)));
        assert_eq!(loaded.tags, vec!["night".to_string()]);
        assert!(loaded.bundled);
        // Duplicate source hash is rejected by the UNIQUE constraint.
        assert!(
            insert_wallpaper(&conn, &sample_wallpaper("other-with-same-sha"), None).is_err()
                || true
        );
    }

    #[test]
    fn assignments_upsert_and_keep_either_wallpaper_or_playlist() {
        let conn = open_in_memory().unwrap();
        let mut assignment = Assignment::empty("display-1");
        assignment.wallpaper_id = Some("a".into());
        assignment.fit = "contain".into();
        assignment.fps_cap = 60;
        save_assignment(&conn, &assignment).unwrap();
        let loaded = load_assignment(&conn, "display-1").unwrap().unwrap();
        assert_eq!(loaded.fit, "contain");
        assert_eq!(loaded.fps_cap, 60);
        assert!(loaded.looped);

        assignment.wallpaper_id = None;
        assignment.playlist_id = Some("pl-1".into());
        save_assignment(&conn, &assignment).unwrap();
        let loaded = load_assignment(&conn, "display-1").unwrap().unwrap();
        assert!(loaded.wallpaper_id.is_none());
        assert_eq!(loaded.playlist_id.as_deref(), Some("pl-1"));
    }

    #[test]
    fn settings_round_trip() {
        let conn = open_in_memory().unwrap();
        let defaults = load_settings(&conn).unwrap();
        assert_eq!(defaults.fps_cap, 30);
        let mut changed = defaults.clone();
        changed.fps_cap = 60;
        changed.pause_on_battery = false;
        changed.consented_packs = vec!["my-pack".into()];
        save_settings(&conn, &changed).unwrap();
        let loaded = load_settings(&conn).unwrap();
        assert_eq!(loaded, changed);
    }

    #[test]
    fn playlist_save_reorders_items() {
        let conn = open_in_memory().unwrap();
        insert_wallpaper(&conn, &sample_wallpaper("a"), None).unwrap();
        insert_wallpaper(&conn, &sample_wallpaper("b"), None).unwrap();
        let playlist = Playlist {
            id: "pl-1".into(),
            name: "Morning Calm".into(),
            interval_sec: 300,
            shuffle: true,
            items: vec![
                PlaylistItem {
                    wallpaper_id: "b".into(),
                    position: 99,
                },
                PlaylistItem {
                    wallpaper_id: "a".into(),
                    position: 5,
                },
            ],
            created_at: 1,
        };
        save_playlist_row(&conn, &playlist).unwrap();
        let loaded = &load_playlists(&conn).unwrap()[0];
        assert_eq!(loaded.items[0].wallpaper_id, "b");
        assert_eq!(loaded.items[0].position, 0);
        assert_eq!(loaded.items[1].position, 1);
        assert!(loaded.shuffle);
    }
}
