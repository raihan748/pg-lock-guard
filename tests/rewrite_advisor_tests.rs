use pg_lock_guard::analyzer::RewriteAdvisor;
use pg_lock_guard::ast::DdlParser;

#[test]
fn test_rewrite_non_concurrent_index() {
    let sql = "CREATE INDEX idx_orders_customer ON orders (customer_id);";
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let advice = RewriteAdvisor::advise(&stmts[0]).expect("Should produce advice");

    assert!(advice.contains("CREATE INDEX CONCURRENTLY idx_orders_customer ON orders (customer_id);"));
}

#[test]
fn test_rewrite_foreign_key_constraint() {
    let sql = "ALTER TABLE orders ADD CONSTRAINT fk_user FOREIGN KEY (user_id) REFERENCES users(id);";
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let advice = RewriteAdvisor::advise(&stmts[0]).expect("Should produce advice");

    assert!(advice.contains("ALTER TABLE orders ADD CONSTRAINT fk_user FOREIGN KEY (user_id) REFERENCES users(id) NOT VALID;"));
    assert!(advice.contains("ALTER TABLE orders VALIDATE CONSTRAINT fk_user;"));
}

#[test]
fn test_rewrite_set_not_null_three_phase() {
    let sql = "ALTER TABLE users ALTER COLUMN email SET NOT NULL;";
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let advice = RewriteAdvisor::advise(&stmts[0]).expect("Should produce advice");

    assert!(advice.contains("CHECK (email IS NOT NULL) NOT VALID;"));
    assert!(advice.contains("VALIDATE CONSTRAINT chk_users_email_not_null;"));
    assert!(advice.contains("ALTER TABLE users ALTER COLUMN email SET NOT NULL;"));
}

#[test]
fn test_rewrite_drop_index_concurrently() {
    let sql = "DROP INDEX idx_old_items;";
    let stmts = DdlParser::parse_sql(sql).unwrap();
    let advice = RewriteAdvisor::advise(&stmts[0]).expect("Should produce advice");

    assert!(advice.contains("DROP INDEX CONCURRENTLY idx_old_items;"));
}
