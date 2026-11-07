//! Zero-downtime safe migration rewrite advisor.

use crate::ast::statements::{ConstraintKind, DdlStatement};

pub struct RewriteAdvisor;

impl RewriteAdvisor {
    /// Generates safe zero-downtime SQL migration steps for a given statement if applicable.
    pub fn advise(statement: &DdlStatement) -> Option<String> {
        match statement {
            DdlStatement::CreateIndex {
                table,
                index_name,
                concurrently,
                columns,
                ..
            } => {
                if *concurrently {
                    None
                } else {
                    Some(format!(
                        "-- Zero-Downtime Rewrite: Create index concurrently without blocking writes\nCREATE INDEX CONCURRENTLY {} ON {} ({});",
                        index_name,
                        table,
                        columns.join(", ")
                    ))
                }
            }

            DdlStatement::DropIndex {
                index_name,
                concurrently,
                ..
            } => {
                if *concurrently {
                    None
                } else {
                    Some(format!(
                        "-- Zero-Downtime Rewrite: Drop index concurrently to prevent transaction stalls\nDROP INDEX CONCURRENTLY {};",
                        index_name
                    ))
                }
            }

            DdlStatement::AlterTableAddConstraint {
                table,
                name,
                kind,
                not_valid,
                ..
            } => {
                if *not_valid {
                    None
                } else {
                    match kind {
                        ConstraintKind::ForeignKey {
                            references_table,
                            references_column,
                        } => Some(format!(
                            "-- Zero-Downtime Safe 2-Phase Constraint Addition:\n\
                             -- Step 1: Add constraint with NOT VALID (instant metadata lock, no table scan)\n\
                             ALTER TABLE {} ADD CONSTRAINT {} FOREIGN KEY ({}) REFERENCES {}({}) NOT VALID;\n\
                             -- Step 2: Validate constraint in a separate transaction (SHARE UPDATE EXCLUSIVE, no blocking)\n\
                             ALTER TABLE {} VALIDATE CONSTRAINT {};",
                            table,
                            name,
                            name.trim_end_matches("_fk").trim_end_matches("_fkey"),
                            references_table,
                            references_column,
                            table,
                            name
                        )),

                        ConstraintKind::Check { expression } => Some(format!(
                            "-- Zero-Downtime Safe 2-Phase Check Constraint:\n\
                             -- Step 1: Add check constraint with NOT VALID\n\
                             ALTER TABLE {} ADD CONSTRAINT {} CHECK ({}) NOT VALID;\n\
                             -- Step 2: Validate check constraint without blocking reads or writes\n\
                             ALTER TABLE {} VALIDATE CONSTRAINT {};",
                            table, name, expression, table, name
                        )),

                        ConstraintKind::Unique { columns } => Some(format!(
                            "-- Zero-Downtime Safe Unique Constraint:\n\
                             -- Step 1: Build unique index concurrently\n\
                             CREATE UNIQUE INDEX CONCURRENTLY {}_idx ON {} ({});\n\
                             -- Step 2: Attach unique index as constraint (instantaneous)\n\
                             ALTER TABLE {} ADD CONSTRAINT {} UNIQUE USING INDEX {}_idx;",
                            name,
                            table,
                            columns.join(", "),
                            table,
                            name,
                            name
                        )),

                        _ => None,
                    }
                }
            }

            DdlStatement::AlterTableSetNotNull { table, column, .. } => {
                let chk_name = format!("chk_{}_{}_not_null", table, column);
                Some(format!(
                    "-- Zero-Downtime Safe 3-Phase NOT NULL Migration:\n\
                     -- Step 1: Add CHECK constraint with NOT VALID (instant metadata lock)\n\
                     ALTER TABLE {} ADD CONSTRAINT {} CHECK ({} IS NOT NULL) NOT VALID;\n\
                     -- Step 2: Validate CHECK constraint in a separate transaction\n\
                     ALTER TABLE {} VALIDATE CONSTRAINT {};\n\
                     -- Step 3: Set column NOT NULL (instantaneous in PostgreSQL 12+ due to existing validated CHECK)\n\
                     ALTER TABLE {} ALTER COLUMN {} SET NOT NULL;\n\
                     -- Step 4 (Optional): Drop the redundant CHECK constraint\n\
                     ALTER TABLE {} DROP CONSTRAINT {};",
                    table, chk_name, column, table, chk_name, table, column, table, chk_name
                ))
            }

            DdlStatement::AlterTableAlterColumnType {
                table,
                column,
                new_type,
                ..
            } => Some(format!(
                "-- Zero-Downtime Column Type Migration Pattern:\n\
                 -- Step 1: Add new column with the target type\n\
                 ALTER TABLE {} ADD COLUMN {}_new {};\n\
                 -- Step 2: Backfill data from old column to new column in micro-batches\n\
                 -- UPDATE {} SET {}_new = {}::{} WHERE id BETWEEN ... AND ...;\n\
                 -- Step 3: Set up dual-writing trigger or application-level dual-writes\n\
                 -- Step 4: Swap columns under a brief transaction\n\
                 BEGIN;\n\
                 ALTER TABLE {} RENAME COLUMN {} TO {}_old;\n\
                 ALTER TABLE {} RENAME COLUMN {}_new TO {};\n\
                 COMMIT;\n\
                 -- Step 5: Asynchronously drop the old column later\n\
                 ALTER TABLE {} DROP COLUMN {}_old;",
                table,
                column,
                new_type,
                table,
                column,
                column,
                new_type,
                table,
                column,
                column,
                table,
                column,
                column,
                table,
                column
            )),

            _ => None,
        }
    }
}
