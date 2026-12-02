use crate::common;
use bytes::Bytes;
use storkv_core::mvcc::MergeOp;
use storkv_core::{Db, DbOptions, ScopeHandle, ScopeOptions};

fn default_scope() -> ScopeHandle {
    ScopeHandle {
        scope_id: 0,
        name: "default".to_owned(),
    }
}

#[test]
fn test_merge_operator_resolution() {
    let mut temp = common::TempDb::new("mvcc_merge");
    let db = temp.db();

    let scope = db
        .create_scope("counter_scope", ScopeOptions::default())
        .unwrap();

    db.put(&scope, b"page_views", b"10").unwrap();

    db.merge(&scope, b"page_views", MergeOp::CounterAdd(5))
        .unwrap();
    db.merge(&scope, b"page_views", MergeOp::CounterAdd(20))
        .unwrap();

    let final_value = db.get(&scope, b"page_views").unwrap().unwrap();
    assert_eq!(final_value.as_ref(), b"35");

    temp.close();
}

#[test]
fn extended_merge_operators_resolve_and_persist() {
    let mut temp = common::TempDb::new("mvcc_extended_merge");
    let scope = default_scope();
    {
        let db = temp.db();

        // AppendBytes with max_len bound
        db.merge(
            &scope,
            b"log",
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"line1\n"),
                max_len: Some(12),
            },
        )
        .unwrap();
        db.flush().unwrap();
        db.merge(
            &scope,
            b"log",
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"line2\n"),
                max_len: Some(12),
            },
        )
        .unwrap();
        db.merge(
            &scope,
            b"log",
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"line3\n"),
                max_len: Some(12),
            },
        )
        .unwrap();
        assert_eq!(
            db.get(&scope, b"log").unwrap().as_deref(),
            Some(&b"line2\nline3\n"[..])
        );

        // Unbounded AppendBytes
        db.put(&scope, b"stream", b"head-").unwrap();
        db.merge(
            &scope,
            b"stream",
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"mid-"),
                max_len: None,
            },
        )
        .unwrap();
        db.merge(
            &scope,
            b"stream",
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"tail"),
                max_len: None,
            },
        )
        .unwrap();
        assert_eq!(
            db.get(&scope, b"stream").unwrap().as_deref(),
            Some(&b"head-mid-tail"[..])
        );

        // MaxI64 & MinI64
        db.merge(&scope, b"high", MergeOp::MaxI64(-10)).unwrap();
        db.flush().unwrap();
        db.merge(&scope, b"high", MergeOp::MaxI64(25)).unwrap();
        db.merge(&scope, b"high", MergeOp::MaxI64(12)).unwrap();
        assert_eq!(
            db.get(&scope, b"high").unwrap().as_deref(),
            Some(&b"25"[..])
        );

        db.merge(&scope, b"low", MergeOp::MinI64(50)).unwrap();
        db.flush().unwrap();
        db.merge(&scope, b"low", MergeOp::MinI64(-7)).unwrap();
        db.merge(&scope, b"low", MergeOp::MinI64(3)).unwrap();
        assert_eq!(db.get(&scope, b"low").unwrap().as_deref(), Some(&b"-7"[..]));

        // BitOr & BitAnd
        db.merge(&scope, b"flags", MergeOp::BitOr(0b0101)).unwrap();
        db.flush().unwrap();
        db.merge(&scope, b"flags", MergeOp::BitOr(0b1010)).unwrap();
        db.merge(&scope, b"flags", MergeOp::BitAnd(0b1100)).unwrap();
        assert_eq!(
            db.get(&scope, b"flags").unwrap().as_deref(),
            Some(&b"12"[..])
        );
    }

    temp.close();
    let db = Db::open(&temp.path, DbOptions::default()).unwrap();
    assert_eq!(
        db.get(&scope, b"log").unwrap().as_deref(),
        Some(&b"line2\nline3\n"[..])
    );
    assert_eq!(
        db.get(&scope, b"stream").unwrap().as_deref(),
        Some(&b"head-mid-tail"[..])
    );
    assert_eq!(
        db.get(&scope, b"high").unwrap().as_deref(),
        Some(&b"25"[..])
    );
    assert_eq!(db.get(&scope, b"low").unwrap().as_deref(), Some(&b"-7"[..]));
    assert_eq!(
        db.get(&scope, b"flags").unwrap().as_deref(),
        Some(&b"12"[..])
    );
}

#[test]
fn merge_operands_apply_once_across_reopen() {
    let mut temp = common::TempDb::new("mvcc_merge_reopen");
    let scope = default_scope();
    {
        let db = temp.db();
        db.merge(&scope, b"counter", MergeOp::CounterAdd(7))
            .unwrap();
        db.merge(&scope, b"counter", MergeOp::CounterAdd(5))
            .unwrap();
        assert_eq!(db.get(&scope, b"counter").unwrap().unwrap().as_ref(), b"12");
    }

    temp.close();
    let db = Db::open(&temp.path, DbOptions::default()).unwrap();
    assert_eq!(
        db.get(&scope, b"counter").unwrap().unwrap().as_ref(),
        b"12",
        "reopening must not apply flushed merge operands a second time"
    );
}

#[test]
fn repeated_empty_flushes_do_not_duplicate_merge_operands() {
    let temp = common::TempDb::new("mvcc_empty_flush_merge");
    let db = temp.db();
    let scope = default_scope();

    for _ in 0..4 {
        db.flush().unwrap();
    }

    db.merge(&scope, b"counter", MergeOp::CounterAdd(2))
        .unwrap();
    db.flush().unwrap();
    for _ in 0..4 {
        db.flush().unwrap();
    }

    db.merge(&scope, b"counter", MergeOp::CounterAdd(3))
        .unwrap();
    db.flush().unwrap();

    assert_eq!(
        db.get(&scope, b"counter").unwrap().unwrap().as_ref(),
        b"5",
        "empty flushes must not leave a queued copy that double-counts merges"
    );
    assert_eq!(
        db.scan(&scope, None::<&[u8]>, None::<&[u8]>).unwrap(),
        vec![(Bytes::from_static(b"counter"), Bytes::from_static(b"5"))]
    );
}
