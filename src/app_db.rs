//! Built-in application knowledge base.
//!
//! Data is embedded at compile time via `include_str!`.

use std::fmt;

use serde::Deserialize;

/// Application category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppCategory {
    /// Unknown / unclassified application.
    Unknown,
    /// AI assistants (ChatGPT, Claude, Cursor, etc.)
    AIAssistant,
    /// Development tools (VS Code, GitHub Desktop, etc.)
    DevTool,
    /// Web browsers.
    Browser,
    /// Domestic applications (WeChat, QQ, DingTalk, etc.)
    Domestic,
}

impl fmt::Display for AppCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => write!(f, "Unknown"),
            Self::AIAssistant => write!(f, "AIAssistant"),
            Self::DevTool => write!(f, "DevTool"),
            Self::Browser => write!(f, "Browser"),
            Self::Domestic => write!(f, "Domestic"),
        }
    }
}

/// Routing decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingDecision {
    /// Route through proxy.
    Proxy,
    /// Direct connection.
    Direct,
}

impl fmt::Display for RoutingDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proxy => write!(f, "Proxy"),
            Self::Direct => write!(f, "Direct"),
        }
    }
}

/// A single entry in the built-in application database.
#[derive(Debug, Clone)]
pub struct AppDbEntry {
    /// Process names that match this entry (e.g. `["Cursor.exe", "cursor.exe"]`).
    pub exe_names: Vec<String>,
    /// Application category.
    pub category: AppCategory,
    /// Human-readable display name.
    pub display_name: String,
    /// Built-in recommended routing policy.
    pub default_policy: RoutingDecision,
    /// Built-in confidence level for this classification.
    pub confidence: f32,
}

/// Intermediate deserialization format (matches app_db.json).
#[derive(Debug, Deserialize)]
struct AppDbJson {
    #[allow(dead_code)]
    version: u32,
    entries: Vec<AppDbEntryJson>,
}

#[derive(Debug, Deserialize)]
struct AppDbEntryJson {
    exe_names: Vec<String>,
    category: String,
    display_name: String,
    #[serde(rename = "default_policy")]
    policy: String,
    confidence: f32,
}

/// Built-in application database.
///
/// Data is embedded via `include_str!` at compile time.
/// Lookups use linear scan (no HashMap, no cache).
pub struct AppDatabase {
    entries: Vec<AppDbEntry>,
}

impl AppDatabase {
    /// Loads the built-in database from the embedded `app_db.json`.
    pub fn load_builtin() -> Self {
        let raw = include_str!("../resources/app_db.json");
        let db: AppDbJson = serde_json::from_str(raw).expect("app_db.json is malformed");

        let entries = db
            .entries
            .into_iter()
            .map(|e| AppDbEntry {
                exe_names: e.exe_names,
                category: parse_category(&e.category),
                display_name: e.display_name,
                default_policy: parse_policy(&e.policy),
                confidence: e.confidence,
            })
            .collect();

        Self { entries }
    }

    /// Looks up an entry by exact process name.
    ///
    /// Uses linear scan. Returns `None` if no match is found.
    pub fn lookup(&self, exe_name: &str) -> Option<&AppDbEntry> {
        self.entries
            .iter()
            .find(|e| e.exe_names.iter().any(|n| n == exe_name))
    }
}

fn parse_category(s: &str) -> AppCategory {
    match s {
        "AIAssistant" => AppCategory::AIAssistant,
        "DevTool" => AppCategory::DevTool,
        "Browser" => AppCategory::Browser,
        "Domestic" => AppCategory::Domestic,
        _ => panic!("Unknown category in app_db.json: {}", s),
    }
}

fn parse_policy(s: &str) -> RoutingDecision {
    match s {
        "Proxy" => RoutingDecision::Proxy,
        "Direct" => RoutingDecision::Direct,
        _ => panic!("Unknown policy in app_db.json: {}", s),
    }
}
