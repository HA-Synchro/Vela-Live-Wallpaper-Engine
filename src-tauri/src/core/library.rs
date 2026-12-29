//! Library pipeline: validate, copy, hash, preview, store, export.
//! Every pack is treated as untrusted: archives are checked for traversal,
//! symlinks, entry count, depth and size before a single byte is copied.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use walkdir::WalkDir;
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::core::manifest;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::models::{now_ms, ImportErrorInfo, ImportResult, ImportedItem, Wallpaper};
use crate::paths::VelaPaths;

pub const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_EXTRACTED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const MAX_ARCHIVE_ENTRIES: usize = 2000;
pub const MAX_FOLDER_DEPTH: usize = 8;

const MEDIA_EXTENSIONS: &[&str] = &["mp4", "webm", "gif", "webp", "png", "jpg", "jpeg"];
const PACK_EXTENSIONS: &[&str] = &[
    "html", "htm", "css", "js", "mjs", "json", "webp", "png", "jpg", "jpeg", "gif", "svg", "ico",
    "mp4", "webm", "woff2", "woff", "ttf", "otf", "txt", "md",
];
const PACK_EXTRA_NAMES: &[&str] = &[
    "LICENSE",
    "LICENSE.txt",
    "LICENSE.md",
    "CREDITS",
    "CREDITS.txt",
    "README",
    "README.md",
];

fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

pub fn sha256_file(path: &Path) -> ApiResult<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Visible, readable name from a file name: "neon_tide-01.mp4" -> "Neon Tide 01".
pub fn title_from_filename(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    let words: Vec<String> = stem
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase()),
                None => String::new(),
            }
        })
        .collect();
    let title = words.join(" ");
    if title.is_empty() {
        "Untitled".to_string()
    } else if title.chars().count() > 80 {
        title.chars().take(80).collect()
    } else {
        title
    }
}

pub fn slugify(text: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    let trimmed: String = slug.chars().take(40).collect();
    if trimmed.is_empty() {
        "wallpaper".to_string()
    } else {
        trimmed.trim_end_matches('-').to_string()
    }
}

/// File name that is safe on Windows and inside a pack folder.
fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ' | '+' | '(' | ')') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches(|c: char| c == ' ' || c == '.');
    if cleaned.is_empty() {
        "file".to_string()
    } else {
        cleaned.to_string()
    }
}

// ------------------------------------------------------------------- detection

fn is_mp4(header: &[u8]) -> bool {
    header.len() >= 12 && &header[4..8] == b"ftyp"
}

fn is_webm(header: &[u8]) -> bool {
    header.len() >= 4
        && header[0] == 0x1A
        && header[1] == 0x45
        && header[2] == 0xDF
        && header[3] == 0xA3
}

fn is_gif(header: &[u8]) -> bool {
    header.len() >= 6 && (&header[..6] == b"GIF87a" || &header[..6] == b"GIF89a")
}

fn is_png(header: &[u8]) -> bool {
    header.len() >= 8 && header[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
}

fn is_jpg(header: &[u8]) -> bool {
    header.len() >= 3 && header[0] == 0xFF && header[1] == 0xD8 && header[2] == 0xFF
}

fn is_webp(header: &[u8]) -> bool {
    header.len() >= 12 && &header[0..4] == b"RIFF" && &header[8..12] == b"WEBP"
}

fn is_animated_webp(header: &[u8]) -> bool {
    header.windows(4).skip(12).any(|window| window == b"ANIM")
}

/// Check extension and file magic. Returns the wallpaper kind.
pub fn detect_media_kind(path: &Path, header: &[u8]) -> ApiResult<String> {
    let extension = extension_of(path);
    if !MEDIA_EXTENSIONS.contains(&extension.as_str()) {
        return Err(ApiError::new(
            "UNSUPPORTED_FILE",
            format!("Vela cannot import \".{extension}\" files."),
        )
        .detail("Import MP4, WebM, GIF, WebP, PNG or JPG files, or a .vela pack."));
    }
    if extension == "mp4" || extension == "webm" {
        if !(is_mp4(header) || is_webm(header)) {
            return Err(ApiError::new(
                "UNSUPPORTED_FILE",
                "The file contents do not match its extension.",
            )
            .detail("The file may be damaged or renamed."));
        }
        // HEVC in MP4 cannot play in WebView2. Give the documented hint.
        if header.windows(4).any(|w| w == b"hvc1" || w == b"hev1") {
            return Err(
                ApiError::new("UNSUPPORTED_CODEC", "This file uses HEVC video.")
                    .detail("Convert it to H.264 MP4 or use a web pack."),
            );
        }
        return Ok("video".to_string());
    }
    if extension == "gif" {
        if !is_gif(header) {
            return Err(ApiError::new(
                "UNSUPPORTED_FILE",
                "The file contents do not match its extension.",
            ));
        }
        return Ok("gif".to_string());
    }
    if extension == "webp" {
        if !is_webp(header) {
            return Err(ApiError::new(
                "UNSUPPORTED_FILE",
                "The file contents do not match its extension.",
            ));
        }
        return Ok(if is_animated_webp(header) {
            "gif"
        } else {
            "image"
        }
        .to_string());
    }
    if extension == "png" {
        if !is_png(header) {
            return Err(ApiError::new(
                "UNSUPPORTED_FILE",
                "The file contents do not match its extension.",
            ));
        }
        return Ok("image".to_string());
    }
    // jpeg
    if !is_jpg(header) {
        return Err(ApiError::new(
            "UNSUPPORTED_FILE",
            "The file contents do not match its extension.",
        ));
    }
    Ok("image".to_string())
}

/// Best-effort dimensions from the file header. Videos stay unknown.
fn dimensions_of(header: &[u8], kind: &str) -> (Option<i64>, Option<i64>) {
    if is_gif(header) && header.len() >= 10 {
        let width = u16::from_le_bytes([header[6], header[7]]) as i64;
        let height = u16::from_le_bytes([header[8], header[9]]) as i64;
        if width > 0 && height > 0 {
            return (Some(width), Some(height));
        }
    }
    if is_png(header) && header.len() >= 24 {
        let width = u32::from_be_bytes([header[16], header[17], header[18], header[19]]) as i64;
        let height = u32::from_be_bytes([header[20], header[21], header[22], header[23]]) as i64;
        if width > 0 && height > 0 {
            return (Some(width), Some(height));
        }
    }
    if is_webp(header) && kind != "video" && header.len() >= 30 && &header[12..16] == b"VP8X" {
        let width = 1 + (header[24] as i64 | (header[25] as i64) << 8 | (header[26] as i64) << 16);
        let height = 1 + (header[27] as i64 | (header[28] as i64) << 8 | (header[29] as i64) << 16);
        return (Some(width), Some(height));
    }
    (None, None)
}

fn read_header(path: &Path) -> ApiResult<Vec<u8>> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0u8; 64 * 1024];
    let read = file.read(&mut buffer)?;
    buffer.truncate(read);
    Ok(buffer)
}

// --------------------------------------------------------------------- import

pub fn import_paths(conn: &Connection, paths: &VelaPaths, inputs: &[String]) -> ImportResult {
    let mut result = ImportResult::default();
    for input in inputs {
        match import_one(conn, paths, input) {
            Ok(item) => result.imported.push(item),
            Err(error) => result
                .errors
                .push(ImportErrorInfo::from_error(input, &error)),
        }
    }
    result
}

pub fn import_one(conn: &Connection, paths: &VelaPaths, input: &str) -> ApiResult<ImportedItem> {
    let source = PathBuf::from(input);
    if !source.exists() {
        return Err(ApiError::new(
            "FILE_NOT_FOUND",
            format!("{} no longer exists.", source.display()),
        ));
    }
    if source.is_dir() {
        return import_pack_dir(conn, paths, &source, false, None);
    }
    let extension = extension_of(&source);
    match extension.as_str() {
        "zip" | "vela" => import_archive(conn, paths, &source),
        _ => import_media_file(conn, paths, &source, None, None),
    }
}

fn next_unique_id(conn: &Connection, base: &str) -> ApiResult<String> {
    let mut candidate = base.to_string();
    let mut counter = 2;
    while db::load_wallpaper(conn, &candidate)?.is_some() {
        candidate = format!("{base}-{counter}");
        counter += 1;
    }
    Ok(candidate)
}

pub fn import_media_file(
    conn: &Connection,
    paths: &VelaPaths,
    source: &Path,
    preferred_id: Option<&str>,
    title_override: Option<&str>,
) -> ApiResult<ImportedItem> {
    let metadata = fs::metadata(source)?;
    if !metadata.is_file() {
        return Err(ApiError::new("NOT_A_FILE", "That path is not a file."));
    }
    if metadata.len() > MAX_EXTRACTED_BYTES {
        return Err(ApiError::new(
            "FILE_TOO_LARGE",
            "This file is larger than the 2 GB limit.",
        ));
    }

    let header = read_header(source)?;
    let kind = detect_media_kind(source, &header)?;
    let sha = sha256_file(source)?;

    if let Some(existing_id) = db::find_wallpaper_by_sha(conn, &sha)? {
        if let Some(existing) = db::load_wallpaper(conn, &existing_id)? {
            return Ok(ImportedItem {
                wallpaper: existing,
                duplicate: true,
            });
        }
    }

    let file_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .map(safe_file_name)
        .unwrap_or_else(|| "wallpaper.bin".to_string());
    let title = title_override
        .map(str::to_string)
        .unwrap_or_else(|| title_from_filename(&file_name));

    let id = match preferred_id {
        Some(id) => next_unique_id(conn, id)?,
        None => {
            let base = format!("{}-{}", slugify(&title), &sha[..6.min(sha.len())]);
            next_unique_id(conn, &base)?
        }
    };

    let directory = paths.wallpaper_dir(&id);
    fs::create_dir_all(&directory)?;
    let target = directory.join(&file_name);
    fs::copy(source, &target)?;

    let (width, height) = dimensions_of(&header, &kind);
    let now = now_ms();
    let wallpaper = Wallpaper {
        id: id.clone(),
        title,
        kind: kind.clone(),
        dir: format!("library/{id}"),
        entry: Some(file_name.clone()),
        preview: if kind == "video" {
            None
        } else {
            Some(file_name)
        },
        source_sha256: Some(sha),
        width,
        height,
        duration_ms: None,
        license: None,
        author: None,
        favorite: false,
        missing: false,
        tags: Vec::new(),
        bundled: false,
        properties: Vec::new(),
        values: BTreeMap::new(),
        network: Vec::new(),
        created_at: now,
        updated_at: now,
    };
    db::insert_wallpaper(conn, &wallpaper, None)?;
    let saved = db::load_wallpaper(conn, &id)?
        .ok_or_else(|| ApiError::new("DB_ERROR", "The wallpaper was not saved."))?;
    Ok(ImportedItem {
        wallpaper: saved,
        duplicate: false,
    })
}

struct PackTree {
    files: Vec<(String, PathBuf)>,
}

fn scan_pack_tree(root: &Path) -> ApiResult<PackTree> {
    let mut files = Vec::new();
    let mut total_bytes: u64 = 0;
    let mut count = 0usize;

    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.map_err(|error| {
            ApiError::new(
                "INVALID_PACK",
                format!("The pack folder could not be read: {error}"),
            )
        })?;
        if entry.path() == root {
            continue;
        }
        let depth = entry.depth();
        if depth > MAX_FOLDER_DEPTH {
            return Err(ApiError::new(
                "INVALID_PACK",
                format!("The pack is nested deeper than {MAX_FOLDER_DEPTH} folders."),
            ));
        }
        if entry.path_is_symlink() {
            return Err(ApiError::new(
                "UNSAFE_PACK",
                "The pack contains a symbolic link, which is not allowed.",
            ));
        }
        count += 1;
        if count > MAX_ARCHIVE_ENTRIES {
            return Err(ApiError::new(
                "INVALID_PACK",
                format!("The pack has more than {MAX_ARCHIVE_ENTRIES} entries."),
            ));
        }
        let metadata = entry.metadata().map_err(|error| {
            ApiError::new(
                "INVALID_PACK",
                format!("The pack could not be read: {error}"),
            )
        })?;
        if metadata.is_dir() {
            continue;
        }
        if !metadata.is_file() {
            return Err(ApiError::new(
                "UNSAFE_PACK",
                "The pack contains an entry that is not a regular file.",
            ));
        }
        total_bytes = total_bytes.saturating_add(metadata.len());
        if total_bytes > MAX_EXTRACTED_BYTES {
            return Err(ApiError::new(
                "TOO_LARGE",
                "The pack is larger than the 2 GB limit.",
            ));
        }
        let relative = entry
            .path()
            .strip_prefix(root)
            .map_err(|_| ApiError::new("INVALID_PACK", "The pack path is not valid."))?
            .to_string_lossy()
            .replace('\\', "/");
        let file_name = entry.file_name().to_string_lossy().to_string();
        let extension = extension_of(entry.path());
        let allowed_name = PACK_EXTRA_NAMES
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&file_name));
        if !allowed_name && !PACK_EXTENSIONS.contains(&extension.as_str()) {
            return Err(ApiError::new(
                "UNSUPPORTED_FILE",
                format!("The pack contains a file type Vela does not allow: {relative}."),
            ));
        }
        files.push((relative, entry.path().to_path_buf()));
    }

    files.sort_by(|a, b| a.0.cmp(&b.0));
    let _ = total_bytes;
    Ok(PackTree { files })
}

fn copy_tree(files: &[(String, PathBuf)], destination: &Path) -> ApiResult<()> {
    for (relative, source) in files {
        let target = destination.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, &target)?;
    }
    Ok(())
}

/// SHA-256 over the manifest and every file in a stable order.
fn hash_pack(manifest_bytes: &[u8], files: &[(String, PathBuf)]) -> ApiResult<String> {
    let mut hasher = Sha256::new();
    hasher.update(manifest_bytes);
    for (relative, path) in files {
        hasher.update(relative.as_bytes());
        hasher.update([0u8]);
        let mut file = File::open(path)?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn import_pack_dir(
    conn: &Connection,
    paths: &VelaPaths,
    source: &Path,
    bundled: bool,
    preferred_id: Option<&str>,
) -> ApiResult<ImportedItem> {
    let manifest_path = source.join(manifest::MANIFEST_FILE);
    if !manifest_path.is_file() {
        return Err(ApiError::new(
            "INVALID_MANIFEST",
            "This folder has no vela.json, so it is not a Vela pack.",
        ));
    }
    let manifest_bytes = fs::read(&manifest_path)?;
    let manifest_text = String::from_utf8_lossy(&manifest_bytes).to_string();
    let manifest = manifest::parse_manifest(&manifest_text)?;
    if manifest.kind != "web" {
        if manifest.kind == "media" {
            let entry = source.join(&manifest.entry);
            if !entry.is_file() {
                return Err(ApiError::new(
                    "MISSING_ENTRY",
                    format!("The pack entry file \"{}\" is missing.", manifest.entry),
                ));
            }
            return import_media_file(
                conn,
                paths,
                &entry,
                Some(preferred_id.unwrap_or(&manifest.id)),
                Some(&manifest.title),
            );
        }
        return Err(ApiError::new(
            "UNSUPPORTED_PACK_TYPE",
            format!("Pack type \"{}\" is not supported in v1.", manifest.kind),
        ));
    }

    let entry_path = source.join(manifest.entry.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !entry_path.is_file() {
        return Err(ApiError::new(
            "MISSING_ENTRY",
            format!("The pack entry file \"{}\" is missing.", manifest.entry),
        ));
    }

    let tree = scan_pack_tree(source)?;

    let id = preferred_id.unwrap_or(&manifest.id).to_string();
    if let Some(existing) = db::load_wallpaper(conn, &id)? {
        if !existing.missing {
            return Ok(ImportedItem {
                wallpaper: existing,
                duplicate: true,
            });
        }
    }

    let sha = hash_pack(&manifest_bytes, &tree.files)?;
    if let Some(existing_id) = db::find_wallpaper_by_sha(conn, &sha)? {
        if existing_id != id {
            if let Some(existing) = db::load_wallpaper(conn, &existing_id)? {
                return Ok(ImportedItem {
                    wallpaper: existing,
                    duplicate: true,
                });
            }
        }
    }

    let directory = paths.wallpaper_dir(&id);
    if directory.exists() {
        // Replacing a missing pack or completing an interrupted import.
        fs::remove_dir_all(&directory)?;
    }
    fs::create_dir_all(&directory)?;
    copy_tree(&tree.files, &directory)?;

    let preview = manifest
        .preview
        .as_ref()
        .filter(|preview| {
            directory
                .join(preview.replace('/', std::path::MAIN_SEPARATOR_STR))
                .is_file()
        })
        .cloned();
    let values = manifest::default_values(&manifest);
    let now = now_ms();

    // A missing row for the same id is replaced by this fresh copy.
    if db::load_wallpaper(conn, &id)?.is_some() {
        let _ = db::delete_wallpaper_row(conn, &id);
    }

    let wallpaper = Wallpaper {
        id: id.clone(),
        title: manifest.title.clone(),
        kind: "web".to_string(),
        dir: format!("library/{id}"),
        entry: Some(manifest.entry.clone()),
        preview,
        source_sha256: Some(sha),
        width: Some(3840),
        height: Some(2160),
        duration_ms: None,
        license: manifest.license.clone(),
        author: manifest.author.clone(),
        favorite: false,
        missing: false,
        tags: Vec::new(),
        bundled,
        properties: manifest.properties.clone(),
        values: values.clone(),
        network: manifest.permissions.network.clone(),
        created_at: now,
        updated_at: now,
    };
    db::insert_wallpaper(conn, &wallpaper, Some(&manifest_text))?;
    db::replace_property_values(conn, &id, &values)?;
    let mut saved = db::load_wallpaper(conn, &id)?
        .ok_or_else(|| ApiError::new("DB_ERROR", "The pack was not saved."))?;
    saved.values = values;
    Ok(ImportedItem {
        wallpaper: saved,
        duplicate: false,
    })
}

/// Validate a zip entry name. Rejects absolute paths, `..`, drive letters and
/// deeply nested paths.
pub fn check_archive_entry_name(name: &str) -> ApiResult<usize> {
    if name.is_empty() || name.contains('\0') || name.contains(':') {
        return Err(ApiError::new(
            "UNSAFE_ARCHIVE",
            format!("The archive contains an unsafe path: {name}"),
        ));
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Err(ApiError::new(
            "UNSAFE_ARCHIVE",
            format!("The archive contains an absolute path: {name}"),
        ));
    }
    let parts: Vec<&str> = name
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.contains(&"..") {
        return Err(ApiError::new(
            "UNSAFE_ARCHIVE",
            format!("The archive contains a path that escapes the pack: {name}"),
        ));
    }
    if parts.len() > MAX_FOLDER_DEPTH + 1 {
        return Err(ApiError::new(
            "UNSAFE_ARCHIVE",
            format!("The archive has a path nested deeper than {MAX_FOLDER_DEPTH} folders: {name}"),
        ));
    }
    Ok(parts.len())
}

fn import_archive(
    conn: &Connection,
    paths: &VelaPaths,
    archive_path: &Path,
) -> ApiResult<ImportedItem> {
    let metadata = fs::metadata(archive_path)?;
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(ApiError::new(
            "TOO_LARGE",
            "This archive is larger than the 512 MB limit.",
        ));
    }
    let file = File::open(archive_path)?;
    let mut archive = ZipArchive::new(file).map_err(|_| {
        ApiError::new(
            "INVALID_ARCHIVE",
            "This file is not a valid .vela or .zip pack.",
        )
    })?;

    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(ApiError::new(
            "TOO_LARGE",
            format!("The archive has more than {MAX_ARCHIVE_ENTRIES} entries."),
        ));
    }

    // Validate every entry before extracting anything.
    let mut declared_bytes: u64 = 0;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| ApiError::new("INVALID_ARCHIVE", "The archive could not be read."))?;
        let name = entry.name().to_string();
        let _depth = check_archive_entry_name(&name)?;
        if let Some(mode) = entry.unix_mode() {
            let file_type = mode & 0o170000;
            if file_type == 0o120000 {
                return Err(ApiError::new(
                    "UNSAFE_ARCHIVE",
                    format!("The archive contains a symbolic link: {name}"),
                ));
            }
        }
        if entry.is_dir() {
            continue;
        }
        declared_bytes = declared_bytes.saturating_add(entry.size());
        if declared_bytes > MAX_EXTRACTED_BYTES {
            return Err(ApiError::new(
                "TOO_LARGE",
                "The archive unpacks to more than the 2 GB limit.",
            ));
        }
        let file_name = name.rsplit(['/', '\\']).next().unwrap_or("");
        let extension = Path::new(file_name)
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase())
            .unwrap_or_default();
        let allowed_name = PACK_EXTRA_NAMES
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(file_name));
        if !allowed_name && !PACK_EXTENSIONS.contains(&extension.as_str()) {
            return Err(ApiError::new(
                "UNSUPPORTED_FILE",
                format!("The archive contains a file type Vela does not allow: {name}"),
            ));
        }
        if declared_bytes > MAX_EXTRACTED_BYTES {
            return Err(ApiError::new(
                "TOO_LARGE",
                "The archive unpacks to more than the 2 GB limit.",
            ));
        }
    }

    // Extract into a temporary folder inside the cache.
    let temp = paths
        .root
        .join("cache")
        .join(format!("extract-{}", uuid::Uuid::new_v4().simple()));
    fs::create_dir_all(&temp)?;

    let result = (|| -> ApiResult<ImportedItem> {
        let mut written: u64 = 0;
        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|_| ApiError::new("INVALID_ARCHIVE", "The archive could not be read."))?;
            let name = entry.name().to_string();
            if entry.is_dir() {
                continue;
            }
            let relative: PathBuf = name
                .split(['/', '\\'])
                .filter(|part| !part.is_empty() && *part != ".")
                .collect();
            let target = temp.join(&relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut output = File::create(&target)?;
            let mut buffer = [0u8; 64 * 1024];
            loop {
                let read = entry.read(&mut buffer).map_err(|_| {
                    ApiError::new("INVALID_ARCHIVE", "The archive could not be unpacked.")
                })?;
                if read == 0 {
                    break;
                }
                written = written.saturating_add(read as u64);
                if written > MAX_EXTRACTED_BYTES {
                    return Err(ApiError::new(
                        "TOO_LARGE",
                        "The archive unpacks to more than the 2 GB limit.",
                    ));
                }
                output.write_all(&buffer[..read])?;
            }
        }

        // Find the pack root: vela.json at the top, or inside one folder.
        let mut pack_root = temp.clone();
        if !pack_root.join(manifest::MANIFEST_FILE).is_file() {
            let mut subdirs: Vec<PathBuf> = fs::read_dir(&temp)?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect();
            subdirs.sort();
            if subdirs.len() == 1 && subdirs[0].join(manifest::MANIFEST_FILE).is_file() {
                pack_root = subdirs.swap_remove(0);
            } else {
                return Err(ApiError::new(
                    "INVALID_MANIFEST",
                    "The archive has no vela.json, so it is not a Vela pack.",
                ));
            }
        }
        import_pack_dir(conn, paths, &pack_root, false, None)
    })();

    let _ = fs::remove_dir_all(&temp);
    result
}

// --------------------------------------------------------------------- samples

/// First run: copy the bundled sample packs into the library.
pub fn seed_samples(conn: &Connection, paths: &VelaPaths, samples_dir: &Path) -> ApiResult<usize> {
    let mut imported = 0usize;
    if !samples_dir.is_dir() {
        return Ok(0);
    }
    let mut dirs: Vec<PathBuf> = fs::read_dir(samples_dir)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path.join(manifest::MANIFEST_FILE).is_file())
        .collect();
    dirs.sort();
    for dir in dirs {
        if let Ok(item) = import_pack_dir(conn, paths, &dir, true, None) {
            if !item.duplicate {
                imported += 1;
            }
        }
    }
    Ok(imported)
}

// ------------------------------------------------------------- missing files

/// Mark wallpapers whose files vanished. Returns ids that changed.
pub fn refresh_missing(conn: &Connection, paths: &VelaPaths) -> ApiResult<Vec<String>> {
    let mut changed = Vec::new();
    for wallpaper in db::load_wallpapers(conn)? {
        let directory = paths.wallpaper_dir(&wallpaper.id);
        let file_missing = match &wallpaper.entry {
            Some(entry) => !directory
                .join(entry.replace('/', std::path::MAIN_SEPARATOR_STR))
                .is_file(),
            None => true,
        };
        if file_missing != wallpaper.missing {
            db::set_wallpaper_missing(conn, &wallpaper.id, file_missing, now_ms())?;
            changed.push(wallpaper.id);
        }
    }
    Ok(changed)
}

// -------------------------------------------------------------------- remove

pub fn remove_wallpaper(
    conn: &Connection,
    paths: &VelaPaths,
    id: &str,
    delete_files: bool,
) -> ApiResult<Vec<String>> {
    if db::load_wallpaper(conn, id)?.is_none() {
        return Err(ApiError::new("NOT_FOUND", "Wallpaper not found."));
    }
    let affected = db::clear_assignments_for_wallpaper(conn, id)?;
    db::delete_wallpaper_row(conn, id)?;
    if delete_files {
        let directory = paths.wallpaper_dir(id);
        if directory.exists() {
            let _ = fs::remove_dir_all(directory);
        }
    }
    Ok(affected)
}

// -------------------------------------------------------------------- locate

pub fn locate_wallpaper(
    conn: &Connection,
    paths: &VelaPaths,
    id: &str,
    new_path: &str,
) -> ApiResult<Wallpaper> {
    let existing = db::load_wallpaper(conn, id)?
        .ok_or_else(|| ApiError::new("NOT_FOUND", "Wallpaper not found."))?;
    let source = PathBuf::from(new_path);
    if !source.exists() {
        return Err(ApiError::new(
            "FILE_NOT_FOUND",
            "That file no longer exists.",
        ));
    }
    let directory = paths.wallpaper_dir(id);

    if source.is_dir() {
        if existing.kind != "web" {
            return Err(ApiError::new(
                "INVALID_FILE",
                "Choose the media file for this wallpaper, not a folder.",
            ));
        }
        if !source.join(manifest::MANIFEST_FILE).is_file() {
            return Err(ApiError::new(
                "INVALID_MANIFEST",
                "That folder is not a Vela pack. Choose a folder with vela.json.",
            ));
        }
        let manifest_bytes = fs::read(source.join(manifest::MANIFEST_FILE))?;
        let manifest = manifest::parse_manifest(&String::from_utf8_lossy(&manifest_bytes))?;
        let tree = scan_pack_tree(&source)?;
        if directory.exists() {
            fs::remove_dir_all(&directory)?;
        }
        fs::create_dir_all(&directory)?;
        copy_tree(&tree.files, &directory)?;
        let sha = hash_pack(&manifest_bytes, &tree.files)?;
        let now = now_ms();
        // A new hash replaces the old one; clear it first to respect UNIQUE.
        db::set_media_fields(
            conn,
            id,
            &db::MediaFields {
                entry: &manifest.entry,
                preview: manifest.preview.as_deref().filter(|preview| {
                    directory
                        .join(preview.replace('/', std::path::MAIN_SEPARATOR_STR))
                        .is_file()
                }),
                source_sha256: &sha,
                width: existing.width,
                height: existing.height,
                duration_ms: existing.duration_ms,
            },
            now,
        )?;
        let _ = manifest::default_values(&manifest);
        db::set_wallpaper_missing(conn, id, false, now)?;
        return db::load_wallpaper(conn, id)?
            .ok_or_else(|| ApiError::new("DB_ERROR", "Wallpaper not found after locating."));
    }

    if existing.kind == "web" {
        return Err(ApiError::new(
            "INVALID_FILE",
            "Choose the pack folder for this web wallpaper, not a single file.",
        ));
    }

    let header = read_header(&source)?;
    let kind = detect_media_kind(&source, &header)?;
    let sha = sha256_file(&source)?;
    if let Some(other) = db::find_wallpaper_by_sha(conn, &sha)? {
        if other != id {
            return Err(ApiError::new(
                "DUPLICATE",
                "That file is already used by another wallpaper in your library.",
            ));
        }
    }
    let file_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .map(safe_file_name)
        .unwrap_or_else(|| "wallpaper.bin".to_string());
    if directory.exists() {
        fs::remove_dir_all(&directory)?;
    }
    fs::create_dir_all(&directory)?;
    fs::copy(&source, directory.join(&file_name))?;
    let (width, height) = dimensions_of(&header, &kind);
    let now = now_ms();
    db::set_media_fields(
        conn,
        id,
        &db::MediaFields {
            entry: &file_name,
            preview: if kind == "video" {
                None
            } else {
                Some(&file_name)
            },
            source_sha256: &sha,
            width,
            height,
            duration_ms: None,
        },
        now,
    )?;
    db::set_wallpaper_missing(conn, id, false, now)?;
    db::load_wallpaper(conn, id)?
        .ok_or_else(|| ApiError::new("DB_ERROR", "Wallpaper not found after locating."))
}

// -------------------------------------------------------------------- export

fn zip_add_file(zip: &mut ZipWriter<File>, name: &str, bytes: &[u8]) -> ApiResult<()> {
    let options = FileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(name, options).map_err(|error| {
        ApiError::new(
            "EXPORT_FAILED",
            format!("Could not write the pack: {error}"),
        )
    })?;
    zip.write_all(bytes)?;
    Ok(())
}

/// Write a validated .vela ZIP: manifest, assets, preview, LICENSE, CREDITS.
pub fn export_pack(
    conn: &Connection,
    paths: &VelaPaths,
    id: &str,
    dest: &Path,
) -> ApiResult<String> {
    let wallpaper = db::load_wallpaper(conn, id)?
        .ok_or_else(|| ApiError::new("NOT_FOUND", "Wallpaper not found."))?;
    let directory = paths.wallpaper_dir(id);
    if wallpaper.missing || !directory.is_dir() {
        return Err(ApiError::new(
            "MISSING_FILE",
            "The files for this wallpaper are missing, so it cannot be exported.",
        )
        .detail("Use Locate to link the files again."));
    }
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let manifest_json = if wallpaper.kind == "web" {
        let stored = fs::read_to_string(directory.join(manifest::MANIFEST_FILE)).ok();
        stored.unwrap_or_else(|| {
            serde_json::json!({
                "schema": 1,
                "id": wallpaper.id,
                "title": wallpaper.title,
                "type": "web",
                "entry": wallpaper.entry.clone().unwrap_or_else(|| "index.html".to_string()),
                "preview": wallpaper.preview,
                "author": wallpaper.author,
                "license": wallpaper.license,
                "permissions": { "network": wallpaper.network },
                "properties": []
            })
            .to_string()
        })
    } else {
        serde_json::json!({
            "schema": 1,
            "id": wallpaper.id,
            "title": wallpaper.title,
            "type": "media",
            "entry": wallpaper.entry.clone().unwrap_or_default(),
            "preview": wallpaper.preview,
            "author": wallpaper.author,
            "license": wallpaper.license,
            "permissions": { "network": [] }
        })
        .to_string()
    };

    let file = File::create(dest)?;
    let mut zip = ZipWriter::new(file);

    zip_add_file(&mut zip, manifest::MANIFEST_FILE, manifest_json.as_bytes())?;

    let tree = scan_pack_tree(&directory)?;
    let mut has_license = false;
    let mut has_credits = false;
    for (relative, source) in &tree.files {
        let name = relative.rsplit('/').next().unwrap_or(relative);
        if name.eq_ignore_ascii_case(manifest::MANIFEST_FILE) {
            continue;
        }
        if name.eq_ignore_ascii_case("LICENSE") || name.eq_ignore_ascii_case("LICENSE.txt") {
            has_license = true;
        }
        if name.eq_ignore_ascii_case("CREDITS.txt") {
            has_credits = true;
        }
        let bytes = fs::read(source)?;
        zip_add_file(&mut zip, relative, &bytes)?;
    }

    if !has_license {
        let license = format!(
            "License: {}\n\nThis pack was exported from Vela.\n",
            wallpaper
                .license
                .clone()
                .unwrap_or_else(|| "CC0-1.0".to_string())
        );
        zip_add_file(&mut zip, "LICENSE", license.as_bytes())?;
    }
    if !has_credits {
        let credits = format!(
            "Title: {}\nAuthor: {}\nLicense: {}\nExported from Vela.\n",
            wallpaper.title,
            wallpaper
                .author
                .clone()
                .unwrap_or_else(|| "Unknown".to_string()),
            wallpaper
                .license
                .clone()
                .unwrap_or_else(|| "CC0-1.0".to_string())
        );
        zip_add_file(&mut zip, "CREDITS.txt", credits.as_bytes())?;
    }

    zip.finish().map_err(|error| {
        ApiError::new(
            "EXPORT_FAILED",
            format!("Could not write the pack: {error}"),
        )
    })?;
    Ok(dest.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_come_from_file_names() {
        assert_eq!(title_from_filename("neon_tide-01.mp4"), "Neon Tide 01");
        assert_eq!(title_from_filename("Aurora Drift.webm"), "Aurora Drift");
        assert_eq!(title_from_filename("rain.gif"), "Rain");
        assert_eq!(title_from_filename("---.png"), "Untitled");
    }

    #[test]
    fn slugs_are_safe_and_short() {
        assert_eq!(slugify("My Clip (Final).mp4"), "my-clip-final-mp4");
        assert_eq!(slugify("   "), "wallpaper");
        assert!(slugify(&"a".repeat(80)).len() <= 40);
    }

    #[test]
    fn safe_names_remove_reserved_characters() {
        assert_eq!(safe_file_name("clip:1?.mp4"), "clip_1_.mp4");
        assert_eq!(safe_file_name("..\\..\\evil.ts"), "_.._evil.ts");
    }

    #[test]
    fn magic_bytes_drive_media_detection() {
        let png = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        assert_eq!(
            detect_media_kind(Path::new("a.png"), &png).unwrap(),
            "image"
        );
        assert!(detect_media_kind(Path::new("a.jpg"), &png).is_err());
        assert!(detect_media_kind(Path::new("a.exe"), &png).is_err());
        let gif = b"GIF89a\x40\x01\xF0\x00";
        assert_eq!(detect_media_kind(Path::new("a.gif"), gif).unwrap(), "gif");
        let mp4 = b"\x00\x00\x00\x18ftypmp42";
        assert_eq!(detect_media_kind(Path::new("a.mp4"), mp4).unwrap(), "video");
        let hevc = b"\x00\x00\x00\x18ftyphevc\x00\x00\x00\x00hvc1";
        let error = detect_media_kind(Path::new("a.mp4"), hevc).unwrap_err();
        assert_eq!(error.code, "UNSUPPORTED_CODEC");
        let webp_static = b"RIFF\x24\x00\x00\x00WEBPVP8 ";
        assert_eq!(
            detect_media_kind(Path::new("a.webp"), webp_static).unwrap(),
            "image"
        );
        let webp_anim = b"RIFF\x24\x00\x00\x00WEBPVP8X\x00\x00\x00\x00\x00\x00ANIM";
        assert_eq!(
            detect_media_kind(Path::new("a.webp"), webp_anim).unwrap(),
            "gif"
        );
    }

    #[test]
    fn dimensions_are_read_from_gif_and_png_headers() {
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&640u16.to_le_bytes());
        gif.extend_from_slice(&400u16.to_le_bytes());
        assert_eq!(dimensions_of(&gif, "gif"), (Some(640), Some(400)));

        let mut png = vec![0u8; 24];
        png[..8].copy_from_slice(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
        png[16..20].copy_from_slice(&2560u32.to_be_bytes());
        png[20..24].copy_from_slice(&1440u32.to_be_bytes());
        assert_eq!(dimensions_of(&png, "image"), (Some(2560), Some(1440)));
    }

    #[test]
    fn archive_entry_names_are_checked() {
        assert!(check_archive_entry_name("pack/index.html").is_ok());
        assert!(check_archive_entry_name("../evil.js").is_err());
        assert!(check_archive_entry_name("pack/../../evil.js").is_err());
        assert!(check_archive_entry_name("/etc/passwd").is_err());
        assert!(check_archive_entry_name("C:/Windows/win.ini").is_err());
        assert!(check_archive_entry_name("C:\\Windows\\win.ini").is_err());
        assert!(check_archive_entry_name("a/b/c/d/e/f/g/h/i/file.txt").is_err());
        assert!(check_archive_entry_name("pack/\0evil").is_err());
    }
}
