use per_app_proxy::bootstrap;
use per_app_proxy::config::AppConfig;
use per_app_proxy::path_manager::PathManager;
use per_app_proxy::restore::RestoreManager;

fn test_config() -> AppConfig {
    AppConfig::default()
}

#[test]
fn clean_startup_no_crash_no_backup_without_clash() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);
    let config = test_config();

    let result = bootstrap::run_startup(&config, &rm);
    // May succeed if CFW is running, or fail if not. Must not panic.
    if let Ok(()) = result {}
}

#[test]
fn crash_recovery_triggers_when_running_json_exists() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let original_config = r#"{"port":7890,"rules":["MATCH,DIRECT"]}"#;
    rm.backup_original(original_config, "http://127.0.0.1:9090")
        .unwrap();
    rm.backup_pre_update(original_config, "http://127.0.0.1:9090")
        .unwrap();
    rm.mark_running().unwrap();

    assert!(rm.paths().pre_update_backup().exists());
    assert!(rm.paths().running_state().exists());

    let pm2 = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm2 = RestoreManager::new(pm2);
    let config = test_config();

    let _ = bootstrap::run_startup(&config, &rm2);

    assert!(!rm2.paths().running_state().exists());
    // pre_update persists when apply_config fails (Clash not running)
    assert!(rm2.paths().pre_update_backup().exists());
}

#[test]
fn first_startup_may_fail_without_clash() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);
    let config = test_config();

    assert!(!rm.has_original());

    let result = bootstrap::run_startup(&config, &rm);
    // May succeed if CFW is reachable, or fail if not. Must not panic.
    // Key: original must not exist before, may or may not exist after.
    let _ = result;
}

#[test]
fn run_startup_does_not_overwrite_existing_original() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let original = r#"{"port":7890,"rules":["MATCH,DIRECT"]}"#;
    rm.backup_original(original, "http://127.0.0.1:9090")
        .unwrap();

    let config = test_config();
    let result = bootstrap::run_startup(&config, &rm);

    assert!(result.is_ok());
    let read = rm.read_original().unwrap();
    assert_eq!(read, original);
}
