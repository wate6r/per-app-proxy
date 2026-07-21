//! Integration test: full crash → recovery flow.
//! Simulates a realistic scenario without requiring a running Clash instance.

use per_app_proxy::path_manager::PathManager;
use per_app_proxy::restore::{CrashStatus, RecoveryPolicy, RestoreManager};

/// Simulates:
/// 1. First run: backup original
/// 2. Normal operation: backup_working
/// 3. Pre-push snapshot: backup_pre_update
/// 4. Crash (skip clear_pre_update and mark_stopped)
/// 5. Restart: detect crash → recover from pre_update
#[test]
fn full_crash_recovery_flow() {
    let dir = tempfile::tempdir().unwrap();

    // --- Phase 1: First run ---
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let original_config = r#"{"port":7890,"mode":"rule","rules":["MATCH,DIRECT"]}"#;
    rm.backup_original(original_config, "http://127.0.0.1:9090")
        .unwrap();
    rm.backup_working(original_config, "http://127.0.0.1:9090")
        .unwrap();
    rm.mark_running().unwrap();

    // --- Phase 2: Normal operation: a rule push is about to happen ---
    let current_config =
        r#"{"port":7890,"mode":"rule","rules":["PROCESS-NAME,chrome.exe,Proxy","MATCH,DIRECT"]}"#;
    rm.backup_pre_update(current_config, "http://127.0.0.1:9090")
        .unwrap();

    // --- Phase 3: CRASH! (process killed, no cleanup) ---
    // We simulate this by NOT calling clear_pre_update() or mark_stopped()

    // --- Phase 4: Restart ---
    // Create a new PathManager + RestoreManager pointing to the same directory
    let pm2 = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm2 = RestoreManager::new(pm2);

    // Check crash detected
    let status = rm2.check_previous_crash().unwrap();
    assert!(
        matches!(
            status,
            CrashStatus::Crashed {
                has_pre_update: true
            }
        ),
        "Expected Crashed with pre_update, got {:?}",
        status
    );

    // Determine recovery config
    let recovery = rm2
        .determine_recovery_config(RecoveryPolicy::PreUpdateThenOriginal)
        .unwrap();
    assert_eq!(recovery, Some(current_config.to_string()));

    // In real code, we would now call client.apply_config(&recovery)
    // but here we verify the file content is correct.

    // Verify original is still untouched
    let original_read = rm2.read_original().unwrap();
    assert_eq!(original_read, original_config);

    eprintln!("✅ 完整恢复流程通过");
}

/// Simulates crash without a pre_update — should recover from original.
#[test]
fn crash_recovery_falls_back_to_original() {
    let dir = tempfile::tempdir().unwrap();

    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let original = r#"{"port":7890}"#;
    rm.backup_original(original, "http://127.0.0.1:9090")
        .unwrap();
    rm.mark_running().unwrap();
    // Crash: no mark_stopped, no pre_update

    let pm2 = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm2 = RestoreManager::new(pm2);

    let status = rm2.check_previous_crash().unwrap();
    assert!(matches!(
        status,
        CrashStatus::Crashed {
            has_pre_update: false
        }
    ));

    let recovery = rm2
        .determine_recovery_config(RecoveryPolicy::PreUpdateThenOriginal)
        .unwrap();
    assert_eq!(recovery, Some(original.to_string()));

    eprintln!("✅ 回退到 original 恢复流程通过");
}

/// Simulates clean shutdown — no crash detected.
#[test]
fn clean_shutdown_no_crash() {
    let dir = tempfile::tempdir().unwrap();

    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    rm.mark_running().unwrap();
    rm.mark_stopped().unwrap(); // Clean exit

    let pm2 = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm2 = RestoreManager::new(pm2);

    let status = rm2.check_previous_crash().unwrap();
    assert!(matches!(status, CrashStatus::Normal));

    eprintln!("✅ 正常退出无崩溃检测通过");
}
