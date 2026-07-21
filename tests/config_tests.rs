use per_app_proxy::config::AppConfig;
use per_app_proxy::path_manager::PathManager;

#[test]
fn config_default_values() {
    let config = AppConfig::default();
    assert_eq!(config.version, 1);
    // URL depends on CFW auto-discovery; skip hardcoded assert
    // secret depends on CFW auto-discovery
    assert_eq!(config.log_level, "info");
}

#[test]
fn config_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    let config = AppConfig::default();
    config.save(&pm).unwrap();

    let loaded = AppConfig::load(&pm).unwrap();
    assert_eq!(loaded.version, config.version);
    assert_eq!(loaded.clash_api_url, config.clash_api_url);
    assert_eq!(loaded.log_level, config.log_level);
}

#[test]
fn config_load_creates_default_when_missing() {
    let dir = tempfile::tempdir().unwrap();
    let pm = PathManager::with_data_dir(dir.path().to_path_buf()).unwrap();
    // No config file exists yet
    let config = AppConfig::load(&pm).unwrap();
    assert_eq!(config.version, 1);
    // Should have been written
    assert!(pm.config_path().exists());
}

#[test]
fn config_deserialize_with_missing_fields_uses_defaults() {
    let json = r#"{"version":1,"clash_api_url":"http://example.com:9090"}"#;
    let config: AppConfig = serde_json::from_str(json).unwrap();
    assert_eq!(config.clash_api_url, "http://example.com:9090");
    // secret depends on CFW auto-discovery
    assert_eq!(config.log_level, "info");
}
