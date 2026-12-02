use std::time::Duration;

use bytes::BytesMut;
use futures_util::{SinkExt, StreamExt};
use storkv_proto::{Message, MessagePayload, Request, Response, StorkvWireError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message as WsMessage;

pub(super) async fn http_status(address: &str, authorization: Option<&str>) -> u16 {
    let mut stream = TcpStream::connect(address).await.expect("connect http");
    let header = authorization.map_or_default(|value| format!("X-StorkV-Admin-Token: {value}\r\n"));
    let request = format!(
        "POST /v1/admin/compact HTTP/1.1\r\nHost: {address}\r\n\
         Content-Length: 0\r\n{header}Connection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .await
        .expect("write admin request");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .await
        .expect("read admin response");
    response
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("HTTP status code")
}

pub(super) async fn native_admin_compact(address: &str) -> Response {
    let stream = TcpStream::connect(address).await.expect("connect native");
    native_admin_compact_stream(stream).await
}

pub(super) async fn native_admin_compact_stream<Stream>(mut stream: Stream) -> Response
where
    Stream: AsyncReadExt + AsyncWriteExt + Unpin,
{
    let request = Message::new_request(1, Request::Compact).encode();
    stream
        .write_all(&request)
        .await
        .expect("write native request");
    let mut buffer = BytesMut::new();
    let mut chunk = [0u8; 8192];
    loop {
        let read = stream.read(&mut chunk).await.expect("read native");
        assert!(read > 0, "server closed the connection");
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(message) = Message::decode(&mut buffer).expect("decode native") {
            let MessagePayload::Response(response) = message.payload else {
                panic!("expected a response payload");
            };
            return response;
        }
    }
}

pub(super) async fn ws_admin_compact(address: &str, token: Option<&str>) -> Response {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let url = format!("ws://{address}/v1/ws");
    let mut request = url.into_client_request().expect("ws request");
    if let Some(token) = token {
        request
            .headers_mut()
            .insert("x-storkv-admin-token", token.parse().expect("header value"));
    }
    let (mut socket, _) = tokio_tungstenite::connect_async(request)
        .await
        .expect("ws connect");
    let frame = Message::new_request(1, Request::Compact).encode();
    socket
        .send(WsMessage::Binary(frame.to_vec().into()))
        .await
        .expect("ws send");
    let reply = tokio::time::timeout(Duration::from_secs(5), socket.next())
        .await
        .expect("ws timeout")
        .expect("ws reply")
        .expect("ws frame");
    let WsMessage::Binary(bytes) = reply else {
        panic!("expected a binary ws frame");
    };
    let mut buffer = BytesMut::from(bytes.as_ref());
    let message = Message::decode(&mut buffer)
        .expect("decode ws")
        .expect("frame");
    let MessagePayload::Response(response) = message.payload else {
        panic!("expected a response payload");
    };
    response
}

pub(super) fn assert_unauthorized(response: &Response) {
    assert_eq!(
        *response,
        Response::Error(StorkvWireError::Unauthorized),
        "admin request without a token must fail"
    );
}
