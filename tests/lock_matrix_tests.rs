use pg_lock_guard::locks::{
    all_pg_lock_modes, mysql_lock_conflicts, pg_conflicting_modes, pg_lock_conflicts,
    MySqlLockMode, PgLockMode,
};

#[test]
fn test_pg_lock_mode_conflict_symmetry() {
    let modes = all_pg_lock_modes();
    for &m1 in &modes {
        for &m2 in &modes {
            let forward = pg_lock_conflicts(m1, m2);
            let reverse = pg_lock_conflicts(m2, m1);
            assert_eq!(
                forward, reverse,
                "Lock conflict symmetry violated for {:?} and {:?}",
                m1, m2
            );
        }
    }
}

#[test]
fn test_pg_access_exclusive_conflicts_all() {
    let modes = all_pg_lock_modes();
    let ae = PgLockMode::AccessExclusive;

    for &mode in &modes {
        assert!(
            pg_lock_conflicts(ae, mode),
            "ACCESS EXCLUSIVE must conflict with {:?}",
            mode
        );
        assert!(
            pg_lock_conflicts(mode, ae),
            "{:?} must conflict with ACCESS EXCLUSIVE",
            mode
        );
    }

    let conflicting = pg_conflicting_modes(ae);
    assert_eq!(conflicting.len(), 8);
}

#[test]
fn test_pg_share_lock_conflicts() {
    let share = PgLockMode::Share;

    // SHARE conflicts with: RowExclusive (INSERT/UPDATE/DELETE), ShareUpdateExclusive, ShareRowExclusive, Exclusive, AccessExclusive
    assert!(pg_lock_conflicts(share, PgLockMode::RowExclusive));
    assert!(pg_lock_conflicts(share, PgLockMode::ShareUpdateExclusive));
    assert!(pg_lock_conflicts(share, PgLockMode::ShareRowExclusive));
    assert!(pg_lock_conflicts(share, PgLockMode::Exclusive));
    assert!(pg_lock_conflicts(share, PgLockMode::AccessExclusive));

    // SHARE does NOT conflict with: AccessShare (SELECT), RowShare, or another Share!
    assert!(!pg_lock_conflicts(share, PgLockMode::AccessShare));
    assert!(!pg_lock_conflicts(share, PgLockMode::RowShare));
    assert!(!pg_lock_conflicts(share, PgLockMode::Share));
}

#[test]
fn test_mysql_lock_modes() {
    assert!(!mysql_lock_conflicts(MySqlLockMode::None, MySqlLockMode::Exclusive));
    assert!(!mysql_lock_conflicts(MySqlLockMode::Shared, MySqlLockMode::Shared));
    assert!(mysql_lock_conflicts(MySqlLockMode::Shared, MySqlLockMode::Exclusive));
    assert!(mysql_lock_conflicts(MySqlLockMode::MdlExclusive, MySqlLockMode::Shared));
}
