use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::support::{CompatServer, http_post, spawn};

pub(crate) fn encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

pub(crate) async fn post(server: &CompatServer, path: &str, body: Value) -> (u16, Value) {
    http_post(server, path, &body.to_string()).await
}

pub(crate) async fn grant(server: &CompatServer, ttl: u64) -> String {
    let (status, reply) = post(server, "/v3/lease/grant", json!({"TTL": ttl})).await;
    assert_eq!(status, 200, "grant reply: {reply}");
    reply["ID"].as_str().expect("lease ID").to_owned()
}

#[tokio::test]
async fn etcd_lease_lifecycle() {
    let server = spawn("compat_etcd_lease").await;
    let id = grant(&server, 60).await;
    assert_ne!(id, "");

    let (status, _) = post(
        &server,
        "/v3/kv/put",
        json!({"key": encode(b"alpha"), "value": encode(b"one"), "lease": id}),
    )
    .await;
    assert_eq!(status, 200);

    let (status, reply) = post(&server, "/v3/kv/range", json!({"key": encode(b"alpha")})).await;
    assert_eq!(status, 200);
    assert_eq!(reply["kvs"][0]["lease"], id.as_str());

    let (status, reply) = post(
        &server,
        "/v3/lease/timetolive",
        json!({"ID": id, "keys": true}),
    )
    .await;
    assert_eq!(status, 200, "timetolive reply: {reply}");
    assert_eq!(reply["grantedTTL"], "60");
    assert_eq!(reply["keys"], json!([encode(b"alpha")]));

    let (status, reply) = post(&server, "/v3/lease/keepalive", json!({"ID": id})).await;
    assert_eq!(status, 200, "keepalive reply: {reply}");
    assert_eq!(reply["TTL"], "60");

    let (status, reply) = post(
        &server,
        "/v3/kv/put",
        json!({"key": encode(b"beta"), "value": encode(b"two")}),
    )
    .await;
    assert_eq!(status, 200);
    assert!(reply["header"]["revision"].is_string());

    let (status, _) = post(&server, "/v3/lease/revoke", json!({"ID": id})).await;
    assert_eq!(status, 200);

    let (status, reply) = post(&server, "/v3/kv/range", json!({"key": encode(b"alpha")})).await;
    assert_eq!(status, 200);
    assert_eq!(reply["count"], "0");

    let (_, reply) = post(&server, "/v3/kv/range", json!({"key": encode(b"beta")})).await;
    assert_eq!(reply["count"], "1");

    let (status, reply) = post(&server, "/v3/lease/timetolive", json!({"ID": id})).await;
    assert_eq!(status, 404);
    assert_eq!(reply["code"], 5);
}

#[tokio::test]
async fn etcd_lease_errors() {
    let server = spawn("compat_etcd_lease_errors").await;

    let (status, reply) = post(&server, "/v3/lease/grant", json!({"TTL": 0})).await;
    assert_eq!(status, 400);
    assert_eq!(reply["code"], 3);

    let (status, reply) = post(
        &server,
        "/v3/kv/put",
        json!({"key": encode(b"alpha"), "value": encode(b"one"), "lease": "999"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(reply["code"], 3);

    for path in ["/v3/lease/keepalive", "/v3/lease/revoke"] {
        let (status, reply) = post(&server, path, json!({"ID": "999"})).await;
        assert_eq!(status, 404, "{path} reply: {reply}");
        assert_eq!(reply["code"], 5);
    }

    let (status, reply) = post(&server, "/v3/lease/timetolive", json!({})).await;
    assert_eq!(status, 400);
    assert_eq!(reply["code"], 3);
}

#[tokio::test]
async fn etcd_lease_expires_attached_keys() {
    let server = spawn("compat_etcd_lease_expiry").await;
    let id = grant(&server, 1).await;
    let (status, _) = post(
        &server,
        "/v3/kv/put",
        json!({"key": encode(b"short"), "value": encode(b"lived"), "lease": id}),
    )
    .await;
    assert_eq!(status, 200);

    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;

    let (status, reply) = post(&server, "/v3/kv/range", json!({"key": encode(b"short")})).await;
    assert_eq!(status, 200);
    assert_eq!(reply["count"], "0");

    let (status, _) = post(&server, "/v3/lease/timetolive", json!({"ID": id})).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn expired_lease_cannot_be_revived_or_attached() {
    let server = spawn("compat_etcd_expired_lease").await;
    let id = grant(&server, 1).await;
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;

    let (status, _) = post(&server, "/v3/lease/keepalive", json!({"ID": id})).await;
    assert_eq!(status, 404, "an expired lease must not be refreshed");

    let (status, reply) = post(
        &server,
        "/v3/kv/put",
        json!({"key": encode(b"late"), "value": encode(b"x"), "lease": id}),
    )
    .await;
    assert_eq!(status, 400, "reply: {reply}");

    let (_, reply) = post(&server, "/v3/kv/range", json!({"key": encode(b"late")})).await;
    assert_eq!(reply["count"], "0");
}
