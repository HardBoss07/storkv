use std::future::Future;
use std::pin::Pin;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Debug, Clone, PartialEq)]
pub enum Resp {
    Status(String),
    Error(String),
    Integer(i64),
    Bulk(Option<Vec<u8>>),
    Array(Option<Vec<Self>>),
    Null,
    Boolean(bool),
    Map(Vec<(Self, Self)>),
    Set(Vec<Self>),
}

pub struct RedisClient {
    stream: TcpStream,
}

impl RedisClient {
    pub async fn connect(address: &str) -> Self {
        let stream = TcpStream::connect(address).await.expect("redis connect");
        Self { stream }
    }

    pub async fn command(&mut self, arguments: &[&[u8]]) -> Resp {
        let mut encoded = format!("*{}\r\n", arguments.len()).into_bytes();
        for argument in arguments {
            encoded.extend_from_slice(format!("${}\r\n", argument.len()).as_bytes());
            encoded.extend_from_slice(argument);
            encoded.extend_from_slice(b"\r\n");
        }
        self.stream.write_all(&encoded).await.expect("redis write");
        read_reply(&mut self.stream).await
    }
}

fn read_reply<'a>(stream: &'a mut TcpStream) -> Pin<Box<dyn Future<Output = Resp> + Send + 'a>> {
    Box::pin(async move {
        let mut line = Vec::new();
        read_line(stream, &mut line).await;
        let prefix = line.first().copied().unwrap_or(b'-');
        let text = String::from_utf8_lossy(&line[1..]).to_string();
        match prefix {
            b'+' => Resp::Status(text),
            b'-' => Resp::Error(text),
            b':' => Resp::Integer(text.parse().unwrap_or(0)),
            b'$' => {
                let length: i64 = text.parse().unwrap_or(-1);
                if length < 0 {
                    Resp::Bulk(None)
                } else {
                    let mut data = vec![0u8; length as usize + 2];
                    stream.read_exact(&mut data).await.expect("bulk read");
                    data.truncate(length as usize);
                    Resp::Bulk(Some(data))
                }
            }
            b'*' | b'~' | b'>' => {
                let count: i64 = text.parse().unwrap_or(-1);
                if count < 0 {
                    Resp::Array(None)
                } else {
                    let mut values = Vec::new();
                    for _ in 0..count {
                        values.push(read_reply(stream).await);
                    }
                    if prefix == b'*' {
                        Resp::Array(Some(values))
                    } else {
                        Resp::Set(values)
                    }
                }
            }
            b'%' => {
                let count: i64 = text.parse().unwrap_or(-1);
                let mut pairs = Vec::new();
                for _ in 0..count.max(0) {
                    let key = read_reply(stream).await;
                    let value = read_reply(stream).await;
                    pairs.push((key, value));
                }
                Resp::Map(pairs)
            }
            b'_' => Resp::Null,
            b'#' => Resp::Boolean(text == "t"),
            _ => Resp::Error(format!("protocol error: {text}")),
        }
    })
}

async fn read_line(stream: &mut TcpStream, line: &mut Vec<u8>) {
    loop {
        let mut byte = [0u8; 1];
        let read = stream.read(&mut byte).await.expect("line read");
        if read == 0 || byte[0] == b'\n' {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return;
        }
        line.push(byte[0]);
    }
}
