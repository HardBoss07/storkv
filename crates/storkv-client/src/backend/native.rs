//! Native STORKPRT transport backend.
use std::sync::Arc;

use bytes::BytesMut;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, RootCertStore};
use storkv_proto::{Message, MessagePayload, Request, Response, WireChangeEvent};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::backend::decode_response;
use crate::transport::{ClientError, ClientResult, ClientStream};

const READ_CHUNK_SIZE: usize = 8192;

/// Native `STORKPRT` v1 backend over TCP or a Unix-domain socket.
pub(crate) struct NativeBackend {
    stream: ClientStream,
    read_buf: BytesMut,
}

impl NativeBackend {
    pub(crate) async fn connect_tcp(address: &str) -> ClientResult<Self> {
        let stream = tokio::net::TcpStream::connect(address).await?;
        Ok(Self::new(ClientStream::Tcp(stream)))
    }

    /// Connect with TLS. The trust store uses the operating-system roots when
    /// available and falls back to the bundled `webpki-roots` bundle. Set
    /// `STORKV_CA_FILE` to a PEM file to trust a private or self-signed CA.
    /// Minimal or distroless containers without system CA bundles rely on the
    /// bundled roots for public CAs and must pass a custom CA path for private
    /// CAs.
    pub(crate) async fn connect_tls(address: &str) -> ClientResult<Self> {
        let server_name = Self::server_name(address)?;
        let tcp = tokio::net::TcpStream::connect(address).await?;
        let connector = tokio_rustls::TlsConnector::from(Self::trust_config()?);
        let stream = connector.connect(server_name, tcp).await?;
        Ok(Self::new(ClientStream::Tls(Box::new(stream))))
    }

    pub(crate) async fn connect_unix(path: &str) -> ClientResult<Self> {
        #[cfg(unix)]
        {
            let stream = tokio::net::UnixStream::connect(path).await?;
            Ok(Self::new(ClientStream::Unix(stream)))
        }
        #[cfg(not(unix))]
        {
            let _ = path;
            Err(ClientError::Unsupported(
                "Unix-domain sockets are not supported on this platform".into(),
            ))
        }
    }

    fn new(stream: ClientStream) -> Self {
        Self {
            stream,
            read_buf: BytesMut::with_capacity(READ_CHUNK_SIZE),
        }
    }

    pub(crate) async fn send(
        &mut self,
        request_id: u64,
        request: Request,
    ) -> ClientResult<Response> {
        let encoded = Message::new_request(request_id, request).encode();
        self.stream.write_all(&encoded).await?;
        loop {
            if let Some(response) = decode_response(&mut self.read_buf)? {
                return Ok(response);
            }
            let mut chunk = [0u8; READ_CHUNK_SIZE];
            let bytes_read = self.stream.read(&mut chunk).await?;
            if bytes_read == 0 {
                return Err(ClientError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Connection closed by server",
                )));
            }
            self.read_buf.extend_from_slice(&chunk[..bytes_read]);
        }
    }

    pub(crate) async fn next_event(&mut self) -> ClientResult<Option<WireChangeEvent>> {
        loop {
            if let Some(message) = Message::decode(&mut self.read_buf)? {
                if let MessagePayload::Response(Response::WatchEvent(event)) = message.payload {
                    return Ok(Some(event));
                }
            }
            let mut chunk = [0u8; READ_CHUNK_SIZE];
            let bytes_read = self.stream.read(&mut chunk).await?;
            if bytes_read == 0 {
                return Ok(None);
            }
            self.read_buf.extend_from_slice(&chunk[..bytes_read]);
        }
    }

    /// Build the TLS client configuration once per connection.
    fn trust_config() -> ClientResult<Arc<ClientConfig>> {
        let mut roots = RootCertStore::empty();
        match std::env::var_os("STORKV_CA_FILE") {
            Some(path) => {
                let certificates = CertificateDer::pem_file_iter(path).map_err(|error| {
                    ClientError::Protocol(format!("TLS CA file cannot be read: {error}"))
                })?;
                for certificate in certificates {
                    let certificate = certificate.map_err(|error| {
                        ClientError::Protocol(format!("TLS CA file is invalid: {error}"))
                    })?;
                    roots.add(certificate).map_err(|error| {
                        ClientError::Protocol(format!("TLS root certificate: {error}"))
                    })?;
                }
            }
            None => {
                let native = rustls_native_certs::load_native_certs();
                for certificate in native.certs {
                    roots.add(certificate).map_err(|error| {
                        ClientError::Protocol(format!("TLS root certificate: {error}"))
                    })?;
                }
                if roots.is_empty() {
                    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
                }
            }
        }
        let config = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Arc::new(config))
    }

    fn server_name(address: &str) -> ClientResult<ServerName<'static>> {
        let host = if let Some(rest) = address.strip_prefix('[') {
            rest.split_once(']').map(|(host, _)| host).unwrap_or(rest)
        } else {
            address
                .rsplit_once(':')
                .map(|(host, _)| host)
                .unwrap_or(address)
        };
        ServerName::try_from(host.to_owned()).map_err(|_| {
            ClientError::Protocol(format!(
                "TLS endpoint has an invalid server name: {address}"
            ))
        })
    }

    pub(crate) async fn next_replication(&mut self) -> ClientResult<Option<Response>> {
        loop {
            if let Some(message) = Message::decode(&mut self.read_buf)? {
                if let MessagePayload::Response(response) = message.payload {
                    return Ok(Some(response));
                }
            }
            let mut chunk = [0u8; READ_CHUNK_SIZE];
            let bytes_read = self.stream.read(&mut chunk).await?;
            if bytes_read == 0 {
                return Ok(None);
            }
            self.read_buf.extend_from_slice(&chunk[..bytes_read]);
        }
    }
}
