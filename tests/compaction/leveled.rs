use crate::common;
use bytes::Bytes;
use std::sync::atomic::Ordering;
use std::time::Duration;
use storkv_core::compaction::leveled::apply_to_levels;
use storkv_core::manifest::SstFileMeta;
use storkv_core::{Durability, Retention, ScopeOptions};

#[test]
fn test_leveled_compaction_over_10k_keys() {
    let temp = common::TempDb::new("comp_bulk");
    let db = temp.db();
    let scope = db
        .create_scope(
            "bulk_scope",
            ScopeOptions {
                durability: Durability::Buffered {
                    sync_interval: Duration::from_millis(10),
                },
                retention: Retention::Permanent,
                prefix_bloom_len: Some(8),
                storage_mode: storkv_core::StorageMode::Disk,
                ..ScopeOptions::default()
            },
        )
        .unwrap();

    for batch in 0..4u64 {
        for index in 0..2500u64 {
            let id = batch * 2500 + index;
            db.put(&scope, format!("k:{id:05}"), format!("v:{id:05}"))
                .unwrap();
        }
        let scope_arc = db
            .inner()
            .scopes
            .read()
            .get(&scope.scope_id)
            .cloned()
            .unwrap();
        db.inner().flush_scope_memtable(&scope_arc).unwrap();
    }

    let scope_arc = db
        .inner()
        .scopes
        .read()
        .get(&scope.scope_id)
        .cloned()
        .unwrap();
    assert_eq!(scope_arc.sst_levels.read().get(&0).map(Vec::len), Some(4));

    db.compact().unwrap();

    assert!(
        db.telemetry()
            .compaction_bytes_written_total
            .load(Ordering::Relaxed)
            > 0
    );

    {
        let levels = scope_arc.sst_levels.read();
        assert_eq!(levels.get(&0).map(Vec::len), Some(0), "L0 must be drained");
        assert_eq!(
            levels.get(&1).map(Vec::len),
            Some(1),
            "L0 must merge into L1"
        );
    }

    let all_entries = db.scan_prefix(&scope, b"k:").unwrap();
    assert_eq!(all_entries.len(), 10_000);
    for id in [0u64, 1, 1234, 7777, 9999] {
        let key = format!("k:{id:05}");
        let value = db.get(&scope, key.as_bytes()).unwrap().unwrap();
        assert_eq!(value.as_ref(), format!("v:{id:05}").as_bytes());
    }
}

const fn file_meta(level: u8, file_num: u64) -> SstFileMeta {
    SstFileMeta {
        level,
        scope_id: 7,
        file_num,
        file_size: 1,
        min_seq: 1,
        max_seq: 1,
        max_expires_at_ms: 0,
        min_key: Bytes::from_static(b"a"),
        max_key: Bytes::from_static(b"z"),
    }
}

#[test]
fn compaction_keeps_l0_files_appended_after_source_selection() {
    let levels = parking_lot::RwLock::new(std::collections::BTreeMap::from([
        (0, vec![file_meta(0, 1), file_meta(0, 2)]),
        (1, vec![file_meta(1, 3)]),
    ]));
    let sources = vec![(0, file_meta(0, 1))];
    apply_to_levels(&levels, &sources, Some(file_meta(1, 4)));

    let levels = levels.read();
    let l0: Vec<u64> = levels[&0].iter().map(|file| file.file_num).collect();
    assert_eq!(l0, vec![2], "a concurrent L0 flush must survive");
    let l1: Vec<u64> = levels[&1].iter().map(|file| file.file_num).collect();
    drop(levels);
    assert_eq!(l1, vec![3, 4]);
}
