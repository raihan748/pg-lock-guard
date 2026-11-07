//! SQL DDL Parser producing AST statements.

use crate::ast::lexer::Lexer;
use crate::ast::statements::{ConstraintKind, DdlStatement};
use crate::ast::token::{Token, TokenType};

pub struct DdlParser {
    tokens: Vec<Token>,
    pos: usize,
}

impl DdlParser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse_sql(sql: &str) -> Result<Vec<DdlStatement>, String> {
        let mut lexer = Lexer::new(sql);
        let tokens = lexer.tokenize()?;
        let mut parser = DdlParser::new(tokens);
        Ok(parser.parse_all())
    }

    pub fn parse_all(&mut self) -> Vec<DdlStatement> {
        let mut statements = Vec::new();

        while !self.is_at_end() {
            // Skip semicolons
            if self.check(&TokenType::Semicolon) {
                self.advance();
                continue;
            }

            let start_pos = self.pos;
            let start_line = self.peek().line;

            // Collect tokens until semicolon or EOF
            let stmt_tokens = self.collect_statement_tokens();
            if stmt_tokens.is_empty() {
                continue;
            }

            let mut sub_parser = DdlParser::new(stmt_tokens.clone());
            if let Some(stmt) = sub_parser.parse_single_statement() {
                statements.push(stmt);
            } else {
                // Raw statement fallback
                let raw_text = stmt_tokens
                    .iter()
                    .filter(|t| t.token_type != TokenType::Eof && t.token_type != TokenType::Semicolon)
                    .map(|t| t.lexeme.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                statements.push(DdlStatement::RawStatement {
                    raw: raw_text,
                    line: start_line,
                });
            }

            let _ = start_pos;
        }

        statements
    }

    fn collect_statement_tokens(&mut self) -> Vec<Token> {
        let mut result = Vec::new();
        while !self.is_at_end() {
            let t = self.advance();
            if t.token_type == TokenType::Semicolon {
                break;
            }
            if t.token_type == TokenType::Eof {
                break;
            }
            result.push(t);
        }
        result
    }

    fn parse_single_statement(&mut self) -> Option<DdlStatement> {
        if self.is_at_end() {
            return None;
        }

        let first = self.peek().clone();

        match &first.token_type {
            TokenType::Alter => self.parse_alter_table(),
            TokenType::Create => self.parse_create_index(),
            TokenType::Drop => self.parse_drop(),
            TokenType::Truncate => self.parse_truncate(),
            TokenType::Vacuum => self.parse_vacuum(),
            _ => None,
        }
    }

    fn parse_alter_table(&mut self) -> Option<DdlStatement> {
        let line = self.peek().line;
        self.consume(&TokenType::Alter)?;

        if !self.match_token(&TokenType::Table) {
            return None;
        }

        // Optional IF EXISTS
        if self.check(&TokenType::If) {
            self.advance();
            self.match_token(&TokenType::Exists);
        }

        let table = self.read_identifier()?;

        if self.is_at_end() {
            return None;
        }

        // Check the action
        if self.match_token(&TokenType::Add) {
            // ADD COLUMN or ADD CONSTRAINT or ADD FOREIGN KEY
            if self.match_token(&TokenType::Column) || (!self.check(&TokenType::Constraint) && !self.check(&TokenType::Foreign) && !self.check(&TokenType::Check) && !self.check(&TokenType::Unique) && !self.check(&TokenType::Primary)) {
                // ADD [COLUMN] [IF NOT EXISTS] col type [DEFAULT ...] [NOT NULL]
                if self.check(&TokenType::If) {
                    self.advance();
                    self.match_token(&TokenType::Not);
                    self.match_token(&TokenType::Exists);
                }

                let column = self.read_identifier()?;
                let mut type_parts = Vec::new();
                let mut default_val = None;
                let mut not_null = false;

                while !self.is_at_end() {
                    if self.check(&TokenType::Default) {
                        self.advance();
                        let mut def_parts = Vec::new();
                        while !self.is_at_end() && !self.check(&TokenType::Not) {
                            def_parts.push(self.advance().lexeme);
                        }
                        default_val = Some(def_parts.join(" "));
                    } else if self.check(&TokenType::Not) {
                        self.advance();
                        if self.match_token(&TokenType::Null) {
                            not_null = true;
                        }
                    } else {
                        type_parts.push(self.advance().lexeme);
                    }
                }

                let data_type = type_parts.join(" ");

                return Some(DdlStatement::AlterTableAddColumn {
                    table,
                    column,
                    data_type,
                    default: default_val,
                    not_null,
                    line,
                });
            }

            // ADD CONSTRAINT or table constraints
            let mut constraint_name = String::new();
            if self.match_token(&TokenType::Constraint) {
                if let Some(name) = self.read_identifier() {
                    constraint_name = name;
                }
            }

            // Constraint Kind
            let kind = if self.match_token(&TokenType::Foreign) {
                self.match_token(&TokenType::Key);
                let cols = self.read_parenthesized_identifiers();
                let col = cols.first().cloned().unwrap_or_else(|| "id".to_string());
                let mut ref_table = String::new();
                let mut ref_col = String::new();
                if self.match_token(&TokenType::References) {
                    if let Some(rt) = self.read_identifier() {
                        ref_table = rt;
                    }
                    let rcols = self.read_parenthesized_identifiers();
                    if let Some(rc) = rcols.first() {
                        ref_col = rc.clone();
                    }
                }
                ConstraintKind::ForeignKey {
                    column: col,
                    references_table: ref_table,
                    references_column: ref_col,
                }
            } else if self.match_token(&TokenType::Check) {
                let expr = self.read_parenthesized_raw();
                ConstraintKind::Check { expression: expr }
            } else if self.match_token(&TokenType::Unique) {
                let cols = self.read_parenthesized_identifiers();
                ConstraintKind::Unique { columns: cols }
            } else if self.match_token(&TokenType::Primary) {
                self.match_token(&TokenType::Key);
                let cols = self.read_parenthesized_identifiers();
                ConstraintKind::PrimaryKey { columns: cols }
            } else {
                ConstraintKind::Other("UNKNOWN".to_string())
            };

            // Check for NOT VALID
            let mut not_valid = false;
            while !self.is_at_end() {
                if self.match_token(&TokenType::Not) && self.match_token(&TokenType::Valid) {
                    not_valid = true;
                } else {
                    self.advance();
                }
            }

            if constraint_name.is_empty() {
                constraint_name = format!("{}_constraint", table);
            }

            return Some(DdlStatement::AlterTableAddConstraint {
                table,
                name: constraint_name,
                kind,
                not_valid,
                line,
            });
        }

        if self.match_token(&TokenType::Validate) {
            // VALIDATE CONSTRAINT <name>
            self.match_token(&TokenType::Constraint);
            let name = self.read_identifier().unwrap_or_else(|| "constraint".to_string());
            return Some(DdlStatement::AlterTableValidateConstraint { table, name, line });
        }

        if self.match_token(&TokenType::Drop) {
            // DROP COLUMN [IF EXISTS] <col>
            self.match_token(&TokenType::Column);
            if self.check(&TokenType::If) {
                self.advance();
                self.match_token(&TokenType::Exists);
            }
            let column = self.read_identifier().unwrap_or_else(|| "col".to_string());
            return Some(DdlStatement::AlterTableDropColumn { table, column, line });
        }

        if self.match_token(&TokenType::Alter) {
            // ALTER [COLUMN] <col> TYPE <new_type> OR SET NOT NULL
            self.match_token(&TokenType::Column);
            let column = self.read_identifier()?;

            if self.match_token(&TokenType::Type) {
                let mut type_parts = Vec::new();
                while !self.is_at_end() {
                    type_parts.push(self.advance().lexeme);
                }
                return Some(DdlStatement::AlterTableAlterColumnType {
                    table,
                    column,
                    new_type: type_parts.join(" "),
                    line,
                });
            }

            if self.match_token(&TokenType::Set) {
                if self.match_token(&TokenType::Not) && self.match_token(&TokenType::Null) {
                    return Some(DdlStatement::AlterTableSetNotNull { table, column, line });
                }
            }
        }

        None
    }

    fn parse_create_index(&mut self) -> Option<DdlStatement> {
        let line = self.peek().line;
        self.consume(&TokenType::Create)?;

        // Optional UNIQUE
        self.match_token(&TokenType::Unique);

        if !self.match_token(&TokenType::Index) {
            return None;
        }

        let concurrently = self.match_token(&TokenType::Concurrently);

        // Optional IF NOT EXISTS
        if self.check(&TokenType::If) {
            self.advance();
            self.match_token(&TokenType::Not);
            self.match_token(&TokenType::Exists);
        }

        let index_name = self.read_identifier().unwrap_or_else(|| "idx".to_string());

        if !self.match_token(&TokenType::On) {
            return None;
        }

        let table = self.read_identifier().unwrap_or_else(|| "tbl".to_string());

        // Skip optional USING btree / gin / gist
        if self.check_ident("USING") {
            self.advance();
            self.advance(); // index method
        }

        let columns = self.read_parenthesized_identifiers();

        Some(DdlStatement::CreateIndex {
            table,
            index_name,
            concurrently,
            columns,
            line,
        })
    }

    fn parse_drop(&mut self) -> Option<DdlStatement> {
        let line = self.peek().line;
        self.consume(&TokenType::Drop)?;

        if self.match_token(&TokenType::Index) {
            let concurrently = self.match_token(&TokenType::Concurrently);
            if self.check(&TokenType::If) {
                self.advance();
                self.match_token(&TokenType::Exists);
            }
            let index_name = self.read_identifier().unwrap_or_else(|| "idx".to_string());
            return Some(DdlStatement::DropIndex {
                index_name,
                concurrently,
                line,
            });
        }

        if self.match_token(&TokenType::Table) {
            if self.check(&TokenType::If) {
                self.advance();
                self.match_token(&TokenType::Exists);
            }
            let table = self.read_identifier().unwrap_or_else(|| "tbl".to_string());
            let mut cascade = false;
            while !self.is_at_end() {
                if self.match_token(&TokenType::Cascade) {
                    cascade = true;
                } else {
                    self.advance();
                }
            }
            return Some(DdlStatement::DropTable { table, cascade, line });
        }

        None
    }

    fn parse_truncate(&mut self) -> Option<DdlStatement> {
        let line = self.peek().line;
        self.consume(&TokenType::Truncate)?;
        self.match_token(&TokenType::Table);
        let table = self.read_identifier().unwrap_or_else(|| "tbl".to_string());
        Some(DdlStatement::TruncateTable { table, line })
    }

    fn parse_vacuum(&mut self) -> Option<DdlStatement> {
        let line = self.peek().line;
        self.consume(&TokenType::Vacuum)?;
        if self.match_token(&TokenType::Full) {
            let table = self.read_identifier();
            return Some(DdlStatement::VacuumFull { table, line });
        }
        None
    }

    fn read_identifier(&mut self) -> Option<String> {
        if self.is_at_end() {
            return None;
        }
        let t = self.peek();
        match &t.token_type {
            TokenType::Ident(name) => {
                let res = name.clone();
                self.advance();
                Some(res)
            }
            TokenType::Table | TokenType::Column | TokenType::Index => {
                let res = t.lexeme.clone();
                self.advance();
                Some(res)
            }
            _ => None,
        }
    }

    fn read_parenthesized_identifiers(&mut self) -> Vec<String> {
        let mut idents = Vec::new();
        if !self.match_token(&TokenType::LParen) {
            return idents;
        }

        while !self.is_at_end() && !self.check(&TokenType::RParen) {
            if let Some(id) = self.read_identifier() {
                idents.push(id);
            } else if self.check(&TokenType::Comma) {
                self.advance();
            } else {
                idents.push(self.advance().lexeme);
            }
        }

        self.match_token(&TokenType::RParen);
        idents
    }

    fn read_parenthesized_raw(&mut self) -> String {
        if !self.match_token(&TokenType::LParen) {
            return String::new();
        }
        let mut depth = 1;
        let mut parts = Vec::new();

        while !self.is_at_end() && depth > 0 {
            let t = self.advance();
            if t.token_type == TokenType::LParen {
                depth += 1;
                parts.push(t.lexeme);
            } else if t.token_type == TokenType::RParen {
                depth -= 1;
                if depth > 0 {
                    parts.push(t.lexeme);
                }
            } else {
                parts.push(t.lexeme);
            }
        }

        parts.join(" ")
    }

    fn check_ident(&self, name: &str) -> bool {
        if self.is_at_end() {
            return false;
        }
        if let TokenType::Ident(id) = &self.peek().token_type {
            id.eq_ignore_ascii_case(name)
        } else {
            false
        }
    }

    fn match_token(&mut self, expected: &TokenType) -> bool {
        if self.check(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn consume(&mut self, expected: &TokenType) -> Option<Token> {
        if self.check(expected) {
            Some(self.advance())
        } else {
            None
        }
    }

    fn check(&self, token_type: &TokenType) -> bool {
        if self.is_at_end() {
            return false;
        }
        &self.peek().token_type == token_type
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        if !self.is_at_end() {
            self.pos += 1;
        }
        self.tokens[self.pos - 1].clone()
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.tokens.len() || self.peek().token_type == TokenType::Eof
    }
}
