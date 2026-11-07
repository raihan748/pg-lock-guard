//! AST statement definitions for DDL migrations.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstraintKind {
    ForeignKey {
        column: String,
        references_table: String,
        references_column: String,
    },
    Check {
        expression: String,
    },
    Unique {
        columns: Vec<String>,
    },
    PrimaryKey {
        columns: Vec<String>,
    },
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DdlStatement {
    AlterTableAddColumn {
        table: String,
        column: String,
        data_type: String,
        default: Option<String>,
        not_null: bool,
        line: usize,
    },
    AlterTableDropColumn {
        table: String,
        column: String,
        line: usize,
    },
    AlterTableAddConstraint {
        table: String,
        name: String,
        kind: ConstraintKind,
        not_valid: bool,
        line: usize,
    },
    AlterTableValidateConstraint {
        table: String,
        name: String,
        line: usize,
    },
    AlterTableAlterColumnType {
        table: String,
        column: String,
        new_type: String,
        line: usize,
    },
    AlterTableSetNotNull {
        table: String,
        column: String,
        line: usize,
    },
    CreateIndex {
        table: String,
        index_name: String,
        concurrently: bool,
        columns: Vec<String>,
        line: usize,
    },
    DropIndex {
        index_name: String,
        concurrently: bool,
        line: usize,
    },
    DropTable {
        table: String,
        cascade: bool,
        line: usize,
    },
    TruncateTable {
        table: String,
        line: usize,
    },
    VacuumFull {
        table: Option<String>,
        line: usize,
    },
    RawStatement {
        raw: String,
        line: usize,
    },
}

impl DdlStatement {
    pub fn line(&self) -> usize {
        match self {
            DdlStatement::AlterTableAddColumn { line, .. } => *line,
            DdlStatement::AlterTableDropColumn { line, .. } => *line,
            DdlStatement::AlterTableAddConstraint { line, .. } => *line,
            DdlStatement::AlterTableValidateConstraint { line, .. } => *line,
            DdlStatement::AlterTableAlterColumnType { line, .. } => *line,
            DdlStatement::AlterTableSetNotNull { line, .. } => *line,
            DdlStatement::CreateIndex { line, .. } => *line,
            DdlStatement::DropIndex { line, .. } => *line,
            DdlStatement::DropTable { line, .. } => *line,
            DdlStatement::TruncateTable { line, .. } => *line,
            DdlStatement::VacuumFull { line, .. } => *line,
            DdlStatement::RawStatement { line, .. } => *line,
        }
    }

    pub fn table_name(&self) -> Option<&str> {
        match self {
            DdlStatement::AlterTableAddColumn { table, .. } => Some(table),
            DdlStatement::AlterTableDropColumn { table, .. } => Some(table),
            DdlStatement::AlterTableAddConstraint { table, .. } => Some(table),
            DdlStatement::AlterTableValidateConstraint { table, .. } => Some(table),
            DdlStatement::AlterTableAlterColumnType { table, .. } => Some(table),
            DdlStatement::AlterTableSetNotNull { table, .. } => Some(table),
            DdlStatement::CreateIndex { table, .. } => Some(table),
            DdlStatement::DropIndex { .. } => None,
            DdlStatement::DropTable { table, .. } => Some(table),
            DdlStatement::TruncateTable { table, .. } => Some(table),
            DdlStatement::VacuumFull { table, .. } => table.as_deref(),
            DdlStatement::RawStatement { .. } => None,
        }
    }

    pub fn summary(&self) -> String {
        match self {
            DdlStatement::AlterTableAddColumn { table, column, data_type, not_null, default, .. } => {
                let def = default.as_ref().map(|d| format!(" DEFAULT {}", d)).unwrap_or_default();
                let nn = if *not_null { " NOT NULL" } else { "" };
                format!("ALTER TABLE {} ADD COLUMN {} {}{}{}", table, column, data_type, def, nn)
            }
            DdlStatement::AlterTableDropColumn { table, column, .. } => {
                format!("ALTER TABLE {} DROP COLUMN {}", table, column)
            }
            DdlStatement::AlterTableAddConstraint { table, name, kind, not_valid, .. } => {
                let nv = if *not_valid { " NOT VALID" } else { "" };
                let k_str = match kind {
                    ConstraintKind::ForeignKey { column, references_table, references_column } => {
                        format!("FOREIGN KEY ({}) REFERENCES {}({})", column, references_table, references_column)
                    }
                    ConstraintKind::Check { expression } => format!("CHECK ({})", expression),
                    ConstraintKind::Unique { columns } => format!("UNIQUE ({})", columns.join(", ")),
                    ConstraintKind::PrimaryKey { columns } => format!("PRIMARY KEY ({})", columns.join(", ")),
                    ConstraintKind::Other(o) => o.clone(),
                };
                format!("ALTER TABLE {} ADD CONSTRAINT {} {}{}", table, name, k_str, nv)
            }
            DdlStatement::AlterTableValidateConstraint { table, name, .. } => {
                format!("ALTER TABLE {} VALIDATE CONSTRAINT {}", table, name)
            }
            DdlStatement::AlterTableAlterColumnType { table, column, new_type, .. } => {
                format!("ALTER TABLE {} ALTER COLUMN {} TYPE {}", table, column, new_type)
            }
            DdlStatement::AlterTableSetNotNull { table, column, .. } => {
                format!("ALTER TABLE {} ALTER COLUMN {} SET NOT NULL", table, column)
            }
            DdlStatement::CreateIndex { table, index_name, concurrently, columns, .. } => {
                let c = if *concurrently { " CONCURRENTLY" } else { "" };
                format!("CREATE INDEX{} {} ON {} ({})", c, index_name, table, columns.join(", "))
            }
            DdlStatement::DropIndex { index_name, concurrently, .. } => {
                let c = if *concurrently { " CONCURRENTLY" } else { "" };
                format!("DROP INDEX{} {}", c, index_name)
            }
            DdlStatement::DropTable { table, cascade, .. } => {
                let cas = if *cascade { " CASCADE" } else { "" };
                format!("DROP TABLE {}{}", table, cas)
            }
            DdlStatement::TruncateTable { table, .. } => {
                format!("TRUNCATE TABLE {}", table)
            }
            DdlStatement::VacuumFull { table, .. } => {
                match table {
                    Some(t) => format!("VACUUM FULL {}", t),
                    None => "VACUUM FULL".to_string(),
                }
            }
            DdlStatement::RawStatement { raw, .. } => raw.trim().to_string(),
        }
    }
}
