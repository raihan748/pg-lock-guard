use pg_lock_guard::ast::{ConstraintKind, DdlParser, DdlStatement};

#[test]
fn test_parse_alter_table_add_column() {
    let sql = "ALTER TABLE users ADD COLUMN age INT DEFAULT 18 NOT NULL;";
    let stmts = DdlParser::parse_sql(sql).expect("Parsing should succeed");
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        DdlStatement::AlterTableAddColumn {
            table,
            column,
            data_type,
            default,
            not_null,
            ..
        } => {
            assert_eq!(table, "users");
            assert_eq!(column, "age");
            assert_eq!(data_type, "INT");
            assert_eq!(default.as_deref(), Some("18"));
            assert!(*not_null);
        }
        other => panic!("Expected AlterTableAddColumn, got {:?}", other),
    }
}

#[test]
fn test_parse_alter_table_add_constraint_foreign_key() {
    let sql = "ALTER TABLE orders ADD CONSTRAINT fk_orders_user FOREIGN KEY (user_id) REFERENCES users(id) NOT VALID;";
    let stmts = DdlParser::parse_sql(sql).expect("Parsing should succeed");
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        DdlStatement::AlterTableAddConstraint {
            table,
            name,
            kind,
            not_valid,
            ..
        } => {
            assert_eq!(table, "orders");
            assert_eq!(name, "fk_orders_user");
            assert!(*not_valid);
            match kind {
                ConstraintKind::ForeignKey {
                    column,
                    references_table,
                    references_column,
                } => {
                    assert_eq!(column, "user_id");
                    assert_eq!(references_table, "users");
                    assert_eq!(references_column, "id");
                }
                other => panic!("Expected ForeignKey, got {:?}", other),
            }
        }
        other => panic!("Expected AlterTableAddConstraint, got {:?}", other),
    }
}

#[test]
fn test_parse_alter_table_validate_constraint() {
    let sql = "ALTER TABLE orders VALIDATE CONSTRAINT fk_orders_user;";
    let stmts = DdlParser::parse_sql(sql).expect("Parsing should succeed");
    assert_eq!(stmts.len(), 1);

    match &stmts[0] {
        DdlStatement::AlterTableValidateConstraint { table, name, .. } => {
            assert_eq!(table, "orders");
            assert_eq!(name, "fk_orders_user");
        }
        other => panic!("Expected AlterTableValidateConstraint, got {:?}", other),
    }
}

#[test]
fn test_parse_create_index_concurrently() {
    let sql_concurrent = "CREATE INDEX CONCURRENTLY idx_users_email ON users (email);";
    let stmts_c = DdlParser::parse_sql(sql_concurrent).expect("Parsing should succeed");
    assert_eq!(stmts_c.len(), 1);

    match &stmts_c[0] {
        DdlStatement::CreateIndex {
            table,
            index_name,
            concurrently,
            columns,
            ..
        } => {
            assert_eq!(table, "users");
            assert_eq!(index_name, "idx_users_email");
            assert!(*concurrently);
            assert_eq!(columns, &vec!["email".to_string()]);
        }
        other => panic!("Expected CreateIndex, got {:?}", other),
    }

    let sql_blocking = "CREATE INDEX idx_orders_created ON orders (created_at);";
    let stmts_b = DdlParser::parse_sql(sql_blocking).expect("Parsing should succeed");
    match &stmts_b[0] {
        DdlStatement::CreateIndex { concurrently, .. } => {
            assert!(!*concurrently);
        }
        other => panic!("Expected non-concurrent CreateIndex, got {:?}", other),
    }
}

#[test]
fn test_parse_alter_column_type_and_not_null() {
    let sql = r#"
        ALTER TABLE products ALTER COLUMN description TYPE TEXT;
        ALTER TABLE products ALTER COLUMN title SET NOT NULL;
    "#;
    let stmts = DdlParser::parse_sql(sql).expect("Parsing should succeed");
    assert_eq!(stmts.len(), 2);

    match &stmts[0] {
        DdlStatement::AlterTableAlterColumnType { table, column, new_type, .. } => {
            assert_eq!(table, "products");
            assert_eq!(column, "description");
            assert_eq!(new_type, "TEXT");
        }
        other => panic!("Expected AlterTableAlterColumnType, got {:?}", other),
    }

    match &stmts[1] {
        DdlStatement::AlterTableSetNotNull { table, column, .. } => {
            assert_eq!(table, "products");
            assert_eq!(column, "title");
        }
        other => panic!("Expected AlterTableSetNotNull, got {:?}", other),
    }
}

#[test]
fn test_parse_drop_truncate_vacuum() {
    let sql = r#"
        DROP TABLE IF EXISTS old_logs CASCADE;
        TRUNCATE TABLE sessions;
        VACUUM FULL accounts;
        DROP INDEX CONCURRENTLY idx_old_tokens;
    "#;
    let stmts = DdlParser::parse_sql(sql).expect("Parsing should succeed");
    assert_eq!(stmts.len(), 4);

    match &stmts[0] {
        DdlStatement::DropTable { table, cascade, .. } => {
            assert_eq!(table, "old_logs");
            assert!(*cascade);
        }
        other => panic!("Expected DropTable, got {:?}", other),
    }

    match &stmts[1] {
        DdlStatement::TruncateTable { table, .. } => {
            assert_eq!(table, "sessions");
        }
        other => panic!("Expected TruncateTable, got {:?}", other),
    }

    match &stmts[2] {
        DdlStatement::VacuumFull { table, .. } => {
            assert_eq!(table.as_deref(), Some("accounts"));
        }
        other => panic!("Expected VacuumFull, got {:?}", other),
    }

    match &stmts[3] {
        DdlStatement::DropIndex { index_name, concurrently, .. } => {
            assert_eq!(index_name, "idx_old_tokens");
            assert!(*concurrently);
        }
        other => panic!("Expected DropIndex, got {:?}", other),
    }
}
