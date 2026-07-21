//! Startup bootstrap: crash recovery and initial configuration backup.
//!
//! This module contains logic moved from `main.rs` cmd_default.

use crate::config::AppConfig;
use crate::error::ProjectError;
use crate::http_client::HttpClient;
use crate::restore::{CrashStatus, RecoveryPolicy, RestoreManager};

/// Runs startup procedures: crash recovery and initial backup.
///
/// 1. Check if the previous run crashed. If so, attempt recovery.
/// 2. If no original backup exists, create one from the current Clash config.
pub fn run_startup(config: &AppConfig, rm: &RestoreManager) -> Result<(), ProjectError> {
    // Crash recovery
    match rm.check_previous_crash()? {
        CrashStatus::Crashed { has_pre_update } => {
            eprintln!("Detected previous abnormal exit");
            if has_pre_update {
                let client = make_client(config);
                let recovery =
                    rm.determine_recovery_config(RecoveryPolicy::PreUpdateThenOriginal)?;
                if let Some(cfg) = recovery {
                    eprintln!("Auto-recovering configuration...");
                    client.apply_config(&cfg)?;
                    eprintln!("Configuration auto-recovered");
                }
            }
            rm.clear_pre_update()?;
        }
        CrashStatus::Normal => {}
    }

    // Initial backup
    if !rm.has_original() {
        let client = make_client(config);
        let current = client.fetch_config().map_err(|e| {
            eprintln!(
                "Warning: cannot fetch Clash config ({}), skipping backup",
                e
            );
            e
        })?;
        rm.backup_original(&current, &config.clash_api_url)?;
        rm.backup_working(&current, &config.clash_api_url)?;
        eprintln!(
            "Original config backed up to {}",
            rm.paths().original_backup().display()
        );
    }

    Ok(())
}

fn make_client(config: &AppConfig) -> HttpClient {
    HttpClient::new(&config.clash_api_url, config.clash_api_secret.as_deref())
}
