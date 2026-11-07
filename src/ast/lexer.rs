//! SQL DDL Lexer.

use crate::ast::token::{Token, TokenType};

pub struct Lexer<'a> {
    input: &'a str,
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input,
            chars: input.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();

        while !self.is_at_end() {
            let start_line = self.line;
            let start_col = self.col;
            let c = self.peek();

            if c.is_whitespace() {
                self.advance();
                continue;
            }

            // Line comment: --
            if c == '-' && self.peek_ahead(1) == Some('-') {
                while !self.is_at_end() && self.peek() != '\n' {
                    self.advance();
                }
                continue;
            }

            // Block comment: /* ... */
            if c == '/' && self.peek_ahead(1) == Some('*') {
                self.advance(); // /
                self.advance(); // *
                while !self.is_at_end() {
                    if self.peek() == '*' && self.peek_ahead(1) == Some('/') {
                        self.advance();
                        self.advance();
                        break;
                    }
                    self.advance();
                }
                continue;
            }

            // String literal: '...'
            if c == '\'' {
                let s = self.read_string_literal()?;
                tokens.push(Token::new(TokenType::StringLiteral(s.clone()), format!("'{}'", s), start_line, start_col));
                continue;
            }

            // Quoted identifier: "..." or `...`
            if c == '"' || c == '`' {
                let quote_char = c;
                self.advance();
                let mut ident = String::new();
                while !self.is_at_end() && self.peek() != quote_char {
                    ident.push(self.advance());
                }
                if !self.is_at_end() && self.peek() == quote_char {
                    self.advance();
                }
                tokens.push(Token::new(TokenType::Ident(ident.clone()), ident, start_line, start_col));
                continue;
            }

            // Number literal
            if c.is_ascii_digit() {
                let mut num = String::new();
                while !self.is_at_end() && (self.peek().is_ascii_digit() || self.peek() == '.') {
                    num.push(self.advance());
                }
                tokens.push(Token::new(TokenType::Number(num.clone()), num, start_line, start_col));
                continue;
            }

            // Word / Keyword / Identifier
            if c.is_ascii_alphabetic() || c == '_' {
                let mut word = String::new();
                while !self.is_at_end() && (self.peek().is_ascii_alphanumeric() || self.peek() == '_') {
                    word.push(self.advance());
                }
                let token_type = Self::match_keyword(&word);
                tokens.push(Token::new(token_type, word, start_line, start_col));
                continue;
            }

            // Punctuation
            self.advance();
            let token_type = match c {
                ';' => TokenType::Semicolon,
                ',' => TokenType::Comma,
                '(' => TokenType::LParen,
                ')' => TokenType::RParen,
                '.' => TokenType::Dot,
                '=' => TokenType::Equals,
                other => TokenType::Other(other),
            };
            tokens.push(Token::new(token_type, c.to_string(), start_line, start_col));
        }

        tokens.push(Token::new(TokenType::Eof, "", self.line, self.col));
        Ok(tokens)
    }

    fn read_string_literal(&mut self) -> Result<String, String> {
        self.advance(); // consume opening quote
        let mut s = String::new();

        while !self.is_at_end() {
            let c = self.peek();
            if c == '\'' {
                if self.peek_ahead(1) == Some('\'') {
                    // Escaped quote: ''
                    s.push('\'');
                    self.advance();
                    self.advance();
                } else {
                    self.advance(); // consume closing quote
                    return Ok(s);
                }
            } else {
                s.push(self.advance());
            }
        }

        Err(format!("Unterminated string literal at line {}, col {}", self.line, self.col))
    }

    fn match_keyword(word: &str) -> TokenType {
        let upper = word.to_ascii_uppercase();
        match upper.as_str() {
            "ALTER" => TokenType::Alter,
            "TABLE" => TokenType::Table,
            "ADD" => TokenType::Add,
            "COLUMN" => TokenType::Column,
            "DROP" => TokenType::Drop,
            "CONSTRAINT" => TokenType::Constraint,
            "FOREIGN" => TokenType::Foreign,
            "KEY" => TokenType::Key,
            "REFERENCES" => TokenType::References,
            "CHECK" => TokenType::Check,
            "UNIQUE" => TokenType::Unique,
            "PRIMARY" => TokenType::Primary,
            "INDEX" => TokenType::Index,
            "CREATE" => TokenType::Create,
            "CONCURRENTLY" => TokenType::Concurrently,
            "NOT" => TokenType::Not,
            "VALID" => TokenType::Valid,
            "VALIDATE" => TokenType::Validate,
            "VACUUM" => TokenType::Vacuum,
            "FULL" => TokenType::Full,
            "SET" => TokenType::Set,
            "DEFAULT" => TokenType::Default,
            "TYPE" => TokenType::Type,
            "TRUNCATE" => TokenType::Truncate,
            "CASCADE" => TokenType::Cascade,
            "NULL" => TokenType::Null,
            "ON" => TokenType::On,
            "IF" => TokenType::If,
            "EXISTS" => TokenType::Exists,
            "IS" => TokenType::Is,
            _ => TokenType::Ident(word.to_string()),
        }
    }

    fn peek(&self) -> char {
        if self.pos >= self.chars.len() {
            '\0'
        } else {
            self.chars[self.pos]
        }
    }

    fn peek_ahead(&self, offset: usize) -> Option<char> {
        let idx = self.pos + offset;
        if idx >= self.chars.len() {
            None
        } else {
            Some(self.chars[idx])
        }
    }

    fn advance(&mut self) -> char {
        if self.pos >= self.chars.len() {
            return '\0';
        }
        let c = self.chars[self.pos];
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        c
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    pub fn input(&self) -> &'a str {
        self.input
    }
}
