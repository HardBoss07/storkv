use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::support::{RedisClient, Resp, spawn};

#[tokio::test]
async fn redis_inline_line_over_64_kib_is_rejected() {
    let server = spawn("compat_redis_inline_limit").await;
    let mut stream = TcpStream::connect(&server.redis_addr)
        .await
        .expect("redis connect");
    let oversized = vec![b'a'; 70 * 1024];
    stream
        .write_all(&oversized)
        .await
        .expect("write oversized inline command");

    let mut reply = Vec::new();
    timeout(Duration::from_secs(5), stream.read_to_end(&mut reply))
        .await
        .expect("inline rejection timeout")
        .expect("inline rejection read");
    let text = String::from_utf8_lossy(&reply);
    assert!(
        text.contains("Protocol error") && text.contains("inline command too long"),
        "unexpected reply: {text}"
    );
}

#[tokio::test]
async fn redis_glob_match_completes_on_adversarial_pattern() {
    let server = spawn("compat_redis_glob_dos").await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    let key = "a".repeat(512);
    assert_eq!(
        client.command(&[b"SET", key.as_bytes(), b"value"]).await,
        Resp::Status("OK".into())
    );

    let mut pattern = String::new();
    for _ in 0..40 {
        pattern.push_str("*a");
    }
    pattern.push('b');

    let response = timeout(
        Duration::from_secs(5),
        client.command(&[b"KEYS", pattern.as_bytes()]),
    )
    .await
    .expect("KEYS must not run for an exponential time");
    assert_eq!(response, Resp::Array(Some(Vec::new())));
}

#[tokio::test]
async fn redis_flush_is_denied_under_strict_admin() {
    let server = spawn("compat_redis_strict_flush").await;
    server.server.set_strict_admin(true);
    let mut client = RedisClient::connect(&server.redis_addr).await;

    assert_eq!(
        client.command(&[b"SET", b"kept", b"value"]).await,
        Resp::Status("OK".into())
    );
    match client.command(&[b"FLUSHALL"]).await {
        Resp::Error(message) => assert!(message.contains("NOPERM"), "unexpected error: {message}"),
        other => panic!("FLUSHALL must be denied, got {other:?}"),
    }
    assert_eq!(
        client.command(&[b"GET", b"kept"]).await,
        Resp::Bulk(Some(b"value".to_vec()))
    );

    match client.command(&[b"FLUSHDB"]).await {
        Resp::Error(message) => assert!(message.contains("NOPERM"), "unexpected error: {message}"),
        other => panic!("FLUSHDB must be denied, got {other:?}"),
    }
    assert_eq!(
        client.command(&[b"GET", b"kept"]).await,
        Resp::Bulk(Some(b"value".to_vec()))
    );
}

#[tokio::test]
async fn redis_flush_removes_all_keys() {
    let server = spawn("compat_redis_flush_keys").await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    assert_eq!(
        client.command(&[b"SET", b"gone", b"value"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"FLUSHALL"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"GET", b"gone"]).await,
        Resp::Bulk(None),
        "GET must return nil after FLUSHALL"
    );

    assert_eq!(
        client.command(&[b"SET", b"gone", b"value"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"FLUSHDB"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"GET", b"gone"]).await,
        Resp::Bulk(None),
        "GET must return nil after FLUSHDB"
    );
}

#[tokio::test]
async fn redis_string_commands_and_ttl() {
    let server = spawn("compat_redis_strings").await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    assert_eq!(
        client.command(&[b"PING"]).await,
        Resp::Status("PONG".into())
    );
    assert_eq!(
        client.command(&[b"ECHO", b"hello"]).await,
        Resp::Bulk(Some(b"hello".to_vec()))
    );
    assert_eq!(
        client.command(&[b"SET", b"greeting", b"hello"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"GET", b"greeting"]).await,
        Resp::Bulk(Some(b"hello".to_vec()))
    );
    assert_eq!(
        client.command(&[b"EXISTS", b"greeting", b"missing"]).await,
        Resp::Integer(1)
    );
    assert_eq!(
        client.command(&[b"STRLEN", b"greeting"]).await,
        Resp::Integer(5)
    );
    assert_eq!(
        client.command(&[b"APPEND", b"greeting", b"!"]).await,
        Resp::Integer(6)
    );
    assert_eq!(
        client.command(&[b"GET", b"greeting"]).await,
        Resp::Bulk(Some(b"hello!".to_vec()))
    );
    assert_eq!(
        client.command(&[b"GET", b"missing"]).await,
        Resp::Bulk(None)
    );

    client.command(&[b"SET", b"counter", b"10"]).await;
    assert_eq!(
        client.command(&[b"INCR", b"counter"]).await,
        Resp::Integer(11)
    );
    assert_eq!(
        client.command(&[b"INCRBY", b"counter", b"9"]).await,
        Resp::Integer(20)
    );
    assert_eq!(
        client.command(&[b"DECRBY", b"counter", b"5"]).await,
        Resp::Integer(15)
    );
    assert_eq!(
        client.command(&[b"DECR", b"counter"]).await,
        Resp::Integer(14)
    );

    assert_eq!(
        client
            .command(&[b"SET", b"session", b"token", b"PX", b"60000"])
            .await,
        Resp::Status("OK".into())
    );
    match client.command(&[b"PTTL", b"session"]).await {
        Resp::Integer(remaining) => assert!(remaining > 0 && remaining <= 60_000),
        other => panic!("unexpected PTTL reply: {other:?}"),
    }
    assert_eq!(
        client.command(&[b"PERSIST", b"session"]).await,
        Resp::Integer(1)
    );
    assert_eq!(
        client.command(&[b"TTL", b"session"]).await,
        Resp::Integer(-1)
    );
    assert_eq!(
        client.command(&[b"TTL", b"missing"]).await,
        Resp::Integer(-2)
    );
}
