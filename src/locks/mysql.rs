//! MySQL lock mode analysis for DDL statements.

use crate::ast::statements::DdlStatement;
use crate::locks::mode::MySqlLockMode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MySqlAlgorithm {
    Inplace,
    Copy,
    Instant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MySqlLockProfile {
    pub statement: DdlStatement,
    pub lock_mode: MySqlLockMode,
    pub algorithm: MySqlAlgorithm,
    pub blocks_reads: bool,
    pub blocks_writes: bool,
    pub explanation: String,
}

impl MySqlLockProfile {
    pub fn for_statement(stmt: &DdlStatement) -> Self {
        match stmt {
            DdlStatement::AlterTableAddColumn { .. } => Self {
                statement: stmt.clone(),
                lock_mode: MySqlLockMode::MdlExclusive,
                algorithm: MySqlAlgorithm::Instant,
                blocks_reads: false,
                blocks_writes: false,
                explanation: "MySQL 8.0+ supports ALGORITHM=INSTANT for adding columns at the end of the table with brief metadata lock.".to_string(),
            },
            DdlStatement::CreateIndex { .. } => Self {
                statement: stmt.clone(),
                lock_mode: MySqlLockMode::Shared,
                algorithm: MySqlAlgorithm::Inplace,
                blocks_reads: false,
                blocks_writes: false,
                explanation: "MySQL InnoDB supports online index creation with ALGORITHM=INPLACE, LOCK=NONE.".to_string(),
            },
            DdlStatement::AlterTableAlterColumnType { .. } => Self {
                statement: stmt.clone(),
                lock_mode: MySqlLockMode::Exclusive,
                algorithm: MySqlAlgorithm::Copy,
                blocks_reads: true,
                blocks_writes: true,
                explanation: "Altering column type in MySQL forces ALGORITHM=COPY, rebuilding table and blocking concurrent writes.".to_string(),
            },
            DdlStatement::TruncateTable { .. } | DdlStatement::DropTable { .. } => Self {
                statement: stmt.clone(),
                lock_mode: MySqlLockMode::MdlExclusive,
                algorithm: MySqlAlgorithm::Copy,
                blocks_reads: true,
                blocks_writes: true,
                explanation: "Acquires exclusive metadata lock and removes table files.".to_string(),
            },
            _ => Self {
                statement: stmt.clone(),
                lock_mode: MySqlLockMode::Shared,
                algorithm: MySqlAlgorithm::Inplace,
                blocks_reads: false,
                blocks_writes: false,
                explanation: "Default InnoDB online DDL operation.".to_string(),
            },
        }
    }
}
