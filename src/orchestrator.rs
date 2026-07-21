//! Main orchestration loop.
//!
//! Wires together ProcessMonitor, Classifier, RuleBuilder,
//! ConfigModifier, and ConfigApplier into a polling loop.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::app_db::RoutingDecision;
use crate::classifier::Classifier;
use crate::config::AppConfig;
use crate::config_applier::ConfigApplier;
use crate::error::ProjectError;
use crate::http_client::HttpClient;
use crate::process_monitor::ProcessMonitor;
use crate::restore::RestoreManager;

/// Shutdown flag set by the Ctrl+C console handler.
pub static SHUTDOWN_FLAG: AtomicBool = AtomicBool::new(false);

/// Registers a Windows console control handler.
/// The handler sets `SHUTDOWN_FLAG` on Ctrl+C.
pub fn init_shutdown_handler() {
    unsafe {
        let result = windows::Win32::System::Console::SetConsoleCtrlHandler(
            Some(console_ctrl_handler),
            true,
        );
        if result.is_err() {
            eprintln!("Warning: Ctrl+C handler registration failed");
        }
    }
}

unsafe extern "system" fn console_ctrl_handler(
    _ctrl_type: u32,
) -> windows::Win32::Foundation::BOOL {
    SHUTDOWN_FLAG.store(true, Ordering::Relaxed);
    windows::Win32::Foundation::TRUE
}

/// Runs the main polling loop.
///
/// Every 2 seconds while shutdown flag is not set:
/// 1. Snapshot processes.
/// 2. Classify each process.
/// 3. Collect executables that need proxy.
/// 4. If the set changed, push new rules to Clash.
///
/// Returns Ok(()) when the shutdown flag is set.
pub fn run_loop(
    config: &AppConfig,
    restore: &RestoreManager,
    monitor: &ProcessMonitor,
    classifier: &Classifier,
    client: &HttpClient,
) -> Result<(), ProjectError> {
    let mut previous_exes: Vec<String> = Vec::new();

    while !SHUTDOWN_FLAG.load(Ordering::Relaxed) {
        match run_one_cycle(
            config,
            restore,
            monitor,
            classifier,
            client,
            &mut previous_exes,
        ) {
            Ok(()) => {}
            Err(e) => eprintln!("Orchestrator error: {}", e),
        }

        if !SHUTDOWN_FLAG.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    }

    Ok(())
}

/// Executes one polling cycle.
fn run_one_cycle(
    config: &AppConfig,
    restore: &RestoreManager,
    monitor: &ProcessMonitor,
    classifier: &Classifier,
    client: &HttpClient,
    previous_exes: &mut Vec<String>,
) -> Result<(), ProjectError> {
    let processes = monitor.snapshot()?;
    let proxy_exes = collect_proxy_exes(classifier, config, &processes);

    if proxy_exes != *previous_exes {
        let applier = ConfigApplier::new(client, restore, &config.clash_api_url);
        if let Err(e) = applier.update_proxy_rules(&proxy_exes) {
            eprintln!("Rule update failed: {}", e);
        }
        *previous_exes = proxy_exes;
    }

    Ok(())
}

/// Collects executable names that should use proxy from a process snapshot.
fn collect_proxy_exes(
    classifier: &Classifier,
    config: &AppConfig,
    processes: &[crate::process_monitor::ProcessInfo],
) -> Vec<String> {
    let mut exes: Vec<String> = Vec::new();
    for p in processes {
        let result = classifier.classify(&config.proxy_apps, &config.direct_apps, &p.exe_name);
        if result.decision == RoutingDecision::Proxy {
            exes.push(p.exe_name.clone());
        }
    }
    exes.sort();
    exes.dedup();
    exes
}
