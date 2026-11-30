use crate::common;
use std::time::Duration;
use storkv_core::{ScopeOptions, SequenceNumber, TimestampMs};

#[test]
fn test_snapshot_pin_bounds_gc_safe_seq_and_preserves_old_version() {
    let temp = common::TempDb::new("comp_snapshot_pin");
    let db = temp.db();
    let scope = db
        .create_scope("pinned_scope", ScopeOptions::default())
        .unwrap();

    db.put(&scope, b"pinned_key", b"old_value").unwrap();
    let pinned_seq = db
        .inner()
        .last_visible_seq
        .load(std::sync::atomic::Ordering::SeqCst);
    db.create_snapshot("release-pin").unwrap();

    db.put(&scope, b"pinned_key", b"new_value").unwrap();
    db.compact().unwrap();

    assert!(db.inner().gc_safe_seq() <= pinned_seq);

    let scope_arc = db
        .inner()
        .scopes
        .read()
        .get(&scope.scope_id)
        .cloned()
        .unwrap();
    let versions = scope_arc
        .get_versions(
            b"pinned_key",
            SequenceNumber::new(pinned_seq),
            TimestampMs::now(),
        )
        .unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].1.as_ref(), b"old_value");
}

#[test]
fn test_compaction_retains_expired_entry_pinned_by_snapshot() {
    let temp = common::TempDb::new("comp_snapshot_ttl");
    let db = temp.db();
    let scope = db
        .create_scope("ttl_pinned_scope", ScopeOptions::default())
        .unwrap();

    db.put_with_ttl(
        &scope,
        b"ttl_key",
        b"still_visible",
        Duration::from_millis(80),
    )
    .unwrap();
    let pinned_seq = db
        .inner()
        .last_visible_seq
        .load(std::sync::atomic::Ordering::SeqCst);
    let before_expiry = TimestampMs::now();
    db.create_snapshot("ttl-pin").unwrap();

    let scope_arc = db
        .inner()
        .scopes
        .read()
        .get(&scope.scope_id)
        .cloned()
        .unwrap();
    db.inner().flush_scope_memtable(&scope_arc).unwrap();
    for batch in 0..3 {
        db.put(&scope, format!("filler:{batch}").as_bytes(), b"x")
            .unwrap();
        db.inner().flush_scope_memtable(&scope_arc).unwrap();
    }

    std::thread::sleep(Duration::from_millis(120));
    db.compact().unwrap();

    let versions = scope_arc
        .get_versions(b"ttl_key", SequenceNumber::new(pinned_seq), before_expiry)
        .unwrap();
    assert_eq!(
        versions.len(),
        1,
        "compaction must not drop an expired entry that a pinned snapshot can still see"
    );
    assert_eq!(versions[0].1.as_ref(), b"still_visible");
}
