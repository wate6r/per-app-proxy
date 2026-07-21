use per_app_proxy::rule_builder::RuleBuilder;

#[test]
fn match_rule_always_last() {
    let existing = vec![
        "DOMAIN-SUFFIX,google.com,Proxy".to_string(),
        "MATCH,DIRECT".to_string(),
    ];
    let proxy_exes = vec!["chrome.exe".to_string()];
    let result = RuleBuilder::merge_rules(&existing, &proxy_exes);

    let last = result.last().unwrap();
    assert!(
        last.starts_with("MATCH,"),
        "MATCH should be last, got: {}",
        last
    );
}

#[test]
fn deduplicates_existing_rules() {
    let existing = vec![
        "PROCESS-NAME,chrome.exe,Proxy".to_string(),
        "MATCH,DIRECT".to_string(),
    ];
    let proxy_exes = vec!["chrome.exe".to_string()];
    let result = RuleBuilder::merge_rules(&existing, &proxy_exes);

    let proxy_rules: Vec<_> = result
        .iter()
        .filter(|r| r.starts_with("PROCESS-NAME,"))
        .collect();
    assert_eq!(proxy_rules.len(), 1, "should have exactly 1 proxy rule");
}

#[test]
fn empty_rules_added_correctly() {
    let existing = vec!["MATCH,DIRECT".to_string()];
    let proxy_exes = vec!["Cursor.exe".to_string(), "ChatGPT.exe".to_string()];
    let result = RuleBuilder::merge_rules(&existing, &proxy_exes);

    assert!(result.contains(&"PROCESS-NAME,Cursor.exe,Proxy".to_string()));
    assert!(result.contains(&"PROCESS-NAME,ChatGPT.exe,Proxy".to_string()));
    assert_eq!(result.last().unwrap(), "MATCH,DIRECT");
}

#[test]
fn multiple_inserts_maintain_order() {
    let existing = vec!["MATCH,DIRECT".to_string()];
    let proxy_exes = vec!["a.exe".to_string(), "b.exe".to_string()];
    let result = RuleBuilder::merge_rules(&existing, &proxy_exes);

    // After inserting more, order should be stable
    let proxy_exes2 = vec![
        "a.exe".to_string(),
        "b.exe".to_string(),
        "c.exe".to_string(),
    ];
    let result2 = RuleBuilder::merge_rules(&result, &proxy_exes2);

    assert!(result2.contains(&"PROCESS-NAME,c.exe,Proxy".to_string()));
    assert_eq!(result2.last().unwrap(), "MATCH,DIRECT");
}

#[test]
fn non_process_rules_preserved() {
    let existing = vec![
        "DOMAIN-SUFFIX,openai.com,Proxy".to_string(),
        "GEOIP,CN,DIRECT".to_string(),
        "MATCH,DIRECT".to_string(),
    ];
    let proxy_exes = vec!["Cursor.exe".to_string()];
    let result = RuleBuilder::merge_rules(&existing, &proxy_exes);

    assert!(result.contains(&"DOMAIN-SUFFIX,openai.com,Proxy".to_string()));
    assert!(result.contains(&"GEOIP,CN,DIRECT".to_string()));
}
