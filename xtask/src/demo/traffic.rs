//! Continuous multi-protocol traffic for the interactive demonstration.

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::workload;
use crate::error::Result;

const BURST_INTERVAL: Duration = Duration::from_millis(150);
const COMPACT_EVERY: u64 = 15;

/// Stream rotating protocol traffic and periodic compactions until shutdown.
pub(super) fn run(port: u16, ctl: &Path, shutdown: &AtomicBool) {
    let mut iteration = 0u64;
    while !shutdown.load(Ordering::SeqCst) {
        let key = format!("live:{iteration}");
        let _ = step(port, &key, iteration % 4);
        if iteration % COMPACT_EVERY == COMPACT_EVERY - 1 {
            compact(port, ctl);
        }
        iteration = iteration.wrapping_add(1);
        std::thread::sleep(BURST_INTERVAL);
    }
}

fn step(port: u16, key: &str, phase: u64) -> Result<()> {
    match phase {
        0 => http(port, key),
        1 => etcd(port, key),
        2 => redis(port, key),
        _ => memcached(port, key),
    }
}

fn http(port: u16, key: &str) -> Result<()> {
    let http_port = port + 1;
    let path = format!("/v1/scopes/default/keys/{key}");
    let put = workload::http_request("PUT", http_port, &path, "live");
    workload::require_status(&workload::exchange(http_port, put.as_bytes())?, 200)?;
    let get = workload::http_request("GET", http_port, &path, "");
    let reply = workload::exchange(http_port, get.as_bytes())?;
    workload::require_status(&reply, 200)?;
    workload::require_body(&reply, "live")
}

fn etcd(port: u16, key: &str) -> Result<()> {
    let http_port = port + 1;
    let encoded = base64(key);
    let body = format!("{{\"key\":\"{encoded}\",\"value\":\"bGl2ZQ==\"}}");
    let request = workload::http_request("POST", http_port, "/v3/kv/put", &body);
    workload::require_status(&workload::exchange(http_port, request.as_bytes())?, 200)?;
    let body = format!("{{\"key\":\"{encoded}\"}}");
    let request = workload::http_request("POST", http_port, "/v3/kv/range", &body);
    workload::require_status(&workload::exchange(http_port, request.as_bytes())?, 200)
}

fn redis(port: u16, key: &str) -> Result<()> {
    let set = format!(
        "*3\r\n$3\r\nSET\r\n${}\r\n{key}\r\n$4\r\nlive\r\n",
        key.len()
    );
    workload::require_body(&workload::exchange(port + 4, set.as_bytes())?, "+OK")?;
    let get = format!("*2\r\n$3\r\nGET\r\n${}\r\n{key}\r\n", key.len());
    workload::require_body(&workload::exchange(port + 4, get.as_bytes())?, "live")
}

fn memcached(port: u16, key: &str) -> Result<()> {
    let set = format!("set {key} 0 0 4\r\nlive\r\n");
    workload::require_body(&workload::exchange(port + 5, set.as_bytes())?, "STORED")?;
    let get = format!("get {key}\r\n");
    let reply = workload::exchange(port + 5, get.as_bytes())?;
    workload::require_body(&reply, "live")?;
    workload::require_body(&reply, "END")
}

fn compact(port: u16, ctl: &Path) {
    let _ = Command::new(ctl)
        .args([
            "compact",
            "--sock",
            &format!("127.0.0.1:{port}"),
            "--scope",
            "default",
            "--start",
            "a",
            "--end",
            "z",
        ])
        .output();
}

fn base64(input: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = input.as_bytes();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let a = u32::from(chunk.first().copied().unwrap_or(0));
        let b = u32::from(chunk.get(1).copied().unwrap_or(0));
        let c = u32::from(chunk.get(2).copied().unwrap_or(0));
        let value = (a << 16) | (b << 8) | c;
        out.push(TABLE[(value >> 18) as usize & 63] as char);
        out.push(TABLE[(value >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(value >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[value as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
