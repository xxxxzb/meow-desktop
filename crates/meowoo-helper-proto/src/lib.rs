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

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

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
/// `listen` is validated separately (`validate_dns_listen`), IPv6 is enforced via top-level `ipv6`
/// (not `dns.ipv6`), `enable` is forced to `true` when TUN is active, and `respect-rules`,
/// `nftset`, or any unlisted key is stripped.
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

/// Validates that `dns.listen` is a strict local loopback [`SocketAddr`] (`127.0.0.1` or `::1`)
/// on an unprivileged port (`>= 1024`).
///
/// Other `127.0.0.0/8` addresses (such as `127.0.0.53` or `127.0.0.2`) are rejected because macOS
/// `lo0` only binds `127.0.0.1` and `::1` by default, causing cold-start bind failures (`EADDRNOTAVAIL`).
///
/// # Errors
/// Returns a human-readable diagnostic when `raw` does not parse as a [`SocketAddr`], binds to an
/// address other than `127.0.0.1` / `::1`, or uses a privileged port `< 1024`.
pub fn validate_dns_listen(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    let addr: SocketAddr = trimmed
        .parse()
        .map_err(|_| format!("invalid dns.listen socket address '{trimmed}'"))?;
    if addr.ip() != IpAddr::V4(Ipv4Addr::LOCALHOST) && addr.ip() != IpAddr::V6(Ipv6Addr::LOCALHOST)
    {
        return Err(format!(
            "dns.listen '{trimmed}' must bind to 127.0.0.1 or ::1 under privileged helper"
        ));
    }
    if addr.port() < 1024 {
        return Err(format!(
            "privileged port {} in dns.listen '{trimmed}' is forbidden under helper",
            addr.port()
        ));
    }
    Ok(())
}

#[must_use]
fn is_valid_host_key(key: &str) -> bool {
    !key.is_empty()
        && key != "."
        && key.len() <= MAX_HOSTS_VALUE_LEN
        && !key
            .chars()
            .any(|c| c == '\0' || c.is_control() || c.is_whitespace())
}

#[must_use]
fn is_valid_dns_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    (1..=63).contains(&bytes.len())
        && bytes[0] != b'-'
        && bytes[bytes.len() - 1] != b'-'
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

#[must_use]
fn is_valid_hosts_ip(token: &str) -> bool {
    token.parse::<IpAddr>().is_ok()
}

#[must_use]
fn is_valid_hosts_domain(token: &str) -> bool {
    if token.is_empty() || token.len() > MAX_HOSTS_VALUE_LEN {
        return false;
    }
    let domain = token.strip_suffix('.').unwrap_or(token);
    domain.contains('.') && domain.split('.').all(is_valid_dns_label)
}

#[must_use]
fn is_valid_hosts_single_value(token: &str) -> bool {
    is_valid_hosts_ip(token) || is_valid_hosts_domain(token)
}

/// Validates a top-level `hosts` YAML/JSON value fail-closed against `meow`'s syntax rules.
///
/// Single string values must be an [`IpAddr`] or a dotted ASCII domain alias; array values must
/// contain `1..=MAX_HOSTS_VALUES_PER_ENTRY` valid [`IpAddr`] strings.
///
/// # Errors
/// Returns a diagnostic string if `hosts` is not a mapping, exceeds [`MAX_HOSTS_ENTRIES`], or
/// contains any invalid key or value.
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
        if !is_valid_host_key(key) {
            return Err("hosts contains an invalid host key".into());
        }
        match val {
            Value::String(s) => {
                if !is_valid_hosts_single_value(s) {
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
                    if !is_valid_hosts_ip(s) {
                        return Err(format!(
                            "hosts['{key}'] array entries must be valid IP addresses"
                        ));
                    }
                }
            }
            _ => {
                return Err(format!(
                    "hosts['{key}'] must be a string or non-empty IP address array"
                ));
            }
        }
    }
    Ok(())
}

/// Copies only `meow`-compatible entries from a subscription `hosts` mapping, bounded to
/// [`MAX_HOSTS_ENTRIES`].
///
/// Array values keep only valid [`IpAddr`] elements (capped at [`MAX_HOSTS_VALUES_PER_ENTRY`]) and
/// drop the entry if none remain. Any map returned by this function is guaranteed to pass
/// [`validate_hosts_section`].
#[must_use]
pub fn sanitize_hosts_map(hosts: &Value) -> Option<Map<String, Value>> {
    let map = hosts.as_object()?;
    let mut clean = Map::new();
    for (key, val) in map {
        if clean.len() >= MAX_HOSTS_ENTRIES {
            break;
        }
        if !is_valid_host_key(key) {
            continue;
        }
        match val {
            Value::String(s) if is_valid_hosts_single_value(s) => {
                clean.insert(key.clone(), Value::String(s.clone()));
            }
            Value::Array(arr) => {
                let valid_ips: Vec<Value> = arr
                    .iter()
                    .filter_map(|item| item.as_str().filter(|s| is_valid_hosts_ip(s)))
                    .take(MAX_HOSTS_VALUES_PER_ENTRY)
                    .map(|s| Value::String(s.to_string()))
                    .collect();
                if !valid_ips.is_empty() {
                    clean.insert(key.clone(), Value::Array(valid_ips));
                }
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
    fn dns_listen_validation_enforces_strict_loopback_socket_addr_and_unprivileged_port() {
        assert!(validate_dns_listen("127.0.0.1:7874").is_ok());
        assert!(validate_dns_listen("[::1]:1053").is_ok());
        assert!(validate_dns_listen(" 127.0.0.1:1024 ").is_ok());

        for rejected in [
            "127.0.0.53:1053",
            "127.0.0.2:7874",
            "localhost:5353",
            "::1:5353",
            "[127.0.0.1]:5353",
            "127.0.0.1:+5353",
            "0.0.0.0:7874",
            "[::]:7874",
            "127.0.0.1:53",
            "127.0.0.1:1023",
            "127.0.0.1:0",
            "127.0.0.1",
            "[::1]",
            ":7874",
        ] {
            assert!(
                validate_dns_listen(rejected).is_err(),
                "expected dns.listen '{rejected}' to be rejected"
            );
        }
    }

    #[test]
    fn safe_subscription_dns_keys_excludes_unknown_meow_keys() {
        assert!(!SAFE_SUBSCRIPTION_DNS_KEYS.contains(&"respect-rules"));
        assert!(!SAFE_SUBSCRIPTION_DNS_KEYS.contains(&"ipv6"));
        assert!(!SAFE_SUBSCRIPTION_DNS_KEYS.contains(&"nftset"));
        assert!(!SAFE_SUBSCRIPTION_DNS_KEYS.contains(&"listen"));
    }

    #[test]
    fn hosts_validation_and_sanitization_enforce_meow_compatibility_and_bounds() {
        let valid = json!({
            "*.lan": "127.0.0.1",
            "+.example.test": "::1",
            "alias.example.test": "target.example.test",
            "fqdn.example.test": "target.example.test.",
            "single-arr.example.test": ["198.51.100.1"],
            "multi.example.test": ["198.51.100.1", "2001:db8::1"]
        });
        assert!(validate_hosts_section(&valid).is_ok());

        for bad_single in [
            "localhost",
            "localhost.",
            "system",
            "dhcp://en0",
            "1.1.1.1,8.8.8.8",
            "192.168.1.0/24",
            "[::1]",
            "127.0.0.1:53",
            ".example.test",
            "foo..bar",
            "target.example.test..",
            "-foo.example.test",
            "foo-.example.test",
            "198.51.100.3\ninjected",
            "198.51.100.4\0x",
        ] {
            let entry = json!({ "a.example.test": bad_single });
            assert!(
                validate_hosts_section(&entry).is_err(),
                "expected hosts value '{bad_single}' to be rejected"
            );
        }

        // Array entries must all be valid IpAddr (domains in arrays are rejected).
        assert!(validate_hosts_section(&json!({ "a.test": ["target.example.test"] })).is_err());
        assert!(
            validate_hosts_section(&json!({ "a.test": ["198.51.100.1", "target.example.test"] }))
                .is_err()
        );
        assert!(validate_hosts_section(&json!({ ".": "127.0.0.1" })).is_err());
        assert!(
            validate_hosts_section(&json!({ "a.test": format!("{}.test", "a".repeat(64)) }))
                .is_err()
        );

        let dirty = json!({
            "ok.example.test": "198.51.100.2",
            "alias.example.test": "target.example.test",
            "fqdn.example.test": "target.example.test.",
            "localhost.alias": "localhost",
            "system.alias": "system",
            "dhcp.alias": "dhcp://en0",
            "comma.alias": "1.1.1.1,8.8.8.8",
            "cidr.alias": "192.168.1.0/24",
            "bracket.alias": "[::1]",
            "bad space.test": "198.51.100.3",
            ".": "127.0.0.1",
            "empty.arr.test": [],
            "non.str.test": 123,
            "oversized.test": "a".repeat(MAX_HOSTS_VALUE_LEN + 1),
            "domain-only.arr.test": ["target.example.test", "localhost"],
            "mixed.arr.test": ["198.51.100.5", "target.example.test", "2001:db8::5", "[::1]"],
            "good.arr.test": ["198.51.100.6", "198.51.100.7"]
        });
        assert!(validate_hosts_section(&dirty).is_err());

        let sanitized = sanitize_hosts_map(&dirty).expect("valid entries preserved");
        assert_eq!(sanitized.len(), 5);
        assert_eq!(sanitized["ok.example.test"], "198.51.100.2");
        assert_eq!(sanitized["alias.example.test"], "target.example.test");
        assert_eq!(sanitized["fqdn.example.test"], "target.example.test.");
        assert_eq!(
            sanitized["mixed.arr.test"],
            json!(["198.51.100.5", "2001:db8::5"])
        );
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
