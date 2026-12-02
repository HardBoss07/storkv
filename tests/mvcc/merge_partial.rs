use crate::common;
use bytes::Bytes;
use storkv_core::mvcc::{DefaultMergeOperator, MergeOp, MergeOperator};

fn default_scope() -> storkv_core::ScopeHandle {
    storkv_core::ScopeHandle {
        scope_id: 0,
        name: "default".to_owned(),
    }
}

#[test]
fn partial_merge_matches_full_merge_for_all_associative_variants() {
    let operator = DefaultMergeOperator;
    let cases: Vec<(Option<&[u8]>, MergeOp, MergeOp)> = vec![
        (None, MergeOp::CounterAdd(5), MergeOp::CounterAdd(-2)),
        (Some(b"10"), MergeOp::CounterAdd(5), MergeOp::CounterAdd(-2)),
        (None, MergeOp::MaxI64(-20), MergeOp::MaxI64(-5)),
        (Some(b"15"), MergeOp::MaxI64(8), MergeOp::MaxI64(12)),
        (None, MergeOp::MinI64(-5), MergeOp::MinI64(-20)),
        (Some(b"-30"), MergeOp::MinI64(-5), MergeOp::MinI64(-20)),
        (None, MergeOp::BitOr(0b0101), MergeOp::BitOr(0b0011)),
        (Some(b"8"), MergeOp::BitOr(0b0101), MergeOp::BitOr(0b0011)),
        (None, MergeOp::BitAnd(0b1100), MergeOp::BitAnd(0b1010)),
        (
            Some(b"15"),
            MergeOp::BitAnd(0b1100),
            MergeOp::BitAnd(0b1010),
        ),
        (
            Some(b"ab"),
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"cd"),
                max_len: None,
            },
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"ef"),
                max_len: Some(4),
            },
        ),
        (
            Some(b"abcdef"),
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"gh"),
                max_len: Some(6),
            },
            MergeOp::AppendBytes {
                data: Bytes::from_static(b"ij"),
                max_len: Some(4),
            },
        ),
    ];

    for (base, left, right) in cases {
        let mut temp = common::TempDb::new("partial_encode");
        let db = temp.db();
        let scope = default_scope();
        db.merge(&scope, b"l", left.clone()).unwrap();
        db.merge(&scope, b"r", right.clone()).unwrap();
        let left_bytes = db
            .inner()
            .scopes
            .read()
            .get(&0)
            .unwrap()
            .get_versions(b"l", u64::MAX.into(), 0.into())
            .unwrap()[0]
            .1
            .clone();
        let right_bytes = db
            .inner()
            .scopes
            .read()
            .get(&0)
            .unwrap()
            .get_versions(b"r", u64::MAX.into(), 0.into())
            .unwrap()[0]
            .1
            .clone();
        temp.close();

        let expected = operator
            .full_merge(b"k", base, &[left_bytes.clone(), right_bytes.clone()])
            .unwrap();
        let folded = operator
            .partial_merge(b"k", &left_bytes, &right_bytes)
            .expect("associative operands must fold");
        let actual = operator.full_merge(b"k", base, &[folded]).unwrap();
        assert_eq!(actual, expected, "mismatch for {left:?} + {right:?}");
    }
}

#[test]
fn scans_resolve_uncompacted_merge_operands() {
    let temp = common::TempDb::new("mvcc_scan_merge");
    let db = temp.db();
    let scope = default_scope();

    db.merge(&scope, b"operand_only", MergeOp::CounterAdd(4))
        .unwrap();
    db.merge(&scope, b"operand_only", MergeOp::CounterAdd(6))
        .unwrap();
    db.put(&scope, b"with_base", b"10").unwrap();
    db.merge(&scope, b"with_base", MergeOp::CounterAdd(7))
        .unwrap();

    assert_eq!(
        db.get(&scope, b"operand_only").unwrap().unwrap().as_ref(),
        b"10"
    );
    assert_eq!(
        db.get(&scope, b"with_base").unwrap().unwrap().as_ref(),
        b"17"
    );

    let scanned: Vec<(Vec<u8>, Vec<u8>)> = db
        .scan(&scope, None::<&[u8]>, None::<&[u8]>)
        .unwrap()
        .into_iter()
        .map(|(key, value)| (key.to_vec(), value.to_vec()))
        .collect();
    assert_eq!(
        scanned,
        vec![
            (b"operand_only".to_vec(), b"10".to_vec()),
            (b"with_base".to_vec(), b"17".to_vec()),
        ],
        "full scans must resolve merge operands like point reads"
    );

    let prefixed: Vec<(Vec<u8>, Vec<u8>)> = db
        .scan_prefix(&scope, b"with_")
        .unwrap()
        .into_iter()
        .map(|(key, value)| (key.to_vec(), value.to_vec()))
        .collect();
    assert_eq!(
        prefixed,
        vec![(b"with_base".to_vec(), b"17".to_vec())],
        "prefix scans must resolve merge operands like point reads"
    );
}
