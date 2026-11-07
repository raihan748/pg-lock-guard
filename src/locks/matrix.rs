//! Lock conflict matrix for PostgreSQL (8x8) and MySQL.

use crate::locks::mode::{MySqlLockMode, PgLockMode};

/// Official PostgreSQL 8x8 lock conflict table.
/// Rows = requested mode (1..8), Columns = currently held mode (1..8).
/// Lock mode indices (0-based):
/// 0: AccessShare
/// 1: RowShare
/// 2: RowExclusive
/// 3: ShareUpdateExclusive
/// 4: Share
/// 5: ShareRowExclusive
/// 6: Exclusive
/// 7: AccessExclusive
const PG_CONFLICT_MATRIX: [[bool; 8]; 8] = [
    // AccessShare: conflicts only with AccessExclusive
    [false, false, false, false, false, false, false, true],
    // RowShare: conflicts with Exclusive, AccessExclusive
    [false, false, false, false, false, false, true,  true],
    // RowExclusive: conflicts with Share, ShareRowExclusive, Exclusive, AccessExclusive
    [false, false, false, false, true,  true,  true,  true],
    // ShareUpdateExclusive: conflicts with ShareUpdateExclusive, Share, ShareRowExclusive, Exclusive, AccessExclusive
    [false, false, false, true,  true,  true,  true,  true],
    // Share: conflicts with RowExclusive, ShareUpdateExclusive, ShareRowExclusive, Exclusive, AccessExclusive
    [false, false, true,  true,  false, true,  true,  true],
    // ShareRowExclusive: conflicts with RowExclusive, ShareUpdateExclusive, Share, ShareRowExclusive, Exclusive, AccessExclusive
    [false, false, true,  true,  true,  true,  true,  true],
    // Exclusive: conflicts with RowShare, RowExclusive, ShareUpdateExclusive, Share, ShareRowExclusive, Exclusive, AccessExclusive
    [false, true,  true,  true,  true,  true,  true,  true],
    // AccessExclusive: conflicts with all 8 modes
    [true,  true,  true,  true,  true,  true,  true,  true],
];

/// Computes whether two PostgreSQL table lock modes conflict.
/// The conflict relationship is symmetric: `pg_lock_conflicts(a, b) == pg_lock_conflicts(b, a)`.
pub fn pg_lock_conflicts(held: PgLockMode, requested: PgLockMode) -> bool {
    let r_idx = (requested as usize) - 1;
    let h_idx = (held as usize) - 1;
    PG_CONFLICT_MATRIX[r_idx][h_idx]
}

/// Computes whether two MySQL table/metadata lock modes conflict.
pub fn mysql_lock_conflicts(held: MySqlLockMode, requested: MySqlLockMode) -> bool {
    match (held, requested) {
        (MySqlLockMode::None, _) | (_, MySqlLockMode::None) => false,
        (MySqlLockMode::Shared, MySqlLockMode::Shared) => false,
        (MySqlLockMode::Shared, MySqlLockMode::Exclusive) => true,
        (MySqlLockMode::Shared, MySqlLockMode::MdlExclusive) => true,
        (MySqlLockMode::Exclusive, _) => true,
        (MySqlLockMode::MdlExclusive, _) => true,
    }
}

/// Returns the full list of all 8 PostgreSQL lock modes.
pub fn all_pg_lock_modes() -> [PgLockMode; 8] {
    [
        PgLockMode::AccessShare,
        PgLockMode::RowShare,
        PgLockMode::RowExclusive,
        PgLockMode::ShareUpdateExclusive,
        PgLockMode::Share,
        PgLockMode::ShareRowExclusive,
        PgLockMode::Exclusive,
        PgLockMode::AccessExclusive,
    ]
}

/// Returns list of all lock modes that conflict with the given mode.
pub fn pg_conflicting_modes(mode: PgLockMode) -> Vec<PgLockMode> {
    all_pg_lock_modes()
        .into_iter()
        .filter(|&other| pg_lock_conflicts(mode, other))
        .collect()
}
