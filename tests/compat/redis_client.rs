use crate::support::{RedisClient, Resp, spawn, spawn_with_password};

const PASSWORD: &str = "s3cret";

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
async fn hello_with_bad_credentials_changes_no_connection_state() {
    let server = spawn_with_password("compat_redis_hello_bad", Some(PASSWORD)).await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    match client
        .command(&[b"HELLO", b"3", b"AUTH", b"default", b"wrong"])
        .await
    {
        Resp::Error(message) => assert!(message.starts_with("WRONGPASS"), "{message}"),
        other => panic!("bad HELLO credentials must fail, got {other:?}"),
    }
    let state = client.command(&[b"HELLO"]).await;
    assert_eq!(
        array_value(&state, "proto"),
        Some(&Resp::Integer(2)),
        "a failed HELLO must not switch the protocol"
    );
    assert_eq!(
        client.command(&[b"GET", b"key"]).await,
        Resp::Error("NOAUTH Authentication required.".into()),
        "a failed HELLO must not authenticate"
    );
}

#[tokio::test]
async fn client_id_and_name_track_each_connection() {
    let server = spawn("compat_redis_client").await;
    let mut first = RedisClient::connect(&server.redis_addr).await;
    let mut second = RedisClient::connect(&server.redis_addr).await;

    let first_id = match first.command(&[b"CLIENT", b"ID"]).await {
        Resp::Integer(id) if id > 0 => id,
        other => panic!("unexpected CLIENT ID reply: {other:?}"),
    };
    let second_id = match second.command(&[b"CLIENT", b"ID"]).await {
        Resp::Integer(id) => id,
        other => panic!("unexpected CLIENT ID reply: {other:?}"),
    };
    assert_ne!(first_id, second_id, "client ids must be unique");

    assert_eq!(
        first.command(&[b"CLIENT", b"GETNAME"]).await,
        Resp::Bulk(None)
    );
    assert_eq!(
        first.command(&[b"CLIENT", b"SETNAME", b"worker"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        first.command(&[b"CLIENT", b"GETNAME"]).await,
        Resp::Bulk(Some(b"worker".to_vec()))
    );
    assert_eq!(
        second.command(&[b"CLIENT", b"GETNAME"]).await,
        Resp::Bulk(None)
    );

    match first.command(&[b"CLIENT", b"SETNAME", b"bad name"]).await {
        Resp::Error(message) => assert!(
            message.contains("Client names cannot contain"),
            "unexpected error: {message}"
        ),
        other => panic!("a name with a space must fail, got {other:?}"),
    }
    assert_eq!(
        first.command(&[b"CLIENT", b"GETNAME"]).await,
        Resp::Bulk(Some(b"worker".to_vec())),
        "a rejected name must not replace the stored name"
    );
}

#[tokio::test]
async fn failed_reauthentication_revokes_the_session() {
    let server = spawn_with_password("compat_redis_reauth", Some(PASSWORD)).await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    assert_eq!(
        client.command(&[b"AUTH", PASSWORD.as_bytes()]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"SET", b"key", b"value"]).await,
        Resp::Status("OK".into())
    );

    match client.command(&[b"AUTH", b"wrong"]).await {
        Resp::Error(message) => assert!(message.starts_with("WRONGPASS"), "{message}"),
        other => panic!("bad re-AUTH must fail, got {other:?}"),
    }
    assert_eq!(
        client.command(&[b"GET", b"key"]).await,
        Resp::Error("NOAUTH Authentication required.".into()),
        "a failed re-AUTH must drop the previous session privileges"
    );
}

#[tokio::test]
async fn client_setname_with_empty_string_clears_the_name() {
    let server = spawn("compat_redis_setname_clear").await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    assert_eq!(
        client.command(&[b"CLIENT", b"SETNAME", b"worker"]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"CLIENT", b"GETNAME"]).await,
        Resp::Bulk(Some(b"worker".to_vec()))
    );
    assert_eq!(
        client.command(&[b"CLIENT", b"SETNAME", b""]).await,
        Resp::Status("OK".into())
    );
    assert_eq!(
        client.command(&[b"CLIENT", b"GETNAME"]).await,
        Resp::Bulk(None),
        "an empty SETNAME must clear the connection name"
    );
}

#[tokio::test]
async fn command_and_command_count_describe_supported_commands() {
    let server = spawn("compat_redis_command").await;
    let mut client = RedisClient::connect(&server.redis_addr).await;

    let Resp::Integer(count) = client.command(&[b"COMMAND", b"COUNT"]).await else {
        panic!("COMMAND COUNT must return an integer");
    };
    assert!(count > 0);

    let Resp::Array(Some(entries)) = client.command(&[b"COMMAND"]).await else {
        panic!("COMMAND must return an array");
    };
    assert_eq!(i64::try_from(entries.len()).unwrap_or(i64::MAX), count);

    let mut names = Vec::new();
    for entry in entries {
        let Resp::Array(Some(fields)) = entry else {
            panic!("each COMMAND entry must be an array");
        };
        assert_eq!(fields.len(), 6, "unexpected metadata size: {fields:?}");
        let Resp::Bulk(Some(name)) = &fields[0] else {
            panic!("a command name must be a bulk string");
        };
        names.push(String::from_utf8_lossy(name).to_string());
    }
    for expected in ["auth", "client", "command", "get", "hello", "set"] {
        assert!(
            names.iter().any(|name| name == expected),
            "missing {expected}"
        );
    }
}
