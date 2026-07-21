//! Centralized path management. All filesystem paths flow through this module.

use std::path::{Path, PathBuf};

use crate::error::ProjectError;

/// Singleton source of truth for every path the application touches.
/// No other module may hard-code a path string.
pub struct PathManager {
    data_dir: PathBuf,
}

impl PathManager {
    /// Creates the PathManager and ensures the data directory tree exists.
    /// Also performs a write test to catch permission problems early.
    pub fn new() -> Result<Self, ProjectError> {
        let data_dir = Self::compute_data_dir();
        Self::init_with_dir(data_dir)
    }

    /// Creates a PathManager rooted at a specific directory.
    /// Intended for testing only.
    #[doc(hidden)]
    pub fn with_data_dir(data_dir: PathBuf) -> Result<Self, ProjectError> {
        Self::init_with_dir(data_dir)
    }

    fn init_with_dir(data_dir: PathBuf) -> Result<Self, ProjectError> {
        std::fs::create_dir_all(&data_dir).map_err(|e| {
            ProjectError::Io(std::io::Error::new(
                e.kind(),
                format!("无法创建数据目录 {}: {}", data_dir.display(), e),
            ))
        })?;

        std::fs::create_dir_all(data_dir.join("backup")).map_err(|e| {
            ProjectError::Io(std::io::Error::new(
                e.kind(),
                format!("无法创建备份目录: {}", e),
            ))
        })?;

        std::fs::create_dir_all(data_dir.join("state")).map_err(|e| {
            ProjectError::Io(std::io::Error::new(
                e.kind(),
                format!("无法创建状态目录: {}", e),
            ))
        })?;

        // Write test: verify the directory is actually writable
        let test_file = data_dir.join(".write_test");
        std::fs::write(&test_file, b"ok").map_err(|e| {
            ProjectError::Io(std::io::Error::new(
                e.kind(),
                format!("数据目录不可写 {}: {}", data_dir.display(), e),
            ))
        })?;
        let _ = std::fs::remove_file(&test_file);

        // Clean up stale temp files from previous crashes
        Self::cleanup_tmp_files(&data_dir)?;

        Ok(Self { data_dir })
    }

    // --- directories ---

    /// Returns the root data directory.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Directory for backups (original / working / pre_update).
    pub fn backup_dir(&self) -> PathBuf {
        self.data_dir.join("backup")
    }

    /// Directory for runtime state files.
    pub fn state_dir(&self) -> PathBuf {
        self.data_dir.join("state")
    }

    // --- config ---

    /// Path to the application config file.
    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }

    // --- backups ---

    /// Original Clash config backup (created once, never overwritten).
    pub fn original_backup(&self) -> PathBuf {
        self.backup_dir().join("original.backup")
    }

    /// Metadata for the original backup.
    pub fn original_meta(&self) -> PathBuf {
        self.backup_dir().join("original.meta.json")
    }

    /// Working baseline backup (updated after each successful push).
    pub fn working_backup(&self) -> PathBuf {
        self.backup_dir().join("working.backup")
    }

    /// Metadata for the working backup.
    pub fn working_meta(&self) -> PathBuf {
        self.backup_dir().join("working.meta.json")
    }

    /// Pre-update snapshot (taken before each push).
    pub fn pre_update_backup(&self) -> PathBuf {
        self.backup_dir().join("pre_update.backup")
    }

    /// Metadata for the pre-update snapshot.
    pub fn pre_update_meta(&self) -> PathBuf {
        self.backup_dir().join("pre_update.meta.json")
    }

    // --- state ---

    /// Runtime state file indicating the process is alive.
    pub fn running_state(&self) -> PathBuf {
        self.state_dir().join("running.json")
    }

    // --- internals ---

    fn compute_data_dir() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata).join("PerAppProxy")
        } else if let Ok(home) = std::env::var("USERPROFILE") {
            PathBuf::from(home)
                .join("AppData")
                .join("Roaming")
                .join("PerAppProxy")
        } else {
            PathBuf::from(".").join("PerAppProxy_data")
        }
    }

    fn cleanup_tmp_files(data_dir: &Path) -> Result<(), ProjectError> {
        if let Ok(entries) = std::fs::read_dir(data_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "tmp") {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        for sub in &["backup", "state"] {
            let sub_dir = data_dir.join(sub);
            if let Ok(entries) = std::fs::read_dir(&sub_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().is_some_and(|ext| ext == "tmp") {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
        Ok(())
    }
}
