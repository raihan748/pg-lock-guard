//! JSON reporter for CI/CD integration and machine-readable output.

use crate::analyzer::rules::MigrationReport;

pub struct JsonReporter;

impl JsonReporter {
    pub fn format(report: &MigrationReport) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(report)
    }
}
