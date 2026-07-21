//! Rule builder for Clash Meta PROCESS-NAME rules.
//!
//! Responsible for maintaining the list of PROCESS-NAME rules
//! that route specific executables through the proxy.

/// Builds and maintains PROCESS-NAME rules for Clash configuration.
pub struct RuleBuilder;

impl RuleBuilder {
    /// Builds a PROCESS-NAME rule string.
    fn process_rule(exe_name: &str, proxy: bool) -> String {
        let policy = if proxy { "Proxy" } else { "DIRECT" };
        format!("PROCESS-NAME,{},{}", exe_name, policy)
    }

    /// Merges new proxy exe names into an existing rules list.
    ///
    /// - Removes any previous PROCESS-NAME rules for the same executables.
    /// - Appends new PROCESS-NAME rules before the final MATCH rule.
    /// - The MATCH rule is always kept last.
    /// - Returns a new `Vec<String>` without modifying the input.
    pub fn merge_rules(existing_rules: &[String], proxy_exes: &[String]) -> Vec<String> {
        let mut result: Vec<String> = Vec::new();
        let mut match_rule: Option<String> = None;

        // Separate MATCH rule and filter out old PROCESS-NAME rules for our exes
        for rule in existing_rules {
            let trimmed = rule.trim();
            if trimmed.starts_with("MATCH,") {
                match_rule = Some(rule.clone());
            } else if trimmed.starts_with("PROCESS-NAME,") {
                let exe_in_rule = Self::extract_exe_name(trimmed);
                if !proxy_exes.iter().any(|e| e == exe_in_rule) {
                    result.push(rule.clone());
                }
            } else {
                result.push(rule.clone());
            }
        }

        // Append new proxy rules (deduplicated)
        for exe in proxy_exes {
            let new_rule = Self::process_rule(exe, true);
            if !result.contains(&new_rule) {
                result.push(new_rule);
            }
        }

        // MATCH rule always last
        if let Some(m) = match_rule {
            result.push(m);
        }

        result
    }

    /// Extracts the executable name from a PROCESS-NAME rule.
    /// E.g. "PROCESS-NAME,chrome.exe,Proxy" -> "chrome.exe"
    fn extract_exe_name(rule: &str) -> &str {
        let parts: Vec<&str> = rule.split(',').collect();
        if parts.len() >= 2 {
            parts[1]
        } else {
            ""
        }
    }
}
