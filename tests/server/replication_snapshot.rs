use std::time::Duration;

use storkv_core::ScopeOptions;

#[test]
fn snapshot_removes_stale_keys_and_scopes_and_preserves_ttl() {
    let primary_temp = crate::common::TempDb::new("repl_snapshot_primary");
    let primary = primary_temp.db();
    let primary_shared = primary
        .create_scope("shared", ScopeOptions::default())
        .expect("create primary shared");
    let primary_empty = primary
        .create_scope("empty", ScopeOptions::default())
        .expect("create primary empty");
    primary
        .put(&primary_shared, b"keep", b"value")
        .expect("put keep");
    primary
        .put_with_ttl(&primary_shared, b"ttl", b"value", Duration::from_secs(3600))
        .expect("put ttl");
    primary
        .put(&primary_shared, b"extra", b"value")
        .expect("put extra");
    let (snapshot_seq, scopes, entries) = primary.replication_snapshot().expect("primary snapshot");
    assert!(
        scopes.contains(&primary_shared.scope_id),
        "snapshot must list live scopes"
    );
    assert!(
        scopes.contains(&primary_empty.scope_id),
        "snapshot must list empty scopes"
    );

    let replica_temp = crate::common::TempDb::new("repl_snapshot_replica");
    let replica = replica_temp.db();
    let replica_shared = replica
        .create_scope("shared", ScopeOptions::default())
        .expect("create replica shared");
    let replica_empty = replica
        .create_scope("empty", ScopeOptions::default())
        .expect("create replica empty");
    let stale_scope = replica
        .create_scope("stale", ScopeOptions::default())
        .expect("create stale scope");
    assert_eq!(replica_shared.scope_id, primary_shared.scope_id);
    assert_eq!(replica_empty.scope_id, primary_empty.scope_id);

    replica
        .put(&replica_shared, b"stale_key", b"stale")
        .expect("put stale key");
    replica
        .put(&stale_scope, b"stale", b"stale")
        .expect("put stale scope key");

    replica
        .apply_replication_snapshot(snapshot_seq, &scopes, &entries)
        .expect("apply snapshot");

    assert_eq!(
        replica
            .get(&replica_shared, b"keep")
            .expect("read keep")
            .as_deref(),
        Some(&b"value"[..])
    );
    assert!(
        replica
            .get(&replica_shared, b"stale_key")
            .expect("read stale key")
            .is_none(),
        "keys absent from the snapshot must be removed"
    );
    assert!(
        replica
            .get(&stale_scope, b"stale")
            .expect("read stale scope")
            .is_none(),
        "scopes absent from the snapshot must be dropped"
    );

    let now_ms = storkv_core::TimestampMs::now();
    let meta = replica
        .key_meta(&replica_shared, b"ttl")
        .expect("read ttl meta")
        .expect("ttl meta");
    assert!(
        meta.expires_at_ms > now_ms.get(),
        "snapshot must preserve the absolute expiry"
    );
    assert!(
        !replica
            .inner()
            .scopes
            .read()
            .get(&replica_empty.scope_id)
            .expect("empty scope")
            .is_dropped(),
        "empty scopes present in the snapshot must stay live"
    );
    assert_eq!(replica.newest_sequence(), snapshot_seq);
}
