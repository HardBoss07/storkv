//! Authentication matrix for every access-controlled transport.
//!
//! The native listener is exercised over both plain TCP and real Rustls TLS.
//! HTTP and WebSocket share the same admin-token policy; gRPC uses the same
//! `TransportOptions` policy.

#[path = "tls_auth_matrix/common.rs"]
mod common;
#[path = "tls_auth_matrix/protocol.rs"]
mod protocol;
#[path = "tls_auth_matrix/tls.rs"]
mod tls;

use bytes::Bytes;
use storkv_proto::{Response, WireDurability, WireRetention};
use storkv_server::transports::TransportOptions;

use self::common::{spawn_http, spawn_native, spawn_ws};
use self::protocol::{
    assert_unauthorized, http_status, native_admin_compact, native_admin_compact_stream,
    ws_admin_compact,
};
use self::tls::{TestPki, spawn_native_tls, tls_connect};

const TOKEN: &str = "matrix-admin-token";

#[test]
fn tls_certificate_generation_probe() {
    let trusted = TestPki::generate("cert_probe");
    let other = TestPki::generate("cert_probe_other");

    let cert_pem = std::fs::read_to_string(&trusted.certificate_path).expect("read certificate");
    let key_pem = std::fs::read_to_string(&trusted.key_path).expect("read key");
    assert!(cert_pem.starts_with("-----BEGIN CERTIFICATE-----"));
    assert!(key_pem.starts_with("-----BEGIN PRIVATE KEY-----"));
    assert_ne!(
        trusted.certificate.as_ref(),
        other.certificate.as_ref(),
        "distinct identities"
    );
}

#[tokio::test]
async fn native_tls_listener_completes_a_rustls_handshake() {
    let (_running, client, admin, pki) = spawn_native_tls("matrix_native_tls", true).await;

    // The encrypted client listener is not an admin listener, so a TLS request
    // must still be rejected by the shared policy.
    let tls_stream = tls_connect(&client, pki.certificate.clone()).await;
    assert_unauthorized(&native_admin_compact_stream(tls_stream).await);

    // The plain admin listener keeps working alongside the TLS listener.
    assert_eq!(native_admin_compact(&admin).await, Response::Empty);
}

#[test]
fn transport_options_grant_admin_for_exact_tokens_only() {
    let options = TransportOptions::new(false, Some(TOKEN.to_owned()));
    assert!(options.grants_admin(Some(TOKEN)));
    assert!(!options.grants_admin(Some("matrix-admin-tokeN")));
    assert!(!options.grants_admin(Some("")));
    assert!(!options.grants_admin(None));
    assert!(TransportOptions::new(true, None).grants_admin(None));
    assert!(!TransportOptions::new(false, None).grants_admin(Some(TOKEN)));
}

#[tokio::test]
async fn native_strict_admin_rejects_client_listener_and_allows_admin_listener() {
    let (_running, client, admin) = spawn_native("matrix_native", true).await;
    assert_unauthorized(&native_admin_compact(&client).await);
    assert_eq!(native_admin_compact(&admin).await, Response::Empty);
}

#[tokio::test]
async fn http_admin_token_matrix() {
    let options = TransportOptions::new(false, Some(TOKEN.to_owned()));
    let (_running, address) = spawn_http("matrix_http", options).await;
    assert_eq!(http_status(&address, None).await, 403);
    assert_eq!(http_status(&address, Some("wrong-token")).await, 403);
    assert_eq!(http_status(&address, Some(TOKEN)).await, 200);
}

#[tokio::test]
async fn websocket_admin_token_matrix() {
    let options = TransportOptions::new(false, Some(TOKEN.to_owned()));
    let (_running, address) = spawn_ws("matrix_ws", options).await;
    assert_unauthorized(&ws_admin_compact(&address, None).await);
    assert_unauthorized(&ws_admin_compact(&address, Some("wrong-token")).await);
    assert_eq!(
        ws_admin_compact(&address, Some(TOKEN)).await,
        Response::Empty
    );
}

#[tokio::test]
async fn storkvs_uri_connects_to_the_tls_listener() {
    let (_running, client_addr, _admin, pki) = spawn_native_tls("tls_client_uri", false).await;
    // SAFETY: no other test in this binary reads `STORKV_CA_FILE`, and the
    // variable is set before the client connects.
    unsafe { std::env::set_var("STORKV_CA_FILE", &pki.certificate_path) };

    let authority = client_addr.replace("127.0.0.1", "localhost");
    let client = storkv_client::AsyncClient::connect_uri(&format!("storkvs://{authority}"))
        .await
        .expect("connect over storkvs");
    let scope = client
        .create_scope(
            "tls_uri_scope",
            WireDurability::StrictFsync,
            WireRetention::Permanent,
            None,
        )
        .await
        .expect("create scope");
    client.put(&scope, b"key", b"value").await.expect("put");
    assert_eq!(
        client.get(&scope, b"key").await.expect("get"),
        Some(Bytes::from_static(b"value"))
    );

    // SAFETY: the connection is closed and no other test reads the variable.
    unsafe { std::env::remove_var("STORKV_CA_FILE") };
}

#[tokio::test]
async fn native_crud_stays_available_when_strict_admin_is_on() {
    let (_running, client, _admin) = spawn_native("matrix_native_crud", true).await;
    let uri = format!("storkv://{client}");
    let scope = super::support::make_scope(&super::support::connect(&uri).await, "matrix").await;
    let handle = super::support::connect(&uri).await;
    handle
        .put(&scope, b"k", b"v")
        .await
        .expect("put without admin");
    assert_eq!(
        handle.get(&scope, b"k").await.expect("get without admin"),
        Some(Bytes::from_static(b"v"))
    );
}
