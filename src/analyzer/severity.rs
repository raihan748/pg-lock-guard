//! Danger level classifications for DDL migration safety.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DangerLevel {
    Safe = 0,
    Low = 1,
    Medium = 2,
    High = 3,
    Critical = 4,
}

impl DangerLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            DangerLevel::Safe => "SAFE",
            DangerLevel::Low => "LOW",
            DangerLevel::Medium => "MEDIUM",
            DangerLevel::High => "HIGH",
            DangerLevel::Critical => "CRITICAL",
        }
    }

    pub fn emoji(&self) -> &'static str {
        match self {
            DangerLevel::Safe => "🟢",
            DangerLevel::Low => "🔵",
            DangerLevel::Medium => "🟡",
            DangerLevel::High => "🟠",
            DangerLevel::Critical => "🔴",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_uppercase().as_str() {
            "SAFE" => Some(DangerLevel::Safe),
            "LOW" => Some(DangerLevel::Low),
            "MEDIUM" => Some(DangerLevel::Medium),
            "HIGH" => Some(DangerLevel::High),
            "CRITICAL" => Some(DangerLevel::Critical),
            _ => None,
        }
    }
}

impl fmt::Display for DangerLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
