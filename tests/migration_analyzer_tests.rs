use pg_lock_guard::analyzer::{DangerLevel, MigrationAnalyzer};
use pg_lock_guard::ast::DdlParser;

#[test]
fn test_analyzer_detects_non_concurrent_index() {
    let sql = "CREATE INDEX idx_users_created ON users (created_at);";
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let analyzer = MigrationAnalyzer::new("postgres", 16);
    let report = analyzer.analyze_statements("migration_001.sql", &stmts);

    assert_eq!(report.high_count, 1);
    assert_eq!(report.highest_danger, DangerLevel::High);
    assert!(!report.is_safe_for_production);
    assert_eq!(report.findings[0].rule_id, "PG-001");
    assert!(report.findings[0].blocks_writes);
}

#[test]
fn test_analyzer_detects_unvalidated_foreign_key() {
    let sql = "ALTER TABLE orders ADD CONSTRAINT fk_user FOREIGN KEY (user_id) REFERENCES users(id);";
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let analyzer = MigrationAnalyzer::new("postgres", 16);
    let report = analyzer.analyze_statements("migration_002.sql", &stmts);

    assert_eq!(report.critical_count, 1);
    assert_eq!(report.highest_danger, DangerLevel::Critical);
    assert!(!report.is_safe_for_production);
    assert!(report.findings[0].blocks_reads);
    assert!(report.findings[0].blocks_writes);
}

#[test]
fn test_analyzer_detects_column_type_alteration() {
    let sql = "ALTER TABLE payments ALTER COLUMN amount TYPE NUMERIC(12, 4);";
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let analyzer = MigrationAnalyzer::new("postgres", 16);
    let report = analyzer.analyze_statements("migration_003.sql", &stmts);

    assert_eq!(report.critical_count, 1);
    assert_eq!(report.findings[0].rule_id, "PG-003");
    assert!(report.findings[0].table_rewrite);
}

#[test]
fn test_analyzer_passes_concurrent_operations() {
    let sql = r#"
        CREATE INDEX CONCURRENTLY idx_users_email ON users (email);
        ALTER TABLE orders ADD CONSTRAINT fk_orders_user FOREIGN KEY (user_id) REFERENCES users(id) NOT VALID;
        ALTER TABLE orders VALIDATE CONSTRAINT fk_orders_user;
        DROP INDEX CONCURRENTLY idx_old_search;
    "#;
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let analyzer = MigrationAnalyzer::new("postgres", 16);
    let report = analyzer.analyze_statements("safe_migration.sql", &stmts);

    assert_eq!(report.critical_count, 0);
    assert_eq!(report.high_count, 0);
    assert!(report.is_safe_for_production);
    assert_eq!(report.safe_count, 3);
    assert_eq!(report.low_count, 1); // NOT VALID constraint is low danger (brief metadata lock)
}

#[test]
fn test_analyzer_vacuum_full_and_truncate() {
    let sql = r#"
        TRUNCATE TABLE session_cache;
        VACUUM FULL analytics_events;
    "#;
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let analyzer = MigrationAnalyzer::new("postgres", 16);
    let report = analyzer.analyze_statements("maintenance.sql", &stmts);

    assert_eq!(report.critical_count, 2);
    assert!(!report.is_safe_for_production);
}

#[test]
fn test_analyzer_multi_statement_migration() {
    let sql = r#"
        -- Safe index
        CREATE INDEX CONCURRENTLY idx_acc_status ON accounts (status);
        -- Unsafe column type alteration
        ALTER TABLE accounts ALTER COLUMN balance TYPE NUMERIC(18, 2);
        -- Unsafe index
        CREATE INDEX idx_acc_created ON accounts (created_at);
    "#;
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let analyzer = MigrationAnalyzer::new("postgres", 16);
    let report = analyzer.analyze_statements("multi_statement.sql", &stmts);

    assert_eq!(report.total_statements, 3);
    assert_eq!(report.safe_count, 1);
    assert_eq!(report.critical_count, 1);
    assert_eq!(report.high_count, 1);
    assert_eq!(report.highest_danger, DangerLevel::Critical);
}
