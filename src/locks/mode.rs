//! Lock mode definitions for PostgreSQL and MySQL.

use serde::{Deserialize, Serialize};
use std::fmt;

/// PostgreSQL table-level lock modes in order of strength (1 to 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PgLockMode {
    AccessShare = 1,
    RowShare = 2,
    RowExclusive = 3,
    ShareUpdateExclusive = 4,
    Share = 5,
    ShareRowExclusive = 6,
    Exclusive = 7,
    AccessExclusive = 8,
}

impl PgLockMode {
    pub fn name(&self) -> &'static str {
        match self {
            PgLockMode::AccessShare => "ACCESS SHARE",
            PgLockMode::RowShare => "ROW SHARE",
            PgLockMode::RowExclusive => "ROW EXCLUSIVE",
            PgLockMode::ShareUpdateExclusive => "SHARE UPDATE EXCLUSIVE",
            PgLockMode::Share => "SHARE",
            PgLockMode::ShareRowExclusive => "SHARE ROW EXCLUSIVE",
            PgLockMode::Exclusive => "EXCLUSIVE",
            PgLockMode::AccessExclusive => "ACCESS EXCLUSIVE",
        }
    }

    pub fn level(&self) -> u8 {
        *self as u8
    }

    /// Whether this lock mode blocks concurrent read queries (SELECT / ACCESS SHARE).
    /// In PostgreSQL, ONLY ACCESS EXCLUSIVE conflicts with ACCESS SHARE.
    pub fn blocks_reads(&self) -> bool {
        matches!(self, PgLockMode::AccessExclusive)
    }

    /// Whether this lock mode blocks concurrent write queries (INSERT, UPDATE, DELETE / ROW EXCLUSIVE).
    pub fn blocks_writes(&self) -> bool {
        matches!(
            self,
            PgLockMode::Share
                | PgLockMode::ShareRowExclusive
                | PgLockMode::Exclusive
                | PgLockMode::AccessExclusive
        )
    }

    /// Returns human-readable description of what this lock mode restricts.
    pub fn impact_description(&self) -> &'static str {
        match self {
            PgLockMode::AccessShare => "Non-blocking: allows all reads and writes; conflicts only with ACCESS EXCLUSIVE.",
            PgLockMode::RowShare => "Allows reads and concurrent writes; used by SELECT FOR UPDATE / FOR SHARE.",
            PgLockMode::RowExclusive => "Acquired by INSERT, UPDATE, DELETE; allows concurrent reads and writes.",
            PgLockMode::ShareUpdateExclusive => "Protects schema against concurrent DDL / VACUUM; allows concurrent reads and writes.",
            PgLockMode::Share => "Blocks all concurrent writes (INSERT/UPDATE/DELETE); allows concurrent reads.",
            PgLockMode::ShareRowExclusive => "Blocks writes and concurrent data queries requiring SHARE or higher; allows reads.",
            PgLockMode::Exclusive => "Blocks writes and concurrent reads with ROW SHARE; allows simple SELECT reads.",
            PgLockMode::AccessExclusive => "Blocks ALL concurrent queries (both reads and writes). Full table lockout.",
        }
    }
}

impl fmt::Display for PgLockMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// MySQL table and metadata lock modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MySqlLockMode {
    None,
    Shared,
    Exclusive,
    MdlExclusive, // Metadata Lock (MDL) Exclusive
}

impl MySqlLockMode {
    pub fn name(&self) -> &'static str {
        match self {
            MySqlLockMode::None => "NONE",
            MySqlLockMode::Shared => "SHARED READ",
            MySqlLockMode::Exclusive => "EXCLUSIVE WRITE",
            MySqlLockMode::MdlExclusive => "METADATA LOCK EXCLUSIVE",
        }
    }

    pub fn blocks_reads(&self) -> bool {
        matches!(self, MySqlLockMode::Exclusive | MySqlLockMode::MdlExclusive)
    }

    pub fn blocks_writes(&self) -> bool {
        matches!(self, MySqlLockMode::Shared | MySqlLockMode::Exclusive | MySqlLockMode::MdlExclusive)
    }
}

impl fmt::Display for MySqlLockMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}
