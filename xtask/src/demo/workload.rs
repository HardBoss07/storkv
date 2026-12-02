//! Multi-protocol workload for the live demonstration.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::error::{Result, XtaskError};
use crate::tools;

const REPLY_WAIT: Duration = Duration::from_millis(300);
const HTTP_SCOPE: &str = "default";
const HTTP_KEY: &str = "demo-http";
const ETCD_KEY: &str = "YWxwaGE=";
const ETCD_VALUE: &str = "b25l";
const REDIS_KEY: &str = "demo:redis";
const REDIS_VALUE: &str = "showcase";
const MEMCACHED_KEY: &str = "demo:mc";
const MEMCACHED_VALUE: &str = "showcase";

/// Run the native, HTTP, etcd, Redis, and Memcached steps in order.
///
/// # Errors
///
/// Returns an error when a child command or a protocol exchange fails.
pub fn run(port: u16, ctl: &Path) -> Result<()> {
    let mut command = Command::new(ctl);
    command.args([
        "ycsb",
        "--sock",
        &format!("127.0.0.1:{port}"),
        "--workload",
        "a",
        "--records",
        "50",
        "--ops",
        "50",
    ]);
    tools::run(command, "storkvctl ycsb")?;
    println!("native (ycsb): ok");

    let http = port + 1;
    let put = http_request(
        "PUT",
        http,
        &format!("/v1/scopes/{HTTP_SCOPE}/keys/{HTTP_KEY}"),
        REDIS_VALUE,
    );
    require_status(&exchange(http, put.as_bytes())?, 200)?;
    let get = http_request(
        "GET",
        http,
        &format!("/v1/scopes/{HTTP_SCOPE}/keys/{HTTP_KEY}"),
        "",
    );
    let reply = exchange(http, get.as_bytes())?;
    require_status(&reply, 200)?;
    require_body(&reply, REDIS_VALUE)?;
    println!("http (PUT, GET): ok");

    let put = format!("{{\"key\":\"{ETCD_KEY}\",\"value\":\"{ETCD_VALUE}\"}}");
    let request = http_request("POST", http, "/v3/kv/put", &put);
    require_status(&exchange(http, request.as_bytes())?, 200)?;
    let range = format!("{{\"key\":\"{ETCD_KEY}\"}}");
    let request = http_request("POST", http, "/v3/kv/range", &range);
    let reply = exchange(http, request.as_bytes())?;
    require_status(&reply, 200)?;
    require_body(&reply, ETCD_KEY)?;
    println!("etcd v3 (put, range): ok");

    let redis = port + 4;
    let set = format!(
        "*3\r\n$3\r\nSET\r\n${}\r\n{REDIS_KEY}\r\n${}\r\n{REDIS_VALUE}\r\n",
        REDIS_KEY.len(),
        REDIS_VALUE.len()
    );
    let reply = exchange(redis, set.as_bytes())?;
    require_body(&reply, "+OK")?;
    let get = format!("*2\r\n$3\r\nGET\r\n${}\r\n{REDIS_KEY}\r\n", REDIS_KEY.len());
    require_body(&exchange(redis, get.as_bytes())?, REDIS_VALUE)?;
    println!("redis (SET, GET): ok");

    let memcached = port + 5;
    let set = format!(
        "set {MEMCACHED_KEY} 0 0 {}\r\n{MEMCACHED_VALUE}\r\n",
        MEMCACHED_VALUE.len()
    );
    require_body(&exchange(memcached, set.as_bytes())?, "STORED")?;
    let get = format!("get {MEMCACHED_KEY}\r\n");
    let reply = exchange(memcached, get.as_bytes())?;
    require_body(&reply, MEMCACHED_VALUE)?;
    require_body(&reply, "END")?;
    println!("memcached (set, get): ok");
    Ok(())
}

pub(crate) fn http_request(method: &str, port: u16, path: &str, body: &str) -> String {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

pub(crate) fn exchange(port: u16, request: &[u8]) -> Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(REPLY_WAIT))?;
    stream.write_all(request)?;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        // Shortcut: loopback replies finish before the short read timeout.
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => buffer.extend_from_slice(&chunk[..count]),
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                break;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

pub(crate) fn require_status(reply: &str, expected: u16) -> Result<()> {
    let status = reply
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok());
    match status {
        Some(status) if status == expected => Ok(()),
        _ => Err(XtaskError::Layout(format!(
            "expected HTTP status {expected}, got `{}`",
            reply.lines().next().unwrap_or("empty reply")
        ))),
    }
}

pub(crate) fn require_body(reply: &str, expected: &str) -> Result<()> {
    if reply.contains(expected) {
        return Ok(());
    }
    Err(XtaskError::Layout(format!(
        "reply does not contain `{expected}`: {reply}"
    )))
}
