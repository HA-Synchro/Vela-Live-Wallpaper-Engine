//! Library integration tests: import, dedup, archive safety, export and
//! re-import, missing files and removal. Use temporary data folders only.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use vela_lib::core::library;
use vela_lib::db;
use vela_lib::paths::VelaPaths;

fn sample_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("samples")
        .join(name)
}

fn test_paths(dir: &TempDir) -> VelaPaths {
    let paths = VelaPaths::at(dir.path().join("data"));
    paths.ensure().unwrap();
    paths
}

fn tiny_png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&2u32.to_be_bytes());
    bytes.extend_from_slice(&2u32.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes.extend_from_slice(&[0, 0, 0, 0]); // CRC placeholder
    bytes.extend_from_slice(&[0, 0, 0, 0]); // IDAT length 0
    bytes.extend_from_slice(b"IDAT");
    bytes.extend_from_slice(&[0, 0, 0, 0]); // CRC placeholder
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes.extend_from_slice(b"IEND");
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes
}

#[test]
fn import_pack_folder_stores_properties_and_dedupes() {
    let dir = TempDir::new().unwrap();
    let paths = test_paths(&dir);
    let conn = db::open(&paths.db_file()).unwrap();

    let first =
        library::import_pack_dir(&conn, &paths, &sample_dir("aurora-drift"), true, None).unwrap();
    assert!(!first.duplicate);
    assert_eq!(first.wallpaper.id, "aurora-drift");
    assert_eq!(first.wallpaper.kind, "web");
    assert!(first.wallpaper.bundled);
    assert!(!first.wallpaper.missing);
    assert!(!first.wallpaper.properties.is_empty());
    assert_eq!(
        first.wallpaper.properties.len(),
        first.wallpaper.values.len()
    );
    assert!(paths
        .wallpaper_dir("aurora-drift")
        .join("index.html")
        .is_file());

    // Import the same folder again: duplicate, no second row.
    let second =
        library::import_pack_dir(&conn, &paths, &sample_dir("aurora-drift"), true, None).unwrap();
    assert!(second.duplicate);
    assert_eq!(db::load_wallpapers(&conn).unwrap().len(), 1);
}

#[test]
fn seed_samples_copies_every_bundled_pack() {
    let dir = TempDir::new().unwrap();
    let paths = test_paths(&dir);
    let conn = db::open(&paths.db_file()).unwrap();
    let samples_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("samples");
    let count = library::seed_samples(&conn, &paths, &samples_root).unwrap();
    assert_eq!(count, 8);
    let all = db::load_wallpapers(&conn).unwrap();
    assert_eq!(all.len(), 8);
    assert!(all
        .iter()
        .all(|wallpaper| wallpaper.bundled && wallpaper.kind == "web"));
    // Running again adds nothing.
    assert_eq!(
        library::seed_samples(&conn, &paths, &samples_root).unwrap(),
        0
    );
    assert_eq!(db::load_wallpapers(&conn).unwrap().len(), 8);
}

#[test]
fn export_then_reimport_keeps_the_manifest_and_flags_duplicates() {
    let dir_a = TempDir::new().unwrap();
    let paths_a = test_paths(&dir_a);
    let conn_a = db::open(&paths_a.db_file()).unwrap();
    let imported =
        library::import_pack_dir(&conn_a, &paths_a, &sample_dir("slow-orbit"), false, None)
            .unwrap();

    let export_target = dir_a.path().join("slow-orbit.vela");
    let written =
        library::export_pack(&conn_a, &paths_a, &imported.wallpaper.id, &export_target).unwrap();
    assert!(Path::new(&written).is_file());

    let dir_b = TempDir::new().unwrap();
    let paths_b = test_paths(&dir_b);
    let conn_b = db::open(&paths_b.db_file()).unwrap();
    let result = library::import_paths(&conn_b, &paths_b, std::slice::from_ref(&written));
    assert!(result.errors.is_empty(), "errors: {:?}", result.errors);
    assert_eq!(result.imported.len(), 1);
    let again = &result.imported[0];
    assert!(!again.duplicate);
    assert_eq!(again.wallpaper.title, imported.wallpaper.title);
    assert_eq!(
        again.wallpaper.properties.len(),
        imported.wallpaper.properties.len()
    );
    assert_eq!(again.wallpaper.values, imported.wallpaper.values);
    assert_eq!(again.wallpaper.license.as_deref(), Some("CC0-1.0"));

    // Import the same archive again: duplicate detected.
    let duplicate = library::import_paths(&conn_b, &paths_b, &[written]);
    assert!(duplicate.errors.is_empty());
    assert!(duplicate.imported[0].duplicate);
}

#[test]
fn zip_with_traversal_entry_is_rejected_before_any_write() {
    let dir = TempDir::new().unwrap();
    let paths = test_paths(&dir);
    let conn = db::open(&paths.db_file()).unwrap();

    let archive_path = dir.path().join("evil.zip");
    {
        let file = fs::File::create(&archive_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::FileOptions::default();
        writer.start_file("../escape.html", options).unwrap();
        writer.write_all(b"<script>alert(1)</script>").unwrap();
        writer.start_file("vela.json", options).unwrap();
        writer
            .write_all(
                br#"{"schema":1,"id":"evil","title":"Evil","type":"web","entry":"escape.html"}"#,
            )
            .unwrap();
        writer.finish().unwrap();
    }

    let result =
        library::import_paths(&conn, &paths, &[archive_path.to_string_lossy().to_string()]);
    assert!(result.imported.is_empty());
    assert_eq!(result.errors.len(), 1);
    assert_eq!(result.errors[0].code, "UNSAFE_ARCHIVE");
    assert!(!dir.path().join("escape.html").exists());
    assert!(db::load_wallpapers(&conn).unwrap().is_empty());
}

#[test]
fn media_png_import_dedupes_and_tracks_missing_state() {
    let dir = TempDir::new().unwrap();
    let paths = test_paths(&dir);
    let conn = db::open(&paths.db_file()).unwrap();

    let source = dir.path().join("Calm Lake.png");
    fs::write(&source, tiny_png()).unwrap();
    let result = library::import_paths(&conn, &paths, &[source.to_string_lossy().to_string()]);
    assert!(result.errors.is_empty(), "errors: {:?}", result.errors);
    let imported = &result.imported[0];
    assert!(!imported.duplicate);
    assert_eq!(imported.wallpaper.kind, "image");
    assert_eq!(imported.wallpaper.title, "Calm Lake");
    assert_eq!(imported.wallpaper.width, Some(2));
    assert_eq!(imported.wallpaper.height, Some(2));
    let id = imported.wallpaper.id.clone();

    // Same bytes from another path: duplicate.
    let copy = dir.path().join("calm-lake-copy.png");
    fs::write(&copy, tiny_png()).unwrap();
    let again = library::import_paths(&conn, &paths, &[copy.to_string_lossy().to_string()]);
    assert!(again.imported[0].duplicate);
    assert_eq!(db::load_wallpapers(&conn).unwrap().len(), 1);

    // Delete the stored file: refresh marks it missing.
    fs::remove_file(paths.wallpaper_dir(&id).join("Calm Lake.png")).unwrap();
    let changed = library::refresh_missing(&conn, &paths).unwrap();
    assert_eq!(changed, vec![id.clone()]);
    assert!(db::load_wallpaper(&conn, &id).unwrap().unwrap().missing);

    // Locate re-links a new copy.
    let found = library::locate_wallpaper(&conn, &paths, &id, &copy.to_string_lossy()).unwrap();
    assert!(!found.missing);
    assert!(paths
        .wallpaper_dir(&id)
        .join("calm-lake-copy.png")
        .is_file());
}

#[test]
fn unsupported_and_broken_files_give_clear_errors() {
    let dir = TempDir::new().unwrap();
    let paths = test_paths(&dir);
    let conn = db::open(&paths.db_file()).unwrap();

    let text = dir.path().join("notes.txt");
    fs::write(&text, b"hello").unwrap();
    let exe = dir.path().join("clip.mkv");
    fs::write(&exe, b"not supported").unwrap();
    let fake_png = dir.path().join("broken.png");
    fs::write(&fake_png, b"not a png").unwrap();
    let folder = dir.path().join("empty-folder");
    fs::create_dir_all(&folder).unwrap();

    let result = library::import_paths(
        &conn,
        &paths,
        &[
            text.to_string_lossy().to_string(),
            exe.to_string_lossy().to_string(),
            fake_png.to_string_lossy().to_string(),
            folder.to_string_lossy().to_string(),
            dir.path()
                .join("does-not-exist.mp4")
                .to_string_lossy()
                .to_string(),
        ],
    );
    assert!(result.imported.is_empty());
    assert_eq!(result.errors.len(), 5);
    let codes: Vec<&str> = result
        .errors
        .iter()
        .map(|error| error.code.as_str())
        .collect();
    assert!(codes.contains(&"UNSUPPORTED_FILE"));
    assert!(codes.contains(&"INVALID_MANIFEST"));
    assert!(codes.contains(&"FILE_NOT_FOUND"));
    assert!(db::load_wallpapers(&conn).unwrap().is_empty());
}

#[test]
fn remove_wallpaper_clears_assignments_and_deletes_files_on_request() {
    let dir = TempDir::new().unwrap();
    let paths = test_paths(&dir);
    let conn = db::open(&paths.db_file()).unwrap();
    library::import_pack_dir(&conn, &paths, &sample_dir("deep-forest"), true, None).unwrap();

    let mut assignment = vela_lib::models::Assignment::empty("display-1");
    assignment.wallpaper_id = Some("deep-forest".to_string());
    db::save_assignment(&conn, &assignment).unwrap();

    let affected = library::remove_wallpaper(&conn, &paths, "deep-forest", true).unwrap();
    assert_eq!(affected, vec!["display-1".to_string()]);
    assert!(db::load_wallpaper(&conn, "deep-forest").unwrap().is_none());
    let loaded = db::load_assignment(&conn, "display-1").unwrap().unwrap();
    assert!(loaded.wallpaper_id.is_none());
    assert!(!paths.wallpaper_dir("deep-forest").exists());
    assert!(library::remove_wallpaper(&conn, &paths, "deep-forest", false).is_err());
}
