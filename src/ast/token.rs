//! Token definitions for SQL DDL lexer.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenType {
    // Keywords
    Alter,
    Table,
    Add,
    Column,
    Drop,
    Constraint,
    Foreign,
    Key,
    References,
    Check,
    Unique,
    Primary,
    Index,
    Create,
    Concurrently,
    Not,
    Valid,
    Validate,
    Vacuum,
    Full,
    Set,
    Default,
    Type,
    Truncate,
    Cascade,
    Null,
    On,
    If,
    Exists,
    Is,

    // Literals & Identifiers
    Ident(String),
    StringLiteral(String),
    Number(String),

    // Symbols & Punctuation
    Semicolon,
    Comma,
    LParen,
    RParen,
    Dot,
    Equals,
    Other(char),

    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub token_type: TokenType,
    pub lexeme: String,
    pub line: usize,
    pub column: usize,
}

impl Token {
    pub fn new(token_type: TokenType, lexeme: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            token_type,
            lexeme: lexeme.into(),
            line,
            column,
        }
    }
}

impl fmt::Display for TokenType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenType::Alter => write!(f, "ALTER"),
            TokenType::Table => write!(f, "TABLE"),
            TokenType::Add => write!(f, "ADD"),
            TokenType::Column => write!(f, "COLUMN"),
            TokenType::Drop => write!(f, "DROP"),
            TokenType::Constraint => write!(f, "CONSTRAINT"),
            TokenType::Foreign => write!(f, "FOREIGN"),
            TokenType::Key => write!(f, "KEY"),
            TokenType::References => write!(f, "REFERENCES"),
            TokenType::Check => write!(f, "CHECK"),
            TokenType::Unique => write!(f, "UNIQUE"),
            TokenType::Primary => write!(f, "PRIMARY"),
            TokenType::Index => write!(f, "INDEX"),
            TokenType::Create => write!(f, "CREATE"),
            TokenType::Concurrently => write!(f, "CONCURRENTLY"),
            TokenType::Not => write!(f, "NOT"),
            TokenType::Valid => write!(f, "VALID"),
            TokenType::Validate => write!(f, "VALIDATE"),
            TokenType::Vacuum => write!(f, "VACUUM"),
            TokenType::Full => write!(f, "FULL"),
            TokenType::Set => write!(f, "SET"),
            TokenType::Default => write!(f, "DEFAULT"),
            TokenType::Type => write!(f, "TYPE"),
            TokenType::Truncate => write!(f, "TRUNCATE"),
            TokenType::Cascade => write!(f, "CASCADE"),
            TokenType::Null => write!(f, "NULL"),
            TokenType::On => write!(f, "ON"),
            TokenType::If => write!(f, "IF"),
            TokenType::Exists => write!(f, "EXISTS"),
            TokenType::Is => write!(f, "IS"),
            TokenType::Ident(s) => write!(f, "Ident({})", s),
            TokenType::StringLiteral(s) => write!(f, "'{}'", s),
            TokenType::Number(s) => write!(f, "{}", s),
            TokenType::Semicolon => write!(f, ";"),
            TokenType::Comma => write!(f, ","),
            TokenType::LParen => write!(f, "("),
            TokenType::RParen => write!(f, ")"),
            TokenType::Dot => write!(f, "."),
            TokenType::Equals => write!(f, "="),
            TokenType::Other(c) => write!(f, "{}", c),
            TokenType::Eof => write!(f, "<EOF>"),
        }
    }
}
