//! Integration tests for ConfigApplier pre_update / working backup lifecycle.
//! These tests verify backup behavior without requiring a running Clash instance.

use per_app_proxy::path_manager::PathManager;
use per_app_proxy::restore::RestoreManager;

#[test]
fn pre_update_persists_on_planned_failure_scenario() {
    // Simulates: backup is created before a push, and if the push fails,
    // the pre_update backup remains for crash recovery.
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    // Before push: backup pre_update
    let config = r#"{"port":7890,"rules":["MATCH,DIRECT"]}"#;
    rm.backup_pre_update(config, "http://127.0.0.1:9090")
        .unwrap();

    // Verify pre_update exists
    assert!(rm.paths().pre_update_backup().exists());

    // Simulate push failure: do NOT clear pre_update
    // (In real code, ConfigApplier::update_proxy_rules would return Err)

    // Verify pre_update still exists (for crash recovery)
    assert!(rm.paths().pre_update_backup().exists());
    let read = rm.read_pre_update().unwrap();
    assert_eq!(read, Some(config.to_string()));
}

#[test]
fn pre_update_cleared_on_success() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let config = r#"{"port":7890}"#;
    rm.backup_pre_update(config, "http://127.0.0.1:9090")
        .unwrap();
    assert!(rm.paths().pre_update_backup().exists());

    // Simulate push success: clear pre_update
    rm.clear_pre_update().unwrap();

    assert!(!rm.paths().pre_update_backup().exists());
}

#[test]
fn working_backup_updated_on_success() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let old = r#"{"rules":["OLD"]}"#;
    rm.backup_working(old, "http://127.0.0.1:9090").unwrap();

    let new = r#"{"rules":["NEW","MATCH,DIRECT"]}"#;
    rm.backup_working(new, "http://127.0.0.1:9090").unwrap();

    let read = rm.read_working().unwrap();
    assert_eq!(read, new);
}

#[test]
fn working_backup_not_overwritten_on_skip() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let baseline = r#"{"rules":["BASELINE"]}"#;
    rm.backup_working(baseline, "http://127.0.0.1:9090")
        .unwrap();

    // Simulate: push failed, working backup NOT updated
    // (we don't call backup_working again)

    let read = rm.read_working().unwrap();
    assert_eq!(read, baseline);
}

#[test]
fn pre_update_survives_crash_and_enables_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    // Initial config
    let original = r#"{"port":7890,"rules":["MATCH,DIRECT"]}"#;
    rm.backup_original(original, "http://127.0.0.1:9090")
        .unwrap();

    // Pre-update before push
    let pre = r#"{"port":7890,"rules":["PROCESS-NAME,c.exe,Proxy","MATCH,DIRECT"]}"#;
    rm.backup_pre_update(pre, "http://127.0.0.1:9090").unwrap();

    // Mark running (simulates in-progress operation)
    rm.mark_running().unwrap();

    // CRASH! No clear_pre_update, no mark_stopped.

    // Next launch: detect crash
    let pm2 = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm2 = RestoreManager::new(pm2);

    let status = rm2.check_previous_crash().unwrap();
    assert!(matches!(
        status,
        per_app_proxy::restore::CrashStatus::Crashed {
            has_pre_update: true
        }
    ));

    // Recover from pre_update
    let recovery = rm2
        .determine_recovery_config(per_app_proxy::restore::RecoveryPolicy::PreUpdateThenOriginal)
        .unwrap();
    assert_eq!(recovery, Some(pre.to_string()));
}
