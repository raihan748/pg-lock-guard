//! Migration danger rule engine and reporting structures.

use crate::analyzer::rewrite::RewriteAdvisor;
use crate::analyzer::severity::DangerLevel;
use crate::ast::statements::{ConstraintKind, DdlStatement};
use crate::locks::postgres::PgLockProfile;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatementFinding {
    pub line: usize,
    pub statement: String,
    pub table: Option<String>,
    pub lock_mode: String,
    pub danger_level: DangerLevel,
    pub rule_id: String,
    pub title: String,
    pub description: String,
    pub blocks_reads: bool,
    pub blocks_writes: bool,
    pub table_rewrite: bool,
    pub advice: Option<String>,
    pub safe_rewrite_sql: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationReport {
    pub source_name: String,
    pub database: String,
    pub pg_version: u32,
    pub total_statements: usize,
    pub critical_count: usize,
    pub high_count: usize,
    pub medium_count: usize,
    pub low_count: usize,
    pub safe_count: usize,
    pub highest_danger: DangerLevel,
    pub is_safe_for_production: bool,
    pub findings: Vec<StatementFinding>,
}

pub struct MigrationAnalyzer {
    pub database: String,
    pub pg_version: u32,
}

impl MigrationAnalyzer {
    pub fn new(database: impl Into<String>, pg_version: u32) -> Self {
        Self {
            database: database.into(),
            pg_version,
        }
    }

    pub fn analyze_statements(&self, source_name: &str, statements: &[DdlStatement]) -> MigrationReport {
        let mut findings = Vec::new();
        let mut critical_count = 0;
        let mut high_count = 0;
        let mut medium_count = 0;
        let mut low_count = 0;
        let mut safe_count = 0;
        let mut highest_danger = DangerLevel::Safe;

        for stmt in statements {
            let finding = self.evaluate_statement(stmt);
            match finding.danger_level {
                DangerLevel::Critical => critical_count += 1,
                DangerLevel::High => high_count += 1,
                DangerLevel::Medium => medium_count += 1,
                DangerLevel::Low => low_count += 1,
                DangerLevel::Safe => safe_count += 1,
            }
            if finding.danger_level > highest_danger {
                highest_danger = finding.danger_level;
            }
            findings.push(finding);
        }

        let is_safe_for_production = critical_count == 0 && high_count == 0;

        MigrationReport {
            source_name: source_name.to_string(),
            database: self.database.clone(),
            pg_version: self.pg_version,
            total_statements: statements.len(),
            critical_count,
            high_count,
            medium_count,
            low_count,
            safe_count,
            highest_danger,
            is_safe_for_production,
            findings,
        }
    }

    pub fn evaluate_statement(&self, stmt: &DdlStatement) -> StatementFinding {
        let profile = PgLockProfile::for_statement(stmt, self.pg_version);
        let safe_rewrite = RewriteAdvisor::advise(stmt);

        match stmt {
            DdlStatement::CreateIndex { concurrently, .. } => {
                if *concurrently {
                    StatementFinding {
                        line: stmt.line(),
                        statement: stmt.summary(),
                        table: stmt.table_name().map(|s| s.to_string()),
                        lock_mode: profile.lock_mode.name().to_string(),
                        danger_level: DangerLevel::Safe,
                        rule_id: "PG-SAFE-001".to_string(),
                        title: "Concurrent Index Creation".to_string(),
                        description: "Index created concurrently without blocking concurrent read or write queries.".to_string(),
                        blocks_reads: false,
                        blocks_writes: false,
                        table_rewrite: false,
                        advice: None,
                        safe_rewrite_sql: None,
                    }
                } else {
                    StatementFinding {
                        line: stmt.line(),
                        statement: stmt.summary(),
                        table: stmt.table_name().map(|s| s.to_string()),
                        lock_mode: profile.lock_mode.name().to_string(),
                        danger_level: DangerLevel::High,
                        rule_id: "PG-001".to_string(),
                        title: "Non-Concurrent Index Creation Blocks Writes".to_string(),
                        description: "Standard CREATE INDEX acquires a SHARE lock that blocks all INSERT, UPDATE, and DELETE queries for the full build duration.".to_string(),
                        blocks_reads: false,
                        blocks_writes: true,
                        table_rewrite: false,
                        advice: Some("Use CREATE INDEX CONCURRENTLY to avoid blocking write transactions.".to_string()),
                        safe_rewrite_sql: safe_rewrite,
                    }
                }
            }

            DdlStatement::AlterTableAddConstraint { not_valid, kind, .. } => {
                if *not_valid {
                    StatementFinding {
                        line: stmt.line(),
                        statement: stmt.summary(),
                        table: stmt.table_name().map(|s| s.to_string()),
                        lock_mode: profile.lock_mode.name().to_string(),
                        danger_level: DangerLevel::Low,
                        rule_id: "PG-SAFE-002".to_string(),
                        title: "Constraint Added with NOT VALID".to_string(),
                        description: "Constraint added with NOT VALID skips sequential table scan, acquiring ACCESS EXCLUSIVE lock only momentarily.".to_string(),
                        blocks_reads: false,
                        blocks_writes: false,
                        table_rewrite: false,
                        advice: Some("Remember to run 'ALTER TABLE ... VALIDATE CONSTRAINT' in a subsequent migration.".to_string()),
                        safe_rewrite_sql: None,
                    }
                } else {
                    let (rule_id, title) = match kind {
                        ConstraintKind::ForeignKey { .. } => ("PG-002A", "Unvalidated Foreign Key Constraint"),
                        ConstraintKind::Check { .. } => ("PG-002B", "Unvalidated Check Constraint"),
                        ConstraintKind::Unique { .. } => ("PG-002C", "Direct Unique Constraint Creation"),
                        _ => ("PG-002", "Unvalidated Table Constraint"),
                    };

                    StatementFinding {
                        line: stmt.line(),
                        statement: stmt.summary(),
                        table: stmt.table_name().map(|s| s.to_string()),
                        lock_mode: profile.lock_mode.name().to_string(),
                        danger_level: DangerLevel::Critical,
                        rule_id: rule_id.to_string(),
                        title: title.to_string(),
                        description: "Adding constraint without NOT VALID performs a full table scan while holding ACCESS EXCLUSIVE lock, completely locking out all reads and writes.".to_string(),
                        blocks_reads: true,
                        blocks_writes: true,
                        table_rewrite: false,
                        advice: Some("Add the constraint with NOT VALID first, then VALIDATE CONSTRAINT in a separate transaction.".to_string()),
                        safe_rewrite_sql: safe_rewrite,
                    }
                }
            }

            DdlStatement::AlterTableValidateConstraint { .. } => {
                StatementFinding {
                    line: stmt.line(),
                    statement: stmt.summary(),
                    table: stmt.table_name().map(|s| s.to_string()),
                    lock_mode: profile.lock_mode.name().to_string(),
                    danger_level: DangerLevel::Safe,
                    rule_id: "PG-SAFE-003".to_string(),
                    title: "Constraint Validation".to_string(),
                    description: "Validates existing constraint using SHARE UPDATE EXCLUSIVE lock. Concurrent SELECT, INSERT, UPDATE, and DELETE queries are not blocked.".to_string(),
                    blocks_reads: false,
                    blocks_writes: false,
                    table_rewrite: false,
                    advice: None,
                    safe_rewrite_sql: None,
                }
            }

            DdlStatement::AlterTableAlterColumnType { .. } => {
                StatementFinding {
                    line: stmt.line(),
                    statement: stmt.summary(),
                    table: stmt.table_name().map(|s| s.to_string()),
                    lock_mode: profile.lock_mode.name().to_string(),
                    danger_level: DangerLevel::Critical,
                    rule_id: "PG-003".to_string(),
                    title: "Altering Column Type Forces Table Rewrite".to_string(),
                    description: "Altering column type acquires ACCESS EXCLUSIVE lock and rewrites the entire table heap and rebuilding all secondary indexes.".to_string(),
                    blocks_reads: true,
                    blocks_writes: true,
                    table_rewrite: true,
                    advice: Some("Create a new column with target type, dual-write, backfill asynchronously, and swap columns.".to_string()),
                    safe_rewrite_sql: safe_rewrite,
                }
            }

            DdlStatement::AlterTableSetNotNull { .. } => {
                StatementFinding {
                    line: stmt.line(),
                    statement: stmt.summary(),
                    table: stmt.table_name().map(|s| s.to_string()),
                    lock_mode: profile.lock_mode.name().to_string(),
                    danger_level: DangerLevel::Critical,
                    rule_id: "PG-004".to_string(),
                    title: "SET NOT NULL Table Scan".to_string(),
                    description: "SET NOT NULL verifies all rows under an ACCESS EXCLUSIVE lock, blocking reads and writes for the full scan duration.".to_string(),
                    blocks_reads: true,
                    blocks_writes: true,
                    table_rewrite: false,
                    advice: Some("Add a CHECK (col IS NOT NULL) NOT VALID constraint, validate it, then run SET NOT NULL.".to_string()),
                    safe_rewrite_sql: safe_rewrite,
                }
            }

            DdlStatement::VacuumFull { .. } => {
                StatementFinding {
                    line: stmt.line(),
                    statement: stmt.summary(),
                    table: stmt.table_name().map(|s| s.to_string()),
                    lock_mode: profile.lock_mode.name().to_string(),
                    danger_level: DangerLevel::Critical,
                    rule_id: "PG-005A".to_string(),
                    title: "VACUUM FULL Exclusive File Rewrite".to_string(),
                    description: "VACUUM FULL locks the table exclusively and rewrites the entire table into a new file, halting all queries.".to_string(),
                    blocks_reads: true,
                    blocks_writes: true,
                    table_rewrite: true,
                    advice: Some("Use pg_repack or pg_squeeze for non-blocking online table bloat compaction.".to_string()),
                    safe_rewrite_sql: None,
                }
            }

            DdlStatement::TruncateTable { .. } => {
                StatementFinding {
                    line: stmt.line(),
                    statement: stmt.summary(),
                    table: stmt.table_name().map(|s| s.to_string()),
                    lock_mode: profile.lock_mode.name().to_string(),
                    danger_level: DangerLevel::Critical,
                    rule_id: "PG-005B".to_string(),
                    title: "TRUNCATE Exclusive Lock".to_string(),
                    description: "TRUNCATE acquires ACCESS EXCLUSIVE lock and empties the table. All concurrent queries are blocked.".to_string(),
                    blocks_reads: true,
                    blocks_writes: true,
                    table_rewrite: true,
                    advice: Some("Ensure application traffic is paused before truncating tables in production.".to_string()),
                    safe_rewrite_sql: None,
                }
            }

            DdlStatement::DropIndex { concurrently, .. } => {
                if *concurrently {
                    StatementFinding {
                        line: stmt.line(),
                        statement: stmt.summary(),
                        table: None,
                        lock_mode: profile.lock_mode.name().to_string(),
                        danger_level: DangerLevel::Safe,
                        rule_id: "PG-SAFE-004".to_string(),
                        title: "Concurrent Index Drop".to_string(),
                        description: "Index dropped concurrently without blocking queries.".to_string(),
                        blocks_reads: false,
                        blocks_writes: false,
                        table_rewrite: false,
                        advice: None,
                        safe_rewrite_sql: None,
                    }
                } else {
                    StatementFinding {
                        line: stmt.line(),
                        statement: stmt.summary(),
                        table: None,
                        lock_mode: profile.lock_mode.name().to_string(),
                        danger_level: DangerLevel::High,
                        rule_id: "PG-006".to_string(),
                        title: "Non-Concurrent Index Drop".to_string(),
                        description: "DROP INDEX without CONCURRENTLY acquires ACCESS EXCLUSIVE lock on the index, stalling queries using it.".to_string(),
                        blocks_reads: true,
                        blocks_writes: true,
                        table_rewrite: false,
                        advice: Some("Use DROP INDEX CONCURRENTLY to avoid blocking queries.".to_string()),
                        safe_rewrite_sql: safe_rewrite,
                    }
                }
            }

            DdlStatement::DropTable { .. } => {
                StatementFinding {
                    line: stmt.line(),
                    statement: stmt.summary(),
                    table: stmt.table_name().map(|s| s.to_string()),
                    lock_mode: profile.lock_mode.name().to_string(),
                    danger_level: DangerLevel::Critical,
                    rule_id: "PG-007".to_string(),
                    title: "DROP TABLE Lockout".to_string(),
                    description: "Permanently deletes table while holding ACCESS EXCLUSIVE lock.".to_string(),
                    blocks_reads: true,
                    blocks_writes: true,
                    table_rewrite: false,
                    advice: None,
                    safe_rewrite_sql: None,
                }
            }

            DdlStatement::AlterTableAddColumn { default, .. } => {
                let is_volatile = default.as_ref().map(|d| {
                    d.to_ascii_uppercase().contains("RANDOM")
                        || d.to_ascii_uppercase().contains("CLOCK_TIMESTAMP")
                }).unwrap_or(false);

                if self.pg_version < 11 && default.is_some() || is_volatile {
                    StatementFinding {
                        line: stmt.line(),
                        statement: stmt.summary(),
                        table: stmt.table_name().map(|s| s.to_string()),
                        lock_mode: profile.lock_mode.name().to_string(),
                        danger_level: DangerLevel::High,
                        rule_id: "PG-008".to_string(),
                        title: "ADD COLUMN Forces Table Rewrite".to_string(),
                        description: "Adding column with volatile default or on PostgreSQL < 11 rewrites the table heap under ACCESS EXCLUSIVE.".to_string(),
                        blocks_reads: true,
                        blocks_writes: true,
                        table_rewrite: true,
                        advice: Some("Add column without default first, then populate values in background.".to_string()),
                        safe_rewrite_sql: None,
                    }
                } else {
                    StatementFinding {
                        line: stmt.line(),
                        statement: stmt.summary(),
                        table: stmt.table_name().map(|s| s.to_string()),
                        lock_mode: profile.lock_mode.name().to_string(),
                        danger_level: DangerLevel::Low,
                        rule_id: "PG-SAFE-005".to_string(),
                        title: "Metadata-Only Column Addition".to_string(),
                        description: "PostgreSQL 11+ optimizes constant default column additions into instant catalog metadata updates.".to_string(),
                        blocks_reads: false,
                        blocks_writes: false,
                        table_rewrite: false,
                        advice: None,
                        safe_rewrite_sql: None,
                    }
                }
            }

            DdlStatement::AlterTableDropColumn { .. } => {
                StatementFinding {
                    line: stmt.line(),
                    statement: stmt.summary(),
                    table: stmt.table_name().map(|s| s.to_string()),
                    lock_mode: profile.lock_mode.name().to_string(),
                    danger_level: DangerLevel::Medium,
                    rule_id: "PG-009".to_string(),
                    title: "Drop Column Brief ACCESS EXCLUSIVE Lock".to_string(),
                    description: "Metadata-only update but requires brief ACCESS EXCLUSIVE lock to drop column descriptor.".to_string(),
                    blocks_reads: true,
                    blocks_writes: true,
                    table_rewrite: false,
                    advice: Some("Ensure short lock_timeout is configured before running DROP COLUMN.".to_string()),
                    safe_rewrite_sql: None,
                }
            }

            DdlStatement::RawStatement { raw, .. } => {
                StatementFinding {
                    line: stmt.line(),
                    statement: raw.clone(),
                    table: None,
                    lock_mode: profile.lock_mode.name().to_string(),
                    danger_level: DangerLevel::Medium,
                    rule_id: "PG-RAW-001".to_string(),
                    title: "Unparsed / Generic Statement".to_string(),
                    description: "Generic DDL statement. Verify locking behavior manually.".to_string(),
                    blocks_reads: profile.blocks_reads,
                    blocks_writes: profile.blocks_writes,
                    table_rewrite: profile.table_rewrite,
                    advice: None,
                    safe_rewrite_sql: None,
                }
            }
        }
    }
}
