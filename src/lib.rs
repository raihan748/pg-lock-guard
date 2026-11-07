//! pg-lock-guard
//!
//! Static DDL migration analyzer detecting dangerous ACCESS EXCLUSIVE locks
//! with zero-downtime rewrite advice for PostgreSQL and MySQL.

pub mod analyzer;
pub mod ast;
pub mod locks;
pub mod reporter;

pub use analyzer::{DangerLevel, MigrationAnalyzer, MigrationReport, RewriteAdvisor, StatementFinding};
pub use ast::{ConstraintKind, DdlParser, DdlStatement, Lexer, Token, TokenType};
pub use locks::{MySqlLockMode, PgLockMode, pg_conflicting_modes, pg_lock_conflicts};
pub use reporter::{JsonReporter, TerminalReporter};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
