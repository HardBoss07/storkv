//! Redis authentication, handshake, CLIENT, and COMMAND tests.

use crate::support::{RedisClient, Resp, spawn, spawn_with_password};

const PASSWORD: &str = "s3cret";

fn map_value<'a>(response: &'a Resp, key: &str) -> Option<&'a Resp> {
    let Resp::Map(pairs) = response else {
        return None;
    };
    pairs.iter().find_map(|(entry_key, value)| match entry_key {
        Resp::Bulk(Some(entry)) if entry == key.as_bytes() => Some(value),
        _ => None,
    })
}

fn array_value<'a>(response: &'a Resp, key: &str) -> Option<&'a Resp> {
    let Resp::Array(Some(values)) = response else {
        return None;
    };
    values
        .as_chunks::<2>()
        .0
        .iter()
        .find_map(|pair| match &pair[0] {
            Resp::Bulk(Some(entry)) if entry == key.as_bytes() => Some(&pair[1]),
            _ => None,
        })
}

#[tokio::test]
async fn unauthenticated_commands_are_rejected_with_noauth() {
    let server = spawn_with_password("compat_redis_noauth", Some(PASSWORD)).await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    assert_eq!(
        client.command(&[b"PING"]).await,
        Resp::Status("PONG".into())
    );
    for command in [
        vec![&b"GET"[..], b"key"],
        vec![&b"SET"[..], b"key", b"value"],
        vec![&b"CLIENT"[..], b"ID"],
    ] {
        match client.command(&command).await {
            Resp::Error(message) => {
                assert_eq!(message, "NOAUTH Authentication required.");
            }
            other => panic!("command must require auth, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn auth_with_and_without_username_unlocks_commands() {
    let server = spawn_with_password("compat_redis_auth", Some(PASSWORD)).await;
    let mut password_only = RedisClient::connect(&server.redis_addr).await;
    let mut named = RedisClient::connect(&server.redis_addr).await;

    match password_only.command(&[b"AUTH", b"wrong"]).await {
        Resp::Error(message) => {
            assert!(
                message.starts_with("WRONGPASS"),
                "unexpected error: {message}"
            );
        }
        other => panic!("bad password must fail, got {other:?}"),
    }
    assert_eq!(
        password_only.command(&[b"GET", b"key"]).await,
        Resp::Error("NOAUTH Authentication required.".into())
    );

    assert_eq!(
        password_only.command(&[b"AUTH", PASSWORD.as_bytes()]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        password_only.command(&[b"SET", b"key", b"value"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        password_only.command(&[b"GET", b"key"]).await,
        Resp::Bulk(Some(b"value".to_vec()))
    );

    match named.command(&[b"AUTH", b"bob", PASSWORD.as_bytes()]).await {
        Resp::Error(message) => assert!(message.starts_with("WRONGPASS")),
        other => panic!("unknown user must fail, got {other:?}"),
    }
    assert_eq!(
        named
            .command(&[b"AUTH", b"default", PASSWORD.as_bytes()])
            .await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        named.command(&[b"GET", b"key"]).await,
        Resp::Bulk(Some(b"value".to_vec()))
    );
}

#[tokio::test]
async fn servers_without_a_password_accept_commands_and_reject_auth() {
    let server = spawn("compat_redis_no_password").await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    assert_eq!(
        client.command(&[b"SET", b"key", b"value"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"GET", b"key"]).await,
        Resp::Bulk(Some(b"value".to_vec()))
    );
    match client.command(&[b"AUTH", b"anything"]).await {
        Resp::Error(message) => assert!(message.starts_with("ERR AUTH"), "{message}"),
        other => panic!("AUTH without a password must fail, got {other:?}"),
    }
}

#[tokio::test]
async fn hello_authenticates_and_negotiates_the_protocol() {
    let server = spawn_with_password("compat_redis_hello", Some(PASSWORD)).await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    let before = client.command(&[b"HELLO"]).await;
    assert_eq!(
        array_value(&before, "proto"),
        Some(&Resp::Integer(2)),
        "HELLO without arguments must report RESP2"
    );
    assert_eq!(
        client.command(&[b"GET", b"key"]).await,
        Resp::Error("NOAUTH Authentication required.".into()),
        "HELLO without AUTH must not authenticate"
    );

    let reply = client
        .command(&[
            b"HELLO",
            b"3",
            b"AUTH",
            b"default",
            PASSWORD.as_bytes(),
            b"SETNAME",
            b"tool",
        ])
        .await;
    assert_eq!(map_value(&reply, "proto"), Some(&Resp::Integer(3)));
    assert_eq!(
        map_value(&reply, "server"),
        Some(&Resp::Bulk(Some(b"storkv".to_vec())))
    );
    assert!(matches!(map_value(&reply, "id"), Some(Resp::Integer(id)) if *id > 0));
    assert_eq!(
        client.command(&[b"CLIENT", b"GETNAME"]).await,
        Resp::Bulk(Some(b"tool".to_vec()))
    );
    assert_eq!(client.command(&[b"GET", b"key"]).await, Resp::Null);
}
