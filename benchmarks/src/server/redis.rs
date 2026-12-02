//! Redis RESP client.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use crate::error::{BenchError, Result};
use crate::runner::Engine;

const TIMEOUT: Duration = Duration::from_secs(5);

/// Redis RESP adapter.
pub(super) struct RedisEngine {
    host: String,
}

impl RedisEngine {
    /// Build an adapter for one `host:port` target.
    pub(super) fn new(host: &str) -> Self {
        Self {
            host: host.to_owned(),
        }
    }
}

impl Engine for RedisEngine {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut payload = format!("*2\r\n$3\r\nGET\r\n${}\r\n", key.len()).into_bytes();
        payload.extend_from_slice(key);
        payload.extend_from_slice(b"\r\n");
        let reply = exchange(&self.host, &payload)?;
        if reply.starts_with(b"$-") {
            return Ok(None);
        }
        Ok(Some(reply))
    }

    fn put(&self, key: &[u8], value: &[u8]) -> Result<()> {
        let mut payload = format!("*3\r\n$3\r\nSET\r\n${}\r\n", key.len()).into_bytes();
        payload.extend_from_slice(key);
        payload.extend_from_slice(format!("\r\n${}\r\n", value.len()).as_bytes());
        payload.extend_from_slice(value);
        payload.extend_from_slice(b"\r\n");
        let reply = exchange(&self.host, &payload)?;
        if reply.starts_with(b"+OK") {
            return Ok(());
        }
        Err(BenchError::Invalid(format!(
            "Redis SET failed: {}",
            String::from_utf8_lossy(&reply)
        )))
    }

    fn scan(&self, _start: &[u8], _end: &[u8]) -> Result<usize> {
        Ok(0)
    }
}

fn exchange(host: &str, payload: &[u8]) -> Result<Vec<u8>> {
    let mut stream = TcpStream::connect(host)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.write_all(payload)?;
    let mut reply = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                reply.extend_from_slice(&chunk[..count]);
                if reply.ends_with(b"\r\n") {
                    break;
                }
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                break;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(reply)
}
