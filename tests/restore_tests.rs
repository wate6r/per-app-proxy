use per_app_proxy::path_manager::PathManager;
use per_app_proxy::restore::{BackupMetadata, CrashStatus, RecoveryPolicy, RestoreManager};

#[test]
fn backup_original_creates_files() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let config = r#"{"port":7890,"socks-port":7891}"#;
    rm.backup_original(config, "http://127.0.0.1:9090").unwrap();

    let original_path = rm.paths().original_backup();
    assert!(original_path.exists());

    let read_back = rm.read_original().unwrap();
    assert_eq!(read_back, config);
}

#[test]
fn backup_original_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let first = r#"{"first":true}"#;
    let second = r#"{"second":true}"#;

    rm.backup_original(first, "http://127.0.0.1:9090").unwrap();
    rm.backup_original(second, "http://127.0.0.1:9090").unwrap();

    let read = rm.read_original().unwrap();
    assert_eq!(read, first);
}

#[test]
fn backup_working_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    rm.backup_working(r#"{"first":true}"#, "http://127.0.0.1:9090")
        .unwrap();
    rm.backup_working(r#"{"second":true}"#, "http://127.0.0.1:9090")
        .unwrap();

    let read = rm.read_working().unwrap();
    assert_eq!(read, r#"{"second":true}"#);
}

#[test]
fn backup_pre_update_and_clear() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    assert!(rm.read_pre_update().unwrap().is_none());

    rm.backup_pre_update(r#"{"pre":true}"#, "http://127.0.0.1:9090")
        .unwrap();

    let read = rm.read_pre_update().unwrap();
    assert_eq!(read, Some(r#"{"pre":true}"#.to_string()));

    rm.clear_pre_update().unwrap();
    assert!(rm.read_pre_update().unwrap().is_none());
}

#[test]
fn crash_detection_normal() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let status = rm.check_previous_crash().unwrap();
    assert!(matches!(status, CrashStatus::Normal));
}

#[test]
fn crash_detection_crashed() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    rm.mark_running().unwrap();

    let status = rm.check_previous_crash().unwrap();
    assert!(matches!(
        status,
        CrashStatus::Crashed {
            has_pre_update: false
        }
    ));

    let status = rm.check_previous_crash().unwrap();
    assert!(matches!(status, CrashStatus::Normal));
}

#[test]
fn crash_detection_with_pre_update() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    rm.backup_pre_update(r#"{"test":true}"#, "http://127.0.0.1:9090")
        .unwrap();
    rm.mark_running().unwrap();

    let status = rm.check_previous_crash().unwrap();
    assert!(matches!(
        status,
        CrashStatus::Crashed {
            has_pre_update: true
        }
    ));
}

#[test]
fn recovery_policy_pre_update_then_original() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    rm.backup_original(r#"{"original":true}"#, "http://127.0.0.1:9090")
        .unwrap();
    rm.backup_pre_update(r#"{"pre":true}"#, "http://127.0.0.1:9090")
        .unwrap();

    let cfg = rm
        .determine_recovery_config(RecoveryPolicy::PreUpdateThenOriginal)
        .unwrap();
    assert_eq!(cfg, Some(r#"{"pre":true}"#.to_string()));
}

#[test]
fn recovery_policy_pre_update_falls_back_to_original() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    rm.backup_original(r#"{"original":true}"#, "http://127.0.0.1:9090")
        .unwrap();

    let cfg = rm
        .determine_recovery_config(RecoveryPolicy::PreUpdateThenOriginal)
        .unwrap();
    assert_eq!(cfg, Some(r#"{"original":true}"#.to_string()));
}

#[test]
fn recovery_policy_none_available() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let cfg = rm
        .determine_recovery_config(RecoveryPolicy::PreUpdateThenOriginal)
        .unwrap();
    assert_eq!(cfg, None);
}

#[test]
fn running_state_mark_and_stop() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    rm.mark_running().unwrap();
    assert!(rm.paths().running_state().exists());

    rm.mark_stopped().unwrap();
    assert!(!rm.paths().running_state().exists());
}

// ============================================================================
// Integrity verification tests
// ============================================================================

#[test]
fn integrity_check_passes_on_valid_backup() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let config = r#"{"port":7890}"#;
    rm.backup_original(config, "http://127.0.0.1:9090").unwrap();

    // Reading should succeed — integrity check passes
    let read = rm.read_original().unwrap();
    assert_eq!(read, config);
}

#[test]
fn integrity_check_fails_on_tampered_backup() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let config = r#"{"port":7890}"#;
    rm.backup_original(config, "http://127.0.0.1:9090").unwrap();

    // Tamper with the backup file
    let tampered = r#"{"port":9999}"#;
    std::fs::write(rm.paths().original_backup(), tampered).unwrap();

    // Reading MUST fail due to SHA-256 mismatch
    let result = rm.read_original();
    assert!(result.is_err(), "Expected integrity error, got Ok");
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("完整性校验失败"),
        "Error message should mention integrity, got: {}",
        err
    );
}

#[test]
fn integrity_check_fails_on_tampered_pre_update() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    rm.backup_pre_update(r#"{"pre":true}"#, "http://127.0.0.1:9090")
        .unwrap();

    std::fs::write(rm.paths().pre_update_backup(), "corrupted").unwrap();

    let result = rm.read_pre_update();
    assert!(result.is_err(), "Expected integrity error on pre_update");
}

#[test]
fn integrity_check_fails_when_meta_missing() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let rm = RestoreManager::new(pm);

    let config = r#"{"port":7890}"#;
    rm.backup_original(config, "http://127.0.0.1:9090").unwrap();

    // Delete the metadata file
    std::fs::remove_file(rm.paths().original_meta()).unwrap();

    let result = rm.read_original();
    assert!(result.is_err(), "Expected error when meta is missing");
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("元数据缺失"),
        "Error should mention missing metadata, got: {}",
        err
    );
}

#[test]
fn backupmetadata_compute_sha256_deterministic() {
    let config = r#"{"test":true}"#;
    let hash1 = BackupMetadata::compute_sha256(config);
    let hash2 = BackupMetadata::compute_sha256(config);
    assert_eq!(hash1, hash2);
    assert_eq!(hash1.len(), 64); // SHA-256 produces 64 hex chars
}

#[test]
fn backupmetadata_compute_sha256_different_for_different_inputs() {
    let hash_a = BackupMetadata::compute_sha256(r#"{"a":1}"#);
    let hash_b = BackupMetadata::compute_sha256(r#"{"b":2}"#);
    assert_ne!(hash_a, hash_b);
}
