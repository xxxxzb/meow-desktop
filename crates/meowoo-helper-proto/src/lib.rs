//! Versioned IPC protocol between `meowoo` and the privileged `meowoo-helper` daemon.
//!
//! Security boundary:
//! - The desktop app NEVER passes an executable binary path, control socket path, secret file
//!   path, or core home directory to the helper; `meowoo-helper` exclusively owns its root-only
//!   internal `meow` control socket and bearer secret (`<root>/priv/`).
//! - `HelperStatus.control_socket_path` points ONLY to the helper's peer-UID-authenticated,
//!   allowlisting HTTP/WebSocket reverse proxy socket (`<root>/run/api.sock`), NEVER to `meow`'s
//!   raw control socket or bearer secret. All configuration mutations must go through
//!   `HelperRequest::ApplyCore` and `verify_privileged_config`.
//! - Unverified caller-submitted core archives are rejected fail-closed so an unprivileged caller
//!   can never achieve arbitrary code execution as `root`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

/// Bump whenever request/response framing or privileged boundary rules change.
pub const PROTOCOL_VERSION: u32 = 2;

/// Maximum number of entries allowed in a top-level `hosts` mapping.
pub const MAX_HOSTS_ENTRIES: usize = 4096;

/// Maximum UTF-8 byte length for a single `hosts` key or value token (matches DNS name limit).
pub const MAX_HOSTS_VALUE_LEN: usize = 253;

/// Maximum number of target addresses/domains permitted in an array-valued `hosts` entry.
pub const MAX_HOSTS_VALUES_PER_ENTRY: usize = 64;

/// Subscription `dns` subkeys safe to preserve under `DnsConfigStrategy::Subscription`.
///
/// `listen` is validated separately (`validate_dns_listen`), `ipv6` is forced from user settings,
/// `enable` is forced to `true` when TUN is active, and `nftset` or any unlisted key is stripped.
pub const SAFE_SUBSCRIPTION_DNS_KEYS: &[&str] = &[
    "enable",
    "enhanced-mode",
    "fake-ip-range",
    "fake-ip-range6",
    "fake-ip-filter",
    "fake-ip-filter-mode",
    "default-nameserver",
    "nameserver",
    "fallback",
    "fallback-filter",
    "proxy-server-nameserver",
    "proxy-server-nameserver-policy",
    "direct-nameserver",
    "direct-nameserver-follow-policy",
    "nameserver-policy",
    "nameserver-policy-exclusive",
    "respect-rules",
    "prefer-h3",
    "use-hosts",
];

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
    /// Core release archive submission (validated and fail-closed unless independently verified).
    InstallCoreArchive {
        version: String,
        archive_path: String,
        expected_sha256: String,
        /// Optional loopback mixed port of the currently running core for future TLS verification.
        proxy_port: Option<u16>,
    },
    /// Start or hot-apply a configuration with TUN enabled or disabled inside helper-owned paths.
    ApplyCore {
        config_yaml: String,
        tun_enabled: bool,
    },
    /// Roll back the helper's committed core version pointer to the previous known-good release.
    RollbackCore,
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
    /// Helper-owned, peer-UID-authenticated allowlisting API proxy Unix socket (`<root>/run/api.sock`).
    /// Never points directly to the root-only internal `meow` control socket.
    #[serde(default)]
    pub control_socket_path: Option<String>,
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

/// Returns `true` when `addr` is an explicit loopback bind host.
#[must_use]
pub fn is_loopback_bind(addr: &str) -> bool {
    matches!(addr, "127.0.0.1" | "::1" | "localhost")
}

/// Validates that `dns.listen` binds only to loopback on an unprivileged port (`>= 1024`).
///
/// # Errors
/// Returns a human-readable diagnostic when the host is non-loopback, the port is missing or
/// invalid, or the port is `< 1024`.
pub fn validate_dns_listen(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    let (host, port_str) = if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((h, after)) = rest.split_once(']') else {
            return Err(format!("invalid dns.listen '{trimmed}'"));
        };
        let Some(p) = after.strip_prefix(':') else {
            return Err(format!("dns.listen '{trimmed}' missing port"));
        };
        (h, p)
    } else {
        let Some((h, p)) = trimmed.rsplit_once(':') else {
            return Err(format!("dns.listen '{trimmed}' must be host:port"));
        };
        (h, p)
    };
    if !is_loopback_bind(host) {
        return Err(format!(
            "non-loopback dns.listen '{trimmed}' is forbidden under privileged helper"
        ));
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| format!("invalid port in dns.listen '{trimmed}'"))?;
    if port < 1024 {
        return Err(format!(
            "privileged port {port} in dns.listen '{trimmed}' is forbidden under helper"
        ));
    }
    Ok(())
}

#[must_use]
fn is_valid_host_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= MAX_HOSTS_VALUE_LEN
        && !token
            .chars()
            .any(|c| c == '\0' || c.is_control() || c.is_whitespace())
}

/// Validates a top-level `hosts` YAML/JSON value fail-closed.
///
/// # Errors
/// Returns a diagnostic string if `hosts` is not a mapping, exceeds [`MAX_HOSTS_ENTRIES`], or
/// contains any invalid key or non-string/non-string-array/empty/oversized/control-char value.
pub fn validate_hosts_section(hosts: &Value) -> Result<(), String> {
    let Some(map) = hosts.as_object() else {
        return Err("hosts section must be a mapping".into());
    };
    if map.len() > MAX_HOSTS_ENTRIES {
        return Err(format!(
            "hosts section has {} entries, exceeding limit of {MAX_HOSTS_ENTRIES}",
            map.len()
        ));
    }
    for (key, val) in map {
        if !is_valid_host_token(key) {
            return Err("hosts contains an invalid host key".into());
        }
        match val {
            Value::String(s) => {
                if !is_valid_host_token(s) {
                    return Err(format!("hosts['{key}'] has an invalid value"));
                }
            }
            Value::Array(arr) => {
                if arr.is_empty() || arr.len() > MAX_HOSTS_VALUES_PER_ENTRY {
                    return Err(format!(
                        "hosts['{key}'] array must have 1..={MAX_HOSTS_VALUES_PER_ENTRY} entries"
                    ));
                }
                for item in arr {
                    let Some(s) = item.as_str() else {
                        return Err(format!("hosts['{key}'] array entries must be strings"));
                    };
                    if !is_valid_host_token(s) {
                        return Err(format!("hosts['{key}'] contains an invalid array entry"));
                    }
                }
            }
            _ => {
                return Err(format!(
                    "hosts['{key}'] must be a string or non-empty string array"
                ));
            }
        }
    }
    Ok(())
}

/// Copies only valid entries from a subscription `hosts` mapping, bounded to [`MAX_HOSTS_ENTRIES`].
///
/// Any map returned by this function is guaranteed to pass [`validate_hosts_section`].
#[must_use]
pub fn sanitize_hosts_map(hosts: &Value) -> Option<Map<String, Value>> {
    let map = hosts.as_object()?;
    let mut clean = Map::new();
    for (key, val) in map {
        if clean.len() >= MAX_HOSTS_ENTRIES {
            break;
        }
        if !is_valid_host_token(key) {
            continue;
        }
        match val {
            Value::String(s) if is_valid_host_token(s) => {
                clean.insert(key.clone(), Value::String(s.clone()));
            }
            Value::Array(arr)
                if !arr.is_empty()
                    && arr.len() <= MAX_HOSTS_VALUES_PER_ENTRY
                    && arr
                        .iter()
                        .all(|item| item.as_str().is_some_and(is_valid_host_token)) =>
            {
                clean.insert(key.clone(), Value::Array(arr.clone()));
            }
            _ => {}
        }
    }
    if clean.is_empty() { None } else { Some(clean) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn roundtrips_and_rejects_version_mismatch() {
        assert_eq!(PROTOCOL_VERSION, 2);
        let encoded = encode_request(HelperRequest::Ping).unwrap();
        assert_eq!(decode_request(&encoded).unwrap(), HelperRequest::Ping);

        let bad = encode_request_with_version(PROTOCOL_VERSION + 1, HelperRequest::Ping).unwrap();
        let err = decode_request(&bad).unwrap_err();
        assert!(matches!(
            err,
            ProtoError::VersionMismatch {
                installed: PROTOCOL_VERSION,
                expected,
            } if expected == PROTOCOL_VERSION + 1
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
                control_socket_path: Some(
                    "/Library/Application Support/MeowooHelper/run/api.sock".into(),
                ),
            },
        };
        let encoded_resp = encode_response(&resp).unwrap();
        assert!(encoded_resp.ends_with(b"\n"));
        assert_eq!(decode_response(&encoded_resp).unwrap(), resp);
    }

    #[test]
    fn dns_listen_validation_enforces_loopback_and_unprivileged_port() {
        assert!(validate_dns_listen("127.0.0.1:7874").is_ok());
        assert!(validate_dns_listen("[::1]:1053").is_ok());
        assert!(validate_dns_listen("localhost:5353").is_ok());

        assert!(validate_dns_listen("0.0.0.0:7874").is_err());
        assert!(validate_dns_listen("[::]:7874").is_err());
        assert!(validate_dns_listen("127.0.0.1:53").is_err());
        assert!(validate_dns_listen("127.0.0.1:0").is_err());
        assert!(validate_dns_listen("127.0.0.1").is_err());
        assert!(validate_dns_listen("[::1]").is_err());
    }

    #[test]
    fn hosts_validation_and_sanitization_enforce_bounds_and_token_safety() {
        let valid = json!({
            "*.lan": "127.0.0.1",
            "alias.example.test": "target.example.test",
            "multi.example.test": ["198.51.100.1", "2001:db8::1"]
        });
        assert!(validate_hosts_section(&valid).is_ok());

        let dirty = json!({
            "ok.example.test": "198.51.100.2",
            "bad space.test": "198.51.100.3",
            "bad.value.test": "198.51.100.3\ninjected",
            "null.byte.test": "198.51.100.4\0x",
            "empty.arr.test": [],
            "non.str.test": 123,
            "oversized.test": "a".repeat(MAX_HOSTS_VALUE_LEN + 1),
            "bad.arr.test": ["198.51.100.5", "bad host"],
            "good.arr.test": ["198.51.100.6", "198.51.100.7"]
        });
        assert!(validate_hosts_section(&dirty).is_err());

        let sanitized = sanitize_hosts_map(&dirty).expect("valid entries preserved");
        assert_eq!(sanitized.len(), 2);
        assert_eq!(sanitized["ok.example.test"], "198.51.100.2");
        assert_eq!(
            sanitized["good.arr.test"],
            json!(["198.51.100.6", "198.51.100.7"])
        );
        assert!(validate_hosts_section(&Value::Object(sanitized)).is_ok());

        let mut too_many = Map::new();
        for idx in 0..=MAX_HOSTS_ENTRIES {
            too_many.insert(format!("h{idx}.example.test"), json!("198.51.100.1"));
        }
        let too_many_val = Value::Object(too_many);
        assert!(validate_hosts_section(&too_many_val).is_err());
        let capped = sanitize_hosts_map(&too_many_val).expect("capped map");
        assert_eq!(capped.len(), MAX_HOSTS_ENTRIES);
        assert!(validate_hosts_section(&Value::Object(capped)).is_ok());
    }
}
