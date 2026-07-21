//! ConfigApplier: sole entry point for modifying Clash configuration.
//!
//! Orchestrates the full flow:
//!   fetch -> backup -> build rules -> modify config -> apply -> verify -> commit
//!
//! No other module may push configuration to Clash directly.

use crate::config_modifier::ConfigModifier;
use crate::error::ProjectError;
use crate::http_client::HttpClient;
use crate::restore::RestoreManager;
use crate::rule_builder::RuleBuilder;

/// Central orchestrator for Clash configuration changes.
///
/// Wraps `HttpClient` for API calls and `RestoreManager` for backups.
pub struct ConfigApplier<'a> {
    client: &'a HttpClient,
    restore: &'a RestoreManager,
    api_url: &'a str,
}

impl<'a> ConfigApplier<'a> {
    /// Creates a new ConfigApplier.
    pub fn new(client: &'a HttpClient, restore: &'a RestoreManager, api_url: &'a str) -> Self {
        Self {
            client,
            restore,
            api_url,
        }
    }

    /// Updates the proxy rules for the given set of executables.
    ///
    /// Full flow:
    /// 1. Fetch current config from Clash.
    /// 2. Backup as `pre_update` (for crash recovery).
    /// 3. Extract current rules, merge with new proxy exes.
    /// 4. Build new config JSON with merged rules.
    /// 5. Safety check: reject if rules count drops suspiciously.
    /// 6. Push to Clash (validate -> PUT -> GET -> verify).
    /// 7. On success: update `working` backup, clear `pre_update`.
    /// 8. On failure: keep `pre_update` for recovery, return error.
    pub fn update_proxy_rules(&self, proxy_exes: &[String]) -> Result<(), ProjectError> {
        // 1. Fetch current
        let current = self.client.fetch_config()?;

        // 2. Backup pre_update
        self.restore.backup_pre_update(&current, self.api_url)?;

        // 3. Extract + merge rules
        let current_rules = ConfigModifier::get_rules(&current)?;
        let new_rules = RuleBuilder::merge_rules(&current_rules, proxy_exes);

        // 4. Build new config
        let new_config = ConfigModifier::set_rules(&current, &new_rules)?;

        // 5. Safety: reject suspicious rule count drops
        let old_count = current_rules.len();
        let new_count = new_rules.len();
        if old_count > 100 && new_count < old_count / 2 {
            return Err(ProjectError::Config(format!(
                "Config safety: refusing to apply. Rules would drop from {} to {}.",
                old_count, new_count
            )));
        }

        // 6. Apply
        let result = self.client.apply_config(&new_config);

        match result {
            Ok(()) => {
                // 7. Success: update working, clear pre_update
                self.restore.backup_working(&new_config, self.api_url)?;
                self.restore.clear_pre_update()?;
                Ok(())
            }
            Err(e) => {
                // 8. Failure: keep pre_update for recovery
                Err(e)
            }
        }
    }
}
