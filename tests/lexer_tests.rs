use pg_lock_guard::ast::{Lexer, TokenType};

#[test]
fn test_lexer_simple_ddl() {
    let sql = "ALTER TABLE users ADD COLUMN email VARCHAR(255) NOT NULL;";
    let mut lexer = Lexer::new(sql);
    let tokens = lexer.tokenize().expect("Tokenization should succeed");

    assert_eq!(tokens[0].token_type, TokenType::Alter);
    assert_eq!(tokens[1].token_type, TokenType::Table);
    assert_eq!(tokens[2].token_type, TokenType::Ident("users".to_string()));
    assert_eq!(tokens[3].token_type, TokenType::Add);
    assert_eq!(tokens[4].token_type, TokenType::Column);
    assert_eq!(tokens[5].token_type, TokenType::Ident("email".to_string()));
}

#[test]
fn test_lexer_comments_and_whitespace() {
    let sql = r#"
        -- Header comment explaining migration
        ALTER TABLE accounts
        /* Multi-line comment
           blocking lock note */
        DROP COLUMN old_secret; -- trailing comment
    "#;
    let mut lexer = Lexer::new(sql);
    let tokens = lexer.tokenize().expect("Tokenization should succeed");

    let keywords: Vec<String> = tokens
        .iter()
        .filter(|t| t.token_type != TokenType::Eof && t.token_type != TokenType::Semicolon)
        .map(|t| t.lexeme.clone())
        .collect();

    assert_eq!(keywords, vec!["ALTER", "TABLE", "accounts", "DROP", "COLUMN", "old_secret"]);
}

#[test]
fn test_lexer_quoted_identifiers_and_strings() {
    let sql = r#"ALTER TABLE "order_items" ADD COLUMN status VARCHAR DEFAULT 'pending';"#;
    let mut lexer = Lexer::new(sql);
    let tokens = lexer.tokenize().expect("Tokenization should succeed");

    assert_eq!(tokens[2].token_type, TokenType::Ident("order_items".to_string()));
    let has_string = tokens.iter().any(|t| match &t.token_type {
        TokenType::StringLiteral(s) => s == "pending",
        _ => false,
    });
    assert!(has_string);
}

#[test]
fn test_lexer_multi_statement_semicolons() {
    let sql = "CREATE INDEX CONCURRENTLY idx_1 ON t1(c1); CREATE INDEX CONCURRENTLY idx_2 ON t2(c2);";
    let mut lexer = Lexer::new(sql);
    let tokens = lexer.tokenize().expect("Tokenization should succeed");

    let semicolon_count = tokens.iter().filter(|t| t.token_type == TokenType::Semicolon).count();
    assert_eq!(semicolon_count, 2);
}

#[test]
fn test_lexer_complex_types_and_defaults() {
    let sql = "ALTER TABLE metrics ADD COLUMN score NUMERIC(10, 2) DEFAULT 0.00 NOT NULL;";
    let mut lexer = Lexer::new(sql);
    let tokens = lexer.tokenize().expect("Tokenization should succeed");

    let has_number = tokens.iter().any(|t| match &t.token_type {
        TokenType::Number(n) => n == "10" || n == "2" || n == "0.00",
        _ => false,
    });
    assert!(has_number);
}
