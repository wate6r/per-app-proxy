//! Auto-discovery of Clash for Windows configuration.
//!
//! Reads CFW config from the well-known path and extracts
//! `external-controller` and `secret` values via simple text
//! parsing. No YAML dependency needed.

/// Discovered CFW settings.
pub struct CfwSettings {
    pub api_url: String,
    pub secret: Option<String>,
}

/// Tries to discover Clash for Windows configuration.
///
/// Reads `%USERPROFILE%\.config\clash\config.yaml` and extracts
/// the `external-controller` host:port and optional `secret`.
/// Returns `None` if the file is not found or unreadable.
pub fn discover_cfw() -> Option<CfwSettings> {
    let home = std::env::var("USERPROFILE").ok()?;
    let cfg_path = std::path::PathBuf::from(home)
        .join(".config")
        .join("clash")
        .join("config.yaml");

    let content = std::fs::read_to_string(&cfg_path).ok()?;

    let controller = extract_value(&content, "external-controller:")?;
    let secret = extract_value(&content, "secret:");

    let api_url = if controller.starts_with("http") {
        controller
    } else {
        format!("http://{}", controller)
    };

    Some(CfwSettings { api_url, secret })
}

/// Extracts a YAML value for a given key from plain text.
/// Returns the trimmed value after the key, or None.
fn extract_value(content: &str, key: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(value) = trimmed.strip_prefix(key) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}
