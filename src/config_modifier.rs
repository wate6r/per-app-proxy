//! Config modifier for Clash JSON configuration.
//!
//! Parses and modifies the `rules` field using `serde_json::Value`.
//! Never uses string replacement.

use crate::error::ProjectError;

/// Modifies a Clash configuration JSON by replacing its `rules` field.
pub struct ConfigModifier;

impl ConfigModifier {
    /// Creates a new ConfigModifier.
    pub fn new() -> Self {
        Self
    }

    /// Replaces the `rules` field in a Clash config JSON string.
    ///
    /// Returns the modified JSON as a pretty-printed string.
    /// All other fields (`port`, `mode`, `proxies`, etc.) are preserved.
    pub fn set_rules(raw_config: &str, new_rules: &[String]) -> Result<String, ProjectError> {
        let mut config: serde_json::Value = serde_json::from_str(raw_config).map_err(|e| {
            ProjectError::InvalidData(format!("Clash config is not valid JSON: {}", e))
        })?;

        let rules_json: Vec<serde_json::Value> = new_rules
            .iter()
            .map(|r| serde_json::Value::String(r.clone()))
            .collect();

        config["rules"] = serde_json::Value::Array(rules_json);

        serde_json::to_string_pretty(&config).map_err(|e| {
            ProjectError::InvalidData(format!("Failed to serialize modified config: {}", e))
        })
    }

    /// Extracts the `rules` array from a Clash config JSON string.
    /// Returns the rules as strings.
    pub fn get_rules(raw_config: &str) -> Result<Vec<String>, ProjectError> {
        let config: serde_json::Value = serde_json::from_str(raw_config).map_err(|e| {
            ProjectError::InvalidData(format!("Clash config is not valid JSON: {}", e))
        })?;

        let rules = config
            .get("rules")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        Ok(rules)
    }
}

impl Default for ConfigModifier {
    fn default() -> Self {
        Self::new()
    }
}
