//! Analyzer module containing danger rules, severity levels, and safe rewrites.

pub mod rewrite;
pub mod rules;
pub mod severity;

pub use rewrite::RewriteAdvisor;
pub use rules::{MigrationAnalyzer, MigrationReport, StatementFinding};
pub use severity::DangerLevel;
