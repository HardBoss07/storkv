//! HTTP REST and etcd v3 JSON clients.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use base64::Engine as _;
use serde_json::json;

use crate::error::{BenchError, Result};
use crate::runner::Engine;

const SCOPE: &str = "default";
const TIMEOUT: Duration = Duration::from_secs(5);

/// HTTP REST adapter.
pub(super) struct HttpEngine {
    host: String,
}

impl HttpEngine {
    /// Build an adapter for one `host:port` target.
    pub(super) fn new(host: &str) -> Self {
        Self {
            host: host.to_owned(),
        }
    }
}

impl Engine for HttpEngine {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        let path = format!("/v1/scopes/{SCOPE}/keys/{}", String::from_utf8_lossy(key));
        let reply = request(&self.host, "GET", &path, b"")?;
        if reply.starts_with(b"HTTP/1.1 200") || reply.starts_with(b"HTTP/1.0 200") {
            return Ok(Some(body(&reply).to_vec()));
        }
        Ok(None)
    }

    fn put(&self, key: &[u8], value: &[u8]) -> Result<()> {
        let path = format!("/v1/scopes/{SCOPE}/keys/{}", String::from_utf8_lossy(key));
        require_success(&request(&self.host, "PUT", &path, value)?)
    }

    fn scan(&self, _start: &[u8], _end: &[u8]) -> Result<usize> {
        Ok(0)
    }
}

/// etcd v3 gateway adapter over the HTTP listener.
pub(super) struct EtcdEngine {
    host: String,
}

impl EtcdEngine {
    /// Build an adapter for one `host:port` target.
    pub(super) fn new(host: &str) -> Self {
        Self {
            host: host.to_owned(),
        }
    }
}

impl Engine for EtcdEngine {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        let payload = json!({ "key": encode(key) }).to_string();
        let reply = request(&self.host, "POST", "/v3/kv/range", payload.as_bytes())?;
        let content = String::from_utf8_lossy(body(&reply));
        Ok(content.contains("kvs").then(Vec::new))
    }

    fn put(&self, key: &[u8], value: &[u8]) -> Result<()> {
        let payload = json!({ "key": encode(key), "value": encode(value) }).to_string();
        require_success(&request(
            &self.host,
            "POST",
            "/v3/kv/put",
            payload.as_bytes(),
        )?)
    }

    fn scan(&self, start: &[u8], end: &[u8]) -> Result<usize> {
        let payload = json!({ "key": encode(start), "range_end": encode(end) }).to_string();
        let reply = request(&self.host, "POST", "/v3/kv/range", payload.as_bytes())?;
        let content = String::from_utf8_lossy(body(&reply));
        Ok(content.matches("\"value\"").count())
    }
}

fn encode(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn request(host: &str, method: &str, path: &str, body: &[u8]) -> Result<Vec<u8>> {
    let mut stream = TcpStream::connect(host)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply)?;
    Ok(reply)
}

fn body(reply: &[u8]) -> &[u8] {
    reply
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map_or(reply, |index| &reply[index + 4..])
}

fn require_success(reply: &[u8]) -> Result<()> {
    if reply.starts_with(b"HTTP/1.1 2") || reply.starts_with(b"HTTP/1.0 2") {
        return Ok(());
    }
    Err(BenchError::Invalid(format!(
        "HTTP request failed: {}",
        String::from_utf8_lossy(&reply[..reply.len().min(80)])
    )))
}
