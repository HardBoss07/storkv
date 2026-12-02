use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub struct MemcachedClient {
    stream: TcpStream,
    buffer: Vec<u8>,
}

impl MemcachedClient {
    pub async fn connect(address: &str) -> Self {
        let stream = TcpStream::connect(address)
            .await
            .expect("memcached connect");
        Self {
            stream,
            buffer: Vec::new(),
        }
    }

    pub async fn send(&mut self, raw: &[u8], terminator: &[u8]) -> Vec<u8> {
        self.stream.write_all(raw).await.expect("memcached write");
        loop {
            if self.buffer.ends_with(terminator) {
                return std::mem::take(&mut self.buffer);
            }
            let mut chunk = [0u8; 4096];
            let read = self.stream.read(&mut chunk).await.expect("memcached read");
            assert!(read > 0, "memcached connection closed early");
            self.buffer.extend_from_slice(&chunk[..read]);
        }
    }
}
