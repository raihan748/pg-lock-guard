//! PostgreSQL lock mode analysis for DDL statements.

use crate::ast::statements::{ConstraintKind, DdlStatement};
use crate::locks::mode::PgLockMode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PgLockProfile {
    pub statement: DdlStatement,
    pub lock_mode: PgLockMode,
    pub table_rewrite: bool,
    pub blocks_reads: bool,
    pub blocks_writes: bool,
    pub explanation: String,
    pub pg_version_note: Option<String>,
}

impl PgLockProfile {
    pub fn for_statement(stmt: &DdlStatement, pg_version: u32) -> Self {
        match stmt {
            DdlStatement::AlterTableAddColumn {
                default,
                not_null,
                ..
            } => {
                let lock_mode = PgLockMode::AccessExclusive;
                let (table_rewrite, note) = match default {
                    Some(expr) => {
                        let is_volatile = expr.to_ascii_uppercase().contains("RANDOM")
                            || expr.to_ascii_uppercase().contains("CLOCK_TIMESTAMP")
                            || expr.to_ascii_uppercase().contains("TIMEOFDAY");

                        if pg_version >= 11 && !is_volatile {
                            (
                                false,
                                Some("PostgreSQL 11+ optimizes ADD COLUMN with constant default without rewriting the table heap.".to_string()),
                            )
                        } else {
                            (
                                true,
                                Some("Table rewrite required: non-constant default or PostgreSQL < 11 rewrites every tuple in table.".to_string()),
                            )
                        }
                    }
                    None => {
                        let _ = not_null;
                        (
                            false,
                            Some("Metadata-only change; table heap rewrite is not required.".to_string()),
                        )
                    }
                };

                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite,
                    blocks_reads: lock_mode.blocks_reads(),
                    blocks_writes: lock_mode.blocks_writes(),
                    explanation: "ALTER TABLE ADD COLUMN acquires an ACCESS EXCLUSIVE lock on the target table.".to_string(),
                    pg_version_note: note,
                }
            }

            DdlStatement::AlterTableDropColumn { .. } => {
                let lock_mode = PgLockMode::AccessExclusive;
                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite: false,
                    blocks_reads: lock_mode.blocks_reads(),
                    blocks_writes: lock_mode.blocks_writes(),
                    explanation: "ALTER TABLE DROP COLUMN acquires an ACCESS EXCLUSIVE lock to drop the attribute reference.".to_string(),
                    pg_version_note: Some("Metadata-only operation; actual disk space reclaimed on subsequent VACUUM.".to_string()),
                }
            }

            DdlStatement::AlterTableAddConstraint {
                kind,
                not_valid,
                ..
            } => {
                let lock_mode = PgLockMode::AccessExclusive;
                if *not_valid {
                    Self {
                        statement: stmt.clone(),
                        lock_mode,
                        table_rewrite: false,
                        blocks_reads: lock_mode.blocks_reads(),
                        blocks_writes: lock_mode.blocks_writes(),
                        explanation: "ALTER TABLE ADD CONSTRAINT ... NOT VALID acquires an ACCESS EXCLUSIVE lock only briefly to record catalog metadata without a full table scan.".to_string(),
                        pg_version_note: Some("Safe multi-phase pattern: validate constraint in subsequent transaction.".to_string()),
                    }
                } else {
                    let desc = match kind {
                        ConstraintKind::ForeignKey { .. } => "Foreign key constraint validation requires a full sequential scan under ACCESS EXCLUSIVE.",
                        ConstraintKind::Check { .. } => "Check constraint validation requires a full table scan under ACCESS EXCLUSIVE.",
                        ConstraintKind::Unique { .. } => "Unique constraint creation without existing index locks table for index build.",
                        ConstraintKind::PrimaryKey { .. } => "Primary key creation requires unique index build and not null verification.",
                        ConstraintKind::Other(_) => "Constraint validation scans table under ACCESS EXCLUSIVE.",
                    };
                    Self {
                        statement: stmt.clone(),
                        lock_mode,
                        table_rewrite: false,
                        blocks_reads: true,
                        blocks_writes: true,
                        explanation: format!("DANGEROUS: {} Blocks ALL concurrent reads and writes for the entire duration of the table scan.", desc),
                        pg_version_note: Some("Add with 'NOT VALID' first, then run 'ALTER TABLE ... VALIDATE CONSTRAINT'.".to_string()),
                    }
                }
            }

            DdlStatement::AlterTableValidateConstraint { .. } => {
                let lock_mode = PgLockMode::ShareUpdateExclusive;
                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite: false,
                    blocks_reads: false,
                    blocks_writes: false,
                    explanation: "ALTER TABLE VALIDATE CONSTRAINT acquires only SHARE UPDATE EXCLUSIVE lock. Concurrent SELECT, INSERT, UPDATE, and DELETE queries are NOT blocked.".to_string(),
                    pg_version_note: Some("Recommended zero-downtime validation phase.".to_string()),
                }
            }

            DdlStatement::AlterTableAlterColumnType { .. } => {
                let lock_mode = PgLockMode::AccessExclusive;
                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite: true,
                    blocks_reads: true,
                    blocks_writes: true,
                    explanation: "DANGEROUS: Altering column type acquires ACCESS EXCLUSIVE and rewrites the entire table heap and all indexes.".to_string(),
                    pg_version_note: Some("Blocks all concurrent traffic. Consider creating a new column and migrating data asynchronously.".to_string()),
                }
            }

            DdlStatement::AlterTableSetNotNull { .. } => {
                let lock_mode = PgLockMode::AccessExclusive;
                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite: false,
                    blocks_reads: true,
                    blocks_writes: true,
                    explanation: "ALTER TABLE ALTER COLUMN SET NOT NULL scans the entire table under ACCESS EXCLUSIVE to verify no NULL values exist.".to_string(),
                    pg_version_note: Some("In PG 12+, create a CHECK (col IS NOT NULL) NOT VALID, validate it, then SET NOT NULL to avoid table scan.".to_string()),
                }
            }

            DdlStatement::CreateIndex { concurrently, .. } => {
                if *concurrently {
                    let lock_mode = PgLockMode::ShareUpdateExclusive;
                    Self {
                        statement: stmt.clone(),
                        lock_mode,
                        table_rewrite: false,
                        blocks_reads: false,
                        blocks_writes: false,
                        explanation: "CREATE INDEX CONCURRENTLY acquires SHARE UPDATE EXCLUSIVE lock. Allows concurrent reads and writes.".to_string(),
                        pg_version_note: Some("Requires two table scans and waits for running transactions, but zero downtime.".to_string()),
                    }
                } else {
                    let lock_mode = PgLockMode::Share;
                    Self {
                        statement: stmt.clone(),
                        lock_mode,
                        table_rewrite: false,
                        blocks_reads: false,
                        blocks_writes: true,
                        explanation: "DANGEROUS: Standard CREATE INDEX acquires SHARE lock, blocking ALL concurrent INSERT, UPDATE, and DELETE operations.".to_string(),
                        pg_version_note: Some("Use CREATE INDEX CONCURRENTLY to prevent blocking writes.".to_string()),
                    }
                }
            }

            DdlStatement::DropIndex { concurrently, .. } => {
                if *concurrently {
                    let lock_mode = PgLockMode::ShareUpdateExclusive;
                    Self {
                        statement: stmt.clone(),
                        lock_mode,
                        table_rewrite: false,
                        blocks_reads: false,
                        blocks_writes: false,
                        explanation: "DROP INDEX CONCURRENTLY acquires SHARE UPDATE EXCLUSIVE lock on the table. Allows concurrent traffic.".to_string(),
                        pg_version_note: None,
                    }
                } else {
                    let lock_mode = PgLockMode::AccessExclusive;
                    Self {
                        statement: stmt.clone(),
                        lock_mode,
                        table_rewrite: false,
                        blocks_reads: true,
                        blocks_writes: true,
                        explanation: "DROP INDEX acquires ACCESS EXCLUSIVE on the index and blocks concurrent queries utilizing the index.".to_string(),
                        pg_version_note: Some("Use DROP INDEX CONCURRENTLY to avoid query stalling.".to_string()),
                    }
                }
            }

            DdlStatement::DropTable { .. } => {
                let lock_mode = PgLockMode::AccessExclusive;
                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite: false,
                    blocks_reads: true,
                    blocks_writes: true,
                    explanation: "DROP TABLE acquires ACCESS EXCLUSIVE lock and permanently deletes table metadata and data files.".to_string(),
                    pg_version_note: None,
                }
            }

            DdlStatement::TruncateTable { .. } => {
                let lock_mode = PgLockMode::AccessExclusive;
                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite: true,
                    blocks_reads: true,
                    blocks_writes: true,
                    explanation: "DANGEROUS: TRUNCATE acquires ACCESS EXCLUSIVE lock and reinitializes table heap files. Blocks all reads and writes.".to_string(),
                    pg_version_note: None,
                }
            }

            DdlStatement::VacuumFull { .. } => {
                let lock_mode = PgLockMode::AccessExclusive;
                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite: true,
                    blocks_reads: true,
                    blocks_writes: true,
                    explanation: "DANGEROUS: VACUUM FULL acquires ACCESS EXCLUSIVE lock, completely rewriting the entire table into a new disk file.".to_string(),
                    pg_version_note: Some("Consider pg_repack or pg_squeeze for online table bloat compaction.".to_string()),
                }
            }

            DdlStatement::RawStatement { raw, .. } => {
                let upper = raw.to_ascii_uppercase();
                let lock_mode = if upper.contains("ALTER") || upper.contains("DROP") || upper.contains("TRUNCATE") {
                    PgLockMode::AccessExclusive
                } else if upper.contains("CREATE") && upper.contains("INDEX") {
                    if upper.contains("CONCURRENTLY") {
                        PgLockMode::ShareUpdateExclusive
                    } else {
                        PgLockMode::Share
                    }
                } else {
                    PgLockMode::AccessShare
                };

                Self {
                    statement: stmt.clone(),
                    lock_mode,
                    table_rewrite: false,
                    blocks_reads: lock_mode.blocks_reads(),
                    blocks_writes: lock_mode.blocks_writes(),
                    explanation: format!("Raw DDL statement; inferred {} lock.", lock_mode.name()),
                    pg_version_note: None,
                }
            }
        }
    }
}
