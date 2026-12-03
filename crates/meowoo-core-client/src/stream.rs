//! Auto-reconnecting WebSocket stream readers over Unix domain socket or loopback TCP.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt as _;
use meowoo_model::{LogEntry, LogLevel};
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Message, http};
use tracing::warn;

use crate::{ClientError, ControlEndpoint, CoreClient};

/// Raised WebSocket frame limit (default 64 KiB / 32 KiB can clip large `/connections` snapshots).
const MAX_WS_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
const INITIAL_RECONNECT: Duration = Duration::from_secs(1);
const MAX_RECONNECT: Duration = Duration::from_secs(30);
/// Minimum interval between repeated JSON decode failure warnings on the same control stream.
const DECODE_WARN_INTERVAL: Duration = Duration::from_secs(30);

static LOG_ID_SEQ: AtomicU64 = AtomicU64::new(1);

/// Rate-limits repeated JSON decode error logs while tracking how many errors were suppressed.
#[derive(Debug)]
struct DecodeErrorThrottle {
    interval: Duration,
    last_warn: Option<Instant>,
    suppressed: u64,
}

impl DecodeErrorThrottle {
    const fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_warn: None,
            suppressed: 0,
        }
    }

    /// Returns `Some(suppressed_since_last_warn)` when a warning should be emitted now.
    fn record_error(&mut self, now: Instant) -> Option<u64> {
        let should_log = self
            .last_warn
            .is_none_or(|prev| now.saturating_duration_since(prev) >= self.interval);
        if should_log {
            let suppressed = self.suppressed;
            self.last_warn = Some(now);
            self.suppressed = 0;
            Some(suppressed)
        } else {
            self.suppressed = self.suppressed.saturating_add(1);
            None
        }
    }
}

/// Cancels the underlying WebSocket background task when dropped.
pub struct StreamHandle {
    task: JoinHandle<()>,
}

impl StreamHandle {
    pub fn abort(&self) {
        self.task.abort();
    }
}

impl Drop for StreamHandle {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(crate) fn spawn_json_stream<T>(
    client: CoreClient,
    path: String,
    tx: mpsc::Sender<T>,
) -> StreamHandle
where
    T: DeserializeOwned + Send + 'static,
{
    let task = tokio::spawn(async move {
        let mut backoff = INITIAL_RECONNECT;
        let mut reported = false;
        let mut decode_throttle = DecodeErrorThrottle::new(DECODE_WARN_INTERVAL);
        loop {
            match run_text_stream(&client, &path, |text| {
                match serde_json::from_str::<T>(text) {
                    Ok(val) => tx.try_send(val).is_ok() || !tx.is_closed(),
                    Err(err) => {
                        if let Some(suppressed) = decode_throttle.record_error(Instant::now()) {
                            warn!(
                                path = %path,
                                error = %err,
                                suppressed,
                                "control stream JSON decode failed; dropping frame"
                            );
                        }
                        !tx.is_closed()
                    }
                }
            })
            .await
            {
                Ok(()) => {
                    if tx.is_closed() {
                        break;
                    }
                    backoff = INITIAL_RECONNECT;
                    reported = false;
                }
                Err(err) => {
                    if tx.is_closed() {
                        break;
                    }
                    if !reported {
                        warn!(path = %path, error = %err, "control stream disconnected; retrying");
                        reported = true;
                    }
                }
            }
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(MAX_RECONNECT);
        }
    });
    StreamHandle { task }
}

pub(crate) fn spawn_logs_stream(
    client: CoreClient,
    level: LogLevel,
    tx: mpsc::Sender<LogEntry>,
) -> StreamHandle {
    let path = format!("/logs?level={}&format=structured", level.as_api_str());
    let task = tokio::spawn(async move {
        let mut backoff = INITIAL_RECONNECT;
        let mut reported = false;
        loop {
            match run_text_stream(&client, &path, |text| {
                if let Some(entry) = parse_log_frame(text) {
                    return tx.try_send(entry).is_ok() || !tx.is_closed();
                }
                !tx.is_closed()
            })
            .await
            {
                Ok(()) => {
                    if tx.is_closed() {
                        break;
                    }
                    backoff = INITIAL_RECONNECT;
                    reported = false;
                }
                Err(err) => {
                    if tx.is_closed() {
                        break;
                    }
                    if !reported {
                        warn!(path = %path, error = %err, "log stream disconnected; retrying");
                        reported = true;
                    }
                }
            }
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(MAX_RECONNECT);
        }
    });
    StreamHandle { task }
}

fn parse_log_frame(raw: &str) -> Option<LogEntry> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let id = LOG_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    if let Some(message) = val.get("message").and_then(|v| v.as_str()) {
        let level_str = val.get("level").and_then(|v| v.as_str()).unwrap_or("info");
        let timestamp = val
            .get("time")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let (module, clean_msg) = split_module_prefix(message);
        return Some(LogEntry {
            id,
            timestamp,
            level: LogLevel::parse_lenient(level_str),
            module,
            message: clean_msg,
        });
    }
    let payload = val.get("payload").and_then(|v| v.as_str())?;
    let level_str = val.get("type").and_then(|v| v.as_str()).unwrap_or("info");
    let (module, clean_msg) = split_module_prefix(payload);
    Some(LogEntry {
        id,
        timestamp: String::new(),
        level: LogLevel::parse_lenient(level_str),
        module,
        message: clean_msg,
    })
}

fn split_module_prefix(raw: &str) -> (String, String) {
    if let Some(rest) = raw.strip_prefix('[')
        && let Some((module, tail)) = rest.split_once(']')
    {
        return (module.trim().to_string(), tail.trim().to_string());
    }
    ("core".into(), raw.to_string())
}

async fn run_text_stream<F>(
    client: &CoreClient,
    path: &str,
    mut on_text: F,
) -> Result<(), ClientError>
where
    F: FnMut(&str) -> bool,
{
    let uri = format!("ws://localhost{path}");
    let mut req = uri
        .into_client_request()
        .map_err(|e| ClientError::WebSocket(e.to_string()))?;
    if let Some(secret) = client.secret() {
        let header_val = http::HeaderValue::from_str(&format!("Bearer {secret}"))
            .map_err(|e| ClientError::WebSocket(e.to_string()))?;
        req.headers_mut()
            .insert(http::header::AUTHORIZATION, header_val);
    }

    match client.endpoint() {
        #[cfg(unix)]
        ControlEndpoint::Unix(sock) => {
            let stream = tokio::net::UnixStream::connect(sock)
                .await
                .map_err(|e| ClientError::Connect(format!("{}: {e}", sock.display())))?;
            pump_ws(stream, req, &mut on_text).await
        }
        ControlEndpoint::Tcp(addr) => {
            let stream = tokio::net::TcpStream::connect(addr)
                .await
                .map_err(|e| ClientError::Connect(format!("{addr}: {e}")))?;
            pump_ws(stream, req, &mut on_text).await
        }
    }
}

async fn pump_ws<S, F>(
    stream: S,
    req: tokio_tungstenite::tungstenite::handshake::client::Request,
    on_text: &mut F,
) -> Result<(), ClientError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    F: FnMut(&str) -> bool,
{
    let cfg = WebSocketConfig::default()
        .max_message_size(Some(MAX_WS_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_WS_MESSAGE_BYTES));
    let (mut ws, _) = tokio_tungstenite::client_async_with_config(req, stream, Some(cfg))
        .await
        .map_err(|e| ClientError::WebSocket(e.to_string()))?;

    while let Some(frame) = ws.next().await {
        match frame {
            Ok(Message::Text(text)) => {
                if !on_text(text.as_str()) {
                    break;
                }
            }
            Ok(Message::Ping(_) | Message::Pong(_) | Message::Binary(_) | Message::Frame(_)) => {}
            Ok(Message::Close(_)) => break,
            Err(err) => return Err(ClientError::WebSocket(err.to_string())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use meowoo_model::ConnectionsSnapshot;

    use super::*;

    #[test]
    fn decode_error_throttle_emits_immediately_then_rate_limits_and_reports_suppressed() {
        let mut throttle = DecodeErrorThrottle::new(Duration::from_secs(30));
        let t0 = Instant::now();

        assert_eq!(throttle.record_error(t0), Some(0));
        assert_eq!(throttle.record_error(t0 + Duration::from_secs(1)), None);
        assert_eq!(throttle.record_error(t0 + Duration::from_secs(29)), None);
        assert_eq!(throttle.record_error(t0 + Duration::from_secs(30)), Some(2));
        assert_eq!(throttle.record_error(t0 + Duration::from_secs(31)), None);
        assert_eq!(throttle.record_error(t0 + Duration::from_secs(60)), Some(1));
    }

    #[test]
    fn serde_json_decodes_meow_rs_connections_frame_with_null_ips_and_null_list() {
        let active_frame = r#"{"uploadTotal":0,"downloadTotal":0,"memory":13975552,"connections":[{"id":"c1","metadata":{"network":"tcp","type":"Https","sourceIP":null,"destinationIP":null,"sourcePort":53252,"destinationPort":"443","host":"probe.example.test","inboundPort":""},"upload":0,"download":0,"start":"2026-12-03T06:30:03Z","chains":["DIRECT"],"rule":"Domain","rulePayload":"probe.example.test"}]}"#;
        let parsed: ConnectionsSnapshot =
            serde_json::from_str(active_frame).expect("decode active meow-rs frame");
        assert_eq!(parsed.connections.len(), 1);
        assert_eq!(parsed.connections[0].metadata.host, "probe.example.test");
        assert_eq!(parsed.connections[0].metadata.destination_ip, "");
        assert_eq!(parsed.connections[0].metadata.source_ip, "");
        assert_eq!(parsed.connections[0].metadata.destination_port, 443);

        let null_list = r#"{"uploadTotal":0,"downloadTotal":0,"memory":0,"connections":null}"#;
        let parsed_null: ConnectionsSnapshot =
            serde_json::from_str(null_list).expect("decode null connections list");
        assert!(parsed_null.connections.is_empty());
    }
}
