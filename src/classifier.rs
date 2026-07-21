//! Process classifier with three-tier matching:
//!   1. User rules (proxy_apps / direct_apps)
//!   2. Built-in AppDatabase
//!   3. Default (Direct)

use std::fmt;

use crate::app_db::{AppCategory, AppDatabase, RoutingDecision};

/// Where a classification came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassificationSource {
    /// Matched an explicitly configured user rule.
    UserRule,
    /// Matched a built-in database entry.
    AppDatabase,
    /// No match \u2014 used the default.
    Default,
}

impl fmt::Display for ClassificationSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UserRule => write!(f, "UserRule"),
            Self::AppDatabase => write!(f, "AppDatabase"),
            Self::Default => write!(f, "Default"),
        }
    }
}

/// The result of classifying a process.
#[derive(Debug, Clone)]
pub struct ClassificationResult {
    /// The process name that was classified.
    pub exe_name: String,
    /// The matched category.
    pub category: AppCategory,
    /// The routing decision.
    pub decision: RoutingDecision,
    /// Confidence in the classification (0.0\u20131.0).
    pub confidence: f32,
    /// Where the classification came from.
    pub source: ClassificationSource,
    /// What specifically matched (rule name, exe_name, or None for default).
    pub matched_by: Option<String>,
}

/// Process classifier.
pub struct Classifier {
    app_db: AppDatabase,
}

impl Classifier {
    /// Creates a new classifier backed by the given database.
    pub fn new(app_db: AppDatabase) -> Self {
        Self { app_db }
    }

    /// Classifies a process by its executable name.
    ///
    /// Matching priority:
    /// 1. `proxy_apps` / `direct_apps` (user rules)
    /// 2. Built-in `AppDatabase`
    /// 3. Default to `Direct`
    pub fn classify(
        &self,
        proxy_apps: &[String],
        direct_apps: &[String],
        exe_name: &str,
    ) -> ClassificationResult {
        // Tier 1: user rules
        if let Some(matched) = proxy_apps.iter().find(|a| a.as_str() == exe_name) {
            return ClassificationResult {
                exe_name: exe_name.to_string(),
                category: AppCategory::AIAssistant,
                decision: RoutingDecision::Proxy,
                confidence: 1.0,
                source: ClassificationSource::UserRule,
                matched_by: Some(matched.clone()),
            };
        }
        if let Some(matched) = direct_apps.iter().find(|a| a.as_str() == exe_name) {
            return ClassificationResult {
                exe_name: exe_name.to_string(),
                category: AppCategory::Domestic,
                decision: RoutingDecision::Direct,
                confidence: 1.0,
                source: ClassificationSource::UserRule,
                matched_by: Some(matched.clone()),
            };
        }

        // Tier 2: built-in database
        if let Some(entry) = self.app_db.lookup(exe_name) {
            return ClassificationResult {
                exe_name: exe_name.to_string(),
                category: entry.category.clone(),
                decision: entry.default_policy,
                confidence: entry.confidence,
                source: ClassificationSource::AppDatabase,
                matched_by: Some(exe_name.to_string()),
            };
        }

        // Tier 3: default
        ClassificationResult {
            exe_name: exe_name.to_string(),
            category: AppCategory::Unknown,
            decision: RoutingDecision::Direct,
            confidence: 0.0,
            source: ClassificationSource::Default,
            matched_by: None,
        }
    }
}
