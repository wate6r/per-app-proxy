//! Application configuration management.

use serde::{Deserialize, Serialize};

use crate::atomic::atomic_write;
use crate::error::ProjectError;
use crate::path_manager::PathManager;

/// Application configuration persisted as JSON.
///
/// The `version` field enables forward-compatible schema evolution.
/// When creating defaults, attempts to auto-discover Clash for Windows
/// settings from the well-known config path.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Schema version (current = 1).
    #[serde(default = "default_version")]
    pub version: u32,
    /// Clash Meta External Controller URL.
    #[serde(default = "default_clash_url")]
    pub clash_api_url: String,
    /// Optional API secret for authentication.
    #[serde(default)]
    pub clash_api_secret: Option<String>,
    /// Log level: "info", "debug", "trace".
    #[serde(default = "default_log_level")]
    pub log_level: String,
    /// Process names that should always use proxy.
    #[serde(default)]
    pub proxy_apps: Vec<String>,
    /// Process names that should always use direct connection.
    #[serde(default)]
    pub direct_apps: Vec<String>,
}

fn default_version() -> u32 {
    1
}
fn default_clash_url() -> String {
    "http://127.0.0.1:9090".to_string()
}
fn default_log_level() -> String {
    "info".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        let (api_url, secret) = if let Some(cfw) = crate::cfw_discovery::discover_cfw() {
            eprintln!("Auto-discovered Clash for Windows at {}", cfw.api_url);
            (cfw.api_url, cfw.secret)
        } else {
            ("http://127.0.0.1:9090".to_string(), None)
        };

        Self {
            version: 1,
            clash_api_url: api_url,
            clash_api_secret: secret,
            log_level: "info".to_string(),
            proxy_apps: Vec::new(),
            direct_apps: Vec::new(),
        }
    }
}

impl AppConfig {
    /// Loads configuration from disk.
    ///
    /// If the file does not exist, returns the default and writes it.
    /// If the file exists but is unreadable, returns an error.
    pub fn load(pm: &PathManager) -> Result<Self, ProjectError> {
        let path = pm.config_path();

        match std::fs::read_to_string(&path) {
            Ok(content) => {
                let config: Self = serde_json::from_str(&content)
                    .map_err(|e| ProjectError::InvalidData(format!("配置文件解析失败: {}", e)))?;
                Ok(config)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let config = Self::default();
                config.save(pm)?;
                Ok(config)
            }
            Err(e) => Err(ProjectError::Io(std::io::Error::new(
                e.kind(),
                format!("读取配置文件失败 {}: {}", path.display(), e),
            ))),
        }
    }

    /// Saves configuration to disk atomically.
    pub fn save(&self, pm: &PathManager) -> Result<(), ProjectError> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| ProjectError::InvalidData(format!("序列化配置失败: {}", e)))?;
        atomic_write(&pm.config_path(), json.as_bytes())
    }
}
