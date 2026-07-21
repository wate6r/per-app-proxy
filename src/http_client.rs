//! HTTP client for interacting with the Clash Meta External Controller.
//! Currently synchronous (ureq). May become async in a future milestone.

use crate::error::ProjectError;

/// Synchronous HTTP client for Clash Meta REST API.
///
/// Handles fetching and applying configurations to a running Clash instance.
pub struct HttpClient {
    base_url: String,
    secret: Option<String>,
    agent: ureq::Agent,
}

impl HttpClient {
    /// Creates a new `HttpClient`.
    ///
    /// `base_url` must include scheme and port, e.g. `"http://127.0.0.1:9090"`.
    pub fn new(base_url: &str, secret: Option<&str>) -> Self {
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(std::time::Duration::from_secs(5)))
                .build(),
        );

        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            secret: secret.map(|s| s.to_string()),
            agent,
        }
    }

    /// Fetches the current Clash configuration as a raw JSON string.
    ///
    /// Returns the response body on success, or `ProjectError::Network`
    /// if the API is unreachable or returns a non-200 status.
    pub fn fetch_config(&self) -> Result<String, ProjectError> {
        let url = format!("{}/configs", self.base_url);
        let mut req = self.agent.get(&url);

        if let Some(ref secret) = self.secret {
            req = req.header("Authorization", &format!("Bearer {}", secret));
        }

        let mut resp = req.call().map_err(|e| {
            ProjectError::Network(format!("Cannot connect to Clash API ({}): {}", url, e))
        })?;

        let status = resp.status();
        let body = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| ProjectError::Network(format!("Failed to read Clash response: {}", e)))?;

        if status != 200 {
            return Err(ProjectError::Network(format!(
                "Clash API returned error status {}: {}",
                status,
                body.chars().take(200).collect::<String>()
            )));
        }

        Ok(body)
    }

    /// Applies a configuration to Clash.
    ///
    /// Steps:
    /// 1. Validate the new config is valid JSON.
    /// 2. `PUT /configs` with the new configuration.
    /// 3. `GET /configs` to verify Clash accepted the change.
    ///
    /// Configuration values are compared as `serde_json::Value` trees --
    /// whitespace or key-ordering differences are tolerated.
    pub fn apply_config(&self, new_config: &str) -> Result<(), ProjectError> {
        let new_value = self.parse_json(new_config)?;

        // Step 1: push
        let url = format!("{}/configs", self.base_url);
        let mut req = self
            .agent
            .put(&url)
            .header("Content-Type", "application/json");

        if let Some(ref secret) = self.secret {
            req = req.header("Authorization", &format!("Bearer {}", secret));
        }

        let mut resp = req
            .send(new_config.as_bytes())
            .map_err(|e| ProjectError::Network(format!("Failed to push config to Clash: {}", e)))?;

        let status = resp.status();
        if status != 200 && status != 204 {
            let body = resp.body_mut().read_to_string().unwrap_or_default();
            return Err(ProjectError::Network(format!(
                "Clash rejected config (HTTP {}): {}",
                status,
                body.chars().take(200).collect::<String>()
            )));
        }

        // Step 2: verify by fetching the config back and comparing as JSON
        let actual_body = self.fetch_config()?;
        let actual_value = self.parse_json(&actual_body)?;

        if new_value != actual_value {
            return Err(ProjectError::Config(
                "Per-process routing requires a Mihomo-compatible Clash core.".to_string(),
            ));
        }

        Ok(())
    }

    /// Verifies connectivity to the Clash External Controller.
    ///
    /// Does not modify any configuration. Simply confirms the API is reachable.
    pub fn verify_connectivity(&self) -> Result<(), ProjectError> {
        let url = format!("{}/version", self.base_url);
        let mut req = self.agent.get(&url);
        if let Some(ref secret) = self.secret {
            req = req.header("Authorization", &format!("Bearer {}", secret));
        }
        req.call().map_err(|e| {
            ProjectError::Network(format!(
                "Cannot reach Clash External Controller ({}): {}",
                url, e
            ))
        })?;
        Ok(())
    }

    /// Parses a string into `serde_json::Value`, returning `InvalidData` on failure.
    fn parse_json(&self, body: &str) -> Result<serde_json::Value, ProjectError> {
        serde_json::from_str::<serde_json::Value>(body)
            .map_err(|e| ProjectError::InvalidData(format!("Config is not valid JSON: {}", e)))
    }
}
