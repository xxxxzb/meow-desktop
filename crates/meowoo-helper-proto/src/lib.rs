//! Versioned IPC protocol between `meowoo` and the privileged `meowoo-helper` daemon.
//!
//! Security boundary: the desktop app NEVER passes an executable binary path to the helper.
//! It only transfers a release archive path and release metadata; the helper copies the archive
//! with no-symlink checks, independently verifies SHA-256 against GitHub Releases, unpacks it
//! into root-owned storage, validates `-v` and `-t`, and runs the core.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Bump whenever request/response framing or privileged boundary rules change.
pub const PROTOCOL_VERSION: u32 = 1;

/// Hardcoded allowlist of LAN CIDR ranges the helper permits when `allow-lan: true`.
pub const ALLOWED_LAN_SOURCES: &[&str] = &[
    "127.0.0.0/8",
    "::1/128",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "fc00::/7",
    "fe80::/10",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelperRequestEnvelope {
    pub protocol_version: u32,
    pub request: HelperRequest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum HelperRequest {
    Ping,
    Status,
    /// Install a verified core release from a `.tar.gz` archive (never a raw executable path).
    InstallCoreArchive {
        version: String,
        archive_path: String,
        expected_sha256: String,
        /// Optional loopback mixed port of the currently running core so the helper can query
        /// GitHub release digests over TLS through the user's proxy.
        proxy_port: Option<u16>,
    },
    /// Start or hot-apply a configuration with TUN enabled or disabled.
    ApplyCore {
        config_yaml: String,
        tun_enabled: bool,
        control_socket_path: String,
        secret_file_path: String,
        home_dir: String,
    },
    StopCore,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelperStatus {
    pub protocol_version: u32,
    pub core_running: bool,
    pub core_version: Option<String>,
    pub core_pid: Option<u32>,
    pub tun_enabled: bool,
    pub restart_count: u64,
    pub gave_up: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HelperResponse {
    Ok { status: HelperStatus },
    VersionMismatch { installed: u32, expected: u32 },
    Error { code: String, message: String },
}

#[derive(Debug, Error)]
pub enum ProtoError {
    #[error("helper protocol mismatch: installed v{installed}, expected v{expected}")]
    VersionMismatch { installed: u32, expected: u32 },
    #[error("serialization error: {0}")]
    Codec(#[from] serde_json::Error),
}

pub fn encode_request(request: HelperRequest) -> Result<Vec<u8>, ProtoError> {
    encode_request_with_version(PROTOCOL_VERSION, request)
}

pub fn encode_request_with_version(
    protocol_version: u32,
    request: HelperRequest,
) -> Result<Vec<u8>, ProtoError> {
    let env = HelperRequestEnvelope {
        protocol_version,
        request,
    };
    let mut bytes = serde_json::to_vec(&env)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn decode_request(line: &[u8]) -> Result<HelperRequest, ProtoError> {
    let env: HelperRequestEnvelope = serde_json::from_slice(line)?;
    if env.protocol_version != PROTOCOL_VERSION {
        return Err(ProtoError::VersionMismatch {
            installed: PROTOCOL_VERSION,
            expected: env.protocol_version,
        });
    }
    Ok(env.request)
}

pub fn encode_response(response: &HelperResponse) -> Result<Vec<u8>, ProtoError> {
    let mut bytes = serde_json::to_vec(response)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn decode_response(line: &[u8]) -> Result<HelperResponse, ProtoError> {
    Ok(serde_json::from_slice(line)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_and_rejects_version_mismatch() {
        let encoded = encode_request(HelperRequest::Ping).unwrap();
        assert_eq!(decode_request(&encoded).unwrap(), HelperRequest::Ping);

        let bad = encode_request_with_version(99, HelperRequest::Ping).unwrap();
        let err = decode_request(&bad).unwrap_err();
        assert!(matches!(
            err,
            ProtoError::VersionMismatch {
                installed: PROTOCOL_VERSION,
                expected: 99,
            }
        ));

        let resp = HelperResponse::Ok {
            status: HelperStatus {
                protocol_version: PROTOCOL_VERSION,
                core_running: true,
                core_version: Some("0.30.0".into()),
                core_pid: Some(42),
                tun_enabled: true,
                restart_count: 1,
                gave_up: false,
            },
        };
        let encoded_resp = encode_response(&resp).unwrap();
        assert!(encoded_resp.ends_with(b"\n"));
        assert_eq!(decode_response(&encoded_resp).unwrap(), resp);
    }
}
