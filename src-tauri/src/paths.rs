//! Where Vela keeps files. One place, easy to override in tests.
//!
//! %LOCALAPPDATA%\Vela\
//!   library.db          SQLite + WAL files
//!   library\<id>\       copied wallpapers and previews
//!   cache\previews\     generated thumbnails
//!   logs\vela.log       rotating log (5 MB x 3)
//!   host\               WebView2 user data

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct VelaPaths {
    pub root: PathBuf,
    pub library: PathBuf,
    pub previews: PathBuf,
    pub logs: PathBuf,
    pub host_data: PathBuf,
}

impl Default for VelaPaths {
    fn default() -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Vela");
        Self::at(base)
    }
}

impl VelaPaths {
    pub fn at(root: PathBuf) -> Self {
        Self {
            library: root.join("library"),
            previews: root.join("cache").join("previews"),
            logs: root.join("logs"),
            host_data: root.join("host"),
            root,
        }
    }

    pub fn db_file(&self) -> PathBuf {
        self.root.join("library.db")
    }

    pub fn log_file(&self) -> PathBuf {
        self.logs.join("vela.log")
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.library)?;
        std::fs::create_dir_all(&self.previews)?;
        std::fs::create_dir_all(&self.logs)?;
        std::fs::create_dir_all(&self.host_data)?;
        Ok(())
    }

    /// Wallpaper folder: %LOCALAPPDATA%\Vela\library\<id>\
    pub fn wallpaper_dir(&self, id: &str) -> PathBuf {
        self.library.join(id)
    }

    /// Display the log path in a short form for messages.
    pub fn library_display(&self) -> String {
        self.library.display().to_string()
    }
}

/// True when `candidate` is inside `root` (both are canonicalized).
pub fn is_inside(root: &Path, candidate: &Path) -> bool {
    match (
        std::fs::canonicalize(root),
        std::fs::canonicalize(candidate),
    ) {
        (Ok(root), Ok(candidate)) => candidate.starts_with(root),
        _ => false,
    }
}
