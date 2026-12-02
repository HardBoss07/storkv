use std::sync::Arc;

use storkv_server::transports::TransportOptions;
use storkv_server::{Server, transports};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

pub(super) struct Running {
    pub(super) server: Arc<Server>,
    pub(super) _temp: crate::common::TempDb,
    pub(super) handle: JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.server.shutdown_handle().send(());
        self.handle.abort();
    }
}

pub(super) async fn spawn_http(prefix: &str, options: TransportOptions) -> (Running, String) {
    let mut temp = crate::common::TempDb::new(prefix);
    let server = Arc::new(
        Server::with_db(Arc::new(temp.db.take().expect("test db"))).with_strict_admin(true),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind http");
    let address = listener.local_addr().expect("http addr").to_string();
    let task_server = server.clone();
    let handle = tokio::spawn(async move {
        let _ = transports::serve_http_tcp(task_server, listener, options).await;
    });
    (
        Running {
            server,
            _temp: temp,
            handle,
        },
        address,
    )
}

pub(super) async fn spawn_ws(prefix: &str, options: TransportOptions) -> (Running, String) {
    let mut temp = crate::common::TempDb::new(prefix);
    let server = Arc::new(
        Server::with_db(Arc::new(temp.db.take().expect("test db"))).with_strict_admin(true),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind ws");
    let address = listener.local_addr().expect("ws addr").to_string();
    let task_server = server.clone();
    let handle = tokio::spawn(async move {
        let _ = transports::serve_ws_tcp(task_server, listener, options).await;
    });
    (
        Running {
            server,
            _temp: temp,
            handle,
        },
        address,
    )
}

pub(super) async fn spawn_native(prefix: &str, strict_admin: bool) -> (Running, String, String) {
    let mut temp = crate::common::TempDb::new(prefix);
    let server = Arc::new(
        Server::with_db(Arc::new(temp.db.take().expect("test db"))).with_strict_admin(strict_admin),
    );
    let client_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind client");
    let client_addr = client_listener
        .local_addr()
        .expect("client addr")
        .to_string();
    let admin_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind admin");
    let admin_addr = admin_listener.local_addr().expect("admin addr").to_string();
    let client_server = server.clone();
    let admin_server = server.clone();
    let handle = tokio::spawn(async move {
        let client = tokio::spawn(async move {
            let _ = client_server.run_tcp_listener(client_listener, false).await;
        });
        let admin = tokio::spawn(async move {
            let _ = admin_server.run_tcp_listener(admin_listener, true).await;
        });
        let _ = tokio::join!(client, admin);
    });
    (
        Running {
            server,
            _temp: temp,
            handle,
        },
        client_addr,
        admin_addr,
    )
}
