//! CLI integration tests.

#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    clippy::redundant_pub_crate,
    clippy::used_underscore_binding,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use std::sync::Arc;
use storkv_cli::CliRunner;
use storkv_core::{Db, DbOptions, ScopeHandle as CoreScopeHandle};
use storkv_server::Server;
use tokio::net::TcpListener;

mod common;

#[path = "cli/backup_cmds.rs"]
mod backup_cmds;
#[path = "cli/compact_cmds.rs"]
mod compact_cmds;
#[path = "cli/doctor.rs"]
mod doctor;
#[path = "cli/migrate_cmds.rs"]
mod migrate_cmds;
#[path = "cli/multi_uri.rs"]
mod multi_uri;

async fn spawn_test_server(prefix: &str) -> (Arc<Server>, String, common::TempDb) {
    let mut temp_db = common::TempDb::new(prefix);
    let server = Arc::new(Server::with_db(Arc::new(temp_db.db.take().unwrap())));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    let server_clone = server.clone();
    tokio::spawn(async move {
        server_clone
            .run_tcp_listener(listener, false)
            .await
            .unwrap();
    });

    (server, addr, temp_db)
}

#[tokio::test]
async fn test_cli_health_and_backup() {
    let (server, addr, temp_db) = spawn_test_server("cli_health_backup").await;

    // Healthcheck
    CliRunner::health(&addr).await.expect("Healthcheck failed");

    // Backup
    let backup_dir = temp_db.path.join("backups_out");
    CliRunner::backup(&addr, backup_dir.to_str().unwrap())
        .await
        .expect("Backup failed");

    assert!(backup_dir.exists());
    assert!(backup_dir.join("CURRENT").exists());

    server.shutdown_handle().send(()).unwrap();
}

#[tokio::test]
async fn test_cli_ycsb_smoke() {
    let (server, addr, _temp_db) = spawn_test_server("cli_ycsb").await;

    let summary_a = CliRunner::run_ycsb(&addr, "a", 20, 20)
        .await
        .expect("YCSB Workload A failed");
    assert_eq!(summary_a.workload, "a");
    assert_eq!(summary_a.total_ops, 40);

    let summary_b = CliRunner::run_ycsb(&addr, "b", 20, 20)
        .await
        .expect("YCSB Workload B failed");
    assert_eq!(summary_b.workload, "b");

    let summary_c = CliRunner::run_ycsb(&addr, "c", 20, 20)
        .await
        .expect("YCSB Workload C failed");
    assert_eq!(summary_c.workload, "c");

    server.shutdown_handle().send(()).unwrap();
}

#[tokio::test]
async fn test_backup_under_live_writes_produces_openable_snapshot() {
    let (server, addr, temp_db) = spawn_test_server("cli_backup_live").await;
    let client = storkv_client::AsyncClient::connect(&addr).await.unwrap();
    let scope = storkv_client::ScopeHandle {
        scope_id: 0,
        name: "default".into(),
    };

    for index in 0..100 {
        client
            .put(
                &scope,
                format!("live:{index:04}").as_bytes(),
                format!("value:{index:04}").as_bytes(),
            )
            .await
            .unwrap();
    }

    let writer_client = client.clone();
    let writer_scope = scope.clone();
    let writer = tokio::spawn(async move {
        for index in 0..500 {
            writer_client
                .put(
                    &writer_scope,
                    format!("live:{index:04}").as_bytes(),
                    format!("updated:{index:04}").as_bytes(),
                )
                .await
                .unwrap();
        }
    });

    let backup_dir = temp_db.path.join("live_backup");
    CliRunner::backup(&addr, backup_dir.to_str().unwrap())
        .await
        .expect("backup under load");
    writer.await.unwrap();

    assert!(backup_dir.join("CURRENT").exists());
    assert!(backup_dir.join("wal").is_dir());

    let backup_db = Db::open(&backup_dir, DbOptions::default()).expect("backup must reopen");
    let handle = CoreScopeHandle {
        scope_id: 0,
        name: "default".into(),
    };
    let rows = backup_db.scan_prefix(&handle, b"live:").unwrap();
    assert!(!rows.is_empty(), "backup must contain committed rows");
    assert!(rows.len() <= 500);

    server.shutdown_handle().send(()).unwrap();
}

#[tokio::test]
async fn test_cli_health_against_dead_server_fails() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    drop(listener);

    let result = CliRunner::health(&addr).await;
    assert!(result.is_err(), "health against a dead server must fail");
}
