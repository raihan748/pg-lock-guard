//! pg-lock-guard
//!
//! Static DDL migration analyzer detecting dangerous ACCESS EXCLUSIVE locks
//! with zero-downtime rewrite advice for PostgreSQL and MySQL.

pub mod ast;
pub mod locks;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
