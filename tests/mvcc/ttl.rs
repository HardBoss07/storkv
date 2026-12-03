use crate::common;
use std::time::Duration;
use storkv_core::{CompactionStyle, Durability, Retention, ScopeOptions};

#[test]
fn test_wall_clock_ttl_read_invisibility() {
    let mut temp = common::TempDb::new("mvcc_ttl");
    let db = temp.db();

    let scope = db
        .create_scope(
            "ttl_scope",
            ScopeOptions {
                durability: Durability::StrictFsync,
                retention: Retention::Ttl {
                    default_ttl: Duration::from_millis(50),
                    compaction_style: CompactionStyle::Fifo,
                },
                prefix_bloom_len: None,
                storage_mode: storkv_core::StorageMode::Disk,
                ..ScopeOptions::default()
            },
        )
        .unwrap();

    db.put_with_ttl(
        &scope,
        b"ephemeral",
        b"temp_data",
        Duration::from_millis(30),
    )
    .unwrap();

    let value_before = db.get(&scope, b"ephemeral").unwrap();
    assert!(value_before.is_some());

    std::thread::sleep(Duration::from_millis(60));

    let value_after = db.get(&scope, b"ephemeral").unwrap();
    assert!(
        value_after.is_none(),
        "Expired TTL entry must be completely invisible to reads"
    );

    temp.close();
}

#[test]
fn test_expired_ttl_entry_does_not_hide_permanent_keys_in_same_sstable() {
    let mut temp = common::TempDb::new("mvcc_ttl_same_sst");
    let db = temp.db();
    let scope = db
        .create_scope("mixed_ttl_scope", ScopeOptions::default())
        .unwrap();

    db.put(&scope, b"permanent", b"keep_me").unwrap();
    db.put_with_ttl(&scope, b"ephemeral", b"drop_me", Duration::from_millis(30))
        .unwrap();

    let scope_arc = db
        .inner()
        .scopes
        .read()
        .get(&scope.scope_id)
        .cloned()
        .unwrap();
    db.inner().flush_scope_memtable(&scope_arc).unwrap();

    std::thread::sleep(Duration::from_millis(60));

    assert!(
        db.get(&scope, b"ephemeral").unwrap().is_none(),
        "expired TTL entry must be invisible"
    );
    let permanent = db.get(&scope, b"permanent").unwrap();
    assert_eq!(
        permanent.as_deref(),
        Some(b"keep_me".as_slice()),
        "an expired TTL entry must not hide a permanent key in the same SSTable"
    );

    temp.close();
}
