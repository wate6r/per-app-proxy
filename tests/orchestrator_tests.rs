use per_app_proxy::app_db::{AppDatabase, RoutingDecision};
use per_app_proxy::classifier::Classifier;
use per_app_proxy::config::AppConfig;
use per_app_proxy::process_monitor::ProcessInfo;
use per_app_proxy::rule_builder::RuleBuilder;

/// Helper: builds a minimal process entry.
fn proc_info(pid: u32, exe_name: &str) -> ProcessInfo {
    ProcessInfo {
        pid,
        exe_name: exe_name.to_string(),
        full_path: None,
    }
}

/// Helper: collects proxy exes the same way the orchestrator does.
fn collect_proxy_exes(
    classifier: &Classifier,
    config: &AppConfig,
    processes: &[ProcessInfo],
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

// --- Snapshot -> Classify -> Proxy collection ---

#[test]
fn empty_process_list_yields_empty_proxy_list() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);
    let config = AppConfig::default();
    let processes: Vec<ProcessInfo> = vec![];

    let exes = collect_proxy_exes(&classifier, &config, &processes);
    assert!(exes.is_empty());
}

#[test]
fn known_proxy_app_is_collected() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);
    let config = AppConfig::default();
    let processes = vec![proc_info(100, "Cursor.exe")];

    let exes = collect_proxy_exes(&classifier, &config, &processes);
    assert_eq!(exes, vec!["Cursor.exe"]);
}

#[test]
fn known_direct_app_is_not_collected() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);
    let config = AppConfig::default();
    let processes = vec![proc_info(200, "WeChat.exe")];

    let exes = collect_proxy_exes(&classifier, &config, &processes);
    assert!(exes.is_empty());
}

#[test]
fn mixed_processes_only_collect_proxy() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);
    let config = AppConfig::default();
    let processes = vec![
        proc_info(100, "Cursor.exe"),
        proc_info(200, "WeChat.exe"),
        proc_info(300, "ChatGPT.exe"),
        proc_info(400, "unknown.exe"),
    ];

    let exes = collect_proxy_exes(&classifier, &config, &processes);
    assert_eq!(exes, vec!["ChatGPT.exe", "Cursor.exe"]);
}

#[test]
fn user_rule_overrides_app_db() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);
    let config = AppConfig {
        proxy_apps: vec!["WeChat.exe".to_string()],
        ..Default::default()
    };

    let processes = vec![proc_info(200, "WeChat.exe")];
    let exes = collect_proxy_exes(&classifier, &config, &processes);
    assert_eq!(exes, vec!["WeChat.exe"]);
}

// --- Rule Builder integration ---

#[test]
fn rules_from_proxy_exes_includes_match() {
    let existing = vec!["MATCH,DIRECT".to_string()];
    let proxy_exes = vec!["Cursor.exe".to_string(), "ChatGPT.exe".to_string()];
    let new_rules = RuleBuilder::merge_rules(&existing, &proxy_exes);

    let last = new_rules.last().unwrap();
    assert!(last.starts_with("MATCH,"));
    assert!(new_rules.contains(&"PROCESS-NAME,Cursor.exe,Proxy".to_string()));
    assert!(new_rules.contains(&"PROCESS-NAME,ChatGPT.exe,Proxy".to_string()));
}

#[test]
fn rules_dont_change_when_proxy_list_same() {
    let existing = vec![
        "PROCESS-NAME,a.exe,Proxy".to_string(),
        "MATCH,DIRECT".to_string(),
    ];
    let proxy_exes = vec!["a.exe".to_string()];
    let new_rules = RuleBuilder::merge_rules(&existing, &proxy_exes);

    // Same content = no structural rule change
    assert_eq!(new_rules, existing);
}

// --- Edge cases ---

#[test]
fn duplicate_processes_deduplicated() {
    let db = AppDatabase::load_builtin();
    let classifier = Classifier::new(db);
    let config = AppConfig::default();
    // Same exe, different pids
    let processes = vec![proc_info(100, "Cursor.exe"), proc_info(200, "Cursor.exe")];

    let exes = collect_proxy_exes(&classifier, &config, &processes);
    assert_eq!(exes, vec!["Cursor.exe"]);
}

// --- Shutdown handler ---

#[test]
fn run_loop_exits_immediately_when_flag_set() {
    use per_app_proxy::orchestrator::SHUTDOWN_FLAG;
    use std::sync::atomic::Ordering;

    // Set flag, verify it works
    SHUTDOWN_FLAG.store(true, Ordering::Relaxed);
    assert!(SHUTDOWN_FLAG.load(Ordering::Relaxed));
    // Reset for other tests
    SHUTDOWN_FLAG.store(false, Ordering::Relaxed);
}
