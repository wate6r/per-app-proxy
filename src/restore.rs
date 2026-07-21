//! RestoreManager: fail-safe backup, crash recovery, and configuration restoration.
//!
//! This module is pure file I/O. It does not make HTTP calls.
//! The caller (main.rs / orchestrator) is responsible for fetching and
//! applying configurations via HttpClient.

use serde::{Deserialize, Serialize};

use crate::atomic::atomic_write;
use crate::error::ProjectError;
use crate::path_manager::PathManager;

// ============================================================================
// BackupMetadata
// ============================================================================

/// Unified metadata stored alongside every backup.
///
/// Used by `original.meta.json`, `working.meta.json`,
/// and `pre_update.meta.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupMetadata {
    /// Metadata schema version (current = 1).
    pub version: u32,
    /// ISO 8601 timestamp of when the backup was created.
    pub created_at: String,
    /// SHA-256 hex digest of the backup content.
    pub sha256: String,
    /// URL of the Clash API this backup was fetched from.
    pub source_api: String,
}

impl BackupMetadata {
    /// Creates metadata for the given backup content.
    pub fn new(raw_config: &str, source_api: &str) -> Self {
        Self {
            version: 1,
            created_at: chrono::Utc::now().to_rfc3339(),
            sha256: Self::compute_sha256(raw_config),
            source_api: source_api.to_string(),
        }
    }

    /// Loads metadata from a JSON file.
    fn load(path: &std::path::Path) -> Result<Self, ProjectError> {
        let content = std::fs::read_to_string(path).map_err(|e| {
            ProjectError::InvalidData(format!("读取备份元数据失败 {}: {}", path.display(), e))
        })?;
        serde_json::from_str(&content).map_err(|e| {
            ProjectError::InvalidData(format!("备份元数据损坏 {}: {}", path.display(), e))
        })
    }

    /// Verifies that `raw_config` matches the stored SHA-256 digest.
    pub fn verify(&self, raw_config: &str) -> Result<(), ProjectError> {
        let actual = Self::compute_sha256(raw_config);
        if actual != self.sha256 {
            return Err(ProjectError::InvalidData(format!(
                "备份完整性校验失败: 期望 SHA256={} 实际 SHA256={}",
                self.sha256, actual
            )));
        }
        Ok(())
    }

    /// Computes the SHA-256 hex digest of `data`.
    pub fn compute_sha256(data: &str) -> String {
        use sha2::Digest;
        let mut hasher = sha2::Sha256::new();
        hasher.update(data.as_bytes());
        format!("{:x}", hasher.finalize())
    }
}

// ============================================================================
// RunningState
// ============================================================================

/// Writes to `state/running.json` at startup; removed on clean exit.
///
/// Presence on next launch indicates a previous crash.
#[derive(Debug, Serialize, Deserialize)]
pub struct RunningState {
    /// Process ID of the running instance.
    pub pid: u32,
    /// ISO 8601 timestamp when the process started.
    pub created_at: String,
}

// ============================================================================
// CrashStatus
// ============================================================================

/// Result of crash detection on startup.
#[derive(Debug)]
pub enum CrashStatus {
    /// No `running.json` found — last shutdown was clean.
    Normal,
    /// `running.json` found — last shutdown was abnormal.
    Crashed {
        /// Whether a `pre_update.backup` exists (indicating an
        /// in-progress operation was interrupted).
        has_pre_update: bool,
    },
}

// ============================================================================
// RecoveryPolicy
// ============================================================================

/// Determines which backup to restore when recovering from a crash.
#[derive(Debug, Clone, Copy)]
pub enum RecoveryPolicy {
    /// Try `pre_update` first; fall back to `original`.
    PreUpdateThenOriginal,
    /// Restore `original` only.
    OriginalOnly,
    /// Restore `working` baseline.
    WorkingOnly,
}

// ============================================================================
// RestoreManager
// ============================================================================

/// Manages backup files, crash detection, and recovery.
///
/// All methods are synchronous file I/O. No HTTP calls.
pub struct RestoreManager {
    paths: PathManager,
}

impl RestoreManager {
    /// Creates a new `RestoreManager`.
    pub fn new(paths: PathManager) -> Self {
        Self { paths }
    }

    /// Exposes the [`PathManager`] for callers that need to display paths
    /// (e.g. `--restore` error messages).
    pub fn paths(&self) -> &PathManager {
        &self.paths
    }

    // ========================================================================
    // Backup writers
    // ========================================================================

    /// Saves the original backup.
    ///
    /// Called exactly once on first run. If the file already exists,
    /// returns `Ok` without overwriting.
    pub fn backup_original(&self, raw_config: &str, api_url: &str) -> Result<(), ProjectError> {
        if self.paths.original_backup().exists() {
            return Ok(());
        }
        let meta = BackupMetadata::new(raw_config, api_url);
        let meta_json = serde_json::to_string_pretty(&meta)
            .map_err(|e| ProjectError::InvalidData(e.to_string()))?;

        atomic_write(&self.paths.original_backup(), raw_config.as_bytes())?;
        atomic_write(&self.paths.original_meta(), meta_json.as_bytes())?;
        Ok(())
    }

    /// Saves the working backup (updated after each successful push).
    pub fn backup_working(&self, raw_config: &str, api_url: &str) -> Result<(), ProjectError> {
        let meta = BackupMetadata::new(raw_config, api_url);
        let meta_json = serde_json::to_string_pretty(&meta)
            .map_err(|e| ProjectError::InvalidData(e.to_string()))?;

        atomic_write(&self.paths.working_backup(), raw_config.as_bytes())?;
        atomic_write(&self.paths.working_meta(), meta_json.as_bytes())?;
        Ok(())
    }

    /// Saves the pre-update snapshot (called before each push to Clash).
    pub fn backup_pre_update(&self, raw_config: &str, api_url: &str) -> Result<(), ProjectError> {
        let meta = BackupMetadata::new(raw_config, api_url);
        let meta_json = serde_json::to_string_pretty(&meta)
            .map_err(|e| ProjectError::InvalidData(e.to_string()))?;

        atomic_write(&self.paths.pre_update_backup(), raw_config.as_bytes())?;
        atomic_write(&self.paths.pre_update_meta(), meta_json.as_bytes())?;
        Ok(())
    }

    /// Clears the pre-update backup (called after a successful push).
    pub fn clear_pre_update(&self) -> Result<(), ProjectError> {
        let _ = std::fs::remove_file(self.paths.pre_update_backup());
        let _ = std::fs::remove_file(self.paths.pre_update_meta());
        Ok(())
    }

    // ========================================================================
    // Backup readers (with integrity checks)
    // ========================================================================

    /// Reads the original backup content.
    ///
    /// Verifies integrity against the stored SHA-256 digest.
    /// Returns `InvalidData` if the backup file has been tampered with.
    pub fn read_original(&self) -> Result<String, ProjectError> {
        let content = self.read_file(self.paths.original_backup())?;
        self.verify_integrity(&content, self.paths.original_meta())?;
        Ok(content)
    }

    /// Reads the pre-update backup content, if it exists.
    ///
    /// Returns `None` if no pre-update backup exists.
    /// Verifies integrity against the stored SHA-256 digest.
    pub fn read_pre_update(&self) -> Result<Option<String>, ProjectError> {
        let path = self.paths.pre_update_backup();
        if !path.exists() {
            return Ok(None);
        }
        let content = self.read_file(path)?;
        self.verify_integrity(&content, self.paths.pre_update_meta())?;
        Ok(Some(content))
    }

    /// Reads the working backup content.
    ///
    /// Verifies integrity against the stored SHA-256 digest.
    pub fn read_working(&self) -> Result<String, ProjectError> {
        let content = self.read_file(self.paths.working_backup())?;
        self.verify_integrity(&content, self.paths.working_meta())?;
        Ok(content)
    }

    /// Checks whether an original backup exists.
    pub fn has_original(&self) -> bool {
        self.paths.original_backup().exists()
    }

    // ========================================================================
    // Crash detection
    // ========================================================================

    /// Checks whether the previous run ended abnormally.
    ///
    /// Reads `running.json` and removes it so it is not treated
    /// as a crash again on the next launch.
    pub fn check_previous_crash(&self) -> Result<CrashStatus, ProjectError> {
        let path = self.paths.running_state();
        if !path.exists() {
            return Ok(CrashStatus::Normal);
        }

        let content = std::fs::read_to_string(&path)
            .map_err(|e| ProjectError::InvalidData(format!("读取运行状态失败: {}", e)))?;

        let _state: RunningState = serde_json::from_str(&content).map_err(|_e| {
            // If we can't parse it, treat as crash and clean up
            let _ = std::fs::remove_file(&path);
            ProjectError::InvalidData("运行状态文件损坏".to_string())
        })?;

        let has_pre_update = self.paths.pre_update_backup().exists();

        // Clean up stale running.json
        let _ = std::fs::remove_file(&path);

        Ok(CrashStatus::Crashed { has_pre_update })
    }

    /// Writes `running.json` to indicate the process is alive.
    pub fn mark_running(&self) -> Result<(), ProjectError> {
        let state = RunningState {
            pid: std::process::id(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let json = serde_json::to_string_pretty(&state)
            .map_err(|e| ProjectError::InvalidData(e.to_string()))?;
        atomic_write(&self.paths.running_state(), json.as_bytes())
    }

    /// Removes `running.json` on clean exit.
    pub fn mark_stopped(&self) -> Result<(), ProjectError> {
        let path = self.paths.running_state();
        if path.exists() {
            std::fs::remove_file(&path).map_err(ProjectError::Io)?;
        }
        Ok(())
    }

    // ========================================================================
    // Recovery
    // ========================================================================

    /// Determines which configuration to restore based on the given policy.
    ///
    /// Returns `Ok(None)` if no suitable backup is available.
    pub fn determine_recovery_config(
        &self,
        policy: RecoveryPolicy,
    ) -> Result<Option<String>, ProjectError> {
        match policy {
            RecoveryPolicy::PreUpdateThenOriginal => {
                if let Some(pre) = self.read_pre_update()? {
                    return Ok(Some(pre));
                }
                if self.has_original() {
                    return Ok(Some(self.read_original()?));
                }
                Ok(None)
            }
            RecoveryPolicy::OriginalOnly => {
                if self.has_original() {
                    Ok(Some(self.read_original()?))
                } else {
                    Ok(None)
                }
            }
            RecoveryPolicy::WorkingOnly => {
                let path = self.paths.working_backup();
                if path.exists() {
                    Ok(Some(self.read_working()?))
                } else {
                    Ok(None)
                }
            }
        }
    }

    // ========================================================================
    // Internal helpers
    // ========================================================================

    /// Reads a file to string with a descriptive error.
    fn read_file(&self, path: std::path::PathBuf) -> Result<String, ProjectError> {
        std::fs::read_to_string(&path).map_err(|e| {
            ProjectError::InvalidData(format!("读取备份失败 {}: {}", path.display(), e))
        })
    }

    /// Verifies backup integrity by comparing its content hash
    /// against the stored metadata.
    fn verify_integrity(
        &self,
        content: &str,
        meta_path: std::path::PathBuf,
    ) -> Result<(), ProjectError> {
        if !meta_path.exists() {
            return Err(ProjectError::InvalidData(format!(
                "备份元数据缺失: {}",
                meta_path.display()
            )));
        }
        let meta = BackupMetadata::load(&meta_path)?;
        meta.verify(content)
    }
}
