use std::path::PathBuf;
use std::sync::Arc;

use storkv_server::Server;
use storkv_server::tls::{rustls, tokio_rustls};
use tokio::net::{TcpListener, TcpStream};

use super::common::Running;

pub(super) struct TestPki {
    directory: PathBuf,
    pub(super) certificate_path: PathBuf,
    pub(super) key_path: PathBuf,
    pub(super) certificate: rustls::pki_types::CertificateDer<'static>,
}

impl TestPki {
    pub(super) fn generate(prefix: &str) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "storkv_{prefix}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        std::fs::create_dir_all(&directory).expect("create tls directory");
        let generated = rcgen::generate_simple_self_signed(vec![
            "localhost".to_owned(),
            "127.0.0.1".to_owned(),
        ])
        .expect("generate certificate");
        let certificate_path = directory.join("server.pem");
        let key_path = directory.join("server.key");
        std::fs::write(&certificate_path, generated.cert.pem()).expect("write certificate");
        std::fs::write(&key_path, generated.key_pair.serialize_pem()).expect("write key");
        Self {
            directory,
            certificate_path,
            key_path,
            certificate: generated.cert.der().clone(),
        }
    }
}

impl Drop for TestPki {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

pub(super) async fn spawn_native_tls(
    prefix: &str,
    strict_admin: bool,
) -> (Running, String, String, TestPki) {
    let pki = TestPki::generate(prefix);
    let acceptor = storkv_server::tls::load_acceptor(&pki.certificate_path, &pki.key_path)
        .expect("tls accept");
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
            let _ = client_server
                .run_tls_listener(client_listener, acceptor, false)
                .await;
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
        pki,
    )
}

pub(super) async fn tls_connect(
    address: &str,
    certificate: rustls::pki_types::CertificateDer<'static>,
) -> tokio_rustls::client::TlsStream<TcpStream> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(certificate).expect("trust test certificate");
    let config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
    let server_name = rustls::pki_types::ServerName::try_from("localhost").expect("server name");
    let stream = TcpStream::connect(address).await.expect("connect tls");
    connector
        .connect(server_name, stream)
        .await
        .expect("tls handshake")
}
