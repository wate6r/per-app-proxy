use per_app_proxy::app_db::{AppCategory, AppDatabase, RoutingDecision};
use per_app_proxy::classifier::{ClassificationSource, Classifier};

#[test]
fn app_db_loads_all_entries() {
    let db = AppDatabase::load_builtin();
    // Verify key entries load without panic
    assert!(db.lookup("Cursor.exe").is_some());
    assert!(db.lookup("ChatGPT.exe").is_some());
    assert!(db.lookup("WeChat.exe").is_some());
    assert!(db.lookup("chrome.exe").is_some());
    assert!(db.lookup("msedge.exe").is_some());
    assert!(db.lookup("Code.exe").is_some());
}

#[test]
fn app_db_lookup_exact_match() {
    let db = AppDatabase::load_builtin();
    let entry = db.lookup("Cursor.exe").unwrap();
    assert_eq!(entry.category, AppCategory::AIAssistant);
    assert_eq!(entry.default_policy, RoutingDecision::Proxy);
    assert_eq!(entry.display_name, "Cursor");
}

#[test]
fn app_db_lookup_case_sensitive() {
    let db = AppDatabase::load_builtin();
    // "cursor.exe" is explicitly listed
    let entry = db.lookup("cursor.exe").unwrap();
    assert_eq!(entry.category, AppCategory::AIAssistant);
    // Not listed, should miss
    assert!(db.lookup("CURSOR.EXE").is_none());
}

#[test]
fn app_db_lookup_miss() {
    let db = AppDatabase::load_builtin();
    assert!(db.lookup("unknown.exe").is_none());
    assert!(db.lookup("nonexistent.exe").is_none());
}

#[test]
fn classify_user_rule_proxy_wins() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);

    let proxy_apps = vec!["test.exe".to_string()];
    let direct_apps = vec![];
    let result = classifier.classify(&proxy_apps, &direct_apps, "test.exe");

    assert_eq!(result.decision, RoutingDecision::Proxy);
    assert_eq!(result.source, ClassificationSource::UserRule);
    assert_eq!(result.confidence, 1.0);
    assert_eq!(result.matched_by, Some("test.exe".to_string()));
}

#[test]
fn classify_user_rule_direct_wins() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);

    let proxy_apps = vec![];
    let direct_apps = vec!["test.exe".to_string()];
    let result = classifier.classify(&proxy_apps, &direct_apps, "test.exe");

    assert_eq!(result.decision, RoutingDecision::Direct);
    assert_eq!(result.source, ClassificationSource::UserRule);
    assert_eq!(result.matched_by, Some("test.exe".to_string()));
}

#[test]
fn classify_app_db_hit() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);

    let empty: Vec<String> = vec![];
    let result = classifier.classify(&empty, &empty, "Cursor.exe");

    assert_eq!(result.decision, RoutingDecision::Proxy);
    assert_eq!(result.source, ClassificationSource::AppDatabase);
    assert!(result.confidence > 0.9);
    assert_eq!(result.matched_by, Some("Cursor.exe".to_string()));
}

#[test]
fn classify_user_overrides_app_db() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);

    // Cursor.exe is Proxy in app_db, but user says Direct
    let proxy_apps: Vec<String> = vec![];
    let direct_apps = vec!["Cursor.exe".to_string()];
    let result = classifier.classify(&proxy_apps, &direct_apps, "Cursor.exe");

    assert_eq!(result.decision, RoutingDecision::Direct);
    assert_eq!(result.source, ClassificationSource::UserRule);
    assert_eq!(result.matched_by, Some("Cursor.exe".to_string()));
}

#[test]
fn classify_default_to_direct() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);

    let empty: Vec<String> = vec![];
    let result = classifier.classify(&empty, &empty, "unknown_app.exe");

    assert_eq!(result.decision, RoutingDecision::Direct);
    assert_eq!(result.source, ClassificationSource::Default);
    assert_eq!(result.confidence, 0.0);
    assert_eq!(result.category, AppCategory::Unknown);
    assert_eq!(result.matched_by, None);
}
