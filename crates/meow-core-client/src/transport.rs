//! Low-level HTTP/1.1 transport over Unix domain socket or loopback TCP.

use bytes::Bytes;
use http::{Method, Request, StatusCode, header};
use http_body_util::{BodyExt, Full};
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::{ClientError, ControlEndpoint};

pub(crate) async fn send_http(
    endpoint: &ControlEndpoint,
    secret: Option<&str>,
    method: Method,
    path: &str,
    body: Option<Vec<u8>>,
) -> Result<(StatusCode, Bytes), ClientError> {
    match endpoint {
        #[cfg(unix)]
        ControlEndpoint::Unix(sock) => {
            let stream = tokio::net::UnixStream::connect(sock)
                .await
                .map_err(|e| ClientError::Connect(format!("{}: {e}", sock.display())))?;
            send_over_stream(stream, secret, method, path, body).await
        }
        ControlEndpoint::Tcp(addr) => {
            let stream = tokio::net::TcpStream::connect(addr)
                .await
                .map_err(|e| ClientError::Connect(format!("{addr}: {e}")))?;
            send_over_stream(stream, secret, method, path, body).await
        }
    }
}

async fn send_over_stream<S>(
    stream: S,
    secret: Option<&str>,
    method: Method,
    path: &str,
    body: Option<Vec<u8>>,
) -> Result<(StatusCode, Bytes), ClientError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let io = TokioIo::new(stream);
    let (mut sender, conn) = http1::handshake(io)
        .await
        .map_err(|e| ClientError::Http(e.to_string()))?;

    tokio::spawn(async move {
        let _ = conn.await;
    });

    let mut req_builder = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "localhost");

    if let Some(secret) = secret {
        req_builder = req_builder.header(header::AUTHORIZATION, format!("Bearer {secret}"));
    }

    let bytes = match body {
        Some(b) => {
            req_builder = req_builder.header(header::CONTENT_TYPE, "application/json");
            Bytes::from(b)
        }
        None => Bytes::new(),
    };

    let req = req_builder
        .body(Full::new(bytes))
        .map_err(|e| ClientError::Http(e.to_string()))?;

    let resp = sender
        .send_request(req)
        .await
        .map_err(|e| ClientError::Http(e.to_string()))?;

    let status = resp.status();
    let collected = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| ClientError::Http(e.to_string()))?;

    Ok((status, collected.to_bytes()))
}
