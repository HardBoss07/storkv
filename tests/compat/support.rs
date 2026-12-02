use std::sync::Arc;

use storkv_server::{ReplicationRole, Server, TransportOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

#[path = "support/memcached.rs"]
mod memcached;
#[path = "support/resp.rs"]
mod resp;

pub use memcached::MemcachedClient;
pub use resp::{RedisClient, Resp};

pub struct CompatServer {
    pub server: Arc<Server>,
    pub _temp: crate::common::TempDb,
    pub tcp_uri: String,
    pub http_addr: String,
    pub redis_addr: String,
    pub memcached_addr: String,
    handles: Vec<JoinHandle<()>>,
}

impl Drop for CompatServer {
    fn drop(&mut self) {
        let _ = self.server.shutdown_handle().send(());
        for handle in &self.handles {
            handle.abort();
        }
    }
}

pub async fn spawn(prefix: &str) -> CompatServer {
    spawn_configured(prefix, ReplicationRole::Standalone, None).await
}

pub async fn spawn_with_role(prefix: &str, role: ReplicationRole) -> CompatServer {
    spawn_configured(prefix, role, None).await
}

pub async fn spawn_with_password(prefix: &str, password: Option<&str>) -> CompatServer {
    spawn_configured(prefix, ReplicationRole::Standalone, password).await
}

async fn spawn_configured(
    prefix: &str,
    role: ReplicationRole,
    redis_password: Option<&str>,
) -> CompatServer {
    let mut temp = crate::common::TempDb::new(prefix);
    let server = Arc::new(
        Server::with_db(Arc::new(temp.db.take().expect("test db")))
            .with_role(role)
            .with_redis_password(redis_password.map(str::to_owned)),
    );
    let mut handles = Vec::new();

    let tcp_listener = TcpListener::bind("127.0.0.1:0").await.expect("tcp bind");
    let tcp_addr = tcp_listener.local_addr().expect("tcp addr").to_string();
    let tcp_server = server.clone();
    handles.push(tokio::spawn(async move {
        let _ = tcp_server.run_tcp_listener(tcp_listener, true).await;
    }));

    let http_listener = TcpListener::bind("127.0.0.1:0").await.expect("http bind");
    let http_addr = http_listener.local_addr().expect("http addr").to_string();
    let http_server = server.clone();
    handles.push(tokio::spawn(async move {
        let _ = storkv_server::transports::serve_http_tcp(
            http_server,
            http_listener,
            TransportOptions::new(true, None),
        )
        .await;
    }));

    let redis_listener = TcpListener::bind("127.0.0.1:0").await.expect("redis bind");
    let redis_addr = redis_listener.local_addr().expect("redis addr").to_string();
    let redis_server = server.clone();
    handles.push(tokio::spawn(async move {
        let _ = storkv_server::compat::serve_redis_tcp(redis_server, redis_listener).await;
    }));

    let memcached_listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("memcached bind");
    let memcached_addr = memcached_listener
        .local_addr()
        .expect("memcached addr")
        .to_string();
    let memcached_server = server.clone();
    handles.push(tokio::spawn(async move {
        let _ =
            storkv_server::compat::serve_memcached_tcp(memcached_server, memcached_listener).await;
    }));

    CompatServer {
        server,
        _temp: temp,
        tcp_uri: format!("storkv://{tcp_addr}"),
        http_addr,
        redis_addr,
        memcached_addr,
        handles,
    }
}

pub async fn http_post(server: &CompatServer, path: &str, body: &str) -> (u16, serde_json::Value) {
    let mut stream = TcpStream::connect(&server.http_addr)
        .await
        .expect("http connect");
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        server.http_addr,
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .await
        .expect("http write");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.expect("http read");
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or(response.len());
    let head = String::from_utf8_lossy(&response[..split]).to_string();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let body = response.get(split + 4..).unwrap_or_default();
    let value = serde_json::from_slice(body).unwrap_or(serde_json::Value::Null);
    (status, value)
}
