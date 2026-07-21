use per_app_proxy::config_modifier::ConfigModifier;

#[test]
fn set_rules_preserves_other_fields() {
    let config = r#"{"port":7890,"mode":"rule","rules":["MATCH,DIRECT"]}"#;
    let new_rules = vec![
        "PROCESS-NAME,test.exe,Proxy".to_string(),
        "MATCH,DIRECT".to_string(),
    ];
    let result = ConfigModifier::set_rules(config, &new_rules).unwrap();

    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(parsed["port"], 7890);
    assert_eq!(parsed["mode"], "rule");
    let rules = parsed["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
}

#[test]
fn set_rules_replaces_existing() {
    let config = r#"{"rules":["OLD,RULE"],"port":1234}"#;
    let new_rules = vec!["NEW,RULE".to_string()];
    let result = ConfigModifier::set_rules(config, &new_rules).unwrap();

    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(parsed["port"], 1234);
    let rules = parsed["rules"].as_array().unwrap();
    assert_eq!(rules[0], "NEW,RULE");
}

#[test]
fn set_rules_invalid_json() {
    let result = ConfigModifier::set_rules("not json", &[]);
    assert!(result.is_err());
}

#[test]
fn get_rules_extracts_correctly() {
    let config = r#"{"rules":["RULE1","RULE2","MATCH,DIRECT"],"port":9090}"#;
    let rules = ConfigModifier::get_rules(config).unwrap();
    assert_eq!(rules, vec!["RULE1", "RULE2", "MATCH,DIRECT"]);
}

#[test]
fn get_rules_missing_field_returns_empty() {
    let config = r#"{"port":7890}"#;
    let rules = ConfigModifier::get_rules(config).unwrap();
    assert!(rules.is_empty());
}
